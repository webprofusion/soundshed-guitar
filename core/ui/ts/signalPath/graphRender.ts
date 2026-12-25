/**
 * Pure HTML rendering of a SignalGraph (linear chains, parallel splits/joins,
 * nested splits, node tiles with thumbnails and badges).
 *
 * Shared between the live signal path bar (interactive) and read-only previews
 * such as the Preset Details modal, so both show the exact same chain styling.
 */

import { EffectGuids } from "../effectGuids.js";
import { isNodeBypassed } from "../graphNodes.js";
import { renderIcon } from "../iconAssets.js";
import { resolveLayoutForNode } from "../layoutPreferences.js";
import { getNodeEffectInfo } from "../presetV2.js";
import type { GraphNode, SignalGraph } from "../types.js";
import { escapeHtml, safeImageDataUrl } from "../utils.js";
import { isBoundarySignalPathNode, isToggleableSignalPathNode } from "./bypass.js";
import { renderBoundaryNode, renderConnectorWrapper, renderSignalChainRow } from "./chainRow.js";
import { type EdgeRef, buildGraphMaps, pickPrimaryOutgoingEdge, sortEdgesByPort } from "./graph.js";
import {
  buildMissingResourceTooltip,
  buildNodeLayoutMatchText,
  getMissingResourceEntries,
  getNodeArchitectureBadge,
  getNodeDisplayName,
  getNodeResourceDisplayName,
  getNodeUserTitle,
} from "./nodeLabels.js";
import { getNodeResourceAtIndex } from "./nodeResources.js";
import { nodeThumbnailImage } from "./nodeThumbnails.js";
import { getCategoryClass, getNodeCategory, getNodeIcon } from "./nodeTypes.js";
import { collapseSplitTitle } from "./paramsPanel.js";
import { getEffectVisualizationEquipmentImage } from "./visualization.js";
import { tr, trHtml } from "../i18n.js";

export type SignalGraphRenderOptions = {
  /** Interactive bar includes +, delete, bypass controls and focusable tiles. Defaults to true. */
  interactive?: boolean;
  /** Currently selected node id (only highlighted when interactive). */
  selectedNodeId?: string | null;
  /** Preset id used when resolving per-preset layout preferences for thumbnails. */
  presetId?: string | null;
  /** Whether to show missing-resource warning badges on nodes. Defaults to true. */
  showMissingBadges?: boolean;
  /**
   * Optional fallback name resolver for resources not in the local library
   * (e.g. bundled resources inside a community preset archive).
   */
  resolveResourceName?: (resourceType: string | undefined, resourceId: string) => string | undefined;
  /** Optional fallback name resolver for blends not in the local library. */
  resolveBlendName?: (blendId: string) => string | undefined;
};

type RenderNodeElementOptions = {
  /** When set on a mixer join node, delete collapses the parallel split; collapseTitle is its tooltip. */
  collapseSplitterId?: string;
  collapseTitle?: string;
};

// Deep enough for any split a person builds; it only stops a malformed graph recursing forever
// (SplitBranchSupport's kMaxNestedSplits).
const MAX_NESTED_SPLITS = 16;

function resolveNodeFirstResourceName(
  node: GraphNode,
  resourceType: string | undefined,
  options: SignalGraphRenderOptions,
): string {
  const fromLocal = getNodeResourceDisplayName(node, 0);
  const resource = getNodeResourceAtIndex(node, 0);
  if (options.resolveResourceName && resource.id) {
    // Prefer archive/external metadata name when the local lookup fell back to the raw id.
    if (!fromLocal || fromLocal === resource.id) {
      const resolved = options.resolveResourceName(resourceType, resource.id)?.trim();
      if (resolved) {
        return resolved;
      }
    }
  }
  return fromLocal;
}

/**
 * Renders a single effect node tile.
 */
function renderNodeElement(
  node: GraphNode,
  renderOptions: SignalGraphRenderOptions,
  nodeOptions?: RenderNodeElementOptions,
): string {
  const interactive = renderOptions.interactive !== false;
  const showMissingBadges = renderOptions.showMissingBadges !== false;

  const icon = getNodeIcon(node.type);
  const categoryClass = getCategoryClass(getNodeCategory(node));
  const nodeBypassed = !isBoundarySignalPathNode(node) && isNodeBypassed(node);
  const bypassedClass = nodeBypassed ? "bypassed" : "";
  const selectedClass = interactive && renderOptions.selectedNodeId === node.id ? "selected" : "";
  const missingEntries = showMissingBadges ? getMissingResourceEntries(node) : [];
  const missingClass = missingEntries.length ? "missing-resource" : "";
  const collapseSplitterId = nodeOptions?.collapseSplitterId;
  const canCollapseParallel = interactive
    && node.type === EffectGuids.kMixer
    && typeof collapseSplitterId === "string"
    && collapseSplitterId.length > 0;
  // Splitter tiles stay non-deletable; parallel join mixers expose collapse via the normal delete control.
  const allowDelete = interactive
    && ((node.type !== EffectGuids.kSplitter && node.type !== EffectGuids.kMixer) || canCollapseParallel);

  const nodeTypeInfo = getNodeEffectInfo(node);
  const firstResourceTitle = nodeTypeInfo?.requiresResource
    ? resolveNodeFirstResourceName(node, nodeTypeInfo.resourceType, renderOptions)
    : "";
  const blendId = node.config?.blendId ?? "";
  const resolvedBlendName = blendId && renderOptions.resolveBlendName
    ? renderOptions.resolveBlendName(blendId)?.trim() ?? ""
    : "";
  const userTitle = getNodeUserTitle(node);
  const displayName = userTitle || firstResourceTitle || resolvedBlendName || getNodeDisplayName(node);
  const effectTypeName = firstResourceTitle
    ? (userTitle ? firstResourceTitle : (nodeTypeInfo?.displayName || ""))
    : (nodeTypeInfo?.displayName && nodeTypeInfo.displayName !== displayName
      ? nodeTypeInfo.displayName
      : "");
  const missingTooltip = buildMissingResourceTooltip(missingEntries);
  const architectureBadge = getNodeArchitectureBadge(node);
  const missingBadge = missingEntries.length
    ? `<div class="node-missing-badge" title="${escapeHtml(missingTooltip)}" aria-label="${trHtml("effects.missingResource")}">⚠</div>`
    : "";
  // Tooltip remains available when the compact viewport hides node text.
  const nodeTitle = [displayName, effectTypeName, architectureBadge]
    .filter((part) => Boolean(part && String(part).trim()))
    .join(" · ");
  const nodeTitleAttr = nodeTitle ? ` title="${escapeHtml(nodeTitle)}"` : "";
  const nodeAriaLabel = nodeTitle
    ? ` aria-label="${escapeHtml(nodeTitle)}${nodeBypassed ? " (bypassed)" : ""}"`
    : "";

  // Avatar over the node's top edge, the whole tile in compact: layout thumbnail, else the custom-effect one, else the visualization panel's artwork.
  // Honour the user's layout preference so the avatar matches what the params
  // panel will actually render for this node.
  const nodeLayout = resolveLayoutForNode({
    effectType: node.type,
    blendId: blendId || undefined,
    matchText: buildNodeLayoutMatchText(node),
    presetId: renderOptions.presetId ?? null,
  });
  // Layout and Custom Effect thumbnails are someone's own word, so inline images only; the
  // equipment pictures are the app's own assets.
  const thumbUrl = safeImageDataUrl(nodeLayout?.thumbnailDataUrl ?? nodeTypeInfo?.thumbnailDataUrl)
    || (getEffectVisualizationEquipmentImage(node) || null);
  const thumbAvatar = thumbUrl
    ? `<span class="node-layout-thumb-wrap" aria-hidden="true">${nodeThumbnailImage(thumbUrl)}</span>`
    : "";
  const thumbClass = thumbUrl ? " has-thumb" : "";
  const deleteButton = allowDelete
    ? (canCollapseParallel
      ? `<button class="signal-node-delete" type="button" title="${escapeHtml(nodeOptions?.collapseTitle ?? tr("effects.removeSplit"))}" aria-label="${trHtml("effects.collapseSplit")}" data-collapse-splitter-id="${escapeHtml(collapseSplitterId!)}" data-collapse-mixer-id="${escapeHtml(node.id)}">×</button>`
      : '<button class="signal-node-delete" type="button" title="' + trHtml("common.remove") + '" aria-label="' + trHtml("common.remove") + '">×</button>')
    : "";
  const bypassButton = interactive && isToggleableSignalPathNode(node)
    ? `<button class="signal-node-bypass${nodeBypassed ? " bypassed" : ""}" type="button" title="${nodeBypassed ? trHtml("effects.enableEffect") : trHtml("effects.bypassEffect")}" aria-label="${nodeBypassed ? trHtml("effects.enableEffect") : trHtml("effects.bypassEffect")}" aria-pressed="${String(nodeBypassed)}">${renderIcon("ui-out-speaker", "fx-effect-icon signal-node-bypass-icon")}</button>`
    : "";
  const tabIndexAttr = interactive ? ' tabindex="0"' : "";

  return `
    <div class="signal-node ${escapeHtml(categoryClass)} ${bypassedClass} ${selectedClass} ${missingClass}${thumbClass}" 
         data-node-id="${escapeHtml(node.id)}"${tabIndexAttr}${nodeTitleAttr}${nodeAriaLabel}>
      ${thumbAvatar}
      ${deleteButton}
      ${bypassButton}
      ${thumbUrl ? `<div class="node-icon"></div>` : `<div class="node-icon">${icon}</div>`}
      <div class="node-info">
        <div class="node-name">${escapeHtml(displayName)}</div>
        ${effectTypeName ? `<div class="node-type">${escapeHtml(effectTypeName)}</div>` : ""}
        ${architectureBadge ? `<div class="node-architecture-badge" aria-label="${trHtml("common.modelArchitecture")}">${escapeHtml(architectureBadge)}</div>` : ""}
      </div>
      <span class="node-clip-indicator clip-inactive" aria-hidden="true"></span>
      ${nodeBypassed ? '<div class="node-bypass-badge">' + trHtml("common.offCaps") + '</div>' : ""}
      ${missingBadge}
    </div>
  `;
}

/**
 * Renders an empty chain (Input -> Output) when a preset has no graph nodes.
 */
export function renderEmptySignalChainHtml(interactive = true): string {
  const addBtn = interactive
    ? `
        <button class="signal-add-btn" data-insert-after="__input__" title="${trHtml("common.addEffect")}">
          <span class="add-icon">+</span>
        </button>`
    : "";
  return renderSignalChainRow([`
      <div class="signal-connector-wrapper">
        <div class="signal-connector" data-edge-from="__input__" data-edge-to="__output__" data-edge-from-port="0" data-edge-to-port="0"></div>${addBtn}
      </div>${renderBoundaryNode("output")}`]);
}

/**
 * Renders a complete SignalGraph (with linear edges and parallel splits/joins)
 * into `.signal-graph-container > .signal-graph-row` HTML.
 */
export function renderSignalGraphHtml(
  graph: SignalGraph | null | undefined,
  options: SignalGraphRenderOptions = {},
): string {
  const interactive = options.interactive !== false;
  if (!graph?.nodes?.length) {
    return renderEmptySignalChainHtml(interactive);
  }

  const { nodeById, outgoing } = buildGraphMaps(graph);
  const getOutgoingEdges = (nodeId: string): EdgeRef[] => outgoing.get(nodeId) ?? [];
  const isSplitPoint = (nodeId: string): boolean => getOutgoingEdges(nodeId).length >= 2;

  // Finds the first downstream node where all branches converge.
  // This intentionally supports library presets that model split/join using ordinary nodes (e.g. gain nodes).
  const findJoinNodeId = (splitterId: string, outs: EdgeRef[]): string | null => {
    if (outs.length < 2) return null;

    const walkBranch = (startNodeId: string): string[] => {
      const path: string[] = [];
      let currentId = startNodeId;
      const localVisited = new Set<string>();
      let guard = 0;
      while (currentId && !localVisited.has(currentId) && guard++ < 500) {
        localVisited.add(currentId);
        if (currentId === "__output__") break;
        path.push(currentId);

        const edge = pickPrimaryOutgoingEdge(outgoing, currentId);
        if (!edge) break;
        currentId = edge.to;
      }
      return path;
    };

    const branchPaths = outs
      .map((e) => e.to)
      .filter((to) => to && to !== "__output__")
      .map(walkBranch);

    if (branchPaths.length < 2) return null;

    const candidateSet = new Set(branchPaths[0]);
    for (let i = 1; i < branchPaths.length; i++) {
      for (const id of Array.from(candidateSet)) {
        if (!branchPaths[i].includes(id)) {
          candidateSet.delete(id);
        }
      }
    }

    candidateSet.delete(splitterId);

    // Prefer the earliest common node along the first branch.
    for (const id of branchPaths[0]) {
      if (candidateSet.has(id)) {
        return id;
      }
    }

    return null;
  };

  const visited = new Set<string>();

  const renderParallelForSplitter = (splitterId: string, depth = 0): { html: string; mixerId: string | null } => {
    if (depth > MAX_NESTED_SPLITS) return { html: "", mixerId: null };
    const outs = getOutgoingEdges(splitterId);
    if (outs.length < 2) return { html: "", mixerId: null };

    const joinId = findJoinNodeId(splitterId, outs);
    if (!joinId) {
      // Unsupported/ambiguous topology - render as a linear edge fallback
      return { html: "", mixerId: null };
    }

    const joinNode = nodeById.get(joinId);
    const canCollapse = interactive
      && nodeById.get(splitterId)?.type === EffectGuids.kSplitter
      && joinNode?.type === EffectGuids.kMixer;

    const renderBranch = (firstEdge: EdgeRef): string => {
      let html = "";
      let edge: EdgeRef | null = firstEdge;
      let guard = 0;
      while (edge && guard++ < 200) {
        html += renderConnectorWrapper(edge, interactive);

        if (edge.to === joinId) {
          break;
        }

        const node = nodeById.get(edge.to);
        if (!node) {
          break;
        }

        html += renderNodeElement(node, options);
        let continueFrom = node.id;
        if (node.type === EffectGuids.kSplitter || isSplitPoint(node.id)) {
          // A split inside this branch draws its own branches and mixer, and the branch
          // carries on from that mixer.
          const nested = renderParallelForSplitter(node.id, depth + 1);
          if (!nested.html || !nested.mixerId || nested.mixerId === joinId) {
            break;
          }
          html += nested.html;
          continueFrom = nested.mixerId;
        }

        edge = pickPrimaryOutgoingEdge(outgoing, continueFrom);
      }
      return html;
    };

    const branchesHtml = sortEdgesByPort(outs)
      .map((edge) => {
        const branchHtml = renderBranch(edge);
        return `
          <div class="parallel-branch" data-branch-port="${edge.fromPort}">
            ${branchHtml}
          </div>
        `;
      })
      .join("");

    // Collapse/remove lives on the mixer node delete control (same as other effects),
    // not on the decorative join icon.
    const mixerNodeHtml = joinNode
      ? renderNodeElement(
          joinNode,
          options,
          canCollapse
            ? { collapseSplitterId: splitterId, collapseTitle: collapseSplitTitle(outs.filter((edge) => edge.to !== joinId).length) }
            : undefined,
        )
      : "";

    const html = `
      <div class="parallel-container" data-splitter-id="${escapeHtml(splitterId)}" data-mixer-id="${escapeHtml(joinId)}">
        <div class="parallel-split">
          <div class="split-icon" aria-hidden="true">
            ${renderIcon("parallel-split", "parallel-flow-icon")}
          </div>
        </div>
        <div class="parallel-branches">
          ${branchesHtml}
        </div>
        <div class="parallel-join">
          <div class="join-icon" aria-hidden="true">
            ${renderIcon("parallel-join", "parallel-flow-icon")}
          </div>
        </div>
      </div>
      ${mixerNodeHtml}
    `;

    return { html, mixerId: joinId };
  };

  // One segment per connector and what it leads into (see signalPath/chainRow.ts):
  // a wrapped chain breaks its lines only between segments.
  const renderMainChain = (): string[] => {
    const segments: string[] = [];
    const appendToSegment = (html: string): void => {
      if (segments.length) segments[segments.length - 1] += html;
      else segments.push(html);
    };
    let currentId = "__input__";
    let guard = 0;

    while (guard++ < 500) {
      if (currentId !== "__input__") {
        if (visited.has(currentId)) break;
        visited.add(currentId);

        const node = nodeById.get(currentId);
        if (node && (node.type === EffectGuids.kSplitter || isSplitPoint(currentId))) {
          const { html: parallelHtml, mixerId } = renderParallelForSplitter(currentId);
          if (parallelHtml && mixerId) {
            appendToSegment(parallelHtml);
            currentId = mixerId;
            continue;
          }
        }
      }

      const edge = pickPrimaryOutgoingEdge(outgoing, currentId);
      if (!edge) {
        break;
      }

      segments.push(renderConnectorWrapper(edge, interactive));

      if (edge.to === "__output__") {
        appendToSegment(renderBoundaryNode("output"));
        return segments;
      }

      const nextNode = nodeById.get(edge.to);
      if (!nextNode) {
        break;
      }
      appendToSegment(renderNodeElement(nextNode, options));
      currentId = nextNode.id;
    }

    // The walk never reached the output: it stands alone, as it always did.
    segments.push(renderBoundaryNode("output"));
    return segments;
  };

  return renderSignalChainRow(renderMainChain());
}
