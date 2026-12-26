/** Asking before New Riff closes over a take that was never saved. */

import { discardRiffTake } from "./bridge.js";
import { askToSave, showConfirm } from "./dialogs.js";
import { tr } from "./i18n.js";
import { uiState } from "./state.js";

let takeIdAtOpening = "";

/** New Riff is opening: a take already there is not this session's to ask about. */
export function noteTakeAtOpening(): void {
  takeIdAtOpening = uiState.riffCapture?.takeId ?? "";
}

/**
 * Cancel and ×: closes. A take recorded and not saved is asked about first; Save is the dialog's own
 * Save, which closes it once the riff has a title. One still being recorded can only be discarded.
 */
export async function cancelNewRiff(close: () => void, forgetTake: () => void): Promise<void> {
  const capture = uiState.riffCapture;
  if (capture?.active) {
    if (await showConfirm(tr("riffs.discardThisTake"), tr("riffs.unsavedTake"), { ok: tr("common.discard"), danger: true })) close();
    return;
  }
  if (capture?.hasAudio && capture.takeId !== takeIdAtOpening) {
    const answer = await askToSave(tr("riffs.thisTakeHasNotBeen"));
    if (answer === "save") {
      document.getElementById("riff-capture-save-title")?.focus();
      document.getElementById("riff-capture-modal-save-take")?.click();
    }
    if (answer !== "discard") return;
    discardRiffTake(capture.takeId ?? "");
    forgetTake();
  }
  close();
}
