/**
 * The score as the sync editor sees it: where each bar's notes start, which note
 * was clicked or is under the cursor, and the flags and outline drawn over them.
 *
 * Used by the web UI's tab view (tabView.ts) and by the page the native UIs show
 * their tablature in (nativeViewer.ts), which has no module loader: this file
 * may import nothing but syncPoints.ts and types.
 */

import type { AlphaTabApi, model } from "@coderline/alphatab";
import type { PracticeToolTabSyncPoint } from "../types.js";
import { type BarSlot, buildPlaybackOrder, type NotePositions, slotForBarNearTick, type SyncTarget, targetAt } from "./syncPoints.js";

/** Every pass through every bar, in the order the score plays. Empty before a score loads. */
export function playbackOrder(api: AlphaTabApi | null): BarSlot[] {
  return api?.tickCache ? buildPlaybackOrder(api.tickCache.masterBars) : [];
}

/** How far into its bar a beat starts, as a sync point has it (alphaTab's tickToRatioPosition). */
function beatPosition(beat: model.Beat): number {
  const length = beat.voice.bar.masterBar.calculateDuration(false);
  return length > 0 ? Math.min(1, Math.max(0, beat.playbackStart / length)) : 0;
}

/** The beats of a bar on the staves shown. Grace notes are left out: they borrow the time of the note they lead to. */
function beatsOfBar(api: AlphaTabApi, barIndex: number): model.Beat[] {
  return api.tracks
    .flatMap((track) => track.staves)
    .flatMap((staff) => staff.bars[barIndex]?.voices ?? [])
    .flatMap((voice) => voice.beats)
    .filter((beat) => !beat.isEmpty && Number(beat.graceType) === 0);
}

/** Where the notes of the track shown start in each bar. */
export function notePositions(api: AlphaTabApi | null): NotePositions {
  return (barIndex) => {
    const positions = api ? beatsOfBar(api, barIndex).filter((beat) => !beat.isRest).map(beatPosition) : [];
    // Two voices or staves with a note at once are one place in time.
    return positions.sort((a, b) => a - b).filter((position, index, all) => index === 0 || position - all[index - 1] > 1e-4);
  };
}

/** The beat clicked, in the pass through its bar nearest the cursor. */
export function targetForBeat(api: AlphaTabApi, beat: model.Beat): SyncTarget | null {
  const slot = slotForBarNearTick(playbackOrder(api), beat.voice.bar.masterBar.index, api.tickPosition);
  return slot ? targetAt(slot, beatPosition(beat), notePositions(api)) : null;
}

/** The note the cursor is on or has last passed. */
export function targetAtCursor(api: AlphaTabApi | null): SyncTarget | null {
  const order = playbackOrder(api);
  const notes = notePositions(api);
  const tick = api?.tickPosition ?? 0;
  const slot = [...order].reverse().find((pass) => pass.startTick <= tick) ?? order[0];

  if (!slot) {
    return null;
  }

  const length = api?.score?.masterBars[slot.barIndex]?.calculateDuration(false) ?? 0;
  const at = length > 0 ? (tick - slot.startTick) / length : 0;
  const passed = notes(slot.barIndex).filter((position) => position <= at + 1e-3);
  return targetAt(slot, passed[passed.length - 1] ?? 0, notes);
}

function place(element: HTMLElement, x: number, y: number, h: number): void {
  element.style.left = `${x}px`;
  element.style.top = `${y}px`;
  element.style.height = `${h}px`;
}

/** Puts a flag on each synced note, and outlines the note the next press sets (`target`, while editing). */
export function drawSyncMarkers(
  layer: HTMLElement,
  api: AlphaTabApi | null,
  points: readonly PracticeToolTabSyncPoint[],
  target: SyncTarget | null
): void {
  layer.replaceChildren();
  const lookup = api?.boundsLookup;
  if (!api || !lookup) {
    return;
  }
  const beatAt = (barIndex: number, position: number) => {
    const beat = beatsOfBar(api, barIndex).find((candidate) => Math.abs(beatPosition(candidate) - position) < 1e-4);
    return beat ? lookup.findBeat(beat) : null;
  };
  for (const point of points) {
    const bar = lookup.findMasterBarByIndex(point.barIndex)?.visualBounds;
    if (!bar) {
      continue;
    }
    const flag = document.createElement("div");
    flag.className = "practice-tool-tab-sync-flag";
    // The bar line for its start; the note itself further in. A point set on
    // another track may have no note here, and goes where its time falls.
    const x = point.barPosition === 0
      ? bar.x
      : beatAt(point.barIndex, point.barPosition)?.onNotesX ?? bar.x + bar.w * point.barPosition;
    place(flag, x, bar.y, bar.h);
    if (point.barOccurence > 0) {
      flag.dataset.pass = String(point.barOccurence + 1);
    }
    layer.appendChild(flag);
  }
  const bar = target ? lookup.findMasterBarByIndex(target.barIndex)?.visualBounds : null;
  if (target && bar) {
    const beat = beatAt(target.barIndex, target.barPosition)?.visualBounds;
    const box = document.createElement("div");
    box.className = "practice-tool-tab-sync-target";
    const width = beat ? Math.max(14, beat.w + 6) : bar.w;
    place(box, beat ? beat.x + beat.w / 2 - width / 2 : bar.x, bar.y, bar.h);
    box.style.width = `${width}px`;
    layer.appendChild(box);
  }
}

/**
 * Draws a score that was opened while its surface was out of sight, once it is shown: alphaTab lays
 * nothing out without a width, and does not always start again by itself.
 */
export function drawScoreWhenShown(surface: HTMLElement, api: () => AlphaTabApi | null): void {
  if (typeof ResizeObserver === "undefined") {
    return;
  }
  new ResizeObserver(() => {
    const current = api();
    if (surface.clientWidth > 0 && current?.score && !surface.querySelector(".at-surface")?.childElementCount) {
      current.render();
    }
  }).observe(surface);
}
