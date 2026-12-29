/**
 * A resource selector's width on the layout: the room its background art leaves for the
 * resource's name. Unset, the selector is as wide as the name, up to the layout's right edge; set,
 * it takes that width in the layout's own pixels and a longer name ends in an ellipsis. Set in
 * the sidebar or by dragging the selected selector's right edge.
 */

import type { EffectLayout, LayoutControl } from "../layoutTypes.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";
import { bindOptionalNumber, input, numberRow, showValue } from "./fields.js";
import { tr } from "../i18n.js";

/** The narrowest a selector can be when its buttons cannot be measured. */
export const MIN_RESOURCE_WIDTH = 120;

/** Room kept for the name: a few letters and the caret (the label's min-width, custom-layouts.css). */
const NAME_MIN_WIDTH = 64;

/**
 * The narrowest the drawn selector can be and still show its buttons and a few letters of the
 * name: its buttons (Browse, the arrows, Clear, whichever it has), the gaps between them, and
 * the name's minimum.
 */
export function measuredMinWidth(placeholder: Element | null): number {
  const row = placeholder?.querySelector<HTMLElement>(".resource-controls");
  if (!row) return MIN_RESOURCE_WIDTH;
  const items = Array.from(row.children).filter((el): el is HTMLElement => el instanceof HTMLElement && el.offsetWidth > 0);
  const buttons = items.filter((el) => !el.classList.contains("resource-picker-label"));
  const gap = parseFloat(getComputedStyle(row).columnGap) || 0;
  const width = buttons.reduce((sum, el) => sum + el.offsetWidth, 0) + gap * buttons.length + NAME_MIN_WIDTH;
  return Math.max(MIN_RESOURCE_WIDTH, Math.ceil(width));
}

/** `width` held between `min` and the room left before the layout's right edge. */
export function clampControlWidth(layout: EffectLayout, control: LayoutControl, width: number, min = MIN_RESOURCE_WIDTH): number {
  const room = Math.max(min, Math.round(layout.dimensions.width - control.position.x));
  return Math.max(min, Math.min(room, Math.round(width)));
}

/** Sets the control's width, or with null leaves it to the name; a stored height is kept. */
export function setControlWidth(control: LayoutControl, width: number | null): void {
  if (width === null) {
    delete control.size;
    return;
  }
  control.size = { width, height: control.size?.height ?? 0 };
}

/** The drag handle on a selected selector's right edge. */
export function appendWidthHandle(placeholder: HTMLElement): void {
  const handle = document.createElement("div");
  handle.className = "layout-resize-handle layout-width-handle";
  handle.dataset.controlHandle = "width";
  handle.title = tr("layouts.dragToSetTheWidth");
  placeholder.appendChild(handle);
}

/** Shows a width mid-drag on the drawn control, as the renderer draws a set width. */
export function previewControlWidth(placeholder: HTMLElement, width: number): void {
  const drawn = placeholder.querySelector<HTMLElement>(".custom-layout-control");
  if (!drawn) return;
  drawn.style.width = `${width}px`;
  drawn.classList.add("has-width");
}

export function renderWidthRow(control: LayoutControl): string {
  return numberRow({
    id: "prop-control-width",
    label: tr("layouts.width"),
    value: control.size ? Math.round(control.size.width) : undefined,
    min: MIN_RESOURCE_WIDTH,
    placeholder: tr("layouts.fitName"),
    title: tr("layouts.theRoomTheBackgroundLeaves"),
  });
}

export function bindWidthRow(host: LayoutPropertiesHost, control: LayoutControl): void {
  bindOptionalNumber("prop-control-width", (value) => {
    const layout = host.getLayout();
    if (!layout) return;
    setControlWidth(control, value === undefined ? null : clampControlWidth(layout, control, value));
    showValue(input("prop-control-width")!, control.size ? String(control.size.width) : "");
    host.changed();
  });
}
