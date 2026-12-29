/**
 * Pan and zoom of the designer's drawing surface. The layout is drawn at its own size in one
 * element, moved and scaled inside the viewport by a transform, so nothing on it is measured
 * differently at another zoom.
 */

import { getUiZoom } from "../pointerDrag.js";
import { DEFAULT_LAYOUT_DIMENSIONS } from "../layoutTypes.js";
import { MAX_ZOOM, clampPan, clampZoom, fitZoom, type Point, type Size } from "./geometry.js";

/** Room kept round the layout, in the viewport's own pixels. */
const MARGIN = 24;

export class SurfaceView {
  private zoomLevel = 1;
  private panX = 0;
  private panY = 0;
  private size: Size = { ...DEFAULT_LAYOUT_DIMENSIONS };
  /** The most a fit may zoom to while the view still follows the window's size; null once it was moved by hand. */
  private following: number | null = 1;

  constructor(
    private readonly viewport: HTMLElement,
    private readonly canvas: HTMLElement,
    private readonly onChange: () => void,
  ) {}

  get zoom(): number {
    return this.zoomLevel;
  }

  setSize(size: Size): void {
    this.size = { width: size.width, height: size.height };
    this.canvas.style.width = `${size.width}px`;
    this.canvas.style.height = `${size.height}px`;
    this.apply();
  }

  /** Shows the whole layout, zoomed in no further than `most`. */
  fit(most = MAX_ZOOM): void {
    this.following = most;
    this.zoomLevel = fitZoom(this.size, this.viewSize(), MARGIN, most);
    this.apply();
  }

  /** Zooms with the point at `anchor` (client pixels) staying where it is; the middle of the view without one. */
  zoomTo(zoom: number, anchor?: Point): void {
    const view = this.viewSize();
    const at = anchor ? this.toViewport(anchor) : { x: view.width / 2, y: view.height / 2 };
    const next = clampZoom(zoom);
    this.panX = at.x - ((at.x - this.panX) / this.zoomLevel) * next;
    this.panY = at.y - ((at.y - this.panY) / this.zoomLevel) * next;
    this.zoomLevel = next;
    this.following = null;
    this.apply();
  }

  /** Moves the layout by a distance in the viewport's own pixels. */
  panBy(dx: number, dy: number): void {
    this.panX += dx;
    this.panY += dy;
    this.following = null;
    this.apply();
  }

  /** The viewport's size changed: a fitted layout is fitted again, any other stays in reach. */
  resized(): void {
    if (this.following !== null) this.fit(this.following);
    else this.apply();
  }

  /** Client pixels as a place on the layout. */
  toLayout(client: Point): Point {
    const at = this.toViewport(client);
    return { x: (at.x - this.panX) / this.zoomLevel, y: (at.y - this.panY) / this.zoomLevel };
  }

  /** The middle of what can be seen of the layout. */
  visibleCentre(): Point {
    const view = this.viewSize();
    const middle = (pan: number, content: number, room: number) => {
      if (!(room > 0)) return content / 2;
      const from = Math.max(0, -pan / this.zoomLevel);
      const to = Math.min(content, (room - pan) / this.zoomLevel);
      return (from + to) / 2;
    };
    return { x: middle(this.panX, this.size.width, view.width), y: middle(this.panY, this.size.height, view.height) };
  }

  private viewSize(): Size {
    return { width: this.viewport.clientWidth, height: this.viewport.clientHeight };
  }

  private toViewport(client: Point): Point {
    const rect = this.viewport.getBoundingClientRect();
    const uiZoom = getUiZoom();
    return { x: (client.x - rect.left) / uiZoom, y: (client.y - rect.top) / uiZoom };
  }

  private apply(): void {
    const view = this.viewSize();
    this.panX = clampPan(this.panX, this.size.width * this.zoomLevel, view.width, MARGIN);
    this.panY = clampPan(this.panY, this.size.height * this.zoomLevel, view.height, MARGIN);
    this.canvas.style.transform = `translate(${this.panX}px, ${this.panY}px) scale(${this.zoomLevel})`;
    // Outlines, handles and grid lines keep their size on screen at any zoom.
    this.canvas.style.setProperty("--ld-unzoom", String(1 / this.zoomLevel));
    this.onChange();
  }
}
