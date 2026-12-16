import { uiState } from "../state.js";
import { nodeDspLatencySamples, nodeDspProcessingTimeUs } from "../dspPerformance.js";
import { getNodeLoudness, setNodeLoudnessListener, setNodeLoudnessWatch, type NodeLoudnessSource } from "../nodeLoudness.js";
import {
  DspStatusAverager,
  EFFECT_DSP_STATUS,
  bindDspStatusTiles,
  closeDspStatusAddMenu,
  formatDspStatusDb,
  formatDspStatusHeadroom,
  formatDspStatusLatency,
  formatDspStatusLufs,
  formatDspStatusTime,
  integratedLoudnessTitle,
  renderDspStatusTiles,
  setDspStatusTitle,
  setDspStatusValues,
  showsLoudness,
} from "../dspStatusReadout.js";
import type {
  InputAnalyzerLevelTelemetry,
  SignalLevelMetrics,
  SignalLevelNodeMetrics,
} from "../types.js";
import {
  ANALYZER_SPECTROGRAM_HISTORY_FRAMES,
  analyzerSpectrogramHistoryByNode,
  getSelectedNodeId,
  nodeParamsPanelElement,
  signalPathNodesElement,
} from "./state.js";
import { updateSignalPathFlow } from "./signalFlow.js";
import { tr } from "../i18n.js";

let selectedNodeDspStatusVisible = false;

export function getSelectedNodeDiagnosticsEntry(): SignalLevelNodeMetrics | null {
  if (!getSelectedNodeId()) {
    return null;
  }

  const diagnostics = uiState.signalDiagnostics;
  if (!diagnostics) {
    return null;
  }

  if (getSelectedNodeId() === "__input__") {
    if (!diagnostics.input) {
      return null;
    }
    return {
      scope: "pre",
      nodeId: "__input__",
      nodeType: "input",
      levels: diagnostics.input,
    };
  }
  if (getSelectedNodeId() === "__output__") {
    if (!diagnostics.output) {
      return null;
    }
    return {
      scope: "post",
      nodeId: "__output__",
      nodeType: "output",
      levels: diagnostics.output,
    };
  }

  return diagnostics.nodes.find((entry) => entry.nodeId === getSelectedNodeId()) ?? null;
}

export function getSelectedNodeDiagnostics(): SignalLevelMetrics | null {
  return getSelectedNodeDiagnosticsEntry()?.levels ?? null;
}

export function normalizePeakDbfsForShellMeter(peakDbfs: number): number {
  const minDbfs = -48;
  const maxDbfs = 0;
  const normalized = (peakDbfs - minDbfs) / (maxDbfs - minDbfs);
  return Math.max(0, Math.min(1, normalized));
}

/** What each rail last showed, so a frame that changes nothing writes nothing. */
interface PeakMeterShown {
  inactive: boolean;
  clipped: boolean;
  scale: string;
}

/** Keyed by element, so a re-rendered panel's fresh rail starts with a full write. */
const peakMeterShown = new WeakMap<HTMLElement, PeakMeterShown>();

/**
 * Runs on every diagnostics frame, silent or not, so it writes only what changed: rewriting
 * the classes and title each frame restyled the page ~17 times a second with no audio. The
 * title is only kept current while the pointer is over the rail, which is the only time it
 * can show; the frame after the pointer arrives fills it in, well inside the tooltip delay.
 */
export function updateSelectedNodePeakMeter(): void {
  const rail = nodeParamsPanelElement?.querySelector(".default-effect-shell-rail") as HTMLElement | null;
  if (!rail) {
    return;
  }

  const meter = rail.querySelector<HTMLElement>(".default-effect-shell-meter");
  if (!meter) {
    return;
  }

  const metrics = getSelectedNodeDiagnostics();
  const inactive = !metrics || !Number.isFinite(metrics.peakDbfs);
  const next: PeakMeterShown = inactive
    ? { inactive: true, clipped: false, scale: "0" }
    : {
      inactive: false,
      clipped: metrics.clipped || metrics.peakDbfs >= -0.3,
      // Hundredths: finer steps are sub-pixel on a rail this size.
      scale: normalizePeakDbfsForShellMeter(metrics.peakDbfs).toFixed(2),
    };

  const shown = peakMeterShown.get(rail);
  if (shown?.inactive !== next.inactive) {
    rail.classList.toggle("is-inactive", next.inactive);
  }
  if (shown?.clipped !== next.clipped) {
    rail.classList.toggle("is-clipped", next.clipped);
  }
  if (shown?.scale !== next.scale) {
    meter.style.setProperty("--meter-fill-scale", next.scale);
  }
  peakMeterShown.set(rail, next);

  if (!shown || rail.matches(":hover")) {
    const title = inactive
      ? tr("effects.noDiagnosticsDataForThis")
      : tr("effects.nodePeakDbfsHeadroomDb", { peakDbfs: metrics.peakDbfs.toFixed(1), headroomDb: metrics.headroomDb.toFixed(1) });
    if (rail.title !== title) {
      rail.title = title;
    }
  }
}

/** The selected node's readout averages; reset when the selection moves. */
const effectDspStatusAverages = new DspStatusAverager();

/**
 * The node the open DSP status readout measures the loudness of, or null when no readout is open
 * or it shows no loudness figure. Addressed as its diagnostics entry is; before the first entry
 * arrives, the Input and Output nodes are the global chain's ends and anything else is in the
 * active preset. A node inside a composite being edited is in no running graph, so it has none.
 */
function dspStatusLoudnessSource(status: HTMLElement | null | undefined): NodeLoudnessSource | null {
  const nodeId = getSelectedNodeId();
  if (!status || !selectedNodeDspStatusVisible || !nodeId || !showsLoudness(EFFECT_DSP_STATUS)) {
    return null;
  }

  const entry = getSelectedNodeDiagnosticsEntry();
  const fallbackScope = nodeId === "__input__" ? "pre" : nodeId === "__output__" ? "post" : "preset";
  const scope = entry?.scope === "pre" ? "pre" : entry?.scope === "post" ? "post" : entry ? "preset" : fallbackScope;
  if (scope !== "preset") {
    return { scope, nodeId: entry?.nodeId ?? nodeId };
  }

  const presetId = uiState.activePresetId ?? entry?.presetId;
  return { scope: "preset", nodeId, ...(presetId ? { presetId } : {}) };
}

/** The loudness tiles, from the newest reading. Runs on every "sldL" frame (10 Hz). */
export function updateSelectedNodeDspLoudness(): void {
  const status = nodeParamsPanelElement?.querySelector<HTMLElement>(".effect-dsp-status");
  if (!status || !selectedNodeDspStatusVisible) {
    return;
  }

  const reading = getNodeLoudness();
  setDspStatusValues(status, {
    momentary: formatDspStatusLufs(reading?.momentaryLufs),
    shortTerm: formatDspStatusLufs(reading?.shortTermLufs),
    integrated: formatDspStatusLufs(reading?.integratedLufs),
  });
  setDspStatusTitle(status, "integrated", integratedLoudnessTitle(reading ? reading.integratedSeconds : null));
}

setNodeLoudnessListener(updateSelectedNodeDspLoudness);

export function updateSelectedNodeDspStatus(): void {
  const status = nodeParamsPanelElement?.querySelector<HTMLElement>(".effect-dsp-status");
  const diagnostics = getSelectedNodeDiagnosticsEntry();
  const metrics = diagnostics?.levels;

  // Holds the loudness watch exactly while a readout showing loudness is open, following the
  // selected node. Repeating the same node costs nothing.
  setNodeLoudnessWatch(dspStatusLoudnessSource(status));

  if (!status || !selectedNodeDspStatusVisible) {
    return;
  }

  const averages = effectDspStatusAverages;
  const timeUs = diagnostics ? nodeDspProcessingTimeUs(diagnostics) : null;
  const latencySamples = diagnostics ? nodeDspLatencySamples(diagnostics) : null;
  const values = {
    peak: formatDspStatusDb(averages.add("peak", metrics?.peakDbfs)),
    rms: formatDspStatusDb(averages.add("rms", metrics?.rmsDbfs)),
    headroom: formatDspStatusHeadroom(averages.add("headroom", metrics?.headroomDb)),
    processing: formatDspStatusTime(averages.add("processing", timeUs), uiState.dspPerformance?.totalProcessingTimeUs),
    latency: formatDspStatusLatency(averages.add("latency", latencySamples), uiState.dspPerformance?.sampleRate),
  };
  if (averages.takeRenderTurn()) {
    setDspStatusValues(status, values);
  }
  // A rebuilt panel starts with dashes; fill the loudness tiles without waiting for a frame.
  updateSelectedNodeDspLoudness();
}

export function bindSelectedNodeDspStatusToggle(): void {
  const meterToggle = nodeParamsPanelElement?.querySelector<HTMLButtonElement>(".default-effect-shell-meter-toggle");
  const dspBadge = nodeParamsPanelElement?.querySelector<HTMLButtonElement>(".dsp-badge-toggle");
  const status = nodeParamsPanelElement?.querySelector<HTMLElement>(".effect-dsp-status");
  if (!status) {
    return;
  }

  function setDspVisible(visible: boolean): void {
    selectedNodeDspStatusVisible = visible;
    meterToggle?.setAttribute("aria-expanded", String(visible));
    if (meterToggle) {
      meterToggle.title = visible ? tr("effects.hideDspStatus") : tr("effects.showDspStatus");
    }
    if (dspBadge) {
      dspBadge.setAttribute("aria-expanded", String(visible));
      dspBadge.title = visible ? tr("effects.hideDspStatus") : tr("effects.showDspStatus");
      dspBadge.classList.toggle("is-active", visible);
    }
    status!.hidden = !visible;
    if (!visible) {
      closeDspStatusAddMenu();
    }
    updateSelectedNodeDspStatus();
  }

  meterToggle?.addEventListener("click", () => setDspVisible(!selectedNodeDspStatusVisible));
  dspBadge?.addEventListener("click", () => setDspVisible(!selectedNodeDspStatusVisible));

  status.querySelector<HTMLButtonElement>(".effect-dsp-status-close")?.addEventListener("click", () => {
    setDspVisible(false);
  });

  // A figure added or removed: redraw the tiles with every value, rather than wait for the next
  // averaged redraw, and start or stop the loudness measurement to suit.
  bindDspStatusTiles(status, EFFECT_DSP_STATUS, () => {
    const tiles = status.querySelector<HTMLElement>(".dsp-status-tiles");
    if (!tiles) {
      return;
    }
    tiles.innerHTML = renderDspStatusTiles(EFFECT_DSP_STATUS);
    effectDspStatusAverages.reset();
    updateSelectedNodeDspStatus();
  });
}

export function formatAnalyzerNumeric(value: number, unit: string, fractionDigits = 1): string {
  if (!Number.isFinite(value)) {
    return "—";
  }
  return `${value.toFixed(fractionDigits)} ${unit}`;
}

/**
 * The Channels row: the layout the engine runs this node in (configured, never guessed), with
 * what the analyzer measures as a hint when the two disagree. A stereo input whose second side
 * is silent, or carries the same signal, is still processed as two sides; the hint says so, so
 * the player can switch the input to mono rather than wonder why.
 *
 * The hint is returned apart from the mode because it comes and goes with the signal: it has a
 * line of its own under the mode, always reserved, so the tile does not change height (and push
 * the spectrogram below it around) when the measurement flips.
 */
export function formatAnalyzerChannelMode(
  levels: InputAnalyzerLevelTelemetry,
  configuredChannels?: number,
): { mode: string; hint: string } {
  const measuredStereo = typeof levels.channelMode === "string"
    ? levels.channelMode.toLowerCase() === "stereo"
    : Boolean(levels.stereo);
  const activeChannels = levels.activeChannelCount;

  if (configuredChannels === 1) {
    return { mode: tr("common.mono"), hint: "" };
  }

  if (configuredChannels === 2) {
    if (Number.isFinite(activeChannels) && activeChannels === 1) {
      return { mode: tr("common.stereo"), hint: tr("dsp.oneSideSilent") };
    }
    return { mode: tr("common.stereo"), hint: measuredStereo ? "" : tr("dsp.sidesIdentical") };
  }

  const mode = measuredStereo ? tr("common.stereo") : tr("common.mono");
  if (Number.isFinite(activeChannels) && (activeChannels as number) > 0) {
    return { mode, hint: `${activeChannels} ch` };
  }
  return { mode, hint: "" };
}

export function formatAnalyzerLufs(value: number | undefined, enabled = true): string {
  if (!enabled || !Number.isFinite(value)) {
    return "—";
  }
  return tr("common.lufs", { value: value!.toFixed(1) });
}

export function percentFsToDbfs(percentFs: number): number {
  if (!Number.isFinite(percentFs)) {
    return Number.NaN;
  }
  const linear = Math.max(0, Math.min(1, percentFs / 100));
  if (linear <= 1.0e-9) {
    return -120;
  }
  return 20 * Math.log10(linear);
}

export function drawAnalyzerSpectrogram(canvas: HTMLCanvasElement, history: number[][], minDbfs: number, maxDbfs: number): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    return;
  }

  const width = Math.max(1, Math.floor(canvas.clientWidth || 1));
  const height = Math.max(1, Math.floor(canvas.clientHeight || 1));
  const dpr = window.devicePixelRatio || 1;
  const targetWidth = Math.max(1, Math.round(width * dpr));
  const targetHeight = Math.max(1, Math.round(height * dpr));
  if (canvas.width !== targetWidth || canvas.height !== targetHeight) {
    canvas.width = targetWidth;
    canvas.height = targetHeight;
  }

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = "rgba(8, 10, 18, 0.92)";
  ctx.fillRect(0, 0, width, height);

  if (!history.length) {
    return;
  }

  const bins = history[0]?.length ?? 0;
  if (!bins) {
    return;
  }

  const dbRange = Math.max(1, maxDbfs - minDbfs);
  const columns = Math.min(width, history.length);
  const start = Math.max(0, history.length - columns);
  const rowHeight = height / bins;

  for (let x = 0; x < columns; ++x) {
    const frame = history[start + x];
    if (!Array.isArray(frame)) {
      continue;
    }
    for (let y = 0; y < bins; ++y) {
      const db = Number(frame[y]);
      const norm = Math.max(0, Math.min(1, (db - minDbfs) / dbRange));
      if (norm <= 0.001) {
        continue;
      }
      const hue = 230 - Math.round(norm * 190);
      const saturation = 76 + Math.round(norm * 18);
      const lightness = 12 + Math.round(norm * 56);
      ctx.fillStyle = `hsl(${hue} ${saturation}% ${lightness}%)`;
      ctx.fillRect(x, height - (y + 1) * rowHeight, 1, Math.max(1, rowHeight + 0.5));
    }
  }
}

export function drawAnalyzerBarkBands(canvas: HTMLCanvasElement, bandsDb: number[], minDbfs: number, maxDbfs: number): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    return;
  }

  const width = Math.max(1, Math.floor(canvas.clientWidth || 1));
  const height = Math.max(1, Math.floor(canvas.clientHeight || 1));
  const dpr = window.devicePixelRatio || 1;
  const targetWidth = Math.max(1, Math.round(width * dpr));
  const targetHeight = Math.max(1, Math.round(height * dpr));
  if (canvas.width !== targetWidth || canvas.height !== targetHeight) {
    canvas.width = targetWidth;
    canvas.height = targetHeight;
  }

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = "rgba(8, 10, 18, 0.92)";
  ctx.fillRect(0, 0, width, height);

  if (!Array.isArray(bandsDb) || !bandsDb.length) {
    return;
  }

  const barCount = bandsDb.length;
  const barGap = 1;
  const barWidth = Math.max(1, (width - (barCount - 1) * barGap) / barCount);
  const dbRange = Math.max(1, maxDbfs - minDbfs);

  for (let i = 0; i < barCount; ++i) {
    const db = Number(bandsDb[i]);
    const normalized = Math.max(0, Math.min(1, (db - minDbfs) / dbRange));
    const barHeight = Math.max(0, normalized * height);
    const x = i * (barWidth + barGap);
    const hue = 232 - Math.round(normalized * 168);
    const saturation = 76 + Math.round(normalized * 14);
    const lightness = 14 + Math.round(normalized * 58);
    ctx.fillStyle = `hsl(${hue} ${saturation}% ${lightness}%)`;
    ctx.fillRect(x, height - barHeight, barWidth, barHeight);
  }
}

export function updateSelectedNodeAnalyzerPanel(): void {
  const analyzerPanel = nodeParamsPanelElement?.querySelector<HTMLElement>(".input-analyzer-panel");
  const nodeId = getSelectedNodeId();
  if (!analyzerPanel || !nodeId) {
    return;
  }

  const diagnostics = getSelectedNodeDiagnosticsEntry();
  const analyzer = diagnostics?.analyzer;
  const levels = analyzer?.levels;
  const spectrogram = analyzer?.spectrogram;
  const bark = analyzer?.bark;

  const peakPercentEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="peakPercent"]');
  const rmsPercentEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="rmsPercent"]');
  const rmsDbuEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="rmsDbu"]');
  const rmsDbvEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="rmsDbv"]');
  const rmsVoltsEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="rmsVolts"]');
  const momentaryLufsEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="momentaryLufs"]');
  const shortTermLufsEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="shortTermLufs"]');
  const integratedLufsEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="integratedLufs"]');
  const channelModeEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="channelMode"]');
  const channelHintEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="channelHint"]');
  const peakDbfsEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="peakDbfs"]');
  const rmsDbfsEl = analyzerPanel.querySelector<HTMLElement>('[data-analyzer-field="rmsDbfs"]');
  const updatedAtEl = analyzerPanel.querySelector<HTMLElement>(".input-analyzer-updated");
  const canvas = analyzerPanel.querySelector<HTMLCanvasElement>(".input-analyzer-spectrogram-canvas");
  const barkCanvas = analyzerPanel.querySelector<HTMLCanvasElement>(".input-analyzer-bark-canvas");

  if (!levels || !spectrogram || !Array.isArray(spectrogram.binsDb)) {
    if (peakPercentEl) peakPercentEl.textContent = "—";
    if (rmsPercentEl) rmsPercentEl.textContent = "—";
    if (rmsDbuEl) rmsDbuEl.textContent = "—";
    if (rmsDbvEl) rmsDbvEl.textContent = "—";
    if (rmsVoltsEl) rmsVoltsEl.textContent = "—";
    if (momentaryLufsEl) momentaryLufsEl.textContent = "—";
    if (shortTermLufsEl) shortTermLufsEl.textContent = "—";
    if (integratedLufsEl) integratedLufsEl.textContent = "—";
    if (channelModeEl) channelModeEl.textContent = "—";
    if (channelHintEl) channelHintEl.textContent = "";
    if (peakDbfsEl) peakDbfsEl.textContent = "—";
    if (rmsDbfsEl) rmsDbfsEl.textContent = "—";
    if (updatedAtEl) updatedAtEl.textContent = tr("effects.waitingForLiveAnalyzerData");
    if (canvas) {
      drawAnalyzerSpectrogram(canvas, [], -120, 0);
    }
    if (barkCanvas) {
      drawAnalyzerBarkBands(barkCanvas, [], -96, 0);
    }
    return;
  }

  if (peakPercentEl) peakPercentEl.textContent = formatAnalyzerNumeric(levels.peakPercent, "%");
  if (rmsPercentEl) rmsPercentEl.textContent = formatAnalyzerNumeric(levels.rmsPercent, "%");
  if (rmsDbuEl) rmsDbuEl.textContent = formatAnalyzerNumeric(levels.rmsDbu, "dBu");
  if (rmsDbvEl) rmsDbvEl.textContent = formatAnalyzerNumeric(levels.rmsDbv, "dBV");
  if (rmsVoltsEl) rmsVoltsEl.textContent = formatAnalyzerNumeric(levels.rmsVolts, "Vrms", 3);
  if (momentaryLufsEl) momentaryLufsEl.textContent = formatAnalyzerLufs(levels.momentaryLufs, levels.loudnessValid !== false);
  if (shortTermLufsEl) shortTermLufsEl.textContent = formatAnalyzerLufs(levels.shortTermLufs, levels.loudnessValid !== false);
  if (integratedLufsEl) integratedLufsEl.textContent = formatAnalyzerLufs(levels.integratedLufs, levels.loudnessValid !== false);
  const channels = formatAnalyzerChannelMode(levels, diagnostics?.channelCount);
  if (channelModeEl) channelModeEl.textContent = channels.mode;
  if (channelHintEl) channelHintEl.textContent = channels.hint;
  if (peakDbfsEl) peakDbfsEl.textContent = formatAnalyzerNumeric(percentFsToDbfs(levels.peakPercent), "dBFS");
  if (rmsDbfsEl) rmsDbfsEl.textContent = formatAnalyzerNumeric(percentFsToDbfs(levels.rmsPercent), "dBFS");

  if (updatedAtEl) {
    updatedAtEl.textContent = Number.isFinite(spectrogram.generatedAtMs)
      ? tr("effects.updated", { toLocaleTimeString: new Date(Number(spectrogram.generatedAtMs)).toLocaleTimeString() })
      : tr("effects.updatedLive");
  }

  const history = analyzerSpectrogramHistoryByNode.get(nodeId) ?? [];
  history.push(spectrogram.binsDb.slice());
  while (history.length > ANALYZER_SPECTROGRAM_HISTORY_FRAMES) {
    history.shift();
  }
  analyzerSpectrogramHistoryByNode.set(nodeId, history);

  if (canvas) {
    drawAnalyzerSpectrogram(
      canvas,
      history,
      Number.isFinite(spectrogram.minDbfs) ? spectrogram.minDbfs : -120,
      Number.isFinite(spectrogram.maxDbfs) ? spectrogram.maxDbfs : 0,
    );
  }
  if (barkCanvas) {
    drawAnalyzerBarkBands(
      barkCanvas,
      Array.isArray(bark?.bandsDb) ? bark.bandsDb : [],
      Number.isFinite(bark?.minDbfs) ? Number(bark?.minDbfs) : -96,
      Number.isFinite(bark?.maxDbfs) ? Number(bark?.maxDbfs) : 0,
    );
  }
}

/**
 * Clears the smoothed DSP averages. Called when the selected node changes so
 * the readout does not blend one effect's numbers into the next.
 */
export function resetDspStatusAverages(): void {
  effectDspStatusAverages.reset();
}

/** Whether the DSP status readout is expanded in the node parameters panel. */
export function isDspStatusVisible(): boolean {
  return selectedNodeDspStatusVisible;
}

const CLIP_STATES = ["clip-on", "clip-off", "clip-inactive", "clip-unknown"] as const;

/**
 * Sets the clip indicator on every node in the signal path bar from the latest
 * diagnostics snapshot — all of them, unlike the selected-node readouts above —
 * and lights the connectors and node underglows with the signal level.
 */
export function updateSignalPathClipIndicators(): void {
  updateSignalPathFlow();
  const nodeElements = signalPathNodesElement?.querySelectorAll(".signal-node[data-node-id]");
  if (!nodeElements) {
    return;
  }

  const diagnostics = uiState.signalDiagnostics;

  // Build a map of nodeId → clipped for all nodes in the diagnostics snapshot.
  // No preset-ID filtering here: effect nodes use unique UUIDs so there is no
  // collision across preset instances, and __input__/__output__ are resolved via
  // dedicated diagnostics.input / diagnostics.output fields below.
  const nodeClipMap = new Map<string, boolean>();
  if (diagnostics) {
    diagnostics.nodes.forEach((node) => {
      if (typeof node.nodeId === "string") {
        nodeClipMap.set(node.nodeId, Boolean(node.levels?.clipped));
      }
    });
  }

  nodeElements.forEach((element) => {
    const el = element as HTMLElement;
    const indicator = el.querySelector(".node-clip-indicator") as HTMLElement | null;
    if (!indicator) return;

    let state: string;
    let title: string;
    if (!diagnostics) {
      state = "clip-inactive";
      title = tr("effects.waitingForDiagnosticsData");
    } else {
      const nodeId = el.dataset.nodeId ?? "";
      let clipped: boolean | undefined;

      if (nodeId === "__input__") {
        clipped = diagnostics.input?.clipped;
      } else if (nodeId === "__output__") {
        clipped = diagnostics.output?.clipped;
      } else if (nodeClipMap.has(nodeId)) {
        clipped = nodeClipMap.get(nodeId);
      }

      if (clipped === true) {
        state = "clip-on";
        title = tr("effects.clippingDetected");
      } else if (clipped === false) {
        state = "clip-off";
        title = tr("effects.noClipping");
      } else {
        state = "clip-unknown";
        title = tr("effects.noDiagnosticsData");
      }
    }

    // This runs twenty times a second. Rewriting an unchanged class still restyles
    // the LED, so only touch it when the state actually moves.
    if (!indicator.classList.contains(state)) {
      indicator.classList.remove(...CLIP_STATES);
      indicator.classList.add(state);
    }
    if (indicator.title !== title) {
      indicator.title = title;
    }
  });
}
