import { describe, expect, it } from "vitest";
import { inferResourceOrigin, isBuiltInTag, replaceTagInList, truncateTagLabel, type LibraryItem } from "../ts/settings/libraryData.js";
import { countTags } from "../ts/resourceBrowser/tagBar.js";
import { matchesFolderSearch, relativeFolderLabel, sortFolderFiles } from "../ts/resourceBrowser/folderSuperpowers.js";
import type { FolderListingFile } from "../ts/resourceBrowser/types.js";
import type { FolderRowState } from "../ts/resourceBrowser/folderRows.js";

describe("truncateTagLabel", () => {
  it("leaves tags of 24 or fewer characters untouched", () => {
    expect(truncateTagLabel("metal")).toBe("metal");
    expect(truncateTagLabel("high-gain-lead")).toBe("high-gain-lead");
    expect(truncateTagLabel("012345678901234567890123")).toBe("012345678901234567890123");
  });

  it("truncates tags longer than 24 characters with an ellipsis", () => {
    expect(truncateTagLabel("0123456789012345678901234")).toBe("012345678901234567890123…");
  });
});

describe("inferResourceOrigin", () => {
  it("classifies external local disk paths as Local, never Built-in", () => {
    expect(inferResourceOrigin("D:/NAM/Marshall/JCM800.nam", {}, false)).toBe("local");
    expect(inferResourceOrigin("C:\\Audio\\IRs\\V30.wav", { provider: "local" }, false)).toBe("local");
    expect(inferResourceOrigin("D:/NAM/file.nam", { origin: "folder-browser" }, false)).toBe("local");
  });

  it("classifies Tone3000, Imported (app data), and Built-in accurately", () => {
    expect(inferResourceOrigin("/appdata/resources/content/a.nam", { provider: "tone3000" }, true)).toBe("tone3000");
    expect(inferResourceOrigin("/appdata/resources/content/b.nam", {}, true)).toBe("imported");
    expect(inferResourceOrigin("/install/resources/builtin.nam", { provider: "built-in" }, false)).toBe("built-in");
  });
});

describe("countTags", () => {
  it("sorts tags by frequency descending then alphabetically and deduplicates case-insensitively per item", () => {
    const counts = countTags([
      ["High Gain", "high gain", "Metal"],
      ["Metal", "Lead"],
      ["Clean"],
      ["Metal"],
    ]);
    expect(counts).toEqual([
      { tag: "Metal", count: 3 },
      { tag: "Clean", count: 1 },
      { tag: "High Gain", count: 1 },
      { tag: "Lead", count: 1 },
    ]);
  });
});

describe("folderSuperpowers", () => {
  const rowState: FolderRowState = {
    wantedResourceType: null,
    previewPath: null,
    selectedPath: "",
    expandedPath: null,
    isResourceFavorite: () => false,
  };

  const files: FolderListingFile[] = [
    {
      name: "amp_z.nam",
      displayName: "Zeta Crunch",
      path: "D:/NAM/Amps/amp_z.nam",
      resourceType: "nam",
      sizeBytes: 500,
      mtimeNs: 100,
      tags: ["crunch", "vintage"],
      metadata: { gearMake: "Marshall", gearModel: "JCM800" },
    },
    {
      name: "amp_a.nam",
      path: "D:/NAM/Amps/Sub/amp_a.nam",
      resourceType: "nam",
      sizeBytes: 2000,
      mtimeNs: 300,
      tags: ["metal"],
      alreadyInLibrary: true,
    },
  ];

  it("matches search across tags, gear metadata, and displayName", () => {
    expect(matchesFolderSearch(files[0], "jcm800", rowState)).toBe(true);
    expect(matchesFolderSearch(files[0], "vintage", rowState)).toBe(true);
    expect(matchesFolderSearch(files[0], "zeta", rowState)).toBe(true);
    expect(matchesFolderSearch(files[0], "mesa", rowState)).toBe(false);
  });

  it("sorts by name, size, modified, and library status", () => {
    expect(sortFolderFiles(files, "name").map((f) => f.name)).toEqual(["amp_a.nam", "amp_z.nam"]);
    expect(sortFolderFiles(files, "size").map((f) => f.name)).toEqual(["amp_a.nam", "amp_z.nam"]);
    expect(sortFolderFiles(files, "modified").map((f) => f.name)).toEqual(["amp_a.nam", "amp_z.nam"]);
    expect(sortFolderFiles(files, "library").map((f) => f.name)).toEqual(["amp_a.nam", "amp_z.nam"]);
  });

  it("computes compact relative folder labels", () => {
    expect(relativeFolderLabel("D:/NAM/Amps/Sub/amp_a.nam", "D:/NAM/Amps")).toBe("Sub");
    expect(relativeFolderLabel("D:/NAM/Amps/amp_z.nam", "D:/NAM/Amps")).toBe(".");
  });
});

describe("replaceTagInList", () => {
  it("replaces a tag case-insensitively and deduplicates", () => {
    expect(replaceTagInList(["High Gain", "Lead", "metal"], "high gain", "Crunch")).toEqual({
      tags: ["Crunch", "Lead", "metal"],
      changed: true,
    });
    expect(replaceTagInList(["Crunch", "high gain"], "high gain", "crunch")).toEqual({
      tags: ["Crunch"],
      changed: true,
    });
  });

  it("deletes a tag when replacement is null or empty", () => {
    expect(replaceTagInList(["Clean", "Unused"], "unused", null)).toEqual({
      tags: ["Clean"],
      changed: true,
    });
    expect(replaceTagInList(["Clean"], "missing", null)).toEqual({
      tags: ["Clean"],
      changed: false,
    });
  });
});

describe("isBuiltInTag", () => {
  const items: LibraryItem[] = [
    {
      type: "nam",
      id: "builtin-1",
      name: "Factory Amp",
      category: "Amp",
      description: "",
      filePath: "/app/resources/factory.nam",
      tags: ["FactoryTag"],
      metadata: { provider: "built-in" },
    },
    {
      type: "nam",
      id: "local-1",
      name: "My Amp",
      category: "Amp",
      description: "",
      filePath: "C:/Users/me/Documents/my.nam",
      tags: ["CustomTag", "FactoryTag"],
      metadata: { provider: "tone3000" },
    },
  ];

  it("identifies built-in tags case-insensitively and allows renaming non-built-in tags", () => {
    expect(isBuiltInTag(items, "factorytag")).toBe(true);
    expect(isBuiltInTag(items, "CustomTag")).toBe(false);
    expect(isBuiltInTag(items, "unknown")).toBe(false);
  });
});
