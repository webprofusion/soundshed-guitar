/**
 * Waiting for the engine's word on a save. The UI shows a preset as saved as soon as it has asked;
 * going on to another preset waits for this, so a save that fails loses nothing.
 */

import { postMessage } from "../bridge.js";

const ANSWER_TIMEOUT_MS = 10000;

/** Sent on `document` when the engine's state has brought its copy of the preset being edited (`presetId`). */
export const ENGINE_PRESET_EVENT = "enginePresetState";

let finish: ((savedId: string | null) => void) | null = null;

/** The save just asked for: the id the engine stored it under, or null when it did not. */
export function waitForPresetSave(): Promise<string | null> {
  finish?.(null);
  return new Promise((resolve) => {
    const settle = (savedId: string | null) => {
      clearTimeout(timer);
      if (finish === settle) finish = null;
      // The engine still has the edits, under the id they had: show that again.
      if (!savedId) postMessage({ type: "requestState" });
      resolve(savedId);
    };
    const timer = setTimeout(() => settle(null), ANSWER_TIMEOUT_MS);
    finish = settle;
  });
}

/** The engine answered: "presetSaved" or a saved composite effect with its id, or an error (null). */
export function notePresetSaveAnswer(savedId: string | null): void {
  finish?.(savedId);
}
