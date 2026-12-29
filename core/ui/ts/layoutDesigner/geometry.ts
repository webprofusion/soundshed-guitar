/**
 * The sums behind the designer's drawing surface: keeping an element inside the layout, lining it
 * up with the others, sizing it by a corner, and finding room for a new one. All in the layout's
 * own pixels; nothing here touches the page.
 */

import { snapToGrid } from "../layoutTypes.js";

export interface Point {
  x: number;
  y: number;
}

export interface Size {
  width: number;
  height: number;
}

export interface Box extends Point, Size {}

export type Corner = "top-left" | "top-right" | "bottom-left" | "bottom-right";

/** The smallest a rectangle can be, either way. */
export const MIN_RECTANGLE_SIZE = 16;
/** Room left round a new element. */
const CLEARANCE = 8;

/**
 * `next` held so an element `size` long stays between 0 and `room`. One that is already outside,
 * or is larger than the layout, is not thrown in: it can come back, and goes no further out.
 */
export function keepInside(next: number, size: number, room: number, from: number): number {
  const low = Math.min(0, room - size, from);
  const high = Math.max(0, room - size, from);
  return Math.max(low, Math.min(high, next));
}

/** `position` moved to `next`, each axis kept inside `canvas` by the element's drawn size. */
export function keepPointInside(next: Point, size: Size, canvas: Size, from: Point): Point {
  return {
    x: keepInside(next.x, size.width, canvas.width, from.x),
    y: keepInside(next.y, size.height, canvas.height, from.y),
  };
}

export interface GuideLines {
  /** x of each vertical line. */
  vertical: number[];
  /** y of each horizontal line. */
  horizontal: number[];
}

export const NO_GUIDES: GuideLines = { vertical: [], horizontal: [] };

/** How far to shift a span so one of its edges or its middle meets a line, or null with none in reach. */
function guideShift(start: number, size: number, lines: number[], reach: number): { shift: number; line: number } | null {
  let best: { shift: number; line: number } | null = null;
  for (const at of [start, start + size / 2, start + size]) {
    for (const line of lines) {
      const shift = line - at;
      if (Math.abs(shift) <= reach && (!best || Math.abs(shift) < Math.abs(best.shift))) best = { shift, line };
    }
  }
  return best;
}

export interface SnapOptions {
  /** The grid step, or null to leave the grid out. */
  grid: number | null;
  /** How near a guide has to be, or null to leave the guides out. */
  reach: number | null;
}

/**
 * Where a moved box lands: on the grid, then shifted onto an edge or centre of another box or of
 * the layout when one is in reach, which wins. Answers with the lines it met.
 */
export function snapMove(box: Box, others: Box[], canvas: Size, options: SnapOptions): { point: Point; guides: GuideLines } {
  const point = options.grid
    ? { x: snapToGrid(box.x, options.grid), y: snapToGrid(box.y, options.grid) }
    : { x: Math.round(box.x), y: Math.round(box.y) };
  if (options.reach === null) return { point, guides: NO_GUIDES };

  const verticals = [0, canvas.width / 2, canvas.width, ...others.flatMap((other) => [other.x, other.x + other.width / 2, other.x + other.width])];
  const horizontals = [0, canvas.height / 2, canvas.height, ...others.flatMap((other) => [other.y, other.y + other.height / 2, other.y + other.height])];
  // Measured from where the pointer has it, not from the grid, or a coarse grid would jump past a guide.
  const across = guideShift(box.x, box.width, verticals, options.reach);
  const down = guideShift(box.y, box.height, horizontals, options.reach);
  return {
    point: {
      x: across ? Math.round(box.x + across.shift) : point.x,
      y: down ? Math.round(box.y + down.shift) : point.y,
    },
    guides: { vertical: across ? [across.line] : [], horizontal: down ? [down.line] : [] },
  };
}

/** One axis of a corner drag: the moved edge snaps and stays inside, the other edge stays put. */
function resizeAxis(start: number, size: number, delta: number, movesStart: boolean, room: number, min: number, grid: number | null): { start: number; size: number } {
  const snap = (value: number) => (grid ? snapToGrid(value, grid) : Math.round(value));
  const end = start + size;
  if (movesStart) {
    const next = Math.min(Math.max(Math.min(0, start), snap(start + delta)), end - min);
    return { start: next, size: end - next };
  }
  const next = Math.max(Math.min(Math.max(room, end), snap(end + delta)), start + min);
  return { start, size: next - start };
}

/** `box` with one corner dragged by `delta`; the opposite corner stays where it is. */
export function resizeBox(box: Box, corner: Corner, delta: Point, canvas: Size, grid: number | null, min = MIN_RECTANGLE_SIZE): Box {
  const across = resizeAxis(box.x, box.width, delta.x, corner.endsWith("left"), canvas.width, min, grid);
  const down = resizeAxis(box.y, box.height, delta.y, corner.startsWith("top"), canvas.height, min, grid);
  return { x: across.start, y: down.start, width: across.size, height: down.size };
}

function overlaps(a: Box, b: Box): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

/**
 * The first place, row by row, where an element of `size` lies on nothing in `taken`. On a crowded
 * layout it goes nearer to the edges, then to the others, and to the middle only when nothing is free.
 */
export function freeSpot(size: Size, taken: Box[], canvas: Size, gridSize: number): Point {
  // A 1 px grid on a large layout would be millions of places to try.
  const step = gridSize * Math.ceil(4 / gridSize);
  for (const [edge, clear] of [[16, CLEARANCE], [8, CLEARANCE], [0, CLEARANCE], [0, 0]]) {
    const margin = snapToGrid(edge, gridSize);
    for (let y = margin; y + size.height <= canvas.height - margin + 0.5; y += step) {
      for (let x = margin; x + size.width <= canvas.width - margin + 0.5; x += step) {
        const spot = { x: x - clear, y: y - clear, width: size.width + 2 * clear, height: size.height + 2 * clear };
        if (!taken.some((box) => overlaps(box, spot))) return { x, y };
      }
    }
  }
  // Each a little further on, so that none hides the last one.
  const middle = (n: number) => centredSpot({ x: canvas.width / 2 + n * 2 * gridSize, y: canvas.height / 2 + n * 2 * gridSize }, size, canvas, gridSize);
  for (let n = 0; n < 16; n += 1) {
    const spot = middle(n);
    if (!taken.some((box) => box.x === spot.x && box.y === spot.y)) return spot;
  }
  return middle(0);
}

/** Where an element of `size` sits with its middle at `centre`, on the grid and inside the layout. */
export function centredSpot(centre: Point, size: Size, canvas: Size, gridSize: number): Point {
  const place = (middle: number, length: number, room: number) =>
    Math.max(0, Math.min(Math.max(0, room - length), snapToGrid(middle - length / 2, gridSize)));
  return { x: place(centre.x, size.width, canvas.width), y: place(centre.y, size.height, canvas.height) };
}

export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 3;

export function clampZoom(zoom: number): number {
  return Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, Math.round(zoom * 100) / 100));
}

/** The largest zoom, in steps of 5%, that shows all of `canvas` with a margin round it. */
export function fitZoom(canvas: Size, view: Size, margin: number, most: number): number {
  const across = (view.width - 2 * margin) / canvas.width;
  const down = (view.height - 2 * margin) / canvas.height;
  const fits = Math.min(across, down);
  if (!(fits > 0)) return Math.min(1, most);
  return clampZoom(Math.min(most, Math.floor(fits * 20 + 1e-6) / 20));
}

/** One axis of the pan: centred when the layout fits with its margins, else no further than a margin past its edges. */
export function clampPan(pan: number, content: number, view: number, margin: number): number {
  if (content + 2 * margin <= view) return Math.round((view - content) / 2);
  return Math.max(view - content - margin, Math.min(margin, pan));
}
