import { postMessage } from "../bridge.js";
import { setActivePresetId } from "../presetLibraryStore.js";
import { setPresetDirty } from "../state.js";
import { confirmDiscardPresetEdits } from "../unsavedChanges.js";

/**
 * An import's saves only put the presets in the library; the engine goes on playing what it was.
 * This loads the one to show, by id. False when the user keeps unsaved edits instead: the import
 * stands and what was playing stays.
 */
export async function showImportedPreset(presetId: string): Promise<boolean> {
  if (!(await confirmDiscardPresetEdits())) return false;
  setActivePresetId(presetId);
  setPresetDirty(false);
  postMessage({ type: "loadPreset", presetId });
  return true;
}
