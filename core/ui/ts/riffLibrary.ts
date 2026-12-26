import { armRiffCapture, deleteRiff, getRiffLibrary, importRiffWav, markRiffUsed, previewCapturedRiffRange, previewRiffTake, saveRiffTake, sendAddRiffAsLooperLayer, setMetronome, setRiffFavorite, setRiffLibraryPath, setRiffPreviewRegion, stopPreviewPlayback, stopRiffCapture, trimCapturedRiff } from "./bridge.js";
import { showConfirm } from "./dialogs.js";
import { cancelNewRiff, noteTakeAtOpening } from "./riffUnsavedTake.js";
import { Features, isFeatureEnabled } from "./featureFlags.js";
import { bindRecordButton } from "./autoRecord.js";
import { computeBarsFromSamples, renderRiffRecorder } from "./riffRecorder.js";
import { requestLooperRender } from "./looper/refresh.js";
import { appendLog } from "./logging.js";
import { getLooperStatus } from "./looper/state.js";
import { showNotification } from "./notifications.js";
import { bindRiffEditorModal, openImportedRiffSaveModal, openRiffEditorModal } from "./riffEditorModal.js";
import { bindCaptureForm, isCaptureClickEnabled, readCaptureCountIn, readCaptureSaveFields, readCaptureTiming, renderCaptureSaveFields, resetCaptureSaveFields, takeMetronomeTempo } from "./riffCaptureForm.js";
import { isUseRiffPresetOnPlaybackEnabled } from "./riffEditorSupport.js";
import { uiState } from "./state.js";
import type { RiffCaptureState, RiffLibrary } from "./types.js";
import { arrayBufferToBase64, parseWavMetadata } from "./utils.js";
import { getPlaySvg, getStopSvg } from "./iconAssets.js";
import { bindRiffLibraryToolbar, renderRiffLibraryListDom, toggleRiffTag } from "./riffLibraryList.js";
import type { RiffFilterMode } from "./riffLibraryList.js";
import { clampRatioRange } from "./waveform/range.js";
import type { RangeHandle, RatioRange } from "./waveform/range.js";
import { bindRangeSelect } from "./waveform/rangeSelect.js";
import { drawWaveform } from "./waveform/render.js";
import { tr } from "./i18n.js";

let capturedPreviewAnimationFrame: number | null = null;
let capturedPreviewActive = false;
let capturedPreviewStartMs = 0;
let capturedPreviewDurationMs = 0;
let capturedPreviewProgress = 0;
let activeRiffTakePreviewId = "";
let trimStartRatio = 0;
let trimEndRatio = 1;
// Mirrors the gesture controller's steered marker so renderCapturedWaveform()
// can draw the focus ring without reaching into the controller mid-draw.
let selectedTrimHandle: RangeHandle = "start";
let pendingImportedRiffTitle = "";
let pendingImportedRiffSavePrompt = false;
// ARM state: true when armed (click playing, waiting for input signal)
let isArmed = false;
// Live waveform during active recording (populated by riffCaptureProgress messages)
let liveWaveformPeaks: number[] = [];
let riffSearchQuery = "";
let riffFilterMode: RiffFilterMode = "all";
let riffSelectedTags: string[] = [];

export function openRiffCaptureModal(): void {
  const modal = document.getElementById("riff-capture-modal") as HTMLDivElement | null;
  if (!modal) {
    return;
  }
  // The metronome's tempo, so that it is not typed twice.
  takeMetronomeTempo();
  const clickEnabledInput = document.getElementById("riff-capture-enable-click") as HTMLInputElement | null;
  if (clickEnabledInput) clickEnabledInput.checked = uiState.riffCapture?.metronomeClickEnabled ?? false;
  noteTakeAtOpening();
  modal.style.display = "flex";
}

function startRiffCaptureFromModal(): boolean {
  if (isArmed || uiState.riffCapture?.active) {
    return false;
  }

  const timing = readCaptureTiming();
  const bars = 64;
  const countInBars = readCaptureCountIn();

  armRiffCapture({ ...timing, bars, countInBars, metronomeClickEnabled: isCaptureClickEnabled(), patternType: "click" });
  isArmed = true;
  appendLog(`riff capture armed → unlimited (64-bar buffer) @ ${timing.tempoBpm} bpm (${timing.timeSigNum}/${timing.timeSigDen}), count-in: ${countInBars} bars (waiting for signal)`);
  renderRiffCaptureStatus();
  return true;
}

function closeRiffCaptureModal(): void {
  const modal = document.getElementById("riff-capture-modal") as HTMLDivElement | null;
  if (!modal) return;
  if (isArmed || uiState.riffCapture?.active) {
    isArmed = false;
    stopRiffCapture(true);
    setMetronome({ enabled: false });
    renderRiffCaptureStatus();
  }
  if (capturedPreviewActive) { stopCapturedPreviewAnimation(); stopPreviewPlayback(); }
  resetCaptureSaveFields();
  pendingImportedRiffTitle = "";
  pendingImportedRiffSavePrompt = false;
  modal.style.display = "none";
}

const deriveImportedRiffTitle = (fileName: string): string => fileName.replace(/\.[^./\\]+$/, "").trim();

export function promptImportedRiffSave(): void {
  const captureModal = document.getElementById("riff-capture-modal") as HTMLDivElement | null;
  const titleOverride = pendingImportedRiffTitle;
  pendingImportedRiffTitle = "";
  pendingImportedRiffSavePrompt = false;
  if (captureModal) captureModal.style.display = "none";
  openImportedRiffSaveModal(titleOverride, forgetCapturedTake);
}

export function applyRiffLibraryState(library: Partial<RiffLibrary>): void {
  uiState.riffLibrary = {
    path: typeof library.path === "string" ? library.path : uiState.riffLibrary?.path ?? "",
    riffs: Array.isArray(library.riffs) ? library.riffs : uiState.riffLibrary?.riffs ?? [],
  };
  if (activeRiffTakePreviewId && !isLibraryTakeId(activeRiffTakePreviewId)) {
    activeRiffTakePreviewId = "";
  }
  // Keep the Settings -> General -> Riff Library Storage field in sync even when the
  // Jam Riff Library section is hidden.
  const pathInput = document.getElementById("riff-library-path") as HTMLInputElement | null;
  if (pathInput && document.activeElement !== pathInput) {
    pathInput.value = uiState.riffLibrary.path;
  }
  // Every full state carries the library. While neither the Jam riffs section nor the
  // capture modal is up, the list is left alone: showing the section renders it.
  if (isRiffLibraryShown() || isRiffCaptureModalOpen()) {
    renderRiffLibraryPanel();
  }
  requestLooperRender();
}

function isRiffLibraryShown(): boolean {
  const section = document.getElementById("jam-section-panel-riffs");
  return Boolean(section && !section.hidden && document.getElementById("panel-jam")?.classList.contains("active"));
}

function isRiffCaptureModalOpen(): boolean {
  const modal = document.getElementById("riff-capture-modal");
  return Boolean(modal && modal.style.display !== "none" && modal.style.display !== "");
}

export function applyRiffCaptureState(capture: Partial<RiffCaptureState>): void {
  const previousTakeId = uiState.riffCapture?.takeId ?? "";
  // Update module-level armed state
  if (typeof capture.armed === "boolean") {
    isArmed = capture.armed;
  }
  // Arming ends when the signal starts the take; the engine says so by starting it (and finishing
  // it, when the buffer fills), never with `armed` itself. Left set, a take the engine finished on
  // its own still read "Armed · waiting for signal", and Stop or Close then cancelled it, throwing
  // the finished take away.
  if (capture.active === true || capture.complete === true) {
    isArmed = false;
  }
  // A real recording clears any lingering failed-import save prompt.
  if (capture.active === true || capture.armed === true) { pendingImportedRiffTitle = ""; pendingImportedRiffSavePrompt = false; }
  if (capture.active === false) liveWaveformPeaks = [];
  uiState.riffCapture = {
    active: Boolean(capture.active),
    complete: Boolean(capture.complete),
    armed: isArmed,
    takeId: typeof capture.takeId === "string" ? capture.takeId : uiState.riffCapture?.takeId ?? "",
    bars: typeof capture.bars === "number" ? capture.bars : uiState.riffCapture?.bars ?? 1,
    tempoBpm: typeof capture.tempoBpm === "number" ? capture.tempoBpm : uiState.riffCapture?.tempoBpm ?? 120,
    timeSigNum: typeof capture.timeSigNum === "number" ? capture.timeSigNum : uiState.riffCapture?.timeSigNum ?? 4,
    timeSigDen: typeof capture.timeSigDen === "number" ? capture.timeSigDen : uiState.riffCapture?.timeSigDen ?? 4,
    metronomeClickEnabled: typeof capture.metronomeClickEnabled === "boolean"
      ? capture.metronomeClickEnabled
      : uiState.riffCapture?.metronomeClickEnabled ?? true,
    capturedSamples: typeof capture.capturedSamples === "number" ? capture.capturedSamples : uiState.riffCapture?.capturedSamples ?? 0,
    sampleRate: typeof capture.sampleRate === "number" ? capture.sampleRate : uiState.riffCapture?.sampleRate ?? 0,
    hasAudio: typeof capture.hasAudio === "boolean" ? capture.hasAudio : uiState.riffCapture?.hasAudio ?? false,
    waveformPeaks: Array.isArray(capture.waveformPeaks)
      ? capture.waveformPeaks.filter((value): value is number => typeof value === "number")
      : uiState.riffCapture?.waveformPeaks ?? [],
    // Preserve barAlignOffsetSamples from riffCaptureStarted across state updates
    barAlignOffsetSamples: typeof capture.barAlignOffsetSamples === "number"
      ? capture.barAlignOffsetSamples
      : uiState.riffCapture?.barAlignOffsetSamples ?? 0,
  };

  if (pendingImportedRiffSavePrompt
    && uiState.riffCapture.complete
    && uiState.riffCapture.hasAudio
    && !uiState.riffCapture.active) {
    promptImportedRiffSave();
  }

  const shouldResetTrim = !uiState.riffCapture.hasAudio
    || uiState.riffCapture.takeId !== previousTakeId
    || Array.isArray(capture.waveformPeaks);
  if (shouldResetTrim) {
    trimStartRatio = 0;
    trimEndRatio = 1;
  }

  // Auto-apply bar-aligned trim start when capture completes in arm mode
  if (capture.complete && capture.hasAudio) {
    const offset = uiState.riffCapture.barAlignOffsetSamples ?? 0;
    const total = uiState.riffCapture.capturedSamples;
    if (offset > 0 && total > 0 && offset < total * 0.5) {
      trimStartRatio = offset / total;
    }
  }

  if (!uiState.riffCapture.hasAudio) {
    stopCapturedPreviewAnimation();
  }

  renderRiffCaptureStatus();
  syncTrimControlsFromState();
  renderCapturedWaveform();
  renderCapturedPlayButton();
}

/** The pending take is saved or thrown away: New Riff starts empty. */
export function forgetCapturedTake(): void {
  applyRiffCaptureState({ active: false, complete: false, takeId: "", capturedSamples: 0, sampleRate: 0, hasAudio: false, waveformPeaks: [], barAlignOffsetSamples: 0 });
}

/** Sets the markers of the take in New Riff. */
export function markCapturedTake(startRatio: number, endRatio: number): void {
  ({ start: trimStartRatio, end: trimEndRatio } = clampTrimRange(startRatio, endRatio));
  syncTrimControlsFromState();
  renderCapturedWaveform();
}

/** Called with periodic waveform updates during active recording */
export function applyRiffCaptureProgress(capturedSamples: number, peaks: number[]): void {
  liveWaveformPeaks = peaks;
  if (uiState.riffCapture) {
    uiState.riffCapture = { ...uiState.riffCapture, capturedSamples };
  }
  renderCapturedWaveform();
}

function stopCapturedPreviewAnimation(resetProgress = true): void {
  capturedPreviewActive = false;
  if (capturedPreviewAnimationFrame !== null) {
    cancelAnimationFrame(capturedPreviewAnimationFrame);
    capturedPreviewAnimationFrame = null;
  }
  if (resetProgress) {
    capturedPreviewProgress = 0;
  }
  renderCapturedPlayButton();
}

function startCapturedPreviewAnimation(): void {
  const capture = uiState.riffCapture;
  const durationSec = capture && capture.sampleRate > 0 ? getTrimWindowDurationSec() : 0;
  if (!capture?.hasAudio || durationSec <= 0) {
    stopCapturedPreviewAnimation();
    renderCapturedWaveform();
    return;
  }

  stopCapturedPreviewAnimation(false);
  capturedPreviewActive = true;
  capturedPreviewStartMs = performance.now();
  previewStartRatio = clampTrimRange(trimStartRatio, trimEndRatio).start;
  capturedPreviewDurationMs = durationSec * 1000;
  capturedPreviewProgress = 0;
  renderCapturedPlayButton();

  const step = (now: number) => {
    if (!capturedPreviewActive) {
      return;
    }
    // The window can change under us: dragging a marker retunes the engine loop
    // live, so re-read the length each frame rather than trusting the one
    // captured when playback started.
    const windowMs = getTrimWindowDurationSec() * 1000;
    const elapsed = now - capturedPreviewStartMs;

    if (isCapturedRepeatEnabled()) {
      // The engine wraps the audio in place and never reports completion, so
      // the playhead wraps with it. This is still a wall-clock estimate and
      // will drift from the engine over many cycles — it is an affordance for
      // "something is playing and roughly where", not a transport position.
      capturedPreviewProgress = windowMs > 0 ? (elapsed % windowMs) / windowMs : 0;
      renderCapturedWaveform();
      capturedPreviewAnimationFrame = requestAnimationFrame(step);
      return;
    }

    capturedPreviewDurationMs = windowMs;
    capturedPreviewProgress = Math.max(0, Math.min(1, capturedPreviewDurationMs > 0 ? elapsed / capturedPreviewDurationMs : 1));
    renderCapturedWaveform();
    if (capturedPreviewProgress >= 1) {
      stopCapturedPreviewAnimation();
      renderCapturedWaveform();
      return;
    }
    capturedPreviewAnimationFrame = requestAnimationFrame(step);
  };

  capturedPreviewAnimationFrame = requestAnimationFrame(step);
}

function isCapturedPreviewId(previewId: string): boolean {
  const takeId = uiState.riffCapture?.takeId ?? "";
  return Boolean(previewId) && (previewId === takeId || previewId === "captured-take");
}

function isLibraryTakeId(takeId: string): boolean {
  if (!takeId) {
    return false;
  }
  const riffs = uiState.riffLibrary?.riffs ?? [];
  return riffs.some((riff) => riff.takes.some((take) => take.id === takeId));
}

// Arrow-key step sizes for a trim marker, in seconds. Riffs are short and the
// markers usually land on a transient, so the fine step is far tighter than
// the Practice Tool’s equivalent.
const TRIM_NUDGE_STEP_SEC = { fine: 0.01, coarse: 0.1 };

/** Shortest crop window the markers may describe, as a ratio of the take. */
const MIN_TRIM_SPAN_RATIO = 0.001;

function clampTrimRange(start: number, end: number): { start: number; end: number; swapped: boolean } {
  const range = clampRatioRange(start, end, MIN_TRIM_SPAN_RATIO);
  return { start: range.startRatio, end: range.endRatio, swapped: range.swapped };
}

function getCaptureDurationSec(): number {
  const capture = uiState.riffCapture;
  if (!capture || capture.sampleRate <= 0 || capture.capturedSamples <= 0) {
    return 0;
  }
  return capture.capturedSamples / capture.sampleRate;
}

function getTrimWindowDurationSec(): number {
  const totalDuration = getCaptureDurationSec();
  const range = clampTrimRange(trimStartRatio, trimEndRatio);
  return Math.max(0, totalDuration * (range.end - range.start));
}

function updateTrimLabels(): void {
  const startLabel = document.getElementById("riff-trim-start-label");
  const endLabel = document.getElementById("riff-trim-end-label");
  if (!startLabel || !endLabel) {
    return;
  }
  const totalDuration = getCaptureDurationSec();
  const range = clampTrimRange(trimStartRatio, trimEndRatio);
  startLabel.textContent = `${(totalDuration * range.start).toFixed(2)}s`;
  endLabel.textContent = `${(totalDuration * range.end).toFixed(2)}s`;

  const barsDisplay = document.getElementById("riff-capture-bars-display");
  if (barsDisplay) {
    const hasAudio = Boolean(uiState.riffCapture?.hasAudio);
    barsDisplay.textContent = hasAudio ? tr("looper.bars", { count: computeBarsFromTrimWindow() }) : tr("riffs.barsNone");
  }
}

function syncTrimControlsFromState(): void {
  const hasAudio = Boolean(uiState.riffCapture?.hasAudio);
  const cropBtn = document.getElementById("riff-capture-trim") as HTMLButtonElement | null;
  if (cropBtn) {
    cropBtn.disabled = !hasAudio;
  }
  updateTrimLabels();
}

// A drag emits a marker update per pointer event. Each one costs the engine a
// region rebuild (a fresh wrap crossfade) behind the DSP lock, so coalesce them
// the way the Practice Tool does. A start marker is heard from once it rests.
const REGION_SEND_DEBOUNCE_MS = 80;
let regionSendTimer: ReturnType<typeof setTimeout> | null = null;
let previewStartRatio = 0; // the start the preview plays from

function sendPreviewRegionNow(): void {
  const range = clampTrimRange(trimStartRatio, trimEndRatio);
  // The engine plays from a start that moved at once, so the playhead goes there too.
  if (range.start !== previewStartRatio) capturedPreviewStartMs = performance.now();
  previewStartRatio = range.start;
  setRiffPreviewRegion(range.start, range.end, isCapturedRepeatEnabled());
}

function scheduleRegionSend(): void {
  if (regionSendTimer !== null) {
    clearTimeout(regionSendTimer);
  }
  regionSendTimer = setTimeout(() => {
    regionSendTimer = null;
    if (capturedPreviewActive) {
      sendPreviewRegionNow();
    }
  }, REGION_SEND_DEBOUNCE_MS);
}

/** Writes a range from the gesture controller into the markers. Already
 * clamped; the controller renders.
 *
 * Every pointer and keyboard gesture funnels through here, so this is also
 * where a preview that is already playing gets retuned — drag a marker mid
 * playback and the loop follows, instead of the audio staying on the range it
 * started with while the markers say something else. */
function applyTrimRange(range: RatioRange): void {
  trimStartRatio = range.startRatio;
  trimEndRatio = range.endRatio;
  updateTrimLabels();
  if (capturedPreviewActive) {
    scheduleRegionSend();
  }
}

function isCapturedRepeatEnabled(): boolean {
  const repeatInput = document.getElementById("riff-capture-repeat") as HTMLInputElement | null;
  return Boolean(repeatInput?.checked);
}

/** Repeat is the engine’s job now: it loops the take in place with a crossfade
 * at the seam, so a completed preview really has finished and there is nothing
 * for the UI to re-request. Both of these stay as no-ops rather than
 * disappearing, because messages.ts uses the return value to decide whether a
 * preview-stopped message means "playback ended" or "a loop cycle turned over". */
export function handleCapturedPreviewComplete(previewId: string): boolean {
  void previewId;
  return false;
}

export function handleSavedRiffPreviewComplete(previewId: string): boolean {
  void previewId;
  return false;
}

export function handleRiffPreviewPlayback(phase: "start" | "stop", previewId: string): void {
  const capturedPreview = isCapturedPreviewId(previewId);
  const libraryTakePreview = isLibraryTakeId(previewId);

  if (phase === "start") {
    if (capturedPreview) {
      activeRiffTakePreviewId = "";
      renderRiffTakePreviewButtons();
      startCapturedPreviewAnimation();
      return;
    }
    if (libraryTakePreview) {
      stopCapturedPreviewAnimation();
      renderCapturedWaveform();
      activeRiffTakePreviewId = previewId;
      renderRiffTakePreviewButtons();
    }
    return;
  }

  if (capturedPreview) {
    stopCapturedPreviewAnimation();
    renderCapturedWaveform();
  }
  if (!previewId || activeRiffTakePreviewId === previewId || libraryTakePreview) {
    activeRiffTakePreviewId = "";
    renderRiffTakePreviewButtons();
  }
}

function renderCapturedWaveform(): void {
  const canvas = document.getElementById("riff-capture-waveform") as HTMLCanvasElement | null;
  if (!canvas) {
    return;
  }

  const isRecording = Boolean(uiState.riffCapture?.active);
  // Live peaks while the take is being recorded, the finalized set afterwards.
  const peaks = isRecording && liveWaveformPeaks.length > 0
    ? liveWaveformPeaks
    : (uiState.riffCapture?.waveformPeaks ?? []);
  const hasAudio = peaks.length > 0 && (Boolean(uiState.riffCapture?.hasAudio) || isRecording);

  if (isRecording) {
    // Recording draws a different picture: how far into the 64-bar buffer we
    // are, with the rest darkened and a head at the write position. The trim
    // markers are meaningless until there is a finished take to trim.
    const recordedRatio = liveRecordingFillRatio();
    drawWaveform(canvas, {
      lanes: hasAudio ? [peaks] : [],
      empty: { text: tr("riffs.waitingForSignal") },
      mode: "recording",
      traceLimitRatio: recordedRatio,
      shadeAfterRatio: recordedRatio,
      playhead: { ratio: recordedRatio },
    });
    return;
  }

  const trimRange = clampTrimRange(trimStartRatio, trimEndRatio);
  drawWaveform(canvas, {
    lanes: hasAudio ? [peaks] : [],
    range: hasAudio
      ? {
          startRatio: trimRange.start,
          endRatio: trimRange.end,
          selectedHandle: selectedTrimHandle,
          tone: "active",
          // Darkened rather than tinted: cropping discards what falls outside
          // the markers, and showing that directly is the whole point here.
          emphasis: "shade",
        }
      : null,
    // The preview playhead runs inside the trim window, not across the take.
    playhead: hasAudio && capturedPreviewActive
      ? {
          ratio: trimRange.start + capturedPreviewProgress * (trimRange.end - trimRange.start),
          // Runs inside the markers, so it wears the range's colour rather
          // than the neutral transport cursor.
          tone: "range",
        }
      : null,
  });
}

/** How far through the 64-bar capture buffer the recording has got, 0..1. */
function liveRecordingFillRatio(): number {
  const capture = uiState.riffCapture;

  if (!capture || capture.sampleRate <= 0 || liveWaveformPeaks.length === 0) {
    return 1;
  }

  const secondsPerBeat = 60 / Math.max(1, capture.tempoBpm);
  const beatsPerBar = capture.timeSigNum * (4 / Math.max(1, capture.timeSigDen));
  const bufferSamples = capture.sampleRate * secondsPerBeat * beatsPerBar * 64;
  const samplesPerPeak = Math.max(1, Math.ceil(bufferSamples / 256));
  return Math.min(1, capture.capturedSamples / Math.max(1, liveWaveformPeaks.length * samplesPerPeak));
}

function renderCapturedPlayButton(): void {
  const playCaptureBtn = document.getElementById("riff-capture-play") as HTMLButtonElement | null;
  if (!playCaptureBtn) {
    return;
  }

  const hasAudio = Boolean(uiState.riffCapture?.hasAudio);
  const hideWhileRecording = Boolean(uiState.riffCapture?.active) || isArmed;
  playCaptureBtn.disabled = !hasAudio;
  playCaptureBtn.innerHTML = capturedPreviewActive ? getStopSvg() : getPlaySvg();
  playCaptureBtn.classList.add("riff-icon-btn");
  playCaptureBtn.classList.toggle("hidden", hideWhileRecording || !hasAudio);

  const trimBtn = document.getElementById("riff-capture-trim") as HTMLButtonElement | null;
  if (trimBtn) {
    trimBtn.disabled = !hasAudio;
  }
}

function renderRiffTakePreviewButtons(): void {
  const list = document.getElementById("riff-library-list");
  if (!list) {
    return;
  }
  const buttons = Array.from(list.querySelectorAll<HTMLButtonElement>(".riff-preview-btn"));
  buttons.forEach((button) => {
    const takeId = button.dataset.takeId ?? "";
    const active = Boolean(takeId) && takeId === activeRiffTakePreviewId;
    button.innerHTML = active ? getStopSvg() : getPlaySvg();
    button.classList.toggle("is-playing", active);
    button.title = active ? tr("common.stopPreview") : tr("common.preview");
    button.setAttribute("aria-label", active ? tr("common.stopPreview") : tr("common.preview"));
    button.closest(".riff-card")?.classList.toggle("is-playing", active);
  });
}

async function importDroppedRiffAudio(file: File): Promise<void> {
  const lowerName = file.name.toLowerCase();
  const isAudio = lowerName.endsWith(".wav") || lowerName.endsWith(".aif") || lowerName.endsWith(".aiff")
    || lowerName.endsWith(".mp3")
    || file.type === "audio/wav" || file.type === "audio/x-wav"
    || file.type === "audio/aiff" || file.type === "audio/x-aiff"
    || file.type === "audio/mpeg" || file.type === "audio/mp3";
  if (!isAudio) {
    showNotification(tr("riffs.onlyWavAiffAndMp3"));
    return;
  }

  const dataBuffer = await file.arrayBuffer();
  const wavInfo = parseWavMetadata(dataBuffer);

  const { tempoBpm, timeSigNum, timeSigDen } = readCaptureTiming();
  const bars = wavInfo
    ? computeBarsFromSamples(wavInfo.numFrames, wavInfo.sampleRate, tempoBpm, timeSigNum, timeSigDen)
    : undefined;

  pendingImportedRiffTitle = deriveImportedRiffTitle(file.name);
  pendingImportedRiffSavePrompt = true;

  const importPayload: {
    data: string;
    fileName?: string;
    tempoBpm: number;
    timeSigNum: number;
    timeSigDen: number;
    bars?: number;
    patternType: "click";
  } = {
    data: arrayBufferToBase64(dataBuffer),
    fileName: file.name,
    tempoBpm,
    timeSigNum,
    timeSigDen,
    patternType: "click",
  };
  if (typeof bars === "number") {
    importPayload.bars = bars;
  }

  importRiffWav(importPayload);

  if (wavInfo) {
    appendLog(`riff audio import requested → ${file.name} (${wavInfo.sampleRate} Hz, ${wavInfo.channels} ch, ${bars} bars)`);
  } else {
    appendLog(`riff audio import requested → ${file.name} (UI metadata unavailable, backend decode pending)`);
  }
  showNotification(tr("riffs.importingAudioIntoCurrentTake"), file.name);
}

export async function handleDroppedRiffAudioFiles(files: File[]): Promise<boolean> {
  const audioFile = files.find((file) => {
    const lower = file.name.toLowerCase();
    return lower.endsWith(".wav") || lower.endsWith(".aif") || lower.endsWith(".aiff")
      || lower.endsWith(".mp3")
      || file.type === "audio/wav" || file.type === "audio/x-wav"
      || file.type === "audio/aiff" || file.type === "audio/x-aiff"
      || file.type === "audio/mpeg" || file.type === "audio/mp3";
  });
  if (!audioFile) {
    return false;
  }

  await importDroppedRiffAudio(audioFile);
  return true;
}

function renderRiffCaptureStatus(): void {
  const capture = uiState.riffCapture;
  renderRiffRecorder(capture, isArmed);

  renderCaptureSaveFields(Boolean(capture?.hasAudio));
}

/** The time signature the take was recorded in. */
function capturedTimeSignature(): { timeSigNum: number; timeSigDen: number } {
  return { timeSigNum: uiState.riffCapture?.timeSigNum || 4, timeSigDen: uiState.riffCapture?.timeSigDen || 4 };
}

/** Compute bar count from the current trim window + tempo inputs. Used for saving. */
function computeBarsFromTrimWindow(): number {
  const trimDurationSec = getTrimWindowDurationSec();
  if (trimDurationSec <= 0) {
    return uiState.riffCapture?.bars ?? 1;
  }
  const { tempoBpm } = readCaptureTiming();
  const { timeSigNum, timeSigDen } = capturedTimeSignature();
  const sampleRate = uiState.riffCapture?.sampleRate ?? 44100;
  const trimSamples = Math.round(trimDurationSec * sampleRate);
  return computeBarsFromSamples(trimSamples, sampleRate, tempoBpm, timeSigNum, timeSigDen);
}


function bindRiffLibraryActions(): void {
  const pathInput = document.getElementById("riff-library-path") as HTMLInputElement | null;
  const pathSaveBtn = document.getElementById("riff-library-path-save") as HTMLButtonElement | null;
  const refreshBtn = document.getElementById("riff-library-refresh") as HTMLButtonElement | null;
  const openCaptureModalBtn = document.getElementById("riff-open-capture-modal") as HTMLButtonElement | null;
  const footerRecordButton = document.getElementById("footer-riff-record-btn") as HTMLButtonElement | null;
  const captureModal = document.getElementById("riff-capture-modal") as HTMLDivElement | null;
  const captureModalCloseBtn = document.getElementById("riff-capture-modal-close") as HTMLButtonElement | null;
  const captureModalCancelBtn = document.getElementById("riff-capture-modal-cancel") as HTMLButtonElement | null;
  const recordToggleBtn = document.getElementById("riff-capture-record-toggle") as HTMLButtonElement | null;
  const playCaptureBtn = document.getElementById("riff-capture-play") as HTMLButtonElement | null;
  const trimButton = document.getElementById("riff-capture-trim") as HTMLButtonElement | null;
  bindRiffEditorModal();
  bindCaptureForm();

  if (pathSaveBtn && pathSaveBtn.dataset.bound !== "true") {
    pathSaveBtn.dataset.bound = "true";
    pathSaveBtn.addEventListener("click", () => {
      const path = pathInput?.value.trim() ?? "";
      if (!path) {
        showNotification(tr("riffs.riffLibraryPathIsRequired"));
        return;
      }
      setRiffLibraryPath(path);
      appendLog(`riff library path → ${path}`);
    });
  }

  if (refreshBtn && refreshBtn.dataset.bound !== "true") {
    refreshBtn.dataset.bound = "true";
    refreshBtn.addEventListener("click", () => {
      getRiffLibrary();
    });
  }

  bindRiffLibraryToolbar({
    onRefresh: () => getRiffLibrary(),
    onImportFile: (file) => void importDroppedRiffAudio(file),
    onSearch: (query) => { riffSearchQuery = query; renderRiffLibraryList(); },
    onFilter: (mode) => { riffFilterMode = mode; renderRiffLibraryList(); },
    onToggleTag: (tag) => { riffSelectedTags = toggleRiffTag(riffSelectedTags, tag); renderRiffLibraryList(); },
    onClearTags: () => { riffSelectedTags = []; renderRiffLibraryList(); },
    getRiffs: () => uiState.riffLibrary?.riffs ?? [],
    getSelectedTags: () => riffSelectedTags,
  });

  const syncMetronomeBtn = document.getElementById("riff-sync-metronome-btn") as HTMLButtonElement | null;
  if (syncMetronomeBtn && syncMetronomeBtn.dataset.bound !== "true") {
    syncMetronomeBtn.dataset.bound = "true";
    syncMetronomeBtn.addEventListener("click", () => {
      if (!takeMetronomeTempo()) showNotification(tr("riffs.metronomeIsNotActive"));
    });
  }

  if (openCaptureModalBtn && openCaptureModalBtn.dataset.bound !== "true") {
    openCaptureModalBtn.dataset.bound = "true";
    openCaptureModalBtn.addEventListener("click", () => {
      openRiffCaptureModal();
    });
  }

  bindRecordButton(footerRecordButton, () => {
    openRiffCaptureModal();
    if (!startRiffCaptureFromModal()) appendLog("riff capture footer rec ignored — capture already active");
  });

  if (captureModalCloseBtn && captureModalCloseBtn.dataset.bound !== "true") {
    captureModalCloseBtn.dataset.bound = "true";
    captureModalCloseBtn.addEventListener("click", () => void cancelNewRiff(closeRiffCaptureModal, forgetCapturedTake));
  }

  if (captureModalCancelBtn && captureModalCancelBtn.dataset.bound !== "true") {
    captureModalCancelBtn.dataset.bound = "true";
    captureModalCancelBtn.addEventListener("click", () => void cancelNewRiff(closeRiffCaptureModal, forgetCapturedTake));
  }

  if (captureModal && captureModal.dataset.bound !== "true") {
    captureModal.dataset.bound = "true";
    // Intentionally no backdrop-click dismiss: dragging waveform trim markers outside the
    // dialog would otherwise close it. Only the Cancel button or a completed save closes this modal.
  }

  const captureModalSaveTakeBtn = document.getElementById("riff-capture-modal-save-take") as HTMLButtonElement | null;
  if (captureModalSaveTakeBtn && captureModalSaveTakeBtn.dataset.bound !== "true") {
    captureModalSaveTakeBtn.dataset.bound = "true";
    captureModalSaveTakeBtn.addEventListener("click", () => {
      if (!uiState.riffCapture?.hasAudio) {
        showNotification(tr("riffs.noCapturedTakeAvailableYet"));
        return;
      }
      const fields = readCaptureSaveFields();
      if (!fields.title) { showNotification(tr("riffs.riffTitleIsRequired")); document.getElementById("riff-capture-save-title")?.focus(); return; }
      const range = clampTrimRange(trimStartRatio, trimEndRatio);
      const hasTrim = range.start > 1e-6 || range.end < 1 - 1e-6;
      const bars = computeBarsFromTrimWindow();
      saveRiffTake({
        ...fields,
        riffId: undefined,
        tempoBpm: readCaptureTiming().tempoBpm,
        ...capturedTimeSignature(),
        bars,
        metronomeClickEnabled: isCaptureClickEnabled(),
        patternType: "click",
        ...(hasTrim ? { trimStartRatio: range.start, trimEndRatio: range.end } : {}),
      });
      closeRiffCaptureModal();
      appendLog(`riff save requested \u2192 ${fields.title} (${bars} bars)`);
    });
  }

  if (recordToggleBtn && recordToggleBtn.dataset.bound !== "true") {
    recordToggleBtn.dataset.bound = "true";
    recordToggleBtn.addEventListener("click", () => {
      if (isArmed || uiState.riffCapture?.active) {
        const cancel = isArmed && !uiState.riffCapture?.active;
        isArmed = false;
        stopRiffCapture(cancel);
        appendLog("riff capture stop");
        renderRiffCaptureStatus();
        return;
      }
      startRiffCaptureFromModal();
    });
  }

  if (playCaptureBtn && playCaptureBtn.dataset.bound !== "true") {
    playCaptureBtn.dataset.bound = "true";
    playCaptureBtn.addEventListener("click", () => {
      if (!uiState.riffCapture?.hasAudio) {
        showNotification(tr("riffs.noCapturedTakeAvailableYet"));
        return;
      }
      if (capturedPreviewActive) {
        stopCapturedPreviewAnimation();
        renderCapturedWaveform();
        stopPreviewPlayback();
        appendLog("riff preview stop requested");
        return;
      }
      const trimRange = clampTrimRange(trimStartRatio, trimEndRatio);
      previewCapturedRiffRange(trimRange.start, trimRange.end, isCapturedRepeatEnabled());
      appendLog(`riff preview captured take${isCapturedRepeatEnabled() ? " (looping)" : ""}`);
    });
  }

  const repeatToggle = document.getElementById("riff-capture-repeat") as HTMLInputElement | null;

  if (repeatToggle && repeatToggle.dataset.bound !== "true") {
    repeatToggle.dataset.bound = "true";
    // Repeat is a live engine flag now rather than something consulted when a
    // clip ends, so toggling it mid-preview takes effect on the next wrap
    // instead of waiting for the next play.
    repeatToggle.addEventListener("change", () => {
      if (!capturedPreviewActive) {
        return;
      }
      sendPreviewRegionNow();
      appendLog(`riff preview repeat → ${repeatToggle.checked ? "on" : "off"}`);
    });
  }

  if (trimButton && trimButton.dataset.bound !== "true") {
    trimButton.dataset.bound = "true";
    trimButton.addEventListener("click", () => {
      if (!uiState.riffCapture?.hasAudio) {
        showNotification(tr("riffs.noCapturedTakeAvailableYet"));
        return;
      }
      const trimRange = clampTrimRange(trimStartRatio, trimEndRatio);
      trimCapturedRiff(trimRange.start, trimRange.end);
      appendLog(`riff crop to markers → ${trimRange.start.toFixed(3)}-${trimRange.end.toFixed(3)}`);
    });
  }

  const waveform = document.getElementById("riff-capture-waveform") as HTMLCanvasElement | null;
  if (waveform && waveform.dataset.bound !== "true") {
    waveform.dataset.bound = "true";
    // See the matching listener in practiceTool.ts — a canvas does not restyle
    // itself when the theme changes.
    window.addEventListener("themeChanged", () => renderCapturedWaveform());
    bindRangeSelect({
      canvas: waveform,
      // Markers are meaningless mid-record: the waveform draws the recording
      // head rather than the trim window, so dragging would move something
      // the user cannot see.
      isEnabled: () => Boolean(uiState.riffCapture?.hasAudio) && !uiState.riffCapture?.active,
      getRange: () => ({ startRatio: trimStartRatio, endRatio: trimEndRatio }),
      getMinSpanRatio: () => MIN_TRIM_SPAN_RATIO,
      getDurationSec: getCaptureDurationSec,
      nudgeStepSec: TRIM_NUDGE_STEP_SEC,
      onResize: applyTrimRange,
      onCreate: applyTrimRange,
      onSelectedHandleChange: (handle) => {
        selectedTrimHandle = handle;
      },
      render: renderCapturedWaveform,
    });
  }

  const list = document.getElementById("riff-library-list");
  if (list && list.dataset.bound !== "true") {
    list.dataset.bound = "true";
    list.addEventListener("click", (event) => {
      const target = event.target as HTMLElement | null;
      if (!target) {
        return;
      }

      const tagChip = target.closest<HTMLElement>(".riff-tag-chip[data-riff-tag]");
      if (tagChip?.dataset.riffTag) {
        riffSelectedTags = toggleRiffTag(riffSelectedTags, tagChip.dataset.riffTag);
        renderRiffLibraryList();
        return;
      }

      const previewButton = target.closest<HTMLButtonElement>(".riff-preview-btn");
      if (previewButton) {
        const takeId = previewButton.dataset.takeId ?? "";
        if (takeId) {
          if (activeRiffTakePreviewId === takeId) {
            activeRiffTakePreviewId = "";
            renderRiffTakePreviewButtons();
            stopPreviewPlayback();
            appendLog(`riff preview stop requested → ${takeId}`);
            return;
          }
          previewRiffTake(takeId, true, { useRiffPreset: isUseRiffPresetOnPlaybackEnabled() });
          appendLog(`riff preview → ${takeId}`);
        }
        return;
      }

      const editButton = target.closest<HTMLButtonElement>(".riff-edit-btn");
      if (editButton) {
        const riffId = editButton.dataset.riffId ?? "";
        const takeId = editButton.dataset.takeId ?? "";
        const riff = (uiState.riffLibrary?.riffs ?? []).find((entry) => entry.id === riffId);
        if (!riff) {
          showNotification(tr("riffs.riffNotFound"));
          return;
        }
        openRiffEditorModal(riff, takeId || undefined);
        return;
      }

      const favoriteButton = target.closest<HTMLButtonElement>(".riff-favorite-btn");
      if (favoriteButton) {
        const riffId = favoriteButton.dataset.riffId ?? "";
        if (riffId) setRiffFavorite(riffId, favoriteButton.dataset.favorite !== "true");
        return;
      }

      const usedButton = target.closest<HTMLButtonElement>(".riff-used-btn");
      if (usedButton) {
        const riffId = usedButton.dataset.riffId ?? "";
        if (riffId) markRiffUsed(riffId, usedButton.dataset.used !== "true", "");
        return;
      }

      const looperButton = target.closest<HTMLButtonElement>(".riff-looper-btn");
      if (looperButton) {
        const takeId = looperButton.dataset.takeId ?? "";
        if (takeId) { sendAddRiffAsLooperLayer(takeId); appendLog(`riff added to looper → ${takeId}`); }
        return;
      }

      const deleteButton = target.closest<HTMLButtonElement>(".riff-delete-btn");
      if (deleteButton) {
        const riffId = deleteButton.dataset.riffId ?? "";
        const riffTitle = (uiState.riffLibrary?.riffs ?? []).find((r) => r.id === riffId)?.title ?? riffId;
        if (riffId) void showConfirm(tr("common.deleteThisCannotBeUndone", { riffTitle }), tr("common.deleteRiff"), { ok: tr("common.delete"), danger: true }).then((ok) => { if (ok) deleteRiff(riffId); });
      }
    });
  }
}

function isRiffLooperAvailable(): boolean {
  return isFeatureEnabled(Features.Recording) && Boolean(getLooperStatus()?.available);
}

function renderRiffLibraryList(): void {
  renderRiffLibraryListDom({
    riffs: uiState.riffLibrary?.riffs ?? [],
    filterMode: riffFilterMode,
    searchQuery: riffSearchQuery,
    selectedTags: riffSelectedTags,
    activePreviewTakeId: activeRiffTakePreviewId,
    looperOn: isRiffLooperAvailable(),
  });
}

export function renderRiffLibraryPanel(): void {
  const pathInput = document.getElementById("riff-library-path") as HTMLInputElement | null;
  if (pathInput && document.activeElement !== pathInput) {
    pathInput.value = uiState.riffLibrary?.path ?? "";
  }

  renderRiffLibraryList();
  renderRiffCaptureStatus();
  syncTrimControlsFromState();
  renderCapturedWaveform();
  renderCapturedPlayButton();
  renderRiffTakePreviewButtons();
  bindRiffLibraryActions();
}

export function initializeRiffLibraryPanel(): void {
  bindRiffLibraryActions();
  renderRiffCaptureStatus();
  syncTrimControlsFromState();
  renderCapturedWaveform();
  renderCapturedPlayButton();
  getRiffLibrary();
}
