/**
 * Every way of dropping unsaved work asks first: a new preset, a setlist pad, an import that
 * loads what it brought, and taking a rig out of the Multi-Rig mix. The question is Save, Don't save
 * or Cancel. Cancel leaves things as they were, and Save goes on only once the engine has the edits.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import JSZip from "jszip";
import { readPagePart } from "./pageParts";

const askToSave = vi.fn<(message: string) => Promise<"save" | "discard" | "cancel">>();
vi.mock("../ts/dialogs.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  askToSave: (message: string) => askToSave(message),
  showConfirm: async () => true,
}));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);
(window as unknown as { JSZip: typeof JSZip }).JSZip = JSZip;

const { uiState } = await import("../ts/state.js");
await import("../ts/presets/saveEdits.js");
const { onPresetSaved } = await import("../ts/messages/presetHandlers.js");
const { onError, onState } = await import("../ts/messages/stateHandlers.js");
const { createDefaultPreset, initializeSavePresetModal } = await import("../ts/presets/saveModal.js");
const { selectSetlistPad } = await import("../ts/setlistPads/actions.js");
const { importPresetArchive } = await import("../ts/presets/archive.js");
const { removeRigFromMix } = await import("../ts/mixerRigRemoval.js");
const { applyPresetFromLibrary } = await import("../ts/presets/load.js");
const { setStoredPresetIds } = await import("../ts/presetLibraryStore.js");
const { openCompositeForEdit } = await import("../ts/compositeEditor.js");
const { previewPreset } = await import("../ts/toneSharingPanel/preview.js");
const { showImportedPreset } = await import("../ts/presets/showImportedPreset.js");
const { renderCompositePresetList } = await import("../ts/multiPresetMixer.js");

const { deleteCurrentPreset } = await import("../ts/presets/actions.js");
const { confirmAppClose } = await import("../ts/unsavedChanges.js");

const types = () => sent.map((message) => message.type);
const slot = (id: string, unsaved = false) => ({ id, mix: 1, pan: 0, mute: false, solo: false, unsaved });

/** Presets a and b both playing as rigs, a on screen. */
function playBothRigs(edits: { a?: boolean; b?: boolean }): void {
  uiState.mixer = { activePresetIds: ["a", "b"], presets: { a: slot("a", edits.a), b: slot("b", edits.b) }, masterGain: 1, mixGainDb: 0 };
  uiState.focusedMixerPresetId = "a";
  uiState.presetDirty = Boolean(edits.a);
}

beforeEach(() => {
  sent.length = 0;
  askToSave.mockReset();
  uiState.activePresetId = "a";
  uiState.presetDirty = true;
  uiState.presetLoadingId = null;
  uiState.mixer = { activePresetIds: ["a"], presets: { a: slot("a") }, masterGain: 1, mixGainDb: 0 };
  uiState.setlists = [{ id: "set-1", name: "Set 1", slots: [{ presetId: "a" }, { presetId: "b" }] }] as never;
  uiState.activeSetlistId = "set-1";
  uiState.setlistCursorIndex = 0;
});

describe("New", () => {
  it("keeps the edited preset when the user cancels, and replaces it when they do not want the edits", async () => {
    askToSave.mockResolvedValueOnce("cancel");
    await createDefaultPreset("empty");
    expect(askToSave).toHaveBeenCalledWith(expect.stringMatching(/^Save the changes to .+ first\?$/));
    expect(types()).not.toContain("newPreset");
    expect(uiState.presetDirty).toBe(true);

    askToSave.mockResolvedValueOnce("discard");
    await createDefaultPreset("empty");
    expect(types()).toContain("newPreset");
    // Until the engine has made it, the edits are still there.
    expect(uiState.presetDirty).toBe(true);
  });

  it("asks nothing with nothing to lose", async () => {
    uiState.presetDirty = false;
    await createDefaultPreset();
    expect(askToSave).not.toHaveBeenCalled();
    expect(types()).toContain("newPreset");
  });

  it("asks for a rig edited earlier and now off screen", async () => {
    playBothRigs({ b: true });
    askToSave.mockResolvedValue("cancel");
    await createDefaultPreset();
    expect(askToSave).toHaveBeenCalledTimes(1);
    expect(types()).not.toContain("newPreset");
  });
});

describe("a setlist pad", () => {
  it("leaves the setlist where it was when the user cancels", async () => {
    askToSave.mockResolvedValue("cancel");
    await selectSetlistPad(1);
    expect(types()).not.toContain("setSetlistCursor");
    expect(uiState.setlistCursorIndex).toBe(0);
    expect(uiState.presetLoadingId).toBeNull();
  });

  it("switches when they do not want the edits", async () => {
    askToSave.mockResolvedValue("discard");
    await selectSetlistPad(1);
    expect(sent.filter((message) => message.type === "setSetlistCursor")).toEqual([{ type: "setSetlistCursor", cursorIndex: 1 }]);
    expect(uiState.presetLoadingId).toBe("b");
  });

  it("does not ask for the preset already playing on its own, which is not reloaded", async () => {
    await selectSetlistPad(0);
    expect(askToSave).not.toHaveBeenCalled();
    expect(types()).toContain("setSetlistCursor");
    expect(uiState.presetDirty).toBe(true);
  });
});

describe("importing presets", () => {
  async function importOne(): Promise<void> {
    const zip = new JSZip();
    zip.file("preset.json", JSON.stringify({
      formatVersion: 1,
      preset: { id: "imported", name: "Imported", graph: { nodes: [{ id: "__input__", type: "input" }, { id: "__output__", type: "output" }], edges: [] } },
      resources: [],
    }));
    await importPresetArchive(new File([await zip.generateAsync({ type: "uint8array" })], "one.soundshed.preset"));
  }

  it("still imports when the user keeps their edits, but does not load over them", async () => {
    askToSave.mockResolvedValue("cancel");
    await importOne();
    expect(types()).toContain("savePreset");
    expect(types()).not.toContain("loadPreset");
    expect(uiState.activePresetId).toBe("a");
    expect(uiState.presetDirty).toBe(true);
  });

  it("loads the import when they do not want the edits", async () => {
    askToSave.mockResolvedValue("discard");
    await importOne();
    expect(types()).toContain("loadPreset");
    expect(uiState.activePresetId).not.toBe("a");
  });
});

describe("removing a rig", () => {
  it("asks only when that rig has edits", async () => {
    playBothRigs({ a: true });
    expect(await removeRigFromMix("b")).toBe(true);
    expect(askToSave).not.toHaveBeenCalled();
    expect(uiState.presetDirty).toBe(true);
  });

  it("keeps an edited rig that is off screen when the user cancels", async () => {
    playBothRigs({ b: true });
    askToSave.mockResolvedValue("cancel");
    expect(await removeRigFromMix("b")).toBe(false);
    expect(types()).not.toContain("removeActivePreset");
    expect(uiState.mixer?.activePresetIds).toEqual(["a", "b"]);
  });

  it("moves to the next rig before the one on screen goes", async () => {
    playBothRigs({ a: true });
    askToSave.mockResolvedValue("discard");
    expect(await removeRigFromMix("a")).toBe(true);
    expect(sent).toEqual([{ type: "focusMixerPreset", presetId: "b" }, { type: "removeActivePreset", presetId: "a" }]);
    expect(uiState.activePresetId).toBe("b");
    expect(uiState.focusedMixerPresetId).toBe("b");
  });
});

describe("every other load, with edits only in the rig off screen", () => {
  const loads: Array<[string, () => Promise<unknown> | void]> = [
    ["a preset from the library", () => applyPresetFromLibrary("c")],
    ["a preset installed from the community", () => showImportedPreset("c")],
    ["the first community preview", () => previewPreset("item-1", "Shared Lead")],
    ["a composite effect opened to edit", () => openCompositeForEdit("comp")],
    ["a saved Multi-Rig", () => {
      document.body.innerHTML = `<div id="composite-preset-list"></div>`;
      uiState.compositePresets = [{ id: "mix", name: "Mix", presets: [] }] as never;
      renderCompositePresetList();
      document.querySelector<HTMLElement>("#composite-preset-list article")!.click();
    }],
  ];

  it.each(loads)("%s asks, and does nothing when the user cancels", async (_name, load) => {
    playBothRigs({ b: true });
    setStoredPresetIds(["a", "b", "c"]);
    askToSave.mockResolvedValue("cancel");
    await load();
    await vi.waitFor(() => expect(askToSave).toHaveBeenCalledWith(expect.stringMatching(/^Save the changes to .+ first\?$/)));
    expect(types().filter((type) => /^(loadPreset|loadCompositePreset|openCompositeForEdit|previewPresetArchive)$/.test(String(type)))).toEqual([]);
  });

  it("does not ask again while the load the user has answered is under way", async () => {
    playBothRigs({ a: true, b: true });
    setStoredPresetIds(["a", "b", "c", "d"]);
    askToSave.mockResolvedValue("discard");
    await applyPresetFromLibrary("c");
    await applyPresetFromLibrary("d");
    expect(askToSave).toHaveBeenCalledTimes(1);
    expect(sent.filter((message) => message.type === "loadPreset").map((message) => message.presetId)).toEqual(["c", "d"]);
  });
});

describe("Save", () => {
  const graph = { nodes: [], edges: [] };
  const preset = (id: string, extra = {}) => ({ id, name: `Preset ${id}`, category: "User", graph, ...extra });
  const byId = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

  /** Two presets playing, the first on screen. An id starting "user-" is the user's own, as the app's are. */
  function hold(first: string, second: string, edits: { first?: boolean; second?: boolean }): void {
    uiState.mixer = { activePresetIds: [first, second], presets: { [first]: slot(first, edits.first), [second]: slot(second, edits.second) }, masterGain: 1, mixGainDb: 0 };
    uiState.activePresetId = first;
    uiState.focusedMixerPresetId = first;
    uiState.presetDirty = Boolean(edits.first);
    const both = [preset(first), preset(second)] as never[];
    uiState.presets = both.slice();
    uiState.presetCache = new Map([[first, both[0]], [second, both[1]]]);
    uiState.activePresetDraft = both[0];
    setStoredPresetIds([first, second, "c"]);
  }

  /** The engine's state after a focus change, with its own copy of the rig. */
  const engineShows = (id: string, extra = {}) =>
    onState({ type: "state", activePresetId: id, activePresetDirty: true, preset: preset(id, extra) });

  const saved = () => sent.filter((message) => message.type === "savePreset");
  const answer = (id: string) => onPresetSaved({ type: "presetSaved", preset: preset(id) });

  beforeEach(() => {
    document.body.innerHTML = readPagePart("modals/save-preset-modal.html");
    initializeSavePresetModal();
    askToSave.mockResolvedValue("save");
  });

  it("stores the user's preset, and loads the other only when the engine has it", async () => {
    hold("user-a", "user-b", { first: true });
    const loading = applyPresetFromLibrary("c");
    await vi.waitFor(() => expect(saved()).toEqual([expect.objectContaining({ presetId: "user-a", saveMode: "overwrite" })]));
    expect(askToSave).toHaveBeenCalledWith("Save the changes to Preset user-a first?");
    expect(types()).not.toContain("loadPreset");

    answer("user-a");
    await loading;
    expect(sent.at(-1)).toMatchObject({ type: "loadPreset", presetId: "c" });
  });

  it("stays, and asks the engine for the edits back, when the save fails", async () => {
    hold("user-a", "user-b", { first: true });
    const loading = applyPresetFromLibrary("c");
    await vi.waitFor(() => expect(saved()).toHaveLength(1));
    onError({ type: "error", message: "Failed to save preset" });
    await loading;
    expect(types()).not.toContain("loadPreset");
    expect(types()).toContain("requestState");
  });

  it("asks where to keep a factory preset's edits, and stays when that dialog is closed", async () => {
    hold("a", "user-b", { first: true });
    const loading = applyPresetFromLibrary("c");
    await vi.waitFor(() => expect(byId("save-preset-modal").style.display).toBe("flex"));
    byId("save-preset-cancel").click();
    await loading;
    expect(saved()).toEqual([]);
    expect(types()).not.toContain("loadPreset");
    expect(uiState.presetDirty).toBe(true);
  });

  it("goes on once the copy of a factory preset is stored", async () => {
    hold("a", "user-b", { first: true });
    const loading = applyPresetFromLibrary("c");
    await vi.waitFor(() => expect(byId("save-preset-modal").style.display).toBe("flex"));
    byId("save-preset-confirm").click();
    const copyId = String(saved()[0].presetId);
    expect(saved()[0]).toMatchObject({ saveMode: "save-as", sourcePresetId: "a" });
    expect(copyId).not.toBe("a");
    answer(copyId);
    await loading;
    expect(sent.at(-1)).toMatchObject({ type: "loadPreset", presetId: "c" });
  });

  it("brings a rig that is off screen up first, as only the engine has its edits", async () => {
    hold("user-a", "user-b", { second: true });
    const removing = removeRigFromMix("user-b");
    await vi.waitFor(() => expect(types()).toEqual(["focusMixerPreset"]));
    engineShows("user-b", { description: "edited" });
    await vi.waitFor(() => expect(saved()).toEqual([expect.objectContaining({ presetId: "user-b", description: "edited" })]));
    answer("user-b");
    expect(await removing).toBe(true);
    expect(sent.slice(-2)).toEqual([{ type: "focusMixerPreset", presetId: "user-a" }, { type: "removeActivePreset", presetId: "user-b" }]);
  });

  it("takes out the copy a factory rig became", async () => {
    hold("a", "user-b", { first: true });
    const removing = removeRigFromMix("a");
    await vi.waitFor(() => expect(byId("save-preset-modal").style.display).toBe("flex"));
    byId("save-preset-confirm").click();
    const copyId = String(saved()[0].presetId);
    expect(uiState.mixer?.activePresetIds).toEqual([copyId, "user-b"]);
    answer(copyId);
    expect(await removing).toBe(true);
    expect(sent.at(-1)).toEqual({ type: "removeActivePreset", presetId: copyId });
    expect(uiState.mixer?.activePresetIds).toEqual(["user-b"]);
  });

  it("asks once for several rigs, and saves them one after another", async () => {
    hold("user-a", "user-b", { first: true, second: true });
    const loading = applyPresetFromLibrary("c");
    await vi.waitFor(() => expect(saved()).toHaveLength(1));
    expect(askToSave).toHaveBeenCalledWith("Save the changes to Preset user-a, Preset user-b first?");
    answer("user-a");
    await vi.waitFor(() => expect(types()).toContain("focusMixerPreset"));
    engineShows("user-b");
    await vi.waitFor(() => expect(saved().map((message) => message.presetId)).toEqual(["user-a", "user-b"]));
    answer("user-b");
    await loading;
    expect(askToSave).toHaveBeenCalledTimes(1);
    expect(sent.at(-1)).toMatchObject({ type: "loadPreset", presetId: "c" });
  });
});

describe("deleting the preset on screen", () => {
  function playUserRig(otherEdited: boolean): void {
    uiState.mixer = { activePresetIds: ["user-a", "b"], presets: { "user-a": slot("user-a", true), b: slot("b", otherEdited) }, masterGain: 1, mixGainDb: 0 };
    uiState.activePresetId = uiState.focusedMixerPresetId = "user-a";
    uiState.presetDirty = true;
  }

  beforeEach(() => {
    setStoredPresetIds(["user-a", "b"]);
    uiState.presets = [{ id: "user-a", name: "A" }, { id: "b", name: "B" }] as never;
    uiState.presetCache = new Map([["user-a", { id: "user-a", name: "A" } as never]]);
  });

  it("does not ask about the deleted preset's own edits", async () => {
    playUserRig(false);
    await deleteCurrentPreset();
    expect(types()).toContain("deletePreset");
    expect(askToSave).not.toHaveBeenCalled();
  });

  it("asks about another rig's edits, and shows the next preset only when it may load", async () => {
    playUserRig(true);
    askToSave.mockResolvedValueOnce("cancel");
    await deleteCurrentPreset();
    await vi.waitFor(() => expect(askToSave).toHaveBeenCalledOnce());
    expect(uiState.activePresetId).toBe("user-a");
    expect(types()).not.toContain("loadPreset");
  });
});

describe("closing the Standalone", () => {
  const answers = () => sent.filter((message) => message.type === "appClose").map((message) => message.state);

  it("says at once that it is asking, and lets the app close only when the edits are settled", async () => {
    askToSave.mockResolvedValueOnce("cancel");
    await confirmAppClose();
    expect(answers()).toEqual(["asking"]);

    askToSave.mockResolvedValueOnce("discard");
    await confirmAppClose();
    expect(answers()).toEqual(["asking", "asking", "close"]);
  });

  it("asks once when the window is closed again over the question", async () => {
    let answer: (value: "discard") => void = () => {};
    askToSave.mockReturnValueOnce(new Promise((resolve) => { answer = resolve; }));
    const first = confirmAppClose();
    await confirmAppClose();
    answer("discard");
    await first;
    expect(askToSave).toHaveBeenCalledOnce();
    expect(answers()).toEqual(["asking", "asking", "close"]);
  });
});
