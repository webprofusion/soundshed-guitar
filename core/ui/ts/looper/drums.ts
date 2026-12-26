/**
 * The drums row at the head of the looper's layers panel: the metronome, as the loop's drums. It
 * starts and stops them, and sets their level, their pan and (through the metronome's own panel)
 * their kit. The metronome is the state; nothing here is the looper's own, so the row is always
 * there, with or without layers.
 */

import { getPlaySvg, getStopSvg } from "../iconAssets.js";
import { tr, trHtml } from "../i18n.js";
import { uiState } from "../state.js";
import { escapeHtml } from "../utils.js";

/** The metronome's own range (MetronomeService). */
const DRUMS_LEVEL = { min: -60, max: 12, initial: -12 } as const;

export function drumsLevelDefault(): number {
  return DRUMS_LEVEL.initial;
}

export function formatDrumsLevel(volumeDb: number): string {
  return `${Math.round(volumeDb)} dB`;
}

export function formatDrumsPan(pan: number): string {
  const pct = Math.round(pan * 100);

  if (Math.abs(pct) <= 1) {
    return "C";
  }

  return pct < 0 ? `L${Math.abs(pct)}` : `R${pct}`;
}

/** The metronome, or how it starts, before the engine has said. */
function drums(): { enabled: boolean; volumeDb: number; pan: number } {
  const { enabled = false, volumeDb = DRUMS_LEVEL.initial, pan = 0 } = uiState.metronome ?? {};
  return { enabled, volumeDb, pan };
}

export function drumsPlaying(): boolean {
  return drums().enabled;
}

function kitLabel(): string {
  const { clickType, clickTypes } = uiState.metronome ?? {};
  return clickTypes?.find((kit) => kit.id === clickType)?.label ?? tr("common.metronome");
}

/** What a change of redraws the row, as opposed to its sliders. */
export function drumsShape(): unknown[] {
  return [drums().enabled, kitLabel()];
}

export function renderLooperDrums(): string {
  const { enabled, volumeDb, pan } = drums();
  const toggleTip = trHtml(enabled ? "looper.stopTheDrums" : "looper.startTheDrums");
  const level = `<input type="range" min="${DRUMS_LEVEL.min}" max="${DRUMS_LEVEL.max}" step="1" value="${volumeDb}" data-looper-drums-level aria-label="${trHtml("common.level")}" title="${trHtml("looper.doubleClickToResetToDb", { value: DRUMS_LEVEL.initial })}" />`;
  const panInput = `<input type="range" min="-1" max="1" step="0.01" value="${pan}" data-looper-drums-pan aria-label="${trHtml("common.pan")}" title="${trHtml("looper.doubleClickToCenter")}" />`;
  return `
    <div class="looper-layer-row looper-drums-row">
      <button type="button" class="looper-drums-toggle${enabled ? " is-on" : ""}" data-looper-drums-toggle aria-pressed="${enabled}" title="${toggleTip}" aria-label="${toggleTip}">${enabled ? getStopSvg() : getPlaySvg()}</button>
      <span class="looper-drums-title">${trHtml("looper.drums")}</span>
      <button type="button" class="looper-tone-chip" data-looper-tempo title="${trHtml("looper.drumsSound")}">${escapeHtml(kitLabel())}</button>
      <label class="looper-layer-slider">${trHtml("looper.level", { level })}<span class="looper-layer-val" data-looper-drums-level-val>${formatDrumsLevel(volumeDb)}</span></label>
      <label class="looper-layer-slider">${trHtml("looper.pan", { pan: panInput })}<span class="looper-layer-val" data-looper-drums-pan-val>${formatDrumsPan(pan)}</span></label>
    </div>`;
}

/** The metronome's level and pan into the row's sliders, except one being dragged or focused. */
export function updateLooperDrums(root: HTMLElement): void {
  const { volumeDb, pan } = drums();

  for (const [name, value, text] of [
    ["level", volumeDb, formatDrumsLevel(volumeDb)],
    ["pan", pan, formatDrumsPan(pan)],
  ] as const) {
    const input = root.querySelector<HTMLInputElement>(`[data-looper-drums-${name}]`);
    const shown = root.querySelector<HTMLElement>(`[data-looper-drums-${name}-val]`);

    if (input && shown && document.activeElement !== input && !input.matches(":active")) {
      input.value = String(value);
      shown.textContent = text;
    }
  }
}
