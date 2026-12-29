/**
 * The designer's preview: the layout's controls as the effect panel draws them, working the effect
 * in the active chain. What is turned or chosen here is sent to the engine and kept on the node, as it is in
 * the panel; the design itself is not touched. With the effect not in the chain they only show.
 */

import { renderCustomLayoutPreviewLayers } from "../layoutRenderer.js";
import type { EffectLayout } from "../layoutTypes.js";
import { isNodeBypassed } from "../graphNodes.js";
import { EffectTypeRegistry } from "../presetV2.js";
import type { ParameterDef } from "../presetV2.js";
import { getBlendState } from "../signalPathBlend.js";
import { toggleSignalPathNodeBypass } from "../signalPath/bypass.js";
import { nodeParamDefs } from "../signalPath/paramsPanel/nodeParamDefs.js";
import { buildNodeResourceSelector } from "../signalPath/paramsPanel/resourceSelector.js";
import { bindNodeParamControls, bindParamTabs } from "../signalPath/paramsPanel/paramControls.js";
import { requestNodeParamsRefresh, requestSignalPathRender } from "../signalPath/render.js";
import { bindResourceControls } from "../signalPath/resourceControls.js";
import { getSignalPathPreset } from "../state.js";
import type { GraphNode, Preset } from "../types.js";
import { bindPreviewKnobs, designerPreviewNode, designerResourceDefs, renderDefaultControlsPreview } from "./controlPreview.js";
import type { LayoutResourceCandidate } from "./types.js";

/** The effect in the active chain that the preview plays. */
export interface LiveEffect {
  node: GraphNode;
  preset: Preset;
  isBypassed(): boolean;
}

/** The node the designer was opened from, or else the first in the chain this layout is for. */
export function findLiveEffect(effectType: string, blendId: string, nodeId?: string | null): LiveEffect | null {
  const preset = getSignalPathPreset();
  const nodes = preset?.graph?.nodes ?? [];
  const matches = (node: GraphNode) => EffectTypeRegistry.resolve(node.type) === EffectTypeRegistry.resolve(effectType)
    && (!blendId || getBlendState(node)?.blend?.id === blendId);
  const node = nodes.find((candidate) => candidate.id === nodeId && matches(candidate)) ?? nodes.find(matches);
  return preset && node ? { node, preset, isBypassed: () => isNodeBypassed(node) } : null;
}

export interface LivePreviewContext {
  effectType: string;
  paramDefs: ParameterDef[];
  resources: LayoutResourceCandidate[];
}

/** Draws the layout's controls and text into `layer`, bound to the live effect when there is one. */
export function renderLivePreview(layer: HTMLElement, layout: EffectLayout, context: LivePreviewContext, live: LiveEffect | null): void {
  const node = live?.node ?? designerPreviewNode(context.effectType, context.paramDefs);
  const paramDefs = live ? nodeParamDefs(live.node).paramDefs : context.paramDefs;
  // With the standard controls in use the placed ones are kept in the layout, but not shown.
  const drawn = layout.useDefaultControls ? { ...layout, controls: [] } : layout;
  if (layout.useDefaultControls) {
    renderDefaultControlsPreview(layer, layout, paramDefs, live ? { nodeId: live.node.id, values: live.node.params ?? {} } : undefined);
  }
  const resources = live
    ? buildNodeResourceSelector(live.node, live.preset, EffectTypeRegistry.get(live.node.type), getBlendState(live.node)).layoutControls
    : designerResourceDefs(context.resources);
  layer.insertAdjacentHTML("beforeend", renderCustomLayoutPreviewLayers(node, drawn, paramDefs, resources));
  layer.classList.toggle("is-inert", !live);
  if (!live) {
    bindPreviewKnobs(layer);
    return;
  }
  bindParamTabs(layer);
  bindNodeParamControls(live.node, layer);
  bindResourceControls(live.node, live.preset, layer);
}

/** What the live effect's selectors show, to tell when they have to be drawn again. */
export function liveResourcesKey(live: LiveEffect | null): string {
  return live ? JSON.stringify([live.node.id, live.node.resources ?? null]) : "";
}

/** What a rectangle with Toggle Bypass does when pressed in preview. */
export function toggleLiveBypass(live: LiveEffect): void {
  toggleSignalPathNodeBypass(live.node, live.preset);
}

/** Has the chain and the effect panel show what was played in the preview. */
export function showPlayedValues(): void {
  requestSignalPathRender();
  requestNodeParamsRefresh();
}
