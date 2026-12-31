/**
 * Everything the host says about presets: loads, saves, the library index,
 * folders, favourites, ratings, recents, unsaved changes, setlists and archive sessions.
 */

import { syncControlsFromState } from "../controls.js";
import { appendLog } from "../logging.js";
import { reconcileActiveCompositePreset } from "../multiPresetMixer.js";
import { showNotification } from "../notifications.js";
import { refreshPerformancePads } from "../performancePads.js";
import { refreshPickupMatchGuitars } from "../pickupMatchGlobal.js";
import { adoptCreatedPreset, applyPresetArchiveSessionState, applyPresetFavoritesFromBackend, applyPresetFoldersFromBackend, applyPresetRatingsFromBackend, applyPresetRecentsFromBackend, applySetlistCursorFromBackend, applySetlistsFromBackend, cachePresetInMemory, handlePresetDataMessage, populatePresetDropdown, refilterPresets, refreshPresetCacheEntryFromBackend, renderActivePreset, setFavoriteToggleState, updatePresetActionButtons, updatePresetDropdownSelection } from "../presets.js";
import { normalizePresetScenes } from "../presetScenes.js";
import { migratePresetNodeTypes } from "../presetV2.js";
import { refreshEffectPresetsFlyout } from "../signalPath.js";
import { setFactoryPackEffectPresets } from "../signalPath/effectPresets.js";
import { markNodeParamsPanelStale } from "../signalPath/paramsPanel.js";
import { applyEnginePresetDirty, clonePreset, setActivePresetDraft, setActivePresetIsNew, setActivePresetSnapshot, setPresetDirty, uiState } from "../state.js";
import { setMixerSlots } from "../mixerStore.js";
import { cachePreset, markPresetStored, putLibraryPresetFirst, setActivePresetId, setActivePresetSceneId, setLibraryPresets, setPresetLoadingId, setStoredPresetIds } from "../presetLibraryStore.js";
import type { Preset, PresetFolder, Setlist, StoredEffectPreset } from "../types.js";
import { markIgnoreNextStatePreset } from "./echoGuard.js";
import { normalizePresetResources } from "./normalize.js";
import { takePendingSharedPresetHydration } from "./sharedSync.js";
import { onPresetLoadedDuringPreview } from "../toneSharingPanel/preview.js";
import type { IncomingPayload } from "./types.js";
import { tr } from "../i18n.js";
import { applyPresetDetails } from "../presets/saveModal.js";
import { notePresetSaveAnswer } from "../presets/saveOutcome.js";
import { notePresetContents } from "../presets/search.js";

/**
 * The engine has a (possibly) different active preset: a load, a scene switch or a scene edit
 * (the engine owns those and answers each with this), a new preset (`created`), a setlist
 * step. Its copy replaces the UI's draft.
 */
export function onPresetLoaded(payload: IncomingPayload): void {
  const loaded = payload as { preset?: Preset; sceneId?: string; created?: boolean; activePresetDirty?: boolean };
  const preset = loaded.preset;
  if (preset) {
    // Clear loading state before re-rendering — the re-render below removes
    // all loading classes and overlays baked into the DOM by the render functions.
    setPresetLoadingId(null);
    migratePresetNodeTypes(preset);
    normalizePresetResources(preset);
    const presetChanged = uiState.activePresetId !== preset.id;
    const created = loaded.created === true;
    const preserveNewDraft = created || Boolean(uiState.activePresetIsNew && !presetChanged);
    setActivePresetSceneId(normalizePresetScenes(preset, loaded.sceneId ?? uiState.activePresetSceneId ?? undefined));
    setActivePresetId(preset.id);
    setActivePresetIsNew(preserveNewDraft);
    cachePreset(clonePreset(preset));
    setActivePresetSnapshot(preset);
    setActivePresetDraft(preset);
    applyEnginePresetDirty(loaded.activePresetDirty, presetChanged);
    setFavoriteToggleState(preset.id);
    updatePresetDropdownSelection();
    if (created) {
      adoptCreatedPreset(preset);
    }
    // The engine's copy may differ from what the open effect panel shows (a reload of the same
    // preset discarding edits), and the chain's re-render keeps that panel unless told.
    markNodeParamsPanelStale();
    onPresetLoadedDuringPreview(preset.id);
  }
  const activePresetIds = (payload as { activePresetIds?: string[] }).activePresetIds;
  if (Array.isArray(activePresetIds)) {
    setMixerSlots(activePresetIds);
    reconcileActiveCompositePreset(); // a setlist step or program change reports the new mixer here, not via "state"
  }
  const parameters = (payload as { parameters?: Record<string, unknown> }).parameters;
  if (parameters) {
    uiState.parameters = {
      values: Array.isArray((parameters as { parameters?: unknown }).parameters)
        ? ((parameters as { parameters: [] }).parameters as [])
        : uiState.parameters.values,
    };
  }
  renderActivePreset();
  // renderActivePreset has just drawn the chain.
  refreshPerformancePads({ signalPath: false });
  syncControlsFromState();
  updatePresetActionButtons();
  window.dispatchEvent(new CustomEvent("activePresetShown"));
}

/**
 * The engine's unsaved-changes flag moved. It compares its working copy with the preset as
 * loaded or saved, so it is the word on the matter: an edit put back clears it here too.
 */
export function onPresetDirtyChanged(payload: IncomingPayload): void {
  setPresetDirty((payload as { dirty?: boolean }).dirty === true);
}

/** The engine's recently-played list changed, or was asked for ("getPresetRecents"). */
export function onPresetRecents(payload: IncomingPayload): void {
  applyPresetRecentsFromBackend((payload as { presetIds?: unknown }).presetIds);
}

export function onPresetExportSaved(payload: IncomingPayload): void {
  const info = payload as { path?: string; warnings?: unknown };
  showNotification(tr("common.presetExported"), info.path ?? "");
  // What exportPresetArchive left out: a preset it could not find, a model or IR it could not read,
  // an effect preset whose model, IR or blend the archive could not carry.
  for (const warning of Array.isArray(info.warnings) ? info.warnings : []) {
    if (typeof warning === "string" && warning.length > 0) {
      showNotification(tr("common.exportWarning"), warning);
    }
  }
}

export function onPresetExportFailed(payload: IncomingPayload): void {
  const info = payload as { message?: string; canceled?: boolean };
  if (info.canceled) return;
  showNotification(tr("presets.presetExportFailed"), info.message ?? "");
}

export function onPresetSaved(payload: IncomingPayload): void {
  const savedPreset = (payload as { preset?: Preset }).preset;
  appendLog(
    `preset saved ← ${savedPreset?.name ?? "unknown"} `
    + `(graphNodes=${savedPreset?.graph?.nodes?.length ?? 0}, scenes=${savedPreset?.scenes?.length ?? 0})`,
  );
  if (savedPreset) {
    notePresetContents(savedPreset.id, (payload as { contents?: string[] }).contents);
    normalizePresetResources(savedPreset);
    markPresetStored(savedPreset.id);
    setActivePresetSceneId(normalizePresetScenes(savedPreset, (payload as { sceneId?: string }).sceneId ?? uiState.activePresetSceneId ?? undefined));
    cachePresetInMemory(savedPreset);
    setActivePresetId(savedPreset.id);
    setActivePresetIsNew(false);
    cachePreset(clonePreset(savedPreset));
    setActivePresetSnapshot(savedPreset);
    setActivePresetDraft(savedPreset);
    setPresetDirty(false);
    if (!uiState.presets.some((p) => p.id === savedPreset.id)) {
      putLibraryPresetFirst(clonePreset(savedPreset));
      refilterPresets();
      populatePresetDropdown();
    }
    renderActivePreset();
    updatePresetDropdownSelection();
    markIgnoreNextStatePreset(savedPreset.id);
  }
  showNotification(tr("common.presetSaved"), (payload as { path?: string }).path ?? savedPreset?.name ?? "");
  notePresetSaveAnswer(savedPreset?.id ?? uiState.activePresetId);
}

/**
 * An import's save (`savePreset` with `saveMode` "import") is in the library: a preset archive,
 * a pack or the Tone Builder stocking it. The preset playing did not change, so unlike a
 * `presetSaved` this leaves the active id, the draft, the dirty flag and the echo guard alone:
 * a pack of fifty presets must not flip the active preset fifty times, nor arm the guard
 * against the state the import's closing `loadPreset` brings. The library's copy is replaced
 * with the preset as the engine stored it, and listed if the import did not list it already.
 */
export function onPresetImported(payload: IncomingPayload): void {
  const preset = (payload as { preset?: Preset }).preset;
  if (!preset) {
    return;
  }
  appendLog(`preset imported ← ${preset.name} (graphNodes=${preset.graph?.nodes?.length ?? 0}, scenes=${preset.scenes?.length ?? 0})`);
  notePresetContents(preset.id, (payload as { contents?: string[] }).contents);
  normalizePresetResources(preset);
  markPresetStored(preset.id);
  cachePresetInMemory(preset);
  cachePreset(clonePreset(preset));
}

export function onPresetArchiveSessionStarted(payload: IncomingPayload): void {
  const sessionPayload = payload as { active?: boolean; archiveName?: string; archiveKey?: string; presetCount?: number };
  applyPresetArchiveSessionState({
    active: Boolean(sessionPayload.active),
    archiveName: sessionPayload.archiveName,
    archiveKey: sessionPayload.archiveKey,
    presetCount: sessionPayload.presetCount,
  });
  renderActivePreset();
  updatePresetActionButtons();
  showNotification(tr("presets.presetArchiveSessionStarted"), sessionPayload.archiveName ?? "");
}

export function onPresetArchiveSessionEnded(): void {
  applyPresetArchiveSessionState({ active: false });
  renderActivePreset();
  updatePresetActionButtons();
  showNotification(tr("presets.presetArchiveSessionEnded"));
}

export function onPresetArchiveSessionFailed(payload: IncomingPayload): void {
  showNotification(tr("presets.presetArchiveSessionFailed"), (payload as { message?: string }).message ?? "");
}

/** A preset's name, tags or description changed; its sound did not. */
export function onPresetDetailsUpdated(payload: IncomingPayload): void {
  const details = payload as { presetId?: string; name?: string; description?: string; tags?: string[] };
  if (!details.presetId || typeof details.name !== "string") return;
  applyPresetDetails(details.presetId, { name: details.name, description: details.description ?? "", tags: details.tags ?? [] });
}

export function onPresetList(payload: IncomingPayload): void {
  const presetListPayload = payload as { presets?: Array<{ id: string; name: string; category?: string; source?: string; tags?: string[]; description?: string; contents?: string[] }> };
  if (Array.isArray(presetListPayload.presets)) {
    appendLog(`preset list received ← ${presetListPayload.presets.length} presets`);
    const cachedBeforeUpdate = new Set(uiState.presetCache.keys());
    const nextPresets: Preset[] = [];
    for (const p of presetListPayload.presets) {
      const incomingCategory = p.category ?? "Factory";
      const existingCached = uiState.presetCache.get(p.id);
      // What the library filters and searches on comes with the list, so it is known for a preset
      // whose body has never been read.
      const listed = {
        name: p.name,
        category: incomingCategory,
        source: p.source,
        ...(Array.isArray(p.tags) ? { tags: p.tags } : {}),
        ...(typeof p.description === "string" ? { description: p.description } : {}),
      };
      const nextPreset: Preset = existingCached ? { ...existingCached, ...listed } : { id: p.id, ...listed } as Preset;
      cachePreset(nextPreset, p.id);
      notePresetContents(p.id, p.contents);
      nextPresets.push(nextPreset);
    }
    setLibraryPresets(nextPresets);
    setStoredPresetIds(nextPresets.map((entry) => entry.id));
    // A new preset stays this UI's own, and listed, until it is saved.
    const unsaved = uiState.activePresetIsNew && uiState.activePresetId ? uiState.presetCache.get(uiState.activePresetId) : undefined;
    if (unsaved && !nextPresets.some((entry) => entry.id === unsaved.id)) {
      putLibraryPresetFirst(unsaved);
    }
    // The list also arrives unasked (after a delete, or another instance's change), so keep
    // the folder, tags and search the library is showing rather than listing everything.
    refilterPresets();
    populatePresetDropdown();
    renderActivePreset();

    if (takePendingSharedPresetHydration()) {
      presetListPayload.presets.forEach((presetSummary) => {
        if (cachedBeforeUpdate.has(presetSummary.id)) {
          refreshPresetCacheEntryFromBackend(presetSummary.id);
        }
      });
    }
  }
}

export function onPresetData(payload: IncomingPayload): void {
  const presetPayload = payload as { preset?: Preset };
  if (presetPayload.preset) {
    migratePresetNodeTypes(presetPayload.preset);
    normalizePresetResources(presetPayload.preset);
    normalizePresetScenes(presetPayload.preset);
    handlePresetDataMessage(presetPayload.preset, (payload as { requestId?: string }).requestId);
  }
}

export function onPresetFolders(payload: IncomingPayload): void {
  const foldersPayload = payload as { folders?: PresetFolder[]; activeFolderId?: string | null };
  applyPresetFoldersFromBackend(foldersPayload.folders ?? [], foldersPayload.activeFolderId ?? null);
}

export function onPresetFavorites(payload: IncomingPayload): void {
  const favoritesPayload = payload as { favorites?: string[] };
  applyPresetFavoritesFromBackend(Array.isArray(favoritesPayload.favorites) ? favoritesPayload.favorites : []);
}

export function onPresetRatings(payload: IncomingPayload): void {
  const ratingsPayload = payload as { ratings?: Record<string, number> };
  applyPresetRatingsFromBackend(ratingsPayload.ratings ?? {});
}

export function onSetlists(payload: IncomingPayload): void {
  const setlistsPayload = payload as { setlists?: Setlist[]; activeSetlistId?: string | null; cursorIndex?: number };
  applySetlistsFromBackend(setlistsPayload.setlists ?? [], setlistsPayload.activeSetlistId ?? null, setlistsPayload.cursorIndex);
  refreshPerformancePads();
}

export function onEffectPresets(payload: IncomingPayload): void {
  const effectPresetsPayload = payload as {
    byEffectType?: Record<string, StoredEffectPreset[]>;
    factoryByEffectType?: Record<string, StoredEffectPreset[]>;
  };
  uiState.effectPresets = effectPresetsPayload.byEffectType ?? {};
  setFactoryPackEffectPresets(effectPresetsPayload.factoryByEffectType ?? {});
  // The backend re-broadcasts after each save/delete. Only the presets flyout and the global
  // Pickup Match's guitar list show the list; re-rendering the params panel too would rebuild
  // the button the flyout hangs from.
  refreshEffectPresetsFlyout();
  refreshPickupMatchGuitars();
}

export function onSetlistCursorChanged(payload: IncomingPayload): void {
  const cursorPayload = payload as { cursorIndex?: number; presetId?: string; activeSetlistId?: string };
  if (typeof cursorPayload.cursorIndex === "number") {
    applySetlistCursorFromBackend(cursorPayload.cursorIndex, cursorPayload.presetId, cursorPayload.activeSetlistId);
    refreshPerformancePads();
  }
}
