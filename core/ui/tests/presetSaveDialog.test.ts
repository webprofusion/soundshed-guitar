/**
 * The save dialog: a name, a folder, tags and a description. It starts on no folder or
 * the one last saved to, never a factory pack's, and leaves the stored category as it was.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Preset, PresetFolder } from "../ts/types";
import { readPagePart } from "./pageParts";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);

const { uiState } = await import("../ts/state.js");
const { adoptCreatedPreset, applyPresetDetails, initializeSavePresetModal, openSavePresetModal } = await import("../ts/presets/saveModal.js");
const { openEditPresetModal } = await import("../ts/presets/actions.js");

const byId = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const of = (type: string) => sent.filter((message) => message.type === type);
const folder = (id: string, name: string, presetIds: string[] = [], children: PresetFolder[] = []): PresetFolder => ({ id, name, presetIds, children });
const PACK_FOLDER = "factory-archive-folder::pack::Leads";

function play(id: string, extra: Partial<Preset> = {}): void {
  const preset = { id, name: `Preset ${id}`, category: "Factory", description: "Bright", tags: ["lead"], graph: { nodes: [], edges: [] }, ...extra } as Preset;
  uiState.presets = [preset];
  uiState.presetCache = new Map([[id, preset]]);
  uiState.activePresetId = id;
  uiState.activePresetDraft = preset;
}

beforeEach(() => {
  sent.length = 0;
  document.body.innerHTML = readPagePart("modals/save-preset-modal.html");
  initializeSavePresetModal();
  uiState.appSettings = {};
  uiState.activePresetIsNew = false;
  uiState.activePresetFolderId = "__all__";
  uiState.presetFolders = [
    folder("factory-archive::pack", "Pack", [], [folder(PACK_FOLDER, "Leads", ["pack-lead"])]),
    folder("f-gigs", "Gigs", ["user-mine"]),
    folder("f-home", "Home"),
  ];
});

const folderChoices = () => Array.from(byId<HTMLSelectElement>("preset-folder-select").options, (option) => option.text);
const chosenFolder = () => byId<HTMLSelectElement>("preset-folder-select").selectedOptions[0]?.text;

describe("the save dialog", () => {
  it("asks for a name, folder, tags and description; the debugging tools need their flag", () => {
    play("pack-lead");
    openSavePresetModal();
    const debug = byId("save-preset-debug");
    const labels = Array.from(byId("save-preset-modal").querySelectorAll("label")).filter((label) => !debug.contains(label));
    expect(labels.map((label) => label.textContent)).toEqual(["Name", "Folder", "Tags", "Description"]);
    expect(debug.hidden).toBe(true);
    uiState.appSettings = { "features.debugStateCapture.enabled": true };
    openSavePresetModal();
    expect(debug.hidden).toBe(false);
  });

  it("starts a copy on the next free name, and cannot save without one", () => {
    play("pack-lead", { name: "Crunch" });
    openSavePresetModal();
    const name = byId<HTMLInputElement>("preset-name-input");
    const save = byId<HTMLButtonElement>("save-preset-confirm");
    expect(name.value).toBe("Crunch 2");
    expect(save.disabled).toBe(false);
    name.value = " ";
    name.dispatchEvent(new Event("input"));
    expect(save.disabled).toBe(true);
  });

  it("starts a copy of a factory preset on no folder, then on the folder last saved to", () => {
    play("pack-lead");
    uiState.activePresetFolderId = PACK_FOLDER;
    openSavePresetModal();
    expect(folderChoices()).toEqual(["No folder", "Gigs", "Home"]);
    expect(chosenFolder()).toBe("No folder");

    byId<HTMLSelectElement>("preset-folder-select").value = "f-home";
    byId("save-preset-confirm").click();
    expect(of("setSetting")).toContainEqual(expect.objectContaining({ key: "presets.lastSaveFolderId", value: "f-home" }));
    expect(of("movePresetToFolder")).toEqual([{ type: "movePresetToFolder", presetId: of("savePreset")[0].presetId, folderId: "f-home" }]);

    openSavePresetModal();
    expect(chosenFolder()).toBe("Home");
  });

  it("opens on the folder of the preset being changed", () => {
    uiState.appSettings = { "presets.lastSaveFolderId": "f-home" };
    play("user-mine");
    openEditPresetModal();
    expect(chosenFolder()).toBe("Gigs");
  });

  it("Edit details changes the details only, and leaves unsaved sound changes unsaved", () => {
    play("user-mine", { category: "Blues" });
    uiState.presetDirty = true;
    openEditPresetModal();
    expect(byId("save-preset-modal-title").textContent).toBe("Edit details");
    byId<HTMLInputElement>("preset-name-input").value = "Renamed";
    byId("save-preset-confirm").click();
    expect(of("savePreset")).toEqual([]);
    expect(of("updatePresetDetails")).toEqual([{ type: "updatePresetDetails", presetId: "user-mine", name: "Renamed", description: "Bright", tags: ["lead"] }]);

    applyPresetDetails("user-mine", { name: "Renamed", description: "Dark", tags: [] });
    expect(uiState.presetCache.get("user-mine")).toMatchObject({ name: "Renamed", description: "Dark", category: "Blues" });
    expect(uiState.activePresetDraft?.name).toBe("Renamed");
    expect(uiState.presetDirty).toBe(true);
  });
});

describe("a new preset", () => {
  const created = { id: "user-new", name: "New Preset", graph: { nodes: [], edges: [] } } as unknown as Preset;

  it("goes in the player's folder that is open, not in a factory pack's", () => {
    uiState.activePresetFolderId = "f-gigs";
    adoptCreatedPreset(created);
    expect(of("movePresetToFolder").at(-1)).toMatchObject({ folderId: "f-gigs" });

    uiState.activePresetFolderId = PACK_FOLDER;
    adoptCreatedPreset(created);
    expect(of("movePresetToFolder").at(-1)).toMatchObject({ folderId: "__all__" });
  });
});
