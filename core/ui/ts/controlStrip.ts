/**
 * Whether the control bar is its one-line strip: at compact density, and at full density on every
 * view but Play, where a page of presets or settings needs the height more than the knobs do.
 * CSS reads it as `data-control-strip` on the root (css/control-strip.css).
 */

import { isCompact } from "./compactMode.js";

const root = document.documentElement;

export function isControlStrip(): boolean {
  return "controlStrip" in root.dataset;
}

/** After the density or the main panel changes. Dispatches "controlStripChanged" when the bar changes shape. */
export function syncControlStrip(): void {
  const panel = root.dataset.mainPanel;
  const strip = isCompact() || (panel !== undefined && panel !== "visualizer");
  if (strip === isControlStrip()) {
    return;
  }
  if (strip) {
    root.dataset.controlStrip = "";
  } else {
    delete root.dataset.controlStrip;
  }
  window.dispatchEvent(new CustomEvent("controlStripChanged"));
}
