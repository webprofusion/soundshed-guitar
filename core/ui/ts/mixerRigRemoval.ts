/**
 * Taking a rig out of the Multi-Rig mix, for each place that offers it: the rig tabs, the mixer
 * panel and the preset list.
 */

import { focusMixerPreset, removeActivePreset } from "./bridge.js";
import { removeMixerSlot } from "./mixerStore.js";
import { setFocusedMixerPresetId, uiState } from "./state.js";
import { settlePresetEdits } from "./unsavedChanges.js";

/** Removes a rig, asking first when it has unsaved changes. False when the user keeps it. */
export async function removeRigFromMix(rigId: string): Promise<boolean> {
  const settled = await settlePresetEdits(rigId);
  if (!settled) return false;
  // A factory rig's edits were saved as a copy, which took its place in the mix.
  const presetId = settled.rigId ?? rigId;

  // The focus moves on before the rig goes: the engine would otherwise keep the removed rig as
  // the preset being edited, unsaved changes and all.
  if (presetId === uiState.activePresetId || presetId === uiState.focusedMixerPresetId) {
    const next = uiState.mixer?.activePresetIds.find((id) => id !== presetId) ?? null;
    setFocusedMixerPresetId(next);
    if (next) focusMixerPreset(next);
  }

  removeActivePreset(presetId);
  removeMixerSlot(presetId);
  // The mixer's membership no longer matches whatever Multi-Rig preset it was loaded from or
  // saved as, if any: a subsequent Save should create a new one, not overwrite the old one.
  uiState.activeCompositePresetId = null;
  return true;
}
