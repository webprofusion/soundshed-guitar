/**
 * What the setlist banks and pads do, for every view that draws them: the Performance tab's pads
 * (performancePads.ts) and the setlist builder beside Tones → Your Presets
 * (tonesPanel/setlistBuilder.ts). Each edit is the preset library's (presets/setlists.ts), which
 * asks the engine and changes the local copy at once; the views are then redrawn together, so a
 * pad filled in one is filled in the other.
 */

import { getAppSetting, updateAppSetting } from "../appSettingsStore.js";
import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { setPresetLoadingId } from "../presetLibraryStore.js";
import {
  assignPresetToActiveSetlistSlot,
  clearActiveSetlistSlot,
  createSetlist,
  deleteActiveSetlist,
  isOnlyPlayingPreset,
  moveSetlistSlot,
  setActiveSetlist,
  updateActiveSetlistDetails,
} from "../presets.js";
import { uiState } from "../state.js";
import type { Setlist } from "../types.js";
import { defaultSetlistName, firstEmptySlot, nextSetlistBank, pickActiveSetlist, planPadMove, slotPresetId } from "./model.js";
import { AppSetting } from "../generated/appConfig.js";
import { tr } from "../i18n.js";
import { confirmDiscardPresetEdits } from "../unsavedChanges.js";

const views = new Set<() => void>();

/** A view of the pads registers its redraw once; every edit made here redraws them all. */
export function registerSetlistPadsView(render: () => void): void {
  views.add(render);
}

export function renderSetlistPadsViews(): void {
  views.forEach((render) => render());
}

export const SETLIST_PAD_COUNTS = [4, 6, 8] as const;

/**
 * How many pads a bank has (performancePads.padCount, which Nano Q shares). The Performance tab
 * owns the setting and supplies it here at start-up, so the builder's picker and the tab's are
 * one setting; before that, the stored value is read.
 */
let padCountAccess: { get: () => number; set: (count: number) => void } = {
  get: () => {
    const stored = getAppSetting(AppSetting.performancePadsPadCount);
    return SETLIST_PAD_COUNTS.includes(stored as 4 | 6 | 8) ? stored as number : 8;
  },
  set: (count) => updateAppSetting(AppSetting.performancePadsPadCount, count),
};

export function provideSetlistPadCount(get: () => number, set: (count: number) => void): void {
  padCountAccess = { get, set };
}

export function getSetlistPadCount(): number {
  return padCountAccess.get();
}

/** Sets the pad count, and redraws every view of the pads. */
export function setSetlistPadCount(count: number): void {
  if (SETLIST_PAD_COUNTS.includes(count as 4 | 6 | 8) && count !== padCountAccess.get()) {
    padCountAccess.set(count);
    renderSetlistPadsViews();
  }
}

export function getActiveSetlist(): Setlist | null {
  return pickActiveSetlist(uiState.setlists ?? [], uiState.activeSetlistId);
}

export function findPresetName(presetId: string): string {
  return uiState.presetCache.get(presetId)?.name
    ?? uiState.presets.find((preset) => preset.id === presetId)?.name
    ?? presetId;
}

/** Makes `id` the bank on show, its first pad the cursor. */
export function selectSetlistBank(id: string): void {
  if (id && id !== uiState.activeSetlistId) {
    setActiveSetlist(id);
  }
  renderSetlistPadsViews();
}

/** Steps to the bank before (-1) or after (1). */
export function changeSetlistBank(delta: number): void {
  const setlists = uiState.setlists ?? [];
  if (!setlists.length) {
    showNotification(tr("setlist.noSetlists"), tr("setlist.createASetlistBeforeUsing"));
    return;
  }
  const active = getActiveSetlist();
  const currentIndex = Math.max(0, setlists.findIndex((setlist) => setlist.id === active?.id));
  const nextIndex = Math.max(0, Math.min(setlists.length - 1, currentIndex + delta));
  if (nextIndex === currentIndex) {
    showNotification(delta > 0 ? tr("setlist.lastBank") : tr("setlist.firstBank"));
    return;
  }
  selectSetlistBank(setlists[nextIndex].id);
}

/** Makes the next bank ("Setlist N", the next free number) and shows it. */
export function addSetlistBank(): Setlist | null {
  const bank = nextSetlistBank(uiState.setlists ?? []);
  const created = createSetlist(defaultSetlistName(bank), bank);
  renderSetlistPadsViews();
  return created;
}

/** Renames the bank on show. Its number stays; one without takes the next free one. */
export function renameActiveSetlistBank(name: string): boolean {
  const setlist = getActiveSetlist();
  const bank = typeof setlist?.bank === "number"
    ? setlist.bank
    : nextSetlistBank((uiState.setlists ?? []).filter((candidate) => candidate.id !== setlist?.id));
  if (!updateActiveSetlistDetails(name, bank)) {
    return false;
  }
  renderSetlistPadsViews();
  return true;
}

export async function deleteActiveSetlistBankWithConfirm(): Promise<boolean> {
  const setlist = getActiveSetlist();
  if (!setlist) {
    showNotification(tr("setlist.noSetlistSelected"), tr("setlist.createASetlistBeforeDeleting"));
    return false;
  }
  if (!(await showConfirm(tr("common.delete4", { name: setlist.name }), tr("setlist.deleteSetlist"), { ok: tr("common.delete"), danger: true }))) {
    return false;
  }
  if (!deleteActiveSetlist()) {
    return false;
  }
  renderSetlistPadsViews();
  return true;
}

/**
 * The preset a press puts on an empty pad: the one playing, when it is one a pad can load again.
 * A preset never saved, a preview and a pack's preset are not in the library.
 */
export function presetForEmptyPad(): { id: string; name: string } | null {
  const id = uiState.activePresetId?.trim() ?? "";
  if (!id || uiState.activePresetIsNew || !uiState.presets.some((preset) => preset.id === id)) {
    return null;
  }
  return { id, name: findPresetName(id) };
}

/** Puts the preset playing on an empty pad. The message offers to take it off again. */
function fillEmptyPad(setlist: Setlist, index: number): void {
  const preset = presetForEmptyPad();
  if (!preset) {
    showNotification(tr("setlist.saveAPresetThenPress"));
    return;
  }
  if (!assignPresetToActiveSetlistSlot(index, preset.id)) {
    showNotification(tr("setlist.assignFailed"), tr("setlist.couldNotUpdateTheActive"));
    return;
  }
  showNotification(tr("setlist.pad", { draftPadIndex: index + 1, label: preset.name }), "", {
    label: tr("common.undo"),
    run: () => {
      // Another bank is on show, or the pad has been given something else: there is nothing of ours to undo.
      const current = getActiveSetlist();
      if (current?.id === setlist.id && slotPresetId(current, index) === preset.id) {
        void clearSetlistPad(index, { confirm: false });
      }
    },
  });
  renderSetlistPadsViews();
}

/**
 * Plays a pad's preset, as a footswitch would, but asks before it drops unsaved changes. A press on
 * an empty pad puts the preset playing on it.
 */
export async function selectSetlistPad(index: number): Promise<void> {
  const setlist = getActiveSetlist();
  const presetId = slotPresetId(setlist, index);
  if (!setlist) {
    showNotification(tr("setlist.noSetlistSelected"), tr("setlist.createOrSelectASetlist"));
    return;
  }
  if (!presetId) {
    fillEmptyPad(setlist, index);
    return;
  }
  // A pad for the preset already playing loads nothing, so it drops nothing either.
  const reloads = !isOnlyPlayingPreset(presetId);
  if (reloads && !(await confirmDiscardPresetEdits())) {
    return;
  }
  uiState.setlistCursorIndex = index;
  // The backend switches the preset off this one message and reports it with "presetLoaded",
  // which re-renders the pads. Loading it from here as well rebuilt the whole DSP graph a
  // second time and doubled the switch time.
  if (reloads) {
    setPresetLoadingId(presetId);
  }
  postMessage({ type: "setSetlistCursor", cursorIndex: index });
  renderSetlistPadsViews();
}

/** Assign a preset to a pad of the active setlist, asking first when it would replace a different one. */
export async function assignSetlistSlot(index: number, presetId: string): Promise<void> {
  const setlist = getActiveSetlist();
  if (!setlist) {
    showNotification(tr("setlist.noSetlistSelected"), tr("setlist.createOrSelectASetlist"));
    return;
  }
  if (!presetId) {
    showNotification(tr("presets.noPresetSelected"), tr("setlist.chooseAPresetInThe"));
    return;
  }

  const existingPresetId = slotPresetId(setlist, index);
  if (existingPresetId === presetId) {
    showNotification(tr("setlist.pathUnchanged"), tr("setlist.padAlreadyUses", { index: index + 1, presetId: findPresetName(presetId) }));
    return;
  }

  if (existingPresetId) {
    const confirmed = await showConfirm(
      tr("setlist.replacePadFromTo", { index: index + 1, existingPresetId: findPresetName(existingPresetId), presetId: findPresetName(presetId) }),
      tr("setlist.replaceSetlistPath"),
      { ok: tr("common.replace2") },
    );
    if (!confirmed) {
      return;
    }
  }

  if (!assignPresetToActiveSetlistSlot(index, presetId)) {
    showNotification(tr("setlist.assignFailed"), tr("setlist.couldNotUpdateTheActive"));
    return;
  }

  showNotification(tr("setlist.pathSaved"), tr("setlist.pad", { draftPadIndex: index + 1, label: findPresetName(presetId) }));
  renderSetlistPadsViews();
}

/**
 * A preset dropped on the bank rather than a pad: onto the first empty pad, a new bank made
 * for it when there is none yet.
 */
export function addPresetToSetlistBank(presetId: string): void {
  if (!presetId) {
    return;
  }
  if (!getActiveSetlist() && !addSetlistBank()) {
    return;
  }
  const index = firstEmptySlot(getActiveSetlist());
  const padCount = getSetlistPadCount();
  void assignSetlistSlot(index, presetId).then(() => {
    // Every pad on show is taken, so the path lands past them, where no pad shows it.
    if (index >= padCount && slotPresetId(getActiveSetlist(), index) === presetId) {
      showNotification(tr("setlist.allPadsInUse"), tr("setlist.addedAsPathShowMore", { index: index + 1 }));
    }
  });
}

/** Empties a pad. `confirm` asks first, as the Performance tab's Delete key does. */
export async function clearSetlistPad(index: number, options: { confirm?: boolean } = {}): Promise<void> {
  const presetId = slotPresetId(getActiveSetlist(), index);
  if (!presetId) {
    return;
  }
  if (options.confirm !== false) {
    const confirmed = await showConfirm(
      tr("setlist.clearPadAssignmentFor", { index: index + 1, presetId: findPresetName(presetId) }),
      tr("setlist.clearPadAssignment"),
      { ok: tr("setlist.clearPad3") },
    );
    if (!confirmed) {
      return;
    }
  }
  if (!clearActiveSetlistSlot(index)) {
    showNotification(tr("setlist.clearFailed"), tr("setlist.couldNotClearTheSelected"));
    return;
  }
  showNotification(tr("setlist.assignmentCleared"), tr("setlist.padIsNowEmpty", { index: index + 1 }));
  renderSetlistPadsViews();
}

/** Pad `from` dragged onto pad `to` (model.ts's planPadMove says what that does). */
export function moveSetlistPad(from: number, to: number): void {
  const plan = planPadMove(getActiveSetlist(), from, to);
  if (plan.kind === "move") {
    moveSetlistSlot(plan.from, plan.to);
  } else if (plan.kind === "place") {
    assignPresetToActiveSetlistSlot(plan.to, plan.presetId);
    clearActiveSetlistSlot(plan.from);
  } else {
    return;
  }
  renderSetlistPadsViews();
}
