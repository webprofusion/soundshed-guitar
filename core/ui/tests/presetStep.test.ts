/** Previous and Next step through the preset list as it is shown. */
import { beforeEach, expect, it, vi } from "vitest";

const load = vi.hoisted(() => vi.fn());
vi.mock("../ts/presets/load.js", async (original) => ({ ...(await original<object>()), applyPresetFromLibrary: load }));

// The filter reads the search from the library's own box.
document.body.innerHTML = '<input id="preset-search">';
const { selectNextPreset, selectPreviousPreset } = await import("../ts/presets/controls.js");
const { setPresetSearch } = await import("../ts/presets/filter.js");
const { PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } = await import("../ts/presets/sorting.js");
const { uiState } = await import("../ts/state.js");

beforeEach(() => {
  load.mockReset();
  uiState.presets = ["a", "b", "c", "d"].map((id) => ({ id, name: id }));
  uiState.presetFavorites = new Set(["b", "d"]);
  uiState.uiSettings = { zoom: 1, presetRecents: ["b", "a"] };
  uiState.activePresetFolderId = null;
  uiState.activePresetId = "b";
  setPresetSearch("");
});

async function steps(): Promise<unknown[]> {
  await selectNextPreset();
  await selectPreviousPreset();
  return load.mock.calls.map(([id]) => id);
}

it("goes to the neighbours, and round the ends", async () => {
  expect(await steps()).toEqual(["c", "a"]);
  load.mockReset();
  uiState.activePresetId = "d";
  expect(await steps()).toEqual(["a", "c"]);
});

it("stays in the open folder, and enters it from outside at either end", async () => {
  uiState.activePresetFolderId = PRESET_FOLDER_FAVORITES_ID;
  uiState.activePresetId = "a";
  setPresetSearch("");
  expect(await steps()).toEqual(["b", "d"]);
});

it("steps through the library with Recents open, which each load reorders", async () => {
  uiState.activePresetFolderId = PRESET_FOLDER_RECENTS_ID;
  setPresetSearch("");
  expect(uiState.filteredPresets.map((preset) => preset.id)).toEqual(["b", "a"]);
  expect(await steps()).toEqual(["c", "a"]);
});

it("steps through every preset when the list is empty", async () => {
  setPresetSearch("nothing like it");
  expect(await steps()).toEqual(["c", "a"]);
});
