/**
 * The keyboard and the modals: opening one moves the focus into it, Tab stays inside the one on
 * top, and closing it gives the focus back to what had it before. Every `.modal` gets this, shown
 * and hidden through its inline display or added to and removed from <body>. A dialog that focuses
 * a field of its own as it opens keeps that focus. One that is a page (modalPages.ts) leaves Tab to
 * go on to the navigation and the bars; the view under it is hidden.
 */

import { hasLayerAbove, isModalPage, isOpenModal, isShown, topOpenModal } from "./modalEscape.js";
import { modalsChanged } from "./modalPages.js";

const FOCUSABLE = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled]):not([type='hidden'])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "summary",
  "[contenteditable='true']",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

const HISTORY_LENGTH = 12;

/** Where the focus has been, latest last: what opened a dialog is still here once it has closed. */
let history: HTMLElement[] = [];
const openers = new Map<HTMLElement, HTMLElement | null>();

function isVisible(el: HTMLElement): boolean {
  if (typeof el.checkVisibility === "function") {
    return el.checkVisibility({ visibilityProperty: true });
  }
  for (let node: HTMLElement | null = el; node; node = node.parentElement) {
    if (!isShown(node)) return false;
  }
  return true;
}

function remember(target: EventTarget | null): void {
  const element = target instanceof Element ? target.closest<HTMLElement>(FOCUSABLE) : null;
  // The page itself can take the focus too (<html tabindex="0">), and is never what opened a dialog.
  if (!element || element === document.body || element === document.documentElement) return;
  history = [...history.filter((el) => el !== element && el.isConnected), element].slice(-HISTORY_LENGTH);
}

function focusableIn(modal: HTMLElement): HTMLElement[] {
  return Array.from(modal.querySelectorAll<HTMLElement>(FOCUSABLE)).filter((el) => el.tabIndex >= 0 && isVisible(el));
}

function focusPanel(modal: HTMLElement): void {
  const panel = modal.querySelector<HTMLElement>("[role='dialog'], .modal-content") ?? modal;
  if (!panel.hasAttribute("tabindex")) panel.tabIndex = -1;
  panel.classList.add("modal-focus-panel");
  panel.focus({ preventScroll: true });
}

function onOpened(modal: HTMLElement): void {
  openers.set(modal, [...history].reverse().find((el) => !modal.contains(el) && el.isConnected && isVisible(el)) ?? null);
  if (topOpenModal() === modal && !modal.contains(document.activeElement)) focusPanel(modal);
}

function onClosed(modal: HTMLElement): void {
  const opener = openers.get(modal);
  openers.delete(modal);
  const active = document.activeElement;
  // Only when the focus went with the dialog: whatever closed it may have put it somewhere better.
  if (active && active !== document.body && active !== document.documentElement && !modal.contains(active)) return;
  if (opener?.isConnected && isVisible(opener)) {
    opener.focus({ preventScroll: true });
    return;
  }
  const below = topOpenModal();
  if (below) focusPanel(below);
}

function sync(): void {
  const shown = new Set(Array.from(document.querySelectorAll<HTMLElement>(".modal")).filter(isOpenModal));
  // In the order they opened, and before the focus moves: a view a page hid cannot take it.
  modalsChanged([...Array.from(openers.keys()).filter((modal) => shown.has(modal)), ...Array.from(shown).filter((modal) => !openers.has(modal))]);
  for (const modal of Array.from(openers.keys())) {
    if (!shown.has(modal)) onClosed(modal);
  }
  for (const modal of shown) {
    if (!openers.has(modal)) onOpened(modal);
  }
}

function onTab(event: KeyboardEvent): void {
  if (event.key !== "Tab" || event.defaultPrevented || event.isComposing) return;
  const modal = topOpenModal();
  if (!modal || isModalPage(modal) || hasLayerAbove()) return;
  const controls = focusableIn(modal);
  if (controls.length === 0) {
    event.preventDefault();
    return;
  }
  const first = controls[0];
  const last = controls[controls.length - 1];
  const active = document.activeElement;
  const inside = modal.contains(active) && active !== modal;
  const onPanel = active?.classList.contains("modal-focus-panel") ?? false;
  if (!inside || (event.shiftKey && (active === first || onPanel))) {
    event.preventDefault();
    (event.shiftKey ? last : first).focus();
  } else if (!event.shiftKey && active === last) {
    event.preventDefault();
    first.focus();
  }
}

let installed = false;

export function initializeModalFocus(): void {
  if (installed) return;
  installed = true;
  document.addEventListener("focusin", (event) => remember(event.target), true);
  // WebKit does not focus a button that is clicked.
  document.addEventListener("pointerdown", (event) => remember(event.target), true);
  document.addEventListener("keydown", onTab, true);

  const watchModal = new MutationObserver(sync);
  const watch = (node: Node): void => {
    if ((node as Partial<HTMLElement>).classList?.contains("modal")) {
      watchModal.observe(node, { attributes: true, attributeFilter: ["style", "hidden"] });
    }
  };
  document.querySelectorAll(".modal").forEach(watch);
  new MutationObserver((records) => {
    const changed = records.flatMap((record) => [...Array.from(record.addedNodes), ...Array.from(record.removedNodes)]);
    const modals = changed.filter((node) => (node as Partial<HTMLElement>).classList?.contains("modal"));
    if (modals.length === 0) return;
    modals.forEach(watch);
    sync();
  }).observe(document.body, { childList: true });
  sync();
}
