// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { EffectGuids } from "../ts/effectGuids.js";
import { renderLiveRows } from "../ts/setlistPads/liveRows.js";
import { uiState } from "../ts/state.js";

/** The rows as drawn: how many pads each holds. */
function rows(types: string[], sceneCount: number): number[] {
  const graph = {
    nodes: types.map((type, index) => ({ id: `n${index}`, type, enabled: true, params: {} })),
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
  });

  it("has a stomp for each type of effect and a pad for each scene", () => {
    expect(rows([EffectGuids.kFxNam], 3)).toEqual([1, 3]);
  });

  it("keeps both rows, empty, so the pads stay put from one preset to the next", () => {
    expect(rows([EffectGuids.kFxNam], 1)).toEqual([1, 0]);
    expect(rows([], 2)).toEqual([0, 2]);
    expect(rows([], 1)).toEqual([0, 0]);
  });
});
