import { describe, expect, it } from "vitest";
import { sanitizePresetForArchive } from "../ts/presets.js";
import { cleanupPresetForUi } from "../ts/presets/validate.js";

describe("sanitizePresetForArchive", () => {
  it("removes legacy and global signal-chain state from shared/export payloads", () => {
    const preset = {
      id: "preset-1",
      name: "Shared Preset",
      global: {
        inputTrim: -3,
        outputTrim: 1,
        outputVolume: 0.8,
        autoLevelInput: true,
        autoLevelOutput: false,
        transpose: 2,
      },
      globals: {
        inputTrim: -3,
        outputTrim: 1,
        outputVolume: 0.8,
        autoLevelInput: true,
        autoLevelOutput: false,
        transpose: 2,
      },
      globalSignalChain: {
        inputGain: -3,
        outputGain: 1,
        preChainGraph: { nodes: [], edges: [] },
        postChainGraph: { nodes: [], edges: [] },
      },
      graph: {
        nodes: [{ id: "input", type: "input" }, { id: "amp", type: "amp" }],
        edges: [{ from: "input", to: "amp" }],
      },
    } as any;

    const cleaned = sanitizePresetForArchive(preset);

    expect(cleaned).not.toHaveProperty("global");
    expect(cleaned).not.toHaveProperty("globals");
    expect(cleaned).not.toHaveProperty("globalSignalChain");
    expect(cleaned.graph).toEqual(preset.graph);
  });
});

describe("Validate and Clean Up", () => {
  it("know every field a preset is saved with", () => {
    const preset = {
      id: "preset-1",
      name: "Mine",
      designedPeakInputDbfs: -12,
      toneSharingOrigin: { source: "toneSharingApi", itemId: "i1", republishBlocked: true },
      composite: { id: "c1" },
      stray: true,
      graph: { nodes: [], edges: [] },
    } as any;
    const { cleaned } = cleanupPresetForUi(preset);
    expect(cleaned).toMatchObject({
      designedPeakInputDbfs: -12,
      toneSharingOrigin: preset.toneSharingOrigin,
      composite: preset.composite,
    });
    expect(cleaned).not.toHaveProperty("stray");
  });
});
