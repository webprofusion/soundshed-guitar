import { beforeEach, describe, expect, it, vi } from "vitest";
import type { BlendDefinition, GraphNode, Preset } from "../ts/types";

const postMessageMock = vi.fn();
const showNotificationMock = vi.fn();
const showConfirmMock = vi.fn();
const askToSaveMock = vi.fn();

vi.mock("../ts/bridge.js", () => ({ postMessage: postMessageMock }));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: showNotificationMock }));
vi.mock("../ts/dialogs.js", () => ({ showConfirm: showConfirmMock, askToSave: askToSaveMock }));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));

document.body.innerHTML = [
  '<div id="blend-editor-modal" style="display: none;">',
  '<h3 id="blend-editor-title"></h3>',
  '<button id="blend-editor-modal-close" type="button"></button>',
  '<input id="blend-editor-name-input" type="text" />',
  '<div id="blend-editor-table"></div>',
  '<ul id="blend-editor-warnings"></ul>',
  '<button id="blend-add-models-btn" type="button"></button>',
  '<button id="blend-fill-names-btn" type="button"></button>',
  '<button id="blend-match-levels-btn" type="button"></button>',
  '<div id="blend-test-controls"></div>',
  '<div id="blend-match-line"></div>',
  '<p id="blend-test-note"></p>',
  '<button id="blend-editor-delete" type="button" hidden>Delete</button>',
  '<button id="blend-editor-cancel" type="button">Cancel</button>',
  '<button id="blend-editor-save" type="button">Save</button>',
  "</div>",
].join("");

const { EffectGuids } = await import("../ts/effectGuids.js");
const { uiState } = await import("../ts/state.js");
const { getFxLibraryItems } = await import("../ts/fxLibrary/catalog.js");
const { findBlendUsage, formatBlendUsageReason } = await import("../ts/blendUsage.js");
const { BlendEditorModal } = await import("../ts/blendEditor.js");

function blendNode(blendId: string): GraphNode {
  return {
    id: `node-${blendId}`,
    type: EffectGuids.kAmpNamBlend,
    displayName: "Blend",
    category: "amp",
    bypassed: false,
    params: {},
    config: { blendId },
  };
}

function makePreset(id: string, name: string, nodes: GraphNode[], sceneNodes?: GraphNode[]): Preset {
  return {
    id,
    name,
    graph: { nodes, edges: [] },
    scenes: sceneNodes
      ? [{ id: "s1", name: "Scene 1", graph: { nodes: sceneNodes, edges: [] } }]
      : undefined,
  } as Preset;
}

const sent = (type: string) => postMessageMock.mock.calls.map(([message]) => message as { type: string }).filter((message) => message.type === type);

function makeBlend(id: string, name: string, category = "amp", factory = false): BlendDefinition {
  return {
    id,
    name,
    category,
    models: ["m1"],
    modelMappings: [{ id: "m1", parameters: { gain: 0.5 }, parameterId: "gain", parameterValue: 0.5 }],
    blendMode: "interpolate",
    ...(factory ? { factory: true } : {}),
  };
}

beforeEach(() => {
  postMessageMock.mockReset();
  showNotificationMock.mockReset();
  showConfirmMock.mockReset();
  askToSaveMock.mockReset();
  uiState.presets = [];
  uiState.presetCache = new Map();
  uiState.activePresetId = "";
  uiState.activePresetDraft = null;
  uiState.mixer = { activePresetIds: [], presets: {}, masterGain: 1, mixGainDb: 0 };
  uiState.globalSignalChain = {
    preChainGraph: { nodes: [], edges: [] },
    postChainGraph: { nodes: [], edges: [] },
  };
  uiState.blendLibrary = [];
});

describe("Blends FX library category", () => {
  it("lists every blend under the blend category regardless of model gear type", () => {
    uiState.blendLibrary = [
      makeBlend("b-amp", "Amp Blend", "amp"),
      makeBlend("b-cab", "Cab Blend", "cab"),
      makeBlend("b-pedal", "Pedal Blend", "pedal"),
      makeBlend("b-preamp", "Preamp Blend", "preamp"),
      makeBlend("b-full", "Full Rig Blend", "full-rig"),
    ];

    const blendItems = getFxLibraryItems().filter((item) => Boolean(item.blendId));
    expect(blendItems).toHaveLength(5);
    expect(blendItems.map((item) => item.category)).toEqual(["blend", "blend", "blend", "blend", "blend"]);
    expect(blendItems.map((item) => item.blendCategory)).toEqual(["amp", "cab", "pedal", "preamp", "full-rig"]);
  });
});

describe("findBlendUsage", () => {
  it("detects usage in the current signal chain draft, including scenes", () => {
    uiState.activePresetDraft = makePreset("draft-1", "Unsaved Rig", [], [blendNode("b1")]);
    const usage = findBlendUsage("b1");
    expect(usage.inCurrentSignalChain).toBe(true);
    expect(formatBlendUsageReason(usage)).toBe("Blend is used by the current signal chain.");
  });

  it("detects usage in saved presets and their scenes", () => {
    const preset = makePreset("p1", "Lead Stack", [], [blendNode("b1")]);
    uiState.presetCache = new Map([["p1", preset]]);
    const usage = findBlendUsage("b1");
    expect(usage.presetNames).toEqual(["Lead Stack"]);
    expect(formatBlendUsageReason(usage)).toBe('Blend is used by preset "Lead Stack".');
  });

  it("detects usage in the global signal chain", () => {
    uiState.globalSignalChain = {
      preChainGraph: { nodes: [blendNode("b1")], edges: [] },
      postChainGraph: { nodes: [], edges: [] },
    };
    const usage = findBlendUsage("b1");
    expect(usage.inGlobalChain).toBe(true);
    expect(formatBlendUsageReason(usage)).toBe("Blend is used by the global signal chain.");
  });

  it("returns null reason when unused", () => {
    expect(formatBlendUsageReason(findBlendUsage("unused"))).toBeNull();
  });
});

describe("BlendEditorModal delete button", () => {
  const editor = new BlendEditorModal({
    getBlendLibrary: () => uiState.blendLibrary ?? [],
    getResourceLibrary: () => uiState.resourceLibrary,
  });

  it("hides Delete for unsaved and factory blends, and shows it for saved user blends", () => {
    const userBlend = makeBlend("b-user", "User Blend");
    const factoryBlend = makeBlend("b-factory", "Factory Blend", "amp", true);
    uiState.blendLibrary = [userBlend, factoryBlend];

    const deleteBtn = document.getElementById("blend-editor-delete") as HTMLButtonElement;

    editor.openWithDefinition(makeBlend("b-new", "Brand New"));
    expect(deleteBtn.hidden).toBe(true);

    editor.openWithDefinition(factoryBlend);
    expect(deleteBtn.hidden).toBe(true);

    editor.openWithDefinition(userBlend);
    expect(deleteBtn.hidden).toBe(false);
  });

  it("blocks deletion when the blend is used by the current signal chain", async () => {
    const userBlend = makeBlend("b-used", "Used Blend");
    uiState.blendLibrary = [userBlend];
    uiState.activePresetDraft = makePreset("p-active", "Active Rig", [blendNode("b-used")]);

    editor.openWithDefinition(userBlend);

    document.getElementById("blend-editor-delete")!.click();
    await Promise.resolve();

    expect(showNotificationMock).toHaveBeenCalledWith("Delete blocked", "Blend is used by the current signal chain.");
    expect(showConfirmMock).not.toHaveBeenCalled();
    expect(postMessageMock).not.toHaveBeenCalled();
    expect(document.getElementById("blend-editor-modal")!.style.display).toBe("flex");
  });

  it("deletes an unused blend after confirmation and closes the modal", async () => {
    const userBlend = makeBlend("b-free", "Free Blend");
    uiState.blendLibrary = [userBlend];
    showConfirmMock.mockResolvedValue(true);

    editor.openWithDefinition(userBlend);

    document.getElementById("blend-editor-delete")!.click();
    await vi.waitFor(() => {
      expect(postMessageMock).toHaveBeenCalledWith({ type: "deleteBlendDefinition", blendId: "b-free" });
    });

    expect(document.getElementById("blend-editor-modal")!.style.display).toBe("none");
  });

  it("closes at once when nothing was changed, and asks before dropping edits", async () => {
    const userBlend = makeBlend("b-edit", "Edit Me");
    uiState.blendLibrary = [userBlend];
    const modal = document.getElementById("blend-editor-modal")!;
    const cancel = document.getElementById("blend-editor-cancel")!;
    const name = document.getElementById("blend-editor-name-input") as HTMLInputElement;

    editor.openWithDefinition(userBlend);
    cancel.click();
    await vi.waitFor(() => expect(modal.style.display).toBe("none"));
    expect(askToSaveMock).not.toHaveBeenCalled();

    editor.openWithDefinition(userBlend);
    name.value = "Renamed";
    name.dispatchEvent(new Event("input"));
    askToSaveMock.mockResolvedValueOnce("cancel");
    cancel.click();
    await vi.waitFor(() => expect(askToSaveMock).toHaveBeenCalledTimes(1));
    await Promise.resolve();
    expect(modal.style.display).toBe("flex");

    askToSaveMock.mockResolvedValueOnce("discard");
    document.getElementById("blend-editor-modal-close")!.click();
    await vi.waitFor(() => expect(modal.style.display).toBe("none"));
    expect(sent("saveBlendDefinition")).toEqual([]);
  });

  it("saves before it closes when asked to, and stays open for a blend with no name", async () => {
    const userBlend = makeBlend("b-edit", "Edit Me");
    uiState.blendLibrary = [userBlend];
    const modal = document.getElementById("blend-editor-modal")!;
    const name = document.getElementById("blend-editor-name-input") as HTMLInputElement;
    const rename = (value: string) => {
      name.value = value;
      name.dispatchEvent(new Event("input"));
    };
    askToSaveMock.mockResolvedValue("save");

    editor.openWithDefinition(userBlend);
    rename(" ");
    document.getElementById("blend-editor-cancel")!.click();
    await vi.waitFor(() => expect(askToSaveMock).toHaveBeenCalledWith("Save the changes to this blend first?"));
    await Promise.resolve();
    expect(modal.style.display).toBe("flex");

    rename("Renamed");
    document.getElementById("blend-editor-cancel")!.click();
    await vi.waitFor(() => expect(modal.style.display).toBe("none"));
    expect(sent("saveBlendDefinition")).toEqual([expect.objectContaining({ blend: expect.objectContaining({ name: "Renamed" }) })]);
  });
});
