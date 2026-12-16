import { uiState } from "../state.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import type {
  GraphNode,
  Preset,
} from "../types.js";
import { escapeHtml } from "../utils.js";
import { showNotification } from "../notifications.js";
import { getNodeEffectInfo } from "../presetV2.js";
import { renderIcon } from "../iconAssets.js";
import { copyOfLayout, findLayoutById, selectStandardControls } from "../layoutPreferences.js";
import type { EffectLayout } from "../layoutTypes.js";
import { closeLayoutPicker, hasSelectableLayouts, openLayoutPicker } from "../layoutPicker.js";
import { layoutDesigner } from "../layoutDesigner.js";
import {
  BLEND_PARAM_SPECS,
  getBlendState,
} from "../signalPathBlend.js";
import {
  nodeParamsPanelElement,
} from "./state.js";
import { buildNodeLayoutMatchText, getNodeDisplayName } from "./nodeLabels.js";
import { requestNodeParamsRefresh, requestSignalPathRender } from "./render.js";
import { tr, trHtml } from "../i18n.js";
/**
 * Header control for choosing how this effect is presented, as a split toggle: the
 * left half selects the standard auto-generated controls in one click, the right half
 * opens the layout picker for the custom layouts available for it. Whichever is
 * showing is lit. The picker is also the only route into the layout designer, so the
 * control stays available while the layout feature is on even before the effect has
 * any layouts of its own.
 */
export function renderLayoutSwitchButtonHtml(node: GraphNode, blendId: string, usingCustomLayout: boolean): string {
  const canDesign = isFeatureEnabled(Features.EffectLayouts);
  if (!canDesign && !hasSelectableLayouts(node.type, blendId || undefined)) {
    return "";
  }
  const label = tr("layouts.effectLayout", { usingCustomLayout: usingCustomLayout ? tr("layouts.customLayoutLower") : tr("layouts.standardControlsLower") });
  const standardTitle = usingCustomLayout ? trHtml("layouts.showTheStandardControls") : trHtml("layouts.showingTheStandardControls");
  return `
    <div class="node-layout-split" role="group" aria-label="${escapeHtml(label)}">
      <button
        class="effect-visualization-toolbar-btn node-layout-split-btn node-layout-standard-btn${usingCustomLayout ? "" : " is-active"}"
        type="button"
        aria-pressed="${usingCustomLayout ? "false" : "true"}"
        title="${standardTitle}"
        aria-label="${trHtml("common.standardControls")}"
      >
        ${renderIcon("sliders", "effect-visualization-toolbar-icon")}
      </button>
      <button
        class="effect-visualization-toolbar-btn node-layout-split-btn node-layout-switch-btn${usingCustomLayout ? " is-active" : ""}"
        data-node-id="${escapeHtml(node.id)}"
        data-effect-type="${escapeHtml(node.type)}"
        data-blend-id="${escapeHtml(blendId)}"
        type="button"
        aria-haspopup="dialog"
        aria-expanded="false"
        title="${trHtml("layouts.chooseLayout", { label: escapeHtml(label) })}"
        aria-label="${trHtml("layouts.chooseEffectLayout", { label: escapeHtml(label) })}"
      >
        ${renderIcon("ui-layout", "effect-visualization-toolbar-icon layout-switch-icon")}
        ${renderIcon("ui-caret", "node-layout-split-caret")}
      </button>
    </div>
  `;
}

export function bindLayoutSwitchButton(node: GraphNode, preset: Preset): void {
  const standardButton = nodeParamsPanelElement?.querySelector<HTMLButtonElement>(".node-layout-standard-btn");
  standardButton?.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    closeLayoutPicker();
    const blendId = getBlendState(node)?.blend?.id || "";
    const changed = selectStandardControls({
      effectType: node.type,
      blendId: blendId || undefined,
      matchText: buildNodeLayoutMatchText(node),
      presetId: uiState.activePresetId,
    });
    if (changed) {
      requestNodeParamsRefresh();
      requestSignalPathRender();
    }
  });

  const button = nodeParamsPanelElement?.querySelector<HTMLButtonElement>(".node-layout-switch-btn");
  if (!button) {
    return;
  }
  button.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    const effectType = button.dataset.effectType || node.type;
    const blendId = button.dataset.blendId || "";
    openLayoutPicker(button, {
      effectType,
      blendId: blendId || undefined,
      nodeLabel: getNodeDisplayName(node),
      matchText: buildNodeLayoutMatchText(node),
      presetId: uiState.activePresetId,
      presetName: preset.name || "",
      onApplied: () => {
        requestNodeParamsRefresh();
        requestSignalPathRender();
      },
      onDesignLayout: isFeatureEnabled(Features.EffectLayouts)
        ? (layoutId, asCopy) => openLayoutDesignerForNode(node, effectType, blendId, layoutId, asCopy)
        : undefined,
    });
  });
}

/**
 * Opens the layout designer for a node, from the layout picker.
 * `layoutId` is null to start a fresh auto-generated layout (so an effect type can
 * hold several), or an existing layout id to edit that one, or with `asCopy` to start a
 * new layout from a copy of it.
 */
export function openLayoutDesignerForNode(
  node: GraphNode,
  effectType: string,
  blendId: string,
  layoutId: string | null,
  asCopy = false,
): void {
  let existingLayout: EffectLayout | null = null;
  if (layoutId) {
    existingLayout = findLayoutById(layoutId, effectType, blendId || undefined);
    if (!existingLayout) {
      showNotification(tr("layouts.thatLayoutIsNoLonger"));
      return;
    }
    if (asCopy) {
      existingLayout = copyOfLayout(existingLayout, effectType, blendId || undefined);
    }
  }

  // Resolve blend params so the designer shows all available controls
  let blendName = "";
  let blendParamDefs: Array<{ key: string; name: string; default: number; min: number; max: number; unit: string; step?: number }> | undefined;
  if (blendId) {
    const blendState = getBlendState(node);
    if (blendState) {
      blendName = blendState.blend?.name || blendId;
      // Include ALL blend param specs so every possible knob is available in the designer
      const allBlendParams = BLEND_PARAM_SPECS.map((spec) => ({
        key: spec.id,
        name: spec.label,
        default: 0,
        min: spec.min,
        max: spec.max,
        unit: "amount",
        step: 0.1,
      }));
      const typeInfo = getNodeEffectInfo(node);
      const baseParams = (typeInfo?.parameters || []).filter((p) => p.key !== "blend");
      blendParamDefs = [...allBlendParams, ...baseParams];
    }
  }

  layoutDesigner.open(effectType, existingLayout ?? undefined, {
    blendId: blendId || undefined,
    blendName: blendName || undefined,
    blendParamDefs,
  });
}
