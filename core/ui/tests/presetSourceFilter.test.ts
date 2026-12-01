import { beforeEach, describe, expect, it, vi } from "vitest";

window.IPlugSendMsg = vi.fn();

const { replaceAppSettings } = await import("../ts/appSettingsStore.js");
const { uiState } = await import("../ts/state.js");
const {
  PRESET_SOURCE_FILTER_SETTING,
  getFilteredPresets,
  getPresetSourceFilter,
  normalizePresetSourceFilter,
  setPresetSourceFilter,
} = await import("../ts/presets/filter.js");

describe("preset source filter (All / User / Factory)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    replaceAppSettings({});
    uiState.activePresetFolderId = "__all__";
    uiState.presetFolders = [];
    uiState.presets = [
      { id: "factory-1", name: "Factory Clean", source: "factory" },
      { id: "user-1", name: "My Crunch", source: "user" },
      { id: "session-1", name: "Session Lead", source: "session" },
      { id: "factory-2", name: "Factory Metal", source: "factory" },
    ];
  });

  it("defaults to all and normalizes unknown values to all", () => {
    expect(getPresetSourceFilter()).toBe("all");
    expect(normalizePresetSourceFilter("USER")).toBe("user");
    expect(normalizePresetSourceFilter(" factory ")).toBe("factory");
    expect(normalizePresetSourceFilter("unknown")).toBe("all");
    expect(normalizePresetSourceFilter(null)).toBe("all");
  });

  it("filters presets by all, user, and factory", () => {
    expect(getFilteredPresets("").map((p) => p.id)).toEqual([
      "factory-1",
      "factory-2",
      "user-1",
      "session-1",
    ]);

    setPresetSourceFilter("user");
    expect(getPresetSourceFilter()).toBe("user");
    expect(getFilteredPresets("").map((p) => p.id)).toEqual(["user-1", "session-1"]);

    setPresetSourceFilter("factory");
    expect(getPresetSourceFilter()).toBe("factory");
    expect(getFilteredPresets("").map((p) => p.id)).toEqual(["factory-1", "factory-2"]);
  });

  it("persists the selected filter to appSettings and restores it from appSettings", () => {
    setPresetSourceFilter("user");
    expect(uiState.appSettings[PRESET_SOURCE_FILTER_SETTING]).toBe("user");
    expect(window.IPlugSendMsg).toHaveBeenCalled();

    // Simulate app restart with stored appSettings arriving from the engine.
    replaceAppSettings({ [PRESET_SOURCE_FILTER_SETTING]: "factory" });
    expect(getPresetSourceFilter()).toBe("factory");
    expect(getFilteredPresets("").map((p) => p.id)).toEqual(["factory-1", "factory-2"]);
  });
});
