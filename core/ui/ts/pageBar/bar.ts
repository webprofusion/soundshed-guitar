/**
 * The bar over a Tones or Jam page in a phone-sized window: the page's menus on the left, the search
 * and its filters in the middle, the rest at the right end. The other sizes have tabs, a rail and
 * toolbars; css/compact/page-bar.css hides those on a phone.
 *
 * A bar owns no state. It borrows the page's own fields and buttons while the window is phone-sized
 * and gives them back after, so their ids, handlers and values are the same everywhere, and its
 * menus press the buttons they stand for. What it shows of them is redrawn as they change.
 *
 * nano-rune/src/ui/page_bar.rs and Nano Q's page bar are the same design.
 */

import { htmlAttrs, htmlText } from "../htmlBuild.js";
import { tr } from "../i18n.js";
import { closePopupMenu, openPopupMenu, openPopupPanel, type PopupMenuItem } from "../popupMenu.js";
import { uiIcon, type UiIconName } from "../uiIcon.js";

export interface PageBar {
  readonly root: HTMLElement;
  readonly lead: HTMLElement;
  readonly find: HTMLElement;
  readonly tail: HTMLElement;
  /** Moves an element of the page into `into` until the window is no longer phone-sized. */
  borrow(selector: string, into: HTMLElement): HTMLElement | null;
  /** What else to undo as the bar goes. */
  onClose(undo: () => void): void;
}

export interface PageBarSpec {
  id: string;
  label: string;
  /** What the bar goes in, at its top. */
  host: string;
  /** The parts of the page the bar shows something of: `sync` runs when one changes. */
  watches: string;
  /** Fills the bar, and answers with what redraws it. */
  fill(bar: PageBar): () => void;
}

interface OpenBar {
  close(): void;
}

/** Moves `node` into `into`, and answers with what puts it back where it was. */
function lend(node: HTMLElement, into: HTMLElement): () => void {
  const place = document.createComment("on the page bar");
  node.replaceWith(place);
  into.append(node);
  return () => place.replaceWith(node);
}

export function openPageBar(spec: PageBarSpec): OpenBar | null {
  const host = document.querySelector<HTMLElement>(spec.host);
  if (!host) return null;
  const root = document.createElement("div");
  root.className = "page-bar";
  root.id = `page-bar-${spec.id}`;
  root.setAttribute("role", "toolbar");
  root.setAttribute("aria-label", spec.label);
  const part = (name: string): HTMLElement => {
    const element = document.createElement("div");
    element.className = `page-bar-${name}`;
    root.append(element);
    return element;
  };
  const returns: Array<() => void> = [];
  const bar: PageBar = {
    root,
    lead: part("lead"),
    find: part("find"),
    tail: part("tail"),
    borrow(selector, into) {
      const node = document.querySelector<HTMLElement>(selector);
      if (node) returns.push(lend(node, into));
      return node;
    },
    onClose: (undo) => void returns.push(undo),
  };
  const sync = spec.fill(bar);
  host.prepend(root);
  sync();

  const observer = new MutationObserver(sync);
  document.querySelectorAll(spec.watches).forEach((element) => {
    observer.observe(element, { attributes: true, childList: true, characterData: true, subtree: true });
  });
  return {
    close() {
      observer.disconnect();
      returns.reverse().forEach((giveBack) => giveBack());
      root.remove();
    },
  };
}

// ── What goes on a bar ─────────────────────────────────────────────────────────

export interface MenuButton {
  readonly button: HTMLButtonElement;
  /** What it reads, and how many choices behind it are on. */
  show(label: string, set?: number): void;
}

/** A button that opens a menu or a panel, as the toolbars have them (css/tones-library.css). */
export function menuButton(into: HTMLElement, title: string, open: (anchor: HTMLElement) => void, className = ""): MenuButton {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "btn btn-secondary models-menu-btn";
  if (className) button.classList.add(className);
  button.title = title;
  button.setAttribute("aria-haspopup", "true");
  button.setAttribute("aria-expanded", "false");
  button.innerHTML = '<span class="models-menu-btn-label"></span><span class="models-count-badge" hidden></span>';
  button.addEventListener("click", () => open(button));
  into.append(button);
  const label = button.querySelector<HTMLElement>(".models-menu-btn-label")!;
  const badge = button.querySelector<HTMLElement>(".models-count-badge")!;
  return {
    button,
    show(text, set = 0) {
      if (label.textContent !== text) label.textContent = text;
      button.classList.toggle("is-set", set > 0);
      badge.hidden = set === 0;
      badge.textContent = set > 0 ? String(set) : "";
    },
  };
}

export function iconButton(into: HTMLElement, icon: UiIconName, title: string, press: (anchor: HTMLElement) => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "btn btn-secondary page-bar-icon";
  button.title = title;
  button.setAttribute("aria-label", title);
  button.innerHTML = uiIcon(icon, { size: 15 });
  button.addEventListener("click", () => press(button));
  into.append(button);
  return button;
}

export interface MoreItem extends Omit<PopupMenuItem, "id"> {
  press?: () => void;
}

/** "⋯" at the end of a bar, for what is seldom wanted. */
export function moreButton(into: HTMLElement, items: () => MoreItem[]): void {
  const button = iconButton(into, "ui-more", tr("common.options"), (anchor) => {
    const offered = items();
    void openPopupMenu({
      anchor,
      alignEnd: true,
      label: tr("common.options"),
      items: offered.map(({ press: _press, ...item }, index) => ({ ...item, id: String(index) })),
    }).then((chosen) => {
      if (chosen !== null) offered[Number(chosen)]?.press?.();
    });
  });
  button.setAttribute("aria-haspopup", "menu");
}

/** A page's own search field, with a × in it while it holds something. */
export function searchField(bar: PageBar, selector: string, clear?: string): HTMLElement | null {
  const box = document.createElement("div");
  box.className = "page-bar-search";
  bar.find.append(box);
  const input = bar.borrow(selector, box) as HTMLInputElement | null;
  const button = document.createElement("button");
  button.type = "button";
  button.className = "page-bar-clear";
  button.title = tr("common.clear");
  button.setAttribute("aria-label", tr("common.clear"));
  button.innerHTML = uiIcon("ui-close", { size: 12 });
  button.addEventListener("click", () => {
    if (!input) return;
    input.value = "";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    if (clear) document.querySelector<HTMLElement>(clear)?.click();
  });
  box.append(button);
  return input;
}

// ── Menus that press the page's own buttons ────────────────────────────────────

function isOffered(button: HTMLElement): boolean {
  return !button.hidden && button.style.display !== "none";
}

/** The buttons of the page a menu stands for, those that are not switched off. */
export function offeredButtons(selector: string): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>(selector)).filter(isOffered);
}

export interface Choice {
  label: string;
  shown: boolean;
  press(): void;
}

/** The page's buttons as the choices of a menu. */
export function buttonChoices(selector: string): Choice[] {
  return offeredButtons(selector).map((button) => ({
    label: button.textContent?.trim() || button.getAttribute("aria-label") || "",
    shown: button.classList.contains("active"),
    press: () => button.click(),
  }));
}

export function openChoices(anchor: HTMLElement, label: string, choices: Choice[]): void {
  void openPopupMenu({
    anchor,
    label,
    items: choices.map((choice, index) => ({ id: String(index), label: choice.label, radio: true, checked: choice.shown })),
  }).then((chosen) => {
    if (chosen !== null) choices[Number(chosen)]?.press();
  });
}

/** A button named after the choice on show, with the others under it. */
export function choiceButton(into: HTMLElement, title: string, choices: () => Choice[], className = ""): () => void {
  const menu = menuButton(into, title, (anchor) => openChoices(anchor, title, choices()), className);
  return () => menu.show(choices().find((choice) => choice.shown)?.label ?? title);
}

// ── Panels ─────────────────────────────────────────────────────────────────────

export interface BarPanel {
  readonly root: HTMLElement;
  /** Moves an element of the page into the panel until it closes. */
  borrow(selector: string, into?: HTMLElement): HTMLElement | null;
  /** A heading over what follows. */
  legend(text: string): void;
  /** A row of choices under a heading, one of them on. */
  choices(legend: string, choices: () => Choice[]): void;
}

export function openBarPanel(options: { anchor: HTMLElement; label: string; alignEnd?: boolean; build(panel: BarPanel): void }): void {
  const returns: Array<() => void> = [];
  void openPopupPanel({
    anchor: options.anchor,
    label: options.label,
    className: "models-popover page-panel",
    alignEnd: options.alignEnd,
    quiet: true,
    build(root) {
      options.build({
        root,
        borrow(selector, into = root) {
          const node = document.querySelector<HTMLElement>(selector);
          if (node) returns.push(lend(node, into));
          return node;
        },
        legend(text) {
          const heading = document.createElement("div");
          heading.className = "page-panel-legend";
          heading.textContent = text;
          root.append(heading);
        },
        choices(legend, choices) {
          const group = document.createElement("fieldset");
          group.className = "models-popover-group";
          const draw = (): void => {
            group.innerHTML = `<legend>${htmlText(legend)}</legend><div class="models-popover-choices">${choices()
              .map((choice, index) => `<button${htmlAttrs({ class: "models-choice", type: "button", "data-index": index, "aria-pressed": String(choice.shown) })}>${htmlText(choice.label)}</button>`)
              .join("")}</div>`;
          };
          group.addEventListener("click", (event) => {
            const index = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-index]")?.dataset.index : undefined;
            if (index === undefined) return;
            choices()[Number(index)]?.press();
            draw();
            group.querySelector<HTMLElement>(`[data-index="${index}"]`)?.focus({ preventScroll: true });
          });
          draw();
          root.append(group);
        },
      });
    },
    onClose: () => returns.reverse().forEach((giveBack) => giveBack()),
  });
}

/** A page's drop-down as choices, for a panel. */
export function selectChoices(selector: string): Choice[] {
  const select = document.querySelector<HTMLSelectElement>(selector);
  if (!select) return [];
  return Array.from(select.options).map((option) => ({
    label: option.textContent ?? "",
    shown: option.value === select.value,
    press: () => {
      select.value = option.value;
      select.dispatchEvent(new Event("change", { bubbles: true }));
    },
  }));
}

/** Closes the panel once one of `selector` in it has been pressed, unless a menu it opened took its place already. */
export function closeAfter(panel: BarPanel, selector: string): void {
  panel.root.addEventListener("click", (event) => {
    if (panel.root.isConnected && event.target instanceof Element && event.target.closest(selector)) closePopupMenu();
  });
}
