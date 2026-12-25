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
import { getRecentPresets, loadFavoritePresetIds } from "../presets/favorites.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { collectPresetIds, findFolderById, getPresetFolderPaths, isVirtualPresetFolderId } from "../presets/folders.js";
import { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID, sortPresetsAlphabetically } from "../presets/sorting.js";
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
  filterPresets(presetSearchElement?.value ?? "");
}

/** Which folder, tags and source to filter by, for a view that keeps its own (Tones' Your Presets). */
export interface PresetFilterScope {
  folderId?: string | null;
  tags?: ReadonlySet<string>;
  source?: PresetSourceFilter;
}

/**
 * The presets a folder, a source filter, a set of tags and a search leave. With no scope it is
 * the preset popover's own folder and tag chips, plus the persisted source filter.
 */
export function getFilteredPresets(query: string, scope: PresetFilterScope = {}): Preset[] {
  const activeFolderId = (scope.folderId !== undefined ? scope.folderId : uiState.activePresetFolderId) ?? PRESET_FOLDER_ALL_ID;
  const tagFilters = scope.tags ?? activeTagFilters;
  const sourceFilter = scope.source ?? getPresetSourceFilter();
  const preserveOrder = activeFolderId === PRESET_FOLDER_RECENTS_ID;
  let basePresets = uiState.presets.slice();

  if (activeFolderId === PRESET_FOLDER_FAVORITES_ID) {
    const favorites = loadFavoritePresetIds();
    basePresets = basePresets.filter((preset) => favorites.has(preset.id));
  }

  if (activeFolderId === PRESET_FOLDER_RECENTS_ID) {
    basePresets = getRecentPresets();
  }

  // Full preset bodies (e.g. from recents) may not carry source; the engine's library index does.
  const factoryIds = new Set(uiState.presets.filter((preset) => preset.source === "factory").map((preset) => preset.id));
  const isFactoryPreset = (preset: Preset): boolean => preset.source === "factory" || factoryIds.has(preset.id);

  if (!isFeatureEnabled(Features.FactoryPresetPacks)) {
    basePresets = basePresets.filter((preset) => !isFactoryPreset(preset));
  }

  if (sourceFilter === "user") {
    basePresets = basePresets.filter((preset) => !isFactoryPreset(preset));
  } else if (sourceFilter === "factory") {
    basePresets = basePresets.filter((preset) => isFactoryPreset(preset));
  }

  if (!isVirtualPresetFolderId(activeFolderId)) {
    const folder = findFolderById(uiState.presetFolders ?? [], activeFolderId);
    if (folder) {
      const allowedIds = collectPresetIds(folder);
      basePresets = basePresets.filter((preset) => allowedIds.has(preset.id));
    }
  }

  if (tagFilters.size > 0) {
    basePresets = basePresets.filter((preset) => {
      const presetTags = preset.tags ?? [];
      return Array.from(tagFilters).every((tag) => presetTags.includes(tag));
    });
  }

  const words = presetSearchWords(query);
  if (words.length > 0) {
    const folders = getPresetFolderPaths();
    basePresets = basePresets.filter((preset) => presetMatchesSearch({
      name: preset.name,
      description: preset.description,
      tags: preset.tags,
      folder: folders.get(preset.id),
      contents: getPresetContents(preset.id),
    }, words));
  }

  return preserveOrder ? basePresets : sortPresetsAlphabetically(basePresets);
}

/** Re-applies the folder, tag and search filter to the list, without redrawing. */
export function refilterPresets(): void {
  setFilteredPresets(getFilteredPresets(presetSearchElement?.value ?? ""));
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
