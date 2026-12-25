import { getUiZoom } from "../pointerDrag.js";
import { createDefaultPreset } from "./saveModal.js";
import { tr, trHtml } from "../i18n.js";

const TRIGGERS = "#preset-new-btn, #create-default-preset";

/** Where the menu hangs: New is an entry of the preset "..." menu, which closes, so that menu's button. */
function anchorFor(trigger: HTMLButtonElement): HTMLButtonElement {
  const inActionsMenu = trigger.closest("#preset-extra-actions-menu") !== null;
  return (inActionsMenu ? document.getElementById("preset-extra-actions-btn") as HTMLButtonElement | null : null) ?? trigger;
}

/** The menu's own button, whose next press closes it. The "..." button opens its own menu instead. */
function isOwnTrigger(target: Node): boolean {
  return Boolean(anchor?.matches(TRIGGERS) && anchor.contains(target));
}
let initialized = false;
let menu: HTMLDivElement | null = null;
let anchor: HTMLButtonElement | null = null;

function closeMenu(restoreFocus = false): void {
  menu?.remove();
  menu = null;
  anchor?.setAttribute("aria-expanded", "false");
  if (restoreFocus) {
    anchor?.focus();
  }
  anchor = null;
}

function openMenu(button: HTMLButtonElement, last = false): void {
  closeMenu();
  anchor = button;
  menu = document.createElement("div");
  menu.id = "new-preset-menu";
  menu.className = "preset-folder-menu";
  menu.setAttribute("role", "menu");
  menu.setAttribute("aria-label", tr("common.newPreset"));
  menu.setAttribute("data-control-bar-popover", "");
  menu.innerHTML = `
    <button class="preset-folder-menu-item" type="button" role="menuitem" data-configuration="empty">${trHtml("common.emptyPreset")}</button>
    <button class="preset-folder-menu-item" type="button" role="menuitem" data-configuration="basic">${trHtml("app.basicSignalChain")}</button>
  `;
  menu.addEventListener("click", (event) => {
    const option = event.target instanceof Element
      ? event.target.closest<HTMLButtonElement>("[data-configuration]") : null;
    const configuration = option?.dataset.configuration;
    if (configuration !== "empty" && configuration !== "basic") {
      return;
    }
    closeMenu(true);
    void createDefaultPreset(configuration);
  });
  menu.addEventListener("keydown", (event) => {
    if (!menu) {
      return;
    }
    const options = Array.from(menu.querySelectorAll<HTMLButtonElement>("button"));
    const index = options.indexOf(document.activeElement as HTMLButtonElement);
    let next: number;
    switch (event.key) {
      case "ArrowDown": next = (index + 1) % options.length; break;
      case "ArrowUp": next = (index - 1 + options.length) % options.length; break;
      case "Home": next = 0; break;
      case "End": next = options.length - 1; break;
      default: return;
    }
    event.preventDefault();
    options[next]?.focus();
  });
  document.body.append(menu);
  button.setAttribute("aria-expanded", "true");

  const zoom = getUiZoom();
  const rect = button.getBoundingClientRect();
  const width = window.innerWidth / zoom;
  const height = window.innerHeight / zoom;
  const margin = 8;
  menu.style.maxWidth = `${Math.max(0, width - margin * 2)}px`;
  menu.style.maxHeight = `${Math.max(0, height - margin * 2)}px`;
  menu.style.overflowY = "auto";
  const left = Math.max(margin, Math.min(rect.left / zoom, width - menu.offsetWidth - margin));
  const below = rect.bottom / zoom + 6;
  const top = below + menu.offsetHeight <= height - margin
    ? below : Math.max(margin, rect.top / zoom - menu.offsetHeight - 6);
  menu.style.left = `${Math.round(left)}px`;
  menu.style.top = `${Math.round(top)}px`;
  const options = menu.querySelectorAll<HTMLButtonElement>("button");
  options[last ? options.length - 1 : 0]?.focus();
}

export function initializeNewPresetMenu(): void {
  if (initialized) {
    return;
  }
  initialized = true;
  // Delegation also covers the details pane's button, which is rebuilt on preset changes.
  document.addEventListener("click", (event) => {
    const button = event.target instanceof Element
      ? event.target.closest<HTMLButtonElement>(TRIGGERS) : null;
    if (!button || button.disabled) {
      return;
    }
    if (anchor === button) {
      closeMenu(true);
    } else {
      openMenu(anchorFor(button));
    }
  });
  document.addEventListener("pointerdown", (event) => {
    if (event.target instanceof Node && !menu?.contains(event.target) && !isOwnTrigger(event.target)) {
      closeMenu();
    }
  }, true);
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && menu) {
      event.preventDefault();
      event.stopPropagation();
      closeMenu(true);
      return;
    }
    const button = event.target instanceof Element
      ? event.target.closest<HTMLButtonElement>(TRIGGERS) : null;
    if (button && !button.disabled && anchorFor(button) === button && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault();
      openMenu(button, event.key === "ArrowUp");
    }
  });
  // Focus landing on the page itself is focus cleared, not moved: WebKit on macOS does
  // not focus a button that is clicked, so the press on a template takes focus off the
  // highlighted item and gives it to <html>. Closing on that lost every choice in the
  // macOS app (traced in the Standalone), so only focus reaching another element counts.
  document.addEventListener("focusin", (event) => {
    const target = event.target;
    if (target === document.documentElement || target === document.body) {
      return;
    }
    if (target instanceof Node && !menu?.contains(target) && !isOwnTrigger(target)) {
      closeMenu();
    }
  });
  // Only a scroll that moves the button the menu hangs from closes it. Any scroll
  // elsewhere in the page (a list, the log, the chain settling its layout) used to
  // close it too, and one landing between the press on a template and its click
  // lost the choice. The window losing focus no longer closes it either: choosing a
  // template did nothing in the macOS WKWebView, and a blur arriving with the press
  // would do exactly that. Outside presses, Escape and focus moving away still close it.
  document.addEventListener("scroll", (event) => {
    const target = event.target;
    if (!menu || !anchor || (target instanceof Node && menu.contains(target))) {
      return;
    }
    if (target === document || (target instanceof Node && target.contains(anchor))) {
      closeMenu();
    }
  }, true);
  window.addEventListener("resize", () => closeMenu());
}
