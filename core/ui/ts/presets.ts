/**
 * Presets — the entry point, and the public surface the rest of the UI imports.
 *
 * The work is in ./presets/, one module per part of the feature. This file starts
 * the library up and re-exports what other panels need, so a caller never has to
 * know which module a given preset operation happens to live in.
 */

import { postMessage } from "./bridge.js";
import { REMOTE_BASE_URL, getDefaultPresets, initializeDataLibraries } from "./dataLibraries.js";
import { presetSearchElement } from "./presets/dom.js";
import { setFavoriteToggleState } from "./presets/favorites.js";
import { ensurePresetFolders } from "./presets/folders.js";
import { getFilteredPresets, populatePresetDropdown, updatePresetDropdownSelection } from "./presets/filter.js";
import { renderPresetUI } from "./presets/library.js";
import { loadPresetIndex } from "./presets/load.js";
import "./presets/saveEdits.js";
import { ensureSetlists } from "./presets/setlists.js";
import { uiState } from "./state.js";
import { resetLibrary, setFilteredPresets } from "./presetLibraryStore.js";

export { deleteCurrentPreset, deletePresetFromBackend, initializePresetActionButtons, openEditPresetModal, saveOverwriteCurrentPreset } from "./presets/actions.js";
export { initializePresetControls, selectNextPreset, selectPreviousPreset } from "./presets/controls.js";
export { beginPresetDrag, registerPresetDropZone } from "./presets/drag.js";
export { setFavoriteToggleState } from "./presets/favorites.js";
export { applyPresetFoldersFromBackend } from "./presets/folderControls.js";
export { PRESET_SOURCE_FILTER_SETTING, filterPresets, populatePresetDropdown, refilterPresets, renderActivePreset, updatePresetDropdownSelection } from "./presets/filter.js";
export { initializePresetTagFilterBar } from "./presets/library.js";
export { applyPresetFromLibrary, bindLoadButtons, loadIRFromPath, loadModelFromPath, loadPresetIndex, requestSignalPathTest } from "./presets/load.js";
export { openPresetChooserForSelection, syncPresetLibraryFeatureVisibility } from "./presets/popover.js";
export { applyPresetFavoritesFromBackend, applyPresetRatingsFromBackend, applyPresetRecentsFromAppSettings, applyPresetRecentsFromBackend } from "./presets/recents.js";
export { isUserPreset, updatePresetActionButtons } from "./presets/toolbar.js";
export { adoptCreatedPreset, closeSavePresetModal, createDefaultPreset, initializeSaveAsButton, initializeSavePresetModal, openSavePresetModal, refreshSavePresetModalPeakInfoIfOpen, saveCurrentPreset } from "./presets/saveModal.js";
export { applySetlistCursorFromBackend, applySetlistsFromBackend, assignPresetToActiveSetlistSlot, clearActiveSetlistSlot, createSetlist, deleteActiveSetlist, isOnlyPlayingPreset, moveSetlistSlot, setActiveSetlist, updateActiveSetlistDetails } from "./presets/setlists.js";

export { handlePresetDataMessage, refreshPresetCacheEntryFromBackend, rejectPendingPresetRequest } from "./presets/fetch.js";
export { cachePresetInMemory } from "./presets/cache.js";
export { applyPresetArchiveSessionState, sanitizePresetForArchive } from "./presets/sanitize.js";
export { buildPresetArchiveBlob, buildToneSharingPresetArchiveBlobs, handleDroppedPresetPack, importGeneratedPack, importPackWithConfirmation, importPresetArchive, resolveImportedPresetName, startPresetArchiveSessionFromFile } from "./presets/archive.js";

export async function initializePresets(): Promise<void> {
  await initializeDataLibraries();

  if (REMOTE_BASE_URL) {
    await loadPresetIndex();
  } else if (uiState.presets.length === 0) {
    const basePresets = getDefaultPresets();
    resetLibrary(basePresets);
    renderPresetUI(uiState.presetCache.get(uiState.activePresetId ?? "") ?? null);
  }

  ensurePresetFolders(false);  // Don't persist — backend response will arrive with saved data
  ensureSetlists();
  setFilteredPresets(getFilteredPresets(presetSearchElement?.value ?? ""));
  renderPresetUI(uiState.presetCache.get(uiState.activePresetId ?? "") ?? null);
  updatePresetDropdownSelection();
  setFavoriteToggleState(uiState.activePresetId);

  populatePresetDropdown();
}

/**
 * Tier-2 startup requests: sent once after the initial `state` message renders
 * the active signal chain so preset/library queries never block first paint.
 */
export function requestPresetLibraryStartupData(): void {
  postMessage({ type: "getPresetList" });
  postMessage({ type: "getPresetFolders" });
  postMessage({ type: "getPresetFavorites" });
  postMessage({ type: "getPresetRatings" });
  // The engine keeps the recently-played list, and re-sends it whenever it changes.
  postMessage({ type: "getPresetRecents" });
  postMessage({ type: "getSetlists" });
  postMessage({ type: "getEffectPresets" });
}
