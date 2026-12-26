/**
 * The save/create preset modal: its two modes, the fields behind them, and the
 * save itself.
 */

import { postMessage } from "../bridge.js";
import { buildAttachmentsFromPreset } from "../dataLibraries.js";
import { appendLog } from "../logging.js";
import { showNotification } from "../notifications.js";
import { cachePresetInMemory } from "../presets/cache.js";
import { PRESET_FOLDER_ALL_ID } from "./sorting.js";
import { isVirtualPresetFolderId } from "../presets/folders.js";
import { stripLegacyGlobals } from "../presets/sanitize.js";
import { normalizePresetScenes } from "../presetScenes.js";
import { getTagPickerValue, initializeTagPicker, setTagPickerValue } from "../presetTags.js";
import { generateUserPresetId } from "../presetV2.js";
import { clonePreset, getActivePresetForRender, setActivePresetDraft, setActivePresetIsNew, setActivePresetSnapshot, setFocusedMixerPresetId, setPresetDirty, uiState } from "../state.js";
import { renameMixerSlot } from "../mixerStore.js";
import { cachePreset, putLibraryPresetFirst, replaceLibraryPreset, setActivePresetId, setActivePresetSceneId } from "../presetLibraryStore.js";
import type { Preset } from "../types.js";
import { fileSavedPreset, movePresetToFolder, populatePresetFolderSelect } from "./folderControls.js";
import { initPresetModalAdvancedActions, updatePresetModalJson, updatePresetModalReport } from "./inspectModal.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { suggestPresetCopyName } from "./copyName.js";
import { populatePresetDropdown, refilterPresets } from "./filter.js";
import { requestPresetUIRender } from "./refresh.js";
import { isFactoryFolderId } from "./saveFolders.js";
import { waitForPresetSave } from "./saveOutcome.js";
import type { SavePresetMode } from "./savePresetMessage.js";
import { updatePresetActionButtons } from "./toolbar.js";
import { stripGlobalSignalChainForSave, summarizePresetForSaveLog } from "./validate.js";
import { tr } from "../i18n.js";
import { confirmDiscardPresetEdits } from "../unsavedChanges.js";

// Save preset modal helpers: the modal saves the working copy, never an import.
// "details" changes the stored preset's name, folder, tags and description, and leaves its sound alone.
export type SavePresetModalMode = Exclude<SavePresetMode, "import"> | "details";

export function configureSavePresetModalLabels(mode: SavePresetModalMode): void {
  const title = document.getElementById("save-preset-modal-title");
  if (title) {
    title.textContent = mode === "save-as"
      ? tr("presets.savePresetAs")
      : mode === "save-new"
        ? tr("common.savePreset")
        : tr("presets.editDetails");
  }
}

/** The raw JSON, its repair tools and the peak levels are for debugging, and work on the sound. */
export function syncSavePresetDebugTools(mode: SavePresetModalMode): void {
  document.getElementById("save-preset-debug")?.toggleAttribute("hidden", mode === "details" || !isFeatureEnabled(Features.DebugStateCapture));
}

/** Shows the dialog with the name ready to be typed over. */
export function showSavePresetModal(modal: HTMLElement): void {
  modal.style.display = "flex";
  syncSaveButton();
  const nameInput = document.getElementById("preset-name-input") as HTMLInputElement | null;
  nameInput?.focus();
  nameInput?.select();
}

function syncSaveButton(): void {
  const confirmBtn = document.getElementById("save-preset-confirm") as HTMLButtonElement | null;
  const nameInput = document.getElementById("preset-name-input") as HTMLInputElement | null;
  if (confirmBtn) confirmBtn.disabled = !nameInput?.value.trim();
}

export function populateSavePresetModalFields(preset: Preset | null): void {
  const nameInput = document.getElementById("preset-name-input") as HTMLInputElement | null;
  const descriptionInput = document.getElementById("preset-description-input") as HTMLTextAreaElement | null;

  if (nameInput) {
    nameInput.value = preset?.name ?? "";
  }
  if (descriptionInput) {
    descriptionInput.value = preset?.description || "";
  }
  setPresetTagsPickerValue(preset?.tags ?? []);
}

export function openCreatePresetModal(mode: Extract<SavePresetModalMode, "save-as" | "save-new">, sourcePreset: Preset | null): void {
  const modal = document.getElementById("save-preset-modal");
  if (!modal) return;

  delete modal.dataset.editingPresetId;
  modal.dataset.saveMode = mode;
  if (mode === "save-as" && sourcePreset?.id) {
    modal.dataset.sourcePresetId = sourcePreset.id;
  } else {
    delete modal.dataset.sourcePresetId;
  }
  configureSavePresetModalLabels(mode);

  const folderSelect = document.getElementById("preset-folder-select") as HTMLSelectElement | null;
  populatePresetFolderSelect(folderSelect, null);
  populateSavePresetModalFields(mode === "save-as" && sourcePreset
    ? { ...sourcePreset, name: suggestPresetCopyName(sourcePreset.name ?? "", uiState.presets.map((preset) => preset.name ?? "")) }
    : sourcePreset);
  syncSavePresetDebugTools(mode);

  initPresetModalAdvancedActions(modal);
  updatePresetModalJson(sourcePreset);
  updatePresetModalReport([]);
  delete modal.dataset.cleanedPreset;
  delete modal.dataset.stagedDesignedPeak;
  updateSavePresetModalPeakInfo(modal);

  showSavePresetModal(modal);
}

export function openSavePresetModal(): void {
  openCreatePresetModal("save-as", getActivePresetForRender());
}

let answerSaveDialog: ((saved: Promise<string | null> | null) => void) | null = null;

/** The save dialog now open: the id it saved the preset under, or null when it was closed without saving. */
export function waitForSaveDialog(): Promise<string | null> {
  answerSaveDialog?.(null);
  return new Promise((resolve) => {
    answerSaveDialog = resolve;
  });
}

/** Closes the dialog. `saved` is the save it asked for; without one it was cancelled. */
export function closeSavePresetModal(saved: Promise<string | null> | null = null): void {
  answerSaveDialog?.(saved);
  answerSaveDialog = null;
  const modal = document.getElementById("save-preset-modal");
  if (modal) {
    modal.style.display = "none";
    // Clear editing state
    delete modal.dataset.editingPresetId;
    delete modal.dataset.cleanedPreset;
    delete modal.dataset.saveMode;
    delete modal.dataset.sourcePresetId;
    delete modal.dataset.stagedDesignedPeak;
  }
}

/** The real folder the library had open when New was pressed, for the preset it creates. */
let newPresetFolderId: string | null = null;

function resolveNewPresetFolderId(): string {
  const activeFolderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
  return isVirtualPresetFolderId(activeFolderId) || isFactoryFolderId(activeFolderId) ? PRESET_FOLDER_ALL_ID : activeFolderId;
}

/**
 * New: the engine builds the chosen configuration and loads it unsaved, answering with
 * "presetLoaded" marked `created`, which adoptCreatedPreset files in the library.
 */
export async function createDefaultPreset(configuration: "empty" | "basic" = "basic"): Promise<void> {
  if (!(await confirmDiscardPresetEdits())) return;
  newPresetFolderId = resolveNewPresetFolderId();
  postMessage({ type: "newPreset", configuration });
}

/**
 * The engine's new preset has arrived (presetHandlers.ts has made it the active, clean
 * preset): put it first in the library and in the folder that was open, as unsaved.
 */
export function adoptCreatedPreset(preset: Preset): void {
  const folderId = newPresetFolderId ?? resolveNewPresetFolderId();
  newPresetFolderId = null;

  putLibraryPresetFirst(clonePreset(preset));
  refilterPresets();
  if (folderId) {
    movePresetToFolder(preset.id, folderId);
  }
  setActivePresetIsNew(true);
  populatePresetDropdown();
  requestPresetUIRender(clonePreset(preset));
  showNotification(tr("presets.presetCreated"), preset.name);
  updatePresetActionButtons();
}

export function saveCurrentPreset(): void {
  const modal = document.getElementById("save-preset-modal");
  const folderSelect = document.getElementById("preset-folder-select") as HTMLSelectElement | null;
  const nameInput = document.getElementById("preset-name-input") as HTMLInputElement | null;
  const descriptionInput = document.getElementById("preset-description-input") as HTMLTextAreaElement | null;

  const name = nameInput?.value?.trim() || "";
  const description = descriptionInput?.value?.trim() || "";
  const tags = getPresetTagsPickerValue();

  if (!name) {
    showNotification(tr("common.error"), tr("presets.presetNameIsRequired"));
    return;
  }

  // Check if we're editing an existing preset
  const editingPresetId = modal?.dataset.editingPresetId;
  const saveMode = (modal?.dataset.saveMode as SavePresetModalMode | undefined) ?? (editingPresetId ? "overwrite" : "save-as");
  const sourcePresetId = modal?.dataset.sourcePresetId?.trim() || "";

  const selectedFolderId = folderSelect?.value || PRESET_FOLDER_ALL_ID;
  if (saveMode === "details" && editingPresetId) {
    postMessage({ type: "updatePresetDetails", presetId: editingPresetId, name, description, tags });
    fileSavedPreset(editingPresetId, selectedFolderId);
    closeSavePresetModal();
    return;
  }

  const activePreset = getActivePresetForRender();
  const baseAttachments = buildAttachmentsFromPreset(activePreset ?? {} as Preset);
  const includeGlobalFx = false;
  const stagedPeakStr = modal?.dataset.stagedDesignedPeak;
  const stagedDesignedPeak = stagedPeakStr !== undefined ? parseFloat(stagedPeakStr) : undefined;
  let cleanedPreset: Preset | null = null;
  if (modal?.dataset.cleanedPreset) {
    try {
      cleanedPreset = JSON.parse(modal.dataset.cleanedPreset) as Preset;
    } catch {
      cleanedPreset = null;
    }
  }

  if (editingPresetId) {
    // Editing existing preset
    const existingPreset = uiState.presetCache.get(editingPresetId);
    if (existingPreset) {
      // Prefer the live edited preset (draft) as the graph source. For new-preset
      // drafts the cache entry holds the empty initial graph because the "state"
      // broadcast handler only refreshes the cache the first time a preset id is
      // seen — later signal-graph edits live only on activePresetDraft. Using the
      // stale cache here would persist an empty effect graph on the first save.
      const liveSource = activePreset && activePreset.id === editingPresetId ? activePreset : existingPreset;
      const basePreset = stripLegacyGlobals(cleanedPreset ?? liveSource);
      const updatedPreset: Preset = {
        ...basePreset,
        name,
        description,
        tags: tags.length > 0 ? tags : undefined,
        attachments: baseAttachments,
      };
      if (stagedDesignedPeak !== undefined && isFinite(stagedDesignedPeak)) {
        updatedPreset.designedPeakInputDbfs = Math.round(stagedDesignedPeak * 10) / 10;
      }
      const sceneId = normalizePresetScenes(updatedPreset, uiState.activePresetSceneId ?? undefined);
      setActivePresetSceneId(sceneId);
      delete (updatedPreset as Record<string, unknown>).globalSignalChain;

      cachePresetInMemory(updatedPreset);
      // Also persist to disk via the C++ backend
      const savePayload: Record<string, unknown> = {
        type: "savePreset",
        saveMode,
        presetId: updatedPreset.id,
        name: updatedPreset.name,
        category: updatedPreset.category || "User",
        description: updatedPreset.description,
        ...(sceneId ? { sceneId } : {}),
        includeGlobalSignalChain: includeGlobalFx,
        preset: stripGlobalSignalChainForSave(updatedPreset),
      };
      appendLog(`save preset → ${updatedPreset.name} (${summarizePresetForSaveLog(updatedPreset)})`);
      postMessage(savePayload);
      cachePreset(updatedPreset, editingPresetId);
      replaceLibraryPreset(updatedPreset, editingPresetId);
      refilterPresets();
      populatePresetDropdown();
      requestPresetUIRender(clonePreset(updatedPreset));
      fileSavedPreset(editingPresetId, selectedFolderId);
      closeSavePresetModal(waitForPresetSave());
      showNotification(tr("presets.presetUpdated"), name);
      setActivePresetIsNew(false);
      setActivePresetSnapshot(updatedPreset);
      setActivePresetDraft(updatedPreset);
      setPresetDirty(false);
      updatePresetActionButtons();
      return;
    }
  }

  // Creating new preset
  const basePreset = stripLegacyGlobals(cleanedPreset ?? clonePreset(activePreset ?? ({} as Preset)));
  const newPresetId = generateUserPresetId();
  const newPreset: Preset = {
    ...basePreset,
    id: newPresetId,
    name,
    description,
    tags: tags.length > 0 ? tags : undefined,
    attachments: baseAttachments,
  };
  delete (newPreset as Record<string, unknown>).toneSharingOrigin;
  if (stagedDesignedPeak !== undefined && isFinite(stagedDesignedPeak)) {
    newPreset.designedPeakInputDbfs = Math.round(stagedDesignedPeak * 10) / 10;
  }
  const sceneId = normalizePresetScenes(newPreset, uiState.activePresetSceneId ?? undefined);
  setActivePresetSceneId(sceneId);
  delete (newPreset as Record<string, unknown>).globalSignalChain;

  cachePresetInMemory(newPreset);
  // Also persist to disk via the C++ backend
  const savePayload: Record<string, unknown> = {
    type: "savePreset",
    saveMode,
    presetId: newPreset.id,
    name: newPreset.name,
    category: newPreset.category || "User",
    description: newPreset.description,
    ...(saveMode === "save-as" ? { sourcePresetId, requireNewPresetId: true } : {}),
    ...(sceneId ? { sceneId } : {}),
    includeGlobalSignalChain: includeGlobalFx,
    preset: stripGlobalSignalChainForSave(newPreset),
  };
  appendLog(`save preset → ${newPreset.name} (${summarizePresetForSaveLog(newPreset)})`);
  postMessage(savePayload);
  refilterPresets();
  cachePreset(newPreset);
  fileSavedPreset(newPreset.id, selectedFolderId);
  // The engine keeps the slot playing and gives it the new id; the mix here follows at once.
  const previousId = uiState.activePresetId;
  if (previousId) {
    renameMixerSlot(previousId, newPreset.id, newPreset.name);
    if (uiState.focusedMixerPresetId === previousId) setFocusedMixerPresetId(newPreset.id);
  }
  setActivePresetId(newPreset.id);
  populatePresetDropdown();
  requestPresetUIRender(clonePreset(newPreset));
  closeSavePresetModal(waitForPresetSave());
  showNotification(tr("common.presetSaved"), newPreset.name);
  setActivePresetIsNew(false);
  setActivePresetSnapshot(newPreset);
  setActivePresetDraft(newPreset);
  setPresetDirty(false);
  updatePresetActionButtons();
}

/** The engine changed a preset's details: every copy here takes them, and unsaved sound changes stay as they are. */
export function applyPresetDetails(presetId: string, details: Pick<Preset, "name" | "description" | "tags">): void {
  const update = (preset: Preset): Preset => ({ ...preset, ...details });
  const cached = uiState.presetCache.get(presetId);
  if (cached) cachePreset(update(cached), presetId);
  const listed = uiState.presets.find((preset) => preset.id === presetId);
  if (listed) replaceLibraryPreset(update(listed), presetId);
  if (uiState.activePresetId === presetId) {
    if (uiState.activePresetDraft) setActivePresetDraft(update(uiState.activePresetDraft));
    if (uiState.activePresetSnapshot) setActivePresetSnapshot(update(uiState.activePresetSnapshot));
  }
  renameMixerSlot(presetId, presetId, details.name);
  refilterPresets();
  populatePresetDropdown();
  updatePresetActionButtons();
  showNotification(tr("presets.presetUpdated"), details.name);
}

export function getPresetTagsPickerValue(): string[] {
  return getTagPickerValue(document.getElementById("preset-tags-picker"), "preset-tag-chip");
}

export function setPresetTagsPickerValue(tags: string[]): void {
  setTagPickerValue(document.getElementById("preset-tags-picker"), tags, "preset-tag-chip");
}

export function formatPeakDb(value: number | null | undefined): string {
  if (value == null || !isFinite(value)) return "\u2014";
  return `${value.toFixed(1)} dBFS`;
}

export function refreshSavePresetModalPeakInfoIfOpen(): void {
  const modal = document.getElementById("save-preset-modal");
  if (!modal || modal.style.display === "none" || modal.style.display === "") return;
  updateSavePresetModalPeakInfo(modal);
}

export function updateSavePresetModalPeakInfo(modal: HTMLElement): void {
  const rawPeakEl = document.getElementById("preset-modal-raw-peak");
  const designedPeakEl = document.getElementById("preset-modal-designed-peak");

  // Live 10s raw input peak
  const rawPeak = uiState.signalPeakHold?.rawInput.peakDbfs;
  if (rawPeakEl) rawPeakEl.textContent = formatPeakDb(rawPeak ?? null);

  // Staged designed peak takes priority over stored value
  const stagedStr = modal.dataset.stagedDesignedPeak;
  if (stagedStr !== undefined) {
    const staged = parseFloat(stagedStr);
    if (designedPeakEl) designedPeakEl.textContent = formatPeakDb(staged);
    return;
  }

  // Stored designed peak from active preset
  const activePreset = uiState.activePresetId
    ? (uiState.presetCache.get(uiState.activePresetId) ?? uiState.presets.find((p) => p.id === uiState.activePresetId))
    : null;
  const editingId = modal.dataset.editingPresetId;
  const sourcePreset = editingId
    ? (uiState.presetCache.get(editingId) ?? uiState.presets.find((p) => p.id === editingId))
    : activePreset;
  if (designedPeakEl) designedPeakEl.textContent = formatPeakDb(sourcePreset?.designedPeakInputDbfs ?? null);
}

export function initializeSavePresetModal(): void {
  const closeBtn = document.getElementById("save-preset-modal-close");
  const cancelBtn = document.getElementById("save-preset-cancel");
  const confirmBtn = document.getElementById("save-preset-confirm");
  const modal = document.getElementById("save-preset-modal");

  const tagsPicker = document.getElementById("preset-tags-picker");
  if (tagsPicker) {
    initializeTagPicker(tagsPicker, "preset-tag-chip");
  }

  if (closeBtn) {
    closeBtn.addEventListener("click", () => closeSavePresetModal());
  }

  if (cancelBtn) {
    cancelBtn.addEventListener("click", () => closeSavePresetModal());
  }

  if (confirmBtn) {
    confirmBtn.addEventListener("click", () => {
      saveCurrentPreset();
    });
  }

  document.getElementById("preset-name-input")?.addEventListener("input", syncSaveButton);
  document.getElementById("preset-name-input")?.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    confirmBtn?.click();
  });

  if (modal) {
    modal.addEventListener("mousedown", (event) => {
      if (event.target === modal) {
        closeSavePresetModal();
      }
    });
  }

  const applyPeakBtn = document.getElementById("preset-modal-apply-peak");
  if (applyPeakBtn && modal) {
    applyPeakBtn.addEventListener("click", () => {
      const rawPeak = uiState.signalPeakHold?.rawInput.peakDbfs;
      if (rawPeak == null || !isFinite(rawPeak)) {
        showNotification(tr("presets.noPeakDataAvailableYet"));
        return;
      }
      modal.dataset.stagedDesignedPeak = String(rawPeak);
      updateSavePresetModalPeakInfo(modal);
    });
  }
}

export function initializeSaveAsButton(): void {
  document.getElementById("preset-save-as-btn")?.addEventListener("click", openSavePresetModal);
}
