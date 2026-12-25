/** Save, chosen when unsaved edits would be lost: any preset playing, the one on screen or another rig. */

import { focusMixerPreset } from "../bridge.js";
import { setFocusedMixerPresetId, uiState } from "../state.js";
import { setPresetEditsSaver } from "../unsavedChanges.js";
import { saveOverwriteCurrentPreset } from "./actions.js";
import { ENGINE_PRESET_EVENT } from "./saveOutcome.js";

const FOCUS_TIMEOUT_MS = 5000;

/**
 * Brings a rig to the screen and waits for the engine's copy of it, which has the edits: only the
 * preset being edited can be saved, and the UI's own copy of another rig is the one last stored.
 */
function showRig(presetId: string): Promise<boolean> {
  return new Promise((resolve) => {
    const finish = (arrived: boolean) => {
      clearTimeout(timer);
      document.removeEventListener(ENGINE_PRESET_EVENT, onEnginePreset);
      resolve(arrived);
    };
    const onEnginePreset = (event: Event) => {
      if ((event as CustomEvent<{ presetId: string }>).detail.presetId === presetId) finish(true);
    };
    const timer = setTimeout(() => finish(false), FOCUS_TIMEOUT_MS);
    document.addEventListener(ENGINE_PRESET_EVENT, onEnginePreset);
    // First, or drawing the chain would send the focus back to the rig on screen.
    setFocusedMixerPresetId(presetId);
    focusMixerPreset(presetId);
  });
}

setPresetEditsSaver(async (presetId) => {
  if (presetId !== uiState.activePresetId && !(await showRig(presetId))) return null;
  return saveOverwriteCurrentPreset();
});
