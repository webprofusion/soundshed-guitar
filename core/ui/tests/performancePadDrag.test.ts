/** A pad of the Performance tab dragged onto another trades presets with it. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const postMessage = vi.fn();
vi.mock("../ts/bridge.js", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), postMessage: (...args: unknown[]): unknown => postMessage(...args) }));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
// jsdom has no pointer capture. A browser gives the click of a press to what holds it.
const setPointerCapture = vi.fn();
HTMLElement.prototype.setPointerCapture = setPointerCapture;
document.body.innerHTML = '<section id="panel-performance"></section>';

const { uiState } = await import("../ts/state.js");
const { resetPointerDragForTests } = await import("../ts/pointerDrag.js");
const { applyPerformancePadAppSettings, initializePerformancePads } = await import("../ts/performancePads.js");

const slots = (): string[] => uiState.setlists![0].slots.map((slot) => slot.presetId ?? "");
const pad = (index: number): HTMLElement => document.querySelector<HTMLElement>(`.performance-setlist-pad-wrap[data-slot-index="${index}"]`)!;
const sent = (type: string): unknown[] => postMessage.mock.calls.map(([message]) => message as { type: string }).filter((message) => message.type === type);

function pointer(target: EventTarget, type: string, x: number, pointerType = "mouse"): void {
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: 10, button: 0 });
  Object.defineProperties(event, { pointerId: { value: 1 }, isPrimary: { value: true }, pointerType: { value: pointerType } });
  target.dispatchEvent(event);
}

/** Drags from `source` to over pad `to` and lets go there; -1 is off the pads. */
function drag(source: HTMLElement, to: number, pointerType = "mouse"): void {
  document.elementFromPoint = () => (to < 0 ? document.body : pad(to).querySelector("button"));
  pointer(source, "pointerdown", 10, pointerType);
  pointer(document, "pointermove", 200, pointerType);
  pointer(document, "pointerup", 200, pointerType);
  vi.runAllTimers();
}

beforeEach(() => {
  vi.useFakeTimers();
  postMessage.mockClear();
  uiState.presets = ["a", "b", "c", "d"].map((id) => ({ id, name: `Preset ${id}` })) as unknown as typeof uiState.presets;
  uiState.setlists = [{ id: "set-1", name: "Set 1", slots: ["a", "b", "c", "d"].map((presetId) => ({ presetId })) }] as never;
  uiState.activeSetlistId = "set-1";
  uiState.setlistCursorIndex = 3;
  initializePerformancePads();
  applyPerformancePadAppSettings({});
});

afterEach(() => {
  resetPointerDragForTests();
  vi.useRealTimers();
});

describe("a pad dragged onto another", () => {
  it("trades presets with it and leaves the rest, and the mark goes with its preset", () => {
    drag(pad(3), 1);
    expect(slots()).toEqual(["a", "d", "c", "b"]);
    expect(uiState.setlistCursorIndex).toBe(1);
    expect(sent("swapSetlistSlots")).toEqual([{ type: "swapSetlistSlots", setlistId: "set-1", fromIndex: 3, toIndex: 1 }]);
    expect(sent("setSetlistCursor")).toEqual([]);
    expect(pad(1).querySelector(".performance-pad-main")?.textContent).toBe("Preset d");
    expect(pad(1).querySelector(".is-active")).not.toBeNull();
  });

  it("moves to an empty pad, also one past the setlist's end", () => {
    uiState.setlists![0].slots = [{ presetId: "a" }] as never;
    uiState.setlistCursorIndex = 0;
    applyPerformancePadAppSettings({});
    drag(pad(0), 2);
    expect(slots()).toEqual(["", "", "a"]);
    expect(uiState.setlistCursorIndex).toBe(2);
  });

  it("shows its name by the pointer and marks the pad it is over", () => {
    document.elementFromPoint = () => pad(1);
    pointer(pad(3), "pointerdown", 10);
    pointer(document, "pointermove", 200);
    expect(document.querySelector(".preset-drag-preview")?.textContent).toBe("Preset d");
    expect(pad(1).classList.contains("drag-over")).toBe(true);
  });
});

it("leaves a plain press loading the pad's preset", async () => {
  pointer(pad(0).querySelector("button")!, "pointerdown", 10);
  pointer(document, "pointerup", 10);
  (setPointerCapture.mock.contexts.at(-1) as unknown as HTMLElement).click();
  await vi.runAllTimersAsync();
  expect(sent("setSetlistCursor")).toEqual([{ type: "setSetlistCursor", cursorIndex: 0 }]);
});

describe("a drag that changes nothing", () => {
  it.each([
    ["lands on its own pad", (): void => drag(pad(2), 2)],
    ["lands off the pads", (): void => drag(pad(2), -1)],
    ["starts on the save button", (): void => drag(pad(2).querySelector<HTMLElement>(".performance-pad-assign-btn")!, 0)],
    ["is a swipe rather than a held finger", (): void => drag(pad(2), 0, "touch")],
  ])("when it %s", (_name, act) => {
    act();
    expect(slots()).toEqual(["a", "b", "c", "d"]);
    expect(sent("swapSetlistSlots")).toEqual([]);
  });

  it("when the pad is empty", () => {
    uiState.setlists![0].slots = [{ presetId: "a" }] as never;
    applyPerformancePadAppSettings({});
    drag(pad(1), 0);
    expect(slots()).toEqual(["a"]);
  });

  it("when a footswitch has changed the setlist meanwhile", () => {
    uiState.setlists!.push({ id: "set-2", name: "Set 2", slots: [{ presetId: "c" }, { presetId: "d" }] } as never);
    document.elementFromPoint = () => pad(1);
    pointer(pad(0), "pointerdown", 10);
    pointer(document, "pointermove", 200);
    pointer(document, "pointerup", 200);
    uiState.activeSetlistId = "set-2";
    vi.runAllTimers();
    expect(sent("swapSetlistSlots")).toEqual([]);
  });
});
