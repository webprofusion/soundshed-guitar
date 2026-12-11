/**
 * Which library resources are actually referenced by a preset — directly, or
 * through a blend.
 *
 * Both the cleanup tool and the export need this, and they must agree: cleanup
 * deletes what export would have left out.
 */

import { collectBlendModelIds } from "../blendUtils.js";
import { clonePreset, uiState } from "../state.js";
import type { BlendDefinition, Preset, ResourceRef, ResourceUseItem } from "../types.js";

export function collectPresetBlendIds(preset: Preset): string[] {
  const ids = new Set<string>();
  const scanNodes = (nodes?: Preset["graph"] extends infer G ? G extends { nodes?: infer N } ? N : never : never): void => {
    if (!Array.isArray(nodes)) return;
    nodes.forEach((node) => {
      const blendId = node.config?.blendId ?? "";
      if (blendId) {
        ids.add(blendId);
      }
    });
  };
  scanNodes(preset.graph?.nodes);
  preset.scenes?.forEach((scene) => scanNodes(scene.graph?.nodes));
  return Array.from(ids);
}

export function collectPresetResourceRefs(preset: Preset, blendDefs: BlendDefinition[]): ResourceRef[] {
  const refs: ResourceRef[] = [];
  const seen = new Set<string>();

  const addRef = (type: string | undefined, id: string | undefined, filePath?: string): void => {
    if (!type || !id) {
      return;
    }
    const key = `${type}:${id}`;
    if (seen.has(key)) {
      return;
    }
    seen.add(key);
    refs.push({ type, id, filePath });
  };

  const scanGraph = (graph?: { nodes?: Array<{ resources?: ResourceRef[] }> }): void => {
    graph?.nodes?.forEach((node) => {
      if (Array.isArray(node.resources)) {
        node.resources.forEach((res) => addRef(res.type, res.id, res.filePath));
      }
    });
  };

  scanGraph(preset.graph);
  preset.scenes?.forEach((scene) => scanGraph(scene.graph));

  if (preset.audioFxModelId) {
    addRef("nam", preset.audioFxModelId ?? undefined);
  }
  if (preset.irId) {
    addRef("ir", preset.irId ?? undefined);
  }

  preset.attachments?.forEach((attachment) => {
    if (!attachment.id) {
      return;
    }
    const type = attachment.type === "audiofx" ? "nam" : attachment.type === "ir" ? "ir" : attachment.type;
    addRef(type, attachment.id, attachment.filePath);
  });

  blendDefs.forEach((blend) => {
    collectBlendModelIds(blend).forEach((modelId) => addRef("nam", modelId));
  });

  return refs;
}

export function buildUsedResourceSet(): Set<string> {
  const used = new Set<string>();

  // Engine-computed scene-aware usage truth on library entries comes first.
  for (const [type, list] of Object.entries(uiState.resourceLibrary ?? {})) {
    if (!Array.isArray(list)) continue;
    for (const res of list) {
      if (res?.inUse) {
        used.add(`${type}:${res.id}`);
      }
    }
  }

  const presets = uiState.presets.map((preset) => clonePreset(uiState.presetCache.get(preset.id) ?? preset));
  const blends = (uiState.blendLibrary ?? []).map((blend) => JSON.parse(JSON.stringify(blend)) as BlendDefinition);
  const blendIds = new Set<string>();
  presets.forEach((preset) => {
    collectPresetBlendIds(preset).forEach((id) => blendIds.add(id));
  });
  const referencedBlends = blends.filter((blend) => blendIds.has(blend.id));

  presets.forEach((preset) => {
    collectPresetResourceRefs(preset, referencedBlends).forEach((ref) => {
      if (ref.type && ref.id) {
        used.add(`${ref.type}:${ref.id}`);
      }
    });
  });

  blends.forEach((blend) => {
    collectBlendModelIds(blend).forEach((modelId) => used.add(`nam:${modelId}`));
  });

  return used;
}

export function getResourceUsedBy(
  resourceType: string,
  resourceId: string,
): { inUse: boolean; names: string[]; items: ResourceUseItem[]; count: number } {
  const list = uiState.resourceLibrary?.[resourceType] ?? [];
  const res = list.find((r) => r.id === resourceId);
  if (res && (res.inUse || (res.usedBy && res.usedBy.length > 0) || (res.usedByItems && res.usedByItems.length > 0))) {
    const names = res.usedBy ?? [];
    const items: ResourceUseItem[] = Array.isArray(res.usedByItems) && res.usedByItems.length > 0
      ? res.usedByItems
      : names.map((label) => {
        const isBlend = label.startsWith("Blend: ");
        return { kind: isBlend ? "blend" : "preset", id: "", name: isBlend ? label.slice(7) : label };
      });
    return { inUse: true, names, items, count: res.usedByCount ?? Math.max(names.length, items.length) };
  }
  const used = buildUsedResourceSet().has(`${resourceType}:${resourceId}`);
  return { inUse: used, names: [], items: [], count: used ? 1 : 0 };
}

/** Resource keys (`type:id`) and normalized paths currently loaded in the active preset's signal chain. */
export function getActiveChainResources(): { keys: Set<string>; paths: Set<string> } {
  const keys = new Set<string>();
  const paths = new Set<string>();
  const scanNodes = (nodes?: Array<{ resources?: ResourceRef[] }>): void => {
    if (!Array.isArray(nodes)) return;
    for (const node of nodes) {
      for (const res of node.resources ?? []) {
        if (res.type && res.id) {
          keys.add(`${res.type}:${res.id}`);
        }
        if (res.filePath) {
          paths.add(res.filePath.replace(/\\/g, "/").toLowerCase());
        }
      }
    }
  };
  const draft = uiState.activePresetDraft;
  if (draft) {
    scanNodes(draft.graph?.nodes);
    const activeScene = draft.scenes?.find((s) => s.id === uiState.activePresetSceneId);
    scanNodes(activeScene?.graph?.nodes);
  }
  scanNodes(uiState.globalSignalChain?.preChainGraph?.nodes);
  scanNodes(uiState.globalSignalChain?.postChainGraph?.nodes);
  return { keys, paths };
}
