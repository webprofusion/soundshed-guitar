/**
 * The pointer on the drawing surface: selecting, moving and sizing elements, panning and zooming.
 * While a drag is under way the design is changed in place and the drawn element moved with it;
 * the designer draws it all again, and records one undo step, when the drag ends.
 */

import type { EffectLayout } from "../layoutTypes.js";
import { layoutGridSize, snapToGrid } from "../layoutTypes.js";
import { POINTER_DRAG_THRESHOLD_PX, getUiZoom } from "../pointerDrag.js";
import { clampControlWidth, measuredMinWidth, previewControlWidth, setControlWidth } from "./controlWidth.js";
import { elementPosition, findControl, findLabel, findOverlay, setElementPosition, type LayoutElement } from "./elements.js";
import { NO_GUIDES, keepPointInside, resizeBox, snapMove, type Box, type Corner, type Point } from "./geometry.js";
import type { LayoutCanvas } from "./layoutCanvas.js";
import type { SurfaceView } from "./surfaceView.js";
import type { SelectedElement } from "./types.js";

/** How near a dragged element comes to a line, on screen, before it snaps to it. */
const GUIDE_REACH_PX = 6;
/** A mouse is steadier than a finger. */
const MOUSE_THRESHOLD_PX = 4;
/** What a turn of the wheel zooms by. */
const WHEEL_ZOOM = 1.1;
/** The standard controls' box is not dragged smaller than this. */
const MIN_AREA = 40;

export interface SurfaceInputHost {
  getLayout(): EffectLayout | null;
  getSelected(): SelectedElement;
  isPreviewing(): boolean;
  isGridOn(): boolean;
  /** Takes in what is still being typed, before the pointer does anything. */
  commitPendingEdit(): void;
  select(element: SelectedElement): void;
  /** The design changed under the pointer and the drag goes on. */
  dragMoved(): void;
  /** The drag is over and the design is as it should stay. */
  dragEnded(): void;
  /** The drag was given up: put the design back. */
  dragCancelled(): void;
  editLabel(id: string): void;
  openMenu(element: SelectedElement, at: Point): void;
  /** A rectangle that switches the effect was pressed in preview. */
  toggleBypass(): void;
}

type Drag =
  | { kind: "move"; element: LayoutElement; box: Box; from: Point; others: Box[] }
  | { kind: "resize"; element: LayoutElement; box: Box; corner: Corner }
  | { kind: "width"; paramKey: string; width: number; min: number }
  | { kind: "pan" };

interface Press {
  pointerId: number;
  start: Point;
  last: Point;
  threshold: number;
  drag: Drag;
  /** Past the threshold: it is a drag, not a press. */
  moving: boolean;
}

export class SurfaceInput {
  private press: Press | null = null;
  private readonly touches = new Map<number, Point>();
  private pinch: { distance: number; zoom: number; middle: Point } | null = null;
  /** The zoom the wheel has reached, before it is rounded to whole per cents. */
  private wheelZoom = 1;

  constructor(
    private readonly viewport: HTMLElement,
    private readonly canvas: LayoutCanvas,
    private readonly view: SurfaceView,
    private readonly host: SurfaceInputHost,
  ) {
    viewport.addEventListener("pointerdown", (event) => this.onDown(event));
    viewport.addEventListener("pointermove", (event) => this.onMove(event));
    viewport.addEventListener("pointerup", (event) => this.onUp(event));
    viewport.addEventListener("pointercancel", (event) => this.onCancel(event));
    viewport.addEventListener("wheel", (event) => this.onWheel(event), { passive: false });
    viewport.addEventListener("click", (event) => this.onClick(event));
    viewport.addEventListener("dblclick", (event) => {
      const element = this.canvas.elementAt(event.target);
      if (element?.type === "label" && !this.host.isPreviewing()) this.host.editLabel(element.id);
    });
    viewport.addEventListener("contextmenu", (event) => this.onContextMenu(event));
  }

  get isDragging(): boolean {
    return this.press?.moving === true && this.press.drag.kind !== "pan";
  }

  /** Gives up the drag under way and puts back what it moved. */
  cancel(): void {
    const wasDragging = this.isDragging;
    this.endPress();
    if (wasDragging) this.host.dragCancelled();
  }

  private onDown(event: PointerEvent): void {
    const at = { x: event.clientX, y: event.clientY };
    if (event.pointerType === "touch") {
      this.touches.set(event.pointerId, at);
      if (this.touches.size === 2) {
        this.cancel();
        this.pinch = { ...this.measureTouches(), zoom: this.view.zoom };
        return;
      }
    }
    if (this.press || this.pinch || event.button > 1) return;
    // The field a label is edited in, and in preview the controls themselves, take their own presses.
    if (event.target instanceof HTMLInputElement) return;
    const element = this.canvas.elementAt(event.target);
    const isPan = event.button === 1;
    if (this.host.isPreviewing() && !isPan && !this.isBehindControls(event.target, element)) return;
    if (isPan) event.preventDefault();

    this.host.commitPendingEdit();
    const drag = isPan || this.host.isPreviewing() ? { kind: "pan" as const } : this.dragFor(event.target, element);
    if (!isPan && !this.host.isPreviewing() && !this.isHandle(event.target)) this.host.select(element);
    this.press = {
      pointerId: event.pointerId,
      start: at,
      last: at,
      threshold: event.pointerType === "touch" ? POINTER_DRAG_THRESHOLD_PX : MOUSE_THRESHOLD_PX,
      drag,
      moving: false,
    };
  }

  /** In preview: whether the press is on the surface or the art, not on a control. */
  private isBehindControls(target: EventTarget | null, element: LayoutElement | null): boolean {
    return element?.type === "background" || element?.type === "overlay"
      || (target instanceof Element && target.closest(".custom-layout-control, .layout-default-controls-preview") === null);
  }

  private isHandle(target: EventTarget | null): boolean {
    return target instanceof Element && target.closest(".layout-resize-handle") !== null;
  }

  private dragFor(target: EventTarget | null, element: LayoutElement | null): Drag {
    const layout = this.host.getLayout();
    const handle = target instanceof Element ? target.closest<HTMLElement>(".layout-resize-handle") : null;
    const selected = this.host.getSelected();
    if (!layout) return { kind: "pan" };
    if (handle && selected) {
      const box = this.canvas.boxOf(selected);
      if (handle.dataset.controlHandle === "width" && selected.type === "control") {
        const node = this.canvas.nodeOf(selected);
        const drawn = node?.querySelector<HTMLElement>(".custom-layout-control");
        return { kind: "width", paramKey: selected.paramKey, width: drawn?.offsetWidth ?? box?.width ?? 0, min: measuredMinWidth(node) };
      }
      const overlay = findOverlay(layout, selected);
      // A rectangle's own numbers, not the drawn ones, which are rounded.
      const start = overlay ? { ...overlay.position, ...overlay.size } : box;
      if (start) return { kind: "resize", element: selected, box: { ...start }, corner: handle.dataset.corner as Corner };
    }
    const from = elementPosition(layout, element);
    if (!element || !from) return { kind: "pan" };
    const size = this.canvas.boxOf(element) ?? { width: 0, height: 0 };
    return { kind: "move", element, from, box: { ...from, width: size.width, height: size.height }, others: this.canvas.otherBoxes(element) };
  }

  private onMove(event: PointerEvent): void {
    const at = { x: event.clientX, y: event.clientY };
    if (this.touches.has(event.pointerId)) this.touches.set(event.pointerId, at);
    if (this.pinch) {
      this.movePinch();
      return;
    }
    const press = this.press;
    if (!press || press.pointerId !== event.pointerId) return;
    // The button came up outside the window.
    if (event.pointerType === "mouse" && event.buttons === 0) {
      this.onUp(event);
      return;
    }
    if (!press.moving) {
      if (Math.hypot(at.x - press.start.x, at.y - press.start.y) < press.threshold) return;
      press.moving = true;
      try {
        this.viewport.setPointerCapture(event.pointerId);
      } catch { /* The pointer is already gone. */ }
      this.viewport.classList.add(press.drag.kind === "pan" ? "is-panning" : "is-dragging");
    }
    this.moveDrag(press, at, event.altKey);
    press.last = at;
  }

  private moveDrag(press: Press, at: Point, free: boolean): void {
    const layout = this.host.getLayout();
    const { drag } = press;
    if (!layout) return;
    if (drag.kind === "pan") {
      const zoom = getUiZoom();
      this.view.panBy((at.x - press.last.x) / zoom, (at.y - press.last.y) / zoom);
      return;
    }
    const from = this.view.toLayout(press.start), to = this.view.toLayout(at);
    const delta = { x: to.x - from.x, y: to.y - from.y };
    const grid = this.host.isGridOn() && !free ? layoutGridSize(layout) : null;

    if (drag.kind === "width") {
      const control = findControl(layout, { type: "control", paramKey: drag.paramKey });
      const node = this.canvas.nodeOf(this.host.getSelected());
      if (!control || !node) return;
      const width = clampControlWidth(layout, control, grid ? snapToGrid(drag.width + delta.x, grid) : drag.width + delta.x, drag.min);
      setControlWidth(control, width);
      previewControlWidth(node, width);
    } else if (drag.kind === "resize") {
      this.applySize(layout, drag.element, resizeBox(drag.box, drag.corner, delta, layout.dimensions, grid,
        drag.element.type === "defaultControls" ? MIN_AREA : undefined));
    } else {
      const box = { ...drag.box, x: drag.box.x + delta.x, y: drag.box.y + delta.y };
      const reach = free ? null : GUIDE_REACH_PX / this.view.zoom;
      const { point, guides } = snapMove(box, drag.others, layout.dimensions, { grid, reach });
      const inside = keepPointInside(point, box, layout.dimensions, drag.from);
      setElementPosition(layout, drag.element, inside);
      this.canvas.moveNode(drag.element, inside);
      // No line where the layout's edge held the element short of it.
      this.canvas.showGuides({
        vertical: inside.x === point.x ? guides.vertical : [],
        horizontal: inside.y === point.y ? guides.horizontal : [],
      });
    }
    this.host.dragMoved();
  }

  private applySize(layout: EffectLayout, element: LayoutElement, box: Box): void {
    if (element.type === "defaultControls") {
      layout.defaultControlsOffset = { x: box.x, y: box.y };
      layout.defaultControlsArea = { width: box.width, height: box.height };
      this.canvas.render(); // They wrap and shrink into the box as it changes.
      return;
    }
    const overlay = findOverlay(layout, element);
    const node = this.canvas.nodeOf(element);
    if (!overlay || !node) return;
    overlay.position = { x: box.x, y: box.y };
    overlay.size = { width: box.width, height: box.height };
    this.canvas.moveNode(element, box);
    node.style.width = `${box.width}px`;
    node.style.height = `${box.height}px`;
  }

  private onUp(event: PointerEvent): void {
    this.touches.delete(event.pointerId);
    if (this.pinch) {
      if (this.touches.size < 2) this.pinch = null;
      return;
    }
    if (!this.press || this.press.pointerId !== event.pointerId) return;
    const wasDragging = this.isDragging;
    this.endPress();
    if (wasDragging) this.host.dragEnded();
  }

  private onCancel(event: PointerEvent): void {
    this.touches.delete(event.pointerId);
    if (this.touches.size < 2) this.pinch = null;
    if (this.press?.pointerId === event.pointerId) this.cancel();
  }

  private endPress(): void {
    const press = this.press;
    this.press = null;
    this.canvas.showGuides(NO_GUIDES);
    this.viewport.classList.remove("is-panning", "is-dragging");
    if (press?.moving && this.viewport.hasPointerCapture?.(press.pointerId)) this.viewport.releasePointerCapture(press.pointerId);
  }

  private measureTouches(): { distance: number; middle: Point } {
    const [a, b] = [...this.touches.values()];
    return { distance: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)), middle: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 } };
  }

  private movePinch(): void {
    if (!this.pinch || this.touches.size < 2) return;
    const { distance, middle } = this.measureTouches();
    const zoom = getUiZoom();
    this.view.panBy((middle.x - this.pinch.middle.x) / zoom, (middle.y - this.pinch.middle.y) / zoom);
    this.view.zoomTo(this.pinch.zoom * (distance / this.pinch.distance), middle);
    this.pinch.middle = middle;
  }

  private onWheel(event: WheelEvent): void {
    event.preventDefault();
    if (this.isDragging) return;
    if (event.ctrlKey || event.metaKey) {
      // A trackpad sends many small turns, each too little to move a whole per cent on its own.
      if (Math.abs(this.wheelZoom - this.view.zoom) > 0.02) this.wheelZoom = this.view.zoom;
      const turn = Math.max(-1, Math.min(1, -event.deltaY / (event.deltaMode === 1 ? 3 : 100)));
      this.wheelZoom *= WHEEL_ZOOM ** turn;
      this.view.zoomTo(this.wheelZoom, { x: event.clientX, y: event.clientY });
      return;
    }
    const step = event.deltaMode === 1 ? 24 : 1;
    const sideways = event.shiftKey && event.deltaX === 0;
    this.view.panBy(-(sideways ? event.deltaY : event.deltaX) * step, sideways ? 0 : -event.deltaY * step);
  }

  private onClick(event: MouseEvent): void {
    if (!this.host.isPreviewing()) return;
    const layout = this.host.getLayout();
    const overlay = layout && findOverlay(layout, this.canvas.elementAt(event.target));
    if (overlay?.style?.toggleBypassOnClick) this.host.toggleBypass();
  }

  private onContextMenu(event: MouseEvent): void {
    if (event.target instanceof HTMLInputElement) return;
    event.preventDefault();
    event.stopPropagation();
    if (this.host.isPreviewing() || !this.host.getLayout()) return;
    this.cancel();
    this.host.commitPendingEdit();
    const element = this.canvas.elementAt(event.target);
    this.host.select(element);
    this.host.openMenu(element, { x: event.clientX, y: event.clientY });
  }

  /** The text of a label, in a field where it is drawn. `done` is given the new text, or null to leave it. */
  editText(id: string, done: (text: string | null) => void): (() => void) | null {
    const layout = this.host.getLayout();
    const label = layout && findLabel(layout, { type: "label", id });
    const node = this.canvas.nodeOf({ type: "label", id });
    if (!label || !node) return null;
    const field = document.createElement("input");
    field.type = "text";
    field.value = label.text;
    field.className = "layout-text-edit";
    field.style.width = `${Math.max(node.offsetWidth + label.fontSize, 60)}px`;
    node.classList.add("editing");
    node.replaceChildren(field);
    let open = true;
    const finish = (text: string | null) => {
      if (!open) return;
      open = false;
      done(text?.trim() ? text : null);
    };
    field.addEventListener("blur", () => finish(field.value));
    field.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      finish(event.key === "Enter" ? field.value : null);
    });
    field.focus();
    field.select();
    return () => finish(field.value);
  }
}
