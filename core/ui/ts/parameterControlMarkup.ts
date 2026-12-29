/**
 * Shared, render-only parameter control markup. The layout designer uses this
 * for the standard controls without importing the live signal-path panel.
 */

import { blendKnobDataAttributes, denormalizeBlendValue, type BlendParamDef } from "./blendUtils.js";
import { formatParamValue } from "./layoutRenderer.js";
import { effectiveTaper } from "./paramTaper.js";
import { escapeHtml } from "./utils.js";
import { trHtml } from "./i18n.js";

export function formatParamLabel(key: string): string {
  return key
    .replace(/_/g, " ")
    .replace(/\b\w/g, (char) => char.toUpperCase());
}

/**
 * Whether a parameter group's title is drawn above its controls. Not for the
 * parameters an effect leaves ungrouped (group "", which used to show as "Other"),
 * and not over a group whose only control already says the same name ("Swell"
 * over a knob called Swell): neither title tells anyone anything.
 */
export function showsParamGroupTitle(group: string, labels: readonly string[]): boolean {
  const title = group.trim().toLowerCase();
  if (!title) {
    return false;
  }
  return !(labels.length === 1 && labels[0].trim().toLowerCase() === title);
}

/**
 * A group block's markup: titled, or the untitled inset panel when the title says
 * nothing. An untitled block among titled ones keeps an empty line where a title
 * would be (shown only beside a real title, css/signal-path/resource-slots.css),
 * so the knobs of blocks side by side stay in line.
 */
export function paramGroupBlockHtml(group: string, labels: readonly string[], controlsHtml: string): string {
  const titled = showsParamGroupTitle(group, labels);
  return `
    <div class="node-param-group-block${titled ? "" : " node-param-group-block-untitled"}">
      ${titled
        ? `<div class="node-param-group-title">${group}</div>`
        : `<div class="node-param-group-title node-param-group-title-spacer" aria-hidden="true">&nbsp;</div>`}
      <div class="node-param-group-items">
        ${controlsHtml}
      </div>
    </div>`;
}

export function isToggleParam(paramDef: { key: string; min?: number; max?: number; unit?: string }): boolean {
  return paramDef.unit === "toggle";
}

/**
 * Build default parameter controls using only definitions and default values.
 * The DOM structure matches the live panel; nodeId is used for knob attributes. With `values`,
 * the node's own, the controls show those and can be worked.
 */
export function buildDefaultParamControlsHtml(paramDefs: BlendParamDef[], nodeId = "preview", values?: Record<string, number>): string {
  const renderOne = (p: BlendParamDef): string => {
    const label = p.name || formatParamLabel(p.key);
    const fallback = p.default ?? 0;
    const stored = values?.[p.key];
    // A blend knob is stored as 0..1 and shown on its parameter's own scale.
    const value = stored === undefined ? fallback
      : p.blend ? denormalizeBlendValue(stored, { min: p.blend.specMin, max: p.blend.specMax }) : stored;
    const min = p.min ?? 0;
    const max = p.max ?? 1;
    const unit = p.unit || "amount";
    const isToggle = isToggleParam(p);
    const isEnum = unit === "enum" && Array.isArray(p.labels) && p.labels.length > 0;
    const enumLabels = Array.isArray(p.labels) ? p.labels : [];
    const taper = effectiveTaper(p.taper, min, max);

    if (isToggle) {
      const checked = value >= 0.5;
      return `
        <div class="node-param-group">
          <span class="node-param-label">${label}</span>
          <label class="toggle-switch">
            <input class="node-param-toggle" type="checkbox" data-node-id="${escapeHtml(nodeId)}" data-param-key="${escapeHtml(p.key)}" ${checked ? "checked" : ""} ${values ? "" : "disabled"}>
            <span class="toggle-slider"></span>
          </label>
          <span class="node-param-value">${checked ? trHtml("common.on2") : trHtml("common.off")}</span>
        </div>`;
    }

    return `
      <div class="node-param-group">
        <span class="node-param-label">${label}</span>
        <div class="knob node-param-knob"
          data-node-id="${escapeHtml(nodeId)}"
          data-param-key="${escapeHtml(p.key)}"
          data-value="${value}"
          data-default="${fallback}"
          data-min="${min}"
          data-max="${max}"
          data-unit="${escapeHtml(unit)}"
          ${p.step !== undefined ? `data-step="${p.step}"` : ""}
          ${isEnum ? `data-labels="${escapeHtml(enumLabels.join("|"))}"` : ""}
          ${taper === "log" ? `data-taper="log"` : ""}
          ${p.blend ? blendKnobDataAttributes(p.blend) : ""}
        >
          <div class="knob-indicator"></div>
        </div>
        <span class="node-param-value">${formatParamValue(value, unit, enumLabels, taper, min, p.step)}</span>
      </div>`;
  };

  const hasGroups = paramDefs.some((p) => typeof p.group === "string" && p.group.trim().length > 0);
  if (!hasGroups) {
    // Ungrouped controls sit in one untitled inset panel, as the live panel draws them.
    return paramDefs.length === 0 ? "" : `
    <div class="node-param-group-block node-param-group-block-untitled">
      <div class="node-param-group-items">
        ${paramDefs.map(renderOne).join("")}
      </div>
    </div>`;
  }

  const groupOrder: string[] = [];
  const groupMap = new Map<string, { html: string[]; labels: string[] }>();
  paramDefs.forEach((p) => {
    const group = p.group?.trim() || "";
    if (!groupMap.has(group)) {
      groupMap.set(group, { html: [], labels: [] });
      groupOrder.push(group);
    }
    groupMap.get(group)!.html.push(renderOne(p));
    groupMap.get(group)!.labels.push(p.name || formatParamLabel(p.key));
  });

  return groupOrder.map((group) => {
    const { html, labels } = groupMap.get(group)!;
    return paramGroupBlockHtml(group, labels, html.join(""));
  }).join("");
}
