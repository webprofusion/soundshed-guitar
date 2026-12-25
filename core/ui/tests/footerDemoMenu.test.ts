/** The footer's demo clip has two controls beside its chooser: play, and "..." with repeat and the render. */
import { expect, it, vi } from "vitest";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));

document.body.innerHTML = `<div id="footer-demo-audio-container"></div>`;
const { applyDemoClips } = await import("../ts/demoAudio.js");
const { uiState } = await import("../ts/state.js");

const byId = (id: string) => document.getElementById(id) as HTMLElement;

it("switches repeat from the more menu, which stays open to show the tick", () => {
  applyDemoClips([{ id: "clip-1", title: "Clip 1" }]);
  const menu = byId("footer-demo-audio-actions-menu");
  const repeat = byId("footer-demo-audio-repeat");
  const onBar = Array.from(document.querySelectorAll("button:not([hidden])")).filter((button) => !menu.contains(button));
  expect(onBar.map((button) => button.id)).toEqual(["footer-play-demo-audio", "footer-demo-audio-actions-button"]);
  expect(repeat.getAttribute("role")).toBe("menuitemcheckbox");
  expect(repeat.getAttribute("aria-checked")).toBe("false");

  byId("footer-demo-audio-actions-button").click();
  repeat.click();
  expect(uiState.demoAudioRepeat).toBe(true);
  expect(repeat.getAttribute("aria-checked")).toBe("true");
  expect(menu.classList.contains("open")).toBe(true);
  repeat.click();
  expect(uiState.demoAudioRepeat).toBe(false);
  expect(repeat.getAttribute("aria-checked")).toBe("false");
});
