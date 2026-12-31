/**
 * "Smooth Chords for Transpose" and "Tone Correction for Transpose" in Settings → DSP Performance.
 *
 * Each is a parameter of the global pre-chain transpose, so it is read from and
 * kept with the global chain rather than the app settings. The Transpose effect shows the same
 * parameters among its own controls.
 */

import { sendGlobalChainParam } from "../bridge.js";
import { EffectGuids } from "../effectGuids.js";
import { tr } from "../i18n.js";
import { uiState } from "../state.js";
import type { GraphNode } from "../types.js";

type TransposeParam = "smoothChords" | "toneCorrection";

function transposeNode(): GraphNode | undefined {
  const nodes = uiState.globalSignalChain?.preChainGraph?.nodes;
  return nodes?.find((node) => node.id === "global_transpose") ?? nodes?.find((node) => node.type === EffectGuids.kTranspose);
}

function transposeParam(param: TransposeParam): number {
  return Number(transposeNode()?.params[param] ?? 0);
}

function input(id: string): HTMLInputElement | null {
  return document.getElementById(id) as HTMLInputElement | null;
}

const smoothChordsToggle = () => input("transpose-smooth-chords-toggle");
const toneCorrectionSlider = () => input("transpose-tone-correction");

function setTransposeParam(param: TransposeParam, value: number | boolean): void {
  const node = transposeNode();
  if (node) {
    node.params[param] = Number(value);
  }
  sendGlobalChainParam(`transpose.${param}`, value);
}

function showToneCorrection(percent: number): void {
  const text = percent > 0 ? `${percent}%` : tr("common.off");
  const value = document.getElementById("transpose-tone-correction-value");
  if (value) value.textContent = text;
  toneCorrectionSlider()?.setAttribute("aria-valuetext", text);
}

export function initTransposeSettings(): void {
  const toggle = smoothChordsToggle();
  if (toggle && toggle.dataset.bound !== "true") {
    toggle.dataset.bound = "true";
    toggle.addEventListener("change", () => setTransposeParam("smoothChords", toggle.checked));
  }
  const slider = toneCorrectionSlider();
  if (slider && slider.dataset.bound !== "true") {
    slider.dataset.bound = "true";
    slider.addEventListener("input", () => {
      const percent = Number(slider.value);
      showToneCorrection(percent);
      setTransposeParam("toneCorrection", percent);
    });
  }
  refreshTransposeSettings();
}

/** Shows the chain's values, which can arrive or change after the panel binds. */
export function refreshTransposeSettings(): void {
  const toggle = smoothChordsToggle();
  if (toggle) {
    toggle.checked = transposeParam("smoothChords") >= 0.5;
  }
  const slider = toneCorrectionSlider();
  if (slider) {
    const percent = Math.round(transposeParam("toneCorrection"));
    slider.value = String(percent);
    showToneCorrection(percent);
  }
}
