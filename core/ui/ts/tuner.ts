import { postMessage } from "./bridge.js";
import { appendLog } from "./logging.js";
import { getCheckmarkSvg } from "./iconAssets.js";
import {
  initializeTunerIntonation,
  intonationReadout,
  pushIntonationReading,
  resetIntonationReadings,
  setIntonationReference,
} from "./tunerIntonationView.js";
import { tr } from "./i18n.js";
import { isCompact } from "./compactMode.js";

// Note names for display
const NOTE_NAMES = ["C", "C#/Db", "D", "D#/Eb", "E", "F", "F#/Gb", "G", "G#/Ab", "A", "A#/Bb", "B"];

// Get adjacent note names
function getAdjacentNotes(noteName: string): { left: string; right: string } {
  const trimmed = noteName.trim();
  if (!trimmed) {
    return { left: "-", right: "-" };
  }

  // Handle combined notation like "D#/Eb"
  const baseNote = trimmed.includes("/") ? trimmed.split("/")[0] : trimmed;
  const noteIndex = NOTE_NAMES.findIndex(n => n.startsWith(baseNote));
  
  if (noteIndex < 0) {
    return { left: "-", right: "-" };
  }
  
  const leftIndex = (noteIndex - 1 + 12) % 12;
  const rightIndex = (noteIndex + 1) % 12;
  
  return {
    left: NOTE_NAMES[leftIndex],
    right: NOTE_NAMES[rightIndex],
  };
}

// Tuner state
interface TunerState {
  isOpen: boolean;
  // Whether the rig's output keeps playing while the tuner runs. The engine's live mode
  // is the only muting there is: the mute button shows its inverse.
  isLive: boolean;
  displayMode: "cents" | "hz";
  referenceFrequency: number;
  lastDetection: TunerData | null;
}

interface TunerData {
  detected: boolean;
  noteName?: string;
  octave?: number;
  frequency?: number;
  centOffset?: number;
  confidence?: number;
  /** The input level over the reading, dBFS: a jump in it is a new pluck. */
  levelDb?: number;
}

interface TunerSample {
  centOffset: number;
  frequency: number;
  confidence: number;
}

/** Whether the tuner itself is showing (readings may also be for the Scale Guide's LISTEN). */
export function isTunerOpen(): boolean {
  return tunerState.isOpen;
}

const tunerState: TunerState = {
  isOpen: false,
  isLive: true,
  displayMode: "cents",
  referenceFrequency: 440.0,
  lastDetection: null,
};

const tunerSampleBuffer: TunerSample[] = [];
const kTunerSampleWindow = 6;
/** The note the samples in the buffer were read against; a different note starts a new average. */
let tunerSampleNoteName = "";

function resetTunerSamples(): void {
  tunerSampleBuffer.length = 0;
  tunerSampleNoteName = "";
}

function addTunerSample(sample: TunerSample): void {
  tunerSampleBuffer.push(sample);
  if (tunerSampleBuffer.length > kTunerSampleWindow) {
    tunerSampleBuffer.shift();
  }
}

function getAveragedSample(): TunerSample | null {
  if (!tunerSampleBuffer.length) return null;
  let centSum = 0;
  let freqSum = 0;
  let confSum = 0;
  for (const sample of tunerSampleBuffer) {
    centSum += sample.centOffset;
    freqSum += sample.frequency;
    confSum += sample.confidence;
  }
  const count = tunerSampleBuffer.length;
  return {
    centOffset: centSum / count,
    frequency: freqSum / count,
    confidence: confSum / count,
  };
}

// DOM elements
let tunerModal: HTMLElement | null = null;
let tunerContent: HTMLElement | null = null;
let tunerButtons: HTMLElement[] = [];
let tunerCloseBtn: HTMLElement | null = null;
let tunerMuteBtn: HTMLElement | null = null;
let tunerCentsBtn: HTMLElement | null = null;
let tunerHzBtn: HTMLElement | null = null;
let tunerRefInput: HTMLInputElement | null = null;
let tunerRefUpBtn: HTMLElement | null = null;
let tunerRefDownBtn: HTMLElement | null = null;
let tunerPitchIndicator: HTMLElement | null = null;
let tunerDisplay: HTMLElement | null = null;
let tunerCurrentNote: HTMLElement | null = null;
let tunerNoteLeft: HTMLElement | null = null;
let tunerNoteRight: HTMLElement | null = null;
let tunerCentsValue: HTMLElement | null = null;
let tunerCentsIndicator: HTMLElement | null = null;

/**
 * The tuner as a view in the main area. At compact density a dialog would cover nearly all of the
 * view under it, so the tuner is a view there and the navigation stays in reach.
 */
export interface TunerView {
  open(): void;
  /** Back to the view the tuner was opened over. */
  close(): void;
}

let tunerView: TunerView | null = null;
/** Whether the tuner is up as a view, or being put up or away as one. */
let inView = false;

export function initializeTuner(view: TunerView | null = null): void {
  tunerView = view;
  // Cache DOM elements
  tunerModal = document.getElementById("tuner-modal");
  tunerContent = document.querySelector(".tuner-content");
  tunerCloseBtn = document.getElementById("tuner-close-btn");
  tunerMuteBtn = document.getElementById("tuner-mute-btn");
  tunerCentsBtn = document.getElementById("tuner-cents-btn");
  tunerHzBtn = document.getElementById("tuner-hz-btn");
  tunerRefInput = document.getElementById("tuner-ref-freq") as HTMLInputElement;
  tunerRefUpBtn = document.getElementById("tuner-ref-up");
  tunerRefDownBtn = document.getElementById("tuner-ref-down");
  tunerPitchIndicator = document.getElementById("tuner-pitch-indicator");
  tunerDisplay = document.querySelector(".tuner-display") as HTMLElement;
  tunerCurrentNote = document.getElementById("tuner-current-note");
  tunerNoteLeft = document.getElementById("tuner-note-left");
  tunerNoteRight = document.getElementById("tuner-note-right");
  tunerCentsValue = document.getElementById("tuner-cents-value");
  tunerCentsIndicator = document.getElementById("tuner-cents-indicator");

  tunerButtons = [
    document.getElementById("footer-tuner-btn"),
    document.getElementById("footer-compact-tuner-btn"),
    document.getElementById("nav-rail-tuner-btn"),
  ].filter((button): button is HTMLElement => Boolean(button));
  if (tunerButtons.length > 0) {
    tunerButtons.forEach((button) => button.addEventListener("click", () => (tunerState.isOpen ? closeTuner() : openTuner())));
  } else {
    console.error("[Tuner] TUNER button not found in footer!");
  }

  // Wire up tuner controls
  if (tunerCloseBtn) {
    tunerCloseBtn.addEventListener("click", closeTuner);
  }

  if (tunerMuteBtn) {
    tunerMuteBtn.addEventListener("click", toggleMute);
  }

  syncMuteButton();

  if (tunerCentsBtn) {
    tunerCentsBtn.addEventListener("click", () => setDisplayMode("cents"));
  }

  if (tunerHzBtn) {
    tunerHzBtn.addEventListener("click", () => setDisplayMode("hz"));
  }

  if (tunerRefInput) {
    tunerRefInput.addEventListener("change", onReferenceChange);
  }

  if (tunerRefUpBtn) {
    tunerRefUpBtn.addEventListener("click", () => adjustReference(0.1));
  }

  if (tunerRefDownBtn) {
    tunerRefDownBtn.addEventListener("click", () => adjustReference(-0.1));
  }

  // Close modal when clicking outside
  if (tunerModal) {
    tunerModal.addEventListener("mousedown", (e) => {
      if (e.target === tunerModal) {
        closeTuner();
      }
    });
  }

  window.addEventListener("mainPanelChanged", onMainPanelChanged);
  window.addEventListener("densityChanged", () => {
    if (tunerState.isOpen && inView !== belongsInView()) {
      putAway();
      putUp();
    }
  });

  initializeTunerIntonation(() => {
    if (tunerState.lastDetection) updateTunerDisplay(tunerState.lastDetection);
  });

  appendLog("Tuner initialized");
}

function belongsInView(): boolean {
  return Boolean(tunerView && tunerContent && document.getElementById("panel-tuner")) && isCompact();
}

function putUp(): void {
  if (!tunerModal) return;

  if (belongsInView()) {
    document.getElementById("panel-tuner")?.append(tunerContent!);
    tunerContent!.removeAttribute("aria-modal");
    inView = true;
    tunerView!.open();
    return;
  }

  if (tunerContent && tunerContent.parentElement !== tunerModal) {
    tunerModal.append(tunerContent);
    tunerContent.setAttribute("aria-modal", "true");
  }
  tunerModal.style.display = "flex";
}

function putAway(): void {
  if (tunerModal) {
    tunerModal.style.display = "none";
  }
  if (inView) {
    inView = false;
    tunerView?.close();
  }
}

/** Another view was chosen while the tuner was up as one. */
function onMainPanelChanged(): void {
  if (inView && document.documentElement.dataset.mainPanel !== "tuner") {
    inView = false;
    closeTuner();
  }
}

function setOpen(open: boolean): void {
  tunerState.isOpen = open;
  tunerButtons.forEach((button) => button.setAttribute("aria-pressed", String(open)));
  resetTunerSamples();
  resetIntonationReadings();
}

function showTuner(): void {
  if (!tunerModal) return;

  setOpen(true);
  putUp();
}

function hideTuner(): void {
  if (!tunerModal) return;

  setOpen(false);
  putAway();
}

export function openTuner(): void {
  if (!tunerModal) return;

  showTuner();

  // The tuner listens only while it is open
  startTuner();
  
  // Also send the current live mode state
  postMessage({
    type: "tuner",
    action: "setLiveMode",
    liveMode: tunerState.isLive,
  });

  appendLog("Tuner opened");
}

export function closeTuner(): void {
  if (!tunerModal) return;

  hideTuner();

  // Stop the tuner
  stopTuner();

  appendLog("Tuner closed");
}

function startTuner(): void {
  const message = {
    type: "tuner",
    action: "start",
    referenceFrequency: tunerState.referenceFrequency,
  };
  console.log("[Tuner] Sending start message:", JSON.stringify(message));
  appendLog(`Tuner sending: ${JSON.stringify(message)}`);
  postMessage(message);
}

function stopTuner(): void {
  const message = {
    type: "tuner",
    action: "stop",
  };
  console.log("[Tuner] Sending stop message:", JSON.stringify(message));
  appendLog(`Tuner sending: ${JSON.stringify(message)}`);
  postMessage(message);
}

// The mute button is pressed while the output is silenced.
function syncMuteButton(): void {
  if (tunerMuteBtn) {
    const muted = !tunerState.isLive;
    tunerMuteBtn.classList.toggle("muted", muted);
    tunerMuteBtn.setAttribute("aria-pressed", String(muted));
    tunerMuteBtn.title = muted ? tr("common.unmuteOutput") : tr("tuner.muteOutputWhileTuning");
  }
}

// When live mode is ON: audio passes through DSP while tuning.
// When live mode is OFF: output is silent while tuning (just tuner display).
function setLiveMode(liveMode: boolean): void {
  tunerState.isLive = liveMode;
  syncMuteButton();

  postMessage({
    type: "tuner",
    action: "setLiveMode",
    liveMode,
  });

  appendLog(`Tuner live mode: ${liveMode ? tr("tuner.onAudioThrough") : tr("tuner.offSilent")}`);
}

function toggleMute(): void {
  setLiveMode(!tunerState.isLive);
}

function setDisplayMode(mode: "cents" | "hz"): void {
  tunerState.displayMode = mode;

  if (tunerCentsBtn) {
    tunerCentsBtn.classList.toggle("active", mode === "cents");
  }

  if (tunerHzBtn) {
    tunerHzBtn.classList.toggle("active", mode === "hz");
  }

  // Update the display
  if (tunerState.lastDetection) {
    updateTunerDisplay(tunerState.lastDetection);
  }
}

function onReferenceChange(): void {
  if (!tunerRefInput) return;

  const value = parseFloat(tunerRefInput.value);
  if (isNaN(value) || value < 400 || value > 480) {
    tunerRefInput.value = tunerState.referenceFrequency.toFixed(1);
    return;
  }

  tunerState.referenceFrequency = value;
  setIntonationReference(value);

  postMessage({
    type: "tuner",
    action: "setReference",
    referenceFrequency: value,
  });

  appendLog(`Tuner reference: ${value} Hz`);
}

function adjustReference(delta: number): void {
  if (!tunerRefInput) return;

  const newValue = Math.max(400, Math.min(480, tunerState.referenceFrequency + delta));
  tunerState.referenceFrequency = newValue;
  setIntonationReference(newValue);
  tunerRefInput.value = newValue.toFixed(1);

  postMessage({
    type: "tuner",
    action: "setReference",
    referenceFrequency: newValue,
  });
}

export function handleTunerUpdate(data: TunerData): void {
  if (!tunerState.isOpen) {
    return;
  }

  // The intonation check measures each note's sustain itself, from the unsmoothed readings.
  pushIntonationReading({ detected: data.detected, frequency: data.frequency, levelDb: data.levelDb });

  if (!data.detected) {
    resetTunerSamples();
    tunerState.lastDetection = data;
    updateTunerDisplay(data);
    return;
  }

  // Cents are relative to the note named, so readings of two notes do not average: E at +45
  // and F at -45 would come out as F in tune.
  const noteName = data.noteName ?? "";
  if (noteName !== tunerSampleNoteName) {
    resetTunerSamples();
    tunerSampleNoteName = noteName;
  }

  const centOffset = data.centOffset ?? 0;
  const frequency = data.frequency ?? 0;
  const confidence = data.confidence ?? 0;
  addTunerSample({ centOffset, frequency, confidence });
  const averaged = getAveragedSample();
  if (averaged) {
    data = {
      ...data,
      centOffset: averaged.centOffset,
      frequency: averaged.frequency,
      confidence: averaged.confidence,
    };
  }

  tunerState.lastDetection = data;
  updateTunerDisplay(data);
}

function updateTunerDisplay(data: TunerData): void {
  if (!tunerDisplay || !tunerPitchIndicator || !tunerCurrentNote || 
      !tunerNoteLeft || !tunerNoteRight || !tunerCentsValue || !tunerCentsIndicator) {
    return;
  }

  if (!data.detected) {
    // No pitch detected
    tunerDisplay.classList.add("no-signal");
    tunerDisplay.classList.remove("fret-mode");
    tunerCurrentNote.textContent = "-";
    tunerNoteLeft.textContent = "-";
    tunerNoteRight.textContent = "-";
    tunerCentsValue.textContent = "-";
    tunerCentsIndicator.textContent = "";
    tunerPitchIndicator.style.left = "50%";
    tunerPitchIndicator.classList.remove("in-tune");
    return;
  }

  tunerDisplay.classList.remove("no-signal");

  // Update note display
  const rawNoteName = (data.noteName ?? "").trim();
  const noteName = rawNoteName.length > 0 ? rawNoteName : "?";
  const baseNoteName = noteName.includes("/") ? noteName.split("/")[0] : noteName;
  tunerCurrentNote.textContent = baseNoteName || "?";

  // Update adjacent notes
  const adjacentNotes = rawNoteName.length > 0 ? getAdjacentNotes(rawNoteName) : { left: "-", right: "-" };
  tunerNoteLeft.textContent = adjacentNotes.left;
  tunerNoteRight.textContent = adjacentNotes.right;

  // With a string set for the intonation check, the readout is the fret and how far out it is.
  const fretView = intonationReadout(data.frequency ?? 0);
  tunerDisplay.classList.toggle("fret-mode", fretView !== null);
  if (fretView) {
    tunerCurrentNote.textContent = fretView.fret;
    tunerNoteLeft.textContent = fretView.left;
    tunerNoteRight.textContent = fretView.right;
  }

  // Update cents/Hz display
  const centOffset = fretView ? fretView.cents : (data.centOffset ?? 0);
  if (tunerState.displayMode === "cents") {
    const sign = centOffset >= 0 ? "+" : "";
    tunerCentsValue.textContent = `${sign}${centOffset.toFixed(1)}`;
  } else {
    // Show frequency
    const freq = data.frequency ?? 0;
    tunerCentsValue.textContent = tr("common.hz", { value: freq.toFixed(1) });
  }

  // Update cents indicator (flat/sharp arrow)
  if (Math.abs(centOffset) < 3) {
    tunerCentsIndicator.innerHTML = getCheckmarkSvg();
    tunerCentsIndicator.style.color = "#40c080";
  } else if (centOffset < 0) {
    tunerCentsIndicator.textContent = "<";
    tunerCentsIndicator.style.color = "#e07848";
  } else {
    tunerCentsIndicator.textContent = ">";
    tunerCentsIndicator.style.color = "#e07848";
  }

  // Update pitch indicator position (map -50 to +50 cents to 0% to 100%)
  const position = 50 + (centOffset / 50) * 45; // Clamp movement to 45% each direction
  tunerPitchIndicator.style.left = `${Math.max(5, Math.min(95, position))}%`;

  // Show green when in tune (within ±3 cents)
  const isInTune = Math.abs(centOffset) < 3;
  tunerPitchIndicator.classList.toggle("in-tune", isInTune);
}

export function handleTunerStarted(referenceFrequency: number): void {
  tunerState.referenceFrequency = referenceFrequency;
  setIntonationReference(referenceFrequency);
  if (tunerRefInput) {
    tunerRefInput.value = referenceFrequency.toFixed(1);
  }
  if (!tunerState.isOpen) {
    showTuner();
  }
  appendLog(`Tuner started (ref: ${referenceFrequency} Hz)`);
}

export function handleTunerStopped(): void {
  if (tunerState.isOpen) {
    hideTuner();
  }
  appendLog("Tuner stopped");
}

export function handleTunerReferenceChanged(referenceFrequency: number): void {
  tunerState.referenceFrequency = referenceFrequency;
  setIntonationReference(referenceFrequency);
  if (tunerRefInput) {
    tunerRefInput.value = referenceFrequency.toFixed(1);
  }
  appendLog(`Tuner reference changed: ${referenceFrequency} Hz`);
}

export function handleTunerLiveModeChanged(liveMode: boolean): void {
  tunerState.isLive = liveMode;
  syncMuteButton();
  appendLog(`Tuner live mode: ${liveMode ? tr("tuner.onAudioThrough") : tr("tuner.offSilent")}`);
}
