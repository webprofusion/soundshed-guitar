/** The MIDI window lists the player's mappings and nothing else; Add mapping reaches the rest. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AutomationSlot } from "../ts/types.js";
import { readPagePart } from "./pageParts";

const { postMessage } = vi.hoisted(() => ({ postMessage: vi.fn() }));
vi.mock("../ts/bridge.js", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), postMessage, setAppSetting: vi.fn() }));

document.body.innerHTML = `<div id="notification-area"></div><button id="footer-midi-btn"></button>${readPagePart("modals/midi-modal.html")}`;
const { applyAutomationState, handleMidiLearnCapture, initializeAutomationPanel } = await import("../ts/automationPanel.js");
const { uiState } = await import("../ts/state.js");
const { EffectTypeRegistry } = await import("../ts/presetV2.js");

const midi = (controller: number) => ({ eventType: 0, channel: 0, controller, mode: 0 });
const slot = (state: Partial<AutomationSlot>): AutomationSlot =>
  ({ isDefault: false, presetId: "", value: 0, midiMap: null, keyMap: [], ...state }) as unknown as AutomationSlot;
const bankUp = slot({ slotId: "setlist.bankUp", label: "Bank Up", address: "setlist.bankUp", isDefault: true });
const next = slot({ slotId: "preset.next", label: "Next Preset", address: "preset.next", isDefault: true });
const registry = [bankUp, next].map(({ address, label }) =>
  ({ address, label, unit: "", min: 0, max: 1, isStepped: false, isTrigger: true }));

const list = (id: string): HTMLElement => document.getElementById(id)!;
const names = (id = "automation-slots-list"): string[] =>
  [...list(id).querySelectorAll(".automation-slot-label")].map((label) => label.firstChild?.textContent ?? "");
const sent = (type: string): unknown[] => postMessage.mock.calls.map(([message]) => message as { type: string }).filter((message) => message.type === type);
const press = (selector: string): void => document.querySelector<HTMLElement>(selector)!.click();

function show(slots: AutomationSlot[], maxCustomSlots = 16): void {
  applyAutomationState({ slots, registry, maxCustomSlots, keyLearnSlotId: "" });
}

function choose(host: string, address: string): void {
  press(`#${host} [data-add="open"]`);
  press(`#${host} [data-target-address="${address}"]`);
}

initializeAutomationPanel();

beforeEach(() => {
  const modal = document.getElementById("midi-modal")!;
  if (modal.style.display === "flex") press("#midi-close-btn");
  uiState.presets = [{ id: "p1", name: "Clean" }] as never;
  show([bankUp, next]);
  press("#footer-midi-btn");
  postMessage.mockClear();
});

describe("the MIDI mappings", () => {
  it("start with none, and say how to make one", () => {
    expect(list("automation-slots-list").textContent?.trim()).toBe("No mappings yet.");
    expect(document.querySelector(".midi-help")?.textContent).toContain("choose MIDI Learn");
    expect(document.querySelector<HTMLDetailsElement>(".midi-output")?.open).toBe(false);
  });

  it("list what is mapped, in words, without addresses or empty places", () => {
    show([
      slot({ slotId: "preset.1", label: "Amp: Gain", address: "node.x.gain", presetId: "p1", midiMap: midi(9) as never }),
      slot({ slotId: "custom.1", label: "My wah", address: "preset.next" }),
      bankUp,
      { ...next, midiMap: midi(7) as never },
    ]);
    expect(names()).toEqual(["Next Preset", "My wah", "Amp: Gain"]);
    const text = list("automation-slots-list").textContent ?? "";
    expect(text).toContain("Only in Clean");
    expect(text).toContain("No MIDI control yet");
    expect(text).not.toMatch(/node\.x|preset\.next|\.\.1|—/);
  });

  it("add one to a default slot in one step, and keep it out of the list when learning is cancelled", () => {
    choose("automation-add-mapping", "setlist.bankUp");
    expect(sent("setAutomationSlot")).toEqual([]);
    expect(sent("armMidiLearn")).toEqual([{ type: "armMidiLearn", slotId: "setlist.bankUp" }]);
    expect(names()).toEqual(["Bank Up"]);
    expect(list("automation-slots-list").textContent).toContain("Move a MIDI control…");
    expect(document.querySelector('#automation-add-mapping [data-add="open"]')).not.toBeNull();

    press(".automation-learn-btn");
    expect(sent("cancelMidiLearn")).toHaveLength(1);
    expect(names()).toEqual([]);
  });

  it("make a slot for a target that has none, before learning on it", () => {
    press('#automation-add-mapping [data-add="open"]');
    const address = [...list("automation-add-mapping").querySelectorAll<HTMLElement>("[data-target-address]")].map((row) => row.dataset.targetAddress!).find((value) => value.startsWith("node."))!;
    press('#automation-add-mapping [data-add="close"]');
    choose("automation-add-mapping", address);
    expect(postMessage.mock.calls.map(([message]) => (message as { type: string }).type)).toEqual(["setAutomationSlot", "armMidiLearn"]);
    expect(sent("setAutomationSlot")[0]).toMatchObject({ slotId: "custom.1", address });
    handleMidiLearnCapture({ slotId: "custom.1", eventType: 0, channel: 0, controller: 1 });
  });

  it("offer the playing preset's effects first, then the app's controls, then every effect, closed", () => {
    const delay = { type: "test-delay", displayName: "Echo", category: "delay", description: "", requiresResource: false,
      parameters: [{ key: "time", name: "Time", default: 1, min: 0, max: 2, unit: "", advanced: false }] };
    EffectTypeRegistry.register(delay.type, delay as never);
    uiState.activePresetDraft = { id: "p1", name: "Clean", graph: { nodes: [{ id: "a", type: delay.type }, { id: "b", type: delay.type }], edges: [] } } as never;
    press('#automation-add-mapping [data-add="open"]');
    const host = list("automation-add-mapping");
    const sections = [...host.querySelectorAll<HTMLElement>(".automation-target-section")];
    expect(sections.map((section) => section.firstElementChild?.textContent)).toEqual(["In this preset", "App", "All effects"]);
    expect(sections[0].querySelectorAll(`[data-target-address="node.${delay.type}.enabled"]`)).toHaveLength(1);
    expect((sections[2] as HTMLDetailsElement).open).toBe(false);

    const search = host.querySelector("input")!;
    const find = (text: string) => {
      search.value = text;
      search.dispatchEvent(new Event("input"));
      return [...host.querySelectorAll<HTMLElement>("[data-target-address]")].map((row) => row.dataset.targetAddress);
    };
    expect(find("next preset")).toEqual(["preset.next"]);
    expect(find("zzzz")).toEqual([]);
    expect(host.textContent).toContain("No controls match.");
    uiState.activePresetDraft = null;
  });

  it("say so when there is no room for another", () => {
    show([bankUp, slot({ slotId: "custom.1", label: "One", address: "a" })], 1);
    press('#automation-add-mapping [data-add="open"]');
    const address = [...list("automation-add-mapping").querySelectorAll<HTMLElement>("[data-target-address]")].map((row) => row.dataset.targetAddress!).find((value) => value.startsWith("node."))!;
    press(`#automation-add-mapping [data-target-address="${address}"]`);
    expect(postMessage).not.toHaveBeenCalled();
    expect(document.getElementById("notification-area")!.textContent).toContain("all 1 mappings are in use");
  });

  it("take away the mapping but keep a slot that something else uses", () => {
    const key = [{ key: "z", mode: 0, value: 1 }];
    show([
      { ...next, midiMap: midi(7) as never },
      slot({ slotId: "custom.1", label: "With a key", address: "a", midiMap: midi(8) as never, keyMap: key as never }),
      slot({ slotId: "custom.2", label: "Alone", address: "b", midiMap: midi(9) as never }),
    ]);
    for (const id of ["preset.next", "custom.1", "custom.2"]) press(`.automation-remove-btn[data-slot-id="${id}"]`);
    expect(postMessage.mock.calls.map(([message]) => message as unknown)).toEqual([
      { type: "setAutomationSlot", slotId: "preset.next", midiMap: null },
      { type: "setAutomationSlot", slotId: "custom.1", midiMap: null },
      { type: "removeAutomationSlot", slotId: "custom.2" },
    ]);
  });
});

describe("the key mappings", () => {
  it("list the mapped keys only, and add one in the same way", () => {
    show([{ ...bankUp, keyMap: [{ key: "z", mode: 0, value: 1 }] as never }, next]);
    expect(names("keyboard-slots-list")).toEqual(["Bank Up"]);
    expect(document.querySelector(".automation-slot-key-display")?.textContent).toBe("z");

    choose("keyboard-add-mapping", "preset.next");
    expect(sent("armKeyLearn")).toEqual([{ type: "armKeyLearn", slotId: "preset.next" }]);
    expect(names("keyboard-slots-list")).toEqual(["Bank Up", "Next Preset"]);
  });
});
