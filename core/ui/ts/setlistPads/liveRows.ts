/**
 * The two rows under the setlist's pads: a stomp pad for each effect type in the chain playing,
 * and a scene pad for each scene of a preset that has several. The setlist picks the preset,
 * the stomps switch its effects and the scenes pick its version.
 */

import { switchStomp } from "../bridge.js";
import { EffectGuids } from "../effectGuids.js";
import { CATEGORIES } from "../generated/effectPresentation.js";
import { SHARED_STOMP_GROUPS } from "../generated/uiShared.js";
import { isNodeBypassed } from "../graphNodes.js";
import { getFxCategoryIcon } from "../iconAssets.js";
import { tr, trHtml, trText } from "../i18n.js";
import { isToggleableSignalPathNode } from "../signalPath/bypass.js";
import { chainOrder } from "../signalPath/graph.js";
import { getEditableSignalPathPreset } from "../signalPath/mixer.js";
import { getNodeDisplayName } from "../signalPath/nodeLabels.js";
import { getNodeCategory } from "../signalPath/nodeTypes.js";
import { sceneBadgeActions } from "../signalPath/sceneActions.js";
import { markNodeParamsPanelStale } from "../signalPath/paramsPanel/panel.js";
import { EffectTypeRegistry } from "../presetV2.js";
import { getSignalPathPreset, setPresetDirty, uiState } from "../state.js";
import type { GraphNode } from "../types.js";
import { escapeHtml } from "../utils.js";

export interface StompPad {
  /** The effect type it switches: "delay". */
  id: string;
  name: string;
  /** Whether any of its effects plays. */
  on: boolean;
  nodeIds: string[];
}

interface StompNode {
  id: string;
  category: string;
  enabled: boolean;
}

/** A stomp for each effect type among `nodes`, where the type first comes. */
export function stompPads(nodes: readonly StompNode[]): StompPad[] {
  const stomps = new Map<string, StompPad>();
  for (const node of nodes) {
    const group = SHARED_STOMP_GROUPS.find(({ categories }) => categories.includes(node.category.trim().toLowerCase()));
    if (!group) continue;
    const stomp = stomps.get(group.id) ?? { id: group.id, name: trText(group.name), on: false, nodeIds: [] };
    stomp.on ||= node.enabled;
    stomp.nodeIds.push(node.id);
    stomps.set(group.id, stomp);
  }
  return [...stomps.values()];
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

function activeStomps(nodes: readonly GraphNode[]): StompPad[] {
  return stompPads(nodes.map((node) => ({ id: node.id, category: stompCategory(node), enabled: !isNodeBypassed(node) })));
}

/** Switches a stomp's effects. The engine remembers which of them played, and answers with the chain. */
export function pressStomp(id: string): void {
  const preset = getSignalPathPreset();
  const stomp = activeStomps(chainNodes()).find((candidate) => candidate.id === id);
  if (!preset || !stomp) {
    return;
  }
  // Makes sure the engine is editing the preset on screen (a focused mixer slot).
  getEditableSignalPathPreset(preset);
  switchStomp(preset.id, stomp.id, stomp.nodeIds, !stomp.on);
  markNodeParamsPanelStale();
  setPresetDirty(true);
}

export function pressScene(sceneId: string): void {
  const preset = getSignalPathPreset();
  if (preset) {
    sceneBadgeActions(preset).select(sceneId);
  }
}

/** A row with nothing in it keeps its height, so the pads stay where they are from one preset to the next. */
const EMPTY_ROW = `<div class="performance-live-row" aria-hidden="true"></div>`;

function renderStomps(): string {
  const nodes = chainNodes();
  const stomps = activeStomps(nodes);
  if (!stomps.length) {
    return EMPTY_ROW;
  }
  const pads = stomps.map((stomp) => {
    const effects = nodes.filter((node) => stomp.nodeIds.includes(node.id)).map((node) => getNodeDisplayName(node)).join(", ");
    return `
      <button
        class="performance-stomp${stomp.on ? " is-on" : ""}"
        type="button"
        data-performance-action="stomp"
        data-stomp="${escapeHtml(stomp.id)}"
        style="--category-color: ${escapeHtml(CATEGORIES[stomp.id].color)}"
        aria-pressed="${stomp.on}"
        title="${escapeHtml(`${effects}: ${stomp.on ? tr("common.on2") : tr("common.off")}`)}"
      >
        <span class="performance-stomp-face">
          <span class="performance-footswitch" aria-hidden="true"></span>
          <span class="performance-stomp-label">
            ${getFxCategoryIcon(stomp.id)}
            <span class="performance-live-name">${escapeHtml(stomp.name)}</span>
          </span>
        </span>
      </button>`;
  }).join("");
  return `<div class="performance-live-row" role="group" aria-label="${trHtml("setlist.stompPads")}">${pads}</div>`;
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
  return `<div class="performance-live-row performance-scene-strip" role="group" aria-label="${trHtml("setlist.scenePads")}">${pads}</div>`;
}

export function renderLiveRows(): string {
  return renderStomps() + renderScenes();
}
