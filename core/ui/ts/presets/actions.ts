/**
 * What can be done to the preset that is currently loaded — overwrite, edit,
 * delete, publish — and the toolbar state that says which of those are allowed.
 *
 * A factory preset cannot be modified in place, so most of these first check
 * whether the active preset is the user's own.
 */

import { postMessage } from "../bridge.js";
import { buildAttachmentsFromPreset } from "../dataLibraries.js";
import { showConfirm } from "../dialogs.js";
import { switchMainPanel } from "../navigation.js";
import { showNotification } from "../notifications.js";
import { exportCurrentPresetArchive, exportPresetArchiveSession, getToneSharingOriginMetadata, importPackWithConfirmation } from "../presets/archive.js";
import { cachePresetInMemory } from "../presets/cache.js";
import { presetSearchElement } from "../presets/dom.js";
import { isPresetFavorite, setPresetFavorite } from "../presets/favorites.js";
import { removePresetFromFolders } from "../presets/folders.js";
import { requestPresetUIRender, setPresetLibraryRefresher } from "../presets/refresh.js";
import { clonePreset, getActivePresetForRender, setActivePresetDraft, setActivePresetIsNew, setActivePresetSnapshot, setPresetDirty, uiState } from "../state.js";
import { cachePreset, removeLibraryPresets, replaceLibraryPreset, setActivePresetId, setFilteredPresets } from "../presetLibraryStore.js";
import { isToneSharingSignedIn, openToneSharingPublishPresetModal, openToneSharingSignInModal } from "../toneSharingPanel.js";
import type { Preset } from "../types.js";
import { populatePresetFolderSelect } from "./folderControls.js";
import { initPresetModalAdvancedActions, initPresetModalTabs, setPresetModalActiveTab, updatePresetModalJson, updatePresetModalReport } from "./inspectModal.js";
import { getFilteredPresets, populatePresetDropdown, renderActivePreset, updatePresetDropdownSelection } from "./filter.js";
import { applyPresetFromLibrary } from "./load.js";
import { closePresetExtraActionsMenu, togglePresetExtraActionsMenu } from "./popover.js";
import { configureSavePresetModalLabels, openSavePresetModal, populateSavePresetModalFields, resolvePresetModalFolderId, updateSavePresetModalPeakInfo, waitForSaveDialog } from "./saveModal.js";
import { waitForPresetSave } from "./saveOutcome.js";
import { initializeNewPresetMenu } from "./newPresetMenu.js";
import { canModifyPreset, isActivePresetNewDraft, updatePresetActionButtons } from "./toolbar.js";
import { stripGlobalSignalChainForSave } from "./validate.js";
import { tr } from "../i18n.js";

export function openPublishPresetFlow(): void {
  const activePreset = uiState.presetCache.get(uiState.activePresetId ?? "") ?? null;
  if (!activePreset) {
    showNotification(tr("common.noPreset"), tr("toneSharing.selectAPresetToPublish"));
    return;
  }

  const toneSharingOrigin = getToneSharingOriginMetadata(activePreset);
  if (toneSharingOrigin?.republishBlocked) {
    showNotification(tr("presets.saveAsFirst"), tr("presets.importedToneSharingPresetsNeed"));
    return;
  }

  if (!isToneSharingSignedIn()) {
    switchMainPanel("tones-community");
    openToneSharingSignInModal();
    return;
  }

  openToneSharingPublishPresetModal(activePreset.name ?? "", activePreset.description ?? "");
}

// Delete preset via backend storage
export function deletePresetFromBackend(presetId: string): boolean {
  if (!presetId) return false;
  postMessage({ type: "deletePreset", presetId });
  return true;
}

// Delete current preset
export async function deleteCurrentPreset(): Promise<void> {
  const activePresetId = uiState.activePresetId;
  if (!activePresetId) {
    showNotification(tr("common.error"), tr("presets.noPresetSelected"));
    return;
  }

  if (!canModifyPreset(activePresetId)) {
    showNotification(tr("common.error"), tr("presets.cannotDeleteFactoryPresets"));
    return;
  }

  const preset = uiState.presetCache.get(activePresetId);
  const presetName = preset?.name ?? tr("common.unknown");

  const confirmed = await showConfirm(tr("presets.areYouSureYouWant", { presetName }), tr("common.deletePreset"));
  if (!confirmed) {
    return;
  }

  if (deletePresetFromBackend(activePresetId)) {
    // Remove from UI state
    removeLibraryPresets([activePresetId]);
    // The engine takes it out of its folder too; the local copy follows at once.
    removePresetFromFolders(uiState.presetFolders ?? [], activePresetId);
    if (isPresetFavorite(activePresetId)) {
      setPresetFavorite(activePresetId, false);
    }
    setFilteredPresets(getFilteredPresets(presetSearchElement?.value ?? ""));

    // The deleted preset's unsaved changes went with it; loading the next one has nothing to confirm.
    setPresetDirty(false);

    // Select first preset if available
    if (uiState.presets.length > 0) {
      const nextPresetId = uiState.presets[0].id;
      setActivePresetId(nextPresetId);
      void applyPresetFromLibrary(nextPresetId);
    } else {
      setActivePresetId(null);
    }

    populatePresetDropdown();
    renderActivePreset();
    showNotification(tr("presets.presetDeleted"), presetName);
  } else {
    showNotification(tr("common.error"), tr("presets.failedToDeletePreset"));
  }
}

/**
 * Save. The user's own preset is overwritten at once; a new draft is asked for its details, and
 * a preset that cannot be overwritten (a factory one) opens the save dialog to keep a copy.
 * Resolves to the id it is stored under once the engine has it, or null when it was not saved.
 */
export function saveOverwriteCurrentPreset(): Promise<string | null> {
  const activePreset = getActivePresetForRender();
  if (activePreset?.composite) {
    postMessage({
      type: "saveActiveAsComposite",
      saveAsNew: false,
      id: activePreset.id,
      name: activePreset.name,
      effectCategory: activePreset.composite.effectCategory || activePreset.category || "channel",
      description: activePreset.description ?? "",
      author: (activePreset as { author?: string }).author ?? "",
      tags: activePreset.tags ?? [],
      exposedParams: activePreset.composite.exposedParams ?? [],
      exposedResources: activePreset.composite.exposedResources ?? [],
    });
    setPresetDirty(false);
    showNotification(tr("common.compositeSaved"), activePreset.name);
    return waitForPresetSave();
  }

  const activePresetId = uiState.activePresetId;
  if (!activePresetId) {
    showNotification(tr("common.error"), tr("presets.noPresetSelected"));
    return Promise.resolve(null);
  }

  if (isActivePresetNewDraft()) {
    openEditPresetModal();
    return waitForSaveDialog();
  }

  if (!canModifyPreset(activePresetId)) {
    openSavePresetModal();
    return waitForSaveDialog();
  }

  const existingPreset = getActivePresetForRender();
  if (!existingPreset) {
    showNotification(tr("common.error"), tr("presets.presetNotFound"));
    return Promise.resolve(null);
  }

  // Build updated preset with current parameters from graph nodes
  const baseAttachments = buildAttachmentsFromPreset(existingPreset);
  const includeGlobalFx = false;

  const updatedPreset: Preset = {
    ...existingPreset,
    attachments: baseAttachments,
  };
  delete (updatedPreset as Record<string, unknown>).globalSignalChain;

  cachePresetInMemory(updatedPreset);
  // Persist to disk via the C++ backend
  const savePayload: Record<string, unknown> = {
    type: "savePreset",
    saveMode: "overwrite",
    presetId: updatedPreset.id,
    name: updatedPreset.name,
    category: updatedPreset.category,
    description: updatedPreset.description,
    includeGlobalSignalChain: includeGlobalFx,
    preset: stripGlobalSignalChainForSave(updatedPreset),
  };
  postMessage(savePayload);

  // Update cache
  cachePreset(updatedPreset, activePresetId);
  replaceLibraryPreset(updatedPreset, activePresetId);

  setActivePresetIsNew(false);
  setActivePresetSnapshot(updatedPreset);
  setActivePresetDraft(updatedPreset);
  setPresetDirty(false);
  showNotification(tr("common.presetSaved"), existingPreset.name);
  return waitForPresetSave();
}

// Open edit preset modal (reuses save modal with pre-filled data)
export function openEditPresetModal(): void {
  const activePreset = getActivePresetForRender();
  if (activePreset?.composite) {
    window.dispatchEvent(new CustomEvent("open-composite-editor-panel"));
    return;
  }

  const activePresetId = uiState.activePresetId;
  if (!activePresetId) {
    showNotification(tr("common.error"), tr("presets.noPresetSelected"));
    return;
  }

  if (!canModifyPreset(activePresetId)) {
    showNotification(tr("common.error"), tr("presets.cannotEditFactoryPresetsUse"));
    return;
  }

  const preset = getActivePresetForRender();
  if (!preset) {
    showNotification(tr("common.error"), tr("presets.presetNotFound"));
    return;
  }

  const modal = document.getElementById("save-preset-modal");
  if (!modal) return;
  const isNewPresetDraft = isActivePresetNewDraft();
  configureSavePresetModalLabels(isNewPresetDraft ? "save-new" : "overwrite");
  modal.dataset.saveMode = isNewPresetDraft ? "save-new" : "overwrite";
  delete modal.dataset.sourcePresetId;

  const folderSelect = document.getElementById("preset-folder-select") as HTMLSelectElement | null;
  populatePresetFolderSelect(folderSelect, resolvePresetModalFolderId(activePresetId));
  populateSavePresetModalFields(preset);

  initPresetModalTabs(modal);
  initPresetModalAdvancedActions(modal);
  setPresetModalActiveTab(modal, "details");
  updatePresetModalJson(preset);
  updatePresetModalReport([]);
  delete modal.dataset.cleanedPreset;
  delete modal.dataset.stagedDesignedPeak;
  updateSavePresetModalPeakInfo(modal);

  // Store that we're editing, not creating
  modal.dataset.editingPresetId = activePresetId;

  modal.style.display = "flex";
  const nameInput = document.getElementById("preset-name-input") as HTMLInputElement | null;
  nameInput?.focus();
  nameInput?.select();
}

// Supply the real redraw to the modules that can only request one — see
// presets/refresh.ts for why the indirection exists.
setPresetLibraryRefresher((activePreset) => {
  setFilteredPresets(getFilteredPresets(presetSearchElement?.value ?? ""));
  populatePresetDropdown();
  if (activePreset) {
    requestPresetUIRender(clonePreset(activePreset));
  }
  updatePresetDropdownSelection();
  updatePresetActionButtons();
});

document.addEventListener("presetDirtyChanged", () => {
  updatePresetActionButtons();
});

// Initialize preset action buttons
export function initializePresetActionButtons(): void {
  const editBtn = document.getElementById("preset-edit-btn");
  const saveBtn = document.getElementById("preset-save-btn");
  const saveAsBtn = document.getElementById("preset-save-as-btn");
  const createCompositeBtn = document.getElementById("preset-create-composite-btn");
  const deleteBtn = document.getElementById("preset-delete-btn");
  const publishBtn = document.getElementById("preset-publish-btn");
  const extraActionsBtn = document.getElementById("preset-extra-actions-btn") as HTMLButtonElement | null;
  const extraActionsMenu = document.getElementById("preset-extra-actions-menu");
  const exportBtn = document.getElementById("preset-export-btn");
  const exportSessionBtn = document.getElementById("preset-export-session-btn");
  const exitSessionBtn = document.getElementById("preset-exit-session-btn");
  const importBtn = document.getElementById("preset-import-btn");
  const importInput = document.getElementById("preset-import-input") as HTMLInputElement | null;

  if (editBtn) {
    editBtn.addEventListener("click", openEditPresetModal);
  }

  initializeNewPresetMenu();

  if (saveBtn) {
    saveBtn.addEventListener("click", () => void saveOverwriteCurrentPreset());
  }

  if (saveAsBtn) {
    saveAsBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      closePresetExtraActionsMenu();
    });
  }

  if (createCompositeBtn) {
    createCompositeBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      if ((createCompositeBtn as HTMLButtonElement).disabled) {
        return;
      }
      closePresetExtraActionsMenu();
      window.dispatchEvent(new CustomEvent("create-composite-from-chain"));
    });
  }

  if (deleteBtn) {
    deleteBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      closePresetExtraActionsMenu();
      void deleteCurrentPreset();
    });
  }

  if (publishBtn) {
    publishBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      if ((publishBtn as HTMLButtonElement).disabled) {
        return;
      }
      openPublishPresetFlow();
    });
  }

  if (extraActionsBtn) {
    extraActionsBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      togglePresetExtraActionsMenu();
    });
  }

  if (extraActionsMenu) {
    extraActionsMenu.addEventListener("click", (event) => {
      event.stopPropagation();
    });
  }

  if (exportBtn) {
    exportBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      if ((exportBtn as HTMLButtonElement).disabled) {
        return;
      }
      closePresetExtraActionsMenu();
      exportCurrentPresetArchive();
    });
  }

  if (importBtn) {
    importBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      closePresetExtraActionsMenu();
      importInput?.click();
    });
  }

  if (exportSessionBtn) {
    exportSessionBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      closePresetExtraActionsMenu();
      exportPresetArchiveSession();
    });
  }

  if (exitSessionBtn) {
    exitSessionBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      closePresetExtraActionsMenu();
      postMessage({ type: "endPresetArchiveSession" });
    });
  }

  if (importInput) {
    importInput.addEventListener("change", () => {
      const file = importInput.files?.[0];
      importInput.value = "";
      if (file) {
        void importPackWithConfirmation(file, { source: "zipImport" });
      }
    });
  }

  document.addEventListener("click", () => {
    closePresetExtraActionsMenu();
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      closePresetExtraActionsMenu();
    }
  });

  updatePresetActionButtons();
}
