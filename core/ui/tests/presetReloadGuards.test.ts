import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Preset } from "../ts/types";

const postMessage = vi.fn();
const askToSave = vi.fn<(message: string) => Promise<"save" | "discard" | "cancel">>();

vi.mock("../ts/bridge.js", () => ({ postMessage: (...args: unknown[]) => postMessage(...args) }));
vi.mock("../ts/dialogs.js", () => ({ showConfirm: vi.fn(), askToSave: (message: string) => askToSave(message) }));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));
vi.mock("../ts/dataLibraries.js", () => ({ REMOTE_BASE_URL: "", getDefaultPresets: () => [] }));
vi.mock("../ts/presets/favorites.js", () => ({ setFavoriteToggleState: vi.fn() }));
vi.mock("../ts/presets/toolbar.js", () => ({ updatePresetActionButtons: vi.fn() }));
vi.mock("../ts/presets/filter.js", () => ({
  renderActivePreset: vi.fn(),
  updatePresetDropdownSelection: vi.fn(),
}));

const { uiState } = await import("../ts/state.js");
const { setStoredPresetIds } = await import("../ts/presetLibraryStore.js");
const { applySetlistCursorFromBackend, applySetlistsFromBackend, moveSetlistSlot, removeSetlistSlot, selectSetlistSlot, setActiveSetlist } = await import("../ts/presets/setlists.js");
const { applyPresetFromLibrary } = await import("../ts/presets/load.js");

function preset(id: string): Preset {
  return {
    id,
    name: id,
    category: "User",
    version: 2,
    graph: { nodes: [{ id: "in", type: "input", params: {} }, { id: "out", type: "output", params: {} }], edges: [] },
  } as unknown as Preset;
}

function sent(type: string): unknown[] {
  return postMessage.mock.calls.map(([message]) => message).filter((message) => (message as { type?: string }).type === type);
}

beforeEach(() => {
  postMessage.mockReset();
  askToSave.mockReset();
  uiState.setlists = [{ id: "set-1", name: "Set 1", slots: [{ presetId: "wah-tone" }, { presetId: "clean" }] }] as never;
  uiState.activeSetlistId = "set-1";
  uiState.activePresetId = "wah-tone";
  uiState.mixer = { activePresetIds: ["wah-tone"], presets: {}, masterGain: 1, mixGainDb: 0 } as never;
  uiState.presetDirty = true;
  uiState.presetLoadingId = null;
  uiState.presetCache = new Map([["wah-tone", preset("wah-tone")], ["clean", preset("clean")]]);
  uiState.activePresetSceneId = null;
  setStoredPresetIds([]);
});

describe("setlist slots", () => {
  it("a slot for the preset being edited moves the cursor without asking or waiting for a load", async () => {
    await selectSetlistSlot(0);

    expect(askToSave).not.toHaveBeenCalled();
    expect(sent("setSetlistCursor")).toEqual([{ type: "setSetlistCursor", cursorIndex: 0 }]);
    expect(uiState.presetLoadingId).toBeNull();
    expect(uiState.presetDirty).toBe(true);
  });

  it("a slot for another preset still asks before discarding edits, then loads it", async () => {
    askToSave.mockResolvedValue("discard");

    await selectSetlistSlot(1);

    expect(askToSave).toHaveBeenCalledTimes(1);
    expect(sent("setSetlistCursor")).toHaveLength(1);
    expect(uiState.presetLoadingId).toBe("clean");
  });

  it("the preset's own slot is still a load, which asks, while Multi-Rig plays others beside it", async () => {
    uiState.mixer!.activePresetIds = ["wah-tone", "clean"];
    askToSave.mockResolvedValue("discard");

    await selectSetlistSlot(0);

    expect(askToSave).toHaveBeenCalledTimes(1);
    expect(uiState.presetLoadingId).toBe("wah-tone");
  });

  it("the setlists mark the pad the player was on, as when the app has just opened", () => {
    uiState.setlistCursorIndex = 0;
    applySetlistsFromBackend(uiState.setlists ?? [], "set-1", 1);
    expect(uiState.setlistCursorIndex).toBe(1);
    // An engine that does not say leaves the mark where it is.
    applySetlistsFromBackend(uiState.setlists ?? [], "set-1");
    expect(uiState.setlistCursorIndex).toBe(1);
  });

  it("the cursor report ends a loading state no load will follow", () => {
    uiState.presetLoadingId = "wah-tone";
    applySetlistCursorFromBackend(0, "wah-tone", "set-1");
    expect(uiState.presetLoadingId).toBeNull();
  });

  it("the cursor report leaves a switch still in flight alone", () => {
    uiState.presetLoadingId = "clean";
    applySetlistCursorFromBackend(1, "clean", "set-1");
    expect(uiState.presetLoadingId).toBe("clean");
  });
});

describe("loading a preset from the library", () => {
  it("asks before reloading the preset being edited over its unsaved changes", async () => {
    askToSave.mockResolvedValue("cancel");

    await applyPresetFromLibrary("wah-tone");

    expect(askToSave).toHaveBeenCalledTimes(1);
    expect(sent("loadPreset")).toHaveLength(0);
    expect(uiState.presetDirty).toBe(true);
  });

  it("reloads it once the discard is confirmed", async () => {
    askToSave.mockResolvedValue("discard");

    await applyPresetFromLibrary("wah-tone");

    expect(sent("loadPreset")).toHaveLength(1);
    expect(uiState.presetDirty).toBe(false);
  });

  it("does not ask when there is nothing unsaved", async () => {
    uiState.presetDirty = false;

    await applyPresetFromLibrary("wah-tone");

    expect(askToSave).not.toHaveBeenCalled();
    expect(sent("loadPreset")).toHaveLength(1);
  });
});

describe("loading a preset the engine stores", () => {
  beforeEach(() => {
    uiState.presetDirty = false;
    setStoredPresetIds(["wah-tone", "clean", "listed-only"]);
    uiState.presetCache.set("listed-only", { id: "listed-only", name: "Listed only", category: "Factory" } as Preset);
    uiState.presetCache.set("shared", preset("shared"));
    uiState.activePresetSceneId = "scene-2";
  });

  it("sends only its id, drawing the cached copy at once", async () => {
    await applyPresetFromLibrary("clean");

    // Another preset opens on its first scene, whichever scene was playing before.
    expect(sent("loadPreset")).toEqual([{ type: "loadPreset", presetId: "clean" }]);
    expect(uiState.activePresetSceneId).toBe("scene-1");
    expect(uiState.activePresetId).toBe("clean");
    expect(uiState.activePresetDraft?.id).toBe("clean");
    expect(uiState.presetLoadingId).toBe("clean");
  });

  it("with only the library's summary, keeps the playing preset on screen until the engine answers", async () => {
    await applyPresetFromLibrary("listed-only");

    expect(sent("loadPreset")).toEqual([{ type: "loadPreset", presetId: "listed-only" }]);
    expect(uiState.activePresetId).toBe("wah-tone");
    expect(uiState.presetLoadingId).toBe("listed-only");
  });

  it("reloading the preset playing keeps its scene", async () => {
    const twoScenes = preset("wah-tone");
    twoScenes.scenes = [
      { id: "scene-1", title: "Scene 1", graph: twoScenes.graph },
      { id: "scene-2", title: "Scene 2", graph: twoScenes.graph },
    ];
    uiState.presetCache.set("wah-tone", twoScenes);

    await applyPresetFromLibrary("wah-tone");

    expect(sent("loadPreset")).toEqual([{ type: "loadPreset", presetId: "wah-tone", sceneId: "scene-2" }]);
    expect(uiState.activePresetSceneId).toBe("scene-2");
  });

  it("still sends the body of a preset the engine does not store", async () => {
    await applyPresetFromLibrary("shared");

    const [message] = sent("loadPreset") as Array<{ presetId?: string; preset?: Preset }>;
    expect(message.preset?.id).toBe("shared");
  });
});

describe("choosing a setlist", () => {
  it("asks the engine to activate it, without re-sending the setlists", () => {
    uiState.setlists = [...uiState.setlists, { id: "set-2", name: "Set 2", slots: [] }] as never;
    uiState.setlistCursorIndex = 1;

    setActiveSetlist("set-2");

    expect(sent("selectSetlist")).toEqual([{ type: "selectSetlist", setlistId: "set-2" }]);
    expect(sent("setSetlists")).toHaveLength(0);
    expect(uiState.activeSetlistId).toBe("set-2");
    expect(uiState.setlistCursorIndex).toBe(0);
  });
});

describe("editing the setlist's slots", () => {
  // The engine steps "next" from its cursor, so the cursor has to follow the slot it was on:
  // left alone, removing a slot before it moved the highlight (and the engine's next step) onto
  // the slot after the one playing. The engine moves its own cursor by the same rule when it
  // makes the edit; the UI asks for the edit by name and moves its copy at once.
  const slotIds = () => (uiState.setlists[0] as { slots: Array<{ presetId: string }> }).slots.map((slot) => slot.presetId);

  beforeEach(() => {
    uiState.setlists = [{ id: "set-1", name: "Set 1", slots: [{ presetId: "a" }, { presetId: "b" }, { presetId: "c" }] }] as never;
  });

  it("keeps the cursor on the playing slot when a slot before it is removed", () => {
    uiState.setlistCursorIndex = 1;
    removeSetlistSlot(0);

    expect(slotIds()).toEqual(["b", "c"]);
    expect(uiState.setlistCursorIndex).toBe(0);
    expect(sent("removeSetlistSlot").at(-1)).toMatchObject({ setlistId: "set-1", index: 0 });
  });

  it("keeps the cursor in range when the last slot, the playing one, is removed", () => {
    uiState.setlistCursorIndex = 2;
    removeSetlistSlot(2);

    expect(uiState.setlistCursorIndex).toBe(1);
    expect(sent("removeSetlistSlot").at(-1)).toMatchObject({ setlistId: "set-1", index: 2 });
  });

  it("moves the cursor with its slot, and past a slot dragged over it", () => {
    uiState.setlistCursorIndex = 1;
    moveSetlistSlot(1, 2);
    expect(slotIds()).toEqual(["a", "c", "b"]);
    expect(uiState.setlistCursorIndex).toBe(2);

    moveSetlistSlot(0, 2);
    expect(slotIds()).toEqual(["c", "b", "a"]);
    expect(uiState.setlistCursorIndex).toBe(1);

    moveSetlistSlot(2, 0);
    expect(slotIds()).toEqual(["a", "c", "b"]);
    expect(uiState.setlistCursorIndex).toBe(2);
    expect(sent("moveSetlistSlot").at(-1)).toMatchObject({ setlistId: "set-1", fromIndex: 2, toIndex: 0 });
  });
});
