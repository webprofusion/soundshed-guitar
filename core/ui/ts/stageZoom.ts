/**
 * The signal chain and the effect panel grow with the window.
 *
 * At full density everything round them (the header, the control bar, the footer) keeps its size, so
 * a larger window only added empty space under the panel. Both take a CSS zoom instead, on top of the
 * UI zoom on the body: 1 at the default window, and the same for both up to the player's one limit
 * (Settings > User Interface, 1.3 unless changed, 2 at most). In a window smaller than the default only
 * the chain shrinks, to 0.85, before compact density takes over. It is set when the window or the limit
 * changes and when a panel is drawn, never per frame.
 *
 * Code that turns a client rect inside either of them into pixels of its own divides by
 * `getEffectiveZoom` (pointerDrag.ts), not by `getUiZoom`.
 */

import { getAppSetting } from "./appSettingsStore.js";
import { effectiveViewport, isCompact } from "./compactMode.js";
import { AppSetting, AppSettingDefault } from "./generated/appConfig.js";

/** The window the chain and the panel are drawn at their own size in. */
const BASE_WIDTH = 1200;
const BASE_HEIGHT = 850;
/** Height of the header, the control bar and the footer, which do not grow. */
const FIXED_HEIGHT = 212;
const PANEL_MIN_ZOOM = 1;
const CHAIN_MIN_ZOOM = 0.85;
const MAX_ZOOM = 2;
/** A window being resized steps through few sizes rather than laying the stage out for every pixel. */
const ZOOM_STEP = 0.05;

function snap(zoom: number, min: number): number {
  const steps = Math.floor(zoom / ZOOM_STEP + 1e-6);
  return Math.max(min, Math.round(steps * ZOOM_STEP * 100) / 100);
}

/** The most a large window enlarges either of them, in percent. */
export function stageMaxZoomPercent(): number {
  const stored = getAppSetting(AppSetting.uiStageZoomMax);
  const percent = typeof stored === "number" ? stored : AppSettingDefault.uiStageZoomMax;
  return Math.min(MAX_ZOOM * 100, Math.max(100, percent));
}

function zoomForViewport(width: number, height: number, min: number): number {
  const room = Math.min(width / BASE_WIDTH, (height - FIXED_HEIGHT) / (BASE_HEIGHT - FIXED_HEIGHT));
  return snap(Math.min(room, stageMaxZoomPercent() / 100), min);
}

export function panelZoomForViewport(width: number, height: number): number {
  return zoomForViewport(width, height, PANEL_MIN_ZOOM);
}

export function chainZoomForViewport(width: number, height: number): number {
  return zoomForViewport(width, height, CHAIN_MIN_ZOOM);
}

function currentZoom(zoomFor: (width: number, height: number) => number): number {
  if (isCompact()) {
    return 1;
  }
  const { width, height } = effectiveViewport();
  return zoomFor(width, height);
}

function setZoom(element: HTMLElement, zoom: number): void {
  const value = zoom === 1 ? "" : String(zoom);
  if (element.style.zoom !== value) {
    element.style.zoom = value;
    // For css/text-floor.css, which cannot read the zoom.
    element.style.setProperty("--stage-zoom", String(zoom));
  }
}

/**
 * Sizes the effect panel, less where it would then need scrolling: a tall panel keeps all of its controls
 * in view before it gets larger ones.
 */
export function fitStagePanel(): void {
  const panel = document.getElementById("node-params-panel");
  const scroller = document.getElementById("visualization-panel");
  if (!panel) {
    return;
  }
  const zoom = currentZoom(panelZoomForViewport);
  setZoom(panel, zoom);
  if (zoom === 1 || !scroller || scroller.clientHeight === 0) {
    return;
  }
  const overflow = scroller.scrollHeight - scroller.clientHeight;
  const height = panel.offsetHeight * zoom;
  if (overflow > 0 && height > 0) {
    setZoom(panel, snap((zoom * Math.max(0, height - overflow)) / height, PANEL_MIN_ZOOM));
  }
}

export function applyStageZoom(): void {
  const bar = document.getElementById("signal-path-bar");
  if (bar) {
    setZoom(bar, currentZoom(chainZoomForViewport));
  }
  fitStagePanel();
}

export function initStageZoom(): void {
  window.addEventListener("resize", applyStageZoom);
  window.addEventListener("densityChanged", applyStageZoom);
  window.addEventListener("uiSettingsApplied", applyStageZoom);
  // The chain takes more or less of the height, or the panel comes back into view.
  const scroller = document.getElementById("visualization-panel");
  if (scroller && typeof ResizeObserver === "function") {
    new ResizeObserver(fitStagePanel).observe(scroller);
  }
  applyStageZoom();
}
