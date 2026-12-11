import { describe, expect, it, vi } from "vitest";

vi.mock("../ts/state.js", () => ({ uiState: { resourceLibrary: { nam: [], ir: [] } } }));

import { suggestTags, suggestTagsForMany } from "../ts/resourceBrowser/tagSuggestions.js";

describe("suggestTags", () => {
  it("puts what the pack-mates carry first, most shared first", () => {
    const tags = suggestTags(
      { name: "JCM800 Lead", tags: [] },
      [],
      [["gold", "studio"], ["gold"], ["Gold", "live"]],
    );
    expect(tags.slice(0, 3)).toEqual(["gold", "live", "studio"]);
  });

  it("offers the user's own tags that the name spells out, in their spelling", () => {
    expect(suggestTags({ name: "Mesa_OS-4x12 V30 sm57", tags: [] }, ["SM57", "V30", "ribbon"])).toEqual(["SM57", "V30", "4x12"]);
  });

  it("matches whole words only", () => {
    expect(suggestTags({ name: "Cleanest Leadership", tags: [] }, ["lean", "ship"])).toEqual([]);
  });

  it("never offers a tag the item already has", () => {
    expect(suggestTags({ name: "Clean 2x12", tags: ["CLEAN", "2x12"] }, ["clean"])).toEqual([]);
  });

  it("offers tone type and gear, and reads a speaker layout and voicing from the name", () => {
    expect(
      suggestTags({ name: "Hi-Gain rhythm 4 x 12", gear: "Dual Recto", toneType: "Overdrive", tags: [] }, []),
    ).toEqual(["Overdrive", "Dual Recto", "4x12", "high gain", "rhythm"]);
  });

  it("never offers gear that was left as a placeholder", () => {
    expect(suggestTags({ name: "Amp", gear: "tz-make tz-model", toneType: "Overdrive", tags: [] }, [])).toEqual(["Overdrive"]);
    expect(suggestTags({ name: "Amp", gear: "Unknown", tags: [] }, [])).toEqual([]);
    expect(suggestTags({ name: "Amp", gear: "T3K-Null", toneType: "T3K-Null", tags: [] }, [])).toEqual([]);
    expect(suggestTags({ name: "Amp", gear: "Sunn Model T", tags: [] }, [])).toEqual(["Sunn Model T"]);
  });

  it("looks at the folder a file is in", () => {
    expect(suggestTags({ name: "take 3", folder: "Plexi crunch", tags: [] }, ["plexi"])).toEqual(["plexi", "crunch"]);
  });

  it("keeps to the limit", () => {
    expect(suggestTags({ name: "clean crunch lead rhythm boost fuzz", tags: [] }, [], [], 3)).toHaveLength(3);
  });
});

describe("suggestTagsForMany", () => {
  it("ranks by how many of the selection a tag suits", () => {
    const subjects = [
      { name: "Plexi clean 4x12", tags: [] },
      { name: "Plexi crunch 4x12", tags: [] },
      { name: "Plexi crunch 2x12", tags: ["4x12"] },
    ];
    expect(suggestTagsForMany(subjects, ["plexi"])).toEqual(["plexi", "4x12", "crunch", "clean", "2x12"]);
  });
});
