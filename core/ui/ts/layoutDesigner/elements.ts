/**
 * What can be done to the things on a layout, whatever kind they are: find, name, place, remove,
 * restack, copy and paste. Works on the layout alone, so every route to an action (menu, key,
 * button, layers list) does the same.
 */

import { tr } from "../i18n.js";
import { generateLabelId, generateOverlayId, layoutGridSize } from "../layoutTypes.js";
import type { EffectLayout, LayoutBackground, LayoutControl, LayoutRectangleOverlay, LayoutTextLabel } from "../layoutTypes.js";
import type { ParameterDef } from "../presetV2.js";
import type { Point } from "./geometry.js";
import type { LayoutResourceCandidate, SelectedElement } from "./types.js";

export type LayoutElement = NonNullable<SelectedElement>;

const RESOURCE_KEY_PREFIX = "__resource__:";

/** Whether a control picks a model or an IR rather than setting a parameter. */
export function isResourceControl(control: LayoutControl): boolean {
  return control.bindingType === "resource" || control.paramKey.startsWith(RESOURCE_KEY_PREFIX);
}

/** A name for the element that stays the same while it is on the layout. */
export function elementKey(element: SelectedElement): string {
  if (!element) return "layout";
  switch (element.type) {
    case "control": return `control:${element.paramKey}`;
    case "background": return `background:${element.layerIndex}`;
    case "defaultControls": return "defaultControls";
    default: return `${element.type}:${element.id}`;
  }
}

export function sameElement(a: SelectedElement, b: SelectedElement): boolean {
  return elementKey(a) === elementKey(b);
}

export function findControl(layout: EffectLayout, element: SelectedElement): LayoutControl | undefined {
  return element?.type === "control" ? layout.controls.find((control) => control.paramKey === element.paramKey) : undefined;
}

export function findLabel(layout: EffectLayout, element: SelectedElement): LayoutTextLabel | undefined {
  return element?.type === "label" ? layout.textLabels.find((label) => label.id === element.id) : undefined;
}

export function findOverlay(layout: EffectLayout, element: SelectedElement): LayoutRectangleOverlay | undefined {
  return element?.type === "overlay" ? layout.overlays?.find((overlay) => overlay.id === element.id) : undefined;
}

export function findBackground(layout: EffectLayout, element: SelectedElement): LayoutBackground | undefined {
  return element?.type === "background" ? layout.backgrounds.find((bg) => bg.layerIndex === element.layerIndex) : undefined;
}

export function elementExists(layout: EffectLayout, element: SelectedElement): boolean {
  if (!element) return true;
  if (element.type === "defaultControls") return layout.useDefaultControls === true;
  if (element.type === "control" && layout.useDefaultControls) return false;
  return Boolean(findControl(layout, element) ?? findLabel(layout, element) ?? findOverlay(layout, element) ?? findBackground(layout, element));
}

/** Where the element sits, or null for one that has no place of its own (a background, the layout). */
export function elementPosition(layout: EffectLayout, element: SelectedElement): Point | null {
  if (element?.type === "defaultControls") {
    return { x: layout.defaultControlsOffset?.x ?? 0, y: layout.defaultControlsOffset?.y ?? 0 };
  }
  const placed = findControl(layout, element) ?? findLabel(layout, element) ?? findOverlay(layout, element);
  return placed ? { x: placed.position.x, y: placed.position.y } : null;
}

export function setElementPosition(layout: EffectLayout, element: SelectedElement, point: Point): void {
  if (element?.type === "defaultControls") {
    // A drag that got nowhere leaves the design as it was.
    if (layout.defaultControlsOffset || point.x !== 0 || point.y !== 0) layout.defaultControlsOffset = { x: point.x, y: point.y };
    return;
  }
  const placed = findControl(layout, element) ?? findLabel(layout, element) ?? findOverlay(layout, element);
  if (placed) placed.position = { x: point.x, y: point.y };
}

/** Takes the element off the layout. False for one that cannot be taken off. */
export function removeElement(layout: EffectLayout, element: SelectedElement): boolean {
  if (!element || element.type === "defaultControls" || !elementExists(layout, element)) return false;
  switch (element.type) {
    case "control":
      layout.controls = layout.controls.filter((control) => control.paramKey !== element.paramKey);
      break;
    case "label":
      layout.textLabels = layout.textLabels.filter((label) => label.id !== element.id);
      break;
    case "overlay":
      layout.overlays = (layout.overlays ?? []).filter((overlay) => overlay.id !== element.id);
      break;
    case "background":
      layout.backgrounds = layout.backgrounds.filter((bg) => bg.layerIndex !== element.layerIndex);
      break;
  }
  return true;
}

/** The element's own list, back to front, and where it is in it. */
function stackOf(layout: EffectLayout, element: SelectedElement): { list: unknown[]; index: number } | null {
  switch (element?.type) {
    case "control": return { list: layout.controls, index: layout.controls.findIndex((control) => control.paramKey === element.paramKey) };
    case "label": return { list: layout.textLabels, index: layout.textLabels.findIndex((label) => label.id === element.id) };
    case "overlay": return { list: layout.overlays ?? [], index: (layout.overlays ?? []).findIndex((overlay) => overlay.id === element.id) };
    default: return null;
  }
}

/** Whether the element has one of its own kind in front of it (or behind it). */
export function canRestack(layout: EffectLayout, element: SelectedElement, forward: boolean): boolean {
  if (element?.type === "background") {
    return layout.backgrounds.some((bg) => (forward ? bg.layerIndex > element.layerIndex : bg.layerIndex < element.layerIndex));
  }
  const stack = stackOf(layout, element);
  if (!stack || stack.index < 0) return false;
  return forward ? stack.index < stack.list.length - 1 : stack.index > 0;
}

/** Moves the element one place among its own kind. Answers with the element as it is named afterwards. */
export function restackElement(layout: EffectLayout, element: SelectedElement, forward: boolean): SelectedElement {
  if (!canRestack(layout, element, forward)) return element;
  if (element?.type === "background") {
    const moved = findBackground(layout, element)!;
    const other = layout.backgrounds.find((bg) => bg !== moved)!;
    [moved.layerIndex, other.layerIndex] = [other.layerIndex, moved.layerIndex];
    return { type: "background", layerIndex: moved.layerIndex };
  }
  const { list, index } = stackOf(layout, element)!;
  const to = index + (forward ? 1 : -1);
  [list[index], list[to]] = [list[to], list[index]];
  return element;
}

export type CopiedElement =
  | { type: "control"; item: LayoutControl }
  | { type: "label"; item: LayoutTextLabel }
  | { type: "overlay"; item: LayoutRectangleOverlay };

/** A copy of the element to paste later, or null for one that cannot be copied. */
export function copyElement(layout: EffectLayout, element: SelectedElement): CopiedElement | null {
  const control = findControl(layout, element);
  if (control) return { type: "control", item: structuredClone(control) };
  const label = findLabel(layout, element);
  if (label) return { type: "label", item: structuredClone(label) };
  const overlay = findOverlay(layout, element);
  if (overlay) return { type: "overlay", item: structuredClone(overlay) };
  return null;
}

/** Puts a copy on the layout at its own place moved by `offset`. Null when its control is already there. */
export function pasteElement(layout: EffectLayout, copied: CopiedElement, offset: number): LayoutElement | null {
  const position = { x: copied.item.position.x + offset, y: copied.item.position.y + offset };
  if (copied.type === "control") {
    if (layout.controls.some((control) => control.paramKey === copied.item.paramKey)) return null;
    layout.controls.push({ ...structuredClone(copied.item), position });
    return { type: "control", paramKey: copied.item.paramKey };
  }
  if (copied.type === "label") {
    const id = generateLabelId();
    layout.textLabels.push({ ...structuredClone(copied.item), id, position });
    return { type: "label", id };
  }
  const id = generateOverlayId();
  layout.overlays ??= [];
  layout.overlays.push({ ...structuredClone(copied.item), id, position });
  return { type: "overlay", id };
}

/** How far a copy lands from what it was copied from. */
export function pasteOffset(layout: EffectLayout): number {
  return layoutGridSize(layout) * 2;
}

/** What the effect has for a control to be: its parameters and its model and IR slots. */
export interface ElementNames {
  paramDefs: ParameterDef[];
  resources: LayoutResourceCandidate[];
}

/** Whether the effect has what the control is for. The effect panel leaves out one it does not. */
export function isMissingControl(control: LayoutControl, names: ElementNames): boolean {
  return isResourceControl(control)
    ? !names.resources.some((candidate) => candidate.controlKey === control.paramKey)
    : !names.paramDefs.some((def) => def.key === control.paramKey);
}

function overlayKind(overlay: LayoutRectangleOverlay): string {
  const style = overlay.style;
  if (style?.toggleBypassOnClick) return tr("layouts.footswitch");
  if (style?.visibilityMode === "enabled") return tr("layouts.lightOn");
  if (style?.visibilityMode === "bypassed") return tr("layouts.lightOff");
  return style?.imageId ? tr("common.image") : tr("common.shape");
}

/** The element's name and what kind of thing it is, as the layers list and the status line show them. */
export function elementName(layout: EffectLayout, element: SelectedElement, names: ElementNames): { name: string; kind: string } {
  const control = findControl(layout, element);
  if (control) {
    const slot = names.resources.find((candidate) => candidate.controlKey === control.paramKey);
    const param = names.paramDefs.find((def) => def.key === control.paramKey);
    const kind = isMissingControl(control, names) ? tr("common.missing")
      : isResourceControl(control) ? tr("common.slot")
        : control.type === "toggle" ? tr("layouts.switch")
          : control.type === "slider" ? tr("common.slider") : tr("common.knob");
    return { name: control.labelOverride || slot?.displayName || param?.name || control.paramKey, kind };
  }
  const label = findLabel(layout, element);
  if (label) return { name: label.text.trim() || tr("common.label"), kind: tr("layouts.text") };
  const overlay = findOverlay(layout, element);
  if (overlay) {
    return { name: tr("layouts.rectangle", { index: (layout.overlays ?? []).indexOf(overlay) + 1 }), kind: overlayKind(overlay) };
  }
  const bg = findBackground(layout, element);
  if (bg) {
    const kind = bg.type === "image" ? tr("common.image") : bg.type === "gradient" ? tr("common.gradient") : tr("layouts.colour");
    return { name: tr("layouts.background2", { layerIndex: bg.layerIndex + 1 }), kind };
  }
  if (element?.type === "defaultControls") return { name: tr("common.standardControls"), kind: tr("common.controls") };
  return { name: tr("common.layout"), kind: tr("layouts.sizeTextFit") };
}
