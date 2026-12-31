/**
 * Tones → Your Presets: the setlist builder down the right of the cards. It is the Performance
 * tab's setlist banks and pads (setlistPads/view.ts), so building a setlist here looks like
 * playing it there, with what building needs added:
 *
 * - a card dragged onto a pad goes on that pad (asking first when it replaces another), and one
 *   dropped elsewhere on the panel goes on the first empty pad;
 * - a pad dragged onto a pad with a preset moves it there in the setlist's order, and onto an
 *   empty pad puts it there (setlistPads/model.ts's planPadMove);
 * - the bank shows its configured pad count (4, 6 or 8); a pad's × empties it; a tap plays it,
 *   as on the Performance tab;
 * - the banks: step, jump to any, add, rename and delete, and the pad count (shared with the
 *   Performance tab and Nano Q).
 *
 * The toolbar's Setlist button shows and hides it (tones.local.setlistPanel, which Nano Q shares).
 */

import { getAppSetting, updateAppSetting } from "../appSettingsStore.js";
import { isCompactPhone } from "../compactMode.js";
import { TOUCH_DRAG_HOLD_MS, beginPointerDrag, type PointerDragTarget } from "../pointerDrag.js";
import { registerPresetDropZone } from "../presets/drag.js";
import {
  addPresetToSetlistBank,
  addSetlistBank,
  assignSetlistSlot,
  changeSetlistBank,
  clearSetlistPad,
  deleteActiveSetlistBankWithConfirm,
  getActiveSetlist,
  getSetlistPadCount,
  moveSetlistPad,
  registerSetlistPadsView,
  renameActiveSetlistBank,
  selectSetlistBank,
  selectSetlistPad,
  setSetlistPadCount,
} from "../setlistPads/actions.js";
import { SETLIST_PAD_COUNTS, setlistBankLabel } from "../setlistPads/model.js";
import { renderSetlistBankView } from "../setlistPads/view.js";
import { uiState } from "../state.js";
import { escapeHtml } from "../utils.js";
import { AppSetting } from "../generated/appConfig.js";
import { tr, trHtml } from "../i18n.js";

export const SETLIST_PANEL_SETTING = AppSetting.tonesLocalSetlistPanel;

const NAME_INPUT_ID = "tones-setlist-name";

/** The builder's help line; Nano Q's TonesSetlist.cpp says the same. */
export const SETLIST_BUILDER_HINT =
  tr("setlist.dragPresetsFromTheList");

let root: HTMLElement | null = null;
let drawnMarkup = "";
let editingSetlistId: string | null = null;

function byId<T extends HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

/** A phone has no room for it beside the list, so there it starts closed and is not remembered. */
let shownOnPhone = false;

export function isSetlistPanelShown(): boolean {
  if (isCompactPhone()) return shownOnPhone;
  return getAppSetting(SETLIST_PANEL_SETTING) !== false;
}

function syncPanelVisibility(): void {
  const shown = isSetlistPanelShown();
  byId("tones-local-shell")?.classList.toggle("has-setlist", shown);
  if (root) {
    root.hidden = !shown;
  }
  const toggle = byId("tones-local-setlist-toggle");
  toggle?.classList.toggle("active", shown);
  toggle?.setAttribute("aria-pressed", String(shown));
}

function renderHeader(): string {
  const setlists = uiState.setlists ?? [];
  const active = getActiveSetlist();
  const padCount = getSetlistPadCount();
  const bankOptions = setlists
    .map((setlist) => {
      const label = `${setlistBankLabel(setlist)} · ${setlist.name}`;
      return `<option value="${escapeHtml(setlist.id)}"${setlist.id === active?.id ? " selected" : ""}>${escapeHtml(label)}</option>`;
    })
    .join("");
  return `
    <header class="tones-setlist-header">
      <div class="tones-setlist-title">
        <h3>${trHtml("common.setlist")}</h3>
        <button class="performance-header-action" type="button" data-performance-action="add-setlist">${trHtml("setlist.addBank")}</button>
      </div>
      <div class="tones-setlist-controls">
        ${setlists.length > 1 ? `<select class="themed-select tones-setlist-bank" data-setlist-builder="bank" aria-label="${trHtml("common.bank2")}">${bankOptions}</select>` : ""}
        <label class="performance-pad-count">
          <span>${trHtml("setlist.pads")}</span>
          <select class="themed-select" data-setlist-builder="pads" aria-label="${trHtml("setlist.padsPerBank")}">
            ${SETLIST_PAD_COUNTS.map((count) => `<option value="${count}"${count === padCount ? " selected" : ""}>${count}</option>`).join("")}
          </select>
        </label>
      </div>
      <p class="tones-setlist-hint">${escapeHtml(SETLIST_BUILDER_HINT)}</p>
    </header>
  `;
}

/** Redraws the builder: a preset renamed, loaded or deleted changes its pads. */
export function refreshSetlistBuilder(): void {
  if (root) {
    renderSetlistBuilder();
  }
}

function renderSetlistBuilder(): void {
  syncPanelVisibility();
  if (!root || root.hidden) {
    return;
  }
  const setlist = getActiveSetlist();
  if (editingSetlistId && editingSetlistId !== setlist?.id) {
    editingSetlistId = null;
  }
  const markup = `
    ${renderHeader()}
    <div class="tones-setlist-body">
      ${renderSetlistBankView(setlist, {
        variant: "builder",
        padCount: getSetlistPadCount(),
        editing: Boolean(setlist && editingSetlistId === setlist.id),
        nameInputId: NAME_INPUT_ID,
      })}
    </div>
  `;
  // It is asked to redraw with the preset list, on every letter of a search.
  if (markup === drawnMarkup) {
    return;
  }
  drawnMarkup = markup;

  // A redraw while the name is being typed (a setlist reply, a preset loading) keeps it.
  const typing = root.querySelector<HTMLInputElement>(`#${NAME_INPUT_ID}`);
  const typed = typing && document.activeElement === typing ? { value: typing.value, start: typing.selectionStart, end: typing.selectionEnd } : null;
  const scrollTop = root.scrollTop;

  root.innerHTML = markup;
  root.scrollTop = scrollTop;

  const input = root.querySelector<HTMLInputElement>(`#${NAME_INPUT_ID}`);
  if (input && typed) {
    input.value = typed.value;
    input.focus();
    input.setSelectionRange(typed.start, typed.end);
  }
}

function startEditing(): void {
  editingSetlistId = getActiveSetlist()?.id ?? null;
  renderSetlistBuilder();
  const input = root?.querySelector<HTMLInputElement>(`#${NAME_INPUT_ID}`);
  input?.focus();
  input?.select();
}

function saveEditing(): void {
  const name = root?.querySelector<HTMLInputElement>(`#${NAME_INPUT_ID}`)?.value ?? "";
  const editing = editingSetlistId;
  editingSetlistId = null;
  if (!renameActiveSetlistBank(name)) {
    // A blank name is refused and the editor stays open.
    editingSetlistId = editing;
    renderSetlistBuilder();
  }
}

function slotIndexOf(element: HTMLElement): number {
  return Number.parseInt(element.dataset.slotIndex ?? "-1", 10);
}

function handleClick(event: MouseEvent): void {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-performance-action]");
  if (!target || !root?.contains(target)) {
    return;
  }
  switch (target.dataset.performanceAction) {
    case "bank-down":
    case "bank-up":
      editingSetlistId = null;
      changeSetlistBank(target.dataset.performanceAction === "bank-up" ? 1 : -1);
      return;
    case "add-setlist": {
      editingSetlistId = null;
      const created = addSetlistBank();
      if (created) {
        startEditing();
      }
      return;
    }
    case "edit-setlist":
      startEditing();
      return;
    case "save-setlist-edit":
      saveEditing();
      return;
    case "cancel-setlist-edit":
      editingSetlistId = null;
      renderSetlistBuilder();
      return;
    case "delete-setlist":
      void deleteActiveSetlistBankWithConfirm().then((deleted) => {
        if (deleted) {
          editingSetlistId = null;
          renderSetlistBuilder();
        }
      });
      return;
    case "setlist-slot":
      void selectSetlistPad(slotIndexOf(target));
      return;
    case "clear-setlist-slot":
      // The × is a deliberate press on one pad; it asks nothing, as removing a slot from the
      // setlist editor asks nothing.
      void clearSetlistPad(slotIndexOf(target), { confirm: false });
      return;
    default:
  }
}

function handleChange(event: Event): void {
  const target = event.target as HTMLSelectElement | null;
  const kind = target?.dataset.setlistBuilder;
  if (!target || !kind) {
    return;
  }
  if (kind === "bank") {
    editingSetlistId = null;
    selectSetlistBank(target.value);
  } else if (kind === "pads") {
    setSetlistPadCount(Number.parseInt(target.value, 10));
  }
}

function handleKeydown(event: KeyboardEvent): void {
  if (event.target instanceof HTMLInputElement && event.target.id === NAME_INPUT_ID) {
    if (event.key === "Enter") {
      event.preventDefault();
      saveEditing();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      editingSetlistId = null;
      renderSetlistBuilder();
    }
  }
}

/** A pad a dragged pad can land on, its index read when the pointer reached it. */
interface PadDropTarget extends PointerDragTarget {
  index: number;
}

function handlePointerDown(event: PointerEvent): void {
  const pressed = event.target instanceof Element ? event.target : null;
  if (!pressed || pressed.closest(".performance-pad-assign-btn")) {
    return;
  }
  const wrap = pressed.closest<HTMLElement>(".performance-setlist-pad-wrap[data-slot-index]");
  const from = wrap ? slotIndexOf(wrap) : -1;
  // The button rather than the wrap: a plain press's click goes to what the drag captures the pointer to.
  const button = wrap?.querySelector<HTMLElement>(".performance-setlist-pad");
  if (!wrap || !button || !root?.contains(wrap) || !(from >= 0) || !getActiveSetlist()?.slots[from]?.presetId?.trim()) {
    return;
  }
  const scroller = root;
  beginPointerDrag<PadDropTarget>(event, {
    source: button,
    sourceSelector: ".performance-setlist-pad",
    previewClass: "list-drag-preview",
    touchHoldMs: TOUCH_DRAG_HOLD_MS,
    autoScroll: scroller,
    resolveTarget: (moveEvent) => {
      const element = document.elementFromPoint(moveEvent.clientX, moveEvent.clientY)
        ?.closest<HTMLElement>(".performance-setlist-pad-wrap[data-slot-index]");
      const index = element ? slotIndexOf(element) : -1;
      return element && scroller.contains(element) && index >= 0 && index !== from ? { element, index } : null;
    },
    setTargetHighlight: (target, highlighted) => target.element.classList.toggle("drag-over", highlighted),
    // After the release, as presets/drag.ts explains: the move redraws the pads.
    onDrop: (target) => {
      if (target) {
        const to = target.index;
        window.setTimeout(() => moveSetlistPad(from, to), 0);
      }
    },
  });
}

function toggleSetlistPanel(): void {
  if (isCompactPhone()) {
    shownOnPhone = !shownOnPhone;
  } else {
    updateAppSetting(SETLIST_PANEL_SETTING, !isSetlistPanelShown());
  }
  renderSetlistBuilder();
}

let bound = false;

/** Binds the builder the first time Your Presets is shown, and draws it. */
export function initSetlistBuilder(): void {
  if (!bound) {
    root = byId("tones-local-setlist");
    drawnMarkup = "";
    if (!root) {
      return;
    }
    bound = true;
    root.addEventListener("click", handleClick);
    root.addEventListener("change", handleChange);
    root.addEventListener("keydown", handleKeydown);
    root.addEventListener("pointerdown", handlePointerDown);
    byId("tones-local-setlist-toggle")?.addEventListener("click", toggleSetlistPanel);
    window.addEventListener("densityChanged", syncPanelVisibility);

    // A card dropped on a pad goes there; anywhere else on the panel, on the first empty pad.
    // The pads first: where zones overlap, the first registered wins.
    registerPresetDropZone(root, ".performance-setlist-pad-wrap[data-slot-index]", (presetId, pad) => {
      void assignSetlistSlot(Number(pad.slotIndex), presetId);
    });
    registerPresetDropZone(root, ".tones-setlist-body", (presetId) => addPresetToSetlistBank(presetId));

    registerSetlistPadsView(() => {
      if (byId("tones-tab-local")?.classList.contains("active")) {
        renderSetlistBuilder();
      }
    });
  }
  renderSetlistBuilder();
}
