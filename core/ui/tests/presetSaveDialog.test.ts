/**
 * The save dialog: a name, a folder and tags, with the rest under More. It starts on no folder or
 * the one last saved to, never a factory pack's, and leaves the stored category as it was.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Preset, PresetFolder } from "../ts/types";
import { readPagePart } from "./pageParts";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);

const { uiState } = await import("../ts/state.js");
const { adoptCreatedPreset, initializeSavePresetModal, openSavePresetModal } = await import("../ts/presets/saveModal.js");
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
  it("asks for a name, a folder and tags, and keeps the rest under More", () => {
    play("pack-lead");
    openSavePresetModal();
    const modal = byId("save-preset-modal");
    const more = byId<HTMLDetailsElement>("save-preset-more");
    const outside = Array.from(modal.querySelectorAll("label")).filter((label) => !more.contains(label));
    expect(outside.map((label) => label.textContent)).toEqual(["Name", "Folder", "Tags"]);
    expect(more.open).toBe(false);
    expect(more.contains(byId("preset-description-input"))).toBe(true);
    expect(modal.textContent).not.toContain("Category");

    more.open = true;
    openSavePresetModal();
    expect(more.open).toBe(false);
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

  it("writes the category back as it was", () => {
    play("user-mine", { category: "Blues" });
    openEditPresetModal();
    byId<HTMLInputElement>("preset-name-input").value = "Renamed";
    byId("save-preset-confirm").click();
    expect(of("savePreset")[0]).toMatchObject({ name: "Renamed", category: "Blues", description: "Bright", preset: expect.objectContaining({ category: "Blues" }) });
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
