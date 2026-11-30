/**
 * The looper's layers panel: one row per layer, newest first, with its name, the preset it was
 * played through, its level and balance, mute, solo and remove. The sliders are left alone while
 * they are being dragged: the engine's echo of a change only moves a slider nobody is holding.
 */

import { escapeHtml } from "../utils.js";
import type { LooperLayer } from "./state.js";

function layerHue(order: number): number {
  return (order * 67) % 360;
}

export function formatLayerLevel(level: number): string {
  return `${Math.round(level * 100)}%`;
}

export function formatLayerBalance(balance: number): string {
  const pct = Math.round(balance * 100);

  if (Math.abs(pct) <= 1) {
    return "C";
  }

  return pct < 0 ? `L${Math.abs(pct)}` : `R${pct}`;
}

function renderRow(layer: LooperLayer): string {
  const id = escapeHtml(layer.id);
  const tone = layer.retoneProgress !== undefined
    ? `Re-amping ${Math.round(layer.retoneProgress * 100)}%`
    : layer.presetName ? escapeHtml(layer.presetName) : "—";
  const toneTitle = layer.wetSource === "reamp"
    ? "Re-amped through this preset. Click to re-amp with the current rig."
    : "Played through this preset. Click to re-amp with the current rig.";
  const revert = layer.canRevert
    ? `<button type="button" class="looper-layer-revert" data-looper-layer-revert title="Back to the recorded tone" aria-label="Back to the recorded tone">↺</button>`
    : "";
  const changed = layer.toneChanged
    ? `<span class="looper-tone-changed" title="The preset or scene changed during this take">•</span>`
    : "";
  const recording = layer.recording ? `<span class="looper-layer-rec">Recording</span>` : "";
  const level = `<input type="range" min="0" max="2" step="0.01" value="${layer.level}" data-looper-layer-level aria-label="Level" title="Double-click to reset to 100%" />`;
  const balance = `<input type="range" min="-1" max="1" step="0.01" value="${layer.balance}" data-looper-layer-balance aria-label="Balance" title="Double-click to center" />`;
  const mute = `<button type="button" class="looper-layer-flag${layer.muted ? " is-on" : ""}" data-looper-layer-mute aria-pressed="${layer.muted}" title="Mute" aria-label="Mute layer">M</button>`;
  const solo = `<button type="button" class="looper-layer-flag${layer.solo ? " is-on" : ""}" data-looper-layer-solo aria-pressed="${layer.solo}" title="Solo" aria-label="Solo layer">S</button>`;
  const remove = `<button type="button" class="looper-layer-remove" data-looper-layer-remove title="Remove layer" aria-label="Remove layer">×</button>`;
  const exportButtons = layer.recording
    ? ""
    : `<button type="button" class="looper-layer-export" data-looper-layer-export="riff" title="Send this layer's DI to the riff library as a take">Riff</button><button type="button" class="looper-layer-export" data-looper-layer-export="wetWav" title="Save this layer's sound as a WAV file">WAV</button>`;
  const title = `<input type="text" class="looper-layer-title" value="${escapeHtml(layer.title)}" maxlength="80" data-looper-layer-title aria-label="Layer name" />`;
  const retoneCue = layer.retoneProgress !== undefined || layer.recording ? "" : `<span class="looper-tone-cue" aria-hidden="true">↻</span>`;
  return `
    <div class="looper-layer-row" data-layer-id="${id}" style="--looper-layer-hue: ${layerHue(layer.order)}">
      <span class="looper-layer-swatch" aria-hidden="true"></span>
      ${title}
      <button type="button" class="looper-tone-chip${layer.wetSource === "reamp" ? " is-reamped" : ""}" data-looper-layer-retone title="${escapeHtml(toneTitle)}"${layer.recording || layer.retoneProgress !== undefined ? " disabled" : ""}>${tone}${changed}${retoneCue}</button>${revert}
      ${recording}
      <label class="looper-layer-slider">Level ${level}<span class="looper-layer-val" data-looper-layer-level-val>${formatLayerLevel(layer.level)}</span></label>
      <label class="looper-layer-slider">Balance ${balance}<span class="looper-layer-val" data-looper-layer-balance-val>${formatLayerBalance(layer.balance)}</span></label>
      ${mute}${solo}${exportButtons}${remove}
    </div>`;
}

export function renderLooperLayers(layers: readonly LooperLayer[]): string {
  if (layers.length === 0) {
    return `<p class="looper-layers-empty">No layers yet. Press Rec and play.</p>`;
  }

  const busy = layers.some((l) => l.recording || l.retoneProgress !== undefined);
  const all = `<div class="looper-layers-head"><button type="button" class="looper-retone-all" data-looper-retone-all${busy ? " disabled" : ""}>Re-amp all with the current rig</button></div>`;
  return all + layers.map(renderRow).join("");
}

/** The engine's level and balance into each row's sliders, except one being dragged or focused. */
export function updateLooperLayerControls(root: HTMLElement, layers: readonly LooperLayer[]): void {
  const rows = new Map<string, HTMLElement>();

  for (const row of Array.from(root.querySelectorAll<HTMLElement>(".looper-layer-row"))) {
    rows.set(row.dataset.layerId ?? "", row);
  }

  for (const layer of layers) {
    const row = rows.get(layer.id);

    if (!row) {
      continue;
    }

    const levelInput = row.querySelector<HTMLInputElement>("[data-looper-layer-level]");

    if (levelInput && document.activeElement !== levelInput && !levelInput.matches(":active")) {
      levelInput.value = String(layer.level);
      const val = row.querySelector<HTMLElement>("[data-looper-layer-level-val]");

      if (val) {
        val.textContent = formatLayerLevel(layer.level);
      }
    }

    const balanceInput = row.querySelector<HTMLInputElement>("[data-looper-layer-balance]");

    if (balanceInput && document.activeElement !== balanceInput && !balanceInput.matches(":active")) {
      balanceInput.value = String(layer.balance);
      const val = row.querySelector<HTMLElement>("[data-looper-layer-balance-val]");

      if (val) {
        val.textContent = formatLayerBalance(layer.balance);
      }
    }
  }
}
