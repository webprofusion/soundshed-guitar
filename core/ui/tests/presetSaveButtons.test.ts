/**
 * Save is spelled out beside the preset's name, and Save As is in the "..." menu. Save As follows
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
const { initializeSaveAsButton } = await import("../ts/presets/saveModal.js");

const button = (id: string) => document.getElementById(id) as HTMLButtonElement;
const label = (id: string) => button(id).querySelector(".preset-action-btn-label")?.textContent?.trim();

function preset(id: string): Preset {
  return { id, name: id, category: "User", version: 2, graph: { nodes: [], edges: [] } } as unknown as Preset;
}

function activate(id: string, isNew = false): void {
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

  it("are both available for one of your own presets", () => {
    activate("user-my-preset");
    expect(button("preset-save-btn").disabled).toBe(false);
    expect(button("preset-save-as-btn").hidden).toBe(false);
    expect(button("preset-save-as-btn").disabled).toBe(false);
  });

  it("offer Save As for a factory preset", () => {
    activate("factory-clean");
    expect(button("preset-save-as-btn").hidden).toBe(false);
    expect(button("preset-save-as-btn").disabled).toBe(false);
  });

  it("offer no Save As for a new preset that has not been given its details", () => {
    activate("user-new-draft", true);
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
