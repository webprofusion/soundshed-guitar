/**
 * "presetList" also arrives unasked: the engine answers a delete with it, and shared sync
 * brings one. Taking it must not undo what the library is showing.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Preset } from "../ts/types";
import { readPagePart } from "./pageParts";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

window.IPlugSendMsg = () => undefined;
// The library is drawn only while it is open, and dom.ts looks its elements up once.
document.body.innerHTML = readPagePart("preset-library-popover.html");
document.getElementById("preset-library-popover")!.classList.add("open");

const { uiState } = await import("../ts/state.js");
const { onPresetList, onPresetSaved } = await import("../ts/messages/presetHandlers.js");
const { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } = await import("../ts/presets/sorting.js");
const { isStoredPreset, setFilteredPresets } = await import("../ts/presetLibraryStore.js");
const { notePresetContents } = await import("../ts/presets/search.js");
const { activeTagFilters, getFilteredPresets } = await import("../ts/presets/filter.js");
const { initializePresetLibraryList, renderPresetUI } = await import("../ts/presets/library.js");

const summary = (id: string) => ({ id, name: id, category: "User" });

beforeEach(() => {
  uiState.presets = [];
  uiState.filteredPresets = [];
  uiState.presetCache = new Map();
  uiState.activePresetId = null;
  uiState.activePresetIsNew = false;
  uiState.activePresetFolderId = PRESET_FOLDER_ALL_ID;
  uiState.presetFavorites = new Set();
  uiState.presetFolders = [];
  uiState.appSettings = {};
  uiState.uiSettings = { zoom: 1, presetRecents: [] };
  activeTagFilters.clear();
});

describe("the search", () => {
  const find = (query: string) => getFilteredPresets(query).map((preset) => preset.id);

  it("finds presets by their tags, their folder and the gear in them", () => {
    onPresetList({ type: "presetList", presets: [
      { ...summary("one"), tags: ["lead"], contents: ["Delay", "Marshall JCM 800"] },
      { ...summary("two"), contents: ["Fender Deluxe"] },
    ] });
    uiState.presetFolders = [{ id: "f", name: "Church", presetIds: [], children: [{ id: "g", name: "Sunday", presetIds: ["two"], children: [] }] }];
    expect(find("marshall")).toEqual(["one"]);
    expect(find("lead delay")).toEqual(["one"]);
    expect(find("church")).toEqual(["two"]);
    expect(find("sunday deluxe")).toEqual(["two"]);
    expect(find("deluxe marshall")).toEqual([]);
  });

  it("knows what a saved preset plays before the next list, and never sends it back as part of the preset", () => {
    onPresetSaved({ type: "presetSaved", preset: { ...summary("new"), graph: { nodes: [], edges: [] } }, contents: ["Vox AC30"] });
    expect(find("vox")).toEqual(["new"]);
    expect(uiState.presetCache.get("new")).not.toHaveProperty("contents");
  });

  it("is quick in a library of thousands", () => {
    const contents = ["Noise Gate", "Neural Amp (NAM)", "Marshall JCM 800 2203 - Gain 05", "Cabinet IR", "Delay"];
    uiState.presets = Array.from({ length: 4000 }, (_, index) => ({ ...summary(`p${index}`), tags: ["lead"] }) as Preset);
    uiState.presets.forEach((preset) => notePresetContents(preset.id, contents));
    uiState.presetFolders = Array.from({ length: 50 }, (_, index) => ({ id: `f${index}`, name: `Set ${index} end`, children: [], presetIds: uiState.presets.slice(index * 80, index * 80 + 80).map((preset) => preset.id) }));
    const start = performance.now();
    expect(find("jcm set 49 end").length).toBeGreaterThanOrEqual(80);
    // A few milliseconds here. Generous, as the suite runs many files at once.
    expect(performance.now() - start).toBeLessThan(300);
  });
});

describe("the tag filter", () => {
  const chips = () => Array.from(document.querySelectorAll<HTMLButtonElement>("#preset-tag-filter-bar button"));
  const press = (tag: string) => chips().find((chip) => chip.dataset.tag === tag)!.click();

  beforeEach(() => {
    onPresetList({ type: "presetList", presets: [
      { ...summary("one"), tags: ["lead", "ambient"], description: "Long echoes" },
      { ...summary("two"), tags: ["lead", "high-gain"] },
      { ...summary("three"), tags: ["clean"] },
      { ...summary("four"), tags: [] },
    ] });
  });

  it("finds presets by the tags and description the engine lists, before any body is read", () => {
    activeTagFilters.add("lead");
    expect(getFilteredPresets("").map((preset) => preset.id)).toEqual(["one", "two"]);
    activeTagFilters.clear();
    expect(getFilteredPresets("echoes").map((preset) => preset.id)).toEqual(["one"]);
  });

  it("offers no tag that would show an empty list", () => {
    initializePresetLibraryList();
    renderPresetUI(null);
    expect(chips().map((chip) => chip.dataset.tag)).toEqual(["ambient", "clean", "high-gain", "lead"]);

    press("ambient");
    expect(uiState.filteredPresets.map((preset) => preset.id)).toEqual(["one"]);
    expect(chips().map((chip) => [chip.dataset.tag, chip.getAttribute("aria-pressed")])).toEqual([["ambient", "true"], ["lead", "false"]]);

    press("ambient");
    expect(chips()).toHaveLength(4);
    expect(uiState.filteredPresets).toHaveLength(4);
  });
});

describe("hiding factory preset packs", () => {
  const presets = [
    { id: "pack-clean", name: "Clean Factory", category: "Clean", source: "factory" },
    { id: "user-clean", name: "Clean User", category: "Factory", source: "user" },
    { id: "session-clean", name: "Clean Session", source: "session" },
  ];

  it("keeps source metadata and hides only factory-marked presets, not a user category", () => {
    uiState.appSettings = { "features.factoryPresetPacks.enabled": false };
    onPresetList({ type: "presetList", presets });

    expect(uiState.presets[0].source).toBe("factory");
    expect(uiState.filteredPresets.map((preset) => preset.id)).toEqual(["session-clean", "user-clean"]);
    expect(isStoredPreset("pack-clean")).toBe(true);
    expect(uiState.presetCache.has("pack-clean")).toBe(true);
    expect(getFilteredPresets("Clean Factory")).toEqual([]);
    expect(getFilteredPresets("user").map((preset) => preset.id)).toEqual(["user-clean"]);
  });

  it("applies to Favorites, folders, tags and Recents, even with a full cached body lacking source", () => {
    onPresetList({ type: "presetList", presets });
    uiState.appSettings = { "features.factoryPresetPacks.enabled": false };
    uiState.presetFavorites = new Set(["pack-clean", "user-clean"]);
    uiState.activePresetFolderId = PRESET_FOLDER_FAVORITES_ID;
    expect(getFilteredPresets("").map((preset) => preset.id)).toEqual(["user-clean"]);

    uiState.presetFolders = [{ id: "folder", name: "Folder", children: [], presetIds: ["pack-clean", "user-clean"] }];
    uiState.activePresetFolderId = "folder";
    expect(getFilteredPresets("").map((preset) => preset.id)).toEqual(["user-clean"]);

    uiState.presetCache.set("pack-clean", { id: "pack-clean", name: "Clean Factory", tags: ["Clean"] });
    uiState.presetCache.set("user-clean", { id: "user-clean", name: "Clean User", tags: ["Clean"] });
    uiState.uiSettings = { zoom: 1, presetRecents: ["user-clean", "pack-clean", "session-clean"] };
    uiState.activePresetFolderId = PRESET_FOLDER_RECENTS_ID;
    expect(getFilteredPresets("").map((preset) => preset.id)).toEqual(["user-clean", "session-clean"]);
    activeTagFilters.add("Clean");
    expect(getFilteredPresets("clean").map((preset) => preset.id)).toEqual(["user-clean"]);
  });

  it("reapplies a late-arriving preference and view resets without unloading the active preset", () => {
    onPresetList({ type: "presetList", presets });
    uiState.activePresetId = "pack-clean";
    expect(uiState.filteredPresets).toHaveLength(3);

    uiState.appSettings = { "features.factoryPresetPacks.enabled": false };
    setFilteredPresets(uiState.presets.slice());
    renderPresetUI(uiState.presetCache.get("pack-clean") ?? null);
    expect(uiState.filteredPresets.map((preset) => preset.id)).toEqual(["session-clean", "user-clean"]);
    expect(uiState.activePresetId).toBe("pack-clean");

    uiState.appSettings = { "features.factoryPresetPacks.enabled": true };
    renderPresetUI(uiState.presetCache.get("pack-clean") ?? null);
    expect(uiState.filteredPresets).toHaveLength(3);
  });

  it("handles an all-factory library and an empty library", () => {
    uiState.appSettings = { "features.factoryPresetPacks.enabled": false };
    onPresetList({ type: "presetList", presets: [presets[0]] });
    expect(uiState.filteredPresets).toEqual([]);
    onPresetList({ type: "presetList", presets: [] });
    expect(getFilteredPresets("")).toEqual([]);
  });
});

describe("taking the engine's preset list", () => {
  it("keeps the folder the library is showing", () => {
    uiState.activePresetFolderId = PRESET_FOLDER_FAVORITES_ID;
    uiState.presetFavorites = new Set(["b"]);

    onPresetList({ type: "presetList", presets: [summary("a"), summary("b"), summary("c")] });

    expect(uiState.presets.map((preset) => preset.id)).toEqual(["a", "b", "c"]);
    expect(uiState.filteredPresets.map((preset) => preset.id)).toEqual(["b"]);
  });

  it("keeps a new preset listed until it is saved, without taking it for a stored one", () => {
    uiState.presetCache.set("user-new", { id: "user-new", name: "New Preset", category: "User" } as Preset);
    uiState.activePresetId = "user-new";
    uiState.activePresetIsNew = true;

    onPresetList({ type: "presetList", presets: [summary("a")] });

    expect(uiState.presets.map((preset) => preset.id)).toEqual(["user-new", "a"]);
    expect(isStoredPreset("a")).toBe(true);
    expect(isStoredPreset("user-new")).toBe(false);
  });
});
