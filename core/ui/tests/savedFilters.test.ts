import { describe, expect, it, vi } from "vitest";

vi.mock("../ts/appSettingsStore.js", () => ({ getAppSetting: () => null, updateAppSetting: () => {} }));
vi.mock("../ts/dialogs.js", () => ({ showPrompt: async () => null }));
vi.mock("../ts/notifications.js", () => ({ showNotification: () => {} }));

import {
  EMPTY_LIBRARY_FILTER,
  describeLibraryFilter,
  isLibraryFilterActive,
  parseSavedLibraryFilters,
  sameLibraryFilter,
  withSavedLibraryFilter,
} from "../ts/tonesPanel/savedFilters.js";

const filter = (over: Partial<typeof EMPTY_LIBRARY_FILTER>) => ({ ...EMPTY_LIBRARY_FILTER, ...over });

describe("saved library filters", () => {
  it("does not count the sort order as a filter", () => {
    expect(isLibraryFilterActive(filter({ sort: "recent" }))).toBe(false);
    expect(isLibraryFilterActive(filter({ tags: ["gold"] }))).toBe(true);
    expect(isLibraryFilterActive(filter({ query: "  " }))).toBe(false);
    expect(sameLibraryFilter(filter({ type: "ir", sort: "size" }), filter({ type: "ir" }))).toBe(true);
  });

  it("compares the search and tags without regard to case or order", () => {
    expect(sameLibraryFilter(filter({ query: " Plexi ", tags: ["Gold", "live"] }), filter({ query: "plexi", tags: ["LIVE", "gold"] }))).toBe(true);
    expect(sameLibraryFilter(filter({ tags: ["gold"] }), filter({ tags: ["gold", "live"] }))).toBe(false);
    expect(sameLibraryFilter(filter({ favoritesOnly: true }), filter({}))).toBe(false);
  });

  it("describes a filter in a few words", () => {
    expect(describeLibraryFilter(filter({}))).toBe("Everything");
    expect(
      describeLibraryFilter(filter({ favoritesOnly: true, type: "nam", architecture: "A2", creator: "sam", usage: "unused", tags: ["gold"], query: "plexi" })),
    ).toBe('♥ Models A2 by sam Unused #gold "plexi"');
  });

  it("reads the setting, dropping what is not a named filter", () => {
    const parsed = parseSavedLibraryFilters([
      { name: "Cabs", type: "ir", category: "cab", favoritesOnly: true, tags: ["gold", 3, ""] },
      { type: "nam" },
      "nonsense",
      null,
    ]);
    expect(parsed).toEqual([{ ...EMPTY_LIBRARY_FILTER, name: "Cabs", type: "ir", category: "cab", favoritesOnly: true, tags: ["gold"] }]);
    expect(parseSavedLibraryFilters("nope")).toEqual([]);
  });

  it("saves over a filter of the same name, otherwise at the end", () => {
    const one = withSavedLibraryFilter([], " Cabs ", filter({ type: "ir" }));
    expect(one.map((f) => f.name)).toEqual(["Cabs"]);
    const two = withSavedLibraryFilter(one, "Amps", filter({ type: "nam" }));
    const three = withSavedLibraryFilter(two, "cabs", filter({ type: "ir", favoritesOnly: true }));
    expect(three.map((f) => [f.name, f.favoritesOnly])).toEqual([["cabs", true], ["Amps", false]]);
  });
});
