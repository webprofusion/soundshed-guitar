import { describe, expect, it } from "vitest";
import { isBuiltInTag, replaceTagInList, truncateTagLabel, type LibraryItem } from "../ts/settings/libraryData.js";

describe("truncateTagLabel", () => {
  it("leaves tags of 10 or fewer characters untouched", () => {
    expect(truncateTagLabel("metal")).toBe("metal");
    expect(truncateTagLabel("0123456789")).toBe("0123456789");
  });

  it("truncates tags longer than 10 characters with an ellipsis", () => {
    expect(truncateTagLabel("0123456789a")).toBe("0123456789…");
    expect(truncateTagLabel("high-gain-lead")).toBe("high-gain-…");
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
