/**
 * The properties panel for the canvas itself and for its background layers.
 *
 * Background layers are ordered, so most of what is here is reordering and
 * per-layer blend settings rather than a flat form.
 */

import type { LayoutBackground, LayoutScaling } from "../layoutTypes.js";
import { usableControlsArea } from "../layoutControlsArea.js";
import { bindKnobImageRows, renderKnobImageRows } from "./controlImageProperties.js";
import { getLayoutImageUrl } from "./images.js";
import { bindLayoutAssetsGroup, renderLayoutAssetsGroup } from "./layoutAssets.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";
import { bindShadowGroup, renderShadowGroup } from "./shadowProperties.js";
import { bindSwitchGroup, renderSwitchGroup } from "./switchProperties.js";
import { openLayoutSizePreview } from "./sizePreview.js";
import { colorInputValue } from "../layoutRenderer.js";
import { escapeHtml } from "../utils.js";
import { tr, trHtml } from "../i18n.js";

export class CanvasProperties {
  constructor(private readonly host: LayoutPropertiesHost) {}

  renderCanvasProperties(): void {
    const layout = this.host.getLayout();
    const sidebarContent = this.host.getSidebarContent();
    if (!sidebarContent || !layout) return;

    const containerTheme = layout.containerTheme ?? '';
    const isBackdrop = layout.useDefaultControls === true;
    const offsetX = layout.defaultControlsOffset?.x ?? 0;
    const offsetY = layout.defaultControlsOffset?.y ?? 0;
    const scaleX = layout.defaultControlsScale?.x ?? 1;
    const scaleY = layout.defaultControlsScale?.y ?? 1;
    const area = usableControlsArea(layout.defaultControlsArea);
    const scaling = layout.scaling ?? {};

    const backdropSections = isBackdrop ? `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.defaultControls")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.mainTabOnly")}</span>
          <div class="layout-property-input">
            <input type="checkbox" id="prop-dc-main-only" ${layout.defaultControlsMainOnly === true ? "checked" : ""} title="${trHtml("layouts.showOnlyTheMainTabs")}">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.groupPanels")}</span>
          <div class="layout-property-input">
            <input type="checkbox" id="prop-dc-panels" ${layout.defaultControlsPanels !== false ? "checked" : ""} title="${trHtml("layouts.drawEachGroupsHeadingAnd")}">
          </div>
        </div>
      </div>
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.defaultControlsPosition")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.leftPx")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-dc-offset-x" value="${offsetX}" step="1">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.topPx")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-dc-offset-y" value="${offsetY}" step="1">
          </div>
        </div>
        <div class="layout-property-hint">
          ${trHtml("layouts.theBoxTheControlsStay")}
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.widthPx")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-dc-area-w" min="1" step="1" placeholder="${trHtml("layouts.canvas")}" value="${area?.width ?? ""}" title="${trHtml("layouts.widthOfTheBoxThe")}">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.heightPx")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-dc-area-h" min="1" step="1" placeholder="${trHtml("common.any")}" value="${area?.height ?? ""}" title="${trHtml("layouts.heightTheControlsShrinkTo")}">
          </div>
        </div>
        <div class="layout-property-row">
          <button type="button" class="btn btn-secondary btn-sm" id="prop-dc-area-fill" title="${trHtml("layouts.sizeTheBoxToThe")}">${trHtml("layouts.fitToCanvas")}</button>
          ${area ? `<button type="button" class="btn btn-secondary btn-sm" id="prop-dc-area-clear" title="${trHtml("layouts.letTheControlsWrapAt")}">${trHtml("common.clear")}</button>` : ""}
        </div>
      </div>
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.defaultControlsScale")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.scaleX")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-dc-scale-x" value="${scaleX}" min="0.1" max="3" step="0.05">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.scaleY")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-dc-scale-y" value="${scaleY}" min="0.1" max="3" step="0.05">
          </div>
        </div>
        <div class="layout-property-row">
          <button type="button" class="btn btn-secondary btn-sm" id="prop-dc-scale-reset">${trHtml("layouts.resetTo11")}</button>
        </div>
      </div>
    ` : `
      <div class="layout-property-hint">
        ${trHtml("layouts.selectAControlLabelBackground")}
      </div>
    `;

    sidebarContent.innerHTML = `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.container")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("common.theme")}</span>
          <div class="layout-property-input">
            <select id="prop-container-theme" title="${trHtml("layouts.overrideCssColourVariablesInside")}">
              <option value="" ${containerTheme === '' ? 'selected' : ''}>${trHtml("layouts.inheritAppTheme")}</option>
              <option value="dark" ${containerTheme === 'dark' ? 'selected' : ''}>${trHtml("layouts.dark")}</option>
              <option value="light" ${containerTheme === 'light' ? 'selected' : ''}>${trHtml("layouts.light")}</option>
              <option value="classic" ${containerTheme === 'classic' ? 'selected' : ''}>${trHtml("layouts.classic")}</option>
            </select>
          </div>
        </div>
      </div>
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.controlText")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.labelColor")}</span>
          <div class="layout-property-input">
            <input type="color" id="prop-layout-label-color" value="${escapeHtml(colorInputValue(layout.controlLabelColor, "#ffffff"))}" title="${trHtml("layouts.labelColourForEveryControl")}">
            ${layout.controlLabelColor ? `<button type="button" class="btn btn-secondary btn-sm" id="prop-layout-label-color-reset" title="${trHtml("layouts.useTheThemesLabelColour")}">${trHtml("common.theme")}</button>` : ""}
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.valueColor")}</span>
          <div class="layout-property-input">
            <input type="color" id="prop-layout-value-color" value="${escapeHtml(colorInputValue(layout.controlValueColor, "#a0a0a0"))}" title="${trHtml("layouts.valueColourForEveryControl")}">
            ${layout.controlValueColor ? `<button type="button" class="btn btn-secondary btn-sm" id="prop-layout-value-color-reset" title="${trHtml("layouts.useTheThemesValueColour")}">${trHtml("common.theme")}</button>` : ""}
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.labelSize")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-layout-label-size" min="6" max="96" step="1" placeholder="10" value="${layout.controlLabelFontSize ?? ""}" title="${trHtml("layouts.labelTextSizePxFor")}">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.valueSize")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-layout-value-size" min="6" max="96" step="1" placeholder="9" value="${layout.controlValueFontSize ?? ""}" title="${trHtml("layouts.valueTextSizePxFor")}">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.font")}</span>
          <div class="layout-property-input">
            <input type="text" id="prop-layout-font" placeholder="${trHtml("layouts.themeFont")}" value="${escapeHtml(layout.controlFontFamily ?? "")}" title="${trHtml("layouts.cssFontFamilyForControl")}">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.labelWidth")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-layout-label-width" min="16" max="2048" step="8" placeholder="80" value="${layout.controlLabelMaxWidth ?? ""}" title="${trHtml("layouts.widestAControlLabelMay")}">
          </div>
        </div>
      </div>
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.knobs")}</div>
        <div class="layout-property-hint">
          ${trHtml("layouts.theImageEveryKnobIs", { isBackdrop: isBackdrop ? ", the default controls' included" : "" })}
        </div>${renderKnobImageRows(layout.knobImage, (_purpose, selected) => this.host.renderImageOptionsHtml("knob", selected), "prop-layout-knob", tr("common.standard"))}
      </div>${renderSwitchGroup(layout, (purpose, selected) => this.host.renderImageOptionsHtml(purpose, selected), isBackdrop)}${renderShadowGroup(layout)}
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.fitToPanel")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("common.mode")}</span>
          <div class="layout-property-input">
            <select id="prop-scaling-mode" title="${trHtml("layouts.howTheLayoutIsSized")}">
              <option value="" ${!scaling.mode || scaling.mode === "fit-width" ? "selected" : ""}>${trHtml("layouts.fitWidth")}</option>
              <option value="fit" ${scaling.mode === "fit" ? "selected" : ""}>${trHtml("layouts.fitWidthAndHeight")}</option>
              <option value="fixed" ${scaling.mode === "fixed" ? "selected" : ""}>${trHtml("layouts.fixedSize")}</option>
            </select>
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.maxScale")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-scaling-max" min="0.25" max="8" step="0.25" placeholder="1" value="${scaling.maxScale ?? ""}" title="${trHtml("layouts.largestTheLayoutIsDrawn")}">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.minScale")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-scaling-min" min="0" max="8" step="0.05" placeholder="0" value="${scaling.minScale ?? ""}" title="${trHtml("layouts.smallestTheLayoutIsDrawn")}">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.align")}</span>
          <div class="layout-property-input">
            <select id="prop-scaling-align">
              <option value="" ${scaling.align !== "start" ? "selected" : ""}>${trHtml("layouts.centre")}</option>
              <option value="start" ${scaling.align === "start" ? "selected" : ""}>${trHtml("common.left")}</option>
            </select>
          </div>
        </div>
      </div>
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.grid")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.snapPx")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-grid-size" min="1" max="64" step="1" placeholder="8" value="${layout.gridSize ?? ""}" title="${trHtml("layouts.snapStepForDraggingAnd")}">
          </div>
        </div>
      </div>
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("common.preview")}</div>
        <div class="layout-property-row">
          <button type="button" class="btn btn-secondary btn-sm" id="prop-size-preview" title="${trHtml("layouts.seeTheLayoutAsThe")}">${trHtml("layouts.previewAtPanelSize")}</button>
        </div>
      </div>
      ${renderLayoutAssetsGroup(layout, (selected) => this.host.renderImageOptionsHtml("background", selected))}
      ${backdropSections}
    `;

    // Container theme selector
    const themeSelect = document.getElementById("prop-container-theme") as HTMLSelectElement | null;
    themeSelect?.addEventListener("change", () => {
      if (!layout) return;
      this.host.pushSidebarUndoOnce();
      const val = themeSelect.value as 'light' | 'dark' | 'classic' | '';
      layout.containerTheme = val === '' ? undefined : val;
      this.host.renderCanvas();
    });

    // Default control text colours; a control's own colour still wins
    const bindTextColor = (id: string, key: "controlLabelColor" | "controlValueColor") => {
      const input = document.getElementById(id) as HTMLInputElement | null;
      input?.addEventListener("change", () => {
        this.host.pushSidebarUndoOnce();
        layout[key] = input.value;
        this.host.renderCanvas();
        this.host.renderSidebar(); // Show the Theme button
      });
      document.getElementById(`${id}-reset`)?.addEventListener("click", () => {
        this.host.pushUndoState();
        delete layout[key];
        this.host.renderCanvas();
        this.host.renderSidebar();
      });
    };
    bindTextColor("prop-layout-label-color", "controlLabelColor");
    bindTextColor("prop-layout-value-color", "controlValueColor");

    // An emptied field removes the setting, so the layout falls back to the original default.
    const bindOptionalNumber = (id: string, apply: (value: number | undefined) => void, min: number, max: number) => {
      const input = document.getElementById(id) as HTMLInputElement | null;
      input?.addEventListener("change", () => {
        this.host.pushSidebarUndoOnce();
        const value = parseFloat(input.value);
        apply(input.value.trim() === "" || !Number.isFinite(value) ? undefined : Math.max(min, Math.min(max, value)));
        this.host.renderCanvas();
      });
    };
    const setOrDelete = <K extends "controlLabelFontSize" | "controlValueFontSize" | "controlLabelMaxWidth" | "gridSize">(key: K) =>
      (value: number | undefined) => {
        if (value === undefined) delete layout[key];
        else layout[key] = (key === "gridSize" ? Math.round(value) : value) as never;
      };
    bindOptionalNumber("prop-layout-label-size", setOrDelete("controlLabelFontSize"), 6, 96);
    bindOptionalNumber("prop-layout-value-size", setOrDelete("controlValueFontSize"), 6, 96);
    bindOptionalNumber("prop-layout-label-width", setOrDelete("controlLabelMaxWidth"), 16, 2048);
    bindOptionalNumber("prop-grid-size", setOrDelete("gridSize"), 1, 64);

    // The layout's knob image, which knobs without one of their own draw from.
    bindKnobImageRows("prop-layout-knob", (change, rerenderSidebar) => {
      this.host.pushSidebarUndoOnce();
      change(layout);
      this.host.renderCanvas();
      if (rerenderSidebar) this.host.renderSidebar();
    });
    bindSwitchGroup(layout, this.host);
    bindShadowGroup(layout, this.host);

    const fontInput = document.getElementById("prop-layout-font") as HTMLInputElement | null;
    fontInput?.addEventListener("change", () => {
      this.host.pushSidebarUndoOnce();
      const font = fontInput.value.trim();
      if (font) layout.controlFontFamily = font;
      else delete layout.controlFontFamily;
      this.host.renderCanvas();
    });

    // Fit to Panel: a scaling block only while it holds something, so an untouched layout keeps none.
    const updateScaling = (change: (scaling: LayoutScaling) => void) => {
      this.host.pushSidebarUndoOnce();
      const next = { ...(layout.scaling ?? {}) };
      change(next);
      for (const key of Object.keys(next) as (keyof typeof next)[]) {
        if (next[key] === undefined) delete next[key];
      }
      if (Object.keys(next).length) layout.scaling = next;
      else delete layout.scaling;
      this.host.renderCanvas();
    };
    const modeSelect = document.getElementById("prop-scaling-mode") as HTMLSelectElement | null;
    modeSelect?.addEventListener("change", () => updateScaling((next) => {
      next.mode = modeSelect.value === "fit" || modeSelect.value === "fixed" ? modeSelect.value : undefined;
    }));
    const alignSelect = document.getElementById("prop-scaling-align") as HTMLSelectElement | null;
    alignSelect?.addEventListener("change", () => updateScaling((next) => {
      next.align = alignSelect.value === "start" ? "start" : undefined;
    }));
    for (const [id, key, min] of [["prop-scaling-max", "maxScale", 0.25], ["prop-scaling-min", "minScale", 0]] as const) {
      const input = document.getElementById(id) as HTMLInputElement | null;
      input?.addEventListener("change", () => updateScaling((next) => {
        const value = parseFloat(input.value);
        next[key] = input.value.trim() === "" || !Number.isFinite(value) ? undefined : Math.max(min, Math.min(8, value));
      }));
    }

    document.getElementById("prop-size-preview")?.addEventListener("click", () => openLayoutSizePreview(layout, this.host.getParamDefs()));
    bindLayoutAssetsGroup(layout, this.host, sidebarContent);

    if (!isBackdrop) return;

    // Backdrop offset/scale bindings
    const bindNum = (id: string, apply: (v: number) => void) => {
      const el = document.getElementById(id) as HTMLInputElement | null;
      el?.addEventListener("change", () => {
        const v = parseFloat(el.value);
        if (!isNaN(v)) {
          this.host.pushSidebarUndoOnce();
          apply(v);
          this.host.renderCanvas();
        }
      });
    };

    bindNum("prop-dc-offset-x", (v) => {
      if (!layout) return;
      layout.defaultControlsOffset = { x: Math.round(v), y: layout.defaultControlsOffset?.y ?? 0 };
    });
    bindNum("prop-dc-offset-y", (v) => {
      if (!layout) return;
      layout.defaultControlsOffset = { x: layout.defaultControlsOffset?.x ?? 0, y: Math.round(v) };
    });
    bindNum("prop-dc-scale-x", (v) => {
      if (!layout) return;
      layout.defaultControlsScale = { x: Math.max(0.1, v), y: layout.defaultControlsScale?.y ?? 1 };
    });
    bindNum("prop-dc-scale-y", (v) => {
      if (!layout) return;
      layout.defaultControlsScale = { x: layout.defaultControlsScale?.x ?? 1, y: Math.max(0.1, v) };
    });

    // The area: either size alone takes the other from the canvas, out to its edge; emptying either clears it.
    const canvasRemaining = () => ({
      width: Math.max(1, layout.dimensions.width - (layout.defaultControlsOffset?.x ?? 0)),
      height: Math.max(1, layout.dimensions.height - (layout.defaultControlsOffset?.y ?? 0)),
    });
    for (const [id, key] of [["prop-dc-area-w", "width"], ["prop-dc-area-h", "height"]] as const) {
      const input = document.getElementById(id) as HTMLInputElement | null;
      input?.addEventListener("change", () => {
        this.host.pushSidebarUndoOnce();
        const value = parseFloat(input.value);
        if (input.value.trim() === "" || !Number.isFinite(value)) delete layout.defaultControlsArea;
        else layout.defaultControlsArea = { ...(usableControlsArea(layout.defaultControlsArea) ?? canvasRemaining()), [key]: Math.max(1, Math.round(value)) };
        this.host.renderCanvas();
        this.host.renderSidebar(); // The other size and the Clear button
      });
    }
    document.getElementById("prop-dc-area-fill")?.addEventListener("click", () => {
      this.host.pushUndoState();
      const x = layout.defaultControlsOffset?.x ?? 0;
      const y = layout.defaultControlsOffset?.y ?? 0;
      layout.defaultControlsArea = {
        width: Math.max(1, layout.dimensions.width - 2 * x),
        height: Math.max(1, layout.dimensions.height - 2 * y),
      };
      this.host.renderCanvas();
      this.host.renderSidebar();
    });
    document.getElementById("prop-dc-area-clear")?.addEventListener("click", () => {
      this.host.pushUndoState();
      delete layout.defaultControlsArea;
      this.host.renderCanvas();
      this.host.renderSidebar();
    });

    const bindCheck = (id: string, apply: (checked: boolean) => void) => {
      const el = document.getElementById(id) as HTMLInputElement | null;
      el?.addEventListener("change", () => {
        this.host.pushSidebarUndoOnce();
        apply(el.checked);
        this.host.renderCanvas();
      });
    };
    // Each is stored only when it differs from what the panel draws by default.
    bindCheck("prop-dc-main-only", (checked) => {
      if (checked) layout.defaultControlsMainOnly = true;
      else delete layout.defaultControlsMainOnly;
    });
    bindCheck("prop-dc-panels", (checked) => {
      if (checked) delete layout.defaultControlsPanels;
      else layout.defaultControlsPanels = false;
    });

    document.getElementById("prop-dc-scale-reset")?.addEventListener("click", () => {
      if (!layout) return;
      this.host.pushUndoState();
      layout.defaultControlsScale = { x: 1, y: 1 };
      this.host.renderCanvas();
      this.host.renderSidebar();
    });
  }

  renderBackgroundProperties(layerIndex: number): void {
    const layout = this.host.getLayout();
    const sidebarContent = this.host.getSidebarContent();
    if (!sidebarContent || !layout) return;

    const bg = layout.backgrounds.find((b) => b.layerIndex === layerIndex);
    if (!bg) return;

    const isCustomScale = bg.size === "custom";
    const isImage = bg.type === "image";

    // Type-specific value editor
    let valueEditor = "";
    if (bg.type === "color") {
      valueEditor = `
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.color")}</span>
          <div class="layout-property-input">
            <input type="color" id="prop-bg-color" value="${escapeHtml(bg.value || "#1a1a2e")}">
          </div>
        </div>
      `;
    } else if (bg.type === "gradient") {
      valueEditor = `
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("common.gradient")}</span>
          <div class="layout-property-input">
            <input type="text" id="prop-bg-gradient" value="${escapeHtml(bg.value)}" placeholder="${trHtml("layouts.linearGradient")}">
          </div>
        </div>
      `;
    }

    // Type selector
    const typeSelector = bg.type !== "image" ? `
      <div class="layout-property-row">
        <span class="layout-property-label">${trHtml("layouts.type")}</span>
        <div class="layout-property-input">
          <select id="prop-bg-type">
            <option value="color" ${bg.type === "color" ? "selected" : ""}>${trHtml("layouts.solidColor")}</option>
            <option value="gradient" ${bg.type === "gradient" ? "selected" : ""}>${trHtml("common.gradient")}</option>
          </select>
        </div>
      </div>
    ` : `
      <div class="layout-property-row">
        <span class="layout-property-label">${trHtml("layouts.type")}</span>
        <span class="layout-property-input">${trHtml("common.image")}</span>
      </div>
    `;

    sidebarContent.innerHTML = `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.backgroundLayer", { layerIndex: layerIndex + 1 })}</div>
        ${typeSelector}
        ${valueEditor}
      </div>

      ${isImage ? `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.imageSource")}</div>
        <div class="layout-image-preview">
          ${bg.value ? `<img src="${escapeHtml(getLayoutImageUrl(bg.value) || "")}" alt="${trHtml("layouts.background")}">` : `<span class="layout-image-preview-placeholder">${trHtml("layouts.noImage")}</span>`}
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.useExisting")}</span>
          <div class="layout-property-input">
            <select id="prop-bg-image-select">
              ${this.host.renderImageOptionsHtml("background", bg.value)}
            </select>
          </div>
        </div>
        <div class="layout-image-actions">
          <button type="button" class="btn btn-secondary btn-sm" id="prop-browse-bg-image">${trHtml("common.browse2")}</button>
        </div>
      </div>

      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.sizePosition")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.sizeMode")}</span>
          <div class="layout-property-input">
            <select id="prop-bg-size">
              <option value="cover" ${bg.size === "cover" ? "selected" : ""}>${trHtml("layouts.cover")}</option>
              <option value="contain" ${bg.size === "contain" || !bg.size ? "selected" : ""}>${trHtml("layouts.contain")}</option>
              <option value="stretch" ${bg.size === "stretch" ? "selected" : ""}>${trHtml("layouts.stretch")}</option>
              <option value="tile" ${bg.size === "tile" ? "selected" : ""}>${trHtml("layouts.tile")}</option>
              <option value="custom" ${bg.size === "custom" ? "selected" : ""}>${trHtml("layouts.customScale")}</option>
            </select>
          </div>
        </div>
        ${isCustomScale ? `
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("common.scale")}</span>
          <div class="layout-property-input">
            <input type="range" id="prop-bg-scale" min="10" max="300" value="${(bg.scale || 1) * 100}">
            <span id="prop-bg-scale-value">${Math.round((bg.scale || 1) * 100)}%</span>
          </div>
        </div>
        ` : ""}
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.offsetX")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-bg-offset-x" value="${bg.offsetX || 0}" step="8">
          </div>
        </div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.offsetY")}</span>
          <div class="layout-property-input">
            <input type="number" id="prop-bg-offset-y" value="${bg.offsetY || 0}" step="8">
          </div>
        </div>
      </div>
      ` : ""}

      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.appearance")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.opacity")}</span>
          <div class="layout-property-input">
            <input type="range" id="prop-bg-opacity" min="0" max="100" value="${(bg.opacity ?? 1) * 100}">
            <span id="prop-bg-opacity-value">${Math.round((bg.opacity ?? 1) * 100)}%</span>
          </div>
        </div>
      </div>

      <div class="layout-property-group">
        <button type="button" class="btn btn-secondary btn-sm btn-block layout-danger-btn" id="prop-delete-bg">${trHtml("layouts.removeBackground")}</button>
      </div>
    `;

    this.bindBackgroundPropertyHandlers(bg);
  }

  private bindBackgroundPropertyHandlers(bg: LayoutBackground): void {
    const layout = this.host.getLayout();
    const sidebarContent = this.host.getSidebarContent();
    // Push undo once on first input/change in this sidebar session
    sidebarContent?.addEventListener("input", () => this.host.pushSidebarUndoOnce(), { once: true, capture: true });
    sidebarContent?.addEventListener("change", () => this.host.pushSidebarUndoOnce(), { once: true, capture: true });

    const typeSelect = document.getElementById("prop-bg-type") as HTMLSelectElement;
    const colorInput = document.getElementById("prop-bg-color") as HTMLInputElement;
    const gradientInput = document.getElementById("prop-bg-gradient") as HTMLInputElement;
    const sizeSelect = document.getElementById("prop-bg-size") as HTMLSelectElement;
    const scaleInput = document.getElementById("prop-bg-scale") as HTMLInputElement;
    const scaleValue = document.getElementById("prop-bg-scale-value") as HTMLElement;
    const offsetXInput = document.getElementById("prop-bg-offset-x") as HTMLInputElement;
    const offsetYInput = document.getElementById("prop-bg-offset-y") as HTMLInputElement;
    const opacityInput = document.getElementById("prop-bg-opacity") as HTMLInputElement;
    const opacityValue = document.getElementById("prop-bg-opacity-value") as HTMLElement;
    const deleteBtn = document.getElementById("prop-delete-bg") as HTMLButtonElement;
    const bgImageSelect = document.getElementById("prop-bg-image-select") as HTMLSelectElement;
    const browseBgBtn = document.getElementById("prop-browse-bg-image") as HTMLButtonElement;

    typeSelect?.addEventListener("change", () => {
      const newType = typeSelect.value as "color" | "gradient";
      bg.type = newType;
      if (newType === "color") {
        bg.value = "#1a1a2e";
      } else if (newType === "gradient") {
        bg.value = "linear-gradient(180deg, #2a2a3a 0%, #1a1a2e 100%)";
      }
      this.host.renderCanvas();
      this.host.renderSidebar();
    });

    colorInput?.addEventListener("input", () => {
      bg.value = colorInput.value;
      this.host.renderCanvas();
    });

    gradientInput?.addEventListener("change", () => {
      bg.value = gradientInput.value;
      this.host.renderCanvas();
    });

    sizeSelect?.addEventListener("change", () => {
      bg.size = sizeSelect.value as "cover" | "contain" | "stretch" | "tile" | "custom";
      if (bg.size === "custom" && bg.scale === undefined) {
        bg.scale = 1;
      }
      this.host.renderCanvas();
      this.host.renderSidebar(); // Re-render to show/hide scale slider
    });

    scaleInput?.addEventListener("input", () => {
      bg.scale = parseInt(scaleInput.value) / 100;
      if (scaleValue) scaleValue.textContent = `${scaleInput.value}%`;
      this.host.renderCanvas();
    });

    offsetXInput?.addEventListener("change", () => {
      bg.offsetX = parseInt(offsetXInput.value) || 0;
      this.host.renderCanvas();
    });

    offsetYInput?.addEventListener("change", () => {
      bg.offsetY = parseInt(offsetYInput.value) || 0;
      this.host.renderCanvas();
    });

    opacityInput?.addEventListener("input", () => {
      bg.opacity = parseInt(opacityInput.value) / 100;
      if (opacityValue) opacityValue.textContent = `${opacityInput.value}%`;
      this.host.renderCanvas();
    });

    bgImageSelect?.addEventListener("change", () => {
      const imageId = bgImageSelect.value;
      if (!imageId) return;
      bg.type = "image";
      bg.value = imageId;
      this.host.renderCanvas();
      this.host.renderSidebar();
    });

    browseBgBtn?.addEventListener("click", () => {
      this.host.browseBackgroundImage(bg.layerIndex);
    });

    deleteBtn?.addEventListener("click", () => {
      if (!layout) return;
      this.host.pushUndoState();
      layout.backgrounds = layout.backgrounds.filter((b) => b.layerIndex !== bg.layerIndex);
      this.host.selectElement(null);
      this.host.renderCanvas();
    });
  }
}
