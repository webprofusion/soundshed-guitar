/**
 * Save and Save As are spelled out in the preset toolbar. Save was a bare floppy disk and Save As
 * was only in the "..." menu, so neither was easy to find. The toolbar's Save As does what the
 * menu's does, and follows the same rules for when it is available.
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

describe("the preset toolbar's Save and Save As", () => {
  it("name themselves with a visible label, not an icon alone", () => {
    expect(label("preset-save-btn")).toBe("Save");
    expect(label("preset-save-as-toolbar-btn")).toBe("Save As");
  });

  it("are both available for one of your own presets once it is changed", () => {
    activate("user-my-preset", false, true);
    expect(button("preset-save-btn").disabled).toBe(false);
    expect(button("preset-save-as-toolbar-btn").hidden).toBe(false);
    expect(button("preset-save-as-toolbar-btn").disabled).toBe(false);
  });

  it("turn Save off only while there is nothing to save", () => {
    for (const id of ["user-my-preset", "factory-clean"]) {
      activate(id);
      expect(button("preset-save-btn").disabled).toBe(true);
      expect(button("preset-save-btn").title).toBe("No changes to save");
      expect(button("preset-save-as-toolbar-btn").disabled).toBe(false);
    }
    uiState.activePresetId = null;
    updatePresetActionButtons();
    expect(button("preset-save-btn").disabled).toBe(true);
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
    expect(button("preset-save-as-toolbar-btn").hidden).toBe(true);
    expect(button("preset-save-as-toolbar-btn").disabled).toBe(true);
    expect(button("preset-save-as-btn").hidden).toBe(true);
  });

  it("both run Save As: the toolbar's and the menu's", () => {
    document.body.innerHTML += '<div id="save-preset-modal" style="display:none"><h3 id="save-preset-modal-title"></h3><input id="preset-name-input" /><select id="preset-category-input"></select><textarea id="preset-description-input"></textarea><input id="preset-tags-input" /><button id="confirm-save-preset-btn"></button></div>';
    activate("user-my-preset");
    initializeSaveAsButton();
    const modal = document.getElementById("save-preset-modal") as HTMLElement;

    button("preset-save-as-toolbar-btn").click();
    expect(modal.style.display).toBe("flex");
    modal.style.display = "none";
    button("preset-save-as-btn").click();
    expect(modal.style.display).toBe("flex");
  });
});
