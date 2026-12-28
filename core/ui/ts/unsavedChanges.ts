/**
 * Asking about the user's unsaved preset edits before they would be lost: Save, Don't save or Cancel.
 *
 * The engine owns the flags: `uiState.presetDirty` is the focused preset's, and each Multi-Rig
 * slot carries its own (`unsaved`), so a rig edited and then left for another still counts.
 */

import { postMessage } from "./bridge.js";
import { askToSave } from "./dialogs.js";
import { tr } from "./i18n.js";
import { uiState } from "./state.js";

/** Saves one playing preset's edits: the id it is stored under, or null when it was not saved. */
type PresetEditsSaver = (presetId: string) => Promise<string | null>;

let saveEdits: PresetEditsSaver = async () => null;

/** Given by presets/saveEdits.ts: the save dialog itself asks about unsaved edits, so it cannot be imported here. */
export function setPresetEditsSaver(saver: PresetEditsSaver): void {
  saveEdits = saver;
}

function isRigUnsaved(presetId: string): boolean {
  return presetId === uiState.activePresetId
    ? Boolean(uiState.presetDirty)
    : Boolean(uiState.mixer?.presets[presetId]?.unsaved);
}

function presetName(presetId: string): string {
  const name = uiState.mixer?.presets[presetId]?.name
    ?? uiState.presets.find((preset) => preset.id === presetId)?.name
    ?? uiState.presetCache.get(presetId)?.name;
  return name?.trim() || tr("presets.thisPreset");
}

/** The edited presets that would go: `rigId`, or every one playing, the one on screen first. */
function unsavedPresets(rigId?: string): string[] {
  const playing = rigId ? [rigId] : [uiState.activePresetId ?? "", ...(uiState.mixer?.activePresetIds ?? [])];
  return Array.from(new Set(playing)).filter((id) => id && isRigUnsaved(id));
}

/**
 * Settles unsaved edits before they are lost. Null when the user stays: they cancelled, closed the
 * save dialog, or a save failed. Otherwise whatever was asked for can go on; `rigId` is then the id
 * that rig has now, a new one when a factory preset's edits were saved as a copy.
 *
 * With `rigId` only that rig is going; without it every preset playing is, as when another preset
 * takes their place. Don't save leaves the flags alone: the engine clears them when the edits do go.
 * A load can still fail (a pad whose preset no longer exists), and the edits are then there to be
 * asked about again.
 */
export async function settlePresetEdits(rigId?: string): Promise<{ rigId?: string } | null> {
  // A load is under way: whatever it replaces has been agreed to, or was not edited.
  if (!rigId && uiState.presetLoadingId) return {};
  const unsaved = unsavedPresets(rigId);
  if (unsaved.length === 0) return { rigId };

  const answer = await askToSave(tr("presets.saveTheChangesTo", { name: unsaved.map(presetName).join(", ") }));
  if (answer === "cancel") return null;
  if (answer === "discard") return { rigId };

  let savedAs = rigId;
  for (const presetId of unsaved) {
    const saved = await saveEdits(presetId);
    if (!saved) return null;
    if (presetId === rigId) savedAs = saved;
  }
  return { rigId: savedAs };
}

/** True when nothing would be lost, or the user has saved it or agrees to lose it. */
export async function confirmDiscardPresetEdits(rigId?: string): Promise<boolean> {
  return (await settlePresetEdits(rigId)) !== null;
}

let askingToClose = false;

/** The Standalone's window was closed over unsaved edits: it waits for the answer, or for word that one is coming. */
export async function confirmAppClose(): Promise<void> {
  postMessage({ type: "appClose", state: "asking" });
  if (askingToClose) return;

  askingToClose = true;
  try {
    if (await confirmDiscardPresetEdits()) postMessage({ type: "appClose", state: "close" });
  } finally {
    askingToClose = false;
  }
}

export function onConfirmAppClose(): void {
  void confirmAppClose();
}
