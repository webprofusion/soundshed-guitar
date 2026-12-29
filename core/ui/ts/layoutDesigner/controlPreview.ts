/**
 * The designer draws its controls with the runtime renderer, so a control is laid out as the
 * params panel shows it: the same markup, sizes, images, label and value text. Edit mode draws
 * each control on its own inside a draggable placeholder; preview mode draws the layout whole.
 * Knobs are bound as the panel binds them (turned to their value, the value in the panel's
 * format) but never send anything.
 */

import type { BlendParamDef } from "../blendUtils.js";
import { GenericKnob } from "../knob.js";
import { controlsAreaAttributes, fitDefaultControls, usableControlsArea } from "../layoutControlsArea.js";
import { defaultControlsPanelClass, layoutDefaultControlsHtml } from "../layoutDefaultControls.js";
import { defaultControlsColorAttrs, imageResolverFor, renderCustomLayoutPreviewLayers } from "../layoutRenderer.js";
import type { LayoutResourceControlDef } from "../layoutRenderer.js";
import type { EffectLayout, LayoutControl } from "../layoutTypes.js";
import { parseParamTaper } from "../paramTaper.js";
import { knobValueFormatter } from "../paramValueFormat.js";
import { buildDefaultParamControlsHtml } from "../parameterControlMarkup.js";
import type { GraphNode } from "../types.js";
import { escapeHtml } from "../utils.js";
import type { Box } from "./geometry.js";
import type { LayoutResourceCandidate } from "./types.js";
import { trHtml } from "../i18n.js";

type PreviewParamDefs = Parameters<typeof renderCustomLayoutPreviewLayers>[2];

/** A stand-in node for the effect type, every parameter at its default. */
export function designerPreviewNode(effectType: string, paramDefs: PreviewParamDefs): GraphNode {
  return {
    id: "layout-designer-preview",
    type: effectType,
    params: Object.fromEntries(paramDefs.map((paramDef) => [paramDef.key, paramDef.default ?? 0])),
  } as unknown as GraphNode;
}

/** The effect's resource slots as the renderer takes them, each showing its own name. */
export function designerResourceDefs(candidates: LayoutResourceCandidate[]): LayoutResourceControlDef[] {
  return candidates.map((candidate) => ({
    resourceControlKey: candidate.controlKey,
    displayName: candidate.displayName,
    resourceType: candidate.resourceType,
    resourceIndex: candidate.resourceIndex,
    exposedResourceId: candidate.exposedResourceId,
    allowBrowseFile: candidate.allowBrowseFile,
    currentDisplayName: candidate.displayName,
    currentFilePath: "",
    isMissing: false,
  }));
}

/**
 * One control as the runtime draws it, placed at the top left of its container rather than at
 * its layout position (drawn there first, so a width that depends on it is the runtime's); null
 * when the runtime would not draw it (its parameter or resource slot is not on this effect).
 */
export function controlPreviewElement(
  control: LayoutControl,
  layout: EffectLayout,
  node: GraphNode,
  paramDefs: PreviewParamDefs,
  resources: LayoutResourceControlDef[],
): HTMLElement | null {
  const single: EffectLayout = { ...layout, controls: [control], textLabels: [] };
  const template = document.createElement("template");
  template.innerHTML = renderCustomLayoutPreviewLayers(node, single, paramDefs, resources);
  const element = template.content.querySelector<HTMLElement>(".custom-layout-control");
  if (!element) return null;
  element.style.position = "relative";
  element.style.removeProperty("left");
  element.style.removeProperty("top");
  bindPreviewKnobs(element);
  return element;
}

/** Turns each knob under `root` to its value and writes its value text, as the panel's binding does. */
export function bindPreviewKnobs(root: HTMLElement): void {
  root.querySelectorAll<HTMLElement>(".node-param-knob").forEach((knob) => {
    const min = parseFloat(knob.dataset.min || "0");
    const max = parseFloat(knob.dataset.max || "1");
    new GenericKnob({
      knobElement: knob,
      paramId: `layout-designer_${knob.dataset.paramKey ?? "param"}`,
      minValue: min,
      maxValue: max,
      defaultValue: parseFloat(knob.dataset.default || knob.dataset.value || "0"),
      displayFormat: knobValueFormatter(knob),
      valueDisplay: knob.parentElement?.querySelector<HTMLElement>(".node-param-value") ?? null,
      labelElement: knob.parentElement?.querySelector<HTMLElement>(".node-param-label, .custom-control-label") ?? null,
      stepValue: knob.dataset.step ? parseFloat(knob.dataset.step) : undefined,
      taper: parseParamTaper(knob.dataset.taper),
      sendParameter: false,
    });
    // Out of the tab order: the designer's arrow keys move the selection, not a knob.
    knob.tabIndex = -1;
  });
}

/** A node whose controls are to show its own values, and to be worked. */
export interface LiveControls {
  nodeId: string;
  values: Record<string, number>;
}

/** The effect's standard controls, with the Main / Advanced tab split of the signal-path panel. */
export function standardControlsHtml(paramDefs: BlendParamDef[], live?: LiveControls): string {
  let advancedDefs = paramDefs.filter((p) => Boolean(p.advanced));
  let mainDefs = paramDefs.filter((p) => !p.advanced);
  if (mainDefs.length === 0) {
    mainDefs = paramDefs;
    advancedDefs = [];
  }
  const controls = (defs: BlendParamDef[]) => `
        <div class="params-controls">
          ${buildDefaultParamControlsHtml(defs, live?.nodeId ?? "layout-designer-preview", live?.values)}
        </div>`;
  if (advancedDefs.length === 0) return controls(mainDefs);
  return `
    <div class="node-param-tabs" role="tablist" aria-label="${trHtml("common.parameterGroups")}">
      <button class="node-param-tab is-active" data-tab="main" type="button" role="tab" aria-selected="true">${trHtml("common.main")}</button>
      <button class="node-param-tab" data-tab="advanced" type="button" role="tab" aria-selected="false">${trHtml("common.advanced")}</button>
    </div>
    <div class="node-param-tab-panels">
      <div class="node-param-tab-panel is-active" data-tab="main" role="tabpanel">${controls(mainDefs)}
      </div>
      <div class="node-param-tab-panel" data-tab="advanced" role="tabpanel">${controls(advancedDefs)}
      </div>
    </div>`;
}

/**
 * The standard controls of a useDefaultControls layout on the designer's surface, at the place,
 * scale and size the layout gives them. The surface's own zoom scales them with the rest.
 */
export function defaultControlsPreviewHtml(layout: EffectLayout, paramDefs: BlendParamDef[], live?: LiveControls): string {
  const offset = { x: layout.defaultControlsOffset?.x ?? 0, y: layout.defaultControlsOffset?.y ?? 0 };
  const scale = { x: layout.defaultControlsScale?.x ?? 1, y: layout.defaultControlsScale?.y ?? 1 };
  const area = usableControlsArea(layout.defaultControlsArea);
  // Pinned to the layout's width (or the area's), so the controls wrap where they do in the panel.
  const width = area ? area.width / scale.x : layout.dimensions.width;
  const style = `position: absolute; left: ${offset.x}px; top: ${offset.y}px; transform: scale(${scale.x}, ${scale.y}); transform-origin: top left; z-index: 2; width: ${width}px;`;

  // The panel's own classes (custom-layout-backdrop and the theme), so its CSS applies here too.
  const themeClass = layout.containerTheme ? ` theme-${layout.containerTheme}` : "";
  const colors = defaultControlsColorAttrs(layout);
  return `
    <div class="layout-default-controls-preview custom-layout-backdrop${escapeHtml(themeClass + colors.classes + defaultControlsPanelClass(layout))}" style="${escapeHtml(style + colors.style)}"${area ? controlsAreaAttributes(area, scale.x, scale.y) : ""}>
      ${layoutDefaultControlsHtml(standardControlsHtml(paramDefs, live), layout, imageResolverFor(layout))}
    </div>
  `;
}

/** Draws the standard controls into the surface's controls layer, shrunk into their area. */
export function renderDefaultControlsPreview(layer: HTMLElement, layout: EffectLayout, paramDefs: BlendParamDef[], live?: LiveControls): void {
  layer.innerHTML = defaultControlsPreviewHtml(layout, paramDefs, live);
  layer.querySelectorAll<HTMLElement>("[data-area-w]").forEach(fitDefaultControls);
}

/** The room the drawn standard controls take up: their area when they have one, else what they reach over. */
export function defaultControlsBox(layer: HTMLElement, layout: EffectLayout): Box {
  const at = { x: layout.defaultControlsOffset?.x ?? 0, y: layout.defaultControlsOffset?.y ?? 0 };
  const area = usableControlsArea(layout.defaultControlsArea);
  if (area) return { ...at, ...area };
  const drawn = layer.querySelector<HTMLElement>(".layout-default-controls-preview");
  const bounds = drawn?.getBoundingClientRect();
  if (!drawn || !bounds?.width || !bounds.height) return { ...at, ...layout.dimensions };
  // The wrapper is as wide as the layout; the panels in it are what can be seen.
  const right = Math.max(...Array.from(drawn.querySelectorAll(".node-param-group-block, .node-param-tabs"), (part) => part.getBoundingClientRect().right), bounds.left);
  const perPixel = bounds.width / layout.dimensions.width / (layout.defaultControlsScale?.x ?? 1);
  const width = Math.round((right - bounds.left) / perPixel) || layout.dimensions.width;
  return { ...at, width, height: Math.round(bounds.height / perPixel) };
}
