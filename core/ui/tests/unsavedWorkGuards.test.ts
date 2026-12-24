/**
 * Every way of dropping unsaved work asks first: a new preset, a setlist pad, an import that
 * loads what it brought, and taking a rig out of the Multi-Rig mix. Saying no leaves things as they were.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import JSZip from "jszip";

const showConfirm = vi.fn<(message: string, title?: string) => Promise<boolean>>();
vi.mock("../ts/dialogs.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  showConfirm: (message: string, title?: string) => showConfirm(message, title),
}));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);
(window as unknown as { JSZip: typeof JSZip }).JSZip = JSZip;

const { uiState } = await import("../ts/state.js");
const { createDefaultPreset } = await import("../ts/presets/saveModal.js");
const { selectSetlistPad } = await import("../ts/setlistPads/actions.js");
const { importPresetArchive } = await import("../ts/presets/archive.js");
const { removeRigFromMix } = await import("../ts/mixerRigRemoval.js");
const { applyPresetFromLibrary } = await import("../ts/presets/load.js");
const { setStoredPresetIds } = await import("../ts/presetLibraryStore.js");
const { openCompositeForEdit } = await import("../ts/compositeEditor.js");
const { previewPreset } = await import("../ts/toneSharingPanel/preview.js");
const { showImportedPreset } = await import("../ts/presets/showImportedPreset.js");
const { renderCompositePresetList } = await import("../ts/multiPresetMixer.js");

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
  showConfirm.mockReset();
  uiState.activePresetId = "a";
  uiState.presetDirty = true;
  uiState.presetLoadingId = null;
  uiState.mixer = { activePresetIds: ["a"], presets: { a: slot("a") }, masterGain: 1, mixGainDb: 0 };
  uiState.setlists = [{ id: "set-1", name: "Set 1", slots: [{ presetId: "a" }, { presetId: "b" }] }] as never;
  uiState.activeSetlistId = "set-1";
  uiState.setlistCursorIndex = 0;
});

describe("New", () => {
  it("keeps the edited preset when the user says no, and replaces it when they agree", async () => {
    showConfirm.mockResolvedValueOnce(false);
    await createDefaultPreset("empty");
    expect(showConfirm).toHaveBeenCalledWith("Discard unsaved changes?", "Unsaved changes");
    expect(types()).not.toContain("newPreset");
    expect(uiState.presetDirty).toBe(true);

    showConfirm.mockResolvedValueOnce(true);
    await createDefaultPreset("empty");
    expect(types()).toContain("newPreset");
    // Until the engine has made it, the edits are still there.
    expect(uiState.presetDirty).toBe(true);
  });

  it("asks nothing with nothing to lose", async () => {
    uiState.presetDirty = false;
    await createDefaultPreset();
    expect(showConfirm).not.toHaveBeenCalled();
    expect(types()).toContain("newPreset");
  });

  it("asks for a rig edited earlier and now off screen", async () => {
    playBothRigs({ b: true });
    showConfirm.mockResolvedValue(false);
    await createDefaultPreset();
    expect(showConfirm).toHaveBeenCalledTimes(1);
    expect(types()).not.toContain("newPreset");
  });
});

describe("a setlist pad", () => {
  it("leaves the setlist where it was when the user says no", async () => {
    showConfirm.mockResolvedValue(false);
    await selectSetlistPad(1);
    expect(types()).not.toContain("setSetlistCursor");
    expect(uiState.setlistCursorIndex).toBe(0);
    expect(uiState.presetLoadingId).toBeNull();
  });

  it("switches when they agree", async () => {
    showConfirm.mockResolvedValue(true);
    await selectSetlistPad(1);
    expect(sent.filter((message) => message.type === "setSetlistCursor")).toEqual([{ type: "setSetlistCursor", cursorIndex: 1 }]);
    expect(uiState.presetLoadingId).toBe("b");
  });

  it("does not ask for the preset already playing on its own, which is not reloaded", async () => {
    await selectSetlistPad(0);
    expect(showConfirm).not.toHaveBeenCalled();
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
    showConfirm.mockResolvedValue(false);
    await importOne();
    expect(types()).toContain("savePreset");
    expect(types()).not.toContain("loadPreset");
    expect(uiState.activePresetId).toBe("a");
    expect(uiState.presetDirty).toBe(true);
  });

  it("loads the import when they agree", async () => {
    showConfirm.mockResolvedValue(true);
    await importOne();
    expect(types()).toContain("loadPreset");
    expect(uiState.activePresetId).not.toBe("a");
  });
});

describe("removing a rig", () => {
  it("asks only when that rig has edits", async () => {
    playBothRigs({ a: true });
    expect(await removeRigFromMix("b")).toBe(true);
    expect(showConfirm).not.toHaveBeenCalled();
    expect(uiState.presetDirty).toBe(true);
  });

  it("keeps an edited rig that is off screen when the user says no", async () => {
    playBothRigs({ b: true });
    showConfirm.mockResolvedValue(false);
    expect(await removeRigFromMix("b")).toBe(false);
    expect(types()).not.toContain("removeActivePreset");
    expect(uiState.mixer?.activePresetIds).toEqual(["a", "b"]);
  });

  it("moves to the next rig before the one on screen goes", async () => {
    playBothRigs({ a: true });
    showConfirm.mockResolvedValue(true);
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

  it.each(loads)("%s asks, and does nothing when the user says no", async (_name, load) => {
    playBothRigs({ b: true });
    setStoredPresetIds(["a", "b", "c"]);
    showConfirm.mockResolvedValue(false);
    await load();
    await vi.waitFor(() => expect(showConfirm).toHaveBeenCalledWith("Discard unsaved changes?", "Unsaved changes"));
    expect(types().filter((type) => /^(loadPreset|loadCompositePreset|openCompositeForEdit|previewPresetArchive)$/.test(String(type)))).toEqual([]);
  });

  it("does not ask again while the load the user agreed to is under way", async () => {
    playBothRigs({ a: true, b: true });
    setStoredPresetIds(["a", "b", "c", "d"]);
    showConfirm.mockResolvedValue(true);
    await applyPresetFromLibrary("c");
    await applyPresetFromLibrary("d");
    expect(showConfirm).toHaveBeenCalledTimes(1);
    expect(sent.filter((message) => message.type === "loadPreset").map((message) => message.presetId)).toEqual(["c", "d"]);
  });
});
