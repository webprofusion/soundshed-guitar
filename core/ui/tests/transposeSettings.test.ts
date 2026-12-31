import { beforeEach, describe, expect, it, vi } from "vitest";
import { readPagePart } from "./pageParts";

const sendGlobalChainParam = vi.fn();
vi.mock("../ts/bridge.js", () => ({ sendGlobalChainParam }));

const PERFORMANCE_PANEL = readPagePart("panels/settings-performance.html");

const { uiState } = await import("../ts/state.js");
const { EffectGuids } = await import("../ts/effectGuids.js");
const settings = await import("../ts/settings/transposeSettings.js");

function input(id: string): HTMLInputElement {
  return document.getElementById(id) as HTMLInputElement;
}

const smoothChords = () => input("transpose-smooth-chords-toggle");
const toneCorrection = () => input("transpose-tone-correction");
const toneCorrectionText = () => document.getElementById("transpose-tone-correction-value")?.textContent;

function setChain(params: Record<string, number>): void {
  uiState.globalSignalChain = {
    preChainGraph: { nodes: [{ id: "global_transpose", type: EffectGuids.kTranspose, params }], edges: [] },
  } as unknown as typeof uiState.globalSignalChain;
}

function chainParams(): Record<string, unknown> | undefined {
  return uiState.globalSignalChain?.preChainGraph?.nodes[0].params;
}

beforeEach(() => {
  sendGlobalChainParam.mockClear();
  document.body.innerHTML = PERFORMANCE_PANEL;
  setChain({ semitones: -5 });
});

describe("the global transpose's settings", () => {
  it("show off for values the chain does not have", () => {
    settings.initTransposeSettings();
    expect(smoothChords().checked).toBe(false);
    expect(toneCorrection().value).toBe("0");
    expect(toneCorrectionText()).toBe("Off");
    expect(sendGlobalChainParam).not.toHaveBeenCalled();
  });

  it("send Smooth Chords as a switch and record it on the node", () => {
    settings.initTransposeSettings();
    smoothChords().checked = true;
    smoothChords().dispatchEvent(new Event("change"));
    expect(sendGlobalChainParam).toHaveBeenCalledExactlyOnceWith("transpose.smoothChords", true);
    expect(chainParams()?.smoothChords).toBe(1);
  });

  it("send Tone Correction as a percentage while it is dragged", () => {
    settings.initTransposeSettings();
    toneCorrection().value = "150";
    toneCorrection().dispatchEvent(new Event("input"));
    expect(sendGlobalChainParam).toHaveBeenCalledExactlyOnceWith("transpose.toneCorrection", 150);
    expect(chainParams()?.toneCorrection).toBe(150);
    expect(toneCorrectionText()).toBe("150%");
  });

  it("follow a chain that arrives after the panel binds", () => {
    settings.initTransposeSettings();
    setChain({ toneCorrection: 200 });
    settings.refreshTransposeSettings();
    expect(smoothChords().checked).toBe(false);
    expect(toneCorrection().value).toBe("200");
    expect(toneCorrectionText()).toBe("200%");
  });
});
