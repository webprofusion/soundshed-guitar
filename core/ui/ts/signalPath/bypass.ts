import type {
  GraphNode,
  Preset,
} from "../types.js";
import { EffectGuids } from "../effectGuids.js";
import { isNodeBypassed } from "../graphNodes.js";
import {
  getSelectedNodeId,
  nodeParamsPanelElement,
  signalPathNodesElement,
} from "./state.js";
import { sendSignalPathNodeBypassUpdate } from "./commands.js";
import { requestSignalPathRender } from "./render.js";
import { tr } from "../i18n.js";
export function applySignalPathNodeBypassState(node: GraphNode, preset: Preset, bypassed: boolean): void {
  sendSignalPathNodeBypassUpdate(node.id, preset.id, bypassed);
  (node as unknown as { bypassed?: boolean }).bypassed = bypassed;
  (node as unknown as { enabled?: boolean }).enabled = !bypassed;
  requestSignalPathRender();
  if (getSelectedNodeId() === node.id && nodeParamsPanelElement?.classList.contains("visible")) {
    updateSelectedNodeBypassControl(bypassed);
  }
  if (getSelectedNodeId() === node.id) {
    queueMicrotask(() => {
      // Pressed on the Performance page: the stomp keeps the focus.
      if (document.activeElement?.closest(".performance-stomp")) {
        return;
      }
      const selectedNode = signalPathNodesElement?.querySelector<HTMLElement>(`.signal-node[data-node-id="${CSS.escape(node.id)}"]`);
      selectedNode?.focus({ preventScroll: true });
    });
  }

  function updateSelectedNodeBypassControl(bypassed: boolean): void {
    const toggle = nodeParamsPanelElement?.querySelector<HTMLButtonElement>(".node-bypass-btn");
    const shell = nodeParamsPanelElement?.querySelector<HTMLElement>(".default-effect-shell");
    const label = toggle?.querySelector<HTMLElement>(".default-effect-shell-toggle-label");
    if (!toggle || !shell || !label) {
      return;
    }

    toggle.classList.toggle("bypassed", bypassed);
    toggle.setAttribute("aria-checked", String(!bypassed));
    toggle.title = bypassed ? tr("effects.enableEffect") : tr("effects.bypassEffect");
    toggle.setAttribute("aria-label", toggle.title);
    label.textContent = bypassed ? tr("common.off") : tr("common.on2");
    shell.classList.toggle("is-bypassed", bypassed);
  }
}

export function toggleSignalPathNodeBypass(node: GraphNode, preset: Preset): void {
  applySignalPathNodeBypassState(node, preset, !isNodeBypassed(node));
}

/** The two ends of the chain. The engine always runs them, whatever their bypass says. */
export function isBoundarySignalPathNode(node: GraphNode): boolean {
  return node.id === "__input__" || node.id === "__output__" || node.type === "input" || node.type === "output";
}

/** Nodes that carry the signal: they cannot be bypassed, replaced or dropped on. */
export function isProtectedSignalPathNode(node: GraphNode): boolean {
  return node.type === EffectGuids.kSplitter || node.type === EffectGuids.kMixer || isBoundarySignalPathNode(node);
}

export function isToggleableSignalPathNode(node: GraphNode | null | undefined): node is GraphNode {
  if (!node) {
    return false;
  }

  return !isProtectedSignalPathNode(node);
}
