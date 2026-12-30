/** The pads' line: the steps and the setlist's name in its middle, what changes it at the right. */
import { expect, it, vi } from "vitest";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
window.IPlugSendMsg = () => {};
document.body.innerHTML = '<section id="panel-performance"></section>';

const { uiState } = await import("../ts/state.js");
const { applyPerformancePadAppSettings, initializePerformancePads } = await import("../ts/performancePads.js");

const actionsIn = (selector: string) =>
  [...document.querySelectorAll<HTMLElement>(`${selector} [data-performance-action]`)].map(
    (button) => button.dataset.performanceAction,
  );

it("steps before the name, with Edit, Add and the options at the right", () => {
  const slots = Array.from({ length: 7 }, (_, index) => ({ presetId: `p${index}` }));
  uiState.setlists = [{ id: "set-1", name: "Friday", slots }] as never;
  uiState.activeSetlistId = "set-1";
  initializePerformancePads();
  uiState.appSettings = { ...uiState.appSettings, "performancePads.padCount": 4 };
  applyPerformancePadAppSettings();

  expect(document.querySelectorAll(".performance-setlist-pad")).toHaveLength(4);
  const setlist = document.querySelector<HTMLElement>(".performance-bar-setlists")!;
  expect(actionsIn(".performance-bar-setlists")).toEqual(["bank-down", "bank-up"]);
  expect(setlist.lastElementChild?.textContent?.trim()).toBe("Friday");
  expect(actionsIn(".performance-pad-controls")).toEqual(["edit-setlist", "add-setlist", "options"]);
  expect(document.querySelector(".performance-setlist-pad-wrap .performance-pad-assign-btn")?.getAttribute("title")).toBe(
    "Apply current preset",
  );
});
