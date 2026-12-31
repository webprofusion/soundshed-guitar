import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { readPagePart } from "./pageParts";

const sendGlobalChainParam = vi.fn();
vi.mock("../ts/bridge.js", () => ({
  sendGlobalChainParam,
  setParameter: vi.fn(),
  postMessage: vi.fn(),
}));

const { uiState } = await import("../ts/state.js");
const { EffectGuids } = await import("../ts/effectGuids.js");
const { EffectTypeRegistry } = await import("../ts/presetV2.js");
const transpose = await import("../ts/transposeSettings.js");

const PARAMETERS = [
  { key: "semitones", name: "Semitones", default: 0, min: -36, max: 12, unit: "st", step: 1 },
  { key: "mix", name: "Mix", default: 1, min: 0, max: 1, unit: "amount" },
  { key: "engine", name: "Engine", default: 1, min: 0, max: 1, unit: "enum", step: 1, labels: ["High Quality", "Low Latency"] },
  { key: "smoothChords", name: "Smooth Chords", default: 0, min: 0, max: 1, unit: "toggle" },
  { key: "toneCorrection", name: "Tone Correction", default: 30, min: 0, max: 200, unit: "%", step: 1 },
];

const trigger = () => document.getElementById("transpose-settings-trigger") as HTMLButtonElement;
const flyout = () => document.getElementById("transpose-settings-flyout") as HTMLElement;
const toggle = (key: string) => flyout().querySelector(`.flyout-param-toggle[data-param-key="${key}"]`) as HTMLInputElement;
const shown = (key: string) => flyout().querySelector(`.flyout-param-value[data-param-key="${key}"]`)?.textContent;

function setChain(params: Record<string, number>): void {
  uiState.globalSignalChain = {
    preChainGraph: { nodes: [{ id: "global_transpose", type: EffectGuids.kTranspose, params }], edges: [] },
  } as unknown as typeof uiState.globalSignalChain;
}

const node = () => uiState.globalSignalChain?.preChainGraph?.nodes[0];

function flip(key: string): void {
  toggle(key).checked = !toggle(key).checked;
  toggle(key).dispatchEvent(new Event("change"));
}

describe("the global transpose's flyout", () => {
  beforeAll(() => {
    document.body.innerHTML = readPagePart("input-control-group.html");
    transpose.initializeTransposeControls();
  });

  beforeEach(() => {
    if (!flyout().hidden) trigger().click();
    setChain({ semitones: -5, mix: 1, engine: 1, smoothChords: 0, toneCorrection: 30 });
    sendGlobalChainParam.mockClear();
  });

  it("stays closed until the engine's parameters have arrived", () => {
    trigger().click();
    expect(flyout().hidden).toBe(true);
    EffectTypeRegistry.register(EffectGuids.kTranspose, {
      type: EffectGuids.kTranspose,
      displayName: "Transpose",
      category: "pitch",
      requiresResource: false,
      parameters: PARAMETERS,
    });
    trigger().click();
    expect(flyout().hidden).toBe(false);
  });

  it("shows every parameter of the effect at the chain's values", () => {
    trigger().click();
    expect(PARAMETERS.map(({ key }) => shown(key))).toEqual(["-5 st", "1.00", "Low Latency", "Off", "30 %"]);
    expect(sendGlobalChainParam).not.toHaveBeenCalled();
  });

  it("sends a choice and records it on the node", () => {
    trigger().click();
    flip("engine");
    expect(sendGlobalChainParam).toHaveBeenCalledExactlyOnceWith("transpose.engine", 0);
    expect(node()?.params.engine).toBe(0);
    expect(shown("engine")).toBe("High Quality");
    flip("smoothChords");
    expect(sendGlobalChainParam).toHaveBeenLastCalledWith("transpose.smoothChords", 1);
  });

  it("resets everything, which turns the transpose off", () => {
    setChain({ semitones: -5, mix: 0.5, engine: 0, smoothChords: 1, toneCorrection: 150 });
    trigger().click();
    (flyout().querySelector(".flyout-settings-reset") as HTMLButtonElement).click();
    expect(node()?.params).toEqual({ semitones: 0, mix: 1, engine: 1, smoothChords: 0, toneCorrection: 30 });
    expect(sendGlobalChainParam).toHaveBeenCalledWith("transpose.enabled", false);
    expect(document.getElementById("transpose-value")?.textContent).toBe("+0 st");
    expect(shown("engine")).toBe("Low Latency");
  });

  it("follows a chain that changes while it is open, and closes on Escape", () => {
    trigger().click();
    setChain({ semitones: 3, mix: 1, engine: 1, smoothChords: 1, toneCorrection: 0 });
    transpose.syncTransposeControlsFromState();
    expect([shown("semitones"), shown("smoothChords"), shown("toneCorrection")]).toEqual(["3 st", "On", "0 %"]);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(flyout().hidden).toBe(true);
    expect(trigger().getAttribute("aria-expanded")).toBe("false");
  });
});
