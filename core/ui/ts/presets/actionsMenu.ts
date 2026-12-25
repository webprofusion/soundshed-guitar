/**
 * The "..." menu beside Save: everything that can be done to a preset besides stepping, saving and
 * hearting it. A choice closes the menu; New goes on to a small menu of its own (newPresetMenu.ts).
 */
import { presetExtraActionsBtn, presetExtraActionsMenu } from "./dom.js";
import { closePresetExtraActionsMenu, openPresetExtraActionsMenu, togglePresetExtraActionsMenu } from "./popover.js";

function choices(): HTMLButtonElement[] {
  return Array.from(presetExtraActionsMenu?.querySelectorAll<HTMLButtonElement>("[role=menuitem]") ?? [])
    .filter((item) => !item.hidden && !item.disabled);
}

function openAt(last: boolean): void {
  openPresetExtraActionsMenu();
  const items = choices();
  items[last ? items.length - 1 : 0]?.focus();
}

export function initializePresetActionsMenu(): void {
  presetExtraActionsBtn?.addEventListener("click", (event) => {
    event.stopPropagation();
    togglePresetExtraActionsMenu();
    // Opened with Enter or Space: the keyboard goes on into the menu.
    if (event.detail === 0 && presetExtraActionsMenu?.classList.contains("open")) {
      choices()[0]?.focus();
    }
  });
  presetExtraActionsBtn?.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      openAt(event.key === "ArrowUp");
    }
  });

  presetExtraActionsMenu?.addEventListener("click", (event) => {
    if (event.target instanceof Element && event.target.closest("[role=menuitem]")) {
      closePresetExtraActionsMenu();
    }
  });
  presetExtraActionsMenu?.addEventListener("keydown", (event) => {
    const items = choices();
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    let next: number;
    switch (event.key) {
      case "ArrowDown": next = (index + 1) % items.length; break;
      case "ArrowUp": next = (index - 1 + items.length) % items.length; break;
      case "Home": next = 0; break;
      case "End": next = items.length - 1; break;
      case "Tab": closePresetExtraActionsMenu(); return;
      default: return;
    }
    event.preventDefault();
    items[next]?.focus();
  });
}
