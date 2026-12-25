/**
 * The filtered preset set — folder, tags and the search box — and the small
 * redraws that follow from it: the chooser label and the active preset.
 *
 * These lived in library.ts with the renderer. The modules that act on presets
 * (load, save, the popover, folders, setlists) refilter and redraw after they
 * change something, and library.ts imports several of them to bind its rows, so
 * reaching for these through library.ts tied them all into one import cycle.
 * The full redraw is requested through presets/refresh.ts instead.
 */

import { getAppSetting, updateAppSetting } from "../appSettingsStore.js";
import { getPresetRating, getRecentPresets, loadFavoritePresetIds } from "../presets/favorites.js";
import { collectPresetIds, findFolderById, getPresetFolderPaths, isVirtualPresetFolderId } from "../presets/folders.js";
import { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID, normalizePresetSort, sortPresets, type PresetSort } from "../presets/sorting.js";
import { getActivePresetForRender, uiState } from "../state.js";
import { setFilteredPresets } from "../presetLibraryStore.js";
import type { Preset } from "../types.js";
import { renderMixerPanel } from "../views.js";
import { presetChooserLabel, presetSearchElement } from "./dom.js";
import { requestPresetUIRender } from "./refresh.js";
import { getPresetContents, presetMatchesSearch, presetSearchWords } from "./search.js";
import { AppSetting } from "../generated/appConfig.js";
import { tr } from "../i18n.js";

export type PresetSourceFilter = "all" | "user" | "factory";

/** Persisted app setting key shared between the control bar chooser, Your Presets and Nano Q. */
export const PRESET_SOURCE_FILTER_SETTING = AppSetting.presetsSourceFilter;

export const activeTagFilters = new Set<string>();

export function normalizePresetSourceFilter(value: unknown): PresetSourceFilter {
  if (typeof value === "string") {
    const normalized = value.trim().toLowerCase();
    if (normalized === "user" || normalized === "factory") {
      return normalized;
    }
  }
  return "all";
}

export function getPresetSourceFilter(): PresetSourceFilter {
  return normalizePresetSourceFilter(getAppSetting(PRESET_SOURCE_FILTER_SETTING));
}

export function setPresetSourceFilter(filter: PresetSourceFilter): void {
  const next = normalizePresetSourceFilter(filter);
  if (getPresetSourceFilter() === next) {
    return;
  }
  updateAppSetting(PRESET_SOURCE_FILTER_SETTING, next);
  filterPresets(getPresetSearch());
}

export function getPresetSort(): PresetSort {
  return normalizePresetSort(getAppSetting(AppSetting.presetsSort));
}

export function setPresetSort(sort: PresetSort): void {
  if (getPresetSort() === sort) {
    return;
  }
  updateAppSetting(AppSetting.presetsSort, sort);
  filterPresets(getPresetSearch());
}

/** What is being searched for. The library's own box holds it, whichever list it was typed in. */
export function getPresetSearch(): string {
  return presetSearchElement?.value ?? "";
}

export function setPresetSearch(query: string): void {
  if (presetSearchElement && presetSearchElement.value !== query) {
    presetSearchElement.value = query;
  }
  filterPresets(query);
}

/** Which presets are the factory ones: a full body (from Recents, say) may not carry its source. */
function factoryPresetTest(): (preset: Preset) => boolean {
  const factoryIds = new Set(uiState.presets.filter((preset) => preset.source === "factory").map((preset) => preset.id));
  return (preset) => preset.source === "factory" || factoryIds.has(preset.id);
}

/** Whether the source filter leaves a preset in. */
function sourceTest(): (preset: Preset) => boolean {
  const isFactoryPreset = factoryPresetTest();
  const source = getPresetSourceFilter();
  return (preset) => source === "all" || isFactoryPreset(preset) === (source === "factory");
}

/** The presets the open folder and the source filter leave, before any tag or search, in no order. */
export function getPresetsInFolder(folderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID): Preset[] {
  let presets = folderId === PRESET_FOLDER_RECENTS_ID ? getRecentPresets() : uiState.presets;

  if (folderId === PRESET_FOLDER_FAVORITES_ID) {
    const favorites = loadFavoritePresetIds();
    presets = presets.filter((preset) => favorites.has(preset.id));
  }
  if (!isVirtualPresetFolderId(folderId)) {
    const folder = findFolderById(uiState.presetFolders ?? [], folderId);
    if (folder) {
      const allowedIds = collectPresetIds(folder);
      presets = presets.filter((preset) => allowedIds.has(preset.id));
    }
  }
  return presets.filter(sourceTest());
}

/** Answers how many presets a folder lists, its subfolders' included. One pass over the library for them all. */
export function createPresetFolderCounter(): (folderId: string) => number {
  const inSource = sourceTest();
  const listed = new Set(uiState.presets.filter(inSource).map((preset) => preset.id));
  const count = (ids: Iterable<string>): number => {
    let found = 0;
    for (const id of ids) if (listed.has(id)) found += 1;
    return found;
  };
  return (folderId) => {
    if (folderId === PRESET_FOLDER_ALL_ID) return listed.size;
    if (folderId === PRESET_FOLDER_FAVORITES_ID) return count(loadFavoritePresetIds());
    if (folderId === PRESET_FOLDER_RECENTS_ID) return getRecentPresets().filter(inSource).length;
    const folder = findFolderById(uiState.presetFolders ?? [], folderId);
    return folder ? count(collectPresetIds(folder)) : 0;
  };
}

/** The presets the open folder, the source filter, the tags and a search leave, in the chosen order. */
export function getFilteredPresets(query: string, folderId?: string): Preset[] {
  let presets = getPresetsInFolder(folderId);

  if (activeTagFilters.size > 0) {
    const wanted = Array.from(activeTagFilters);
    presets = presets.filter((preset) => wanted.every((tag) => preset.tags?.includes(tag)));
  }

  const words = presetSearchWords(query);
  if (words.length > 0) {
    const folders = getPresetFolderPaths();
    presets = presets.filter((preset) => presetMatchesSearch({
      name: preset.name,
      description: preset.description,
      tags: preset.tags,
      folder: folders.get(preset.id),
      contents: getPresetContents(preset.id),
    }, words));
  }

  return sortPresets(presets, getPresetSort(), getPresetRating, (folderId ?? uiState.activePresetFolderId) === PRESET_FOLDER_RECENTS_ID);
}

/**
 * What Previous and Next step through: the list as it is shown. Recents is stepped through as the
 * whole library: each load reorders it, so Next would go to and fro between two presets. With an
 * empty list they step through every preset, so the buttons always do something.
 */
export function getSteppedPresets(): Preset[] {
  const shown = uiState.activePresetFolderId === PRESET_FOLDER_RECENTS_ID ? getFilteredPresets(getPresetSearch(), PRESET_FOLDER_ALL_ID) : uiState.filteredPresets;
  return shown.length > 0 ? shown : sortPresets(uiState.presets, getPresetSort(), getPresetRating, false);
}

/** Re-applies the folder, tag and search filter to the list, without redrawing. */
export function refilterPresets(): void {
  setFilteredPresets(getFilteredPresets(getPresetSearch()));
}

export function renderActivePreset(): void {
  const active = getActivePresetForRender();
  requestPresetUIRender(active);
  renderMixerPanel();
}

export function filterPresets(query: string): void {
  setFilteredPresets(getFilteredPresets(query));
  requestPresetUIRender(uiState.presetCache.get(uiState.activePresetId ?? "") ?? null);
}

export function populatePresetDropdown(): void {
  updatePresetDropdownSelection();
}

export function updatePresetDropdownSelection(): void {
  if (!presetChooserLabel) return;
  const preset = uiState.presetCache.get(uiState.activePresetId ?? "") ?? null;
  presetChooserLabel.textContent = preset?.name ?? tr("presets.selectPreset");
}
