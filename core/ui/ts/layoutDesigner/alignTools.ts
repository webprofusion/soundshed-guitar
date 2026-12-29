/**
 * Align buttons for the selected element: to the layout's left, centre or right, and its top,
 * middle or bottom. They use the size it is drawn at, so a control's label and value are counted in.
 */

import { tr, trHtml } from "../i18n.js";
import { uiIcon } from "../uiIcon.js";
import { escapeHtml } from "../utils.js";
import type { Point, Size } from "./geometry.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";

export type AlignEdge = "left" | "center" | "right" | "top" | "middle" | "bottom";

const BUTTONS = [
  { edge: "left", icon: "ui-align-left", title: tr("layouts.alignLeft") },
  { edge: "center", icon: "ui-align-centre", title: tr("layouts.alignCentreHorizontally") },
  { edge: "right", icon: "ui-align-right", title: tr("layouts.alignRight") },
  { edge: "top", icon: "ui-align-top", title: tr("layouts.alignTop") },
  { edge: "middle", icon: "ui-align-middle", title: tr("layouts.alignMiddleVertically") },
  { edge: "bottom", icon: "ui-align-bottom", title: tr("layouts.alignBottom") },
] as const;

/** Where an element of `size` lands on a `canvas` when aligned to `edge`; the other axis is kept. */
export function alignedPosition(edge: AlignEdge, position: Point, size: Size, canvas: Size): Point {
  switch (edge) {
    case "left": return { x: 0, y: position.y };
    case "center": return { x: Math.round((canvas.width - size.width) / 2), y: position.y };
    case "right": return { x: Math.round(canvas.width - size.width), y: position.y };
    case "top": return { x: position.x, y: 0 };
    case "middle": return { x: position.x, y: Math.round((canvas.height - size.height) / 2) };
    case "bottom": return { x: position.x, y: Math.round(canvas.height - size.height) };
  }
}

export function renderAlignGroup(): string {
  return `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.alignToCanvas")}</div>
        <div class="layout-align-buttons">
          ${BUTTONS.map(({ edge, icon, title }) => `<button type="button" class="btn btn-secondary btn-sm" data-align="${edge}" title="${escapeHtml(title)}" aria-label="${escapeHtml(title)}">${uiIcon(icon, { size: 16 })}</button>`).join("")}
        </div>
      </div>`;
}

/** Wires the buttons: `position` reads where the element is, `move` puts it somewhere else. */
export function bindAlignGroup(host: LayoutPropertiesHost, position: () => Point, move: (to: Point) => void): void {
  host.getSidebarContent()?.querySelectorAll<HTMLButtonElement>("[data-align]").forEach((button) => {
    button.addEventListener("click", () => {
      const layout = host.getLayout();
      if (!layout) return;
      const next = alignedPosition(button.dataset.align as AlignEdge, position(), host.getDrawnSize(), layout.dimensions);
      // One larger than the layout starts at its edge.
      move({ x: Math.max(0, next.x), y: Math.max(0, next.y) });
      host.changed();
      host.renderSidebar();
    });
  });
}
