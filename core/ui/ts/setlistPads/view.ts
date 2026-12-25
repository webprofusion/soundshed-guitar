/**
 * The setlist banks and pads as markup, for both views of them: the Performance tab's pads
 * (performancePads.ts) and the setlist builder beside Tones → Your Presets
 * (tonesPanel/setlistBuilder.ts), so the builder looks and reads as the pads a player already
 * knows. Every control carries a `data-performance-action`; each view binds its own clicks.
 *
 * The builder draws the bank's configured pad count (4, 6 or 8), each pad with a clear button
 * rather than the save button: a preset is put on a pad by dragging it there. In both, a press on
 * an empty pad puts the preset playing on it.
 */

import { uiState } from "../state.js";
import type { Setlist } from "../types.js";
import { escapeHtml } from "../utils.js";
import { findPresetName, presetForEmptyPad } from "./actions.js";
import { setlistBankLabel } from "./model.js";
import { uiIcon } from "../uiIcon.js";
import { tr, trHtml } from "../i18n.js";

export type SetlistPadsVariant = "performance" | "builder";

export interface SetlistBankViewOptions {
  variant: SetlistPadsVariant;
  padCount: number;
  /** The bank's name is being edited. */
  editing: boolean;
  /** The id of the editor's name field, which the view reads on Save. */
  nameInputId: string;
}

const SAVE_ICON = uiIcon("ui-pad-save");
const CLEAR_ICON = uiIcon("ui-close");

function renderPad(setlist: Setlist, padIndex: number, options: SetlistBankViewOptions): string {
  const slot = setlist.slots[padIndex] ?? null;
  const presetId = slot?.presetId?.trim() ?? "";
  const presetName = presetId ? findPresetName(presetId) : "";
  const active = padIndex === (uiState.setlistCursorIndex ?? 0);
  const empty = !presetId;
  const builder = options.variant === "builder";
  const toAdd = empty ? presetForEmptyPad() : null;
  const sub = empty
    ? (toAdd ? tr("setlist.pressToAdd", { preset: toAdd.name }) : "")
    : active
      ? tr("common.current")
      : (builder ? tr("setlist.dragToMove") : tr("setlist.tapToLoad"));
  const side = empty ? "" : builder
    ? `
        <button
          class="performance-pad-assign-btn performance-pad-clear-btn"
          type="button"
          data-performance-action="clear-setlist-slot"
          data-slot-index="${padIndex}"
          aria-label="${trHtml("setlist.clearPad2", { padIndex: padIndex + 1 })}"
          title="${trHtml("setlist.clearPad3")}"
        >${CLEAR_ICON}</button>`
    : `
        <button
          class="performance-pad-assign-btn"
          type="button"
          data-performance-action="assign-setlist-slot"
          data-slot-index="${padIndex}"
          aria-label="${trHtml("setlist.saveCurrentPresetToPad", { padIndex: padIndex + 1 })}"
          title="${trHtml("setlist.saveCurrentPreset")}"
        >${SAVE_ICON}</button>`;
  return `
      <div class="performance-setlist-pad-wrap" data-slot-index="${padIndex}">
        <button
          class="performance-pad performance-setlist-pad${active && !(builder && empty) ? " is-active" : ""}${empty ? " is-empty" : ""}"
          type="button"
          data-performance-action="setlist-slot"
          data-slot-index="${padIndex}"
          aria-pressed="${active}"
          ${presetName || sub ? `title="${escapeHtml(presetName || sub)}"` : ""}
        >
          <span class="performance-pad-number">${padIndex + 1}</span>
          <span class="performance-pad-main">${empty ? trHtml("common.empty") : escapeHtml(presetName)}</span>
          <span class="performance-pad-sub">${escapeHtml(sub)}</span>
        </button>${side}
      </div>
    `;
}

function renderCurrentBank(setlist: Setlist | null, options: SetlistBankViewOptions): string {
  if (!setlist) {
    return `
      <div class="performance-bank-current">
        <span>${trHtml("common.setlist")}</span>
        <strong>${trHtml("setlist.noSetlistSelected")}</strong>
        <small>${trHtml("setlist.createABankToStart")}</small>
      </div>
    `;
  }
  if (options.editing) {
    return `
      <div class="performance-bank-current performance-bank-editor">
        <div class="performance-bank-editor-fields">
          <label class="performance-bank-editor-field">
            <span>${trHtml("common.name")}</span>
            <input id="${escapeHtml(options.nameInputId)}" type="text" value="${escapeHtml(setlist.name)}" />
          </label>
        </div>
        <div class="performance-bank-editor-actions">
          <button class="performance-bank-inline-btn is-primary" type="button" data-performance-action="save-setlist-edit">${trHtml("common.save")}</button>
          <button class="performance-bank-inline-btn" type="button" data-performance-action="cancel-setlist-edit">${trHtml("common.cancel")}</button>
          <button class="performance-bank-inline-btn is-danger" type="button" data-performance-action="delete-setlist">${trHtml("common.delete")}</button>
        </div>
      </div>
    `;
  }
  const slots = setlist.slots;
  const filled = slots.filter((slot) => slot.presetId?.trim()).length;
  const summary = options.variant === "builder"
    ? (filled ? tr("mixer.presets", { count: filled }) : tr("setlist.dragPresetsOntoThePads"))
    : (slots.length ? tr("setlist.ofPathsVisible", { count: Math.min(options.padCount, slots.length), total: slots.length }) : tr("setlist.noPathsAssigned"));
  return `
      <div class="performance-bank-current">
        <button
          class="performance-bank-inline-action"
          type="button"
          data-performance-action="edit-setlist"
          aria-label="${trHtml("setlist.editCurrentBank")}"
          title="${trHtml("setlist.editBank")}"
        >${trHtml("common.edit")}</button>
        <span>${escapeHtml(setlistBankLabel(setlist))}</span>
        <strong>${escapeHtml(setlist.name)}</strong>
        <small>${escapeHtml(summary)}</small>
      </div>
    `;
}

/** The bank strip (the bank before, this one or its editor, the bank after) and the pads. */
export function renderSetlistBankView(setlist: Setlist | null, options: SetlistBankViewOptions): string {
  const setlists = uiState.setlists ?? [];
  const activeIndex = setlist ? setlists.findIndex((candidate) => candidate.id === setlist.id) : -1;
  const padTotal = options.padCount;
  const gridClass = options.variant === "builder"
    ? "performance-pad-grid performance-pad-grid-builder"
    : tr("setlist.performancePadGridPerformancePad", { padCount: options.padCount });
  const pads = setlist
    ? `<div class="${escapeHtml(gridClass)}">${Array.from({ length: padTotal }, (_, index) => renderPad(setlist, index, options)).join("")}</div>`
    : `
        <div class="performance-pad-empty">
          <strong>${trHtml("setlist.noSetlistSelected")}</strong>
          <span>${options.variant === "builder"
            ? trHtml("setlist.addABankThenDrag")
            : trHtml("setlist.createASetlistInThe")}</span>
        </div>
      `;

  return `
    <section class="performance-pad-mode performance-pad-mode-setlist" aria-label="${trHtml("setlist.setlistPerformancePads")}">
      <div class="performance-bank-strip">
        <button class="performance-bank-btn performance-bank-nav-btn" type="button" data-performance-action="bank-down" aria-label="${trHtml("setlist.previousBank")}" ${activeIndex <= 0 ? "disabled" : ""}>
          ${uiIcon("ui-triangle-down", { className: "performance-bank-arrow" })}
          <small>${activeIndex > 0 ? escapeHtml(setlists[activeIndex - 1]?.name ?? "") : trHtml("setlist.first")}</small>
        </button>
        ${renderCurrentBank(setlist, options)}
        <button class="performance-bank-btn performance-bank-nav-btn" type="button" data-performance-action="bank-up" aria-label="${trHtml("setlist.nextBank")}" ${activeIndex < 0 || activeIndex >= setlists.length - 1 ? "disabled" : ""}>
          ${uiIcon("ui-triangle-up", { className: "performance-bank-arrow" })}
          <small>${activeIndex >= 0 && activeIndex < setlists.length - 1 ? escapeHtml(setlists[activeIndex + 1]?.name ?? "") : trHtml("setlist.last")}</small>
        </button>
      </div>
      ${pads}
    </section>
  `;
}
