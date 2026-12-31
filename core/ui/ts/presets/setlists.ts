/**
 * Setlists: banked slots of presets for live use, and the cursor the host moves through them.
 * Each edit is made by the engine, asked for by name (createSetlist, updateSetlist, deleteSetlist,
 * addSetlistSlot, setSetlistSlot, moveSetlistSlot, swapSetlistSlots, removeSetlistSlot); the local copy changes at
 * once and the engine's setlists reply confirms it.
 *
 * The UI for building and playing setlists lives in setlistPads/ (shared by Performance Pads and
 * Tones â†’ Your Presets).
 */

import { generateResourceId } from "../archiveUtils.js";
import { postMessage } from "../bridge.js";
import { showNotification } from "../notifications.js";
import { uiState } from "../state.js";
import { confirmDiscardPresetEdits } from "../unsavedChanges.js";
import { setPresetLoadingId } from "../presetLibraryStore.js";
import type { Setlist } from "../types.js";
import { renderActivePreset } from "./filter.js";
import { tr } from "../i18n.js";

export function normalizeSetlistName(name: string): string {
  return name.trim();
}

export function ensureSetlists(): void {
  const stored = uiState.setlists ?? [];
  uiState.activeSetlistId = uiState.activeSetlistId || (stored[0]?.id ?? null);
}

/**
 * Makes a setlist the active one, its cursor on the first slot, as a bank select does. The
 * engine stores the choice (`selectSetlist`) and answers with "setlistCursorChanged"; the
 * setlists themselves are not re-sent.
 */
export function setActiveSetlist(id: string): void {
  uiState.activeSetlistId = id;
  uiState.setlistCursorIndex = 0;
  postMessage({ type: "selectSetlist", setlistId: id });
}

export function applySetlistsFromBackend(setlists: Setlist[], activeSetlistId?: string | null, cursorIndex?: number): void {
  uiState.setlists = Array.isArray(setlists) ? setlists : [];
  uiState.activeSetlistId = activeSetlistId ?? (uiState.setlists[0]?.id ?? null);
  uiState.setlistCursorIndex = cursorIndex ?? uiState.setlistCursorIndex;
}

export function applySetlistCursorFromBackend(cursorIndex: number, presetId?: string, activeSetlistId?: string): void {
  if (typeof activeSetlistId === "string" && activeSetlistId && activeSetlistId !== uiState.activeSetlistId) {
    uiState.activeSetlistId = activeSetlistId;
  }
  uiState.setlistCursorIndex = cursorIndex;
  // The backend applies the slot's preset itself and reports it via "presetLoaded";
  // loading it again from here would race that swap and leave both presets in the mixer.
  // A step onto the preset already playing loads nothing, so no "presetLoaded" follows to
  // end the loading state; the cursor report is the last word.
  if (presetId && uiState.presetLoadingId === presetId && uiState.activePresetId === presetId) {
    setPresetLoadingId(null);
    renderActivePreset();
  }
}

/**
 * Mirrors the backend: a setlist step onto the preset already playing on its own keeps it
 * as it is, so no load follows and no loading state should be shown for it.
 */
export function isOnlyPlayingPreset(presetId: string): boolean {
  return uiState.activePresetId === presetId && (uiState.mixer?.activePresetIds ?? []).every((id) => id === presetId);
}

export async function selectSetlistSlot(index: number): Promise<void> {
  const activeSetlist = findSetlistById(uiState.activeSetlistId);
  if (!activeSetlist || index < 0 || index >= activeSetlist.slots.length) return;
  const presetId = activeSetlist.slots[index].presetId;
  if (!presetId) return;
  const reloads = !isOnlyPlayingPreset(presetId);
  if (reloads && !(await confirmDiscardPresetEdits())) return;
  uiState.setlistCursorIndex = index;
  // "setSetlistCursor" is the single switch verb â€” the backend moves the cursor *and* swaps
  // the preset in, matching what a footswitch or MIDI program change does.
  postMessage({ type: "setSetlistCursor", cursorIndex: index });
  if (reloads) {
    setPresetLoadingId(presetId);
  }
  renderActivePreset();
}

export function findSetlistById(id: string | null | undefined): Setlist | undefined {
  if (!id) {
    return undefined;
  }
  return (uiState.setlists ?? []).find((setlist) => setlist.id === id);
}

export function isBankAvailable(bank: number, excludeId?: string): boolean {
  return !(uiState.setlists ?? []).some((setlist) => setlist.bank === bank && setlist.id !== excludeId);
}

export function createSetlist(name: string, bank?: number | null): Setlist | null {
  const trimmed = normalizeSetlistName(name);
  if (!trimmed) {
    showNotification(tr("setlist.setlistNameRequired"), tr("setlist.enterASetlistName"));
    return null;
  }
  if (typeof bank === "number" && !isBankAvailable(bank)) {
    showNotification(tr("setlist.bankAlreadyUsed"), tr("setlist.onlyOneSetlistCanUse"));
    return null;
  }

  const newSetlist: Setlist = {
    id: generateResourceId(trimmed),
    name: trimmed,
    bank: typeof bank === "number" ? bank : null,
    slots: [],
  };
  uiState.setlists = uiState.setlists ?? [];
  uiState.setlists.push(newSetlist);
  uiState.activeSetlistId = newSetlist.id;
  uiState.setlistCursorIndex = 0;
  // The engine stores it and makes it active; its setlists reply confirms what is drawn now.
  postMessage({ type: "createSetlist", id: newSetlist.id, name: trimmed, bank: newSetlist.bank ?? null });
  return newSetlist;
}

export function addPresetToSetlist(presetId: string): void {
  const setlist = findSetlistById(uiState.activeSetlistId);
  if (!setlist) {
    return;
  }
  setlist.slots.push({ presetId });
  postMessage({ type: "addSetlistSlot", setlistId: setlist.id, presetId });
}

export function assignPresetToActiveSetlistSlot(slotIndex: number, presetId: string): boolean {
  const setlist = findSetlistById(uiState.activeSetlistId);
  if (!setlist || slotIndex < 0 || !presetId.trim()) {
    return false;
  }

  while (setlist.slots.length <= slotIndex) {
    setlist.slots.push({ presetId: "" });
  }

  setlist.slots[slotIndex] = { presetId };
  postMessage({ type: "setSetlistSlot", setlistId: setlist.id, index: slotIndex, presetId });
  return true;
}

export function clearActiveSetlistSlot(slotIndex: number): boolean {
  const setlist = findSetlistById(uiState.activeSetlistId);
  if (!setlist || slotIndex < 0 || slotIndex >= setlist.slots.length) {
    return false;
  }
  setlist.slots[slotIndex] = { presetId: "" };
  postMessage({ type: "setSetlistSlot", setlistId: setlist.id, index: slotIndex, presetId: "" });
  return true;
}

export function updateActiveSetlistDetails(name: string, bank?: number | null): boolean {
  const setlist = findSetlistById(uiState.activeSetlistId);
  if (!setlist) {
    showNotification(tr("setlist.noSetlistSelected"), tr("setlist.selectASetlistBeforeEditing"));
    return false;
  }

  const trimmed = normalizeSetlistName(name);
  if (!trimmed) {
    showNotification(tr("setlist.setlistNameRequired"), tr("setlist.enterASetlistName"));
    return false;
  }
  if (typeof bank === "number" && (!Number.isFinite(bank) || bank < 0)) {
    showNotification(tr("setlist.invalidBank"), tr("setlist.bankMustBeANon"));
    return false;
  }
  if (typeof bank === "number" && !isBankAvailable(bank, setlist.id)) {
    showNotification(tr("setlist.bankAlreadyUsed"), tr("setlist.onlyOneSetlistCanUse"));
    return false;
  }

  setlist.name = trimmed;
  setlist.bank = typeof bank === "number" ? bank : null;
  postMessage({ type: "updateSetlist", setlistId: setlist.id, name: trimmed, bank: setlist.bank });
  return true;
}

export function deleteActiveSetlist(): boolean {
  const setlists = uiState.setlists ?? [];
  const activeIndex = setlists.findIndex((setlist) => setlist.id === uiState.activeSetlistId);
  if (activeIndex < 0) {
    showNotification(tr("setlist.noSetlistSelected"), tr("setlist.selectASetlistBeforeDeleting"));
    return false;
  }

  const [deleted] = setlists.splice(activeIndex, 1);
  const nextActive = setlists[activeIndex] ?? setlists[activeIndex - 1] ?? null;
  uiState.activeSetlistId = nextActive?.id ?? null;
  uiState.setlistCursorIndex = 0;
  postMessage({ type: "deleteSetlist", setlistId: deleted.id });
  return true;
}

export function moveSetlistSlot(fromIndex: number, toIndex: number): void {
  const setlist = findSetlistById(uiState.activeSetlistId);
  if (!setlist) {
    return;
  }
  if (fromIndex < 0 || toIndex < 0 || fromIndex >= setlist.slots.length || toIndex >= setlist.slots.length) {
    return;
  }
  if (fromIndex === toIndex) {
    return;
  }
  const [slot] = setlist.slots.splice(fromIndex, 1);
  setlist.slots.splice(toIndex, 0, slot);
  // The cursor stays on the slot it was on: the engine steps from it, so a footswitch
  // "next" after the move must still land on the slot after the one playing.
  const cursor = uiState.setlistCursorIndex ?? 0;
  if (cursor === fromIndex) {
    uiState.setlistCursorIndex = toIndex;
  } else if (fromIndex < cursor && cursor <= toIndex) {
    uiState.setlistCursorIndex = cursor - 1;
  } else if (toIndex <= cursor && cursor < fromIndex) {
    uiState.setlistCursorIndex = cursor + 1;
  }
  postMessage({ type: "moveSetlistSlot", setlistId: setlist.id, fromIndex, toIndex });
}

/** Two pads trade presets. Either may be empty or past the end, as the engine's swapSetlistSlots. */
export function swapSetlistSlots(fromIndex: number, toIndex: number): boolean {
  const setlist = findSetlistById(uiState.activeSetlistId);
  if (!setlist || fromIndex < 0 || toIndex < 0 || fromIndex === toIndex || Math.min(fromIndex, toIndex) >= setlist.slots.length) {
    return false;
  }
  while (setlist.slots.length <= Math.max(fromIndex, toIndex)) {
    setlist.slots.push({ presetId: "" });
  }
  const { slots } = setlist;
  [slots[fromIndex], slots[toIndex]] = [slots[toIndex], slots[fromIndex]];
  // The cursor goes with its preset, so the pad playing is still the one marked.
  const cursor = uiState.setlistCursorIndex ?? 0;
  if (cursor === fromIndex) {
    uiState.setlistCursorIndex = toIndex;
  } else if (cursor === toIndex) {
    uiState.setlistCursorIndex = fromIndex;
  }
  postMessage({ type: "swapSetlistSlots", setlistId: setlist.id, fromIndex, toIndex });
  return true;
}

export function removeSetlistSlot(index: number): void {
  const setlist = findSetlistById(uiState.activeSetlistId);
  if (!setlist) {
    return;
  }
  setlist.slots.splice(index, 1);
  const cursor = uiState.setlistCursorIndex ?? 0;
  if (index < cursor) {
    uiState.setlistCursorIndex = cursor - 1;
  } else if (index === cursor) {
    uiState.setlistCursorIndex = Math.max(0, Math.min(cursor, setlist.slots.length - 1));
  }
  postMessage({ type: "removeSetlistSlot", setlistId: setlist.id, index });
}
