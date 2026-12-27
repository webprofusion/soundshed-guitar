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
import {
  copyOfLayout,
  customLayoutEntryFor,
  findLayoutById,
  resolveLayoutForNode,
  selectCustomLayout,
  selectStandardControls,
  type LayoutResolutionContext,
} from "../layoutPreferences.js";
import type { EffectLayout } from "../layoutTypes.js";
import { closeLayoutPicker, hasSelectableLayouts, openLayoutPicker } from "../layoutPicker.js";
import { layoutDesigner } from "../layoutDesigner.js";
import { openPopupMenu, type PopupMenuItem } from "../popupMenu.js";
import {
  BLEND_PARAM_SPECS,
  getBlendState,
} from "../signalPathBlend.js";
import {
  nodeParamsPanelElement,
} from "./state.js";
import { buildNodeLayoutMatchText, getNodeDisplayName } from "./nodeLabels.js";
import { requestNodeParamsRefresh, requestSignalPathRender } from "./render.js";
import { tr } from "../i18n.js";
/**
 * Header button for choosing how this effect is presented. Its icon shows which is on screen,
 * the standard controls or a custom layout, and it opens a menu of the two and Choose…, the
 * layout picker. The picker is also the only route into the layout designer, so the button
 * stays available while the layout feature is on even before the effect has any layouts of
 * its own.
 */
export function renderLayoutSwitchButtonHtml(node: GraphNode, blendId: string, usingCustomLayout: boolean): string {
  const canDesign = isFeatureEnabled(Features.EffectLayouts);
  if (!canDesign && !hasSelectableLayouts(node.type, blendId || undefined)) {
    return "";
  }
  const label = tr("layouts.effectLayout", { usingCustomLayout: usingCustomLayout ? tr("layouts.customLayoutLower") : tr("layouts.standardControlsLower") });
  return `
    <button
      class="effect-visualization-toolbar-btn node-layout-switch-btn"
      data-node-id="${escapeHtml(node.id)}"
      type="button"
      aria-haspopup="menu"
      aria-expanded="false"
      title="${escapeHtml(label)}"
      aria-label="${escapeHtml(label)}"
    >
      ${renderIcon(usingCustomLayout ? "ui-layout" : "sliders", "effect-visualization-toolbar-icon layout-switch-icon")}
      ${renderIcon("ui-caret", "node-layout-switch-caret")}
    </button>
  `;
}

function layoutSwitchButton(): HTMLButtonElement | null {
  return nodeParamsPanelElement?.querySelector<HTMLButtonElement>(".node-layout-switch-btn") ?? null;
}

/** The menu's rows: the two presentations, the one on screen ticked, and the picker. */
function layoutMenuItems(context: LayoutResolutionContext): PopupMenuItem[] {
  const usingCustomLayout = resolveLayoutForNode(context) !== null;
  const custom = customLayoutEntryFor(context);
  return [
    { id: "standard", label: tr("common.standardControls"), checked: !usingCustomLayout, radio: true },
    {
      id: "custom",
      label: tr("common.customLayout"),
      hint: custom ? custom.layout.name || tr("layouts.unnamedLayout") : undefined,
      checked: usingCustomLayout,
      radio: true,
      disabled: !custom,
      title: custom ? undefined : tr("layouts.noCustomLayoutsForThis"),
    },
    { id: "choose", label: tr("common.choose2"), separator: true },
  ];
}

export function bindLayoutSwitchButton(node: GraphNode, preset: Preset): void {
  layoutSwitchButton()?.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    // The button the picker hangs from closes it.
    if (closeLayoutPicker()) return;
    void openLayoutMenu(node, preset, event.currentTarget as HTMLButtonElement);
  });
}

async function openLayoutMenu(node: GraphNode, preset: Preset, button: HTMLButtonElement): Promise<void> {
  const blendId = getBlendState(node)?.blend?.id || "";
  const context: LayoutResolutionContext = {
    effectType: node.type,
    blendId: blendId || undefined,
    matchText: buildNodeLayoutMatchText(node),
    presetId: uiState.activePresetId,
  };
  const refresh = () => {
    requestNodeParamsRefresh();
    requestSignalPathRender();
  };
  const choice = await openPopupMenu({
    label: tr("common.effectLayout"),
    anchor: button,
    alignEnd: true,
    items: layoutMenuItems(context),
  });

  if (choice === "standard" ? selectStandardControls(context) : choice === "custom" && selectCustomLayout(context)) {
    refresh();
  }
  if (choice !== "choose") return;

  // The panel may have been drawn again while the menu was open.
  openLayoutPicker(layoutSwitchButton() ?? button, {
    effectType: node.type,
    blendId: blendId || undefined,
    nodeLabel: getNodeDisplayName(node),
    matchText: context.matchText ?? "",
    presetId: uiState.activePresetId,
    presetName: preset.name || "",
    onApplied: refresh,
    onDesignLayout: isFeatureEnabled(Features.EffectLayouts)
      ? (layoutId, asCopy) => openLayoutDesignerForNode(node, node.type, blendId, layoutId, asCopy)
      : undefined,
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
