/**
 * What the loaded preset allows — overwrite, delete, publish — and the toolbar
 * that shows it: the action buttons, the chooser's status badge and the folder
 * export button.
 *
 * Nearly every preset module refreshes this after it changes something, so it
 * sits below all of them. It used to live in actions.ts, which also imports
 * load, save and the popover to run the actions — that pairing is what tied
 * eight preset modules into one import cycle.
 */

import { Features, isFeatureEnabled } from "../featureFlags.js";
import { getToneSharingOriginMetadata } from "../presets/archive.js";
import { getPresetsForFolderId } from "../presets/folderArchive.js";
import { findFolderById } from "../presets/folders.js";
import { getPresetArchiveSessionState } from "../presets/sanitize.js";
import { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } from "../presets/sorting.js";
import { isActivePresetComposite, uiState } from "../state.js";
import { isToneSharingSignedIn } from "../toneSharingPanel.js";
import { presetExitSessionButton, presetExportFolderButton, presetExportSessionButton, presetSelector, presetSelectorStatus } from "./dom.js";
import { tr } from "../i18n.js";
import { EffectGuids, resolveEffectType } from "../effectGuids.js";
import type { Preset } from "../types.js";

function hasHostedPlugin(preset: Preset | null): boolean {
  return [preset?.graph, ...(preset?.scenes ?? []).map((scene) => scene.graph)]
    .some((graph) => graph?.nodes?.some((node) => resolveEffectType(node.type) === EffectGuids.kPluginHost) ?? false);
}

// Check if preset is a user preset (can be edited/deleted)
export function isUserPreset(presetId: string | null): boolean {
  if (!presetId) return false;
  const preset = uiState.presetCache.get(presetId);
  if (!preset) return false;
  // User presets have numeric IDs (timestamps), start with "user-", or use UUIDs
  return /^\d+$/.test(presetId)
    || presetId.startsWith("user-")
    || /^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(presetId);
}

// Check if preset can be modified (user preset OR factory preset editing enabled)
export function canModifyPreset(presetId: string | null): boolean {
  if (getPresetArchiveSessionState()) {
    return Boolean(presetId);
  }
  if (isUserPreset(presetId)) {
    return true;
  }
  // Allow factory preset modification when feature flag is enabled
  return isFeatureEnabled(Features.FactoryPresetArchives);
}

export function isActivePresetNewDraft(): boolean {
  return Boolean(uiState.activePresetIsNew && uiState.activePresetId);
}

// Update preset action button states
export function updatePresetActionButtons(): void {
  const editBtn = document.getElementById("preset-edit-btn") as HTMLButtonElement | null;
  const saveBtn = document.getElementById("preset-save-btn") as HTMLButtonElement | null;
  const saveAsBtn = document.getElementById("preset-save-as-btn") as HTMLButtonElement | null;
  const createCompositeBtn = document.getElementById("preset-create-composite-btn") as HTMLButtonElement | null;
  const deleteBtn = document.getElementById("preset-delete-btn") as HTMLButtonElement | null;
  const exportBtn = document.getElementById("preset-export-btn") as HTMLButtonElement | null;
  const importBtn = document.getElementById("preset-import-btn") as HTMLButtonElement | null;
  const publishBtn = document.getElementById("preset-publish-btn") as HTMLButtonElement | null;

  const activePreset = uiState.presetCache.get(uiState.activePresetId ?? "") ?? null;
  const canModify = canModifyPreset(uiState.activePresetId);
  const toneSharingOrigin = getToneSharingOriginMetadata(activePreset);
  const hasActivePreset = Boolean(activePreset);
  const isNewPresetDraft = Boolean(hasActivePreset && isActivePresetNewDraft());
  const archiveSession = getPresetArchiveSessionState();

  if (editBtn) {
    editBtn.hidden = isNewPresetDraft;
    editBtn.disabled = !canModify;
    editBtn.title = canModify
      ? (isNewPresetDraft ? tr("presets.setPresetDetailsBeforeSaving") : tr("presets.editPresetDetails"))
      : tr("presets.saveAsToEditFactory");
  }
  if (saveBtn) {
    // Save always has a way to keep what changed, so only an unchanged preset turns it off.
    // A hosted plugin's own settings don't count as a change, since plugins move them unasked, so Save
    // stays on for a preset with one.
    const canSave = hasActivePreset && (Boolean(uiState.presetDirty) || isNewPresetDraft || isActivePresetComposite()
      || hasHostedPlugin(activePreset));
    saveBtn.disabled = !canSave;
    saveBtn.title = !canSave
      ? tr("presets.noChangesToSave")
      : isNewPresetDraft
        ? tr("presets.savePresetDetailsFirst")
        : canModify
          ? tr("presets.saveChangesToThisPreset")
          : tr("presets.saveThisPresetAsA");
    saveBtn.classList.toggle("preset-action-btn-unsaved", Boolean(uiState.presetDirty));
  }
  if (saveAsBtn) {
    const showSaveAs = hasActivePreset && !isNewPresetDraft;
    saveAsBtn.hidden = !showSaveAs;
    saveAsBtn.disabled = !showSaveAs;
    saveAsBtn.title = tr("presets.saveThisPresetAsA");
  }
  if (createCompositeBtn) {
    const showCreateComposite = isFeatureEnabled(Features.CompositeEffects)
      && hasActivePreset
      && !isActivePresetComposite();
    createCompositeBtn.hidden = !showCreateComposite;
    createCompositeBtn.disabled = !showCreateComposite;
  }
  if (deleteBtn) {
    // Nothing of the player's is stored for a factory preset or one not saved yet.
    const canDelete = canModify && hasActivePreset && !isNewPresetDraft;
    deleteBtn.hidden = !canDelete;
    deleteBtn.disabled = !canDelete;
    document.getElementById("preset-delete-rule")?.toggleAttribute("hidden", !canDelete);
  }
  if (exportBtn) {
    exportBtn.disabled = !hasActivePreset;
    exportBtn.title = hasActivePreset ? tr("presets.exportPresetFile") : tr("presets.noPresetToExport");
  }
  if (importBtn) {
    importBtn.disabled = false;
    importBtn.title = tr("presets.importAPresetFile");
  }
  if (presetExportSessionButton) {
    const exportTitle = archiveSession
      ? tr("presets.exportArchiveSessionPresets", { count: uiState.presets.length })
      : tr("presets.noPresetArchiveSessionActive");
    presetExportSessionButton.hidden = !archiveSession;
    presetExportSessionButton.disabled = !archiveSession || uiState.presets.length === 0;
    presetExportSessionButton.title = exportTitle;
  }
  if (presetExitSessionButton) {
    presetExitSessionButton.hidden = !archiveSession;
    presetExitSessionButton.disabled = !archiveSession;
    presetExitSessionButton.title = archiveSession
      ? tr("presets.exitArchiveSessionAndRestore")
      : tr("presets.noPresetArchiveSessionActive");
  }
  if (publishBtn) {
    publishBtn.disabled = !hasActivePreset;
    publishBtn.title = !hasActivePreset
      ? tr("presets.noPresetToPublish")
      : toneSharingOrigin?.republishBlocked
        ? tr("presets.saveAsBeforePublishingThis")
        : !isToneSharingSignedIn()
          ? tr("presets.signInToToneSharing")
          : tr("presets.publishToToneSharing");
  }

  if (presetSelector) {
    presetSelector.classList.toggle("has-unsaved-changes", Boolean(activePreset && uiState.presetDirty));
  }
  if (presetSelectorStatus) {
    let status = tr("common.noPreset");
    let statusTitle = tr("presets.noPresetSelected");
    presetSelectorStatus.classList.remove("is-warning", "is-dirty");

    if (activePreset) {
      if (archiveSession) {
        status = tr("common.archive");
        statusTitle = tr("presets.sessionOnlyPresetArchiveRestart", { archiveName: archiveSession.archiveName ?? tr("presets.presetArchive2") });
      } else if (toneSharingOrigin?.republishBlocked) {
        status = tr("common.imported2");
        statusTitle = tr("presets.importedFromToneSharingUse");
        presetSelectorStatus.classList.add("is-warning");
      } else if (isNewPresetDraft) {
        status = tr("common.new");
        statusTitle = tr("presets.newPresetDraftSaveTo");
      } else if (canModify) {
        status = tr("common.user");
        statusTitle = tr("presets.userPreset");
      } else {
        status = tr("common.factory");
        statusTitle = tr("presets.factoryPresetUseSaveAs");
      }

      if (uiState.presetDirty) {
        status += tr("presets.unsaved");
        statusTitle += tr("presets.unsavedChanges");
        presetSelectorStatus.classList.add("is-dirty");
      }
    }

    presetSelectorStatus.textContent = status;
    presetSelectorStatus.title = statusTitle;
  }
}

export function updatePresetFolderExportButtons(): void {
  const activeFolderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
  const folderName = activeFolderId === PRESET_FOLDER_ALL_ID
    ? tr("common.allPresets")
    : activeFolderId === PRESET_FOLDER_FAVORITES_ID
      ? tr("common.favourites")
      : activeFolderId === PRESET_FOLDER_RECENTS_ID
        ? tr("common.recents")
      : (findFolderById(uiState.presetFolders ?? [], activeFolderId)?.name ?? tr("common.folder"));

  if (presetExportFolderButton) {
    const isAll = activeFolderId === PRESET_FOLDER_ALL_ID;
    const count = isAll ? uiState.presets.length : getPresetsForFolderId(activeFolderId).length;
    const archiveSession = getPresetArchiveSessionState();
    const title = count
      ? (archiveSession && isAll
        ? tr("presets.exportArchiveSession2", { count })
        : isAll
          ? tr("presets.exportAllPresets", { count })
          : tr("presets.export", { folderName, count }))
      : (isAll ? tr("presets.noPresetsToExport") : tr("presets.noPresetsIn", { folderName }));
    presetExportFolderButton.toggleAttribute("disabled", count === 0);
    presetExportFolderButton.title = title;
    presetExportFolderButton.setAttribute("aria-label", title);
  }
}
