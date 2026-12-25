/**
 * The folder controls in the library popover — create, rename, delete, and
 * moving a preset or a whole folder between parents.
 *
 * The folder *model* lives in ./folders.ts; this is the UI on top of it. Each edit is made by the
 * engine, asked for by name (createPresetFolder, renamePresetFolder, movePresetFolder,
 * deletePresetFolder, movePresetToFolder, selectPresetFolder), so every UI edits the tree the same
 * way; the local copy changes at once and the engine's presetFolders reply confirms it.
 */

import { getAppSetting, updateAppSetting } from "../appSettingsStore.js";
import { postMessage } from "../bridge.js";
import { AppSetting } from "../generated/appConfig.js";
import { showNotification } from "../notifications.js";
import { presetSearchElement } from "../presets/dom.js";
import { toggleFavoritePreset } from "../presets/favorites.js";
import { ensurePresetFolders, findFolderById, findFolderWithParent, isDescendantFolder, isVirtualPresetFolderId, removePresetFromFolders } from "../presets/folders.js";
import { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } from "../presets/sorting.js";
import { uiState } from "../state.js";
import type { PresetFolder } from "../types.js";
import { presetFolderDeleteButton, presetFolderRenameButton } from "./dom.js";
import { filterPresets } from "./filter.js";
import { isFactoryFolderId, saveFolderChoices } from "./saveFolders.js";
import { escapeHtml } from "../utils.js";
import { tr } from "../i18n.js";

/** Fills the save dialog's folder list, starting where `saveFolderChoices` says. */
export function populatePresetFolderSelect(select: HTMLSelectElement | null, presetId: string | null): void {
  if (!select) return;
  const last = getAppSetting(AppSetting.presetsLastSaveFolderId);
  const { folders, selected } = saveFolderChoices(uiState.presetFolders ?? [], presetId, typeof last === "string" ? last : "");
  select.innerHTML = [{ id: PRESET_FOLDER_ALL_ID, name: tr("common.noFolder"), depth: 0 }, ...folders]
    .map(({ id, name, depth }) => `<option value="${escapeHtml(id)}">${"\u00A0".repeat(depth * 2)}${escapeHtml(name)}</option>`)
    .join("");
  select.value = selected || PRESET_FOLDER_ALL_ID;
}

/** Files a preset where the save dialog says, and starts the next one there. */
export function fileSavedPreset(presetId: string, folderId: string): void {
  movePresetToFolder(presetId, folderId);
  const last = isVirtualPresetFolderId(folderId) || isFactoryFolderId(folderId) ? "" : folderId;
  if (last !== (getAppSetting(AppSetting.presetsLastSaveFolderId) ?? "")) {
    updateAppSetting(AppSetting.presetsLastSaveFolderId, last);
  }
}

export function applyPresetFoldersFromBackend(folders: PresetFolder[], activeFolderId?: string | null): void {
  uiState.presetFolders = Array.isArray(folders) ? folders : [];
  uiState.activePresetFolderId = activeFolderId ?? PRESET_FOLDER_ALL_ID;
  ensurePresetFolders();
  filterPresets(presetSearchElement?.value ?? "");
}

export function setActivePresetFolder(folderId: string): void {
  uiState.activePresetFolderId = folderId;
  postMessage({ type: "selectPresetFolder", folderId });
  filterPresets(presetSearchElement?.value ?? "");
  syncPresetFolderToolbarState();
}

export function addPresetToFolder(folderId: string, presetId: string): void {
  const folders = uiState.presetFolders ?? [];
  const folder = findFolderById(folders, folderId);
  if (!folder) {
    return;
  }
  if (!folder.presetIds.includes(presetId)) {
    folder.presetIds.push(presetId);
  }
}

export function movePresetToFolder(presetId: string, folderId: string): void {
  if (folderId === PRESET_FOLDER_FAVORITES_ID) {
    toggleFavoritePreset(presetId);
    return;
  }
  if (folderId === PRESET_FOLDER_RECENTS_ID) {
    return;
  }
  const folders = uiState.presetFolders ?? [];
  removePresetFromFolders(folders, presetId);
  if (folderId !== PRESET_FOLDER_ALL_ID) {
    addPresetToFolder(folderId, presetId);
  }
  postMessage({ type: "movePresetToFolder", presetId, folderId });
  filterPresets(presetSearchElement?.value ?? "");
}

export function movePresetFolder(folderId: string, targetParentId: string): void {
  if (!folderId || isVirtualPresetFolderId(folderId)) {
    return;
  }
  if (targetParentId === PRESET_FOLDER_FAVORITES_ID || targetParentId === PRESET_FOLDER_RECENTS_ID) {
    return;
  }

  const folders = uiState.presetFolders ?? [];
  const result = findFolderWithParent(folders, folderId);
  if (!result) {
    return;
  }

  // The target is checked before the folder leaves its parent: an unknown target would otherwise
  // drop the folder from the list with nothing sent to put it anywhere.
  const toRoot = !targetParentId || targetParentId === PRESET_FOLDER_ALL_ID;
  const targetParent = toRoot ? null : findFolderById(folders, targetParentId);
  if (!toRoot) {
    if (folderId === targetParentId || !targetParent || isDescendantFolder(result.folder, targetParentId)) {
      return;
    }
  }
  if ((result.parent?.id ?? null) === (targetParent?.id ?? null)) {
    return;
  }

  if (result.parent) {
    result.parent.children = (result.parent.children ?? []).filter((child) => child.id !== folderId);
  } else {
    uiState.presetFolders = (uiState.presetFolders ?? []).filter((folder) => folder.id !== folderId);
  }

  if (targetParent) {
    targetParent.children = targetParent.children ?? [];
    targetParent.children.push(result.folder);
  } else {
    uiState.presetFolders = uiState.presetFolders ?? [];
    uiState.presetFolders.push(result.folder);
  }

  postMessage({ type: "movePresetFolder", folderId, parentId: targetParentId === PRESET_FOLDER_ALL_ID ? "" : targetParentId });
  filterPresets(presetSearchElement?.value ?? "");
}

export function createFolder(name: string, parentId?: string): boolean {
  const trimmed = name.trim();
  if (!trimmed) {
    showNotification(tr("presets.folderNameRequired"), tr("presets.enterAFolderNameTo"));
    return false;
  }

  // The engine makes the folder (and its id) and shows it; its presetFolders reply redraws the list.
  postMessage({
    type: "createPresetFolder",
    name: trimmed,
    parentId: parentId && parentId !== PRESET_FOLDER_ALL_ID ? parentId : "",
  });
  showNotification(tr("library.folderCreated"), trimmed);
  return true;
}

export function renameFolder(folderId: string, nextName: string): boolean {
  const trimmed = nextName.trim();
  if (!trimmed) {
    showNotification(tr("presets.folderNameRequired"), tr("presets.enterAFolderNameToRename"));
    return false;
  }

  const folder = findFolderById(uiState.presetFolders ?? [], folderId);
  if (!folder) {
    showNotification(tr("library.folderNotFound"), tr("library.selectAValidFolderTo"));
    return false;
  }

  folder.name = trimmed;
  postMessage({ type: "renamePresetFolder", folderId, name: trimmed });
  filterPresets(presetSearchElement?.value ?? "");
  showNotification(tr("library.folderRenamed"), trimmed);
  return true;
}

export function deleteFolderById(folderId: string): boolean {
  const folders = uiState.presetFolders ?? [];
  const result = findFolderWithParent(folders, folderId);
  if (!result) {
    showNotification(tr("library.folderNotFound"), tr("library.selectAValidFolderToDelete"));
    return false;
  }

  if (result.parent) {
    result.parent.children = (result.parent.children ?? []).filter((child) => child.id !== folderId);
  } else {
    uiState.presetFolders = (uiState.presetFolders ?? []).filter((folder) => folder.id !== folderId);
  }

  // The engine deletes it and goes back to All itself.
  postMessage({ type: "deletePresetFolder", folderId });
  uiState.activePresetFolderId = PRESET_FOLDER_ALL_ID;
  filterPresets(presetSearchElement?.value ?? "");
  syncPresetFolderToolbarState();
  showNotification(tr("library.folderDeleted"), result.folder.name);
  return true;
}

export function getCurrentRealPresetFolder(): PresetFolder | null {
  const activeFolderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
  if (isVirtualPresetFolderId(activeFolderId)) {
    return null;
  }
  return findFolderById(uiState.presetFolders ?? [], activeFolderId) ?? null;
}

export function syncPresetFolderToolbarState(): void {
  const activeFolder = getCurrentRealPresetFolder();
  const disabled = !activeFolder;

  if (presetFolderRenameButton) {
    presetFolderRenameButton.disabled = disabled;
  }

  if (presetFolderDeleteButton) {
    presetFolderDeleteButton.disabled = disabled;
  }
}
