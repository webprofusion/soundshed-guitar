import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Preset } from "../ts/types";

// When the active preset is a composite effect (carries `preset.composite`),
// Save persists it back to the composite library via `saveActiveAsComposite`
// instead of saving a regular preset, and Edit opens the Composite Properties panel.

const postMessage = vi.fn();
const showNotification = vi.fn();

vi.mock("../ts/bridge.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  postMessage: (...args: unknown[]) => postMessage(...args),
}));
vi.mock("../ts/notifications.js", () => ({
  clearNotification: vi.fn(),
  showNotification: (...args: unknown[]) => showNotification(...args),
}));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));
vi.mock("../ts/dataLibraries.js", () => ({
  REMOTE_BASE_URL: "",
  buildAttachmentsFromPreset: () => [],
  getDefaultPresets: () => [],
}));
vi.mock("../ts/presets/toolbar.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  updatePresetActionButtons: vi.fn(),
}));

const { uiState } = await import("../ts/state.js");
const { saveOverwriteCurrentPreset, openEditPresetModal } = await import("../ts/presets/actions.js");

function compositePreset(id: string): Preset {
  return {
    id,
    name: "My Drive Strip",
    category: "drive",
    version: 2,
    graph: { nodes: [{ id: "__input__", type: "input", params: {} }, { id: "__output__", type: "output", params: {} }], edges: [] },
    composite: {
      effectCategory: "drive",
      exposedParams: [{ paramId: "drive", displayName: "Drive", nodeId: "od1", nodeParamKey: "drive" }],
      exposedResources: [],
    },
  } as unknown as Preset;
}

beforeEach(() => {
  postMessage.mockReset();
  showNotification.mockReset();
  const p = compositePreset("comp-1");
  uiState.activePresetId = "comp-1";
  uiState.activePresetDraft = p;
  uiState.presetCache = new Map([["comp-1", p]]);
});

describe("saving a preset-backed composite effect", () => {
  it("Save routes to saveActiveAsComposite with composite metadata", () => {
    void saveOverwriteCurrentPreset();

    expect(postMessage).toHaveBeenCalledTimes(1);
    const sent = postMessage.mock.calls[0][0] as Record<string, unknown>;
    expect(sent.type).toBe("saveActiveAsComposite");
    expect(sent.saveAsNew).toBe(false);
    expect(sent.id).toBe("comp-1");
    expect(sent.effectCategory).toBe("drive");
    expect(Array.isArray(sent.exposedParams)).toBe(true);
  });

  it("Edit dispatches open-composite-editor-panel instead of opening the preset modal", () => {
    const listener = vi.fn();
    window.addEventListener("open-composite-editor-panel", listener, { once: true });
    openEditPresetModal();
    expect(listener).toHaveBeenCalledTimes(1);
  });
});
