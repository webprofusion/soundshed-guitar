import { EffectGuids } from "./effectGuids.js";
import { getCompositeLibrary } from "./compositeEffects.js";
import { uiState } from "./state.js";
import type { Preset, SignalGraph } from "./types.js";

export interface BlendUsage {
  inCurrentSignalChain: boolean;
  presetNames: string[];
  compositeNames: string[];
  inGlobalChain: boolean;
}

export function graphUsesBlend(graph: SignalGraph | null | undefined, blendId: string): boolean {
  if (!graph?.nodes?.length || !blendId) {
    return false;
  }
  return graph.nodes.some((node) => {
    if (node.type !== EffectGuids.kAmpNamBlend && node.type !== "amp_nam_blend") {
      return false;
    }
    return (node.config?.blendId ?? "").trim() === blendId;
  });
}

export function presetUsesBlend(preset: Preset | null | undefined, blendId: string): boolean {
  if (!preset || !blendId) {
    return false;
  }
  if (graphUsesBlend(preset.graph, blendId)) {
    return true;
  }
  return (preset.scenes ?? []).some((scene) => graphUsesBlend(scene.graph, blendId));
}

export function findBlendUsage(blendId: string): BlendUsage {
  const id = blendId.trim();
  const usage: BlendUsage = {
    inCurrentSignalChain: false,
    presetNames: [],
    compositeNames: [],
    inGlobalChain: false,
  };
  if (!id) {
    return usage;
  }

  // Current signal chain: active draft (including unsaved edits/scenes), active composite edit,
  // or the loaded active preset when no draft exists yet.
  if (uiState.activePresetDraft) {
    if (presetUsesBlend(uiState.activePresetDraft, id)) {
      usage.inCurrentSignalChain = true;
    }
  } else if (uiState.activePresetId) {
    const active = uiState.presetCache.get(uiState.activePresetId)
      ?? uiState.presets.find((preset) => preset.id === uiState.activePresetId);
    if (presetUsesBlend(active, id)) {
      usage.inCurrentSignalChain = true;
    }
  }

  if (uiState.compositeEditMode && uiState.compositeEditPreset && presetUsesBlend(uiState.compositeEditPreset, id)) {
    usage.inCurrentSignalChain = true;
  }

  // Multi-Rig active slots also belong to the current signal chain.
  for (const slotId of uiState.mixer?.activePresetIds ?? []) {
    const slotPreset = uiState.presetCache.get(slotId)
      ?? uiState.presets.find((preset) => preset.id === slotId);
    if (presetUsesBlend(slotPreset, id)) {
      usage.inCurrentSignalChain = true;
      break;
    }
  }

  // Global pre/post signal chains.
  if (
    graphUsesBlend(uiState.globalSignalChain?.preChainGraph, id)
    || graphUsesBlend(uiState.globalSignalChain?.postChainGraph, id)
  ) {
    usage.inGlobalChain = true;
  }

  // Saved presets (check presetCache first since it carries full graphs and scenes).
  const seenPresetIds = new Set<string>();
  const scanPreset = (preset?: Preset | null): void => {
    if (!preset || seenPresetIds.has(preset.id)) {
      return;
    }
    seenPresetIds.add(preset.id);
    if (presetUsesBlend(preset, id)) {
      usage.presetNames.push(preset.name?.trim() || preset.id);
    }
  };

  uiState.presetCache.forEach((preset) => scanPreset(preset));
  uiState.presets.forEach((preset) => scanPreset(preset));

  // Composite effect definitions.
  for (const def of getCompositeLibrary()) {
    if (graphUsesBlend(def.innerGraph, id)) {
      usage.compositeNames.push(def.name?.trim() || def.id);
    }
  }

  return usage;
}

export function isBlendInUse(usage: BlendUsage): boolean {
  return usage.inCurrentSignalChain
    || usage.inGlobalChain
    || usage.presetNames.length > 0
    || usage.compositeNames.length > 0;
}

function formatNameList(names: string[], singular: string, plural: string): string {
  if (names.length === 1) {
    return `${singular} "${names[0]}"`;
  }
  const preview = names.slice(0, 3).join(", ");
  const ellipsis = names.length > 3 ? ", …" : "";
  return `${names.length} ${plural} (${preview}${ellipsis})`;
}

export function formatBlendUsageReason(usage: BlendUsage): string | null {
  const parts: string[] = [];
  if (usage.inCurrentSignalChain) {
    parts.push("the current signal chain");
  }
  if (usage.presetNames.length > 0) {
    parts.push(formatNameList(usage.presetNames, "preset", "presets"));
  }
  if (usage.compositeNames.length > 0) {
    parts.push(formatNameList(usage.compositeNames, "composite effect", "composite effects"));
  }
  if (usage.inGlobalChain) {
    parts.push("the global signal chain");
  }
  if (!parts.length) {
    return null;
  }
  const joined = parts.length === 1
    ? parts[0]
    : `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;
  return `Blend is used by ${joined}.`;
}
