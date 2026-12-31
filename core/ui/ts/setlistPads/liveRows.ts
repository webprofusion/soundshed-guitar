/**
 * The two rows under the setlist's pads: a stomp pad for each effect in the chain playing, and a
 * scene pad for each scene of a preset that has several. The setlist picks the preset, the stomps
 * switch its effects and the scenes pick its version.
 */

import { EffectGuids } from "../effectGuids.js";
import { CATEGORIES } from "../generated/effectPresentation.js";
import { SHARED_STOMP_GROUPS } from "../generated/uiShared.js";
import { isNodeBypassed } from "../graphNodes.js";
import { getFxCategoryIcon } from "../iconAssets.js";
import { tr, trHtml } from "../i18n.js";
import { isToggleableSignalPathNode, toggleSignalPathNodeBypass } from "../signalPath/bypass.js";
import { chainOrder } from "../signalPath/graph.js";
import { getEditableSignalPathPreset } from "../signalPath/mixer.js";
import { getNodeDisplayName } from "../signalPath/nodeLabels.js";
import { getNodeCategory } from "../signalPath/nodeTypes.js";
import { sceneBadgeActions } from "../signalPath/sceneActions.js";
import { EffectTypeRegistry } from "../presetV2.js";
import { getSignalPathPreset, uiState } from "../state.js";
import type { GraphNode } from "../types.js";
import { escapeHtml } from "../utils.js";

export interface StompPad {
  nodeId: string;
  /** The kind of effect, which gives its color and icon: "delay". */
  type: string;
  on: boolean;
}

interface StompNode {
  id: string;
  category: string;
  enabled: boolean;
}

/** A stomp for each of `nodes` that is of a kind with stomps, in their order. */
export function stompPads(nodes: readonly StompNode[]): StompPad[] {
  return nodes.flatMap((node) => {
    const group = SHARED_STOMP_GROUPS.find(({ categories }) => categories.includes(node.category.trim().toLowerCase()));
    return group ? [{ nodeId: node.id, type: group.id, on: node.enabled }] : [];
  });
}

/** The chain's effects, in the order the signal reaches them. */
function chainNodes(): GraphNode[] {
  const graph = getSignalPathPreset()?.graph;
  return graph ? chainOrder(graph).filter((node) => isToggleableSignalPathNode(node)) : [];
}

/** A Neural FX effect holds a pedal's capture, though its type is filed with the amps. */
function stompCategory(node: GraphNode): string {
  return EffectTypeRegistry.resolve(node.type) === EffectGuids.kFxNam ? "fx" : getNodeCategory(node);
}

/** Switches a stomp's effect, as its power button in the chain does. */
export function pressStomp(nodeId: string): void {
  const source = getSignalPathPreset();
  if (!source) {
    return;
  }
  // Makes sure the engine is editing the preset on screen (a focused mixer slot).
  const preset = getEditableSignalPathPreset(source);
  const node = preset.graph?.nodes.find((candidate) => candidate.id === nodeId);
  if (node) {
    toggleSignalPathNodeBypass(node, preset);
  }
}

export function pressScene(sceneId: string): void {
  const preset = getSignalPathPreset();
  if (preset) {
    sceneBadgeActions(preset).select(sceneId);
  }
}

/** A row with nothing in it keeps its height, so the pads stay where they are from one preset to the next. */
const EMPTY_ROW = `<div class="performance-live-row" aria-hidden="true"></div>`;

/** How many go across where there is only room for `count` in two rows (performance-rows.css). */
function twoRowColumns(count: number): string {
  return ` style="--two-row-columns: ${Math.max(4, Math.ceil(count / 2))}"`;
}

function renderStomps(): string {
  const nodes = chainNodes();
  const stomps = stompPads(nodes.map((node) => ({ id: node.id, category: stompCategory(node), enabled: !isNodeBypassed(node) })));
  if (!stomps.length) {
    return EMPTY_ROW;
  }
  const pads = stomps.map((stomp) => {
    const name = getNodeDisplayName(nodes.find((node) => node.id === stomp.nodeId)!);
    return `
      <button
        class="performance-stomp${stomp.on ? " is-on" : ""}"
        type="button"
        data-performance-action="stomp"
        data-node-id="${escapeHtml(stomp.nodeId)}"
        style="--category-color: ${escapeHtml(CATEGORIES[stomp.type].color)}"
        aria-pressed="${stomp.on}"
        title="${escapeHtml(`${name}: ${stomp.on ? tr("common.on2") : tr("common.off")}`)}"
      >
        <span class="performance-stomp-face">
          <span class="performance-footswitch" aria-hidden="true"></span>
          <span class="performance-stomp-label">
            ${getFxCategoryIcon(stomp.type)}
            <span class="performance-live-name">${escapeHtml(name)}</span>
          </span>
        </span>
      </button>`;
  }).join("");
  return `<div class="performance-live-row"${twoRowColumns(stomps.length)} role="group" aria-label="${trHtml("setlist.stompPads")}">${pads}</div>`;
}

function renderScenes(): string {
  const scenes = getSignalPathPreset()?.scenes ?? [];
  // A preset with one scene has nothing to switch between.
  if (scenes.length < 2) {
    return EMPTY_ROW;
  }
  const pads = scenes.map((scene, index) => {
    const active = scene.id === uiState.activePresetSceneId;
    const kicker = tr("common.scene", { index: index + 1 });
    const title = scene.title?.trim() || kicker;
    return `
      <button
        class="performance-scene${active ? " is-active" : ""}"
        type="button"
        data-performance-action="scene"
        data-scene-id="${escapeHtml(scene.id)}"
        aria-pressed="${active}"
        title="${escapeHtml(title)}"
      >
        ${title === kicker ? "" : `<span class="performance-scene-number" aria-hidden="true">${index + 1}</span>`}
        <span class="performance-live-name">${escapeHtml(title)}</span>
      </button>`;
  }).join("");
  return `<div class="performance-live-row performance-scene-strip"${twoRowColumns(scenes.length)} role="group" aria-label="${trHtml("setlist.scenePads")}">${pads}</div>`;
}

export function renderLiveRows(): string {
  return renderStomps() + renderScenes();
}
