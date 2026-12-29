/**
 * The rows the properties panels are made of: a name with a number, a tick, a list or a slider
 * beside it, and what applies each one. A field is found by its id, and `data-field` names two
 * inputs that set the same property as one, for undo.
 */

import { tr } from "../i18n.js";
import { escapeHtml } from "../utils.js";
import { keepInside, type Point } from "./geometry.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";

export function input(id: string): HTMLInputElement | null {
  return document.getElementById(id) as HTMLInputElement | null;
}

export function select(id: string): HTMLSelectElement | null {
  return document.getElementById(id) as HTMLSelectElement | null;
}

/** A titled group that folds. */
export function group(title: string, rows: string): string {
  return `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${escapeHtml(title)}</div>${rows}
      </div>`;
}

/** A name, and `content` (markup) beside it. */
export function row(label: string, content: string): string {
  return `
        <div class="layout-property-row">
          <span class="layout-property-label">${escapeHtml(label)}</span>
          <div class="layout-property-input">${content}</div>
        </div>`;
}

export interface NumberField {
  id: string;
  label: string;
  /** Undefined leaves the field empty, showing `placeholder`. */
  value: number | undefined;
  min?: number;
  max?: number;
  step?: number;
  placeholder?: string;
  title?: string;
}

function numberInput(field: NumberField): string {
  const limits = (field.min === undefined ? "" : ` min="${field.min}"`) + (field.max === undefined ? "" : ` max="${field.max}"`);
  const value = field.value === undefined || !Number.isFinite(field.value) ? "" : Math.round(field.value * 1000) / 1000;
  return `<input type="number" id="${escapeHtml(field.id)}"${limits} step="${field.step ?? 1}" value="${value}"`
    + `${field.placeholder === undefined ? "" : ` placeholder="${escapeHtml(field.placeholder)}"`} title="${escapeHtml(field.title ?? "")}" aria-label="${escapeHtml(field.label)}">`;
}

export function numberRow(field: NumberField): string {
  return row(field.label, numberInput(field));
}

/** Two short numbers side by side, each after its letter: X and Y, W and H. */
export function pairRow(label: string, first: NumberField, second: NumberField): string {
  return row(label, `<div class="layout-position-inputs">${[first, second]
    .map((field) => `<label>${escapeHtml(field.label)} ${numberInput(field)}</label>`).join("")}</div>`);
}

export function checkRow(id: string, label: string, checked: boolean, title = ""): string {
  return row(label, `<input type="checkbox" id="${escapeHtml(id)}" ${checked ? "checked" : ""} title="${escapeHtml(title)}" aria-label="${escapeHtml(label)}">`);
}

export function selectRow(id: string, label: string, options: ReadonlyArray<readonly [value: string, label: string]>, selected: string, title = ""): string {
  return row(label, `<select id="${escapeHtml(id)}" title="${escapeHtml(title)}" aria-label="${escapeHtml(label)}">${options
    .map(([value, text]) => `<option value="${escapeHtml(value)}" ${value === selected ? "selected" : ""}>${escapeHtml(text)}</option>`).join("")}</select>`);
}

/** A slider with its number beside it, in percent. `value` is the fraction the layout holds. */
export function percentRow(id: string, label: string, value: number, min: number, max: number): string {
  const percent = Math.round(value * 100);
  const name = escapeHtml(id);
  return row(label, `<input type="range" id="${name}" data-field="${name}" min="${min}" max="${max}" value="${percent}" aria-label="${escapeHtml(label)}">`
    + `<input type="number" class="layout-percent-number" id="${name}-number" data-field="${name}" min="${min}" max="${max}" step="1" value="${percent}" aria-label="${escapeHtml(label)}">`
    + `<span aria-hidden="true">%</span>`);
}

export function removeButton(id: string, label: string): string {
  return `
      <div class="layout-property-group">
        <button type="button" class="btn btn-secondary btn-sm btn-block layout-danger-btn" id="${escapeHtml(id)}">${escapeHtml(label)}</button>
      </div>`;
}

/** A field's own number held to its own range, or undefined when it is empty or not a number. */
export function readNumber(field: HTMLInputElement): number | undefined {
  const value = parseFloat(field.value);
  if (field.value.trim() === "" || !Number.isFinite(value)) return undefined;
  const min = field.min === "" ? -Infinity : Number(field.min);
  const max = field.max === "" ? Infinity : Number(field.max);
  return Math.max(min, Math.min(max, value));
}

/** Shows a value in a field, as one that has been applied. */
export function showValue(field: HTMLInputElement, value: string): void {
  field.value = value;
  field.defaultValue = value;
}

/** A number that can be left out: emptying the field hands `apply` undefined. */
export function bindOptionalNumber(id: string, apply: (value: number | undefined) => void): void {
  const field = input(id);
  field?.addEventListener("change", () => {
    const value = readNumber(field);
    showValue(field, value === undefined ? "" : String(value));
    apply(value);
  });
}

/** A number that is always there: an emptied field goes back to what it showed. */
export function bindNumber(id: string, apply: (value: number) => void): void {
  const field = input(id);
  field?.addEventListener("change", () => {
    const value = readNumber(field);
    if (value === undefined) {
      field.value = field.defaultValue;
      return;
    }
    showValue(field, String(value));
    apply(value);
  });
}

export function bindCheck(id: string, apply: (checked: boolean) => void): void {
  const field = input(id);
  field?.addEventListener("change", () => apply(field.checked));
}

export function bindSelect(id: string, apply: (value: string) => void): void {
  const field = select(id);
  field?.addEventListener("change", () => apply(field.value));
}

/** Both halves of a percentRow, each following the other. `apply` gets the fraction. */
export function bindPercent(id: string, apply: (fraction: number) => void): void {
  const slider = input(id);
  const number = input(`${id}-number`);
  slider?.addEventListener("input", () => {
    if (number) showValue(number, slider.value);
    apply(Number(slider.value) / 100);
  });
  bindNumber(`${id}-number`, (value) => {
    if (slider) slider.value = String(value);
    apply(value / 100);
  });
}

export function positionRow(prefix: string, position: Point): string {
  return pairRow(tr("common.position"),
    { id: `${prefix}-x`, label: "X", value: position.x },
    { id: `${prefix}-y`, label: "Y", value: position.y });
}

/** A typed position is used as typed, as long as the element stays on the layout. */
export function bindPosition(host: LayoutPropertiesHost, prefix: string, position: Point): void {
  for (const [axis, side] of [["x", "width"], ["y", "height"]] as const) {
    const id = `${prefix}-${axis}`;
    bindNumber(id, (value) => {
      const layout = host.getLayout();
      if (!layout) return;
      position[axis] = keepInside(value, host.getDrawnSize()[side], layout.dimensions[side], position[axis]);
      showValue(input(id)!, String(position[axis]));
      host.changed();
    });
  }
}
