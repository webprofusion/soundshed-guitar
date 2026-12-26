/**
 * Riff capture, the metronome, the practice-tool transport, demo renders and
 * resource previews — everything with a transport behind it.
 */

import { getRiffLibrary } from "../bridge.js";
import { onDemoAudioStarted, onDemoAudioStopped, refreshDemoAudioSelectors, syncDemoAudioSelectionFromPreview } from "../demoAudio.js";
import { appendLog } from "../logging.js";
import { applyMetronomeBeat } from "../metronome.js";
import { showNotification } from "../notifications.js";
import { applyPracticeToolFileLoaded, applyPracticeToolPlaybackEnded, applyPracticeToolSmartMetronomeState, applyPracticeToolStemsState, applyPracticeToolTransportState } from "../practiceTool.js";
import { handleRiffEditAudioLoaded, handleRiffEditPreviewPhase, handleRiffExportFinished } from "../riffEditorModal.js";
import { applyRiffCaptureProgress, applyRiffCaptureState, applyRiffLibraryState, forgetCapturedTake, handleCapturedPreviewComplete, handleRiffPreviewPlayback, handleSavedRiffPreviewComplete, markCapturedTake, openRiffCaptureModal } from "../riffLibrary.js";
import { onScaleGuidePlaybackEnded, onScaleGuidePlaybackStarted, SCALE_GUIDE_PREVIEW_ID } from "../scaleGuide/playback.js";
import { uiState } from "../state.js";
import type { RiffLibrary } from "../types.js";
import type { IncomingPayload } from "./types.js";
import { tr } from "../i18n.js";

export function onMetronomeBeat(payload: IncomingPayload): void {
  const beat = payload as { beatIndex?: number; beatsPerBar?: number; level?: string };
  if (typeof beat.beatIndex !== "number") return;
  applyMetronomeBeat(beat.beatIndex);
}

export function onRiffCaptureProgress(payload: IncomingPayload): void {
  applyRiffCaptureProgress(
    (payload as { capturedSamples?: number }).capturedSamples ?? 0,
    Array.isArray((payload as { waveformPeaks?: unknown[] }).waveformPeaks)
      ? ((payload as { waveformPeaks?: unknown[] }).waveformPeaks as unknown[])
          .filter((value): value is number => typeof value === "number")
      : [],
  );
}

export function onRiffCaptureStarted(payload: IncomingPayload): void {
  appendLog(`riff capture started ← ${(payload as { takeId?: string }).takeId ?? "take"}`);
  applyRiffCaptureState({
    active: true,
    complete: false,
    takeId: (payload as { takeId?: string }).takeId ?? "",
    bars: (payload as { bars?: number }).bars ?? uiState.riffCapture?.bars ?? 1,
    tempoBpm: (payload as { tempoBpm?: number }).tempoBpm ?? uiState.riffCapture?.tempoBpm ?? 120,
    timeSigNum: (payload as { timeSigNum?: number }).timeSigNum ?? uiState.riffCapture?.timeSigNum ?? 4,
    timeSigDen: (payload as { timeSigDen?: number }).timeSigDen ?? uiState.riffCapture?.timeSigDen ?? 4,
    metronomeClickEnabled: typeof (payload as { metronomeClickEnabled?: boolean }).metronomeClickEnabled === "boolean"
      ? (payload as { metronomeClickEnabled?: boolean }).metronomeClickEnabled
      : uiState.riffCapture?.metronomeClickEnabled ?? true,
    hasAudio: false,
    waveformPeaks: [],
    barAlignOffsetSamples: typeof (payload as { barAlignOffsetSamples?: number }).barAlignOffsetSamples === "number"
      ? (payload as { barAlignOffsetSamples?: number }).barAlignOffsetSamples
      : 0,
  });
  showNotification(tr("app.riffCaptureStarted"));
}

export function onRiffCaptureStopped(payload: IncomingPayload): void {
  appendLog(`riff capture stopped ← ${(payload as { takeId?: string }).takeId ?? "take"}`);
  const source = (payload as { source?: string }).source ?? "capture";
  if (source === "editLoad") {
    handleRiffEditAudioLoaded(payload as {
      takeId?: string;
      originalTakeId?: string;
      capturedSamples?: number;
      sampleRate?: number;
      waveformPeaks?: number[];
      trimStartRatio?: number;
      trimEndRatio?: number;
      fullDurationSec?: number;
    });
    return;
  }
  // Opened before the take is in, so that closing asks about it as one just recorded.
  if (source === "autoRecord") openRiffCaptureModal();
  applyRiffCaptureState({
    active: false,
    complete: true,
    // The bar-align offset belongs to the take just recorded in arm mode. A crop, an import or a
    // take loaded for editing starts where it starts: carrying the old offset over trimmed a
    // cropped take's start again on every crop, and an imported WAV saved with the wrong bars.
    barAlignOffsetSamples: source === "capture" ? uiState.riffCapture?.barAlignOffsetSamples ?? 0 : 0,
    takeId: (payload as { takeId?: string }).takeId ?? uiState.riffCapture?.takeId ?? "",
    bars: (payload as { bars?: number }).bars ?? uiState.riffCapture?.bars ?? 1,
    tempoBpm: (payload as { tempoBpm?: number }).tempoBpm ?? uiState.riffCapture?.tempoBpm ?? 120,
    timeSigNum: (payload as { timeSigNum?: number }).timeSigNum ?? uiState.riffCapture?.timeSigNum ?? 4,
    timeSigDen: (payload as { timeSigDen?: number }).timeSigDen ?? uiState.riffCapture?.timeSigDen ?? 4,
    metronomeClickEnabled: typeof (payload as { metronomeClickEnabled?: boolean }).metronomeClickEnabled === "boolean"
      ? (payload as { metronomeClickEnabled?: boolean }).metronomeClickEnabled
      : uiState.riffCapture?.metronomeClickEnabled ?? true,
    capturedSamples: (payload as { capturedSamples?: number }).capturedSamples ?? uiState.riffCapture?.capturedSamples ?? 0,
    sampleRate: (payload as { sampleRate?: number }).sampleRate ?? uiState.riffCapture?.sampleRate ?? 0,
    hasAudio: Boolean((payload as { hasAudio?: boolean }).hasAudio),
    waveformPeaks: Array.isArray((payload as { waveformPeaks?: unknown[] }).waveformPeaks)
      ? ((payload as { waveformPeaks?: unknown[] }).waveformPeaks as unknown[])
          .filter((value): value is number => typeof value === "number")
      : [],
  });
  if (source === "autoRecord") {
    const marks = payload as { trimStartRatio?: number; trimEndRatio?: number };
    markCapturedTake(marks.trimStartRatio ?? 0, marks.trimEndRatio ?? 1);
    return;
  }
  showNotification(
    source === "import"
      ? tr("app.riffWavImported")
      : source === "trim"
        ? tr("app.riffCroppedToMarkers")
      : source === "looper"
        ? tr("app.loopLayerReadyToSave")
        : tr("app.riffCaptureComplete"),
  );
}

export function onRiffCaptureCanceled(payload: IncomingPayload): void {
  appendLog(`riff capture cancelled ← ${(payload as { takeId?: string }).takeId ?? "take"}`);
  forgetCapturedTake();
  // Auto Record's take, which the user has just said to discard.
  if ((payload as { source?: string }).source === "autoRecord") return;
  showNotification(tr("app.riffCaptureCancelled"));
}

/** The reply to "getRiffLibrary": the library as the engine now has it on disk. */
export function onRiffLibraryState(payload: IncomingPayload): void {
  const riffLibrary = (payload as { library?: RiffLibrary }).library;
  if (riffLibrary) {
    applyRiffLibraryState(riffLibrary);
    refreshDemoAudioSelectors();
  }
}

export function onRiffSaved(payload: IncomingPayload): void {
  appendLog(`riff saved ← ${(payload as { riffId?: string }).riffId ?? "riff"}`);
  const riffLibrary = (payload as { library?: RiffLibrary }).library;
  if (riffLibrary) {
    applyRiffLibraryState(riffLibrary);
  }
  // The pending take is in the library now. The Keep Auto Record footswitch saves past it.
  if ((payload as { source?: string }).source !== "autoRecord") forgetCapturedTake();
  showNotification(tr("common.riffSaved"), (payload as { path?: string }).path ?? "");
  if (!riffLibrary) {
    getRiffLibrary();
  }
  refreshDemoAudioSelectors();
}

export function onRiffUpdated(payload: IncomingPayload): void {
  appendLog(`riff updated ← ${(payload as { riffId?: string }).riffId ?? "riff"}`);
  const riffLibrary = (payload as { library?: RiffLibrary }).library;
  if (riffLibrary) {
    applyRiffLibraryState(riffLibrary);
  } else {
    getRiffLibrary();
  }
  showNotification(tr("common.riffUpdated"));
  refreshDemoAudioSelectors();
}

export function onRiffExported(payload: IncomingPayload): void {
  handleRiffExportFinished();
  const info = payload as { mode?: string; path?: string; sampleRate?: number };
  const label = info.mode === "rendered" ? tr("common.riffRendered") : tr("app.riffDiExported");
  const rate = typeof info.sampleRate === "number" && info.sampleRate > 0
    ? `${Math.round(info.sampleRate / 100) / 10} kHz`
    : "";
  appendLog(`${label.toLowerCase()} ← ${info.path ?? "unknown"}${rate ? ` @ ${rate}` : ""}`);
  showNotification(label, rate ? `${rate} - ${info.path ?? ""}` : info.path ?? "");
}

export function onRiffExportFailed(payload: IncomingPayload): void {
  handleRiffExportFinished();
  const info = payload as { mode?: string; message?: string; canceled?: boolean };
  if (info.canceled) {
    appendLog("riff export cancelled");
    return;
  }
  const label = info.mode === "rendered" ? tr("app.riffRenderFailed") : tr("app.riffDiExportFailed");
  appendLog(`${label.toLowerCase()} ← ${info.message ?? "unknown"}`);
  showNotification(label, info.message ?? "");
}

export function onPracticeToolFileLoaded(payload: IncomingPayload): void {
  const info = payload as { path?: string; title?: string; durationSec?: number; waveformPeaksL?: unknown[]; waveformPeaksR?: unknown[] };
  applyPracticeToolFileLoaded(info);
}

export function onPracticeToolTransportState(payload: IncomingPayload): void {
  const info = payload as { state?: string; positionSec?: number };
  applyPracticeToolTransportState(info);
}

export function onPracticeToolPlaybackEnded(): void {
  applyPracticeToolPlaybackEnded();
}

export function onPracticeToolStemsState(payload: IncomingPayload): void {
  applyPracticeToolStemsState(payload);
}

export function onPracticeToolSmartMetronomeState(payload: IncomingPayload): void {
  applyPracticeToolSmartMetronomeState(payload);
}

export function onPreviewStarted(payload: IncomingPayload): void {
  if ((payload as { id?: string }).id === SCALE_GUIDE_PREVIEW_ID) {
    onScaleGuidePlaybackStarted();
    return;
  }

  const previewId = (payload as { id?: string }).id ?? "";
  appendLog(`preview started ← ${(payload as { title?: string; id?: string }).title ?? (previewId || "demo")}`);
  handleRiffEditPreviewPhase("start", previewId);
  handleRiffPreviewPlayback("start", previewId);
  syncDemoAudioSelectionFromPreview(previewId || null);
  onDemoAudioStarted();
  showNotification(tr("app.playingDemoAudio"), (payload as { title?: string }).title ?? tr("app.demo"));
}

export function onPreviewComplete(payload: IncomingPayload): void {
  if ((payload as { id?: string }).id === SCALE_GUIDE_PREVIEW_ID) {
    onScaleGuidePlaybackEnded();
    return;
  }

  appendLog(`preview complete ← ${(payload as { title?: string; id?: string }).title ?? (payload as { id?: string }).id ?? "demo"}`);
  const previewId = (payload as { id?: string }).id ?? "";
  handleRiffEditPreviewPhase("stop", previewId);
  const savedRiffLooped = handleSavedRiffPreviewComplete(previewId);
  if (savedRiffLooped) {
    return;
  }
  handleRiffPreviewPlayback("stop", previewId);
  const capturedLooped = handleCapturedPreviewComplete(previewId);
  if (capturedLooped) {
    return;
  }
  // A repeating demo clip loops in the engine and never completes, so this is the end.
  onDemoAudioStopped();
  showNotification(tr("app.demoPlaybackFinished"), (payload as { title?: string }).title ?? tr("app.demo"));
}

export function onPreviewStopped(payload: IncomingPayload): void {
  if ((payload as { id?: string }).id === SCALE_GUIDE_PREVIEW_ID) {
    onScaleGuidePlaybackEnded();
    return;
  }

  const previewId = (payload as { id?: string }).id ?? "";
  appendLog(`preview stopped ← ${(payload as { title?: string; id?: string }).title ?? (previewId || "demo")}`);
  handleRiffEditPreviewPhase("stop", previewId);
  handleRiffPreviewPlayback("stop", previewId);
  onDemoAudioStopped();
  showNotification(tr("app.demoPlaybackStopped"), (payload as { title?: string }).title ?? tr("app.demo"));
}

export function onDemoAudioRenderSaved(payload: IncomingPayload): void {
  const info = payload as { path?: string; sampleRate?: number };
  const sampleRate = typeof info.sampleRate === "number" && info.sampleRate > 0
    ? `${Math.round(info.sampleRate / 100) / 10} kHz`
    : "";
  appendLog(`demo audio rendered ← ${info.path ?? "unknown"}${sampleRate ? ` @ ${sampleRate}` : ""}`);
  showNotification(tr("app.demoAudioRendered"), sampleRate ? `${sampleRate} - ${info.path ?? ""}` : info.path ?? "");
}

export function onDemoAudioRenderFailed(payload: IncomingPayload): void {
  const info = payload as { message?: string; canceled?: boolean };
  if (info.canceled) return;
  appendLog(`demo audio render failed ← ${info.message ?? "unknown"}`);
  showNotification(tr("app.demoAudioRenderFailed"), info.message ?? "");
}
