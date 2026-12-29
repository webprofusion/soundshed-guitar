/**
 * The designer's layers list: everything on the layout as a short list above the properties,
 * front-most first in each group, so any of it can be picked to edit, the layout itself included.
 */

import type { EffectLayout } from "../layoutTypes.js";
import { tr } from "../i18n.js";
import { escapeHtml } from "../utils.js";
import { elementName, findControl, isMissingControl, sameElement, type ElementNames } from "./elements.js";
import type { Point } from "./geometry.js";
import type { SelectedElement } from "./types.js";

export interface LayersListHost {
  getLayout(): EffectLayout | null;
  getNames(): ElementNames;
  getSelected(): SelectedElement;
  select(element: SelectedElement): void;
  openMenu(element: SelectedElement, at: Point): void;
}

function layerGroups(layout: EffectLayout): { title: string; items: SelectedElement[] }[] {
  const controls: SelectedElement[] = layout.useDefaultControls
    ? [{ type: "defaultControls" }]
    : layout.controls.map((control) => ({ type: "control" as const, paramKey: control.paramKey })).reverse();
  return [
    { title: "", items: [null] },
    { title: tr("layouts.labels"), items: layout.textLabels.map((label) => ({ type: "label" as const, id: label.id })).reverse() },
    { title: tr("common.controls"), items: controls },
    { title: tr("layouts.rectangles"), items: (layout.overlays ?? []).map((overlay) => ({ type: "overlay" as const, id: overlay.id })).reverse() },
    {
      title: tr("layouts.backgrounds"),
      items: [...layout.backgrounds].sort((a, b) => b.layerIndex - a.layerIndex).map((bg) => ({ type: "background" as const, layerIndex: bg.layerIndex })),
    },
  ].filter((group) => group.items.length > 0);
}

const listedElements = new WeakMap<HTMLElement, SelectedElement[]>();

/** Draws the list into `container`, with the selected element's row marked and in view. */
export function renderLayersList(container: HTMLElement | null, host: LayersListHost): void {
  const layout = host.getLayout();
  if (!container || !layout) return;
  const selected = host.getSelected();
  const names = host.getNames();
  const items: SelectedElement[] = [];
  const hadFocus = container.contains(document.activeElement);
  container.innerHTML = layerGroups(layout).map((group) => `
    ${group.title ? `<div class="layout-layer-heading">${escapeHtml(group.title)}</div>` : ""}
    ${group.items.map((element) => {
      const index = items.push(element) - 1;
      const isSelected = sameElement(element, selected);
      const control = findControl(layout, element);
      const missing = control && isMissingControl(control, names);
      const { name, kind } = elementName(layout, element, names);
      return `<button type="button" class="layout-layer-item${isSelected ? " is-selected" : ""}${missing ? " is-missing" : ""}" data-layer-index="${index}"${isSelected ? ` aria-current="true"` : ""}${missing ? ` title="${escapeHtml(tr("layouts.thisEffectHasNoSuch"))}"` : ""}><span class="layout-layer-name">${escapeHtml(name)}</span><span class="layout-layer-kind">${escapeHtml(kind)}</span></button>`;
    }).join("")}
  `).join("");
  listedElements.set(container, items);
  const row = container.querySelector<HTMLElement>(".is-selected");
  row?.scrollIntoView?.({ block: "nearest" });
  if (hadFocus) row?.focus({ preventScroll: true });
}

/** Wires the list once: a press picks that layer to edit, the secondary button opens its menu. */
export function bindLayersList(container: HTMLElement | null, host: LayersListHost): void {
  const elementOf = (event: Event): SelectedElement | undefined => {
    const row = event.target instanceof Element ? event.target.closest<HTMLElement>(".layout-layer-item") : null;
    return row && container ? listedElements.get(container)?.[Number(row.dataset.layerIndex)] : undefined;
  };
  container?.addEventListener("click", (event) => {
    const element = elementOf(event);
    if (element !== undefined) host.select(element);
  });
  container?.addEventListener("contextmenu", (event) => {
    const element = elementOf(event);
    if (element === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    host.openMenu(element, { x: event.clientX, y: event.clientY });
  });
}
