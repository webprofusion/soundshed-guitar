/** The line at the bottom of the designer: what is selected, where it is, and the keys that act on it. */

import { tr } from "../i18n.js";
import type { EffectLayout } from "../layoutTypes.js";
import { elementName, elementPosition, type ElementNames } from "./elements.js";
import type { Size } from "./geometry.js";
import type { SelectedElement } from "./types.js";

export interface StatusLineState {
  layout: EffectLayout;
  selected: SelectedElement;
  names: ElementNames;
  /** The size the selected element is drawn at. */
  size: Size;
  previewing: boolean;
  /** In preview: whether the effect is in the active chain. */
  isLive: boolean;
  /** Leaves the keys out, for a small window. */
  short: boolean;
}

export function statusText(state: StatusLineState): string {
  if (state.previewing) return state.isLive ? tr("layouts.previewTheControlsPlayTheEffect") : tr("app.addThisEffectToThe");
  const { layout, selected } = state;
  if (!selected) {
    const { width, height } = layout.dimensions;
    const size = tr("layouts.layoutSizeIs", { width, height });
    return state.short ? size : tr("layouts.rightClickToAddDrag", { size });
  }
  const { name, kind } = elementName(layout, selected, state.names);
  const at = elementPosition(layout, selected);
  const parts = [`${kind}: ${name}`];
  if (at) parts.push(`x ${Math.round(at.x)}  y ${Math.round(at.y)}`);
  if (at && selected.type !== "label") parts.push(`${Math.round(state.size.width)}×${Math.round(state.size.height)}`);
  const text = parts.join("  ·  ");
  if (state.short || !at) return text;
  const act = selected.type === "control" ? tr("layouts.deleteReturnsItToAdd")
    : selected.type === "defaultControls" ? "" : tr("layouts.ctrlDDuplicates");
  return text + tr("layouts.arrowsNudgeShiftAGrid") + act;
}
