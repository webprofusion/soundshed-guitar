/**
 * Create blend on a group of library models: the button beside the group's tabs while its Models
 * tab is open, on the Models & IRs page and in the picker, and opening the blend editor on the models.
 */

import { BLEND_EDITOR_OPEN_EVENT, findBlendForToneGroup, type BlendEditorOpenDetail, type BlendSourceNode } from "../blendUtils.js";
import { EffectGuids } from "../effectGuids.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { htmlTag } from "../htmlBuild.js";
import { trHtml } from "../i18n.js";
import { getSignalPathPreset, uiState } from "../state.js";
import type { BlendDefinition } from "../types.js";

/** What a blend of a group is made from. */
export interface PackBlend {
  packKey: string;
  title: string;
  modelIds: string[];
}

/** Whether a blend can be made of these models: two or more, with Blend Tools on. */
export function canBlendModels(modelIds: string[]): boolean {
  return modelIds.length >= 2 && isFeatureEnabled(Features.BlendTools);
}

export function renderPackBlendButton(blend: PackBlend | undefined): string {
  if (!blend || !canBlendModels(blend.modelIds)) return "";
  return htmlTag("button", {
    class: "resource-browser-pack-blend-btn",
    type: "button",
    "data-blend-pack": blend.packKey,
    "data-blend-title": blend.title,
    "data-blend-models": JSON.stringify(blend.modelIds),
  }, trHtml("library.createBlend2"));
}

/** The group whose Create blend was pressed, or null for a press on anything else. */
export function pressedPackBlend(target: Element): PackBlend | null {
  const button = target.closest<HTMLElement>(".resource-browser-pack-blend-btn");
  if (!button) return null;
  return {
    packKey: button.dataset.blendPack ?? "",
    title: button.dataset.blendTitle ?? "",
    modelIds: JSON.parse(button.dataset.blendModels ?? "[]") as string[],
  };
}

/** The node a picker was opened from, for the editor to offer the blend in its place. */
export function blendSourceNode(nodeId: string | undefined): BlendSourceNode | undefined {
  const preset = getSignalPathPreset();
  const node = nodeId ? preset?.graph?.nodes.find((candidate) => candidate.id === nodeId) : undefined;
  return preset && node && node.type !== EffectGuids.kAmpNamBlend ? { presetId: preset.id, nodeId: node.id } : undefined;
}

export function openBlendForResources(title: string, packKey: string, modelIds: string[], sourceNode?: BlendSourceNode): void {
  if (modelIds.length < 2) return;
  const existing = packKey ? findBlendForToneGroup(uiState.blendLibrary ?? [], packKey, modelIds) : undefined;
  const blend: BlendDefinition = existing ?? {
    id: typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(16).slice(2)}`,
    name: title,
    category: "amp",
    models: modelIds,
    modelMappings: [],
    blendMode: "interpolate",
  };
  document.dispatchEvent(new CustomEvent<BlendEditorOpenDetail>(BLEND_EDITOR_OPEN_EVENT, { detail: { blend, sourceNode } }));
}
