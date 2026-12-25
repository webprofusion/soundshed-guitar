/**
 * The signal chain and the effect panel grow with the window.
 *
 * At full density everything round them (the header, the control bar, the footer) keeps its size, so
 * a larger window only added empty space under the panel. Both take a CSS zoom instead, on top of the
 * UI zoom on the body: 1 at the default window, 1.35 at 1920x1080, 1.9 at 2560x1440. It is set when the
 * window changes and when a panel is drawn, never per frame.
 *
 * Code that turns a client rect inside either of them into pixels of its own divides by
 * `getEffectiveZoom` (pointerDrag.ts), not by `getUiZoom`.
 */

import { effectiveViewport, isCompact } from "./compactMode.js";

/** The window the chain and the panel are drawn at their own size in. */
const BASE_WIDTH = 1200;
const BASE_HEIGHT = 850;
/** Height of the header, the control bar and the footer, which do not grow. */
const FIXED_HEIGHT = 212;
const MAX_ZOOM = 2;
/** A window being resized steps through few sizes rather than laying the stage out for every pixel. */
const ZOOM_STEP = 0.05;

function snap(zoom: number): number {
  const steps = Math.floor(Math.min(MAX_ZOOM, zoom) / ZOOM_STEP + 1e-6);
  return Math.max(1, Math.round(steps * ZOOM_STEP * 100) / 100);
}

export function stageZoomForViewport(width: number, height: number): number {
  return snap(Math.min(width / BASE_WIDTH, (height - FIXED_HEIGHT) / (BASE_HEIGHT - FIXED_HEIGHT)));
}

function currentStageZoom(): number {
  if (isCompact()) {
    return 1;
  }
  const { width, height } = effectiveViewport();
  return stageZoomForViewport(width, height);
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
  const zoom = currentStageZoom();
  setZoom(panel, zoom);
  if (zoom === 1 || !scroller || scroller.clientHeight === 0) {
    return;
  }
  const overflow = scroller.scrollHeight - scroller.clientHeight;
  const height = panel.offsetHeight * zoom;
  if (overflow > 0 && height > 0) {
    setZoom(panel, snap((zoom * Math.max(0, height - overflow)) / height));
  }
}

function applyStageZoom(): void {
  const bar = document.getElementById("signal-path-bar");
  if (bar) {
    setZoom(bar, currentStageZoom());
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
