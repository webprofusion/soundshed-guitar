/**
 * The Models & IRs page's rules (tonesPanel/models/model.ts): sources, the Kind list, the
 * library filter and its order, index paging, selection and the result text. The native UI
 * follows the same rules.
 */

import { describe, expect, it } from "vitest";

import { parseTagList, uniqueTags, hasTag } from "../ts/resourceBrowser/tagList.js";
import type { ResourceRow } from "../ts/resourceBrowser/resourceRow.js";
import type { FolderListingFile } from "../ts/resourceBrowser/types.js";
import {
  ALL_SOURCES, applyIndexReply, buildIndexQuery, buildKindOptions, buildKindOptionsFromCounts, cleanupResultText, countLabel, EMPTY_FILTER, emptyIndexListing,
  filterChips, filterForGroup, filterLibraryRows, fromSavedFilter, INDEX_PAGE_SIZE, isFilterActive, kindLabelFor, kindMenuItems,
  kindName, mergeAllRows, parseSourceKey, popoverFilterCount, pruneSelection, rangeKeys, resolveSource, sameCategory, sortRows, sortsFor,
  sourceKey, statusesFor, toggleTag, toSavedFilter, usesIndex, withoutChip, type ModelsFilter, type ModelsSource,
} from "../ts/tonesPanel/models/model.js";
import { ADD_FILE_MENU_ID, railMenuItems, renderRail, sourceLabel } from "../ts/tonesPanel/models/view.js";

const filter = (over: Partial<ModelsFilter> = {}): ModelsFilter => ({ ...EMPTY_FILTER, tags: [], ...over });

function row(over: Partial<ResourceRow> & { name: string }): ResourceRow {
  const type = over.resourceType ?? "nam";
  const id = over.libraryId ?? over.name.toLowerCase().replace(/\s+/g, "-");
  return {
    key: `lib:${type}:${id}`,
    origin: "library",
    resourceType: type,
    libraryId: id,
    filePath: `D:/lib/${id}.${type === "ir" ? "wav" : "nam"}`,
    indexEntryId: "",
    contentHash: "",
    category: "",
    creator: "",
    architecture: "",
    gear: "",
    toneType: "",
    source: "local",
    sizeBytes: 0,
    extra: [],
    tags: [],
    copies: 1,
    status: "ok",
    inUse: false,
    inUseTitle: "",
    builtIn: false,
    favourite: false,
    metadataPending: false,
    folderLabel: "",
    folderPath: "",
    pictureUrl: "",
    ...over,
  };
}

const names = (rows: ResourceRow[]): string[] => rows.map((r) => r.name);
const noneUsed = { usedKeys: new Set<string>() };

describe("sources", () => {
  const all: ModelsSource[] = [
    ALL_SOURCES,
    { group: "library", id: "all" },
    { group: "library", id: "favourites" },
    { group: "library", id: "saved", name: "Clean: amps" },
    { group: "folders", id: "all" },
    { group: "folders", id: "root", rootId: "folder-1" },
  ];

  it("round-trips every source through its key", () => {
    for (const source of all) expect(parseSourceKey(sourceKey(source))).toEqual(source);
    expect(sourceKey(ALL_SOURCES)).toBe("all");
    expect(sourceKey(all[3])).toBe("library:saved:Clean: amps");
  });

  it("renders a top-level All option above Library and Folders in the rail and menu", () => {
    const rail = {
      library: true,
      canAddFile: true,
      allCount: 520,
      libraryCount: 120,
      favouriteCount: 12,
      savedFilters: [],
      indexCount: 450,
      folders: [],
      active: ALL_SOURCES,
    };
    const html = renderRail(rail);
    expect(html.indexOf('data-source="all"')).toBeGreaterThan(-1);
    expect(html.indexOf('data-source="all"')).toBeLessThan(html.indexOf("Library"));
    expect(html).toContain("All library");
    expect(html).toContain("520");
    expect(html.indexOf("data-add-file")).toBeGreaterThan(html.indexOf("Favourites"));
    expect(html.indexOf("data-add-file")).toBeLessThan(html.indexOf("Folders"));
    expect(sourceLabel(rail)).toBe("All");
    const menu = railMenuItems(rail);
    expect(menu[0]).toMatchObject({ id: "all", label: "All", hint: "520", checked: true });
    expect(menu[2]).toMatchObject({ id: "library:all", label: "All library" });
    expect(menu.some((item) => item.id === ADD_FILE_MENU_ID)).toBe(true);
  });

  it("reads nothing from a key it does not know", () => {
    for (const key of ["", "library", "library:saved:", "folders:root:", "resources", 7, null, undefined]) {
      expect(parseSourceKey(key)).toBeNull();
    }
  });

  it("falls back to what still exists", () => {
    const available = { library: true, savedFilterNames: ["Clean"], rootIds: ["a", "b"] };
    expect(resolveSource(ALL_SOURCES, available)).toEqual(ALL_SOURCES);
    expect(resolveSource(null, available)).toEqual({ group: "library", id: "all" });
    expect(resolveSource({ group: "library", id: "saved", name: "clean" }, available)).toEqual({ group: "library", id: "saved", name: "Clean" });
    expect(resolveSource({ group: "library", id: "saved", name: "Gone" }, available)).toEqual({ group: "library", id: "all" });
    expect(resolveSource({ group: "folders", id: "root", rootId: "gone" }, available)).toEqual({ group: "folders", id: "root", rootId: "a" });
    expect(resolveSource({ group: "folders", id: "root", rootId: "b" }, available)).toEqual({ group: "folders", id: "root", rootId: "b" });
  });

  it("has no library sources with the library feature off", () => {
    expect(resolveSource(ALL_SOURCES, { library: false, savedFilterNames: [], rootIds: ["a"] }))
      .toEqual({ group: "folders", id: "root", rootId: "a" });
    expect(resolveSource({ group: "library", id: "favourites" }, { library: false, savedFilterNames: [], rootIds: ["a"] }))
      .toEqual({ group: "folders", id: "root", rootId: "a" });
    expect(resolveSource(null, { library: false, savedFilterNames: [], rootIds: [] })).toEqual({ group: "folders", id: "all" });
  });
});

describe("the Kind list", () => {
  const rows = [
    { resourceType: "nam" as const, category: "amp" },
    { resourceType: "nam" as const, category: "Amps" },
    { resourceType: "nam" as const, category: "Amps" },
    { resourceType: "nam" as const, category: "pedal" },
    { resourceType: "nam" as const, category: "full-rig" },
    { resourceType: "nam" as const, category: "My Stuff" },
    { resourceType: "nam" as const, category: "" },
    { resourceType: "ir" as const, category: "cab" },
    { resourceType: "ir" as const, category: "cab" },
    { resourceType: "ir" as const, category: "reverb" },
    // One model filed under "cab": the category still belongs to the IRs, which have more of it.
    { resourceType: "nam" as const, category: "cab" },
  ];

  it("names the six kinds one way each and leaves a custom category as written", () => {
    expect(["amp", "Amps", "amplifier", "pedal", "preamp", "pre-amp", "full rig", "full_rig", "cab", "Cabinet IR", "reverb", "Reverb IRs"].map(kindName))
      .toEqual(["Amps", "Amps", "Amps", "Pedals", "Preamps", "Preamps", "Full rigs", "Full rigs", "Cabs", "Cabs", "Reverbs", "Reverbs"]);
    expect(kindName("My Stuff")).toBe("My Stuff");
    expect(sameCategory("cab", "Cabs")).toBe(true);
    expect(sameCategory("cab", "reverb")).toBe(false);
  });

  it("lists all kinds, the models with their categories, then the IRs with theirs", () => {
    const options = buildKindOptions(rows, true);
    expect(options.map((o) => `${o.indent ? "  " : ""}${o.label} ${o.count}`)).toEqual([
      "All kinds 11",
      "Models 8",
      "  Amps 3",
      "  Pedals 1",
      "  Full rigs 1",
      "  My Stuff 1",
      "IRs 3",
      "  Cabs 3",
      "  Reverbs 1",
    ]);
    // The spelling most entries use is the one filtered by, and saved.
    expect(options.find((o) => o.label === "Amps")).toMatchObject({ type: "nam", category: "Amps" });
    expect(options.find((o) => o.label === "Cabs")).toMatchObject({ type: "ir", category: "cab" });
  });

  it("offers only the three top entries for a folder source", () => {
    expect(buildKindOptions(rows, false).map((o) => o.label)).toEqual(["All kinds", "Models", "IRs"]);
  });

  it("builds aggregated kind options from counts, both full and scoped to one resource type", () => {
    const counts = [
      { resourceType: "nam" as const, category: "Amps", count: 10 },
      { resourceType: "nam" as const, category: "pedal", count: 4 },
      { resourceType: "nam" as const, category: "", count: 6 },
      { resourceType: "ir" as const, category: "cab", count: 7 },
      { resourceType: "ir" as const, category: "reverb", count: 2 },
    ];
    expect(buildKindOptionsFromCounts(counts).map((o) => `${o.indent ? "  " : ""}${o.label} ${o.count}`)).toEqual([
      "All kinds 29",
      "Models 20",
      "  Amps 10",
      "  Pedals 4",
      "IRs 9",
      "  Cabs 7",
      "  Reverbs 2",
    ]);
    expect(buildKindOptionsFromCounts(counts, true, "nam").map((o) => `${o.label} ${o.count}`)).toEqual([
      "All Categories 20",
      "Amps 10",
      "Pedals 4",
    ]);
    expect(buildKindOptionsFromCounts(counts, true, "ir").map((o) => `${o.label} ${o.count}`)).toEqual([
      "All Categories 9",
      "Cabs 7",
      "Reverbs 2",
    ]);
  });

  it("labels the button and ticks the entry in force", () => {
    expect(kindLabelFor(filter())).toBe("All kinds");
    expect(kindLabelFor(filter({ type: "ir" }))).toBe("IRs");
    expect(kindLabelFor(filter({ type: "nam", category: "amp" }))).toBe("Amps");
    const options = buildKindOptions(rows, true);
    const ticked = (f: ModelsFilter): string[] => kindMenuItems(options, f).filter((item) => item.checked).map((item) => item.label);
    expect(ticked(filter())).toEqual(["All kinds"]);
    expect(ticked(filter({ type: "nam" }))).toEqual(["Models"]);
    expect(ticked(filter({ type: "nam", category: "amp" }))).toEqual(["Amps"]);
  });
});

describe("the filter", () => {
  it("does not count the sort order as a filter", () => {
    expect(isFilterActive(filter({ sort: "size" }))).toBe(false);
    expect(isFilterActive(filter({ query: "  " }))).toBe(false);
    for (const over of [{ query: "x" }, { type: "ir" as const }, { favouritesOnly: true }, { tags: ["a"] }, { creator: "ann" }, { status: "unused" as const }]) {
      expect(isFilterActive(filter(over))).toBe(true);
    }
    expect(popoverFilterCount(filter({ architecture: "A2", source: "local", status: "used", tags: ["a"] }))).toBe(3);
  });

  it("keeps the shape of a saved filter both ways", () => {
    const f = filter({ query: " plexi ", type: "nam", category: "amp", favouritesOnly: true, tags: ["gold"], sort: "creator", architecture: "A2", source: "tone3000", status: "unused", creator: "ann" });
    const saved = toSavedFilter(f);
    expect(saved).toEqual({
      query: "plexi", type: "nam", category: "amp", architecture: "A2", creator: "ann", source: "tone3000", usage: "unused", sort: "creator", favoritesOnly: true, tags: ["gold"],
    });
    expect(fromSavedFilter(saved)).toEqual({ ...f, query: "plexi" });
    // Nothing a folder source alone can show is saved, and an unknown value reads as "all".
    expect(toSavedFilter(filter({ status: "not-in-library" })).usage).toBe("all");
    expect(fromSavedFilter({ ...saved, sort: "nonsense", usage: "nonsense", creator: "all" })).toMatchObject({ sort: "name", status: "all", creator: "" });
  });

  it("drops what the other group of sources cannot show while preserving category", () => {
    const f = filter({ sort: "creator", status: "unused", source: "local", architecture: "A1", creator: "ann", category: "amp", tags: ["a"], query: "x", copiesOf: { contentHash: "h", resourceType: "nam", name: "n" } });
    expect(filterForGroup(f, "folders")).toEqual(filter({ category: "amp", tags: ["a"], query: "x" }));
    expect(filterForGroup(filter({ status: "not-in-library", sort: "size" }), "library")).toEqual(filter({ sort: "size" }));
    expect(sortsFor("folders")).toEqual(["name", "recent", "size"]);
    expect(statusesFor("library")).toEqual(["all", "used", "unused", "missing"]);
    expect(statusesFor("folders")).toEqual(["all", "in-library", "not-in-library"]);
  });

  it("shows a chip for each thing that is on, and takes one off", () => {
    const f = filter({ tags: ["Clean", "gold"], creator: "ann", status: "unused", architecture: "A2", source: "tone3000", copiesOf: { contentHash: "h", resourceType: "nam", name: "Plexi" } });
    expect(filterChips(f).map((chip) => chip.label)).toEqual(["tag: Clean", "tag: gold", "by: ann", "Unused", "A2", "Tone3000", "Copies of Plexi"]);
    expect(withoutChip(f, "tag:clean").tags).toEqual(["gold"]);
    expect(withoutChip(f, "creator").creator).toBe("");
    expect(withoutChip(f, "copies").copiesOf).toBeNull();
    expect(filterChips(filter({ query: "x", type: "ir", favouritesOnly: true }))).toEqual([]);
  });

  it("toggles a tag whatever its case", () => {
    expect(toggleTag(["Clean"], "clean")).toEqual([]);
    expect(toggleTag(["Clean"], " gold ")).toEqual(["Clean", "gold"]);
    expect(toggleTag(["Clean"], "  ")).toEqual(["Clean"]);
  });
});

describe("library rows", () => {
  const rows = [
    row({ name: "Zed", favourite: true, creator: "bob", sizeBytes: 10, tags: ["Clean"], architecture: "A2", category: "amp" }),
    row({ name: "alpha 10", creator: "Ann", sizeBytes: 30, gear: "Plexi 100", category: "Amps" }),
    row({ name: "Alpha 2", sizeBytes: 20, contentHash: "same", source: "tone3000" }),
    row({ name: "Box", resourceType: "ir", category: "cab", contentHash: "same", status: "notFound" }),
    row({ name: "Copy", contentHash: "same", libraryId: "copy" }),
  ];

  it("sorts Name (A–Z) plainly: favourites are not put first", () => {
    expect(names(sortRows(rows, "name", noneUsed))).toEqual(["Alpha 2", "alpha 10", "Box", "Copy", "Zed"]);
  });

  it("sorts by size, creator and use, each then by name", () => {
    expect(names(sortRows(rows, "size", noneUsed)).slice(0, 3)).toEqual(["alpha 10", "Alpha 2", "Zed"]);
    expect(names(sortRows(rows, "creator", noneUsed)).slice(0, 2)).toEqual(["alpha 10", "Zed"]);
    expect(names(sortRows(rows, "used", { usedKeys: new Set(["nam:zed"]) }))[0]).toBe("Zed");
  });

  it("searches name, tags, gear, creator and file name", () => {
    const found = (query: string): string[] => names(filterLibraryRows(rows, filter({ query }), noneUsed));
    expect(found("ALPHA")).toEqual(["alpha 10", "Alpha 2"]);
    expect(found("clean")).toEqual(["Zed"]);
    expect(found("plexi")).toEqual(["alpha 10"]);
    expect(found("ann")).toEqual(["alpha 10"]);
    expect(found("box.wav")).toEqual(["Box"]);
  });

  it("filters by kind, favourites, tags, creator, architecture, source and status", () => {
    const kept = (over: Partial<ModelsFilter>, used: string[] = []): string[] => names(filterLibraryRows(rows, filter(over), { usedKeys: new Set(used) }));
    expect(kept({ type: "ir" })).toEqual(["Box"]);
    expect(kept({ category: "Amps" })).toEqual(["Zed", "alpha 10"]);
    expect(kept({ favouritesOnly: true })).toEqual(["Zed"]);
    expect(kept({ tags: ["CLEAN"] })).toEqual(["Zed"]);
    expect(kept({ creator: "ANN" })).toEqual(["alpha 10"]);
    expect(kept({ architecture: "A2" })).toEqual(["Zed"]);
    expect(kept({ source: "tone3000" })).toEqual(["Alpha 2"]);
    expect(kept({ status: "used" }, ["nam:zed"])).toEqual(["Zed"]);
    expect(kept({ status: "unused" }, ["nam:zed"])).toHaveLength(4);
    expect(kept({ status: "missing" })).toEqual(["Box"]);
  });

  it("lists the copies of one file: the same bytes, of the same type", () => {
    const copies = filterLibraryRows(rows, filter({ copiesOf: { contentHash: "same", resourceType: "nam", name: "Alpha 2" }, query: "ignored" }), noneUsed);
    expect(names(copies)).toEqual(["Alpha 2", "Copy"]);
  });
});

describe("index listings", () => {
  const all: ModelsSource = { group: "folders", id: "all" };
  const root: ModelsSource = { group: "folders", id: "root", rootId: "r" };
  const file = (name: string): FolderListingFile => ({ name, path: `D:/c/${name}`, resourceType: "nam" });

  it("lists a saved folder as a directory until something only the index can answer is on", () => {
    expect(usesIndex(all, filter())).toBe(true);
    expect(usesIndex(root, filter())).toBe(false);
    expect(usesIndex(root, filter({ type: "ir", sort: "size" }))).toBe(false);
    for (const over of [{ query: "x" }, { category: "amp" }, { tags: ["a"] }, { status: "not-found" as const }, { favouritesOnly: true }, { copiesOf: { contentHash: "h", resourceType: "nam", name: "n" } }]) {
      expect(usesIndex(root, filter(over))).toBe(true);
    }
    expect(buildIndexQuery({ filter: filter({ type: "nam", category: "Amps" }), folderPath: "", offset: 0, requestId: "r1" }).category).toBe("Amps");
    expect(usesIndex({ group: "library", id: "all" }, filter({ query: "x" }))).toBe(false);
    expect(usesIndex(ALL_SOURCES, filter())).toBe(true);
    expect(usesIndex(ALL_SOURCES, filter({ status: "in-library" }))).toBe(false);
    expect(usesIndex(ALL_SOURCES, filter({ favouritesOnly: true }))).toBe(true);
    expect(buildIndexQuery({ filter: filter({ status: "not-found" }), folderPath: "", offset: 0, requestId: "r", excludeInLibrary: true }))
      .toMatchObject({ status: "missing", library: "notIn" });
    expect(buildIndexQuery({ filter: filter({ status: "offline" }), folderPath: "", offset: 0, requestId: "r", excludeInLibrary: true }))
      .toMatchObject({ status: "offline", library: "" });
  });

  it("merges library and paged indexed folder rows without duplicates in global sort order", () => {
    const lib = [
      row({ name: "Amp 10", libraryId: "l1", filePath: "D:/lib/amp10.nam", contentHash: "h1", sizeBytes: 100 }),
      row({ name: "Clean Twin", libraryId: "l2", filePath: "D:/Captures/clean.nam", contentHash: "h2", sizeBytes: 300 }),
      row({ name: "Zed Fuzz", libraryId: "l3", filePath: "D:/lib/zed.nam", contentHash: "h3", sizeBytes: 50 }),
    ];
    const idx = [
      row({ key: "file:D:/Captures/amp2.nam", origin: "file", libraryId: "", name: "Amp 2", filePath: "D:/Captures/amp2.nam", contentHash: "h4", sizeBytes: 200 }),
      // Duplicate of Clean Twin by path — must be dropped.
      row({ key: "file:D:/Captures/clean.nam", origin: "file", libraryId: "", name: "Clean Twin", filePath: "d:\\captures\\CLEAN.nam", contentHash: "h2", sizeBytes: 300 }),
      row({ key: "file:D:/Captures/deluxe.nam", origin: "file", libraryId: "", name: "Deluxe", filePath: "D:/Captures/deluxe.nam", contentHash: "h5", sizeBytes: 400 }),
    ];

    const full = mergeAllRows({ libraryRows: lib, indexRows: idx, indexTotal: 3, indexHasMore: false, sort: "name" });
    expect(names(full.rows)).toEqual(["Amp 2", "Amp 10", "Clean Twin", "Deluxe", "Zed Fuzz"]);
    expect(full.shown).toBe(5);
    expect(full.hasMore).toBe(false);

    // While more index pages remain, library rows sorting after the last loaded index row ("Deluxe") wait.
    const paged = mergeAllRows({ libraryRows: lib, indexRows: idx, indexTotal: 10, indexHasMore: true, sort: "name" });
    expect(names(paged.rows)).toEqual(["Amp 2", "Amp 10", "Clean Twin", "Deluxe"]);
    expect(paged.shown).toBe(12);
    expect(paged.hasMore).toBe(true);

    // Size sort puts largest first across both sources.
    const bySize = mergeAllRows({ libraryRows: lib, indexRows: idx, indexTotal: 3, indexHasMore: false, sort: "size" });
    expect(names(bySize.rows)).toEqual(["Deluxe", "Clean Twin", "Amp 2", "Amp 10", "Zed Fuzz"]);

    // Newest-first puts newly added indexed files (both Unix-epoch ns and legacy wrapped Windows
    // FILETIME ns) ahead of older and un-timestamped library rows.
    const recentLib = [
      row({ name: "Legacy Lib IR", resourceType: "ir", libraryId: "ir1", resource: { id: "ir1", name: "Legacy Lib IR", metadata: {} } }),
      row({ name: "Older Lib IR", resourceType: "ir", libraryId: "ir2", resource: { id: "ir2", name: "Older Lib IR", metadata: { importedAt: "2026-01-01T00:00:00Z" } } }),
    ];
    const recentIdx = [
      row({
        key: "file:D:/IRs/NewIR.wav",
        origin: "file",
        resourceType: "ir",
        libraryId: "",
        name: "New Folder IR",
        filePath: "D:/IRs/NewIR.wav",
        file: { name: "NewIR.wav", path: "D:/IRs/NewIR.wav", resourceType: "ir", mtimeNs: 1797120484000000000 },
      }),
      row({
        key: "file:D:/IRs/WrappedIR.wav",
        origin: "file",
        resourceType: "ir",
        libraryId: "",
        name: "Wrapped Windows IR",
        filePath: "D:/IRs/WrappedIR.wav",
        file: { name: "WrappedIR.wav", path: "D:/IRs/WrappedIR.wav", resourceType: "ir", mtimeNs: -5005149989709551616 },
      }),
    ];
    const byRecent = mergeAllRows({ libraryRows: recentLib, indexRows: recentIdx, indexTotal: 2, indexHasMore: false, sort: "recent" });
    expect(names(byRecent.rows)).toEqual(["New Folder IR", "Wrapped Windows IR", "Older Lib IR", "Legacy Lib IR"]);
  });

  it("asks the engine to filter, sort and page", () => {
    const query = buildIndexQuery({ filter: filter({ query: " plexi ", type: "nam", tags: ["a"], status: "not-in-library", favouritesOnly: true, sort: "recent" }), folderPath: "D:/c", offset: 200, requestId: "models-3" });
    expect(query).toEqual({
      type: "queryLocalIndex", scope: "subfolders", folderPath: "D:/c", query: "plexi", resourceType: "nam", status: "", duplicatesOnly: false,
      tags: ["a"], library: "notIn", favorites: true, sort: "modified", sortDescending: true, offset: 200, limit: INDEX_PAGE_SIZE, requestId: "models-3",
    });
    expect(INDEX_PAGE_SIZE).toBe(200);
    expect(buildIndexQuery({ filter: filter({ status: "not-found" }), folderPath: "", offset: 0, requestId: "r" })).toMatchObject({ scope: "all", status: "missing", library: "", sort: "name", sortDescending: false });
    expect(buildIndexQuery({ filter: filter({ status: "offline" }), folderPath: "", offset: 0, requestId: "r" })).toMatchObject({ status: "offline" });
  });

  it("asks for every location of one file, wherever it is, for a copies view", () => {
    const query = buildIndexQuery({ filter: filter({ query: "x", tags: ["a"], copiesOf: { contentHash: "abc", resourceType: "nam", name: "n" } }), folderPath: "D:/c", offset: 0, requestId: "r" });
    expect(query).toMatchObject({ scope: "all", folderPath: "", query: "", tags: [], contentHash: "abc", resourceType: "" });
  });

  it("adds each page and keeps the engine's total, never the page size", () => {
    let listing = emptyIndexListing("r1");
    expect(listing.loading).toBe(true);
    listing = applyIndexReply(listing, { requestId: "r1", files: [file("a"), file("b")], total: 5, offset: 0, hasMore: true, tagCounts: [["clean", 2]] });
    expect(listing).toMatchObject({ total: 5, hasMore: true, loading: false, tagCounts: [{ tag: "clean", count: 2 }] });
    listing = applyIndexReply(listing, { requestId: "r1", files: [file("c"), file("d")], total: 5, offset: 2, hasMore: true });
    listing = applyIndexReply(listing, { requestId: "r1", files: [file("e")], total: 5, offset: 4, hasMore: false });
    expect(listing.files.map((f) => f.name)).toEqual(["a", "b", "c", "d", "e"]);
    expect(listing).toMatchObject({ total: 5, hasMore: false, tagCounts: [{ tag: "clean", count: 2 }] });
  });

  it("ignores a reply to another request, and a page sent twice does not double the list", () => {
    let listing = applyIndexReply(emptyIndexListing("r2"), { requestId: "r2", files: [file("a"), file("b")], total: 4, offset: 0, hasMore: true });
    expect(applyIndexReply(listing, { requestId: "r1", files: [file("x")], total: 1, offset: 0 })).toBe(listing);
    listing = applyIndexReply(listing, { requestId: "r2", files: [file("c"), file("d")], total: 4, offset: 2, hasMore: false });
    listing = applyIndexReply(listing, { requestId: "r2", files: [file("c"), file("d")], total: 4, offset: 2, hasMore: false });
    expect(listing.files.map((f) => f.name)).toEqual(["a", "b", "c", "d"]);
  });

  it("treats a reply with no total as the whole listing", () => {
    const listing = applyIndexReply(emptyIndexListing("r3"), { requestId: "r3", files: [file("a"), file("b")] });
    expect(listing).toMatchObject({ total: 2, hasMore: false, loading: false });
    expect(applyIndexReply(emptyIndexListing("r3"), { requestId: "r3" })).toMatchObject({ files: [], total: 0, hasMore: false });
  });

  it("stops asking when the engine says there is more and sends nothing", () => {
    const listing = applyIndexReply(emptyIndexListing("r4"), { requestId: "r4", files: [], total: 9, offset: 0, hasMore: true });
    expect(listing.hasMore).toBe(false);
  });

  it("writes the count as the page shows it", () => {
    expect(countLabel(728, 728)).toBe("728");
    expect(countLabel(12, 728)).toBe("12 of 728");
    expect(countLabel(200, 25736)).toBe("200 of 25,736");
  });
});

describe("selection", () => {
  it("keeps only what is still listed", () => {
    expect([...pruneSelection(new Set(["a", "b", "c"]), ["b", "c", "d"])]).toEqual(["b", "c"]);
    expect(pruneSelection(new Set(["a"]), []).size).toBe(0);
    expect([...pruneSelection(new Set(["a"]), new Set(["a"]))]).toEqual(["a"]);
  });

  it("selects a range from the anchor to the row clicked, either way round", () => {
    const keys = ["a", "b", "c", "d", "e"];
    expect(rangeKeys(keys, "b", "d")).toEqual(["b", "c", "d"]);
    expect(rangeKeys(keys, "d", "b")).toEqual(["b", "c", "d"]);
    expect(rangeKeys(keys, null, "c")).toEqual(["c"]);
    expect(rangeKeys(keys, "gone", "c")).toEqual(["c"]);
    expect(rangeKeys(keys, "a", "gone")).toEqual([]);
  });
});

describe("what a delete or a cleanup did", () => {
  it("says what the engine removed and what it left", () => {
    expect(cleanupResultText({ removed: 12, skipped: 0, skippedUsed: 3 })).toBe("Removed 12. Skipped 3 that are in use.");
    expect(cleanupResultText({ removed: 1, skippedUsed: 1 })).toBe("Removed 1. Skipped 1 that is in use.");
    expect(cleanupResultText({ removed: 4 })).toBe("Removed 4.");
    expect(cleanupResultText({ removed: 0, skipped: 2 })).toBe("Removed 0. Skipped 2 others.");
    expect(cleanupResultText({})).toBe("Nothing to remove.");
    expect(cleanupResultText({ removed: "12", skipped: -1 })).toBe("Nothing to remove.");
  });
});

describe("a typed list of tags", () => {
  it("splits on commas, semicolons and new lines, trims, and keeps each tag once", () => {
    expect(parseTagList(" clean, Crunch ;clean\nhigh  gain\r\n,, CRUNCH ")).toEqual(["clean", "Crunch", "high gain"]);
    expect(parseTagList("")).toEqual([]);
    expect(parseTagList(" ; , \n")).toEqual([]);
  });

  it("matches tags whatever their case", () => {
    expect(uniqueTags(["Gold", "gold", " live "])).toEqual(["Gold", "live"]);
    expect(hasTag(["Gold"], " gold ")).toBe(true);
    expect(hasTag(["Gold"], "silver")).toBe(false);
  });
});
