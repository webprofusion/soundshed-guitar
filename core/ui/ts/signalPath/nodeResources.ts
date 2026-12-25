import type {
  GraphNode,
  Preset,
} from "../types.js";
import { uiState } from "../state.js";
import {
  getSelectedNodeId,
} from "./state.js";

/** The id the engine plays a shared tone's preview under: "preview-<item id>" (`PluginControllerTonePreview.cpp`). */
export const PREVIEW_PRESET_PREFIX = "preview-";

/**
 * Whether a model or IR is one the engine staged for the preview that is playing: a temporary file under the
 * reference's own id. The library does not have it, and nothing is missing.
 */
export function isPreviewResource(ref: { filePath?: string }): boolean {
  return Boolean(ref.filePath) && (uiState.activePresetId ?? "").startsWith(PREVIEW_PRESET_PREFIX);
}

export function getResourceBaseName(filePath: string): string {
  const normalized = filePath.replace(/\\/g, "/");
  return normalized.split("/").pop() || filePath;
}

export function getSelectedSignalPathNode(preset: Preset | null | undefined): GraphNode | null {
  if (!getSelectedNodeId() || !preset?.graph) {
    return null;
  }

  return preset.graph.nodes.find((node) => node.id === getSelectedNodeId()) ?? null;
}

export function getNodeResourceAtIndex(node: GraphNode, index = 0): { id: string; filePath: string; parameterValue?: number; source?: Record<string, string> } {
  const anyNode = node as unknown as {
    resources?: unknown;
  };

  if (Array.isArray(anyNode.resources)) {
    const res = anyNode.resources[index] as { id?: unknown; resourceId?: unknown; embeddedId?: unknown; filePath?: unknown; parameterValue?: unknown; source?: unknown } | undefined;
    const id = typeof res?.id === "string"
      ? res.id
      : (typeof res?.resourceId === "string"
        ? res.resourceId
        : (typeof res?.embeddedId === "string" ? res.embeddedId : ""));
    const filePath = typeof res?.filePath === "string" ? res.filePath : "";
    const parameterValue = typeof res?.parameterValue === "number" ? res.parameterValue : undefined;
    const source = res?.source && typeof res.source === "object" && !Array.isArray(res.source)
      ? res.source as Record<string, string>
      : undefined;
    return { id, filePath, parameterValue, ...(source ? { source } : {}) };
  }

  return { id: "", filePath: "" };
}
