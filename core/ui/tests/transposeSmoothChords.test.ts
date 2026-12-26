import { beforeEach, describe, expect, it, vi } from "vitest";
import { readPagePart } from "./pageParts";

const sendGlobalChainParam = vi.fn();
vi.mock("../ts/bridge.js", () => ({ sendGlobalChainParam }));

const PERFORMANCE_PANEL = readPagePart("panels/settings-performance.html");

const { uiState } = await import("../ts/state.js");
const { EffectGuids } = await import("../ts/effectGuids.js");
const toggleModule = await import("../ts/settings/transposeSmoothChords.js");

function toggle(): HTMLInputElement {
  return document.getElementById("transpose-smooth-chords-toggle") as HTMLInputElement;
}

function setChain(params: Record<string, number>): void {
  uiState.globalSignalChain = {
    preChainGraph: { nodes: [{ id: "global_transpose", type: EffectGuids.kTranspose, params }], edges: [] },
  } as unknown as typeof uiState.globalSignalChain;
}

beforeEach(() => {
  sendGlobalChainParam.mockClear();
  document.body.innerHTML = PERFORMANCE_PANEL;
  setChain({ semitones: -5 });
});

describe("Smooth Chords for Transpose", () => {
  it("is off when the chain has no value", () => {
    toggleModule.initTransposeSmoothChordsToggle();
    expect(toggle().checked).toBe(false);
    expect(sendGlobalChainParam).not.toHaveBeenCalled();
  });

  it("sends a change to the global transpose and records it on the node", () => {
    toggleModule.initTransposeSmoothChordsToggle();
    toggle().checked = true;
    toggle().dispatchEvent(new Event("change"));
    expect(sendGlobalChainParam).toHaveBeenCalledExactlyOnceWith("transpose.smoothChords", true);
    expect(uiState.globalSignalChain?.preChainGraph?.nodes[0].params.smoothChords).toBe(1);
  });

  it("follows a chain that arrives after the panel binds", () => {
    toggleModule.initTransposeSmoothChordsToggle();
    setChain({ smoothChords: 1 });
    toggleModule.refreshTransposeSmoothChordsToggle();
    expect(toggle().checked).toBe(true);
  });
});
