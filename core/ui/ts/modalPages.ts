/**
 * Dialogs that are pages at compact density.
 *
 * A dialog as large as the ones marked `.modal-page` covers nearly all of a phone's screen, so there
 * it is a page: it fills the main area, between the preset bar and the footer, and the navigation and
 * the bars stay in reach. One marked `.modal-page-full` takes the bars' height too and leaves only the
 * navigation. At full density they are the dialogs they always were, and a window that grows or
 * shrinks turns one into the other with whatever is typed in it left alone: only
 * css/compact/modal-pages.css and the attributes set here differ.
 *
 * Pages stack in the order they were opened. A page's × (and Escape) goes back one; the navigation
 * closes them all, by their own ×, so an edit that is not saved is asked about first.
 */

import { isCompact } from "./compactMode.js";
import { isModalPage, isOpenModal, modalCloseControl, topOpenModal } from "./modalEscape.js";

/** Said on window when a page opens, for what is open over the main area to go: the bars' sheets and menus. */
export const MODAL_PAGE_OPENED = "modalPageOpened";

/** What leaves the view that is up: the navigation, and what goes to a view from the bars. */
const DESTINATIONS = [
  ".icon-bar .nav-tab:not(#nav-rail-looper-btn)",
  ".icon-bar .nav-settings-btn",
  "#footer-pads-btn",
  "#footer-compact-pads-btn",
  "#footer-tuner-btn",
  "#footer-compact-tuner-btn",
  "#audio-device-notice",
].join(",");

/** The level of a full-height page: over the footer and a floating player, under the bars' popovers. */
const FULL_LEVEL = 800;

/** What a page covers, and what a full-height one covers as well. */
const VIEW = "#app > :is(.signal-path-stage, .main-content)";
const BARS = "#app > :is(.control-bar, .looper-strip, .footer-bar)";

/** Every open modal, in the order they opened. */
let open: readonly HTMLElement[] = [];
/** Told whenever a modal opens or closes. */
const waiting = new Set<() => void>();

function openPages(): HTMLElement[] {
  return open.filter((modal) => isModalPage(modal) && isOpenModal(modal));
}

// ── Where a page goes ────────────────────────────────────────────────────────

/** Laid out and taking room: the looper's strip comes and goes. */
function shown(selector: string): HTMLElement | null {
  const el = document.querySelector<HTMLElement>(selector);
  return el?.offsetParent ? el : null;
}

/** The main area, in #app's own pixels, which the UI zoom does not change. */
function measure(): void {
  const app = document.getElementById("app");
  if (!app || openPages().length === 0) return;
  const rail = document.documentElement.dataset.compactLayout === "rail";
  const navigation = shown(".icon-bar");
  const presetBar = shown(".control-bar");
  const below = shown(".looper-strip") ?? shown(".footer-bar");
  const underNavigation = navigation && !rail ? navigation.offsetTop + navigation.offsetHeight : 0;
  const edges = {
    "--page-left": rail && navigation ? navigation.offsetWidth : 0,
    "--page-top": presetBar ? presetBar.offsetTop + presetBar.offsetHeight : underNavigation,
    "--page-bottom": below ? app.clientHeight - below.offsetTop : 0,
    "--page-full-top": underNavigation,
  };
  for (const [name, value] of Object.entries(edges)) {
    if (app.style.getPropertyValue(name) !== `${value}px`) app.style.setProperty(name, `${value}px`);
  }
}

function draw(): void {
  const pages = openPages();
  const root = document.documentElement;
  let full = false;
  document.querySelectorAll<HTMLElement>(".modal-page").forEach((modal) => {
    const isPage = pages.includes(modal);
    modal.inert = isPage && modal !== pages[pages.length - 1];
    if (!isPage) {
      modal.removeAttribute("data-page");
      modal.style.removeProperty("--page-level");
    }
    // A page leaves the bars and the navigation to be used: it does not keep a screen reader in.
    modal.querySelector("[aria-modal]")?.setAttribute("aria-modal", String(!isPage));
    if (modal.hasAttribute("aria-modal")) modal.setAttribute("aria-modal", String(!isPage));
  });
  pages.forEach((page, index) => {
    // Over a full-height page there are no bars to leave room for.
    full ||= page.classList.contains("modal-page-full");
    const level = String((full ? FULL_LEVEL : 0) + index + 1);
    if (page.style.getPropertyValue("--page-level") !== level) page.style.setProperty("--page-level", level);
    page.dataset.page = `${full ? "full" : "main"} ${page === pages[pages.length - 1] ? "top" : "under"}`;
  });
  document.querySelectorAll<HTMLElement>(VIEW).forEach((el) => { el.inert = pages.length > 0; });
  document.querySelectorAll<HTMLElement>(BARS).forEach((el) => { el.inert = full; });
  if (pages.length > 0) {
    root.dataset.modalPage = full ? "full" : "main";
  } else {
    delete root.dataset.modalPage;
  }
  measure();
}

/** modalFocus.ts watches the modals, and says which are open whenever that changes. */
export function modalsChanged(next: readonly HTMLElement[]): void {
  const opened = next.some((modal) => !open.includes(modal) && isModalPage(modal));
  open = next;
  draw();
  if (opened) window.dispatchEvent(new CustomEvent(MODAL_PAGE_OPENED));
  Array.from(waiting).forEach((tell) => tell());
}

// ── Leaving ──────────────────────────────────────────────────────────────────

/**
 * Closes a page by its own ×. False when it stays: it is busy, or the question it asked was answered
 * with Cancel. Saving may take a round trip to the engine, so a page whose question has been answered
 * is given a moment to go, until the user does something else.
 */
function leave(page: HTMLElement): Promise<boolean> {
  const control = modalCloseControl(page);
  if (!control) return Promise.resolve(false);
  control.click();
  if (!isOpenModal(page)) return Promise.resolve(true);
  if (topOpenModal() === page) return Promise.resolve(false);

  return new Promise((resolve) => {
    let timer = 0;
    const finish = (left: boolean): void => {
      window.clearTimeout(timer);
      waiting.delete(check);
      window.removeEventListener("pointerdown", moved, true);
      window.removeEventListener("keydown", moved, true);
      resolve(left);
    };
    const moved = (): void => {
      if (topOpenModal() === page) finish(false);
    };
    const check = (): void => {
      window.clearTimeout(timer);
      if (!isOpenModal(page)) finish(true);
      else if (topOpenModal() === page) timer = window.setTimeout(() => finish(false), 4000);
    };
    waiting.add(check);
    window.addEventListener("pointerdown", moved, true);
    window.addEventListener("keydown", moved, true);
  });
}

let leaving = false;

/** Closes every open page, the top one first. False when one of them stays. */
export async function leaveModalPages(): Promise<boolean> {
  if (leaving) return false;
  leaving = true;
  try {
    for (const page of openPages().reverse()) {
      if (isOpenModal(page) && !(await leave(page))) return false;
    }
    return true;
  } finally {
    leaving = false;
  }
}

let installed = false;

/** `isShowing` tells whether a destination's button would leave the view it stands for, which is up under the page. */
export function initializeModalPages(isShowing: (button: HTMLElement) => boolean): void {
  if (installed) return;
  installed = true;

  document.addEventListener("click", (event) => {
    const button = event.target instanceof Element ? event.target.closest<HTMLElement>(DESTINATIONS) : null;
    const top = topOpenModal();
    if (!button || !top || !isModalPage(top)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    void leaveModalPages().then((left) => {
      if (left && !isShowing(button)) button.click();
    });
  }, true);

  window.addEventListener("densityChanged", draw);
  const watched = new ResizeObserver(() => {
    if (isCompact()) measure();
  });
  document.querySelectorAll("#app, #app > :is(.icon-bar, .control-bar, .looper-strip, .footer-bar)")
    .forEach((el) => watched.observe(el));
}
