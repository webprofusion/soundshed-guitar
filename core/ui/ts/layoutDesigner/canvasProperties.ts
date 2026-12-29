/**
 * The properties of the whole layout, shown while nothing is selected, and of its two
 * background layers.
 */

import { tr, trHtml } from "../i18n.js";
import { colorInputValue } from "../layoutRenderer.js";
import { layoutRequirements } from "../layoutRequirements.js";
import { DEFAULT_LAYOUT_DIMENSIONS, LAYOUT_DIMENSION_LIMITS, LAYOUT_GRID_SIZE } from "../layoutTypes.js";
import type { EffectLayout, LayoutBackground, LayoutScaling } from "../layoutTypes.js";
import { escapeHtml } from "../utils.js";
import { bindColour, colourRow } from "./colourField.js";
import { bindKnobImageRows, renderKnobImageRows } from "./controlImageProperties.js";
import { bindNumber, bindOptionalNumber, bindPercent, bindSelect, group, input, numberRow, percentRow, removeButton, row, select, selectRow, showValue } from "./fields.js";
import { bindLayoutAssetsGroup, renderLayoutAssetsGroup } from "./layoutAssets.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";
import { bindShadowGroup, renderShadowGroup } from "./shadowProperties.js";
import { bindSwitchGroup, renderSwitchGroup } from "./switchProperties.js";
import { openLayoutSizePreview } from "./sizePreview.js";

/** What a new background layer of each type starts with. */
export const NEW_BACKGROUND = {
  color: "#1a1a2e",
  gradient: "linear-gradient(180deg, #2a2a3a 0%, #1a1a2e 100%)",
  image: "",
} as const;

const THEME_LABEL_COLOUR = "#ffffff";
const THEME_VALUE_COLOUR = "#a0a0a0";

export class CanvasProperties {
  /** What a layer held as each type, so that changing its type and back keeps it. */
  private readonly formerValues = new Map<string, string>();

  constructor(private readonly host: LayoutPropertiesHost) {}

  renderCanvasProperties(): void {
    const layout = this.host.getLayout();
    const sidebarContent = this.host.getSidebarContent();
    if (!sidebarContent || !layout) return;
    const isBackdrop = layout.useDefaultControls === true;
    const scaling = layout.scaling ?? {};
    const limits = LAYOUT_DIMENSION_LIMITS;

    sidebarContent.innerHTML = group(tr("layouts.canvas"),
      numberRow({ id: "prop-canvas-width", label: tr("layouts.width"), value: layout.dimensions.width, min: limits.minWidth, max: limits.maxWidth })
      + numberRow({ id: "prop-canvas-height", label: tr("layouts.height"), value: layout.dimensions.height, min: limits.minHeight, max: limits.maxHeight })
      + numberRow({ id: "prop-grid-size", label: tr("layouts.snapPx"), value: layout.gridSize, min: 1, max: 64, placeholder: String(LAYOUT_GRID_SIZE), title: tr("layouts.snapStepForDraggingAnd") })
      + selectRow("prop-layout-controls", tr("common.controls"), [["placed", tr("layouts.placedOnTheLayout")], ["standard", tr("layouts.standardOnABackdrop")]], isBackdrop ? "standard" : "placed")
      + `
        <div class="layout-property-row">
          <button type="button" class="btn btn-secondary btn-sm" id="prop-size-preview" title="${trHtml("layouts.seeTheLayoutAsThe")}">${trHtml("layouts.previewAtPanelSize")}</button>
        </div>`)
      + this.themeAndTextGroup(layout)
      + group(tr("layouts.knobs"), `
        <div class="layout-property-hint">
          ${trHtml("layouts.theImageEveryKnobIs", { isBackdrop: isBackdrop ? ", the default controls' included" : "" })}
        </div>${renderKnobImageRows(layout.knobImage, (_purpose, selected) => this.host.renderImageOptionsHtml("knob", selected), "prop-layout-knob", tr("common.standard"))}`)
      + renderSwitchGroup(layout, (purpose, selected) => this.host.renderImageOptionsHtml(purpose, selected), isBackdrop)
      + renderShadowGroup(layout)
      + group(tr("layouts.fitToPanel"),
        selectRow("prop-scaling-mode", tr("common.mode"), [["", tr("layouts.fitWidth")], ["fit", tr("layouts.fitWidthAndHeight")], ["fixed", tr("layouts.fixedSize")]],
          scaling.mode === "fit" || scaling.mode === "fixed" ? scaling.mode : "", tr("layouts.howTheLayoutIsSized"))
        + numberRow({ id: "prop-scaling-max", label: tr("layouts.maxScale"), value: scaling.maxScale, min: 0.25, max: 8, step: 0.25, placeholder: "1", title: tr("layouts.largestTheLayoutIsDrawn") })
        + numberRow({ id: "prop-scaling-min", label: tr("layouts.minScale"), value: scaling.minScale, min: 0, max: 8, step: 0.05, placeholder: "0", title: tr("layouts.smallestTheLayoutIsDrawn") })
        + selectRow("prop-scaling-align", tr("layouts.align"), [["", tr("layouts.centre")], ["start", tr("common.left")]], scaling.align === "start" ? "start" : ""))
      + this.compatibilityGroup(layout)
      + renderLayoutAssetsGroup(layout, (selected) => this.host.renderImageOptionsHtml("background", selected));

    this.bindCanvasGroup(layout);
    this.bindThemeAndText(layout);

    // The layout's knob image, which knobs without one of their own draw from.
    bindKnobImageRows("prop-layout-knob", (change, rerenderSidebar) => {
      change(layout);
      this.host.changed();
      if (rerenderSidebar) this.host.renderSidebar();
    });
    bindSwitchGroup(layout, this.host);
    bindShadowGroup(layout, this.host);
    this.bindScaling(layout);
    bindLayoutAssetsGroup(layout, this.host, sidebarContent);
  }

  private themeAndTextGroup(layout: EffectLayout): string {
    const theme = (shown: boolean, title: string) => ({ label: tr("common.theme"), title, shown });
    return group(tr("layouts.container"), selectRow("prop-container-theme", tr("common.theme"),
      [["", tr("layouts.inheritAppTheme")], ["dark", tr("layouts.dark")], ["light", tr("layouts.light")], ["classic", tr("layouts.classic")]],
      layout.containerTheme ?? "", tr("layouts.overrideCssColourVariablesInside")))
      + group(tr("layouts.controlText"),
        colourRow({ id: "prop-layout-label-color", label: tr("layouts.labelColor"), value: colorInputValue(layout.controlLabelColor, THEME_LABEL_COLOUR), title: tr("layouts.labelColourForEveryControl"), reset: theme(Boolean(layout.controlLabelColor), tr("layouts.useTheThemesLabelColour")) })
        + colourRow({ id: "prop-layout-value-color", label: tr("layouts.valueColor"), value: colorInputValue(layout.controlValueColor, THEME_VALUE_COLOUR), title: tr("layouts.valueColourForEveryControl"), reset: theme(Boolean(layout.controlValueColor), tr("layouts.useTheThemesValueColour")) })
        + numberRow({ id: "prop-layout-label-size", label: tr("layouts.labelSize"), value: layout.controlLabelFontSize, min: 6, max: 96, placeholder: "10", title: tr("layouts.labelTextSizePxFor") })
        + numberRow({ id: "prop-layout-value-size", label: tr("layouts.valueSize"), value: layout.controlValueFontSize, min: 6, max: 96, placeholder: "9", title: tr("layouts.valueTextSizePxFor") })
        + row(tr("layouts.font"), `<input type="text" id="prop-layout-font" placeholder="${trHtml("layouts.themeFont")}" value="${escapeHtml(layout.controlFontFamily ?? "")}" title="${trHtml("layouts.cssFontFamilyForControl")}">`)
        + numberRow({ id: "prop-layout-label-width", label: tr("layouts.labelWidth"), value: layout.controlLabelMaxWidth, min: 16, max: 2048, placeholder: "80", title: tr("layouts.widestAControlLabelMay") }));
  }

  private compatibilityGroup(layout: EffectLayout): string {
    const newer = layoutRequirements(layout);
    return newer.length === 0 ? "" : group(tr("layouts.compatibility"), `
        <div class="layout-property-hint">${trHtml("layouts.usesFeaturesOlderVersionsOf", { list: newer.join(", ").replace(/-/g, " ") })}</div>`);
  }

  private bindCanvasGroup(layout: EffectLayout): void {
    // A smaller size moves nothing: what is left outside comes back when the layout grows again.
    for (const [id, side] of [["prop-canvas-width", "width"], ["prop-canvas-height", "height"]] as const) {
      bindNumber(id, (value) => {
        layout.dimensions = { ...DEFAULT_LAYOUT_DIMENSIONS, ...layout.dimensions, [side]: Math.round(value) };
        showValue(input(id)!, String(layout.dimensions[side]));
        this.host.changed();
      });
    }
    bindOptionalNumber("prop-grid-size", (value) => {
      if (value === undefined) delete layout.gridSize;
      else layout.gridSize = Math.round(value);
      showValue(input("prop-grid-size")!, layout.gridSize === undefined ? "" : String(layout.gridSize));
      this.host.changed();
    });
    bindSelect("prop-layout-controls", (value) => {
      // The controls already placed are kept, and come back when this is changed back.
      layout.useDefaultControls = value === "standard";
      this.host.changed();
      this.host.renderSidebar();
    });
    document.getElementById("prop-size-preview")?.addEventListener("click", () =>
      openLayoutSizePreview(layout, this.host.getParamDefs(), this.host.getResourceCandidates()));
  }

  private bindThemeAndText(layout: EffectLayout): void {
    bindSelect("prop-container-theme", (value) => {
      layout.containerTheme = value === "" ? undefined : value as EffectLayout["containerTheme"];
      this.host.changed();
    });
    // The colours a control has unless it sets its own.
    for (const [id, key, theme] of [["prop-layout-label-color", "controlLabelColor", THEME_LABEL_COLOUR], ["prop-layout-value-color", "controlValueColor", THEME_VALUE_COLOUR]] as const) {
      bindColour(this.host, id, (colour) => { layout[key] = colour; }, () => {
        delete layout[key];
        return theme;
      });
    }
    // An emptied field removes the setting, so the layout falls back to the original default.
    for (const [id, key] of [["prop-layout-label-size", "controlLabelFontSize"], ["prop-layout-value-size", "controlValueFontSize"], ["prop-layout-label-width", "controlLabelMaxWidth"]] as const) {
      bindOptionalNumber(id, (value) => {
        if (value === undefined) delete layout[key];
        else layout[key] = value;
        this.host.changed();
      });
    }
    const fontInput = input("prop-layout-font");
    fontInput?.addEventListener("change", () => {
      const font = fontInput.value.trim();
      if (font) layout.controlFontFamily = font;
      else delete layout.controlFontFamily;
      this.host.changed();
    });
  }

  /** Fit to Panel: a scaling block only while it holds something, so an untouched layout keeps none. */
  private bindScaling(layout: EffectLayout): void {
    const update = (change: (scaling: LayoutScaling) => void) => {
      const next = { ...(layout.scaling ?? {}) };
      change(next);
      for (const key of Object.keys(next) as (keyof typeof next)[]) {
        if (next[key] === undefined) delete next[key];
      }
      if (Object.keys(next).length) layout.scaling = next;
      else delete layout.scaling;
      this.host.changed();
    };
    bindSelect("prop-scaling-mode", (value) => update((next) => { next.mode = value === "fit" || value === "fixed" ? value : undefined; }));
    bindSelect("prop-scaling-align", (value) => update((next) => { next.align = value === "start" ? "start" : undefined; }));
    bindOptionalNumber("prop-scaling-max", (value) => update((next) => { next.maxScale = value; }));
    bindOptionalNumber("prop-scaling-min", (value) => update((next) => { next.minScale = value; }));
  }

  renderBackgroundProperties(layerIndex: number): void {
    const layout = this.host.getLayout();
    const sidebarContent = this.host.getSidebarContent();
    const bg = layout?.backgrounds.find((candidate) => candidate.layerIndex === layerIndex);
    if (!sidebarContent || !bg) return;

    let value = "";
    if (bg.type === "color") {
      value = colourRow({ id: "prop-bg-color", label: tr("layouts.color"), value: colorInputValue(bg.value, NEW_BACKGROUND.color) });
    } else if (bg.type === "gradient") {
      value = row(tr("common.gradient"), `<input type="text" id="prop-bg-gradient" value="${escapeHtml(bg.value)}" placeholder="${trHtml("layouts.linearGradient")}">`);
    } else {
      value = row(tr("common.image"), `<select id="prop-bg-image-select">${this.host.renderImageOptionsHtml("background", bg.value)}</select>`);
    }

    sidebarContent.innerHTML = group(tr("layouts.backgroundLayer", { layerIndex: layerIndex + 1 }),
      selectRow("prop-bg-type", tr("layouts.type"), [["color", tr("layouts.solidColor")], ["gradient", tr("common.gradient")], ["image", tr("common.image")]], bg.type) + value)
      + (bg.type === "image" ? group(tr("layouts.sizePosition"),
        selectRow("prop-bg-size", tr("layouts.sizeMode"), [
          ["contain", tr("layouts.contain")], ["cover", tr("layouts.cover")], ["stretch", tr("layouts.stretch")], ["tile", tr("layouts.tile")], ["custom", tr("layouts.customScale")],
        ], bg.size || "contain")
        + (bg.size === "custom" ? percentRow("prop-bg-scale", tr("common.scale"), bg.scale || 1, 10, 300) : "")
        + numberRow({ id: "prop-bg-offset-x", label: tr("layouts.offsetX"), value: bg.offsetX || 0 })
        + numberRow({ id: "prop-bg-offset-y", label: tr("layouts.offsetY"), value: bg.offsetY || 0 })) : "")
      + group(tr("layouts.appearance"), percentRow("prop-bg-opacity", tr("layouts.opacity"), bg.opacity ?? 1, 0, 100))
      + removeButton("prop-delete-bg", tr("layouts.removeBackground"));

    this.bindBackground(bg);
  }

  private bindBackground(bg: LayoutBackground): void {
    const redraw = () => {
      this.host.changed();
      this.host.renderSidebar(); // The fields of the new type or size mode
    };
    const former = (type: LayoutBackground["type"]) => `${this.host.getLayout()?.layoutId ?? ""}/${bg.layerIndex}/${type}`;

    bindSelect("prop-bg-type", (value) => {
      const type = value as LayoutBackground["type"];
      this.formerValues.set(former(bg.type), bg.value);
      bg.type = type;
      bg.value = this.formerValues.get(former(type)) ?? NEW_BACKGROUND[type];
      redraw();
    });
    bindColour(this.host, "prop-bg-color", (colour) => { bg.value = colour; });
    const gradient = input("prop-bg-gradient");
    gradient?.addEventListener("change", () => {
      bg.value = gradient.value.trim() || NEW_BACKGROUND.gradient;
      showValue(gradient, bg.value);
      this.host.changed();
    });
    bindSelect("prop-bg-size", (value) => {
      bg.size = value as LayoutBackground["size"];
      if (bg.size === "custom" && bg.scale === undefined) bg.scale = 1;
      redraw();
    });
    bindPercent("prop-bg-scale", (scale) => {
      bg.scale = scale;
      this.host.changed();
    });
    for (const [id, key] of [["prop-bg-offset-x", "offsetX"], ["prop-bg-offset-y", "offsetY"]] as const) {
      bindNumber(id, (value) => {
        bg[key] = Math.round(value);
        this.host.changed();
      });
    }
    bindPercent("prop-bg-opacity", (opacity) => {
      bg.opacity = opacity;
      this.host.changed();
    });
    const image = select("prop-bg-image-select");
    image?.addEventListener("change", () => {
      bg.value = image.value;
      this.host.changed();
    });
    document.getElementById("prop-delete-bg")?.addEventListener("click", () => this.host.removeSelected());
  }
}
