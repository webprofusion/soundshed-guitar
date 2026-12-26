/**
 * The "Smooth Chords for Transpose" toggle in Settings → DSP Performance.
 *
 * It is the global pre-chain transpose's `smoothChords` parameter, off by default, so it is read
 * from and kept with the global chain rather than the app settings. The Transpose, Pitch Shift,
 * Octave and Harmonizer effects show the same parameter among their own controls.
 */

import { sendGlobalChainParam } from "../bridge.js";
import { EffectGuids } from "../effectGuids.js";
import { uiState } from "../state.js";
import type { GraphNode } from "../types.js";

const PARAM = "smoothChords";

function transposeNode(): GraphNode | undefined {
  const nodes = uiState.globalSignalChain?.preChainGraph?.nodes;
  return nodes?.find((node) => node.id === "global_transpose") ?? nodes?.find((node) => node.type === EffectGuids.kTranspose);
}

function smoothChordsToggle(): HTMLInputElement | null {
  return document.getElementById("transpose-smooth-chords-toggle") as HTMLInputElement | null;
}

export function initTransposeSmoothChordsToggle(): void {
  const toggle = smoothChordsToggle();
  if (!toggle || toggle.dataset.bound === "true") return;
  toggle.dataset.bound = "true";
  refreshTransposeSmoothChordsToggle();
  toggle.addEventListener("change", () => {
    const node = transposeNode();
    if (node) {
      node.params[PARAM] = toggle.checked ? 1 : 0;
    }
    sendGlobalChainParam(`transpose.${PARAM}`, toggle.checked);
  });
}

/** Shows the chain's value, which can arrive or change after the panel binds. */
export function refreshTransposeSmoothChordsToggle(): void {
  const toggle = smoothChordsToggle();
  if (toggle) {
    toggle.checked = Number(transposeNode()?.params[PARAM] ?? 0) >= 0.5;
  }
}
