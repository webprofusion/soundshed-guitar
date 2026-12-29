/**
 * The one way a colour is chosen in the designer: a swatch, its hex code, and a button that hands
 * the colour back to the layout or the theme where that means something. The swatch opens a
 * picker with hue, saturation and lightness and a row of ready-made colours, and the layout
 * follows while it is used. The whole choice is one undo step.
 */

import { tr, trHtml } from "../i18n.js";
import { closePopupMenu, openPopupPanel } from "../popupMenu.js";
import { escapeHtml } from "../utils.js";
import { input, row, showValue } from "./fields.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";

/** The ready-made colours, the same in every UI. */
export const READY_MADE_COLOURS = [
  "#ffffff", "#d8d8d8", "#8a8a8a", "#3a3a3a", "#000000", "#1a1a2e", "#2b3a55",
  "#c0392b", "#e67e22", "#f1c40f", "#27ae60", "#16a085", "#2980b9", "#8e44ad",
] as const;

interface Hsl {
  h: number;
  s: number;
  l: number;
}

/** What was typed as "#rrggbb", or null when it is no hex code. Three digits and no # will do. */
export function parseHexColour(text: string): string | null {
  const digits = text.trim().replace(/^#/, "").toLowerCase();
  if (/^[0-9a-f]{6}$/.test(digits)) return `#${digits}`;
  if (/^[0-9a-f]{3}$/.test(digits)) return `#${[...digits].map((digit) => digit + digit).join("")}`;
  return null;
}

/** A "#rrggbb" colour as hue (0-360), saturation and lightness (0-100). */
export function hexToHsl(hex: string): Hsl {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const range = max - min;
  if (range === 0) return { h: 0, s: 0, l: Math.round(l * 100) };
  const s = range / (1 - Math.abs(2 * l - 1));
  const sector = max === r ? ((g - b) / range + 6) % 6 : max === g ? (b - r) / range + 2 : (r - g) / range + 4;
  return { h: Math.round(sector * 60) % 360, s: Math.round(s * 100), l: Math.round(l * 100) };
}

export function hslToHex({ h, s, l }: Hsl): string {
  const light = l / 100;
  const reach = (s / 100) * Math.min(light, 1 - light);
  const channel = (n: number) => {
    const k = (n + h / 30) % 12;
    const value = light - reach * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(value * 255).toString(16).padStart(2, "0");
  };
  return `#${channel(0)}${channel(8)}${channel(4)}`;
}

export interface ColourField {
  id: string;
  label: string;
  /** The colour drawn, its own or the one it falls back on, as "#rrggbb". */
  value: string;
  title?: string;
  /** Handing the colour back: the button's word and tooltip, and whether there is one to hand back. */
  reset?: { label: string; title: string; shown: boolean };
}

export function colourRow(field: ColourField): string {
  const id = escapeHtml(field.id);
  return row(field.label, `<button type="button" class="layout-colour-swatch" id="${id}-swatch" style="background-color: ${escapeHtml(field.value)};" title="${trHtml("layouts.pickAColour")}" aria-label="${escapeHtml(field.label)}: ${trHtml("layouts.pickAColour")}" aria-haspopup="dialog"></button>`
    + `<input type="text" class="layout-colour-hex" id="${id}" value="${escapeHtml(field.value)}" maxlength="7" spellcheck="false" autocomplete="off" title="${escapeHtml(field.title ?? "")}" aria-label="${escapeHtml(field.label)}">`
    + (field.reset ? `<button type="button" class="btn btn-secondary btn-sm" id="${id}-reset" title="${escapeHtml(field.reset.title)}" ${field.reset.shown ? "" : "hidden"}>${escapeHtml(field.reset.label)}</button>` : ""));
}

const SLIDERS = [
  { key: "h", label: tr("layouts.hue"), max: 360 },
  { key: "s", label: tr("layouts.saturation"), max: 100 },
  { key: "l", label: tr("layouts.lightness"), max: 100 },
] as const;

function pickerHtml(value: string): string {
  const hsl = hexToHsl(value);
  return SLIDERS.map(({ key, label, max }) => `
      <label class="layout-colour-slider is-${key}"><span>${escapeHtml(label)}</span><input type="range" min="0" max="${max}" value="${hsl[key]}" data-hsl="${key}"></label>`).join("")
    + `<div class="layout-colour-ready" role="group" aria-label="${trHtml("layouts.readyMadeColours")}">${READY_MADE_COLOURS
      .map((colour) => `<button type="button" class="layout-colour-swatch" data-colour="${colour}" style="background-color: ${colour};" title="${colour}" aria-label="${colour}"></button>`).join("")}</div>`;
}

/** The slider tracks show what each would give from here. */
function paintTracks(panel: HTMLElement, hsl: Hsl): void {
  panel.style.setProperty("--colour-now", hslToHex(hsl));
  panel.style.setProperty("--colour-grey", hslToHex({ ...hsl, s: 0 }));
  panel.style.setProperty("--colour-full", hslToHex({ ...hsl, s: 100 }));
  panel.style.setProperty("--colour-mid", hslToHex({ ...hsl, l: 50 }));
}

function openPicker(host: LayoutPropertiesHost, swatch: HTMLElement, label: string, start: string, use: (colour: string) => void): void {
  host.holdStep();
  void openPopupPanel({
    anchor: swatch,
    label,
    className: "layout-colour-popup",
    build: (panel) => {
      panel.innerHTML = pickerHtml(start);
      const sliders = Array.from(panel.querySelectorAll<HTMLInputElement>("[data-hsl]"));
      let hsl = hexToHsl(start);
      paintTracks(panel, hsl);
      sliders.forEach((slider) => slider.addEventListener("input", () => {
        // The other two are kept as they were set: worked out again from the colour, black would lose its hue.
        hsl = { ...hsl, [slider.dataset.hsl as keyof Hsl]: Number(slider.value) };
        paintTracks(panel, hsl);
        use(hslToHex(hsl));
      }));
      panel.addEventListener("click", (event) => {
        const colour = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-colour]")?.dataset.colour : undefined;
        if (!colour) return;
        hsl = hexToHsl(colour);
        sliders.forEach((slider) => { slider.value = String(hsl[slider.dataset.hsl as keyof Hsl]); });
        paintTracks(panel, hsl);
        use(colour);
      });
    },
  }).then(() => host.releaseStep());
}

/**
 * Wires a colourRow. `apply` gets each colour as it is chosen; `reset` hands it back and answers
 * with the colour it falls back on.
 */
export function bindColour(host: LayoutPropertiesHost, id: string, apply: (colour: string) => void, reset?: () => string): void {
  const field = input(id);
  const swatch = document.getElementById(`${id}-swatch`);
  const resetButton = document.getElementById(`${id}-reset`);
  if (!field) return;
  const show = (colour: string) => {
    showValue(field, colour);
    if (swatch) swatch.style.backgroundColor = colour;
  };
  field.addEventListener("change", () => {
    const colour = parseHexColour(field.value);
    if (!colour) {
      field.value = field.defaultValue;
      return;
    }
    show(colour);
    if (resetButton) resetButton.hidden = false;
    apply(colour);
    host.changed();
  });
  swatch?.addEventListener("click", () => openPicker(host, swatch, field.getAttribute("aria-label") ?? "", field.value, (colour) => {
    field.value = colour;
    // Through the field's own change, so a picked colour and a typed one are applied alike.
    field.dispatchEvent(new Event("change", { bubbles: true }));
  }));
  resetButton?.addEventListener("click", () => {
    closePopupMenu();
    if (!reset) return;
    show(reset());
    resetButton.hidden = true;
    host.changed();
  });
}
