/**
 * Practice Tool — Stem Separation (6-stem mixer) & Smart Metronome UI.
 *
 * Toggleable via `Features.PracticeStems` (Settings -> Features -> Core Features, enabled by default).
 * Displays stems in guitarist-friendly order (Guitar, Drums, Bass, Vocals, Piano, Other)
 * and syncs the app metronome + tempo-aware effects to the track's detected beat grid.
 */

import {
  cancelPracticeToolStems,
  resetPracticeToolStems,
  separatePracticeToolStems,
  setPracticeToolSmartMetronome,
  setPracticeToolStem,
} from "../bridge.js";
import { FEATURE_FLAGS_CHANGED_EVENT, Features, isFeatureEnabled } from "../featureFlags.js";
import { uiState } from "../state.js";
import { drawWaveform } from "../waveform/render.js";
import { getInterpolatedPositionSec, requestPracticeToolSeek } from "./playhead.js";
import { renderPracticeToolWorkspace } from "./workspace.js";
import type {
  PracticeToolSmartMetronomeState,
  PracticeToolStemChannel,
  PracticeToolStemsState,
  PracticeToolStemStatus,
} from "./types.js";
import { tr } from "../i18n.js";

const STEM_DISPLAY_ORDER = ["guitar", "drums", "bass", "vocals", "piano", "other"] as const;

/** The stems state before the engine reports; practiceTool.ts creates it with the player state. */
export function createDefaultPracticeToolStems(): PracticeToolStemsState {
  return {
    engineAvailable: true,
    modelDownloaded: false,
    cachedAvailable: false,
    status: "idle",
    progress: 0,
    stage: "",
    error: "",
    stems: STEM_DISPLAY_ORDER.map((id) => ({
      id,
      label: id.charAt(0).toUpperCase() + id.slice(1),
      gain: 1,
      muted: false,
      solo: false,
    })),
  };
}

/** The beat grid before the engine reports; practiceTool.ts creates it with the player state. */
export function createDefaultPracticeToolSmartMetronome(): PracticeToolSmartMetronomeState {
  return {
    enabled: false,
    valid: false,
    bpm: 120,
    effectiveBpm: 120,
    timeSigNum: 4,
    timeSigDen: 4,
    offsetSec: 0,
    confidence: 0,
    fromDrums: false,
  };
}

// practiceTool.ts owns uiState.practiceTool and creates both sub-states with it, so these
// only read. Before the player state exists, a detached default absorbs the update.
function ensureStemsState(): PracticeToolStemsState {
  return uiState.practiceTool?.stems ?? createDefaultPracticeToolStems();
}

function ensureSmartMetronomeState(): PracticeToolSmartMetronomeState {
  return uiState.practiceTool?.smartMetronome ?? createDefaultPracticeToolSmartMetronome();
}

function orderedStems(stems: readonly PracticeToolStemChannel[]): PracticeToolStemChannel[] {
  const byId = new Map(stems.map((s) => [s.id, s]));
  const result: PracticeToolStemChannel[] = [];
  for (const id of STEM_DISPLAY_ORDER) {
    const found = byId.get(id);
    if (found) {
      result.push(found);
    }
  }
  for (const s of stems) {
    if (!STEM_DISPLAY_ORDER.includes(s.id as typeof STEM_DISPLAY_ORDER[number])) {
      result.push(s);
    }
  }
  return result;
}

function formatBpm(bpm: number): string {
  const rounded = Math.round(bpm * 10) / 10;
  return Number.isInteger(rounded) ? `${rounded}` : rounded.toFixed(1);
}

export function applyPracticeToolStemsState(payload: Record<string, unknown>): void {
  const state = ensureStemsState();
  if (typeof payload.engineAvailable === "boolean") state.engineAvailable = payload.engineAvailable;
  if (typeof payload.modelDownloaded === "boolean") state.modelDownloaded = payload.modelDownloaded;
  if (typeof payload.cachedAvailable === "boolean") state.cachedAvailable = payload.cachedAvailable;
  if (typeof payload.status === "string") {
    state.status = payload.status as PracticeToolStemStatus;
  }
  if (typeof payload.progress === "number" && Number.isFinite(payload.progress)) {
    state.progress = Math.max(0, Math.min(1, payload.progress));
  }
  if (typeof payload.stage === "string") state.stage = payload.stage;
  if (typeof payload.error === "string") state.error = payload.error;
  if (Array.isArray(payload.stems)) {
    const prevPeaks = new Map(state.stems.map((s) => [s.id, s.waveformPeaks]));
    const parsed: PracticeToolStemChannel[] = [];
    for (const item of payload.stems) {
      if (!item || typeof item !== "object") continue;
      const obj = item as Record<string, unknown>;
      if (typeof obj.id !== "string" || !obj.id) continue;
      const incomingPeaks = Array.isArray(obj.waveformPeaks)
        ? obj.waveformPeaks.filter((n): n is number => typeof n === "number" && Number.isFinite(n))
        : undefined;
      parsed.push({
        id: obj.id,
        label: typeof obj.label === "string" ? obj.label : obj.id,
        gain: typeof obj.gain === "number" && Number.isFinite(obj.gain) ? Math.max(0, Math.min(2, obj.gain)) : 1,
        muted: Boolean(obj.muted),
        solo: Boolean(obj.solo),
        waveformPeaks: state.status !== "ready"
          ? undefined
          : incomingPeaks && incomingPeaks.length > 0
            ? incomingPeaks
            : prevPeaks.get(obj.id),
      });
    }
    if (parsed.length > 0) {
      state.stems = parsed;
    }
  }
  renderPracticeToolStems();
}

export function applyPracticeToolSmartMetronomeState(payload: Record<string, unknown>): void {
  const sm = ensureSmartMetronomeState();
  if (typeof payload.enabled === "boolean") sm.enabled = payload.enabled;
  if (typeof payload.valid === "boolean") sm.valid = payload.valid;
  if (typeof payload.bpm === "number" && Number.isFinite(payload.bpm)) sm.bpm = payload.bpm;
  if (typeof payload.effectiveBpm === "number" && Number.isFinite(payload.effectiveBpm)) sm.effectiveBpm = payload.effectiveBpm;
  if (typeof payload.timeSigNum === "number" && Number.isFinite(payload.timeSigNum)) sm.timeSigNum = payload.timeSigNum;
  if (typeof payload.timeSigDen === "number" && Number.isFinite(payload.timeSigDen)) sm.timeSigDen = payload.timeSigDen;
  if (typeof payload.offsetSec === "number" && Number.isFinite(payload.offsetSec)) sm.offsetSec = payload.offsetSec;
  if (typeof payload.confidence === "number" && Number.isFinite(payload.confidence)) sm.confidence = payload.confidence;
  if (typeof payload.fromDrums === "boolean") sm.fromDrums = payload.fromDrums;
  renderPracticeToolStems();
}

export function renderPracticeToolStems(): void {
  const section = document.getElementById("practice-tool-stems-section");
  if (!section) {
    return;
  }

  const featureEnabled = isFeatureEnabled(Features.PracticeStems);
  section.hidden = !featureEnabled;
  if (!featureEnabled) {
    return;
  }

  const hasTrack = Boolean(uiState.practiceTool?.filePath || (uiState.practiceTool?.durationSec ?? 0) > 0);
  const stemsState = ensureStemsState();
  const sm = ensureSmartMetronomeState();

  // ── Smart Metronome ──────────────────────────────────────────────
  const syncBtn = document.getElementById("practice-tool-smart-sync-btn") as HTMLButtonElement | null;
  const readout = document.getElementById("practice-tool-smart-readout");
  const actions = document.getElementById("practice-tool-smart-actions");
  const meterSelect = document.getElementById("practice-tool-smart-meter") as HTMLSelectElement | null;

  if (syncBtn) {
    syncBtn.disabled = !hasTrack || !sm.valid;
    syncBtn.setAttribute("aria-pressed", sm.enabled ? "true" : "false");
    syncBtn.classList.toggle("is-active", sm.enabled);
    syncBtn.textContent = sm.enabled ? tr("practice.syncedToTrack") : tr("practice.syncMetronomeFx");
  }

  if (readout) {
    if (!hasTrack) {
      readout.textContent = tr("practice.loadABackingTrackTo");
    } else if (!sm.valid) {
      readout.textContent = tr("practice.couldNotDetectASteady");
    } else {
      const speed = uiState.practiceTool?.speed ?? 1;
      const speedDiff = Math.abs(speed - 1) > 0.005;
      const bpmText = speedDiff
        ? tr("common.bpmBpm", { bpm: formatBpm(sm.bpm), effectiveBpm: formatBpm(sm.effectiveBpm) })
        : tr("common.bpm", { tempo: formatBpm(sm.bpm) });
      const sourceTag = sm.fromDrums ? tr("common.drumsStem") : "";
      readout.textContent = `${bpmText} · ${sm.timeSigNum}/${sm.timeSigDen}${sourceTag}`;
    }
  }

  if (actions) {
    actions.hidden = !hasTrack || !sm.valid;
  }

  if (meterSelect && hasTrack && sm.valid) {
    const key = `${sm.timeSigNum}/${sm.timeSigDen}`;
    if (Array.from(meterSelect.options).some((opt) => opt.value === key)) {
      meterSelect.value = key;
    }
  }

  // ── Stem Separation & 6-Stem Mixer ───────────────────────────────
  const splitBtn = document.getElementById("practice-tool-stems-split-btn") as HTMLButtonElement | null;
  const cancelBtn = document.getElementById("practice-tool-stems-cancel-btn") as HTMLButtonElement | null;
  const resetBtn = document.getElementById("practice-tool-stems-reset-btn") as HTMLButtonElement | null;
  const progressWrap = document.getElementById("practice-tool-stems-progress");
  const progressFill = document.getElementById("practice-tool-stems-progress-fill");
  const stageEl = document.getElementById("practice-tool-stems-stage");
  const mixerEl = document.getElementById("practice-tool-stem-mixer");
  const hintEl = document.getElementById("practice-tool-stems-hint");

  const busy = stemsState.status === "downloading" || stemsState.status === "separating";
  const ready = stemsState.status === "ready";

  if (splitBtn) {
    splitBtn.hidden = busy || ready;
    splitBtn.disabled = !hasTrack || !stemsState.engineAvailable;
    if (stemsState.cachedAvailable) {
      splitBtn.textContent = tr("practice.loadCachedStems");
    } else if (stemsState.modelDownloaded) {
      splitBtn.textContent = tr("jam.splitInto6Stems");
    } else {
      splitBtn.textContent = tr("practice.downloadModelSplit55Mb");
    }
  }

  if (cancelBtn) {
    cancelBtn.hidden = !busy;
  }

  if (resetBtn) {
    resetBtn.hidden = !ready;
  }

  if (progressWrap && progressFill && stageEl) {
    progressWrap.hidden = !busy;
    if (busy) {
      const pct = Math.round(Math.max(0, Math.min(1, stemsState.progress)) * 100);
      progressFill.style.width = `${pct}%`;
      stageEl.textContent = stemsState.stage || (stemsState.status === "downloading" ? tr("practice.downloadingModel") : tr("practice.separatingStems"));
    }
  }

  if (hintEl) {
    if (stemsState.status === "error" && stemsState.error) {
      hintEl.textContent = stemsState.error;
      hintEl.classList.add("is-error");
      hintEl.hidden = false;
    } else if (!stemsState.engineAvailable) {
      hintEl.textContent = tr("practice.localStemSeparationEngineIs");
      hintEl.classList.remove("is-error");
      hintEl.hidden = false;
    } else if (ready) {
      hintEl.hidden = true;
    } else if (busy) {
      hintEl.hidden = true;
    } else {
      hintEl.classList.remove("is-error");
      hintEl.hidden = false;
      hintEl.textContent = stemsState.cachedAvailable
        ? tr("practice.separatedStemsAreCachedOn")
        : tr("practice.splitsTheLoadedBackingTrack");
    }
  }

  const presetsEl = document.getElementById("practice-tool-stems-presets");
  if (presetsEl) {
    presetsEl.hidden = !ready;
    if (ready) {
      renderStemMixPresetHighlights(presetsEl, stemsState.stems);
    }
  }

  if (mixerEl) {
    mixerEl.hidden = !ready;
    if (ready) {
      renderStemMixerRows(mixerEl, orderedStems(stemsState.stems));
      renderPracticeToolStemWaveforms();
    }
  }
  renderPracticeToolWorkspace();
}

function detectActiveStemPreset(stems: readonly PracticeToolStemChannel[]): string | null {
  const byId = new Map(stems.map((s) => [s.id, s]));
  const anySolo = stems.some((s) => s.solo);
  const allUnmuted = stems.every((s) => !s.muted);

  if (!anySolo && allUnmuted && stems.every((s) => Math.abs(s.gain - 1) < 0.02)) {
    return "full";
  }
  if (byId.get("guitar")?.solo && stems.every((s) => s.id === "guitar" || !s.solo)) {
    return "guitar-only";
  }
  if (!anySolo && byId.get("guitar")?.muted && stems.every((s) => s.id === "guitar" || !s.muted)) {
    return "no-guitar";
  }
  if (
    !anySolo
    && !byId.get("drums")?.muted
    && !byId.get("bass")?.muted
    && stems.every((s) => s.id === "drums" || s.id === "bass" || s.muted)
  ) {
    return "rhythm";
  }
  return null;
}

function renderStemMixPresetHighlights(container: HTMLElement, stems: readonly PracticeToolStemChannel[]): void {
  const active = detectActiveStemPreset(stems);
  container.querySelectorAll<HTMLButtonElement>("[data-stem-preset]").forEach((btn) => {
    const isActive = btn.dataset.stemPreset === active;
    btn.classList.toggle("is-active", isActive);
    btn.setAttribute("aria-pressed", isActive ? "true" : "false");
  });
}

function applyStemMixPreset(preset: string): void {
  if (preset === "full") {
    resetPracticeToolStems();
    return;
  }
  if (preset === "no-guitar") {
    for (const id of STEM_DISPLAY_ORDER) {
      setPracticeToolStem({ stem: id, muted: id === "guitar", solo: false });
    }
    return;
  }
  if (preset === "guitar-only") {
    for (const id of STEM_DISPLAY_ORDER) {
      setPracticeToolStem({ stem: id, muted: false, solo: id === "guitar" });
    }
    return;
  }
  if (preset === "rhythm") {
    for (const id of STEM_DISPLAY_ORDER) {
      setPracticeToolStem({ stem: id, muted: id !== "drums" && id !== "bass", solo: false });
    }
  }
}

function isStemsTabVisible(): boolean {
  if (!document.getElementById("panel-jam")?.classList.contains("active")) {
    return false;
  }
  const section = document.getElementById("jam-section-panel-practice-tool");
  if (!section || section.hidden) {
    return false;
  }
  const tabPanel = document.getElementById("practice-tool-tabpanel-stems");
  return !tabPanel || !tabPanel.hidden;
}

/** Redraws every stem track's waveform canvas with the current playhead and
 * active loop highlight. Safe to call at 60fps from the playhead animation
 * loop: returns immediately when the Stems tab is hidden or not ready. */
export function renderPracticeToolStemWaveforms(): void {
  const player = uiState.practiceTool;
  if (!player || player.durationSec <= 0 || player.stems?.status !== "ready" || !isStemsTabVisible()) {
    return;
  }
  const mixerEl = document.getElementById("practice-tool-stem-mixer");
  if (!mixerEl || mixerEl.hidden) {
    return;
  }

  const byId = new Map(player.stems.stems.map((s) => [s.id, s]));
  const playheadRatio = Math.max(0, Math.min(1, getInterpolatedPositionSec() / player.durationSec));
  const activeLoop = player.activeLoopId
    ? player.loops.find((loop) => loop.id === player.activeLoopId) ?? null
    : null;
  const loopRange = activeLoop
    ? {
        startRatio: activeLoop.startSec / player.durationSec,
        endRatio: activeLoop.endSec / player.durationSec,
        selectedHandle: "start" as const,
        tone: "active" as const,
        emphasis: "tint" as const,
        dashed: false,
      }
    : null;

  mixerEl.querySelectorAll<HTMLCanvasElement>(".practice-tool-stem-wave").forEach((canvas) => {
    const stemId = canvas.dataset.stemId ?? "";
    const stem = byId.get(stemId);
    const peaks = stem?.waveformPeaks && stem.waveformPeaks.length > 0
      ? stem.waveformPeaks
      : player.waveformPeaksL;
    drawWaveform(canvas, {
      lanes: peaks.length > 0 ? [peaks] : [],
      empty: { text: "", align: "center" },
      range: loopRange,
      playhead: { ratio: playheadRatio },
    });
  });
}

function createStemRow(stem: PracticeToolStemChannel): HTMLDivElement {
  const row = document.createElement("div");
  row.className = "practice-tool-stem-row";
  row.dataset.stemId = stem.id;

  const controls = document.createElement("div");
  controls.className = "practice-tool-stem-controls";

  const top = document.createElement("div");
  top.className = "practice-tool-stem-header-row";

  const label = document.createElement("span");
  label.className = "practice-tool-stem-label";
  label.textContent = stem.label;

  const btnGroup = document.createElement("div");
  btnGroup.className = "practice-tool-stem-btns";

  const muteBtn = document.createElement("button");
  muteBtn.type = "button";
  muteBtn.className = "practice-tool-stem-btn practice-tool-stem-mute";
  muteBtn.textContent = "M";
  muteBtn.title = tr("common.mute2", { label: stem.label });
  muteBtn.addEventListener("click", () => {
    const current = ensureStemsState().stems.find((s) => s.id === stem.id);
    setPracticeToolStem({ stem: stem.id, muted: !(current?.muted ?? false) });
  });

  const soloBtn = document.createElement("button");
  soloBtn.type = "button";
  soloBtn.className = "practice-tool-stem-btn practice-tool-stem-solo";
  soloBtn.textContent = "S";
  soloBtn.title = tr("practice.solo", { label: stem.label });
  soloBtn.addEventListener("click", () => {
    const current = ensureStemsState().stems.find((s) => s.id === stem.id);
    setPracticeToolStem({ stem: stem.id, solo: !(current?.solo ?? false) });
  });

  btnGroup.append(muteBtn, soloBtn);
  top.append(label, btnGroup);

  const levelRow = document.createElement("div");
  levelRow.className = "practice-tool-stem-level-row";

  const slider = document.createElement("input");
  slider.type = "range";
  slider.className = "practice-tool-stem-slider";
  slider.min = "0";
  slider.max = "200";
  slider.step = "1";
  slider.setAttribute("aria-label", tr("practice.volume", { label: stem.label }));

  const val = document.createElement("span");
  val.className = "practice-tool-stem-value";

  slider.addEventListener("input", () => {
    const pct = Number(slider.value);
    val.textContent = `${pct}%`;
    setPracticeToolStem({ stem: stem.id, gain: pct / 100 });
  });
  slider.addEventListener("dblclick", () => {
    slider.value = "100";
    val.textContent = "100%";
    setPracticeToolStem({ stem: stem.id, gain: 1 });
  });

  levelRow.append(slider, val);
  controls.append(top, levelRow);

  const waveWrap = document.createElement("div");
  waveWrap.className = "practice-tool-stem-wave-wrap";

  const canvas = document.createElement("canvas");
  canvas.className = "practice-tool-stem-wave";
  canvas.dataset.stemId = stem.id;
  canvas.title = tr("practice.clickToSeek", { label: stem.label });
  canvas.addEventListener("click", (event) => {
    const duration = uiState.practiceTool?.durationSec ?? 0;
    const rect = canvas.getBoundingClientRect();
    if (duration <= 0 || rect.width <= 0) {
      return;
    }
    const ratio = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    requestPracticeToolSeek(ratio * duration);
  });

  waveWrap.appendChild(canvas);
  row.append(controls, waveWrap);
  return row;
}

function renderStemMixerRows(container: HTMLElement, stems: readonly PracticeToolStemChannel[]): void {
  const anySolo = stems.some((s) => s.solo);
  const signature = stems.map((s) => s.id).join("|");
  if (container.dataset.signature !== signature) {
    container.dataset.signature = signature;
    container.replaceChildren(...stems.map((stem) => createStemRow(stem)));
  }

  for (const stem of stems) {
    const row = container.querySelector<HTMLElement>(`.practice-tool-stem-row[data-stem-id="${stem.id}"]`);
    if (!row) {
      continue;
    }
    const silenced = anySolo ? !stem.solo : stem.muted;
    row.classList.toggle("is-silenced", silenced);

    const slider = row.querySelector<HTMLInputElement>(".practice-tool-stem-slider");
    const val = row.querySelector<HTMLElement>(".practice-tool-stem-value");
    const pct = Math.round(stem.gain * 100);
    if (slider && document.activeElement !== slider) {
      slider.value = String(pct);
    }
    if (val) {
      val.textContent = `${pct}%`;
    }

    const muteBtn = row.querySelector<HTMLButtonElement>(".practice-tool-stem-mute");
    if (muteBtn) {
      muteBtn.setAttribute("aria-pressed", stem.muted ? "true" : "false");
      muteBtn.classList.toggle("is-muted", stem.muted);
    }

    const soloBtn = row.querySelector<HTMLButtonElement>(".practice-tool-stem-solo");
    if (soloBtn) {
      soloBtn.setAttribute("aria-pressed", stem.solo ? "true" : "false");
      soloBtn.classList.toggle("is-solo", stem.solo);
    }
  }
}

export function bindPracticeToolStemsActions(): void {
  const splitBtn = document.getElementById("practice-tool-stems-split-btn") as HTMLButtonElement | null;
  if (splitBtn && splitBtn.dataset.bound !== "true") {
    splitBtn.dataset.bound = "true";
    splitBtn.addEventListener("click", () => separatePracticeToolStems());
  }

  const cancelBtn = document.getElementById("practice-tool-stems-cancel-btn") as HTMLButtonElement | null;
  if (cancelBtn && cancelBtn.dataset.bound !== "true") {
    cancelBtn.dataset.bound = "true";
    cancelBtn.addEventListener("click", () => cancelPracticeToolStems());
  }

  const resetBtn = document.getElementById("practice-tool-stems-reset-btn") as HTMLButtonElement | null;
  if (resetBtn && resetBtn.dataset.bound !== "true") {
    resetBtn.dataset.bound = "true";
    resetBtn.addEventListener("click", () => resetPracticeToolStems());
  }

  const presetsEl = document.getElementById("practice-tool-stems-presets");
  if (presetsEl && presetsEl.dataset.bound !== "true") {
    presetsEl.dataset.bound = "true";
    presetsEl.addEventListener("click", (event) => {
      const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-stem-preset]");
      const preset = btn?.dataset.stemPreset;
      if (preset) {
        applyStemMixPreset(preset);
      }
    });
  }

  const syncBtn = document.getElementById("practice-tool-smart-sync-btn") as HTMLButtonElement | null;
  if (syncBtn && syncBtn.dataset.bound !== "true") {
    syncBtn.dataset.bound = "true";
    syncBtn.addEventListener("click", () => {
      const sm = ensureSmartMetronomeState();
      setPracticeToolSmartMetronome({ enabled: !sm.enabled });
    });
  }

  const halfBtn = document.getElementById("practice-tool-smart-half") as HTMLButtonElement | null;
  if (halfBtn && halfBtn.dataset.bound !== "true") {
    halfBtn.dataset.bound = "true";
    halfBtn.addEventListener("click", () => setPracticeToolSmartMetronome({ halfTime: true }));
  }

  const doubleBtn = document.getElementById("practice-tool-smart-double") as HTMLButtonElement | null;
  if (doubleBtn && doubleBtn.dataset.bound !== "true") {
    doubleBtn.dataset.bound = "true";
    doubleBtn.addEventListener("click", () => setPracticeToolSmartMetronome({ doubleTime: true }));
  }

  const meterSelect = document.getElementById("practice-tool-smart-meter") as HTMLSelectElement | null;
  if (meterSelect && meterSelect.dataset.bound !== "true") {
    meterSelect.dataset.bound = "true";
    meterSelect.addEventListener("change", () => {
      const parts = meterSelect.value.split("/");
      const num = Number(parts[0]);
      const den = Number(parts[1]);
      if (Number.isFinite(num) && Number.isFinite(den)) {
        setPracticeToolSmartMetronome({ timeSigNum: num, timeSigDen: den });
      }
    });
  }

  const nudgeBack = document.getElementById("practice-tool-smart-nudge-back") as HTMLButtonElement | null;
  if (nudgeBack && nudgeBack.dataset.bound !== "true") {
    nudgeBack.dataset.bound = "true";
    nudgeBack.addEventListener("click", () => setPracticeToolSmartMetronome({ nudgeBeats: -1 }));
  }

  const nudgeFwd = document.getElementById("practice-tool-smart-nudge-fwd") as HTMLButtonElement | null;
  if (nudgeFwd && nudgeFwd.dataset.bound !== "true") {
    nudgeFwd.dataset.bound = "true";
    nudgeFwd.addEventListener("click", () => setPracticeToolSmartMetronome({ nudgeBeats: 1 }));
  }

  const reanalyze = document.getElementById("practice-tool-smart-reanalyze") as HTMLButtonElement | null;
  if (reanalyze && reanalyze.dataset.bound !== "true") {
    reanalyze.dataset.bound = "true";
    reanalyze.addEventListener("click", () => setPracticeToolSmartMetronome({ reanalyze: true }));
  }
}

let featureListenerBound = false;

export function initializePracticeToolStems(): void {
  bindPracticeToolStemsActions();
  if (!featureListenerBound) {
    featureListenerBound = true;
    document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => renderPracticeToolStems());
  }
  renderPracticeToolStems();
}
