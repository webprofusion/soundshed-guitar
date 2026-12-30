/**
 * Escape closes the top-most open modal. It does what the modal's own × does, so
 * each dialog closes the way it always has (a dirty form still asks, a build in
 * progress still refuses). A menu or popover over the dialog takes the key alone,
 * and a dialog can use it for something of its own first (onModalEscape).
 *
 * The modal on top is decided when the key goes down, before any handler runs,
 * and closed once the event has been through everything else: a field inside the
 * dialog that uses Escape itself (an inline edit, a picker) stops it or marks it
 * handled, and a modal whose own handler already closed it is left alone. When
 * the key is pressed outside the dialog (focus on the page behind), it is closed
 * at once and the event goes no further, so the library or menu under the dialog
 * does not close as well.
 *
 * At compact density the largest dialogs are pages (modalPages.ts): the bars beside one still work,
 * so what is open from them has the key first.
 */

import { isCompact } from "./compactMode.js";

/** Modals that handle Escape themselves: the question dialog, and the layout designer, which unselects first. */
const SELF_HANDLED = new Set(["dialog-modal", "layout-designer-modal"]);

/** What opens over a dialog without being a modal. Each closes itself on Escape. */
const LAYERS = ".popup-menu, .midi-learn-menu, .enum-picker-popover, .effect-presets-popover, .resource-browser-edit-popover";

/** The same for a page: the sheets and menus of the bars beside it. */
const BAR_LAYERS = ".preset-library-popover.open, .preset-extra-actions-menu.open, .control-bar[data-compact-controls='open'], "
  + ".footer-bar.footer-actions-open, .footer-bpm-panel.open, .demo-audio-actions-menu.open, .preset-folder-menu, "
  + ".looper-strip:is(.is-more-open, .has-open-popover), [data-control-bar-popover], [data-footer-popover]";

/** Uses of Escape inside a dialog, by the modal's id. Each says whether it took the key. */
const ownUses = new Map<string, () => boolean>();

/** `use` runs before Escape closes the modal, and keeps it open by returning true: stopping a MIDI learn. */
export function onModalEscape(modalId: string, use: () => boolean): void {
  ownUses.set(modalId, use);
}

export function isShown(el: HTMLElement): boolean {
  if (!el.isConnected || el.closest("[hidden]")) {
    return false;
  }
  const style = getComputedStyle(el);
  return style.display !== "none" && style.visibility !== "hidden";
}

/** Modals are shown and hidden through their inline display. */
export function isOpenModal(modal: HTMLElement): boolean {
  return modal.style.display !== "none" && isShown(modal);
}

function zIndexOf(modal: HTMLElement): number {
  const z = Number.parseInt(getComputedStyle(modal).zIndex, 10);
  return Number.isFinite(z) ? z : 0;
}

/** The open modal drawn over the others: the highest z-index, and the later one in the page on a tie. */
export function topOpenModal(root: ParentNode = document): HTMLElement | null {
  let top: HTMLElement | null = null;
  let topZ = Number.NEGATIVE_INFINITY;
  for (const modal of Array.from(root.querySelectorAll<HTMLElement>(".modal"))) {
    if (!isOpenModal(modal)) {
      continue;
    }
    const z = zIndexOf(modal);
    if (z >= topZ) {
      top = modal;
      topZ = z;
    }
  }
  return top;
}

/** Whether a modal is, at this density, a page of the main area (modalPages.ts). */
export function isModalPage(modal: HTMLElement): boolean {
  return modal.classList.contains("modal-page") && isCompact();
}

/** The open modal on top, when it covers the bars too: a page leaves theirs, and what they open, alone. */
export function topOpenDialog(): HTMLElement | null {
  const top = topOpenModal();
  return top && isModalPage(top) ? null : top;
}

/** True while a menu or popover is open over the modals. */
export function hasLayerAbove(root: ParentNode = document): boolean {
  const layers = topOpenDialog() ? LAYERS : `${LAYERS}, ${BAR_LAYERS}`;
  return Array.from(root.querySelectorAll<HTMLElement>(layers)).some((layer) => isShown(layer) && isShown(layer.parentElement ?? layer));
}

/** The modal's own × (or, failing that, its Cancel or Close button), if it has one showing. */
export function modalCloseControl(modal: HTMLElement): HTMLElement | null {
  const ownedBy = (el: Element): boolean => el.closest(".modal") === modal;
  const visible = (el: HTMLElement): boolean => !(el as HTMLButtonElement).disabled && isShown(el);
  const close = Array.from(modal.querySelectorAll<HTMLElement>(".modal-close, [data-modal-close]"))
    .find((el) => ownedBy(el) && visible(el));
  if (close) {
    return close;
  }
  return Array.from(modal.querySelectorAll<HTMLButtonElement>("button"))
    .find((el) => ownedBy(el) && visible(el) && (/^(cancel|close)$/i.test(el.textContent?.trim() ?? "") || /cancel|close/i.test(el.id))) ?? null;
}

function closeModal(modal: HTMLElement): boolean {
  if (ownUses.get(modal.id)?.()) {
    return true;
  }
  const control = modalCloseControl(modal);
  control?.click();
  return Boolean(control);
}

/** The modal Escape would close, or null when the top one is not ours to close. */
function escapeTarget(): HTMLElement | null {
  const modal = topOpenModal();
  return modal && !SELF_HANDLED.has(modal.id) ? modal : null;
}

let pending: HTMLElement | null = null;

function onKeyDownCapture(event: KeyboardEvent): void {
  pending = null;
  if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) {
    return;
  }
  const modal = escapeTarget();
  if (!modal || hasLayerAbove()) {
    return;
  }
  const target = event.target as Node | null;
  if (target && modal.contains(target)) {
    // Let the dialog's own fields see it first.
    pending = modal;
    return;
  }
  if (closeModal(modal)) {
    event.preventDefault();
    event.stopPropagation();
  }
}

function onKeyDownBubble(event: KeyboardEvent): void {
  const modal = pending;
  pending = null;
  if (!modal || event.key !== "Escape" || event.defaultPrevented || !isOpenModal(modal)) {
    return;
  }
  if (closeModal(modal)) {
    event.preventDefault();
  }
}

let installed = false;

export function initializeModalEscape(): void {
  if (installed) {
    return;
  }
  installed = true;
  window.addEventListener("keydown", onKeyDownCapture, true);
  window.addEventListener("keydown", onKeyDownBubble);
}
