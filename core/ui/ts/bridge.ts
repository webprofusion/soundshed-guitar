import type { EqSpectrumSource } from "./eqSpectrum.js";
import { appendLog } from "./logging.js";
import type { NodeLoudnessSource } from "./nodeLoudness.js";
import { setPresetDirty, uiState } from "./state.js";
import type { ResourceRef } from "./types.js";
import { tr } from "./i18n.js";

const NAMBridge = {
  postMessage(message: unknown): void {
    if (!window.IPlugSendMsg) return;

    // WebView bridge expects a JSON string; stringify objects defensively.
    const payload = typeof message === "string" ? message : JSON.stringify(message);
    window.IPlugSendMsg(payload);
  },
};

window.NAMBridge = NAMBridge;

export function postMessage(payload: unknown): void {
  NAMBridge.postMessage(payload);
}

export function setAppSetting(key: string, value: unknown): void {
  postMessage({
    type: "setSetting",
    key,
    value,
  });
}

export function setParameter(id: string, value: number): void {
  postMessage({
    type: "setParameter",
    name: id,
    value,
  });
  appendLog(`${id} → ${value}`);
  setPresetDirty(true);
}

// Multi-Preset Mixer controls
export function addActivePreset(presetId: string): void {
  postMessage({ type: "addActivePreset", presetId });
  appendLog(`addActivePreset → ${presetId}`);
}

export function removeActivePreset(presetId: string): void {
  postMessage({ type: "removeActivePreset", presetId });
  appendLog(`removeActivePreset → ${presetId}`);
}

/**
 * Tells the engine to switch its editing focus (the preset that signal-chain
 * edits apply to) to an already-active mixer slot, without touching the
 * running DSP instances. Call this alongside setFocusedMixerPresetId()
 * whenever the user switches which preset tab they're viewing/editing in a
 * multi-preset mixer session — otherwise node edits silently target whatever
 * preset the engine last considered "active" instead of the one on screen.
 * No-op when fewer than 2 presets are active in the mixer.
 */
export function focusMixerPreset(presetId: string): void {
  const mixer = uiState.mixer;
  if (!mixer || mixer.activePresetIds.length < 2 || !mixer.activePresetIds.includes(presetId)) {
    return;
  }
  postMessage({ type: "focusMixerPreset", presetId });
  appendLog(`focusMixerPreset → ${presetId}`);
}

export function setPresetMix(presetId: string, mix: number): void {
  postMessage({ type: "setPresetMix", presetId, mix });
  appendLog(`setPresetMix(${presetId}) → ${mix.toFixed(3)}`);
}

export function setPresetPan(presetId: string, pan: number): void {
  postMessage({ type: "setPresetPan", presetId, pan });
  appendLog(`setPresetPan(${presetId}) → ${pan.toFixed(3)}`);
}

export function setPresetMute(presetId: string, mute: boolean): void {
  postMessage({ type: "setPresetMute", presetId, mute });
  appendLog(`setPresetMute(${presetId}) → ${mute}`);
}

export function setPresetSolo(presetId: string, solo: boolean): void {
  postMessage({ type: "setPresetSolo", presetId, solo });
  appendLog(`setPresetSolo(${presetId}) → ${solo}`);
}

export function setPresetInputSource(presetId: string, inputSource: "all" | "input1" | "input2"): void {
  postMessage({ type: "setPresetInputSource", presetId, inputSource });
  appendLog(`setPresetInputSource(${presetId}) → ${inputSource}`);
}

// ── Edits the engine makes itself ─────────────────────────────────────────────
// Each names one change and the engine applies it to its own copy, replying with the
// result (docs/user-interface.md), so the web UI and Soundshed Nano Q cannot make
// the same edit two different ways.

/**
 * Switches a stomp pad's effects off or on together; answered by "state". The engine remembers
 * which of them it switched off, and brings back only those.
 */
export function switchStomp(presetId: string, stomp: string, nodeIds: readonly string[], enabled: boolean): void {
  postMessage({ type: "switchStomp", presetId, stomp, nodeIds, enabled });
  appendLog(`switchStomp → ${stomp} ${enabled ? "on" : "off"}`);
}

/** Switches the active preset's scene; answered by "presetLoaded". */
export function selectScene(sceneId: string): void {
  postMessage({ type: "selectScene", sceneId });
  appendLog(`selectScene → ${sceneId}`);
}

/** Adds a scene copied from `fromSceneId` (the playing scene when omitted) and selects it. */
export function addScene(fromSceneId?: string | null): void {
  postMessage({ type: "addScene", ...(fromSceneId ? { fromSceneId } : {}) });
  appendLog("addScene");
}

/** Renames a scene; the engine trims the title, and an empty one becomes "Scene". */
export function renameScene(sceneId: string, title: string): void {
  postMessage({ type: "renameScene", sceneId, title });
}

/** Moves a scene to `toIndex` in the preset's scene list; the playing scene stays selected. */
export function moveScene(sceneId: string, toIndex: number): void {
  postMessage({ type: "moveScene", sceneId, toIndex });
  appendLog(`moveScene → ${sceneId} to ${toIndex}`);
}

/** Removes a scene; the engine refuses the last one with an "error". */
export function removeScene(sceneId: string): void {
  postMessage({ type: "removeScene", sceneId });
  appendLog(`removeScene → ${sceneId}`);
}

/** Marks or unmarks one preset as a favourite; answered by the whole "presetFavorites" list. */
export function sendPresetFavorite(presetId: string, favorite: boolean): void {
  postMessage({ type: "setPresetFavorite", presetId, favorite });
}

/** Rates one preset 1-5, or clears its rating with 0; answered by the whole "presetRatings" map. */
export function sendPresetRating(presetId: string, rating: number): void {
  postMessage({ type: "setPresetRating", presetId, rating });
}

/** Mutes or unmutes the output after the output gain; answered by "outputMutedChanged". */
export function setOutputMuted(muted: boolean): void {
  postMessage({ type: "setOutputMuted", muted });
  appendLog(`setOutputMuted → ${muted}`);
}

/** Marks or unmarks one library resource as a favourite; answered by "appSettingChanged". */
export function sendResourceFavorite(resourceId: string, favorite: boolean): void {
  postMessage({ type: "setResourceFavorite", resourceId, favorite });
}

/**
 * Asks the backend for a fresh signal-diagnostics roster.
 *
 * The roster is only sent when the node set changes, so a UI that loaded after it went
 * out — a reload, or a panel opened later in the session — can be holding none at all,
 * and then silently drops every level frame it receives. This is the way back: the
 * backend treats the message as "the UI is up and wants a roster" and re-sends one.
 */
export function requestSignalDiagnosticsRoster(): void {
  postMessage({ type: "setSignalDiagnosticsEnabled", enabled: true });
}

/** Starts, moves or renews the backend's spectrum tap (see eqSpectrum.ts); null stops it. */
export function sendSpectrumWatch(source: EqSpectrumSource | null): void {
  postMessage(source
    ? {
      type: "setSpectrumWatch",
      scope: source.scope,
      nodeId: source.nodeId,
      ...(source.presetId ? { presetId: source.presetId } : {}),
    }
    : { type: "setSpectrumWatch" });
}

/** Starts, moves or renews the backend's loudness tap (see nodeLoudness.ts); null stops it. */
export function sendLoudnessWatch(source: NodeLoudnessSource | null): void {
  postMessage(source
    ? {
      type: "setLoudnessWatch",
      scope: source.scope,
      nodeId: source.nodeId,
      ...(source.presetId ? { presetId: source.presetId } : {}),
    }
    : { type: "setLoudnessWatch" });
}

/** Starts or renews (true) or stops (false) the backend's loudness tap on the app's output. */
export function sendOutputLoudnessWatch(on: boolean): void {
  postMessage(on ? { type: "setLoudnessWatch", slot: 1, scope: "output" } : { type: "setLoudnessWatch", slot: 1 });
}

/** Asks for an effect's response curve with these parameters; answered by "effectResponse"
 * with the same requestId (see effectResponse.ts). */
export function sendEffectResponseRequest(
  requestId: string,
  effectType: string,
  params: Record<string, number>,
  points: number,
  bands = false,
): void {
  postMessage({ type: "getEffectResponse", requestId, effectType, params, points, ...(bands ? { bands: true } : {}) });
}

/** Renders an effect with these parameters as an IR into the library; answered by
 * "resourceImported" or "resourceImportFailed" carrying the same requestId. */
export function sendExportEffectAsIr(
  requestId: string,
  effectType: string,
  params: Record<string, number>,
  name: string,
): void {
  postMessage({ type: "exportEffectAsIr", requestId, effectType, params, name });
}

/** Asks for the Simple Cabinet settings that best match a library IR; answered by
 * "simpleCabIrMatch" with the same requestId. */
export function sendMatchSimpleCabToIr(requestId: string, resourceId: string): void {
  postMessage({ type: "matchSimpleCabToIr", requestId, resourceId });
}

/** Asks where IR B lines up with IR A, each a ref as the IR Cabinet node holds it,
 * or for the one IR alone when the other is null (and left out of the message);
 * answered by "irAlignment" carrying the same requestId (see irAlignment.ts). */
export function sendAnalyzeIrAlignment(requestId: string, irA: ResourceRef | null, irB: ResourceRef | null): void {
  postMessage({ type: "analyzeIrAlignment", requestId, ...(irA ? { irA } : {}), ...(irB ? { irB } : {}) });
}

/** Asks how loud a preset plays a demo clip, measured offline on a graph of its own; answered by
 * "presetLevelMeasured" or "presetLevelMeasureFailed" carrying the same requestId (see presetLevel.ts). */
export function sendMeasurePresetLevel(requestId: string, request: Record<string, unknown>): void {
  postMessage({ ...request, type: "measurePresetLevel", requestId });
}

/** One request to the standalone app's audio device settings (see settings/audioDevice.ts). */
export function sendAudioDeviceRequest(action: string, args: Record<string, unknown> = {}): void {
  postMessage({ type: "audioDevice", action, ...args });
}

/** The Multi-Rig's own level in dB, applied to the preset mix ahead of the global output stage. */
export function setMixGainDb(gainDb: number): void {
  postMessage({ type: "setMixGain", gainDb });
  appendLog(`setMixGain → ${gainDb.toFixed(1)} dB`);
}

export function setMetronome(payload: {
  bpm?: number;
  enabled?: boolean;
  volumeDb?: number;
  pan?: number;
  clickType?: string;
  beatPattern?: string;
  timeSigNum?: number;
  timeSigDen?: number;
  grouping?: string;
  subdivision?: string;
  clickConfig?: Array<{ id: string; label?: string; lowPath?: string; highPath?: string; subPath?: string }>;
}): void {
  postMessage({ type: "setMetronome", ...payload });
}

export function getRiffLibrary(): void {
  postMessage({ type: "getRiffLibrary" });
}

export function setRiffLibraryPath(path: string): void {
  postMessage({ type: "setRiffLibraryPath", path });
}

export function armRiffCapture(payload: {
  tempoBpm: number;
  timeSigNum: number;
  timeSigDen: number;
  bars: number;
  countInBars: number;
  metronomeClickEnabled?: boolean;
  patternType: "click" | "drum";
  patternId?: string;
  beatPattern?: string;
}): void {
  postMessage({ type: "armRiffCapture", ...payload });
}

export function startRiffCapture(payload: {
  tempoBpm: number;
  timeSigNum: number;
  timeSigDen: number;
  bars: number;
  countInBars: number;
  metronomeClickEnabled?: boolean;
  patternType: "click" | "drum";
  patternId?: string;
  beatPattern?: string;
}): void {
  postMessage({ type: "startRiffCapture", ...payload });
}

export function stopRiffCapture(canceled = false): void {
  postMessage({ type: "stopRiffCapture", canceled });
}

export function saveRiffTake(payload: {
  riffId?: string;
  title: string;
  categories: string[];
  tags: string[];
  notes?: string;
  favorite?: boolean;
  tempoBpm?: number;
  timeSigNum?: number;
  timeSigDen?: number;
  bars?: number;
  metronomeClickEnabled?: boolean;
  patternType?: "click" | "drum";
  patternId?: string;
  presetId?: string;
  presetName?: string;
  trimStartRatio?: number;
  trimEndRatio?: number;
}): void {
  postMessage({ type: "saveRiffTake", ...payload });
}

export function updateRiff(payload: {
  riffId: string;
  takeId?: string;
  title?: string;
  categories?: string[];
  tags?: string[];
  notes?: string;
  favorite?: boolean;
  used?: boolean;
  usedSongTitle?: string;
  tempoBpm?: number;
  timeSigNum?: number;
  timeSigDen?: number;
  metronomeClickEnabled?: boolean;
  patternType?: "click" | "drum";
  patternId?: string;
  beatPattern?: string;
  presetId?: string;
  presetName?: string;
  trimStartRatio?: number;
  trimEndRatio?: number;
}): void {
  postMessage({ type: "updateRiff", ...payload });
}

export function exportRiffTake(payload: {
  takeId: string;
  mode: "di" | "rendered";
  startRatio?: number;
  endRatio?: number;
  renderSampleRate?: number;
  suggestedName?: string;
}): void {
  postMessage({ type: "exportRiffTake", ...payload });
}

export function setRiffFavorite(riffId: string, favorite: boolean): void {
  postMessage({ type: "setRiffFavorite", riffId, favorite });
}

export function markRiffUsed(riffId: string, used: boolean, songTitle = ""): void {
  postMessage({ type: "markRiffUsed", riffId, used, songTitle });
}

export function deleteRiff(riffId: string): void {
  postMessage({ type: "deleteRiff", riffId });
}

export function previewRiffTake(
  takeId: string,
  enableGuidance = true,
  options?: {
    startRatio?: number;
    endRatio?: number;
    repeat?: boolean;
    tempoBpm?: number;
    timeSigNum?: number;
    timeSigDen?: number;
    metronomeClickEnabled?: boolean;
    beatPattern?: string;
    useRiffPreset?: boolean;
    presetId?: string;
  },
): void {
  postMessage({ type: "previewRiffTake", takeId, enableGuidance, ...(options ?? {}) });
}

/** Renders a demo clip (by `clipId`, from the engine's own list) or a riff take through the current preset. */
export function renderDemoAudio(payload: {
  clipId?: string;
  takeId?: string;
  title?: string;
  suggestedName?: string;
  renderSampleRate?: number;
}): void {
  postMessage({ type: "renderDemoAudio", ...payload });
}

export function loadRiffTakeForEdit(takeId: string): void {
  postMessage({ type: "loadRiffTakeForEdit", takeId });
}

export function previewCapturedRiff(): void {
  postMessage({ type: "previewCapturedRiff" });
}

/** Starts the captured take playing. The engine gets the whole take plus the
 * marker range, and does the looping itself — the UI does not re-request the
 * clip each time round, which is what used to put an audible gap at the seam. */
export function previewCapturedRiffRange(startRatio: number, endRatio: number, repeat: boolean): void {
  postMessage({ type: "previewCapturedRiff", startRatio, endRatio, repeat });
}

/** Retunes the range of the preview already playing — for a marker dragged
 * mid-preview, and for toggling Repeat or guidance click without restarting. */
export function setRiffPreviewRegion(
  startRatio: number,
  endRatio: number,
  repeat: boolean,
  options?: {
    metronomeClickEnabled?: boolean;
    tempoBpm?: number;
    timeSigNum?: number;
    timeSigDen?: number;
    beatPattern?: string;
  },
): void {
  postMessage({ type: "setRiffPreviewRegion", startRatio, endRatio, repeat, ...(options ?? {}) });
}

export function stopPreviewPlayback(): void {
  postMessage({ type: "stopDemoAudio" });
}

export function importRiffWav(payload: {
  data: string;
  fileName?: string;
  tempoBpm: number;
  timeSigNum: number;
  timeSigDen: number;
  bars?: number;
  patternType: "click" | "drum";
  patternId?: string;
}): void {
  postMessage({ type: "importRiffWav", ...payload });
}

export function trimCapturedRiff(startRatio: number, endRatio: number): void {
  postMessage({ type: "trimCapturedRiff", startRatio, endRatio });
}

export function requestAppInfo(): void {
  postMessage({ type: "getAppInfo" });
}

export function requestCaptureDebugSnapshot(source = "footer-button"): void {
  postMessage({ type: "captureDebugSnapshot", source });
  appendLog(`captureDebugSnapshot → ${source}`);
}

// ── Composite Presets (Multi-Rig) ─────────────────────────────────────────────

export function saveCompositePreset(name: string, description?: string, tags?: string[], id?: string): void {
  postMessage({
    type: "saveCompositePreset",
    name,
    description: description ?? "",
    tags: Array.isArray(tags) ? tags : [],
    ...(id ? { id } : {}),
  });
  appendLog(`saveCompositePreset → ${name}${id ? tr("app.updating", { value: id }) : ""}`);
}

export function loadCompositePreset(id: string): void {
  postMessage({ type: "loadCompositePreset", id });
  appendLog(`loadCompositePreset → ${id}`);
}

export function getCompositePresetList(): void {
  postMessage({ type: "getCompositePresetList" });
}

export function removeCompositePreset(id: string): void {
  postMessage({ type: "removeCompositePreset", id });
  appendLog(`removeCompositePreset → ${id}`);
}

// ── Practice Tool (Jam panel) ────────────────────────────────────────────
// The engine has no concept of a loop library — only the currently-active
// loop's bounds and whether looping is on. Loop add/rename/delete/select are
// pure UI state (see practiceTool.ts) and never round-trip through these.

export function browsePracticeToolFile(): void {
  postMessage({ type: "browsePracticeToolFile" });
  appendLog("browsePracticeToolFile");
}

export function loadPracticeToolFile(path: string): void {
  postMessage({ type: "loadPracticeToolFile", path });
  appendLog(`loadPracticeToolFile → ${path}`);
}

/** For a file dropped on the waveform: WebView2 never exposes a dropped
 * File's real path (that's Electron-only), so the caller reads its bytes
 * via file.arrayBuffer() and sends them here as base64 instead. */
export function loadPracticeToolFileData(fileName: string, dataBase64: string): void {
  postMessage({ type: "loadPracticeToolFileData", fileName, data: dataBase64 });
  appendLog(`loadPracticeToolFileData → ${fileName} (${dataBase64.length} b64 chars)`);
}

/** The tab view's score files (PracticeTabMessages.h): each answers `practiceToolTabLoaded`. */
export function browsePracticeToolTab(): void {
  postMessage({ type: "browsePracticeToolTab" });
  appendLog("browsePracticeToolTab");
}

export function importPracticeToolTabData(fileName: string, dataBase64: string): void {
  postMessage({ type: "importPracticeToolTabData", fileName, data: dataBase64 });
  appendLog(`importPracticeToolTabData → ${fileName} (${dataBase64.length} b64 chars)`);
}

export function requestPracticeToolTab(id: string): void {
  postMessage({ type: "requestPracticeToolTab", id });
}

export function setPracticeToolTransport(action: "play" | "pause" | "stop"): void {
  postMessage({ type: "setPracticeToolTransport", action });
  appendLog(`setPracticeToolTransport → ${action}`);
}

export function seekPracticeToolFile(seconds: number): void {
  postMessage({ type: "seekPracticeToolFile", seconds });
}

export function setPracticeToolSpeed(ratio: number): void {
  postMessage({ type: "setPracticeToolSpeed", ratio });
}

export function setPracticeToolPitch(semitones: number): void {
  postMessage({ type: "setPracticeToolPitch", semitones });
}

export function setPracticeToolGain(gain: number): void {
  postMessage({ type: "setPracticeToolGain", gain });
}

export function setPracticeToolBalance(balance: number): void {
  postMessage({ type: "setPracticeToolBalance", balance });
}

/** Pass null (or omit bounds) to clear the active loop region — looping the whole track. */
/** `restart` also turns looping on and jumps to the region's start, as one
 * change engine-side — what selecting a loop wants. Without it the bounds move
 * and playback carries on wherever it is (a loop handle being dragged). */
export function setPracticeToolLoopRegion(
  region: { startSec: number; endSec: number } | null,
  options: { restart?: boolean } = {}
): void {
  if (region) {
    postMessage({
      type: "setPracticeToolLoopRegion",
      startSec: region.startSec,
      endSec: region.endSec,
      ...(options.restart ? { restart: true } : {}),
    });
  } else {
    postMessage({ type: "setPracticeToolLoopRegion" });
  }
}

export function setPracticeToolLooping(enabled: boolean): void {
  postMessage({ type: "setPracticeToolLooping", enabled });
}

/**
 * Backing-track EQ. Both fields are optional and applied independently by the
 * engine, so this carries just the toggle, just the band being dragged, or the
 * whole curve when a project is recalled.
 */
export function setPracticeToolEq(update: { enabled?: boolean; params?: Record<string, number> }): void {
  postMessage({ type: "setPracticeToolEq", ...update });
}

export function separatePracticeToolStems(): void {
  postMessage({ type: "separatePracticeToolStems" });
}

export function cancelPracticeToolStems(): void {
  postMessage({ type: "cancelPracticeToolStems" });
}

export function setPracticeToolStem(update: { stem: string; gain?: number; muted?: boolean; solo?: boolean }): void {
  postMessage({ type: "setPracticeToolStem", ...update });
}

export function resetPracticeToolStems(): void {
  postMessage({ type: "resetPracticeToolStems" });
}

export function setPracticeToolSmartMetronome(update: {
  enabled?: boolean;
  bpm?: number;
  timeSigNum?: number;
  timeSigDen?: number;
  offsetSec?: number;
  halfTime?: boolean;
  doubleTime?: boolean;
  nudgeBeats?: number;
  reanalyze?: boolean;
}): void {
  postMessage({ type: "setPracticeToolSmartMetronome", ...update });
}

/**
 * Sets one parameter on the global (always-on) signal chain — input gain,
 * gate, EQ, transpose, doubler and output.
 */
export function sendGlobalChainParam(paramPath: string, value: number | boolean): void {
  postMessage({
    type: "setGlobalChainParam",
    path: paramPath,
    value,
  });
}

/** Asks the plugin to send back the current global signal chain configuration. */
export function requestGlobalChainState(): void {
  postMessage({ type: "getGlobalChain" });
}

// ── Looper (standalone) ──────────────────────────────────────────────────

/** A looper transport press: recPlayDub, record, play, overdub, stop, undo, redo or clear. */
export function sendLooperCommand(command: string): void {
  postMessage({ type: "looperCommand", command });
}

/** Auto Record's switch and length; the engine answers with autoRecordState. */
export function setAutoRecord(settings: { enabled?: boolean; seconds?: number }): void {
  postMessage({ type: "setAutoRecord", ...settings });
}

export function getAutoRecordState(): void {
  postMessage({ type: "getAutoRecordState" });
}

/** The user threw the unsaved take away. The engine lets go of Auto Record's, and of the playing it
 * was made from (riffCaptureCanceled); any other take waits until the next one. */
export function discardRiffTake(takeId: string): void {
  postMessage({ type: "discardRiffTake", takeId });
}

/** Offers what Auto Record holds as a riff take (riffCaptureStopped, source "autoRecord"). */
export function keepAutoRecord(): void {
  postMessage({ type: "keepAutoRecord" });
}

/** Keep and Continue: saves the last performance as a riff, cut to whole bars (riffSaved, source "autoRecord"). */
export function saveAutoRecord(): void {
  postMessage({ type: "saveAutoRecord" });
}

/** Looper settings, any of setLooper's fields. */
export function sendLooperSettings(settings: Record<string, unknown>): void {
  postMessage({ type: "setLooper", ...settings });
}

/** One layer's mix or name. */
export function sendLooperLayer(layerId: string, update: Record<string, unknown>): void {
  postMessage({ type: "setLooperLayer", layerId, ...update });
}

export function sendRemoveLooperLayer(layerId: string): void {
  postMessage({ type: "removeLooperLayer", layerId });
}

/** Everything about the looper again: its state, its layers and every waveform. */
export function requestLooperState(): void {
  postMessage({ type: "getLooperState" });
}

/** Saves the loop as a looper project: the loaded one (renamed, when `title` differs), else a new one. */
export function sendSaveLooperProject(title: string): void {
  postMessage({ type: "saveLooperProject", title });
}

export function sendLoadLooperProject(projectId: string): void {
  postMessage({ type: "loadLooperProject", projectId });
}

export function sendDeleteLooperProject(projectId: string): void {
  postMessage({ type: "deleteLooperProject", projectId });
}

export function sendRenameLooperProject(projectId: string, title: string): void {
  postMessage({ type: "renameLooperProject", projectId, title });
}

export function requestLooperProjects(): void {
  postMessage({ type: "getLooperProjects" });
}

export function sendRecoverLooperSession(): void {
  postMessage({ type: "recoverLooperSession" });
}

export function sendDismissLooperRecovery(): void {
  postMessage({ type: "dismissLooperRecovery" });
}

/** A layer as a riff take (its DI) to save in the riff library, or its wet sound to a WAV file. */
export function sendExportLooperLayer(layerId: string, as: "riff" | "wetWav"): void {
  postMessage({ type: "exportLooperLayer", layerId, as });
}

/** The loop as WAV files: its mix, `repeats` times round, or every layer as a file of its own. */
export function sendExportLooperProject(as: "mix" | "stems", repeats = 1): void {
  postMessage({ type: "exportLooperProject", as, repeats });
}

/** Re-tone layers through the current rig (or back to their recorded tone, `revert`). */
export function sendRetoneLooperLayers(layerIds: string[] | "all", revert = false): void {
  postMessage({ type: "retoneLooperLayer", layerIds, ...(revert ? { revert } : {}) });
}

/** A riff take as a new layer, rendered through the current rig. */
export function sendAddRiffAsLooperLayer(takeId: string): void {
  postMessage({ type: "addRiffAsLooperLayer", takeId });
}

/** Puts back all a slot held before something else was heard in it. */
export function restoreNodeResource(
  nodeId: string,
  resourceType: string,
  original: { id: string; filePath: string; parameterValue?: number; source?: Record<string, string> },
  resourceIndex?: number,
  exposedResourceId?: string,
): void {
  postMessage({
    type: "updateNodeResource",
    nodeId,
    resourceType,
    resourceId: original.id,
    filePath: original.filePath,
    source: original.source,
    resourceIndex,
    parameterValue: original.parameterValue,
    exposedResourceId,
  });
}
