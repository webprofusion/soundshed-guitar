import { describe, expect, it, vi } from "vitest";
import type { GraphNode, Preset } from "../ts/types";

vi.mock("../ts/bridge.js", () => ({ postMessage: vi.fn() }));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));

// The editor looks its modal up at construction, so the page exists first.
document.body.innerHTML = `<div id="blend-editor-modal" style="display: none;"></div>
  <div id="blend-editor-table"></div><div id="blend-test-controls"></div>`;

const { EffectGuids } = await import("../ts/effectGuids.js");
const { postMessage } = await import("../ts/bridge.js");
const { showNotification } = await import("../ts/notifications.js");
const { uiState } = await import("../ts/state.js");
const { BlendEditorModal } = await import("../ts/blendEditor.js");

function blendNode(): GraphNode {
  return { id: "blend-1", type: EffectGuids.kAmpNamBlend, displayName: "Blend", category: "amp", bypassed: false,
    params: { gain: 0.2 }, config: { blendId: "b" } };
}

function presetWith(node: GraphNode): Preset {
  return { id: "p1", name: "P1", graph: { nodes: [node], edges: [] } } as Preset;
}

describe("blend editor Test knobs", () => {
  it("move the node on the draft being edited, not the library's saved copy of the preset", () => {
    // The Test knobs write the node they resolve and send the engine the value. Resolved from
    // the preset cache, they wrote the saved copy: the params panel, drawn from the draft,
    // showed the old value, so did Save, and the cached preset was silently changed.
    const saved = presetWith(blendNode());
    const draft = presetWith(blendNode());
    uiState.activePresetId = "p1";
    uiState.presetCache = new Map([["p1", saved]]);
    uiState.activePresetDraft = draft;

    const editor = new BlendEditorModal({
      getBlendLibrary: () => [{ id: "b", name: "B", category: "amp", models: [] }],
      getResourceLibrary: () => uiState.resourceLibrary,
    });
    editor.open(draft.graph.nodes[0]);

    const node = (editor as unknown as { getActiveNode(): GraphNode | null }).getActiveNode();
    expect(node).toBe(draft.graph.nodes[0]);
  });
});

describe("leaving the blend editor after Try", () => {
  type Internals = { save(): void; requestClose(): Promise<void>; };

  /** An editor on the node's blend, its Gain knob turned from 0.2 to 0.9 by Try. */
  function tried(presetId = "p1") {
    vi.mocked(postMessage).mockClear();
    const node = blendNode();
    uiState.activePresetId = "p1";
    uiState.activePresetDraft = presetWith(node);
    const mapping = (id: string, gain: number) => ({ id, parameters: { gain } });
    const editor = new BlendEditorModal({
      getBlendLibrary: () => [{ id: "b", name: "B", category: "amp", models: ["m1", "m2"], parameters: ["gain"], modelMappings: [mapping("m1", 0), mapping("m2", 1)] }],
      getResourceLibrary: () => uiState.resourceLibrary,
    });
    editor.open(node);
    const knob = document.querySelector<HTMLElement>('#blend-test-controls .blend-test-knob[data-param-id="gain"]')!;
    knob.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    expect(node.params.gain).not.toBe(0.2);
    if (presetId !== "p1") uiState.activePresetDraft = { ...presetWith(node), id: presetId };
    return { editor: editor as unknown as Internals, node, turned: node.params.gain };
  }

  it("puts the node's knobs back without Save", async () => {
    const { editor, node } = tried();
    await editor.requestClose();
    expect(node.params.gain).toBe(0.2);
    expect(postMessage).toHaveBeenLastCalledWith(expect.objectContaining({ type: "updateSignalPathNodeParam", value: 0.2 }));
  });

  it("keeps them on Save", () => {
    const { editor, node, turned } = tried();
    editor.save();
    expect(node.params.gain).toBe(turned);
  });

  it("leaves a preset loaded meanwhile alone", async () => {
    const { editor, node, turned } = tried("p2");
    await editor.requestClose();
    expect(node.params.gain).toBe(turned);
  });

  it("does not turn the knobs of a preset loaded meanwhile", () => {
    const { node, turned } = tried("p2");
    vi.mocked(postMessage).mockClear();
    const knob = document.querySelector<HTMLElement>('#blend-test-controls .blend-test-knob[data-param-id="gain"]')!;
    knob.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    expect(node.params.gain).toBe(turned);
    expect(postMessage).not.toHaveBeenCalledWith(expect.objectContaining({ type: "updateSignalPathNodeParam" }));
  });
});

describe("blend editor duplicate name guard", () => {
  it("prevents saving a new blend when another blend with the same name exists (case-insensitive)", () => {
    vi.mocked(postMessage).mockClear();
    vi.mocked(showNotification).mockClear();
    const existing = { id: "existing-1", name: "JCM800 Blend", category: "amp" as const, models: ["m1"] };
    const editor = new BlendEditorModal({
      getBlendLibrary: () => [existing],
      getResourceLibrary: () => ({ nam: [{ id: "m1", name: "M1", filePath: "" }], ir: [] }),
    });
    const onSaved = vi.fn();
    editor.openWithDefinition({ id: "new-1", name: "  jcm800 blend  ", category: "amp", models: ["m1"] }, onSaved);

    (editor as unknown as { save(): void }).save();

    expect(postMessage).not.toHaveBeenCalled();
    expect(onSaved).not.toHaveBeenCalled();
    expect(showNotification).toHaveBeenCalledWith(
      "Blend name already exists",
      expect.stringContaining("jcm800 blend"),
    );
  });

  it("allows saving an existing blend under its own name", () => {
    vi.mocked(postMessage).mockClear();
    vi.mocked(showNotification).mockClear();
    const existing = { id: "existing-1", name: "JCM800 Blend", category: "amp" as const, models: ["m1"] };
    const editor = new BlendEditorModal({
      getBlendLibrary: () => [existing],
      getResourceLibrary: () => ({ nam: [{ id: "m1", name: "M1", filePath: "" }], ir: [] }),
    });
    const onSaved = vi.fn();
    editor.openWithDefinition(existing, onSaved);

    (editor as unknown as { save(): void }).save();

    expect(postMessage).toHaveBeenCalledWith(expect.objectContaining({ type: "saveBlendDefinition" }));
    expect(onSaved).toHaveBeenCalledOnce();
  });
});
