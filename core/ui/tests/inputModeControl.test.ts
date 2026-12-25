/**
 * The input mode dropdown under the IN readout: the trigger shows the mode's name,
 * the flyout lists the modes with what each needs, choosing one sends it (and stores it in the
 * standalone app), and a DAW leaves only the track's own layout and dual mono.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type * as InputModeModule from "../ts/inputMode.js";
import { readPagePart } from "./pageParts";
import cases from "../data/logic-cases.json";

type Sent = { type: string; [key: string]: unknown };

const INPUT_GROUP = readPagePart("input-control-group.html");

let inputMode: typeof InputModeModule;
let sent: Sent[];

const trigger = (): HTMLButtonElement => document.getElementById("input-mode-trigger") as HTMLButtonElement;
const flyout = (): HTMLDivElement => document.getElementById("input-mode-flyout") as HTMLDivElement;
const options = (): HTMLButtonElement[] => Array.from(flyout().querySelectorAll<HTMLButtonElement>(".input-mode-option"));
const option = (mode: string): HTMLButtonElement => {
  const found = options().find((candidate) => candidate.dataset.mode === mode);
  if (!found) {
    throw new Error(`no option for ${mode}`);
  }
  return found;
};
const describedAs = (mode: string): string => option(mode).querySelector(".input-mode-option-description")?.textContent ?? "";
const triggerLabel = (): string => trigger().querySelector(".input-mode-trigger-label")?.textContent ?? "";
const inputModeMessages = (): Sent[] => sent.filter((message) => message.type === "setInputMode");
const settingsWritten = (): Sent[] => sent.filter((message) => message.type === "setSetting");

function key(target: HTMLElement, name: string): void {
  target.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }));
}

async function start(standalone: boolean, appSettings: Record<string, unknown> = {}): Promise<void> {
  document.body.className = standalone ? "is-standalone" : "";
  document.body.innerHTML = `<section class="control-bar"><div class="control-bar-group">${INPUT_GROUP}</div></section>`;
  vi.resetModules();
  const { uiState } = await import("../ts/state.js");
  uiState.appSettings = appSettings;
  inputMode = await import("../ts/inputMode.js");
  inputMode.initializeInputModeControls();
}

/** The engine's reply, as LogicCasesTests.cpp checks that it words it. */
function engineSays(name: string): void {
  const found = cases.inputMode.find((candidate) => candidate.name === name);
  if (!found) {
    throw new Error(`no input mode case called ${name}`);
  }
  inputMode.handleInputModeChanged({ ...found.input, ...found.shows } as InputModeModule.InputModeChangedPayload);
}

beforeEach(() => {
  sent = [];
  window.IPlugSendMsg = (payload: string) => {
    sent.push(JSON.parse(payload) as Sent);
  };
});

afterEach(() => {
  delete window.IPlugSendMsg;
});

describe("in the standalone app", () => {
  it("shows the stored mode under the knob and applies it", async () => {
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 1 });
    engineSays("mono2");

    expect(triggerLabel()).toBe("Mono In 2");
    expect(trigger().querySelectorAll("svg")).toHaveLength(1); // the chevron, no routing icon
    // Under the IN readout, but not in its .knob-control, where MIDI learn would find the knob.
    expect(trigger().previousElementSibling?.id).toBe("input-control");
    expect(trigger().closest(".knob-control")).toBeNull();
    expect(inputModeMessages().at(-1)).toMatchObject({ mode: "mono2", monoMode: true, inputChannel: 1, dualMono: false });
  });

  it("lists every mode, ticks the current one, and switches on a click", async () => {
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 1 });
    engineSays("mono2");

    trigger().click();
    expect(flyout().hidden).toBe(false);
    expect(trigger().getAttribute("aria-expanded")).toBe("true");
    expect(flyout().parentElement).toBe(document.body);
    expect(options().map((candidate) => candidate.dataset.mode)).toEqual(["mono1", "mono2", "monoSum", "stereo", "dualMono"]);
    expect(options().filter((candidate) => candidate.getAttribute("aria-checked") === "true").map((c) => c.dataset.mode)).toEqual(["mono2"]);
    expect(options().every((candidate) => candidate.querySelector(".input-mode-option-icon svg"))).toBe(true);
    expect(flyout().querySelector(".input-mode-flyout-running")).toBeNull();

    sent = [];
    option("stereo").click();

    expect(inputModeMessages()).toEqual([{ type: "setInputMode", mode: "stereo", monoMode: false, inputChannel: 0, dualMono: false }]);
    expect(settingsWritten().map((message) => [message.key, message.value])).toEqual([
      ["inputChannel.monoMode", false],
      ["inputChannel.mono", 0],
      ["inputChannel.dualMono", false],
    ]);
    expect(flyout().hidden).toBe(true);
    expect(document.activeElement).toBe(trigger());
    expect(triggerLabel()).toBe("Stereo");
  });

  it("greys what a one-input device cannot give, and flags the mode that fell back", async () => {
    await start(true);
    engineSays("stereo, one input");

    expect(trigger().classList.contains("is-fallback")).toBe(true);
    expect(trigger().title).toContain("Running in mono");

    trigger().click();
    expect(option("mono1").disabled).toBe(false);
    for (const mode of ["mono2", "monoSum", "stereo"]) {
      expect(option(mode).disabled).toBe(true);
      expect(describedAs(mode)).toBe("Needs a second input");
    }
    expect(describedAs("dualMono")).toBe("Needs two inputs and two outputs");
    expect(flyout().querySelector(".input-mode-flyout-running")?.textContent).toBe("Running mono");
    expect(flyout().querySelector(".input-mode-note")?.textContent).toContain("one input");

    sent = [];
    option("stereo").click();
    expect(inputModeMessages()).toEqual([]);
  });

  it("marks dual mono when hosted plugins still hear both inputs", async () => {
    await start(true);
    engineSays("dual mono, two hosted plugins");

    expect(triggerLabel()).toBe("Dual mono");
    expect(trigger().classList.contains("has-shared-plugins")).toBe(true);
    expect(trigger().classList.contains("is-fallback")).toBe(false);
    expect(trigger().title).toContain("2 hosted plugins hear both inputs");
  });

  it("works from the keyboard and closes on Escape or a click elsewhere", async () => {
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 2 });
    engineSays("monoSum");

    trigger().focus();
    key(trigger(), "ArrowDown");
    expect(flyout().hidden).toBe(false);
    expect(document.activeElement).toBe(option("monoSum"));

    key(flyout(), "ArrowDown");
    expect(document.activeElement).toBe(option("stereo"));
    key(flyout(), "End");
    expect(document.activeElement).toBe(option("dualMono"));
    key(flyout(), "ArrowDown");
    expect(document.activeElement).toBe(option("mono1"));

    key(flyout(), "Escape");
    expect(flyout().hidden).toBe(true);
    expect(document.activeElement).toBe(trigger());

    trigger().click();
    expect(flyout().hidden).toBe(false);
    document.body.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
    expect(flyout().hidden).toBe(true);

    // Opened with the mouse the focus stays on the button, which takes Escape itself.
    trigger().click();
    key(trigger(), "Escape");
    expect(flyout().hidden).toBe(true);
  });
});

describe("in a DAW", () => {
  it("offers the track's own layout and dual mono, which a mono track cannot have", async () => {
    await start(false);
    expect(inputModeMessages()).toEqual([{ type: "setInputMode" }]);

    engineSays("DAW, mono track");
    expect(triggerLabel()).toBe("Track");
    expect(trigger().title).toContain("Mono, as the track is");
    expect(trigger().classList.contains("is-fallback")).toBe(false);

    trigger().click();
    expect(options().map((candidate) => candidate.dataset.mode)).toEqual(["stereo", "dualMono"]);
    expect(describedAs("stereo")).toBe("Mono, as the track is");
    expect(option("dualMono").disabled).toBe(true);
    expect(describedAs("dualMono")).toBe("Needs a stereo track");
  });

  it("keeps dual mono with the instance, not in shared settings", async () => {
    await start(false);
    engineSays("DAW, stereo track");
    expect(trigger().title).toContain("Stereo, as the track is");

    trigger().click();
    sent = [];
    option("dualMono").click();

    expect(inputModeMessages()).toEqual([{ type: "setInputMode", mode: "dualMono", monoMode: false, inputChannel: 0, dualMono: true }]);
    expect(settingsWritten()).toEqual([]);
    expect(triggerLabel()).toBe("Dual mono");
  });
});

describe("other-input signal switch hint popover", () => {
  const hint = (): HTMLDivElement | null => document.getElementById("input-mode-switch-hint") as HTMLDivElement | null;

  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows a popover near the input selector and switches on click", async () => {
    vi.useFakeTimers();
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 0 });
    engineSays("mono1");

    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });

    const el = hint();
    expect(el).not.toBeNull();
    expect(el?.hidden).toBe(false);
    expect(el?.parentElement).toBe(document.body);
    expect(el?.hasAttribute("data-control-bar-popover")).toBe(true);
    expect(el?.getAttribute("role")).toBe("status");
    expect(el?.querySelector(".input-mode-switch-hint-title")?.textContent).toBe("Signal on Input 2");
    expect(el?.querySelector(".input-mode-switch-hint-subtitle")?.textContent).toBe("Input 1 is currently selected.");
    expect(el?.querySelector(".input-mode-switch-hint-switch")?.textContent).toBe("Switch to Input 2");

    sent = [];
    (el?.querySelector(".input-mode-switch-hint-switch") as HTMLButtonElement).click();

    expect(el?.hidden).toBe(true);
    expect(triggerLabel()).toBe("Mono In 2");
    expect(inputModeMessages()).toEqual([{ type: "setInputMode", mode: "mono2", monoMode: true, inputChannel: 1, dualMono: false }]);
    expect(settingsWritten().map((message) => [message.key, message.value])).toEqual([
      ["inputChannel.monoMode", true],
      ["inputChannel.mono", 1],
      ["inputChannel.dualMono", false],
    ]);
  });

  it("stays until the signal stops, and comes back when it does", async () => {
    vi.useFakeTimers();
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 0 });
    engineSays("mono1");

    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    vi.advanceTimersByTime(10 * 60 * 1000);
    expect(hint()?.hidden).toBe(false);
    // The same mode sent again, as when the device's channels change, is no answer.
    engineSays("mono1");
    expect(hint()?.hidden).toBe(false);

    inputMode.handleOtherInputSignalEnded();
    expect(hint()?.hidden).toBe(true);
    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    expect(hint()?.hidden).toBe(false);
  });

  it("takes choosing the input in use as an answer", async () => {
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 0 });
    engineSays("mono1");
    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    trigger().click();
    (flyout().querySelector('[aria-checked="true"]') as HTMLElement).click();
    expect(flyout().hidden).toBe(true);
    expect(hint()?.hidden).toBe(true);
  });

  it("suppresses the dismissed channel pair until input mode changes", async () => {
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 0 });
    engineSays("mono1");

    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    expect(hint()?.hidden).toBe(false);

    (hint()?.querySelector(".input-mode-switch-hint-close") as HTMLButtonElement).click();
    expect(hint()?.hidden).toBe(true);

    // Same pair stays suppressed.
    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    expect(hint()?.hidden).toBe(true);

    // Switching mode clears suppression.
    engineSays("mono2");
    inputMode.handleOtherInputSignalDetected({ activeChannel: 0, selectedChannel: 1, suggestedMode: "mono1" });
    expect(hint()?.hidden).toBe(false);
    expect(hint()?.querySelector(".input-mode-switch-hint-title")?.textContent).toBe("Signal on Input 1");
  });

  it("hides when opening the input mode flyout and ignores DAW or single-input states", async () => {
    await start(true, { "inputChannel.monoMode": true, "inputChannel.mono": 0 });
    engineSays("mono1");

    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    expect(hint()?.hidden).toBe(false);

    trigger().click();
    expect(flyout().hidden).toBe(false);
    expect(hint()?.hidden).toBe(true);

    // A signal that starts while the flyout is open waits for it to close: the engine says it once.
    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    expect(hint()?.hidden).toBe(true);
    flyout().dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(hint()?.hidden).toBe(false);

    // Single-input device cannot switch to mono2.
    engineSays("mono, one input");
    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    expect(hint()?.hidden).toBe(true);

    // DAW mode ignores hints.
    await start(false);
    engineSays("DAW, stereo track");
    inputMode.handleOtherInputSignalDetected({ activeChannel: 1, selectedChannel: 0, suggestedMode: "mono2" });
    expect(hint()).toBeNull();
  });
});
