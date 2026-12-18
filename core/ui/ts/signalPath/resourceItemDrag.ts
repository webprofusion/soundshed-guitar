/**
 * Dragging an individual NAM model or IR (from the Resource Library, Local Folders,
 * or Tone 3000) directly onto a compatible node in the signal chain.
 */

import { postMessage } from "../bridge.js";
import { EffectGuids } from "../effectGuids.js";
import { resolveExposedResourceSlot } from "../exposedResourceSlots.js";
import { showNotification } from "../notifications.js";
import { EffectTypeRegistry, getNodeEffectInfo } from "../presetV2.js";
import { getSignalPathPreset, uiState } from "../state.js";
import { ensureTone3000Session, isTone3000AuthReady } from "../tone3000.js";
import type { Tone3000Tone } from "../tone3000ApiTypes.js";
import { fetchTone3000Models, importTone3000Models } from "../tone3000Shared.js";
import type { GraphNode } from "../types.js";
import { sendNodeResourceUpdate } from "./commands.js";
import { getSelectedNodeId } from "./state.js";
import {
  RESOURCE_ITEM_DRAG_START_EVENT,
  RESOURCE_ITEM_QUICK_LOAD_EVENT,
  dispatchResourceItemDragStart,
  dispatchResourceItemQuickLoad,
  inferTone3000ResourceType,
  type DragResourceType,
  type FolderResourceDragPayload,
  type LibraryResourceDragPayload,
  type ResourceItemDragPayload,
  type ResourceItemDragStartDetail,
  type Tone3000ModelDragPayload,
  type Tone3000ToneDragPayload,
} from "./resourceItemDragEvents.js";
import { tr } from "../i18n.js";

export {
  RESOURCE_ITEM_DRAG_START_EVENT,
  RESOURCE_ITEM_QUICK_LOAD_EVENT,
  dispatchResourceItemDragStart,
  dispatchResourceItemQuickLoad,
  inferTone3000ResourceType,
  type DragResourceType,
  type FolderResourceDragPayload,
  type LibraryResourceDragPayload,
  type ResourceItemDragPayload,
  type ResourceItemDragStartDetail,
  type Tone3000ModelDragPayload,
  type Tone3000ToneDragPayload,
};

export interface NodeResourceDropSlot {
  resourceIndex: number;
  exposedResourceId?: string;
}

/**
 * Resolves the first slot on `node` that accepts `resourceType`, or null when the
 * node does not take that kind of resource. Covers NAM amps/pedals, IR cabinets,
 * Convolution Reverb, and composites exposing NAM or IR slots.
 */
export function resolveNodeResourceDropSlot(
  node: GraphNode,
  resourceType: DragResourceType,
): NodeResourceDropSlot | null {
  const info = getNodeEffectInfo(node);
  const exposed = info?.exposedResources;
  if (Array.isArray(exposed) && exposed.length > 0) {
    for (let declarationIndex = 0; declarationIndex < exposed.length; declarationIndex += 1) {
      const entry = exposed[declarationIndex];
      if (entry.resourceType === resourceType) {
        return {
          resourceIndex: resolveExposedResourceSlot(node.type, entry.resourceIndex, declarationIndex),
          exposedResourceId: entry.resourceId,
        };
      }
    }
  }

  const resolvedType = EffectTypeRegistry.resolve(node.type);
  if (resourceType === "nam") {
    if (resolvedType === EffectGuids.kAmpNamOptimized || resolvedType === EffectGuids.kFxNam) {
      return { resourceIndex: 0 };
    }
  } else if (resourceType === "ir") {
    if (resolvedType === EffectGuids.kCabIr || resolvedType === EffectGuids.kReverbIr) {
      return { resourceIndex: 0 };
    }
  }

  return null;
}

function findLibraryResourceById(resourceType: DragResourceType, resourceId: string): string | null {
  const list = uiState.resourceLibrary[resourceType] ?? [];
  const match = list.find((item) => item.id === resourceId);
  return match ? match.id : null;
}

export async function applyResourceItemDropToNode(
  payload: ResourceItemDragPayload,
  nodeId: string,
  slot: NodeResourceDropSlot,
): Promise<void> {
  if (payload.kind === "library") {
    sendNodeResourceUpdate(
      nodeId,
      payload.resourceType,
      payload.resourceId,
      "",
      slot.resourceIndex,
      undefined,
      slot.exposedResourceId,
    );
    return;
  }

  if (payload.kind === "folder") {
    if (payload.libraryResourceId) {
      sendNodeResourceUpdate(
        nodeId,
        payload.resourceType,
        payload.libraryResourceId,
        "",
        slot.resourceIndex,
        undefined,
        slot.exposedResourceId,
      );
      return;
    }

    postMessage({
      type: "saveLocalLibraryResource",
      resourceType: payload.resourceType,
      filePath: payload.filePath,
      name: payload.name,
      category: payload.category ?? (payload.resourceType === "ir" ? "cab" : "Local"),
      ...(payload.tags?.length ? { tags: payload.tags } : {}),
      metadata: payload.metadata ?? { provider: "local" },
      nodeId,
      resourceIndex: slot.resourceIndex,
    });
    return;
  }

  if (payload.kind === "tone3000-model") {
    const existingId = payload.libraryResourceId
      || findLibraryResourceById(payload.resourceType, `tone3000:${payload.model.id}`);
    if (existingId) {
      sendNodeResourceUpdate(
        nodeId,
        payload.resourceType,
        existingId,
        "",
        slot.resourceIndex,
        undefined,
        slot.exposedResourceId,
      );
      return;
    }

    const expectedPresetId = uiState.activePresetId;
    const expectedSceneId = uiState.activePresetSceneId;
    const isTargetStillLive = (): boolean => {
      if (uiState.activePresetId !== expectedPresetId || uiState.activePresetSceneId !== expectedSceneId) {
        return false;
      }
      const preset = getSignalPathPreset();
      return Boolean(preset?.graph?.nodes?.some((n) => n.id === nodeId));
    };

    showNotification(tr("common.tone3000"), tr("common.importing2", { name: payload.name }));
    try {
      await ensureTone3000Session();
      if (!isTone3000AuthReady()) {
        showNotification(tr("common.tone3000"), tr("tone3000.tone3000SessionMissing"));
        return;
      }
      const normalizedTone: Tone3000Tone = payload.tone.platform
        ? payload.tone
        : { ...payload.tone, platform: payload.resourceType };
      const result = await importTone3000Models(normalizedTone, [payload.model]);
      const importedId = result.importedResourceIds[0];
      if (!importedId) {
        showNotification(tr("common.tone3000"), tr("library.couldNotImport", { name: payload.name }));
        return;
      }
      if (!isTargetStillLive()) {
        return;
      }
      sendNodeResourceUpdate(
        nodeId,
        payload.resourceType,
        importedId,
        "",
        slot.resourceIndex,
        undefined,
        slot.exposedResourceId,
      );
      showNotification(tr("common.tone3000"), tr("library.loadedIntoSignalChain", { name: payload.name }));
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      showNotification(tr("common.tone3000"), tr("common.importFailed2", { error: message }));
    }
    return;
  }

  // tone3000-tone: fetch its models, prefer one already in library else import the first.
  const expectedPresetId = uiState.activePresetId;
  const expectedSceneId = uiState.activePresetSceneId;
  const isTargetStillLive = (): boolean => {
    if (uiState.activePresetId !== expectedPresetId || uiState.activePresetSceneId !== expectedSceneId) {
      return false;
    }
    const preset = getSignalPathPreset();
    return Boolean(preset?.graph?.nodes?.some((n) => n.id === nodeId));
  };
  showNotification(tr("common.tone3000"), tr("common.loading3", { name: payload.name }));
  try {
    await ensureTone3000Session();
    if (!isTone3000AuthReady()) {
      showNotification(tr("common.tone3000"), tr("tone3000.tone3000SessionMissing"));
      return;
    }
    const models = await fetchTone3000Models(payload.tone);
    if (!models.length) {
      showNotification(tr("common.tone3000"), tr("library.noModelsFoundFor", { name: payload.name }));
      return;
    }
    const existingModel = models.find((m) => findLibraryResourceById(payload.resourceType, `tone3000:${m.id}`));
    const chosen = existingModel ?? models[0];
    const existingId = findLibraryResourceById(payload.resourceType, `tone3000:${chosen.id}`);
    if (existingId) {
      if (!isTargetStillLive()) {
        return;
      }
      sendNodeResourceUpdate(
        nodeId,
        payload.resourceType,
        existingId,
        "",
        slot.resourceIndex,
        undefined,
        slot.exposedResourceId,
      );
      showNotification(tr("common.tone3000"), tr("library.loadedIntoSignalChain", { name: chosen.name || payload.name }));
      return;
    }
    const normalizedTone: Tone3000Tone = payload.tone.platform
      ? payload.tone
      : { ...payload.tone, platform: payload.resourceType };
    const result = await importTone3000Models(normalizedTone, [chosen]);
    const importedId = result.importedResourceIds[0];
    if (!importedId) {
      showNotification(tr("common.tone3000"), tr("library.couldNotImport", { name: chosen.name || payload.name }));
      return;
    }
    if (!isTargetStillLive()) {
      return;
    }
    sendNodeResourceUpdate(
      nodeId,
      payload.resourceType,
      importedId,
      "",
      slot.resourceIndex,
      undefined,
      slot.exposedResourceId,
    );
    showNotification(tr("common.tone3000"), tr("library.loadedIntoSignalChain", { name: chosen.name || payload.name }));
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    showNotification(tr("common.tone3000"), tr("common.importFailed2", { error: message }));
  }
}

/**
 * Where a one-click load goes: the selected node if it takes `resourceType`, otherwise the
 * first node of the active scene that does.
 */
export function findResourceLoadTarget(
  resourceType: DragResourceType,
): { node: GraphNode; slot: NodeResourceDropSlot } | null {
  const preset = uiState.activePresetDraft;
  const scenes = preset?.scenes ?? [];
  const activeScene = scenes.find((s) => s.id === preset?.activeSceneId) ?? scenes[0];
  const nodes = activeScene?.graph?.nodes ?? [];
  const selectedId = getSelectedNodeId();
  const selected = selectedId ? nodes.find((n) => n.id === selectedId) : undefined;

  for (const node of selected ? [selected, ...nodes.filter((n) => n !== selected)] : nodes) {
    const slot = resolveNodeResourceDropSlot(node, resourceType);
    if (slot) return { node, slot };
  }
  return null;
}