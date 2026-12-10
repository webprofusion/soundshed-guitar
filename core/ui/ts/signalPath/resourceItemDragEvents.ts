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

export function dispatchResourceItemQuickLoad(payload: ResourceItemDragPayload): void {
  document.dispatchEvent(new CustomEvent<ResourceItemDragPayload>(RESOURCE_ITEM_QUICK_LOAD_EVENT, { detail: payload }));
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
