// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { EffectGuids } from "../ts/effectGuids.js";
import { pressStomp, renderLiveRows } from "../ts/setlistPads/liveRows.js";
import { uiState } from "../ts/state.js";

const sent: Array<Record<string, unknown>> = [];

/** The rows as drawn: how many pads each holds. */
function rows(types: string[], sceneCount: number): number[] {
  const graph = {
    nodes: types.map((type, index) => ({ id: `n${index}`, type, title: `Effect ${index + 1}`, enabled: true, params: {} })),
    edges: ["__input__", ...types.map((_, index) => `n${index}`)].map((from, index) => ({
      from,
      to: index < types.length ? `n${index}` : "__output__",
    })),
  };
  const scenes = Array.from({ length: sceneCount }, (_, index) => ({ id: `s${index}`, title: "", graph }));
  uiState.activePresetDraft = { id: "p1", name: "Test", graph, scenes } as unknown as typeof uiState.activePresetDraft;
  document.body.innerHTML = renderLiveRows();
  return Array.from(document.querySelectorAll(".performance-live-row"), (row) => row.childElementCount);
}

describe("renderLiveRows", () => {
  beforeEach(() => {
    uiState.mixer = undefined as unknown as typeof uiState.mixer;
    uiState.activePresetId = "p1";
    sent.length = 0;
    (window as unknown as { IPlugSendMsg: (message: string) => void }).IPlugSendMsg = (message) => sent.push(JSON.parse(message));
  });

  it("has a named stomp for each effect, two of a kind included, and a pad for each scene", () => {
    expect(rows([EffectGuids.kFxNam, EffectGuids.kFxNam], 3)).toEqual([2, 3]);
    const stomps = Array.from(document.querySelectorAll<HTMLElement>(".performance-stomp"));
    expect(stomps.map((stomp) => [stomp.dataset.nodeId, stomp.textContent?.trim()])).toEqual([["n0", "Effect 1"], ["n1", "Effect 2"]]);
  });

  it("switches the effect pressed and not the other of its kind", () => {
    rows([EffectGuids.kFxNam, EffectGuids.kFxNam], 1);
    pressStomp("n1");
    document.body.innerHTML = renderLiveRows();
    const on = Array.from(document.querySelectorAll(".performance-stomp"), (stomp) => stomp.getAttribute("aria-pressed"));
    expect(on).toEqual(["true", "false"]);
    expect(sent.filter(({ type }) => type === "updateSignalPathNodeBypass")).toMatchObject([{ nodeId: "n1", bypassed: true }]);
  });

  it("keeps both rows, empty, so the pads stay put from one preset to the next", () => {
    expect(rows([EffectGuids.kFxNam], 1)).toEqual([1, 0]);
    expect(rows([], 2)).toEqual([0, 2]);
    expect(rows([], 1)).toEqual([0, 0]);
  });
});
