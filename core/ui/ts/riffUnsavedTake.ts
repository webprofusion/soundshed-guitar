/** Asking before New Riff closes over a take that was never saved. */

import { discardRiffTake } from "./bridge.js";
import { showConfirm } from "./dialogs.js";
import { tr } from "./i18n.js";
import { uiState } from "./state.js";

let takeIdAtOpening = "";

/** New Riff is opening: a take already there is not this session's to ask about. */
export function noteTakeAtOpening(): void {
  takeIdAtOpening = uiState.riffCapture?.takeId ?? "";
}

/** Cancel and ×: closes, asking first when a take is being recorded or was recorded and not saved. */
export async function cancelNewRiff(close: () => void): Promise<void> {
  const capture = uiState.riffCapture;
  const unsavedTake = Boolean(capture?.active || (capture?.hasAudio && capture.takeId !== takeIdAtOpening));
  if (unsavedTake && !(await showConfirm(tr("riffs.discardThisTake"), tr("riffs.unsavedTake")))) return;
  if (unsavedTake && !capture?.active) discardRiffTake(capture?.takeId ?? "");
  close();
}
