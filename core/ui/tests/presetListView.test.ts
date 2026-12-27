/**
 * The library under the preset name and Tones > Your Presets show one list: the same rows, folder,
 * search, tags, source and sort, whichever of the two they were chosen in.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { readPagePart } from "./pageParts";

const { applyPresetFromLibrary, switchMainPanel } = vi.hoisted(() => ({ applyPresetFromLibrary: vi.fn(), switchMainPanel: vi.fn() }));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
vi.mock("../ts/presets/load.js", async (original) => ({ ...await original<object>(), applyPresetFromLibrary }));
vi.mock("../ts/navigation.js", async (original) => ({ ...await original<object>(), switchMainPanel }));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);
// Both on screen: the library open over the Tones page.
document.body.innerHTML = `${readPagePart("preset-library-popover.html")}<div id="panel-sharing" class="active">${readPagePart("panels/tones-local-presets.html")}</div>`;
const openLibrary = () => document.getElementById("preset-library-popover")!.classList.add("open");
openLibrary();
document.getElementById("tones-tab-local")!.classList.add("active");

const { uiState } = await import("../ts/state.js");
const { AppSetting } = await import("../ts/generated/appConfig.js");
const { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } = await import("../ts/presets/sorting.js");
const { activeTagFilters } = await import("../ts/presets/filter.js");
const { initializePresetLibraryList, renderPresetUI } = await import("../ts/presets/library.js");
const { closePopupMenu } = await import("../ts/popupMenu.js");
const { describePresetCount, initLocalPresetsBrowser } = await import("../ts/tonesPanel/localPresets.js");
const { initializePresetControls } = await import("../ts/presets/controls.js");
const { onPresetList, onPresetSaved } = await import("../ts/messages/presetHandlers.js");
initializePresetLibraryList();
initLocalPresetsBrowser();

const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const views = [
  { name: "the library", list: "preset-list", search: "preset-search", sort: "preset-sort", tags: "preset-tags-btn", newFolder: "preset-new-folder-btn", chips: "preset-tag-chips", folders: "preset-folder-tree", source: "preset-source-filter" },
  { name: "Your Presets", list: "tones-local-list", search: "tones-local-search", sort: "tones-local-sort", tags: "tones-local-tags-btn", newFolder: "tones-local-new-folder-btn", chips: "tones-local-tag-chips", folders: "tones-local-folders", source: "tones-local-source-filter" },
];
const listed = () => views.map((view) => Array.from(el(view.list).querySelectorAll<HTMLElement>(".preset-item"), (row) => row.dataset.id));
const both = (ids: string[]) => [ids, ids];
const type = (id: string, value: string) => {
  el<HTMLInputElement>(id).value = value;
  el(id).dispatchEvent(new Event("input", { bubbles: true }));
};
const choose = (id: string, value: string) => {
  el<HTMLSelectElement>(id).value = value;
  el(id).dispatchEvent(new Event("change", { bubbles: true }));
};

beforeEach(() => {
  vi.clearAllMocks();
  openLibrary();
  uiState.presetCache = new Map();
  uiState.activePresetId = null;
  uiState.activePresetIsNew = false;
  uiState.activePresetFolderId = PRESET_FOLDER_ALL_ID;
  uiState.presetFavorites = new Set();
  uiState.presetRatings = { b: 5 };
  uiState.presetFolders = [{ id: "live", name: "Live", presetIds: ["b"], children: [{ id: "sun", name: "Sunday", presetIds: ["c"], children: [] }] }];
  uiState.appSettings = {};
  uiState.uiSettings = { zoom: 1, presetRecents: [] };
  activeTagFilters.clear();
  type("preset-search", "");
  onPresetList({ type: "presetList", presets: [
    { id: "a", name: "Alpha", tags: ["lead"], source: "user" },
    { id: "b", name: "Beta", tags: ["clean"], source: "factory" },
    { id: "c", name: "Gamma", tags: ["lead"], source: "factory" },
  ] });
});

describe.each([[views[0], views[1]], [views[1], views[0]]])("chosen in $name", (here, there) => {
  it("searches both", () => {
    type(here.search, "gam");
    expect(listed()).toEqual(both(["c"]));
    expect(el<HTMLInputElement>(there.search).value).toBe("gam");
  });

  it("sorts both, and keeps the choice as a setting", () => {
    choose(here.sort, "rating");
    expect(listed()).toEqual(both(["b", "a", "c"]));
    expect(el<HTMLSelectElement>(there.sort).value).toBe("rating");
    expect(uiState.appSettings?.[AppSetting.presetsSort]).toBe("rating");
  });

  it("filters both by tag, source and folder", () => {
    el(here.tags).click();
    document.querySelector<HTMLElement>('.popup-menu [data-tag="lead"]')!.click();
    expect(listed()).toEqual(both(["a", "c"]));
    expect(el(there.tags).querySelector(".models-count-badge")?.textContent).toBe("1");
    expect(el(there.chips).textContent).toContain("lead");
    el(here.source).querySelector<HTMLElement>('[data-source-filter="factory"]')!.click();
    expect(listed()).toEqual(both(["c"]));
    el(there.chips).querySelector<HTMLElement>('[data-chip="tag:lead"]')!.click();
    expect(el(here.tags).classList.contains("is-set")).toBe(false);
    el(here.folders).querySelector<HTMLElement>('[data-folder-id="live"] .preset-folder-open')!.click();
    expect(listed()).toEqual(both(["b", "c"]));
    expect(el(there.folders).querySelector('[data-folder-id="live"]')?.classList.contains("active")).toBe(true);
  });

  const flyout = () => document.querySelector<HTMLElement>(".preset-new-folder-flyout");
  const makeFolder = (name: string) => {
    el(here.newFolder).click();
    const field = flyout()!.querySelector("input")!;
    expect(document.activeElement).toBe(field);
    field.value = name;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flyout()!.querySelector<HTMLButtonElement>("button")!.click();
  };

  it("makes a folder inside the one on show, or at the top level from a list", () => {
    sent.length = 0;
    const made = () => sent.filter((message) => message.type === "createPresetFolder");
    expect(el(here.newFolder).title).toBe("New folder");
    makeFolder("   ");
    expect(made()).toEqual([]);
    expect(flyout()).not.toBeNull();
    closePopupMenu();
    makeFolder(" Rehearsal ");
    expect(flyout()).toBeNull();
    el(here.folders).querySelector<HTMLElement>('[data-folder-id="sun"] .preset-folder-open')!.click();
    expect([el(here.newFolder).title, el(there.newFolder).title]).toEqual(["New folder in Sunday", "New folder in Sunday"]);
    makeFolder("Encores");
    expect(made()).toEqual([
      { type: "createPresetFolder", name: "Rehearsal", parentId: "" },
      { type: "createPresetFolder", name: "Encores", parentId: "sun" },
    ]);
  });

  it("loads the pressed preset", () => {
    el(here.list).querySelector<HTMLElement>('[data-id="b"]')!.click();
    expect(applyPresetFromLibrary).toHaveBeenCalledWith("b");
  });
});

describe("what the list says", () => {
  const text = () => views.map((view) => el(view.list).textContent?.trim());

  it("counts the folders by source, and their subfolders with them", () => {
    const counts = () => Array.from(el("tones-local-folders").querySelectorAll(".folder-count"), (count) => count.textContent);
    expect(counts()).toEqual(["0", "0", "3", "2", "1"]);
    el("tones-local-source-filter").querySelector<HTMLElement>('[data-source-filter="user"]')!.click();
    expect(counts()).toEqual(["0", "0", "1", "0", "0"]);
  });

  it("says how many are left, and why there are none", () => {
    expect(el("tones-local-summary").textContent).toBe("3 presets");
    type("tones-local-search", "beta");
    expect(el("tones-local-summary").textContent).toBe("1 of 3 presets");
    type("tones-local-search", "zzz");
    expect(text()).toEqual(["No presets match this search.", "No presets match this search."]);
    type("tones-local-search", "");
    uiState.activePresetFolderId = PRESET_FOLDER_FAVORITES_ID;
    renderPresetUI(null);
    expect(text()[0]).toContain("No favourites yet");
    uiState.activePresetFolderId = PRESET_FOLDER_RECENTS_ID;
    renderPresetUI(null);
    expect(text()[0]).toContain("Presets you load");
  });

  it("offers the community when there are no presets at all, unless that is switched off", () => {
    onPresetList({ type: "presetList", presets: [] });
    el("preset-list").querySelector<HTMLElement>("[data-browse-community]")!.click();
    expect(switchMainPanel).toHaveBeenCalledWith("tones-community");
    openLibrary();
    uiState.appSettings = { [AppSetting.featuresOnlineTonesEnabled]: false };
    renderPresetUI(null);
    expect(el("preset-list").querySelector("[data-browse-community]")).toBeNull();
  });

  it("keeps the search after a preset is saved", () => {
    type("preset-search", "alpha");
    onPresetSaved({ type: "presetSaved", preset: { id: "user-n", name: "New one", graph: { nodes: [], edges: [] } } });
    expect(listed()).toEqual(both(["a"]));
  });

  it("puts counts in words", () => {
    expect([describePresetCount(1, 1), describePresetCount(12, 12), describePresetCount(3, 12)]).toEqual(["1 preset", "12 presets", "3 of 12 presets"]);
  });
});

it("stays open under the tag menu, whose rows are redrawn as they are pressed", () => {
  // Last, as its listener on the page closes the library on a press outside it.
  initializePresetControls();
  el("preset-tags-btn").click();
  document.querySelector<HTMLElement>('.popup-menu [data-tag="lead"]')!.click();
  expect(el("preset-library-popover").classList.contains("open")).toBe(true);
  document.body.click();
  expect(el("preset-library-popover").classList.contains("open")).toBe(false);
});
