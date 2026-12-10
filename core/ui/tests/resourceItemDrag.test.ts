import { describe, expect, it } from "vitest";
import { EffectGuids } from "../ts/effectGuids.js";
import { EffectTypeRegistry } from "../ts/presetV2.js";
import { inferTone3000ResourceType, resolveNodeResourceDropSlot } from "../ts/signalPath/resourceItemDrag.js";
import type { GraphNode } from "../ts/types.js";

function makeNode(type: string, id = "n1"): GraphNode {
  return { id, type, enabled: true, params: {} } as GraphNode;
}

describe("resolveNodeResourceDropSlot", () => {
  it("accepts nam on NAM amp and NAM pedal nodes, rejects ir", () => {
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kAmpNamOptimized), "nam")).toEqual({ resourceIndex: 0 });
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kAmpNamOptimized), "ir")).toBeNull();
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kFxNam), "nam")).toEqual({ resourceIndex: 0 });
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kFxNam), "ir")).toBeNull();
  });

  it("accepts ir on IR Cabinet and Convolution Reverb nodes, rejects nam", () => {
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kCabIr), "ir")).toEqual({ resourceIndex: 0 });
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kCabIr), "nam")).toBeNull();
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kReverbIr), "ir")).toEqual({ resourceIndex: 0 });
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kReverbIr), "nam")).toBeNull();
  });

  it("rejects non-resource nodes", () => {
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kNoiseGate), "nam")).toBeNull();
    expect(resolveNodeResourceDropSlot(makeNode(EffectGuids.kNoiseGate), "ir")).toBeNull();
  });

  it("resolves exposed resource slots on composite effects by declaration order", () => {
    const compositeType = "composite:test-amp-cab";
    EffectTypeRegistry.register(compositeType, {
      type: compositeType,
      displayName: "Test Amp+Cab",
      category: "amp",
      requiresResource: false,
      exposedResources: [
        { resourceId: "amp_slot", displayName: "Amp", nodeId: "inner_amp", resourceType: "nam", resourceIndex: 0 },
        { resourceId: "cab_slot", displayName: "Cab", nodeId: "inner_cab", resourceType: "ir", resourceIndex: 0 },
      ],
    });
    expect(resolveNodeResourceDropSlot(makeNode(compositeType), "nam")).toEqual({
      resourceIndex: 0,
      exposedResourceId: "amp_slot",
    });
    expect(resolveNodeResourceDropSlot(makeNode(compositeType), "ir")).toEqual({
      resourceIndex: 1,
      exposedResourceId: "cab_slot",
    });
  });
});

describe("inferTone3000ResourceType", () => {
  it("detects ir from platform, format, or gear", () => {
    expect(inferTone3000ResourceType({ id: "1", platform: "ir" })).toBe("ir");
    expect(inferTone3000ResourceType({ id: "2", format: "ir" })).toBe("ir");
    expect(inferTone3000ResourceType({ id: "3", gear: "cab" })).toBe("ir");
    expect(inferTone3000ResourceType({ id: "4", gear: "space" })).toBe("ir");
  });

  it("defaults to nam for amp, pedal, preamp, full-rig", () => {
    expect(inferTone3000ResourceType({ id: "5", gear: "amp", platform: "nam" })).toBe("nam");
    expect(inferTone3000ResourceType({ id: "6", gear: "pedal" })).toBe("nam");
    expect(inferTone3000ResourceType({ id: "7", gear: "full-rig", format: "nam" })).toBe("nam");
  });
});
