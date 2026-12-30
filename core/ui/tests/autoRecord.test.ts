/**
 * Auto Record's flyout on the footer's Rec button (ts/autoRecord.ts).
 *
 *   - Rec opens it where the engine has Auto Record, and records at once where it does not.
 *   - It shows what is held, redraws while open, and stays open for the switch and the length.
 *   - Keep and Continue says how many bars it would save, and asks for that without New Riff.
 *   - The take the engine offers opens New Riff, marked where the last performance is.
 */
// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";

const setAutoRecord = vi.fn();
const keepAutoRecord = vi.fn();
const saveAutoRecord = vi.fn();
const getAutoRecordState = vi.fn();
vi.mock("../ts/bridge.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  setAutoRecord: (...args: unknown[]) => setAutoRecord(...args),
  keepAutoRecord: () => keepAutoRecord(),
  saveAutoRecord: () => saveAutoRecord(),
  getAutoRecordState: () => getAutoRecordState(),
}));
vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn(), clearNotification: vi.fn() }));

const { applyAutoRecordState, bindRecordButton } = await import("../ts/autoRecord.js");
const { closePopupMenu } = await import("../ts/popupMenu.js");
const { onRiffCaptureStopped } = await import("../ts/messages/captureHandlers.js");
const { uiState } = await import("../ts/state.js");

const ON = { available: true, enabled: true, seconds: 120, filledSeconds: 84, performanceSeconds: 43, performanceBars: 21 };
const record = vi.fn();
let button: HTMLButtonElement;

const row = (id: string): HTMLButtonElement | null => document.querySelector(`.popup-menu [data-menu-id="${id}"]`);
const menuText = (): string => document.querySelector(".popup-menu")?.textContent ?? "";

beforeEach(() => {
  closePopupMenu();
  document.body.innerHTML = `<button id="rec"></button><div id="riff-capture-modal" style="display:none"></div>
    <span id="riff-trim-start-label"></span><span id="riff-trim-end-label"></span>`;
  for (const mock of [setAutoRecord, keepAutoRecord, saveAutoRecord, record]) mock.mockReset();
  button = document.getElementById("rec") as HTMLButtonElement;
  bindRecordButton(button, record);
  applyAutoRecordState(ON);
});

describe("Auto Record's flyout", () => {
  // Bound while the page starts, before it can receive an answer: a request here was lost, and Rec recorded at once.
  it("leaves asking for the state to the start-up requests", () => {
    expect(getAutoRecordState).not.toHaveBeenCalled();
    const main = readFileSync(resolve(__dirname, "../ts/main.ts"), "utf8");
    expect(main.indexOf("getAutoRecordState();")).toBeGreaterThan(main.indexOf("window.IPlugReceiveData ="));
  });

  it("records at once where there is no Auto Record", () => {
    applyAutoRecordState({ ...ON, available: false });
    button.click();
    expect(record).toHaveBeenCalledOnce();
    expect(menuText()).toBe("");
    expect(button.classList.contains("is-auto-recording")).toBe(false);
  });

  it("offers recording, the switch, what is held and how long to keep", () => {
    button.click();
    expect(record).not.toHaveBeenCalled();
    expect(button.classList.contains("is-auto-recording")).toBe(true);
    expect(button.title).toContain("1:24");
    expect(menuText()).toContain("1:24 of playing held in memory");
    expect(row("toggle")?.getAttribute("aria-checked")).toBe("true");
    expect(row("keep")?.textContent).toContain("0:43");
    expect(row("length:120")?.getAttribute("aria-checked")).toBe("true");
    expect(document.querySelectorAll('[role="menuitemradio"]')).toHaveLength(5);
    row("record")?.click();
    expect(record).toHaveBeenCalledOnce();
    expect(menuText()).toBe("");
  });

  it("stays open and redraws as the engine answers", () => {
    button.click();
    row("length:300")?.click();
    expect(setAutoRecord).toHaveBeenLastCalledWith({ seconds: 300 });
    applyAutoRecordState({ ...ON, seconds: 300, filledSeconds: 0, performanceSeconds: 0 });
    expect(row("length:300")?.getAttribute("aria-checked")).toBe("true");
    expect(menuText()).toContain("Nothing played yet");
    expect(row("keep")?.disabled).toBe(true);
    row("toggle")?.click();
    expect(setAutoRecord).toHaveBeenLastCalledWith({ enabled: false });
    applyAutoRecordState({ ...ON, enabled: false, filledSeconds: 0 });
    expect(menuText()).toContain("Off");
    expect(row("length:300")?.disabled).toBe(true);
  });

  it("saves the last bars and leaves New Riff closed", () => {
    button.click();
    expect(row("save")?.textContent).toContain("21 bars");
    applyAutoRecordState({ ...ON, performanceBars: 1 });
    expect(row("save")?.textContent).toContain("1 bar");
    applyAutoRecordState({ ...ON, performanceBars: 0 });
    expect(row("save")?.disabled).toBe(true);
    applyAutoRecordState(ON);
    row("save")?.click();
    expect(saveAutoRecord).toHaveBeenCalledOnce();
    expect(keepAutoRecord).not.toHaveBeenCalled();
    expect(menuText()).toBe("");
    expect(document.getElementById("riff-capture-modal")?.style.display).toBe("none");
  });

  it("opens New Riff on the take it keeps, marked round the performance", () => {
    button.click();
    row("keep")?.click();
    expect(keepAutoRecord).toHaveBeenCalledOnce();
    expect(menuText()).toBe("");
    onRiffCaptureStopped({
      type: "riffCaptureStopped", source: "autoRecord", takeId: "take-auto", hasAudio: true, capturedSamples: 48000 * 80,
      sampleRate: 48000, waveformPeaks: [0.1, 0.5], trimStartRatio: 0.25, trimEndRatio: 0.5,
    } as never);
    expect(document.getElementById("riff-capture-modal")?.style.display).toBe("flex");
    expect(uiState.riffCapture.takeId).toBe("take-auto");
    expect(document.getElementById("riff-trim-start-label")?.textContent).toBe("20.00s");
    expect(document.getElementById("riff-trim-end-label")?.textContent).toBe("40.00s");
  });
});
