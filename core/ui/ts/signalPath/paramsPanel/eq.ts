/**
 * The EQ curve visualisation, with the live spectrum of the node's input
 * behind it, and the graphic EQ band controls beneath it.
 */

import { EffectGuids } from "../../effectGuids.js";
import { eqShowsOneBand, renderEqBandStrip } from "../../eqBandStrip.js";
import { EQ_BAND_KEYS, eqBandCount } from "../../eqBands.js";
import { EqCurveInteraction, GRAPHIC_EQ_FREQUENCIES, buildEqBandConfigsFromParams, clampGraphicEqFrequency, drawEqCurve, eqBandChangeToParams, graphicEqFrequencyBounds, graphicEqResponseQuery } from "../../eqCurve.js";
import { anchoredFrequencyAxis, type EqFrequencyAxis } from "../../eqPlot.js";
import { EffectTypeRegistry, getNodeEffectInfo } from "../../presetV2.js";
import { getActivePresetForRender } from "../../state.js";
import type { GraphNode, Preset } from "../../types.js";
import { sendSignalPathNodeParamUpdate } from "../commands.js";
import { requestNodeParamsPanel } from "../render.js";
import { nodeParamsPanelElement } from "../state.js";
import { ensureNodeSpectrumWatcher, fitCanvasToLayout } from "./nodeSpectrum.js";
import { isPickupMatchNode } from "./pickupResponse.js";
import { nodeParamKnobs, paramsPanelInteractions } from "./state.js";

/**
 * The graphic EQ's sliders are spaced evenly, not by frequency, so its plot is
 * pinned to where each slider actually sits: the spectrum and the curve then
 * line up with the slider for each band. Measured on every draw, since the
 * sliders move with the panel's width. Null falls back to the plain log axis.
 */
function graphicEqSliderAxis(canvas: HTMLCanvasElement, node: GraphNode): EqFrequencyAxis | null {
  const canvasRect = canvas.getBoundingClientRect();
  const section = canvas.closest(".graphic-eq-controls");
  if (!section || canvasRect.width <= 0) {
    return null;
  }
  const scale = canvas.width / canvasRect.width;
  const anchors = Array.from(section.querySelectorAll<HTMLElement>(".graphic-eq-band")).flatMap((band) => {
    const number = Number(band.dataset.bandNumber);
    const slider = band.querySelector<HTMLElement>(".graphic-eq-gain")?.getBoundingClientRect();
    if (!slider || slider.width <= 0 || !Number.isInteger(number) || number < 1) {
      return [];
    }
    const freq = node.params[`band${number}Freq`] ?? GRAPHIC_EQ_FREQUENCIES[number - 1];
    return [{ freq, x: (slider.left + slider.width / 2 - canvasRect.left) * scale }];
  });
  return anchoredFrequencyAxis(anchors);
}

/** The band last tapped, on its handle or its button, and the node it is on. */
const pickedEqBand = { nodeId: "", band: 0 };

/**
 * With 6 or 8 bands the panel shows one band's group, picked on the strip under the curve or by
 * its handle. A custom layout places its own controls, so it has no strip.
 */
function syncEqBandStrip(node: GraphNode): void {
  const count = eqBandCount(node.params ?? {});
  const tapped = pickedEqBand.nodeId === node.id && pickedEqBand.band < count;
  const picked = pickedEqBand.nodeId === node.id ? Math.min(pickedEqBand.band, count - 1) : 0;
  const strip = nodeParamsPanelElement?.querySelector<HTMLElement>("[data-eq-band-strip]");
  const oneBand = strip !== null && strip !== undefined && eqShowsOneBand(count);
  paramsPanelInteractions.eq?.setSelectedBand(oneBand || tapped ? picked : -1, tapped);
  if (!strip) {
    return;
  }
  EQ_BAND_KEYS.forEach((keys, index) => {
    nodeParamsPanelElement?.querySelector(`.node-param-knob[data-param-key="${keys.freq}"]`)
      ?.closest(".node-param-group-block")?.classList.toggle("is-other-eq-band", oneBand && index !== picked);
  });
  renderEqBandStrip(strip, count, picked, (band) => pickEqBand(node, band));
}

function pickEqBand(node: GraphNode, band: number): void {
  pickedEqBand.nodeId = node.id;
  pickedEqBand.band = band;
  syncEqBandStrip(node);
}

export function updateEqVisualization(node: GraphNode): void {
  const typeInfo = getNodeEffectInfo(node);
  if (!typeInfo || (typeInfo.category !== "eq" && !node.type.startsWith("eq_")) || isPickupMatchNode(node)) {
    return;
  }

  const isGraphicEqNode = EffectTypeRegistry.resolve(node.type) === EffectGuids.kEqGraphic;
  const canvasSelector = isGraphicEqNode ? ".graphic-eq-curve-canvas" : ".eq-curve-canvas";
  const canvas = nodeParamsPanelElement?.querySelector(canvasSelector) as HTMLCanvasElement | null;
  if (!canvas) {
    return;
  }

  fitCanvasToLayout(canvas);

  if (isGraphicEqNode) {
    const watcher = ensureNodeSpectrumWatcher(canvas, node.id, (spectrum) => {
      drawEqCurve(canvas, graphicEqResponseQuery(node.params ?? {}), spectrum, graphicEqSliderAxis(canvas, node));
    });
    drawEqCurve(canvas, graphicEqResponseQuery(node.params ?? {}), watcher.spectrum, graphicEqSliderAxis(canvas, node));
    return;
  }

  const bandConfigs = buildEqBandConfigsFromParams(node.params ?? {});

  if (paramsPanelInteractions.eq) {
    // Update existing interaction in place
    paramsPanelInteractions.eq.updateBands(bandConfigs);
  } else {
    // Create new interactive curve
    const preset = getActivePresetForRender();
    paramsPanelInteractions.eq = new EqCurveInteraction(
      canvas,
      bandConfigs,
      (bandIndex, freq, gainDb, q) => {
        // Lightweight onChange: update params, send to plugin, and sync knobs live
        const changed = eqBandChangeToParams(bandIndex, freq, gainDb, q);
        for (const [key, value] of Object.entries(changed)) {
          node.params[key] = value;
          sendSignalPathNodeParamUpdate(node.id, key, value);
          // Sync corresponding knob display
          const knob = nodeParamKnobs.get(key);
          if (knob) knob.setValue(value);
        }
      },
      (bandIndex, freq, gainDb, q) => {
        // onCommit: full update including panel rebuild for knob display sync
        const changed = eqBandChangeToParams(bandIndex, freq, gainDb, q);
        for (const [key, value] of Object.entries(changed)) {
          node.params[key] = value;
          sendSignalPathNodeParamUpdate(node.id, key, value);
        }

        if (preset) {
          requestNodeParamsPanel(node, preset);
        }
      },
      (bandIndex) => pickEqBand(node, bandIndex)
    );
    const watcher = ensureNodeSpectrumWatcher(canvas, node.id, (spectrum) => paramsPanelInteractions.eq?.setSpectrum(spectrum));
    paramsPanelInteractions.eq.setSpectrum(watcher.spectrum);
  }
  syncEqBandStrip(node);
}

export function bindGraphicEqControls(node: GraphNode, preset: Preset): void {
  if (EffectTypeRegistry.resolve(node.type) !== EffectGuids.kEqGraphic) {
    return;
  }

  const applyParams = (updates: Record<string, number>, rerender = false): void => {
    Object.entries(updates).forEach(([key, value]) => {
      node.params[key] = value;
      sendSignalPathNodeParamUpdate(node.id, key, value);
    });
    if (rerender) {
      requestNodeParamsPanel(node, preset);
    } else {
      updateEqVisualization(node);
    }
  };

  // Reset flattens the curve: every band gain back to 0 dB. The selected profile's
  // band count, frequencies and Q values are deliberately left alone — this resets
  // the curve the user drew, not the profile they chose.
  const resetButton = nodeParamsPanelElement?.querySelector<HTMLButtonElement>(".graphic-eq-reset-btn");
  resetButton?.addEventListener("click", () => {
    const bandCount = node.params.bandCount ?? GRAPHIC_EQ_FREQUENCIES.length;
    const flatParams: Record<string, number> = {};
    for (let band = 1; band <= bandCount; band++) {
      flatParams[`band${band}Gain`] = 0;
    }
    applyParams(flatParams, true);
  });

  nodeParamsPanelElement?.querySelectorAll<HTMLInputElement>(".graphic-eq-frequency").forEach((input) => {
    const commit = (): void => {
      const key = input.dataset.paramKey;
      const bandMatch = key && /^band(\d+)Freq$/.exec(key);
      if (!key || !bandMatch) return;
      const rawValue = input.value.trim() === "" ? NaN : Number(input.value);
      if (!Number.isFinite(rawValue)) {
        input.value = `${Math.round(node.params[key] ?? GRAPHIC_EQ_FREQUENCIES[Number(bandMatch[1]) - 1])}`;
        return;
      }
      const bandCount = node.params.bandCount ?? 10;
      const value = clampGraphicEqFrequency(node.params, Number(bandMatch[1]), rawValue, bandCount);
      input.value = `${value}`;
      if (node.params[key] !== value) applyParams({ [key]: value });
      nodeParamsPanelElement?.querySelectorAll<HTMLInputElement>(".graphic-eq-frequency").forEach((field) => {
        const match = /^band(\d+)Freq$/.exec(field.dataset.paramKey ?? "");
        if (!match) return;
        const bounds = graphicEqFrequencyBounds(node.params, Number(match[1]), bandCount);
        field.min = `${Math.ceil(bounds.min)}`;
        field.max = `${Math.floor(bounds.max)}`;
      });
    };
    // Keep partial text local: "8" and "80" are not finished attempts to enter "800".
    input.addEventListener("change", commit);
    input.addEventListener("blur", commit);
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        commit();
        input.blur();
      } else if (event.key === "Escape") {
        event.preventDefault();
        const key = input.dataset.paramKey;
        if (key) input.value = `${node.params[key] ?? input.defaultValue}`;
        input.blur();
      }
    });
  });

  nodeParamsPanelElement?.querySelectorAll<HTMLInputElement>(".graphic-eq-gain, .graphic-eq-gain-value-input").forEach((input) => {
    input.addEventListener("input", () => {
      const key = input.dataset.paramKey;
      if (input.value.trim() === "") return;
      const rawValue = Number(input.value);
      if (!key || !Number.isFinite(rawValue)) return;
      const value = Math.max(-18, Math.min(18, rawValue));
      if (value !== rawValue) input.value = value.toFixed(1);
      applyParams({ [key]: value });
      if (input.classList.contains("graphic-eq-gain") || input.classList.contains("graphic-eq-gain-value-input")) {
        const band = input.closest(".graphic-eq-band");
        const gainSlider = band?.querySelector<HTMLInputElement>(".graphic-eq-gain");
        const gainValueInput = band?.querySelector<HTMLInputElement>(".graphic-eq-gain-value-input");
        if (gainSlider) {
          gainSlider.value = `${value}`;
          gainSlider.style.setProperty("--graphic-eq-gain", `${((value + 18) / 36) * 100}%`);
        }
        if (gainValueInput && gainValueInput !== input) gainValueInput.value = value.toFixed(1);
      }
    });
    if (input.classList.contains("graphic-eq-gain-value-input")) {
      input.addEventListener("blur", () => {
        const key = input.dataset.paramKey;
        if (!key) return;
        if (input.value.trim() === "" || !Number.isFinite(Number(input.value))) {
          input.value = (node.params[key] ?? 0).toFixed(1);
        }
      });
    }
  });

  nodeParamsPanelElement?.querySelectorAll<HTMLInputElement>(".graphic-eq-gain").forEach((input) => {
    let lastTouchTapAt = 0;
    let touchStart: { pointerId: number; x: number; y: number } | undefined;
    const resetGain = (): void => {
      input.value = "0";
      input.style.setProperty("--graphic-eq-gain", "50%");
      const gainValueInput = input.closest(".graphic-eq-band")?.querySelector<HTMLInputElement>(".graphic-eq-gain-value-input");
      if (gainValueInput) gainValueInput.value = "0.0";
      const key = input.dataset.paramKey;
      if (key) applyParams({ [key]: 0 });
    };

    input.addEventListener("dblclick", resetGain);
    input.addEventListener("pointerdown", (event) => {
      if (event.pointerType === "touch") {
        touchStart = { pointerId: event.pointerId, x: event.clientX, y: event.clientY };
      }
    });
    input.addEventListener("pointerup", (event) => {
      const startedAsTap = event.pointerType === "touch"
        && touchStart?.pointerId === event.pointerId
        && Math.hypot(event.clientX - touchStart.x, event.clientY - touchStart.y) <= 8;
      touchStart = undefined;
      if (!startedAsTap) return;
      const now = performance.now();
      if (now - lastTouchTapAt <= 350) {
        lastTouchTapAt = 0;
        resetGain();
        return;
      }
      lastTouchTapAt = now;
    });
  });
}
