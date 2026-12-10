/**
 * Lightweight event & payload definitions for dragging an individual NAM model or IR
 * (from Resource Library, Local Folders, or Tone 3000) onto a signal chain node.
 *
 * Kept free of runtime imports so browser tabs and modals can dispatch drags
 * without introducing circular dependencies with signalPath or tone3000Shared.
 */

import type { Tone3000Model, Tone3000Tone } from "../tone3000ApiTypes.js";

export const RESOURCE_ITEM_DRAG_START_EVENT = "resource-item-pointer-drag-start";
export const RESOURCE_ITEM_QUICK_LOAD_EVENT = "resource-item-quick-load";

export type DragResourceType = "nam" | "ir";

export interface LibraryResourceDragPayload {
  kind: "library";
  resourceType: DragResourceType;
  resourceId: string;
  name: string;
}

export interface FolderResourceDragPayload {
  kind: "folder";
  resourceType: DragResourceType;
  filePath: string;
  name: string;
  libraryResourceId?: string;
  category?: string;
  tags?: string[];
  metadata?: Record<string, unknown>;
}

export interface Tone3000ModelDragPayload {
  kind: "tone3000-model";
  resourceType: DragResourceType;
  tone: Tone3000Tone;
  model: Tone3000Model;
  name: string;
  libraryResourceId?: string;
}

export interface Tone3000ToneDragPayload {
  kind: "tone3000-tone";
  resourceType: DragResourceType;
  tone: Tone3000Tone;
  name: string;
}

export type ResourceItemDragPayload =
  | LibraryResourceDragPayload
  | FolderResourceDragPayload
  | Tone3000ModelDragPayload
  | Tone3000ToneDragPayload;

export interface ResourceItemDragStartDetail {
  source: HTMLElement;
  pointerEvent: PointerEvent;
  payload: ResourceItemDragPayload;
}

export function dispatchResourceItemDragStart(detail: ResourceItemDragStartDetail): void {
  document.dispatchEvent(new CustomEvent<ResourceItemDragStartDetail>(RESOURCE_ITEM_DRAG_START_EVENT, { detail }));
}

/**
 * The list a row was played from, so the audition bar can step to its neighbours.
 * `step` answers with the row `direction` places on, of the same kind, or null at an end.
 */
export interface ResourceStepSource {
  step(current: ResourceItemDragPayload, direction: 1 | -1): ResourceItemDragPayload | null;
  position?(current: ResourceItemDragPayload): { index: number; total: number } | null;
}

export interface ResourceItemQuickLoadDetail {
  payload: ResourceItemDragPayload;
  steps?: ResourceStepSource;
}

export function dispatchResourceItemQuickLoad(payload: ResourceItemDragPayload, steps?: ResourceStepSource): void {
  document.dispatchEvent(
    new CustomEvent<ResourceItemQuickLoadDetail>(RESOURCE_ITEM_QUICK_LOAD_EVENT, { detail: { payload, steps } }),
  );
}

export function inferTone3000ResourceType(tone: Tone3000Tone): DragResourceType {
  const format = (tone.platform ?? tone.format ?? "").toLowerCase();
  if (format === "ir") {
    return "ir";
  }
  const gear = (tone.gear ?? "").toLowerCase();
  if (gear === "ir" || gear === "cab" || gear === "space") {
    return "ir";
  }
  return "nam";
}
