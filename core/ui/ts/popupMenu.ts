/**
 * A small menu hung from <body>: a row's "more" menu, a right-click menu, a toolbar drop-down.
 *
 * It opens under the button that asked for it (or at the pointer), stays inside the window,
 * closes on a click elsewhere, Escape, a scroll or a resize, and hands focus back to its opener.
 * Hanging from <body> keeps a scrolling list from clipping it, so its position is divided by
 * the app's CSS zoom.
 */

import { htmlAttrs, htmlText } from "./htmlBuild.js";
import { getUiZoom } from "./pointerDrag.js";

export interface PopupMenuItem {
  id: string;
  label: string;
  /** Quiet text at the row's right end: a count, a size. */
  hint?: string;
  disabled?: boolean;
  /** A tick: one of a set of choices (`radio`) or a switch. Leave undefined for a plain action. */
  checked?: boolean;
  radio?: boolean;
  /** A rule above this row; none is drawn above the first. */
  separator?: boolean;
  /** Stepped in, under a heading row. */
  indent?: boolean;
  danger?: boolean;
  /** A line of text, not a choice. */
  note?: boolean;
  title?: string;
}

export interface PopupMenuOptions {
  items: PopupMenuItem[];
  label: string;
  /** The button the menu hangs under; it gets aria-expanded and focus back. */
  anchor?: HTMLElement | null;
  /** Where to open instead, in client pixels: a right click. */
  point?: { x: number; y: number };
  /** Line the menu's right edge up with the anchor's. */
  alignEnd?: boolean;
  /** Keeps the menu open after a choice (a multi-select list); `onChoose` redraws through `update`. */
  keepOpen?: boolean;
}

const MARGIN_PX = 4;

let menuElement: HTMLElement | null = null;
let settle: ((id: string | null) => void) | null = null;
let opener: HTMLElement | null = null;
let listenersBound = false;
/** The button whose own press has just closed its menu: the click that follows must not open it again. */
let closedByOpener: HTMLElement | null = null;
let openedAtWidth = 0;

/** A button in the open panel goes with it: what it opens hangs from where the panel did. */
function anchorOutsidePanel<T extends HTMLElement | null | undefined>(anchor: T): T | HTMLElement {
  return anchor && opener && menuElement?.contains(anchor) ? opener : anchor;
}

function bindDismissListeners(): void {
  if (listenersBound) return;
  listenersBound = true;
  // Capture phase, so a control that stops the event still closes the menu.
  document.addEventListener("pointerdown", (event) => {
    closedByOpener = null;
    if (!menuElement || menuElement.contains(event.target as Node | null)) return;
    const pressed = opener?.contains(event.target as Node | null) ? opener : null;
    closePopupMenu();
    closedByOpener = pressed;
  }, true);
  document.addEventListener("scroll", (event) => {
    if (!menuElement || menuElement.contains(event.target as Node | null)) return;
    // A list the menu filters goes back to its top as it is redrawn, which leaves the button where it was.
    if (opener?.isConnected && !(event.target as Node).contains(opener)) return;
    closePopupMenu();
  }, true);
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented || !menuElement) return;
    event.preventDefault();
    event.stopPropagation();
    closePopupMenu();
  });
  window.addEventListener("resize", () => {
    // A phone's keyboard, coming up for a field in the panel, takes height and leaves the width.
    if (window.innerWidth === openedAtWidth && menuElement?.contains(document.activeElement)
      && document.activeElement instanceof HTMLInputElement) return;
    closePopupMenu();
  });
  window.addEventListener("blur", () => closePopupMenu());
}

export function isPopupMenuOpen(): boolean {
  return menuElement !== null;
}

export function closePopupMenu(chosen: string | null = null): void {
  if (!menuElement) return;
  const hadFocus = menuElement.contains(document.activeElement);
  menuElement.remove();
  menuElement = null;
  opener?.setAttribute("aria-expanded", "false");
  if (hadFocus && opener?.isConnected) opener.focus({ preventScroll: true });
  opener = null;
  const done = settle;
  settle = null;
  done?.(chosen);
}

function renderItem(item: PopupMenuItem, index: number): string {
  const rule = item.separator && index > 0 ? `<div class="popup-menu-rule" role="separator"></div>` : "";
  if (item.note) {
    return `${rule}<div${htmlAttrs({ class: "popup-menu-note", title: item.title })}>${htmlText(item.label)}</div>`;
  }
  const role = item.checked === undefined ? "menuitem" : item.radio ? "menuitemradio" : "menuitemcheckbox";
  const className = ["popup-menu-item", item.indent ? "is-indented" : "", item.danger ? "is-danger" : "", item.checked ? "is-checked" : ""]
    .filter(Boolean)
    .join(" ");
  const attrs = htmlAttrs({
    class: className,
    type: "button",
    role,
    "data-menu-id": item.id,
    "aria-checked": item.checked === undefined ? undefined : String(item.checked),
    disabled: Boolean(item.disabled),
    title: item.title,
  });
  const tick = item.checked === undefined ? "" : `<span class="popup-menu-tick" aria-hidden="true">${item.checked ? "✓" : ""}</span>`;
  const hint = item.hint ? `<span class="popup-menu-hint">${htmlText(item.hint)}</span>` : "";
  return `${rule}<button${attrs}>${tick}<span class="popup-menu-label">${htmlText(item.label)}</span>${hint}</button>`;
}

function place(menu: HTMLElement, options: PopupMenuOptions): void {
  const zoom = getUiZoom();
  const { width, height } = menu.getBoundingClientRect();
  const viewWidth = window.innerWidth / zoom;
  const viewHeight = window.innerHeight / zoom;
  let x = 0;
  let y = 0;
  if (options.point) {
    x = options.point.x / zoom;
    y = options.point.y / zoom;
  } else if (options.anchor) {
    const rect = options.anchor.getBoundingClientRect();
    x = (options.alignEnd ? rect.right - width : rect.left) / zoom;
    y = rect.bottom / zoom + 2;
    // No room below: open above the button instead.
    if (y + height / zoom > viewHeight - MARGIN_PX && rect.top / zoom - height / zoom - 2 >= MARGIN_PX) {
      y = rect.top / zoom - height / zoom - 2;
    }
  }
  menu.style.left = `${Math.max(MARGIN_PX, Math.min(x, viewWidth - width / zoom - MARGIN_PX))}px`;
  menu.style.top = `${Math.max(MARGIN_PX, Math.min(y, viewHeight - height / zoom - MARGIN_PX))}px`;
}

/**
 * Opens a small panel of the caller's own controls (a tag list with a search box, a few filter
 * switches) under `anchor`, or at `point`, with the menu's placing and dismissal. `build` fills
 * it; the promise settles when it closes.
 */
export function openPopupPanel(options: {
  anchor: HTMLElement;
  point?: { x: number; y: number };
  label: string;
  className?: string;
  alignEnd?: boolean;
  /** Leaves the first field unfocused, which on a phone would bring the keyboard up. */
  quiet?: boolean;
  build(panel: HTMLElement): void;
  /** Runs as the panel closes, before anything else does. */
  onClose?(): void;
}): Promise<void> {
  if (closedByOpener === options.anchor) {
    closedByOpener = null;
    return Promise.resolve();
  }
  const anchor = anchorOutsidePanel(options.anchor);
  closePopupMenu();
  bindDismissListeners();

  const panel = document.createElement("div");
  panel.className = `popup-menu ${options.className ?? ""}`.trim();
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-label", options.label);
  panel.setAttribute("data-control-bar-popover", "");
  options.build(panel);
  panel.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      closePopupMenu();
    }
  });

  document.body.appendChild(panel);
  place(panel, { items: [], label: options.label, anchor, point: options.point, alignEnd: options.alignEnd });
  menuElement = panel;
  openedAtWidth = window.innerWidth;
  opener = anchor;
  opener.setAttribute("aria-expanded", "true");
  if (options.quiet) {
    panel.tabIndex = -1;
    panel.focus({ preventScroll: true });
  } else {
    panel.querySelector<HTMLElement>("input, button, select")?.focus({ preventScroll: true });
  }

  return new Promise((resolve) => {
    settle = () => {
      options.onClose?.();
      resolve();
    };
  });
}

function focusable(menu: HTMLElement): HTMLButtonElement[] {
  return Array.from(menu.querySelectorAll<HTMLButtonElement>(".popup-menu-item:not(:disabled)"));
}

/** Redraws the open menu with `items`, for one that shows something changing. The focus stays put. */
export function updatePopupMenu(items: PopupMenuItem[]): void {
  if (!menuElement) return;
  const html = items.map(renderItem).join("");
  const focused = document.activeElement instanceof HTMLElement && menuElement.contains(document.activeElement)
    ? document.activeElement.dataset.menuId
    : undefined;
  menuElement.innerHTML = html;
  if (focused === undefined) return;
  const rows = focusable(menuElement);
  (rows.find((row) => row.dataset.menuId === focused) ?? rows[0])?.focus({ preventScroll: true });
}

/**
 * Opens the menu and answers with the id chosen, or null when it was dismissed. With
 * `keepOpen`, each choice is given to `onChoose`, which answers with the items to show next;
 * the promise then settles when the menu is dismissed.
 */
export function openPopupMenu(
  options: PopupMenuOptions,
  onChoose?: (id: string) => PopupMenuItem[] | void,
): Promise<string | null> {
  if (options.anchor && closedByOpener === options.anchor) {
    closedByOpener = null;
    return Promise.resolve(null);
  }
  const anchor = anchorOutsidePanel(options.anchor);
  closePopupMenu();
  bindDismissListeners();

  const menu = document.createElement("div");
  menu.className = "popup-menu";
  menu.setAttribute("role", "menu");
  menu.setAttribute("aria-label", options.label);
  // The compact Controls sheet closes on clicks outside it unless they land in one of its popovers.
  menu.setAttribute("data-control-bar-popover", "");
  // As does the compact footer's OPTIONS sheet.
  menu.setAttribute("data-footer-popover", "");
  menu.innerHTML = options.items.map(renderItem).join("");
  menu.addEventListener("contextmenu", (event) => event.preventDefault());

  menu.addEventListener("click", (event) => {
    const button = event.target instanceof Element ? event.target.closest<HTMLButtonElement>(".popup-menu-item") : null;
    const id = button?.dataset.menuId;
    if (!button || button.disabled || !id) return;
    if (!options.keepOpen) {
      closePopupMenu(id);
      return;
    }
    const next = onChoose?.(id);
    if (next) updatePopupMenu(next);
  });

  menu.addEventListener("keydown", (event) => {
    const items = focusable(menu);
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      closePopupMenu();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      items[(at + step + items.length) % items.length]?.focus({ preventScroll: true });
    } else if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      items[event.key === "Home" ? 0 : items.length - 1]?.focus({ preventScroll: true });
    } else if (event.key === "Tab") {
      closePopupMenu();
    }
  });

  document.body.appendChild(menu);
  place(menu, { ...options, anchor });
  menuElement = menu;
  openedAtWidth = window.innerWidth;
  opener = anchor ?? null;
  opener?.setAttribute("aria-expanded", "true");
  const items = focusable(menu);
  (items.find((item) => item.classList.contains("is-checked")) ?? items[0])?.focus({ preventScroll: true });

  return new Promise((resolve) => {
    settle = resolve;
  });
}
