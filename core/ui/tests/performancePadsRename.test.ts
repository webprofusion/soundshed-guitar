/** A bank being named on the pads page outlasts whatever else changes a setting meanwhile. */
import { beforeEach, expect, it, vi } from "vitest";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
window.IPlugSendMsg = () => {};
document.body.innerHTML = '<section id="panel-performance"></section>';

const { uiState } = await import("../ts/state.js");
const { applyPerformancePadAppSettings, initializePerformancePads } = await import("../ts/performancePads.js");
const nameInput = () => document.querySelector<HTMLInputElement>("#performance-setlist-name");

beforeEach(() => {
  uiState.setlists = [{ id: "set-1", name: "Set 1", slots: [] }, { id: "set-2", name: "Set 2", slots: [] }] as never;
  uiState.activeSetlistId = "set-2"; // ends a rename the last test left open
  initializePerformancePads();
  applyPerformancePadAppSettings({});
  uiState.activeSetlistId = "set-1";
  applyPerformancePadAppSettings({});
  document.querySelector<HTMLElement>('[data-performance-action="edit-setlist"]')!.click();
  nameInput()!.value = "Friday ni";
});

it("keeps what was typed when a setting changes", () => {
  uiState.setlists![1].name = "Changed"; // so the pads are drawn again
  applyPerformancePadAppSettings({});
  expect(nameInput()?.value).toBe("Friday ni");
  expect(document.activeElement).toBe(nameInput());
});

it("stops when another bank is shown", () => {
  uiState.activeSetlistId = "set-2";
  applyPerformancePadAppSettings({});
  expect(nameInput()).toBeNull();
});
