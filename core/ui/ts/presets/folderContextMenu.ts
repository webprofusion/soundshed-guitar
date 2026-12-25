/**
 * "Move to folder" for a preset, and "Create Pack…" for a folder, which starts a new Tone Sharing
 * draft pack holding the folder's presets (its subfolders' included).
 */

import { switchMainPanel } from "../navigation.js";
import { showNotification } from "../notifications.js";
import { openPopupMenu, type PopupMenuItem } from "../popupMenu.js";
import { clonePreset, uiState } from "../state.js";
import { ensureToneSharingSignedIn, openFolderPackModal, openToneSharingSignInModal } from "../toneSharingPanel.js";
import type { Preset, PresetFolder } from "../types.js";
import { getPresetsForFolderId } from "./folderArchive.js";
import { movePresetToFolder } from "./folderControls.js";
import { findFolderById, findFolderForPreset, sortPresetFoldersAlphabetically } from "./folders.js";
import { requestPresetFromBackend } from "./fetch.js";
import { closePresetLibraryPopover } from "./popover.js";
import { PRESET_FOLDER_ALL_ID } from "./sorting.js";
import { tr } from "../i18n.js";

/**
 * "Move to folder", from a preset's "⋯": one row per folder. Dragging a row onto a
 * folder is the other way, but on a short screen the folder tree is folded into a
 * drop-down while the list shows, and an iPhone user may never find a drag; this
 * needs neither.
 */
export async function openPresetMoveMenu(presetId: string, point: { x: number; y: number }): Promise<void> {
  const preset = uiState.presets.find((candidate) => candidate.id === presetId);
  if (!preset) {
    return;
  }

  const current = findFolderForPreset(uiState.presetFolders ?? [], presetId)?.id ?? PRESET_FOLDER_ALL_ID;
  const items: PopupMenuItem[] = [{ id: "", label: tr("library.moveTo", { name: preset.name }), note: true }];
  const addItem = (id: string, name: string, depth: number): void => {
    const here = id === current;
    items.push({ id, label: `${"\u00A0".repeat(depth * 3)}${name}`, disabled: here, hint: here ? tr("library.hereNow") : undefined });
  };
  const addFolders = (folders: PresetFolder[], depth: number): void => {
    sortPresetFoldersAlphabetically(folders).forEach((folder) => {
      addItem(folder.id, folder.name, depth);
      addFolders(folder.children ?? [], depth + 1);
    });
  };
  addItem(PRESET_FOLDER_ALL_ID, tr("common.noFolder"), 0);
  addFolders(uiState.presetFolders ?? [], 0);

  const folderId = await openPopupMenu({ items, label: tr("library.moveToFolder", { name: preset.name }), point });
  if (folderId) {
    movePresetToFolder(presetId, folderId);
  }
}

/** The preset with its full graph: the cached copy when it has one, else the engine's. */
async function loadFullPreset(presetId: string): Promise<Preset> {
  const cached = uiState.presetCache.get(presetId);
  if (cached?.graph?.nodes?.length) {
    return clonePreset(cached);
  }
  return requestPresetFromBackend(presetId);
}

export async function createPackFromFolder(folderId: string): Promise<void> {
  const folder = findFolderById(uiState.presetFolders ?? [], folderId);
  if (!folder) {
    return;
  }
  const presets = getPresetsForFolderId(folderId);
  closePresetLibraryPopover();

  let signedIn = false;
  try {
    signedIn = await ensureToneSharingSignedIn();
  } catch {
    signedIn = false;
  }
  if (!signedIn) {
    showNotification(tr("library.signInToCreateA"), tr("library.packsAreSharedThroughTone"));
    switchMainPanel("tones-community");
    openToneSharingSignInModal();
    return;
  }

  await openFolderPackModal(folder.name, presets, loadFullPreset);
}
