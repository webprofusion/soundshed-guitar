/**
 * The preset bar is New, Save and "..." over arrows, heart and name. Everything else is in the "..." menu, which
 * the keyboard can open, walk and leave, and which closes on a choice.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { readPagePart } from "./pageParts";

document.body.innerHTML = readPagePart("preset-toolbar-row.html") + readPagePart("preset-selector-row.html");
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));

const { initializePresetActionsMenu } = await import("../ts/presets/actionsMenu.js");
const { closePresetExtraActionsMenu } = await import("../ts/presets/popover.js");
initializePresetActionsMenu();

const byId = (id: string) => document.getElementById(id) as HTMLButtonElement;
const more = byId("preset-extra-actions-btn");
const menu = byId("preset-extra-actions-menu");
const isOpen = () => menu.classList.contains("open") && more.getAttribute("aria-expanded") === "true";
const key = (element: Element, value: string) =>
  element.dispatchEvent(new KeyboardEvent("keydown", { key: value, bubbles: true, cancelable: true }));

beforeEach(() => closePresetExtraActionsMenu());

describe("the preset bar", () => {
  it("has seven controls outside the menu, New first", () => {
    const onBar = Array.from(document.querySelectorAll("button")).filter((button) => !menu.contains(button));
    expect(onBar.map((button) => button.id)).toEqual([
      "preset-new-btn", "preset-save-btn", "preset-extra-actions-btn",
      "prev-preset", "preset-favorite", "preset-chooser-label", "next-preset",
    ]);
  });

  it("keeps every other command in the menu", () => {
    for (const id of ["preset-save-as-btn", "preset-edit-btn", "preset-random-btn",
      "preset-history-back-item", "preset-history-forward-item", "preset-publish-btn", "preset-export-btn",
      "preset-import-btn", "preset-delete-btn"]) {
      expect(menu.contains(byId(id)), id).toBe(true);
      expect(byId(id).textContent?.trim(), id).not.toBe("");
    }
  });
});

describe("the preset actions menu", () => {
  it("closes on a choice and leaves the focus on its button", () => {
    more.click();
    expect(isOpen()).toBe(true);
    byId("preset-export-btn").focus();
    byId("preset-export-btn").click();
    expect(isOpen()).toBe(false);
    expect(document.activeElement).toBe(more);
  });

  it("stays open for a press between its entries", () => {
    more.click();
    menu.querySelector<HTMLElement>("[role=separator]")!.click();
    expect(isOpen()).toBe(true);
  });

  it("opens from the arrow keys and skips what cannot be chosen", () => {
    key(more, "ArrowUp");
    expect(isOpen()).toBe(true);
    expect(document.activeElement).toBe(byId("preset-delete-btn"));
    key(document.activeElement!, "ArrowDown");
    expect(document.activeElement).toBe(byId("preset-save-as-btn"));
    byId("preset-random-btn").focus();
    key(document.activeElement!, "ArrowDown"); // Back and Forward are disabled: nothing loaded yet
    expect(document.activeElement).toBe(byId("preset-publish-btn"));
    key(document.activeElement!, "Tab");
    expect(isOpen()).toBe(false);
  });
});
