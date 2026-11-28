/**
 * The setlist banks and pads, worked out from plain data: which setlist is the bank, what a
 * bank is called, the number the next one takes, how many pads the builder draws, and what a
 * pad dragged onto another does. Shared by the Performance tab's pads (performancePads.ts) and
 * the setlist builder beside Tones → Your Presets (tonesPanel/setlistBuilder.ts).
 */

import type { Setlist } from "../types.js";

/** The bank on show: the active setlist, else the first. */
export function pickActiveSetlist(setlists: Setlist[], activeId: string | null | undefined): Setlist | null {
  return setlists.find((setlist) => setlist.id === activeId) ?? setlists[0] ?? null;
}

export function setlistBankLabel(setlist: Setlist | null): string {
  if (!setlist) {
    return "No bank";
  }
  return typeof setlist.bank === "number" ? `Bank ${setlist.bank}` : "Unassigned bank";
}

/** One past the highest bank number in use; 1 when none has one. */
export function nextSetlistBank(setlists: Setlist[]): number {
  const used = setlists
    .map((setlist) => setlist.bank)
    .filter((bank): bank is number => typeof bank === "number" && Number.isFinite(bank));
  return used.length ? Math.max(...used) + 1 : 1;
}

export function defaultSetlistName(bank: number): string {
  return `Bank ${bank}`;
}

/** The slot's preset, "" for an empty pad or one past the setlist's end. */
export function slotPresetId(setlist: Setlist | null, index: number): string {
  return setlist?.slots[index]?.presetId?.trim() ?? "";
}

/**
 * How many pads the builder draws: the pad count at least, and every slot the setlist holds
 * with one empty pad after the last that has a preset, so a setlist longer than a bank of pads
 * is all on show and can always grow.
 */
export function builderPadCount(setlist: Setlist | null, padCount: number): number {
  const slots = setlist?.slots ?? [];
  let lastFilled = -1;
  slots.forEach((slot, index) => {
    if (slot.presetId?.trim()) {
      lastFilled = index;
    }
  });
  return Math.max(padCount, lastFilled + 2);
}

/** Where a preset dropped on the bank (not on a pad) goes: the first empty pad, else the end. */
export function firstEmptySlot(setlist: Setlist | null): number {
  const slots = setlist?.slots ?? [];
  const empty = slots.findIndex((slot) => !slot.presetId?.trim());
  return empty >= 0 ? empty : slots.length;
}

export type PadMove =
  /** Onto a pad with a preset: the setlist's order changes, as a slot dragged in the setlist editor. */
  | { kind: "move"; from: number; to: number }
  /** Onto an empty pad: it goes there and the pad it left is emptied. */
  | { kind: "place"; from: number; to: number; presetId: string }
  | { kind: "none" };

/** What dragging pad `from` onto pad `to` does. */
export function planPadMove(setlist: Setlist | null, from: number, to: number): PadMove {
  const presetId = slotPresetId(setlist, from);
  if (!setlist || from === to || from < 0 || to < 0 || !presetId) {
    return { kind: "none" };
  }
  if (slotPresetId(setlist, to)) {
    return { kind: "move", from, to };
  }
  return { kind: "place", from, to, presetId };
}
