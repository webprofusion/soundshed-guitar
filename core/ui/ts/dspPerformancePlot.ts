/**
 * Settings → DSP Performance: the DSP load plot and its load, peak and latency figures, drawn
 * from the history the engine reports (uiState.dspLoadHistoryPercent / dspPerformance).
 * Split from views.ts.
 */

import { uiState } from "./state.js";
import type { DSPPerformanceStats } from "./types.js";
import { tr } from "./i18n.js";

let dspPerformancePlotRafId: number | null = null;

function getPerformancePlotThemeColors(canvas: HTMLCanvasElement): {
  line: string;
  fill: string;
  grid: string;
} {
  const styles = window.getComputedStyle(canvas);
  return {
    line: styles.getPropertyValue("--performance-plot-line").trim() || "rgba(104, 184, 104, 0.95)",
    fill: styles.getPropertyValue("--performance-plot-fill").trim() || "rgba(104, 184, 104, 0.18)",
    grid: styles.getPropertyValue("--performance-plot-grid").trim() || "rgba(255, 255, 255, 0.14)",
  };
}

/** The sub-tab is remembered while Settings is closed, so Settings itself must be open too. */
function isDSPPerformanceTabVisible(): boolean {
  const panel = document.getElementById("equipment-tab-performance");
  return Boolean(panel && panel.classList.contains("active") && !panel.hasAttribute("hidden")
    && document.getElementById("panel-settings")?.classList.contains("active"));
}

/** Its Diagnostics sub-tab: the plot and the tables. The load figures above the sub-tabs show on every one. */
/** Whether Settings → DSP Performance is open on its Diagnostics sub-tab. */
export function isDSPDiagnosticsVisible(): boolean {
  const panel = document.getElementById("performance-diagnostics-panel");
  return isDSPPerformanceTabVisible() && Boolean(panel && !panel.hasAttribute("hidden"));
}

export function scheduleDSPPerformancePlotUpdate(): void {
  if (dspPerformancePlotRafId !== null) {
    return;
  }

  dspPerformancePlotRafId = window.requestAnimationFrame(() => {
    dspPerformancePlotRafId = null;
    updateDSPPerformancePlot();
  });
}

export function updateDSPPerformancePlot(): void {
  if (!isDSPPerformanceTabVisible()) return;

  const history = uiState.dspLoadHistoryPercent;
  if (history.length === 0) return;
  updateDSPPerformanceFigures(history);

  const canvas = document.getElementById("performance-plot") as HTMLCanvasElement;
  if (!canvas || !isDSPDiagnosticsVisible()) return;

  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const themeColors = getPerformancePlotThemeColors(canvas);

  const displayWidth = Math.max(1, Math.floor(canvas.clientWidth));
  const displayHeight = Math.max(1, Math.floor(canvas.clientHeight));
  if (displayWidth === 1 || displayHeight === 1) return;

  const dpr = window.devicePixelRatio || 1;
  const desiredWidth = Math.max(1, Math.floor(displayWidth * dpr));
  const desiredHeight = Math.max(1, Math.floor(displayHeight * dpr));
  if (canvas.width !== desiredWidth || canvas.height !== desiredHeight) {
    canvas.width = desiredWidth;
    canvas.height = desiredHeight;
  }

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

  // Clear canvas
  ctx.clearRect(0, 0, displayWidth, displayHeight);

  // Set up drawing
  const width = displayWidth;
  const height = displayHeight;
  const maxLoad = Math.max(...history, 100); // At least 100% for scale

  const sampleCount = Math.max(1, history.length - 1);
  const points = history.map((loadPercent, index) => ({
    x: (index / sampleCount) * width,
    y: height - (loadPercent / maxLoad) * height,
  }));

  ctx.beginPath();
  points.forEach((point, index) => {
    if (index === 0) {
      ctx.moveTo(point.x, point.y);
    } else {
      ctx.lineTo(point.x, point.y);
    }
  });
  ctx.lineTo(width, height);
  ctx.lineTo(0, height);
  ctx.closePath();
  ctx.fillStyle = themeColors.fill;
  ctx.fill();

  ctx.beginPath();
  points.forEach((point, index) => {
    if (index === 0) {
      ctx.moveTo(point.x, point.y);
    } else {
      ctx.lineTo(point.x, point.y);
    }
  });
  ctx.strokeStyle = themeColors.line;
  ctx.lineWidth = 2;
  ctx.stroke();

  // Draw grid lines
  ctx.strokeStyle = themeColors.grid;
  ctx.lineWidth = 1;
  ctx.setLineDash([5, 5]);

  // Horizontal grid (25%, 50%, 75%)
  for (let percent = 25; percent < 100; percent += 25) {
    const y = height - (percent / maxLoad) * height;
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(width, y);
    ctx.stroke();
  }

  ctx.setLineDash([]);
}

/** DSP Load, Peak Load and Chain latency, over the section's sub-tabs. */
function updateDSPPerformanceFigures(history: number[]): void {
  const currentLoad = history[history.length - 1];
  const loadValue = document.getElementById("dsp-load-value");
  if (loadValue) {
    loadValue.textContent = `${currentLoad.toFixed(1)}%`;
  }

  const peakValue = document.getElementById("dsp-peak-value");
  if (peakValue) {
    const peakLoad = Math.max(...history);
    peakValue.textContent = `${peakLoad.toFixed(1)}%`;
  }

  const latencyValue = document.getElementById("dsp-latency-value");
  if (latencyValue) {
    latencyValue.textContent = formatLatencyValue(uiState.dspPerformance);
  }
}

function formatLatencyValue(stats: DSPPerformanceStats | null | undefined): string {
  if (!stats) {
    return "—";
  }

  const latencySamples = stats.totalLatencySamples;
  if (typeof latencySamples !== "number" || !isFinite(latencySamples) || latencySamples < 0) {
    return "—";
  }

  const sampleRate = stats.sampleRate ?? 0;
  if (sampleRate > 0) {
    const latencyMs = (latencySamples / sampleRate) * 1000.0;
    return tr("common.samplesMs", { latencySamples, latencyMs: latencyMs.toFixed(2) });
  }

  return tr("effects.samples", { latency: latencySamples });
}
