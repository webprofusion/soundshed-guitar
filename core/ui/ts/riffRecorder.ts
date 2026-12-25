/**
 * The recorder of the New Riff dialog: its button, the line beside it that says what it is doing and
 * which input it hears, and the parts that wait for a take. riffLibrary.ts owns the dialog.
 */

import { getStopSvg } from "./iconAssets.js";
import { tr } from "./i18n.js";
import { recorderInputName } from "./inputMode.js";
import { audioDeviceProblem } from "./settings/audioDevice.js";
import type { RiffCaptureState } from "./types.js";

export function computeBarsFromSamples(capturedSamples: number, sampleRate: number, tempoBpm: number, timeSigNum: number, timeSigDen: number): number {
  if (sampleRate <= 0 || tempoBpm <= 0 || timeSigNum <= 0 || timeSigDen <= 0) {
    return 1;
  }
  const samplesPerBeat = sampleRate * (60 / tempoBpm) * (4 / timeSigDen);
  const samplesPerBar = samplesPerBeat * timeSigNum;
  return Math.max(1, Math.round(capturedSamples / samplesPerBar));
}

function recorderStatus(capture: RiffCaptureState | undefined, armed: boolean): string {
  if (capture?.active) {
    const count = capture.capturedSamples > 0
      ? computeBarsFromSamples(capture.capturedSamples, capture.sampleRate, capture.tempoBpm, capture.timeSigNum, capture.timeSigDen)
      : capture.bars;
    return tr("riffs.recordingBars", { count, tempo: String(Math.round(capture.tempoBpm)) });
  }
  if (armed) {
    // With no input to hear, playing would never start it.
    return audioDeviceProblem() || tr("riffs.playToStartListeningTo", { input: recorderInputName() });
  }
  if (capture?.complete && capture.takeId) {
    const seconds = capture.sampleRate > 0 ? capture.capturedSamples / capture.sampleRate : 0;
    return capture.hasAudio
      ? tr("riffs.capturedBars", { seconds: seconds.toFixed(1), count: capture.bars })
      : tr("riffs.nothingWasRecorded");
  }
  return tr("riffs.pressRecordAndPlay");
}

/** Draws the recorder. `armed` is waiting for the first note. */
export function renderRiffRecorder(capture: RiffCaptureState | undefined, armed: boolean): void {
  const status = document.getElementById("riff-capture-status");
  if (!status) {
    return;
  }
  const recording = Boolean(capture?.active);
  const waiting = armed && !recording;
  const hasAudio = Boolean(capture?.hasAudio);

  const modalContent = document.querySelector<HTMLElement>(".riff-capture-modal-content");
  modalContent?.classList.toggle("recording", recording);
  modalContent?.classList.toggle("armed", waiting);

  // A recording reports several times a second; the line is read out only when it says something new.
  const text = recorderStatus(capture, armed);
  if (status.textContent !== text) status.textContent = text;

  const recordBtn = document.getElementById("riff-capture-record-toggle");
  if (recordBtn) {
    if (recording || waiting) recordBtn.innerHTML = tr("riffs.stop", { stopSvg: getStopSvg() });
    else recordBtn.textContent = tr("riffs.record");
    recordBtn.classList.add("riff-record-btn");
    recordBtn.classList.toggle("recording", recording);
    recordBtn.classList.toggle("armed", waiting);
  }

  // The waveform has something to show once a take is recording, and the marks once there is one to trim.
  document.getElementById("riff-capture-waveform-wrap")?.toggleAttribute("hidden", !hasAudio && !recording);
  for (const id of ["riff-capture-trim-row", "riff-capture-trim-hint"]) {
    document.getElementById(id)?.toggleAttribute("hidden", !hasAudio || recording);
  }
  const save = document.getElementById("riff-capture-modal-save-take") as HTMLButtonElement | null;
  if (save) save.disabled = !hasAudio;
}
