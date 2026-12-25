import { beforeEach, describe, expect, it } from "vitest";
import { uiState } from "../ts/state.js";
import { FEATURE_GROUPS, Features, getFeatureSettingKey, isFeatureEnabled, isJamExperienceEnabled } from "../ts/featureFlags.js";
import { AppSetting } from "../ts/generated/appConfig.js";
import { resolveJamSection } from "../ts/jam/state.js";

const idsIn = (group: "core" | "power"): string[] =>
  FEATURE_GROUPS.find(({ id }) => id === group)?.features.map(({ id }) => id) ?? [];

describe("the core switches", () => {
  const core = [Features.OnlineTones, Features.JamPage, Features.Recording, Features.MultiRig];

  beforeEach(() => {
    uiState.appSettings = {};
  });

  it("are four, on until switched off, whatever the old advanced options say", () => {
    expect(idsIn("core")).toEqual(core);
    uiState.appSettings = { "ui.advancedOptionsEnabled": false };
    for (const feature of core) expect(isFeatureEnabled(feature)).toBe(true);
    for (const feature of core) {
      uiState.appSettings = { [getFeatureSettingKey(feature)]: false };
      expect(core.filter((other) => !isFeatureEnabled(other))).toEqual([feature]);
    }
  });

  it("show the Jam page while Jam or Recording is on, each with its own sections", () => {
    const sections = (): string[] => (["backingTracks", "scales", "riffs", "practiceTool"] as const).filter((id) => resolveJamSection(id) === id);
    uiState.appSettings = { [AppSetting.featuresJamPageEnabled]: false };
    expect(isJamExperienceEnabled()).toBe(true);
    expect(sections()).toEqual(["riffs"]);
    uiState.appSettings = { [AppSetting.featuresRecordingEnabled]: false };
    expect(isJamExperienceEnabled()).toBe(true);
    expect(sections()).toEqual(["backingTracks", "scales", "practiceTool"]);
    uiState.appSettings = { [AppSetting.featuresJamPageEnabled]: false, [AppSetting.featuresRecordingEnabled]: false };
    expect(isJamExperienceEnabled()).toBe(false);
  });
});

describe("Pickup Match feature flag", () => {
  beforeEach(() => {
    uiState.appSettings = {} as typeof uiState.appSettings;
  });

  it("is off by default, as an experimental Power Feature", () => {
    expect(isFeatureEnabled(Features.PickupMatch)).toBe(false);
    expect(idsIn("power")).toContain(Features.PickupMatch);
  });

  it("does not follow the legacy advanced-options switch", () => {
    uiState.appSettings = { "ui.advancedOptionsEnabled": true } as unknown as typeof uiState.appSettings;
    expect(isFeatureEnabled(Features.PickupMatch)).toBe(false);
  });

  it("is on for a user who switched it on", () => {
    uiState.appSettings = { "features.pickupMatch.enabled": true } as unknown as typeof uiState.appSettings;
    expect(isFeatureEnabled(Features.PickupMatch)).toBe(true);
  });
});
