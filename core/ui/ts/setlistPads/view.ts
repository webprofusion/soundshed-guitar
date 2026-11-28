/**
 * The setlist banks and pads as markup, for both views of them: the Performance tab's pads
 * (performancePads.ts) and the setlist builder beside Tones → Your Presets
 * (tonesPanel/setlistBuilder.ts), so the builder looks and reads as the pads a player already
 * knows. Every control carries a `data-performance-action`; each view binds its own clicks.
 *
 * The builder draws every slot the setlist holds and one empty pad after them (model.ts's
 * builderPadCount), each pad with a clear button rather than the save button: a preset is put on
 * a pad by dragging it there.
 */

import { uiState } from "../state.js";
import type { Setlist } from "../types.js";
import { escapeHtml } from "../utils.js";
import { findPresetName } from "./actions.js";
import { builderPadCount, setlistBankLabel } from "./model.js";

export type SetlistPadsVariant = "performance" | "builder";

export interface SetlistBankViewOptions {
  variant: SetlistPadsVariant;
  padCount: number;
  /** The bank's name is being edited. */
  editing: boolean;
  /** The id of the editor's name field, which the view reads on Save. */
  nameInputId: string;
}

const SAVE_ICON = `<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M6 4h9l3 3v13H6zM9 4v5h6M9 16h6" /></svg>`;
const CLEAR_ICON = `<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M7 7l10 10M17 7L7 17" /></svg>`;

function renderPad(setlist: Setlist, padIndex: number, options: SetlistBankViewOptions): string {
  const slot = setlist.slots[padIndex] ?? null;
  const presetId = slot?.presetId?.trim() ?? "";
  const presetName = presetId ? findPresetName(presetId) : "";
  const active = padIndex === (uiState.setlistCursorIndex ?? 0);
  const empty = !presetId;
  const builder = options.variant === "builder";
  const sub = active && !empty
    ? "Current"
    : empty
      ? (builder ? "Drop a preset" : "Assign in setlist")
      : (builder ? "Drag to move" : "Tap to load");
  const side = builder
    ? (empty ? "" : `
        <button
          class="performance-pad-assign-btn performance-pad-clear-btn"
          type="button"
          data-performance-action="clear-setlist-slot"
          data-slot-index="${padIndex}"
          aria-label="Clear pad ${padIndex + 1}"
          title="Clear pad"
        >${CLEAR_ICON}</button>`)
    : `
        <button
          class="performance-pad-assign-btn"
          type="button"
          data-performance-action="assign-setlist-slot"
          data-slot-index="${padIndex}"
          aria-label="Save current preset to pad ${padIndex + 1}"
          title="Save current preset"
        >${SAVE_ICON}</button>`;
  return `
      <div class="performance-setlist-pad-wrap" data-slot-index="${padIndex}">
        <button
          class="performance-pad performance-setlist-pad${active && !(builder && empty) ? " is-active" : ""}${empty ? " is-empty" : ""}"
          type="button"
          data-performance-action="setlist-slot"
          data-slot-index="${padIndex}"
          aria-pressed="${active}"
          ${empty ? "aria-disabled=\"true\"" : ""}
          ${presetName ? `title="${escapeHtml(presetName)}"` : ""}
        >
          <span class="performance-pad-number">${padIndex + 1}</span>
          <span class="performance-pad-main">${empty ? "Empty Path" : escapeHtml(presetName)}</span>
          <span class="performance-pad-sub">${sub}</span>
        </button>${side}
      </div>
    `;
}

function renderCurrentBank(setlist: Setlist | null, options: SetlistBankViewOptions): string {
  if (!setlist) {
    return `
      <div class="performance-bank-current">
        <span>No bank</span>
        <strong>No setlist selected</strong>
        <small>Create a bank to start assigning paths.</small>
      </div>
    `;
  }
  if (options.editing) {
    return `
      <div class="performance-bank-current performance-bank-editor">
        <div class="performance-bank-editor-fields">
          <label class="performance-bank-editor-field">
            <span>Name</span>
            <input id="${escapeHtml(options.nameInputId)}" type="text" value="${escapeHtml(setlist.name)}" />
          </label>
        </div>
        <div class="performance-bank-editor-actions">
          <button class="performance-bank-inline-btn is-primary" type="button" data-performance-action="save-setlist-edit">Save</button>
          <button class="performance-bank-inline-btn" type="button" data-performance-action="cancel-setlist-edit">Cancel</button>
          <button class="performance-bank-inline-btn is-danger" type="button" data-performance-action="delete-setlist">Delete</button>
        </div>
      </div>
    `;
  }
  const slots = setlist.slots;
  const filled = slots.filter((slot) => slot.presetId?.trim()).length;
  const summary = options.variant === "builder"
    ? (filled ? `${filled} ${filled === 1 ? "preset" : "presets"}` : "Drag presets onto the pads")
    : (slots.length ? `${Math.min(options.padCount, slots.length)} of ${slots.length} paths visible` : "No paths assigned");
  return `
      <div class="performance-bank-current">
        <button
          class="performance-bank-inline-action"
          type="button"
          data-performance-action="edit-setlist"
          aria-label="Edit current bank"
          title="Edit bank"
        >Edit</button>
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
  const padTotal = options.variant === "builder" ? builderPadCount(setlist, options.padCount) : options.padCount;
  const gridClass = options.variant === "builder"
    ? "performance-pad-grid performance-pad-grid-builder"
    : `performance-pad-grid performance-pad-grid-${options.padCount}`;
  const pads = setlist
    ? `<div class="${escapeHtml(gridClass)}">${Array.from({ length: padTotal }, (_, index) => renderPad(setlist, index, options)).join("")}</div>`
    : `
        <div class="performance-pad-empty">
          <strong>No setlist selected</strong>
          <span>${options.variant === "builder"
            ? "Add a bank, then drag presets onto its pads."
            : "Create a setlist in the preset library, then return here for live path selection."}</span>
        </div>
      `;

  return `
    <section class="performance-pad-mode performance-pad-mode-setlist" aria-label="Setlist performance pads">
      <div class="performance-bank-strip">
        <button class="performance-bank-btn performance-bank-nav-btn" type="button" data-performance-action="bank-down" aria-label="Previous bank" ${activeIndex <= 0 ? "disabled" : ""}>
          <svg class="performance-bank-arrow" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><polygon points="12,18 2,6 22,6"/></svg>
          <small>${activeIndex > 0 ? escapeHtml(setlists[activeIndex - 1]?.name ?? "") : "First"}</small>
        </button>
        ${renderCurrentBank(setlist, options)}
        <button class="performance-bank-btn performance-bank-nav-btn" type="button" data-performance-action="bank-up" aria-label="Next bank" ${activeIndex < 0 || activeIndex >= setlists.length - 1 ? "disabled" : ""}>
          <svg class="performance-bank-arrow" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><polygon points="12,6 22,18 2,18"/></svg>
          <small>${activeIndex >= 0 && activeIndex < setlists.length - 1 ? escapeHtml(setlists[activeIndex + 1]?.name ?? "") : "Last"}</small>
        </button>
      </div>
      ${pads}
    </section>
  `;
}
