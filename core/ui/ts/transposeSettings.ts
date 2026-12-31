/**
 * The global transpose: its knob in the control bar, and the settings flyout behind the chevron
 * beside the readout.
 *
 * The flyout has every parameter of the Transpose effect, built from the engine's own definitions
 * as the gate's is (gateSettings.ts), so one added to the effect appears here too. Values live on
 * the global chain's `global_transpose` node: a change is sent as `transpose.<key>` and written
 * onto the node, the copy the settings are saved from.
 */

import { sendGlobalChainParam } from "./bridge.js";
import { EffectGuids } from "./effectGuids.js";
import {
  bindFlyoutParamRows,
  buildFlyoutParamRows,
  type FlyoutParamBinding,
  refreshFlyoutParamRows,
} from "./flyoutParamControls.js";
import { tr, trHtml } from "./i18n.js";
import { GenericKnob } from "./knob.js";
import { EffectTypeRegistry, type ParameterDef } from "./presetV2.js";
import { createSettingsFlyout } from "./settingsFlyout.js";
import { uiState } from "./state.js";
import type { GraphNode } from "./types.js";

/** The global transpose's reach, narrower than the effect's, which goes down three octaves. */
const MAX_SEMITONES = 12;

let transposeKnob: GenericKnob | null = null;
let flyoutKnobs = new Map<string, GenericKnob>();
let flyoutBuilt = false;
let controlsInitialized = false;

function transposeNode(): GraphNode | undefined {
  const nodes = uiState.globalSignalChain?.preChainGraph?.nodes;
  return nodes?.find((node) => node.id === "global_transpose") ?? nodes?.find((node) => node.type === EffectGuids.kTranspose);
}

function transposeParamDefs(): ParameterDef[] {
  const defs = EffectTypeRegistry.get(EffectGuids.kTranspose)?.parameters ?? [];
  return defs.map((def) => (def.key === "semitones" ? { ...def, min: -MAX_SEMITONES, max: MAX_SEMITONES } : def));
}

function transposeParamValue(def: ParameterDef): number {
  const stored = transposeNode()?.params[def.key];
  return typeof stored === "number" && Number.isFinite(stored) ? stored : def.default;
}

/** Sends a shift. The transpose is on only while it shifts. */
function applySemitones(value: number): void {
  const semitones = Math.round(value);
  const enabled = semitones !== 0;
  const node = transposeNode();
  if (node) {
    node.params.semitones = semitones;
    node.bypassed = !enabled;
  }
  sendGlobalChainParam("transpose.semitones", semitones);
  sendGlobalChainParam("transpose.enabled", enabled);
}

function applyTransposeParam(key: string, value: number): void {
  if (key === "semitones") {
    applySemitones(value);
    transposeKnob?.setValue(value);
    return;
  }
  const node = transposeNode();
  if (node) {
    node.params[key] = value;
  }
  sendGlobalChainParam(`transpose.${key}`, value);
}

function paramHint(key: string): string | undefined {
  switch (key) {
    case "engine": return tr("audio.transposeEngineHint");
    case "smoothChords": return tr("audio.transposeSmoothChordsHint");
    case "toneCorrection": return tr("audio.transposeToneCorrectionHint");
    default: return undefined;
  }
}

const transposeBinding: FlyoutParamBinding = {
  idPrefix: "global_transpose",
  value: (def) => transposeParamValue(def),
  apply: (key, value) => applyTransposeParam(key, value),
  hint: (def) => paramHint(def.key),
};

const flyout = createSettingsFlyout({
  triggerId: "transpose-settings-trigger",
  flyoutId: "transpose-settings-flyout",
  prepare: () => {
    if (!flyoutBuilt && !buildFlyout()) {
      return false;
    }
    refreshFlyoutValues();
    return true;
  },
});

/** Builds the flyout from the catalogue. False while the catalogue has not arrived. */
function buildFlyout(): boolean {
  const root = flyout.element();
  const defs = transposeParamDefs();
  if (!root || defs.length === 0) {
    return false;
  }

  root.innerHTML = `
    <div class="flyout-settings-header">
      <span class="flyout-settings-title">${trHtml("common.transpose2")}</span>
    </div>
    <div class="flyout-settings-params">${buildFlyoutParamRows(defs, transposeBinding)}</div>
    <div class="flyout-settings-footer">
      <button type="button" class="flyout-settings-reset">${trHtml("settings.resetToDefaults")}</button>
    </div>`;

  flyoutKnobs = bindFlyoutParamRows(root, defs, transposeBinding);
  root.querySelector<HTMLButtonElement>(".flyout-settings-reset")?.addEventListener("click", () => {
    transposeParamDefs().forEach((def) => applyTransposeParam(def.key, def.default));
    refreshFlyoutValues();
  });
  flyoutBuilt = true;
  return true;
}

function refreshFlyoutValues(): void {
  const root = flyout.element();
  if (root && flyoutBuilt) {
    refreshFlyoutParamRows(root, transposeParamDefs(), flyoutKnobs, transposeBinding);
  }
}

export function initializeTransposeControls(): void {
  if (controlsInitialized) {
    return;
  }
  controlsInitialized = true;

  const knobElement = document.querySelector<HTMLElement>('.knob[data-param="transpose"]');
  if (knobElement) {
    const change = (value: number): void => {
      const rounded = Math.round(value);
      if (Math.abs(value - rounded) > 0.01) {
        transposeKnob?.setValue(rounded);
      }
      applySemitones(rounded);
      flyoutKnobs.get("semitones")?.setValue(rounded);
    };
    transposeKnob = new GenericKnob({
      knobElement,
      paramId: "transpose",
      minValue: -MAX_SEMITONES,
      maxValue: MAX_SEMITONES,
      defaultValue: 0,
      displayFormat: (value) => {
        const rounded = Math.round(value);
        return rounded >= 0 ? tr("app.st", { rounded }) : `${rounded} st`;
      },
      valueDisplayId: "transpose-value",
      sensitivity: 0.1,
      sendParameter: false,
      onValueChange: change,
      onValueCommit: applySemitones,
    });
  }

  flyout.bind();
}

/** Shows the chain's values, which can arrive or change after the controls are bound. */
export function syncTransposeControlsFromState(): void {
  const semitones = transposeNode()?.params.semitones
    ?? uiState.parameters.values?.find((param) => param.id === "transpose")?.value;
  if (typeof semitones === "number") {
    transposeKnob?.setValue(semitones);
  }
  refreshFlyoutValues();
}
