/**
 * Asking before the user's unsaved preset edits are dropped.
 *
 * The engine owns the flags: `uiState.presetDirty` is the focused preset's, and each Multi-Rig
 * slot carries its own (`unsaved`), so a rig edited and then left for another still counts.
 */

import { showConfirm } from "./dialogs.js";
import { tr } from "./i18n.js";
import { uiState } from "./state.js";

function isRigUnsaved(presetId: string): boolean {
  return presetId === uiState.activePresetId
    ? Boolean(uiState.presetDirty)
    : Boolean(uiState.mixer?.presets[presetId]?.unsaved);
}

/**
 * True when nothing would be lost, or the user agrees to lose it. With `rigId` only that rig is
 * going; without it every preset playing is, as when another preset takes their place.
 *
 * It leaves the flags alone: the engine clears them when the edits do go. A load can still fail (a
 * pad whose preset no longer exists), and the edits are then there to be asked about again.
 */
export async function confirmDiscardPresetEdits(rigId?: string): Promise<boolean> {
  // A load is under way: whatever it replaces has been agreed to, or was not edited.
  if (!rigId && uiState.presetLoadingId) return true;
  const unsaved = rigId
    ? isRigUnsaved(rigId)
    : Boolean(uiState.activePresetId && uiState.presetDirty) || (uiState.mixer?.activePresetIds ?? []).some(isRigUnsaved);
  if (!unsaved) return true;
  return showConfirm(tr("common.discardUnsavedChanges"), tr("common.unsavedChanges"));
}
