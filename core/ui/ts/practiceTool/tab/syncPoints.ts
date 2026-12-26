/**
 * Sync points: where notes of the score sound in the reference's time.
 *
 * Pure functions, no alphaTab and no DOM, so the rules can be tested on their
 * own. alphaTab does the mapping itself once it has the points (it interpolates
 * between them and carries the last tempo on past the final one); what lives
 * here is keeping the list something it can use:
 *
 * - Bars are addressed by *slot*: a bar plus which pass through it (repeats and
 *   jumps play some bars more than once). `buildPlaybackOrder` lists the slots
 *   in the order they play, from alphaTab's tick lookup.
 * - A point sits on a note: a slot plus how far into the bar the note is, 0..1
 *   of the bar's full length. The first note of a bar is usually at 0.
 * - Times must rise with playback order. Setting a point removes any other
 *   point that would contradict it (an earlier slot at a later time, or a later
 *   slot at an earlier time), so a mis-tap fixes itself on the next try instead
 *   of leaving the cursor running backwards.
 */

import type { PracticeToolTabSyncPoint } from "../types.js";

/** One bar's pass, in the order the score plays. */
export interface BarSlot {
  barIndex: number;
  occurrence: number;
  /** Midi tick the pass starts at (alphaTab's tick lookup). */
  startTick: number;
}

/** Two points closer together than this are treated as the same instant. */
export const MIN_SYNC_GAP_MS = 20;

/** No score has more than this; a stored list longer than it is not ours. */
export const MAX_SYNC_POINTS = 5000;

/**
 * Slots in playback order from alphaTab's `tickCache.masterBars`, which lists
 * every pass through every bar in the order it plays. The occurrence of a pass
 * is how many times its bar has played before it.
 */
export function buildPlaybackOrder(masterBars: readonly { masterBar: { index: number }; start: number }[]): BarSlot[] {
  const seen = new Map<number, number>();
  return masterBars.map((lookup) => {
    const barIndex = lookup.masterBar.index;
    const occurrence = seen.get(barIndex) ?? 0;
    seen.set(barIndex, occurrence + 1);
    return { barIndex, occurrence, startTick: lookup.start };
  });
}

/** Position of a slot in playback order, or -1 when the score has no such pass. */
export function slotOrderIndex(order: readonly BarSlot[], barIndex: number, occurrence: number): number {
  return order.findIndex((slot) => slot.barIndex === barIndex && slot.occurrence === occurrence);
}

/** A place in the score a sync point can be on: a note (or a bar's start) in one pass of its bar. */
export interface SyncTarget {
  barIndex: number;
  occurrence: number;
  /** How far into the bar, 0..1 of its full length, as alphaTab's sync points have it. */
  barPosition: number;
  /** Which of the bar's notes it is, from 1; 0 where no note starts. */
  note: number;
}

/** Where the notes of a bar start, 0..1 of the bar, rising. Empty for a bar of rests. */
export type NotePositions = (barIndex: number) => readonly number[];

/** Two positions in a bar closer than this are the same note. */
const SAME_POSITION = 1e-4;

/** The place `barPosition` into a pass through a bar, with the number of the note there. */
export function targetAt(slot: { barIndex: number; occurrence: number }, barPosition: number, notes: NotePositions): SyncTarget {
  const index = notes(slot.barIndex).findIndex((position) => Math.abs(position - barPosition) < SAME_POSITION);
  return { barIndex: slot.barIndex, occurrence: slot.occurrence, barPosition, note: index + 1 };
}

/** The start of the bar after `target` in playback order: where tapping along goes next. Itself at the end. */
export function nextBarTarget(order: readonly BarSlot[], target: SyncTarget, notes: NotePositions): SyncTarget {
  const next = order[slotOrderIndex(order, target.barIndex, target.occurrence) + 1];
  return next ? targetAt(next, 0, notes) : target;
}

/** The note before (-1) or after (1) `target` as the score plays, or `target` itself at either end. */
export function stepTarget(order: readonly BarSlot[], target: SyncTarget, step: -1 | 1, notes: NotePositions): SyncTarget {
  const from = slotOrderIndex(order, target.barIndex, target.occurrence);

  for (let index = from; from >= 0 && index >= 0 && index < order.length; index += step) {
    const slot = order[index];
    const beyond = (position: number): boolean => index !== from || (position - target.barPosition) * step > SAME_POSITION;
    const candidates = notes(slot.barIndex).filter(beyond);

    if (candidates.length > 0) {
      return targetAt(slot, step > 0 ? candidates[0] : candidates[candidates.length - 1], notes);
    }
  }

  return target;
}

/**
 * The pass through `barIndex` whose start is closest to `tick` — which pass the
 * user means when they click a bar that repeats. Falls back to the first pass.
 */
export function slotForBarNearTick(order: readonly BarSlot[], barIndex: number, tick: number): BarSlot | null {
  let best: BarSlot | null = null;
  for (const slot of order) {
    if (slot.barIndex !== barIndex) {
      continue;
    }
    if (!best || Math.abs(slot.startTick - tick) < Math.abs(best.startTick - tick)) {
      best = slot;
    }
  }
  return best;
}

function orderKey(order: readonly BarSlot[], point: PracticeToolTabSyncPoint): number {
  const index = slotOrderIndex(order, point.barIndex, point.barOccurence);
  // A point for a pass the score doesn't have sorts last and is dropped by callers.
  return index < 0 ? Number.MAX_SAFE_INTEGER : index + Math.min(1, Math.max(0, point.barPosition)) * 0.999;
}

/** Points in playback order; any for a slot the score lacks are dropped. */
export function sortSyncPoints(order: readonly BarSlot[], points: readonly PracticeToolTabSyncPoint[]): PracticeToolTabSyncPoint[] {
  return points
    .filter((point) => slotOrderIndex(order, point.barIndex, point.barOccurence) >= 0)
    .map((point) => ({ ...point }))
    .sort((a, b) => orderKey(order, a) - orderKey(order, b));
}

function isOn(point: PracticeToolTabSyncPoint, target: SyncTarget): boolean {
  return point.barIndex === target.barIndex
    && point.barOccurence === target.occurrence
    && Math.abs(point.barPosition - target.barPosition) < SAME_POSITION;
}

/** The point on `target`, if there is one. */
export function findSyncPoint(points: readonly PracticeToolTabSyncPoint[], target: SyncTarget): PracticeToolTabSyncPoint | null {
  return points.find((point) => isOn(point, target)) ?? null;
}

/**
 * Puts the note at `target` at `millisecondOffset`, replacing any point already
 * on it and removing those that would put time out of order. Returns the new
 * list in playback order; the input is not changed.
 */
export function setSyncPoint(
  order: readonly BarSlot[],
  points: readonly PracticeToolTabSyncPoint[],
  target: SyncTarget,
  millisecondOffset: number
): PracticeToolTabSyncPoint[] {
  if (slotOrderIndex(order, target.barIndex, target.occurrence) < 0 || !Number.isFinite(millisecondOffset)) {
    return sortSyncPoints(order, points);
  }
  const added: PracticeToolTabSyncPoint = {
    barIndex: target.barIndex,
    barOccurence: target.occurrence,
    barPosition: target.barPosition,
    millisecondOffset: Math.max(0, Math.round(millisecondOffset)),
  };
  const at = orderKey(order, added);
  const kept = sortSyncPoints(order, points).filter((point) => {
    if (isOn(point, target)) {
      return false; // replaced
    }
    return orderKey(order, point) < at
      ? point.millisecondOffset <= added.millisecondOffset - MIN_SYNC_GAP_MS
      : point.millisecondOffset >= added.millisecondOffset + MIN_SYNC_GAP_MS;
  });
  return sortSyncPoints(order, [...kept, added]);
}

/** Removes the point on one note, if there is one. */
export function removeSyncPoint(points: readonly PracticeToolTabSyncPoint[], target: SyncTarget): PracticeToolTabSyncPoint[] {
  return points.filter((point) => !isOn(point, target)).map((point) => ({ ...point }));
}

/** Moves every point by `deltaMs` — the whole score earlier or later against the reference. */
export function shiftSyncPoints(points: readonly PracticeToolTabSyncPoint[], deltaMs: number): PracticeToolTabSyncPoint[] {
  const smallest = points.reduce((min, point) => Math.min(min, point.millisecondOffset), Number.POSITIVE_INFINITY);
  // Never past zero: the first point would land before the reference starts.
  const delta = Number.isFinite(smallest) ? Math.max(-smallest, deltaMs) : 0;
  return points.map((point) => ({ ...point, millisecondOffset: Math.round(point.millisecondOffset + delta) }));
}

/** Narrows stored data back to sync points, dropping anything malformed. */
export function sanitizeSyncPoints(value: unknown): PracticeToolTabSyncPoint[] {
  if (!Array.isArray(value)) {
    return [];
  }
  const points: PracticeToolTabSyncPoint[] = [];
  for (const entry of value.slice(0, MAX_SYNC_POINTS)) {
    if (!entry || typeof entry !== "object") {
      continue;
    }
    const record = entry as Record<string, unknown>;
    const barIndex = record.barIndex;
    const barOccurence = record.barOccurence;
    const barPosition = record.barPosition;
    const millisecondOffset = record.millisecondOffset;
    if (
      typeof barIndex !== "number" || !Number.isInteger(barIndex) || barIndex < 0
      || typeof barOccurence !== "number" || !Number.isInteger(barOccurence) || barOccurence < 0
      || typeof barPosition !== "number" || !Number.isFinite(barPosition)
      || typeof millisecondOffset !== "number" || !Number.isFinite(millisecondOffset) || millisecondOffset < 0
    ) {
      continue;
    }
    points.push({ barIndex, barOccurence, barPosition: Math.min(1, Math.max(0, barPosition)), millisecondOffset });
  }
  return points;
}

/** "m:ss.cc" for a sync time. */
export function formatSyncTime(ms: number): string {
  const total = Math.max(0, ms) / 1000;
  const minutes = Math.floor(total / 60);
  const seconds = total - minutes * 60;
  return `${minutes}:${seconds.toFixed(2).padStart(5, "0")}`;
}

function ordinal(n: number): string {
  const mod100 = n % 100;
  if (mod100 >= 11 && mod100 <= 13) return `${n}th`;
  const mod10 = n % 10;
  return mod10 === 1 ? `${n}st` : mod10 === 2 ? `${n}nd` : mod10 === 3 ? `${n}rd` : `${n}th`;
}

/** The texts a target is named with, so the native UIs' page can name it in the app's language too. */
export type SyncText = (
  key: "practice.bar" | "practice.noteOfBar" | "practice.time",
  args: Record<string, string | number>
) => string;

/** "note 3 of bar 12 (2nd time)", or "bar 12" where no note starts. */
export function describeTarget(target: SyncTarget, text: SyncText): string {
  const occurrence = target.occurrence > 0 ? text("practice.time", { occurrence: ordinal(target.occurrence + 1) }) : "";
  const barIndex = target.barIndex + 1;
  return target.note > 0
    ? text("practice.noteOfBar", { note: target.note, barIndex, occurrence })
    : text("practice.bar", { barIndex, occurrence });
}
