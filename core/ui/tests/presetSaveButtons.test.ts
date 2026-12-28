/**
 * Save is spelled out over the preset's name, and Save As is in the "..." menu. Save As follows
 * the preset: it is offered for any saved preset, and not for a new draft, which Save names.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Preset } from "../ts/types";
import { readPagePart } from "./pageParts";

const showNotification = vi.fn();

vi.mock("../ts/notifications.js", () => ({
  clearNotification: vi.fn(),
  showNotification: (...args: unknown[]) => showNotification(...args),
}));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));

const TOOLBAR = readPagePart("preset-toolbar-row.html");

const { uiState } = await import("../ts/state.js");
const { updatePresetActionButtons } = await import("../ts/presets/toolbar.js");
const { saveOverwriteCurrentPreset } = await import("../ts/presets/actions.js");
const { initializeSaveAsButton } = await import("../ts/presets/saveModal.js");

const button = (id: string) => document.getElementById(id) as HTMLButtonElement;
const label = (id: string) => button(id).querySelector(".preset-action-btn-label")?.textContent?.trim();

function preset(id: string): Preset {
  return { id, name: id, category: "User", version: 2, graph: { nodes: [], edges: [] } } as unknown as Preset;
}

function activate(id: string, isNew = false, changed = false): void {
  uiState.presetDirty = changed;
  uiState.activePresetId = id;
  uiState.activePresetIsNew = isNew;
  uiState.presetCache = new Map([[id, preset(id)]]);
  updatePresetActionButtons();
}

beforeEach(() => {
  document.body.innerHTML = TOOLBAR;
  uiState.presetDirty = false;
});

describe("the preset bar's Save and the menu's Save As", () => {
  it("name themselves with a visible label, not an icon alone", () => {
    expect(label("preset-save-btn")).toBe("Save");
    expect(button("preset-save-as-btn").textContent?.trim()).toBe("Save As");
  });

  it("are both available for one of your own presets once it is changed", () => {
    activate("user-my-preset", false, true);
    expect(button("preset-save-btn").disabled).toBe(false);
    expect(button("preset-save-as-btn").hidden).toBe(false);
    expect(button("preset-save-as-btn").disabled).toBe(false);
  });

  it("turn Save off only while there is nothing to save", () => {
    for (const id of ["user-my-preset", "factory-clean"]) {
      activate(id);
      expect(button("preset-save-btn").disabled).toBe(true);
      expect(button("preset-save-btn").title).toBe("No changes to save");
      expect(button("preset-save-as-btn").hidden).toBe(false);
      expect(button("preset-save-as-btn").disabled).toBe(false);
    }
    uiState.activePresetId = null;
    updatePresetActionButtons();
    expect(button("preset-save-btn").disabled).toBe(true);
  });

  it("leave Save on for a preset with a hosted plugin, whose own settings count as no change", () => {
    activate("user-my-preset");
    const held = uiState.presetCache.get("user-my-preset")!;
    held.scenes = [{ id: "s1", title: "", graph: { nodes: [{ id: "p", type: "plugin_host" }], edges: [] } }] as unknown as Preset["scenes"];
    updatePresetActionButtons();
    expect(button("preset-save-btn").disabled).toBe(false);
  });

  it("keep the changes to a factory preset in a copy: Save opens the save dialog", () => {
    document.body.innerHTML += '<div id="save-preset-modal" style="display:none"><h3 id="save-preset-modal-title"></h3><input id="preset-name-input" /></div>';
    activate("factory-clean", false, true);
    expect(button("preset-save-btn").disabled).toBe(false);
    expect(button("preset-save-btn").title).toBe("Save this preset as a new copy");

    void saveOverwriteCurrentPreset();
    const modal = document.getElementById("save-preset-modal") as HTMLElement;
    expect(modal.style.display).toBe("flex");
    expect(modal.dataset.saveMode).toBe("save-as");
    expect(modal.dataset.sourcePresetId).toBe("factory-clean");
    expect(modal.dataset.editingPresetId).toBeUndefined();
  });

  it("offer Save but no Save As for a new preset that has not been given its details", () => {
    activate("user-new-draft", true);
    expect(button("preset-save-btn").disabled).toBe(false);
    expect(button("preset-save-as-btn").hidden).toBe(true);
    expect(button("preset-save-as-btn").disabled).toBe(true);
  });

  it("opens the save dialog from Save As", () => {
    document.body.innerHTML += '<div id="save-preset-modal" style="display:none"><h3 id="save-preset-modal-title"></h3><input id="preset-name-input" /><select id="preset-category-input"></select><textarea id="preset-description-input"></textarea><input id="preset-tags-input" /><button id="confirm-save-preset-btn"></button></div>';
    activate("user-my-preset");
    initializeSaveAsButton();
    button("preset-save-as-btn").click();
    expect((document.getElementById("save-preset-modal") as HTMLElement).style.display).toBe("flex");
  });
});
