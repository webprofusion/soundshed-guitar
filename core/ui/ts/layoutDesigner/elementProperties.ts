/**
 * The properties of the three things placed on a layout: a control bound to a parameter (or a
 * model or IR), a text label, and a rectangle.
 */

import { tr, trHtml } from "../i18n.js";
import { withLayoutKnobImage } from "../layoutControlImages.js";
import { colorInputValue, resolveControlTextColors } from "../layoutRenderer.js";
import type { KnobStylePreset, LabelPosition, LayoutControl, LayoutRectangleOverlay, LayoutTextLabel } from "../layoutTypes.js";
import { escapeHtml } from "../utils.js";
import { bindAlignGroup, renderAlignGroup } from "./alignTools.js";
import { bindColour, colourRow } from "./colourField.js";
import { bindControlImageGroup, bindOverlayImageGroup, renderControlImageGroup, renderOverlayImageGroup } from "./controlImageProperties.js";
import { bindWidthRow, renderWidthRow } from "./controlWidth.js";
import { isMissingControl } from "./elements.js";
import { bindCheck, bindNumber, bindOptionalNumber, bindPercent, bindPosition, bindSelect, checkRow, group, input, numberRow, pairRow, percentRow, positionRow, removeButton, row, select, selectRow, showValue } from "./fields.js";
import { MIN_RECTANGLE_SIZE } from "./geometry.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";
import { bindControlShadowRow, renderControlShadowRow } from "./shadowProperties.js";

/** What a new text label and rectangle start with. */
export const DEFAULT_LABEL_FONT_SIZE = 14;
export const DEFAULT_LABEL_COLOUR = "#ffffff";
export const NEW_RECTANGLE_STYLE = {
  backgroundColor: "#000000",
  backgroundOpacity: 0.25,
  borderColor: "#ffffff",
  borderWidth: 1,
  borderRadius: 0,
} as const;

/** The eight typefaces offered by name; any other can be typed in. */
const FONTS: ReadonlyArray<readonly [family: string, name: string]> = [
  ["Arial, sans-serif", "Arial"],
  ["'Helvetica Neue', Helvetica, sans-serif", "Helvetica"],
  ["'Segoe UI', Tahoma, sans-serif", "Segoe UI"],
  ["Georgia, serif", "Georgia"],
  ["'Times New Roman', Times, serif", tr("layouts.timesNewRoman")],
  ["'Courier New', Courier, monospace", "Courier New"],
  ["Impact, sans-serif", tr("layouts.impact")],
  ["'Comic Sans MS', cursive", tr("layouts.comicSans")],
];
const OTHER_FONT = "other";

export class ElementProperties {
  constructor(private readonly host: LayoutPropertiesHost) {}

  renderControlProperties(paramKey: string): void {
    const layout = this.host.getLayout();
    const sidebarContent = this.host.getSidebarContent();
    const control = layout?.controls.find((candidate) => candidate.paramKey === paramKey);
    if (!sidebarContent || !layout || !control) return;

    const isResource = this.host.isResourceControl(control);
    const names = { paramDefs: this.host.getParamDefs(), resources: this.host.getResourceCandidates() };
    const resource = isResource ? names.resources.find((candidate) => candidate.controlKey === paramKey) : undefined;
    const binding = isResource
      ? `${resource?.displayName || paramKey} (${resource?.resourceType || "resource"})`
      : names.paramDefs.find((def) => def.key === paramKey)?.name || paramKey;
    const style = control.style ?? {};
    // What the control is drawn with, the layout's own colours included.
    const colours = resolveControlTextColors(layout, control);
    // Whether this knob draws the layout's knob image while it has none of its own.
    const takesLayoutKnob = withLayoutKnobImage({ ...style, knobImage: undefined }, layout.knobImage)?.knobImage !== undefined;
    const reset = (shown: boolean, title: string) => ({ label: tr("common.default"), title, shown });

    const basics = row(tr("layouts.binding"), escapeHtml(binding))
      + (isMissingControl(control, names) ? `
        <div class="layout-property-hint is-warning">${trHtml("layouts.thisEffectHasNoSuch")}</div>` : "")
      + (isResource
        ? selectRow("prop-control-type", tr("layouts.type"), [["dropdown", tr("common.dropdown")]], "dropdown")
        : selectRow("prop-control-type", tr("layouts.type"), [["knob", tr("common.knob")], ["toggle", tr("common.toggle")], ["slider", tr("common.slider")]], control.type))
      + positionRow("prop-pos", control.position)
      + (isResource ? renderWidthRow(control) : "");

    const labels = checkRow("prop-hide-label", tr("layouts.hideLabel"), style.hideLabel === true)
      + row(tr("layouts.override"), `<input type="text" id="prop-label-override" value="${escapeHtml(control.labelOverride || "")}" placeholder="${escapeHtml(binding)}">`)
      + selectRow("prop-label-position", tr("common.position"), [["top", tr("layouts.top")], ["bottom", tr("layouts.bottom")], ["left", tr("common.left")], ["right", tr("common.right")], ["none", tr("layouts.hidden")]], style.labelPosition ?? "top")
      + colourRow({ id: "prop-label-color", label: tr("layouts.color"), value: colorInputValue(colours.label, "#ffffff"), reset: reset(Boolean(style.labelColor), tr("layouts.useTheLayoutsDefaultLabel")) })
      + numberRow({ id: "prop-label-size", label: tr("common.size"), value: style.labelFontSize, min: 6, max: 96, placeholder: String(layout.controlLabelFontSize ?? 10), title: tr("layouts.labelTextSizePxEmpty") });
    const values = isResource ? "" : numberRow({ id: "prop-value-size", label: tr("layouts.valueSize"), value: style.valueFontSize, min: 6, max: 96, placeholder: String(layout.controlValueFontSize ?? 9), title: tr("layouts.valueTextSizePxEmpty") })
      + checkRow("prop-show-value", tr("layouts.showValue"), style.showValue !== false)
      + colourRow({ id: "prop-value-color", label: tr("layouts.valueColor"), value: colorInputValue(colours.value, "#a0a0a0"), reset: reset(Boolean(style.valueColor), tr("layouts.useTheLayoutsDefaultValue")) });

    const isKnob = !isResource && control.type !== "toggle" && control.type !== "slider";
    const knobStyle = !isKnob ? "" : group(tr("common.style"),
      selectRow("prop-knob-style", tr("layouts.knobStyle"), [["default", tr("common.default")], ["pedal", tr("common.pedal")], ["amp", tr("common.amp")], ["minimal", tr("layouts.minimal")], ["custom", tr("layouts.customImage")]], style.knobStyle ?? "default")
      + numberRow({ id: "prop-knob-diameter", label: tr("layouts.diameter"), value: style.knobDiameter, min: 16, max: 512, placeholder: "38", title: tr("layouts.knobSizeInPxEmpty") })
      + (style.knobStyle === "custom" ? row(tr("common.image"), `<select id="prop-knob-image-select">${this.host.renderImageOptionsHtml("knob", style.knobImageId)}</select>`) : ""));

    sidebarContent.innerHTML = group(tr("common.control"), basics)
      + group(tr("common.label"), labels + values)
      + renderAlignGroup()
      + knobStyle
      + renderControlImageGroup(control, isResource, (purpose, selected) => this.host.renderImageOptionsHtml(purpose, selected), takesLayoutKnob)
      + renderControlShadowRow(control, layout, isResource)
      + removeButton("prop-delete-control", tr("layouts.removeFromLayout"));

    this.bindControl(control);
    if (isResource) bindWidthRow(this.host, control);
    bindControlImageGroup(control, this.host);
    bindControlShadowRow(control, this.host);
  }

  private bindControl(control: LayoutControl): void {
    const { host } = this;
    const edit = (change: (style: NonNullable<LayoutControl["style"]>) => void) => {
      control.style ??= {};
      change(control.style);
      host.changed();
    };
    bindSelect("prop-control-type", (value) => {
      control.type = value as LayoutControl["type"];
      host.changed();
      host.renderSidebar();
    });
    bindPosition(host, "prop-pos", control.position);
    bindAlignGroup(host, () => control.position, (to) => Object.assign(control.position, to));
    bindCheck("prop-hide-label", (checked) => edit((style) => { style.hideLabel = checked; }));
    const override = input("prop-label-override");
    override?.addEventListener("change", () => {
      control.labelOverride = override.value.trim() || undefined;
      host.changed();
    });
    bindSelect("prop-label-position", (value) => edit((style) => { style.labelPosition = value as LabelPosition; }));
    bindCheck("prop-show-value", (checked) => edit((style) => { style.showValue = checked; }));

    // Emptied or handed back, the control's own setting goes and the layout's applies again.
    for (const [id, key, name, fallback] of [["prop-label-color", "labelColor", "label", "#ffffff"], ["prop-value-color", "valueColor", "value", "#a0a0a0"]] as const) {
      bindColour(host, id, (colour) => { (control.style ??= {})[key] = colour; }, () => {
        delete control.style?.[key];
        const layout = host.getLayout();
        return colorInputValue(layout ? resolveControlTextColors(layout, control)[name] : undefined, fallback);
      });
    }
    for (const [id, key] of [["prop-label-size", "labelFontSize"], ["prop-value-size", "valueFontSize"]] as const) {
      bindOptionalNumber(id, (value) => edit((style) => {
        if (value === undefined) delete style[key];
        else style[key] = value;
      }));
    }
    bindOptionalNumber("prop-knob-diameter", (value) => edit((style) => {
      if (value === undefined) delete style.knobDiameter;
      else style.knobDiameter = value;
    }));
    bindSelect("prop-knob-style", (value) => {
      edit((style) => { style.knobStyle = value as KnobStylePreset; });
      host.renderSidebar(); // Shows or hides the custom image
    });
    const knobImage = select("prop-knob-image-select");
    knobImage?.addEventListener("change", () => edit((style) => { style.knobImageId = knobImage.value || undefined; }));
    document.getElementById("prop-delete-control")?.addEventListener("click", () => host.removeSelected());
  }

  renderLabelProperties(labelId: string): void {
    const sidebarContent = this.host.getSidebarContent();
    const label = this.host.getLayout()?.textLabels.find((candidate) => candidate.id === labelId);
    if (!sidebarContent || !label) return;

    const family = label.fontFamily ?? "";
    const known = family === "" || FONTS.some(([value]) => value === family);
    sidebarContent.innerHTML = group(tr("common.textLabel"),
      row(tr("layouts.text"), `<input type="text" id="prop-label-text" value="${escapeHtml(label.text)}">`)
      + positionRow("prop-label-pos", label.position))
      + renderAlignGroup()
      + group(tr("common.style"),
        selectRow("prop-label-font", tr("layouts.font"), [["", tr("common.default")], ...FONTS, [OTHER_FONT, tr("common.other")]], known ? family : OTHER_FONT)
        + `<div id="prop-label-font-other" ${known ? "hidden" : ""}>${row("", `<input type="text" id="prop-label-font-name" value="${known ? "" : escapeHtml(family)}" title="${trHtml("layouts.cssFontFamilyForControl")}" aria-label="${trHtml("layouts.font")}">`)}</div>`
        + numberRow({ id: "prop-label-font-size", label: tr("layouts.fontSize"), value: label.fontSize, min: 4, max: 200 })
        + selectRow("prop-label-weight", tr("layouts.weight"), [["normal", tr("layouts.normal")], ["600", tr("layouts.semibold")], ["bold", tr("layouts.bold")]], label.fontWeight ?? "normal")
        + colourRow({ id: "prop-label-color", label: tr("layouts.color"), value: colorInputValue(label.color, DEFAULT_LABEL_COLOUR) })
        + selectRow("prop-label-align", tr("layouts.align"), [["left", tr("common.left")], ["center", tr("layouts.center")], ["right", tr("common.right")]], label.textAlign ?? "left"))
      + removeButton("prop-delete-label", tr("layouts.deleteLabel"));
    this.bindLabel(label);
  }

  private bindLabel(label: LayoutTextLabel): void {
    const { host } = this;
    const text = input("prop-label-text");
    text?.addEventListener("change", () => {
      label.text = text.value.trim() ? text.value : tr("common.label");
      showValue(text, label.text);
      host.changed();
    });
    bindPosition(host, "prop-label-pos", label.position);
    bindAlignGroup(host, () => label.position, (to) => Object.assign(label.position, to));
    const fontName = input("prop-label-font-name");
    bindSelect("prop-label-font", (value) => {
      const other = value === OTHER_FONT;
      const otherRow = document.getElementById("prop-label-font-other");
      if (otherRow) otherRow.hidden = !other;
      if (other) {
        fontName?.focus();
        return; // Nothing changes until a name is typed
      }
      label.fontFamily = value || undefined;
      host.changed();
    });
    fontName?.addEventListener("change", () => {
      label.fontFamily = fontName.value.trim() || undefined;
      host.changed();
    });
    bindNumber("prop-label-font-size", (value) => {
      label.fontSize = value;
      host.changed();
    });
    bindSelect("prop-label-weight", (value) => {
      label.fontWeight = value as LayoutTextLabel["fontWeight"];
      host.changed();
    });
    bindColour(host, "prop-label-color", (colour) => { label.color = colour; });
    bindSelect("prop-label-align", (value) => {
      label.textAlign = value as LayoutTextLabel["textAlign"];
      host.changed();
    });
    document.getElementById("prop-delete-label")?.addEventListener("click", () => host.removeSelected());
  }

  renderOverlayProperties(overlayId: string): void {
    const sidebarContent = this.host.getSidebarContent();
    const overlay = (this.host.getLayout()?.overlays ?? []).find((candidate) => candidate.id === overlayId);
    if (!sidebarContent || !overlay) return;

    const style = { ...NEW_RECTANGLE_STYLE, ...overlay.style };
    sidebarContent.innerHTML = group(tr("layouts.rectangle2"),
      selectRow("prop-overlay-visibility-mode", tr("layouts.visible"), [["always", tr("layouts.always")], ["enabled", tr("layouts.whenEnabled")], ["bypassed", tr("layouts.whenBypassed")]], overlay.style?.visibilityMode ?? "always")
      + row(tr("layouts.onClick"), `<label class="layout-inline-check"><input type="checkbox" id="prop-overlay-toggle-bypass" ${overlay.style?.toggleBypassOnClick === true ? "checked" : ""}> ${trHtml("layouts.toggleBypass")}</label>`)
      + positionRow("prop-overlay", overlay.position)
      + pairRow(tr("common.size"),
        { id: "prop-overlay-width", label: "W", value: overlay.size.width, min: MIN_RECTANGLE_SIZE },
        { id: "prop-overlay-height", label: "H", value: overlay.size.height, min: MIN_RECTANGLE_SIZE }))
      + renderAlignGroup()
      + group(tr("layouts.appearance"),
        colourRow({ id: "prop-overlay-bg-color", label: tr("layouts.fill"), value: colorInputValue(style.backgroundColor, NEW_RECTANGLE_STYLE.backgroundColor) })
        + percentRow("prop-overlay-bg-opacity", tr("layouts.fillOpacity"), style.backgroundOpacity, 0, 100)
        + colourRow({ id: "prop-overlay-border-color", label: tr("layouts.border"), value: colorInputValue(style.borderColor, NEW_RECTANGLE_STYLE.borderColor) })
        + numberRow({ id: "prop-overlay-border-width", label: tr("layouts.borderWidth"), value: style.borderWidth, min: 0, max: 40 })
        + numberRow({ id: "prop-overlay-border-radius", label: tr("layouts.radius"), value: style.borderRadius, min: 0, max: 500 }))
      + renderOverlayImageGroup(overlay, (purpose, selected) => this.host.renderImageOptionsHtml(purpose, selected))
      + removeButton("prop-delete-overlay", tr("layouts.deleteRectangle"));
    this.bindOverlay(overlay);
    bindOverlayImageGroup(overlay, this.host);
  }

  private bindOverlay(overlay: LayoutRectangleOverlay): void {
    const { host } = this;
    const edit = (change: (style: NonNullable<LayoutRectangleOverlay["style"]>) => void) => {
      overlay.style ??= {};
      change(overlay.style);
      host.changed();
    };
    bindSelect("prop-overlay-visibility-mode", (value) => edit((style) => { style.visibilityMode = value as typeof style.visibilityMode; }));
    bindCheck("prop-overlay-toggle-bypass", (checked) => edit((style) => { style.toggleBypassOnClick = checked; }));
    bindPosition(host, "prop-overlay", overlay.position);
    bindAlignGroup(host, () => overlay.position, (to) => Object.assign(overlay.position, to));
    for (const [side, axis] of [["width", "x"], ["height", "y"]] as const) {
      const id = `prop-overlay-${side}`;
      bindNumber(id, (value) => {
        // Used as typed, up to the layout's edge; one already past it can stay that size.
        const room = (host.getLayout()?.dimensions[side] ?? Infinity) - overlay.position[axis];
        overlay.size[side] = Math.max(MIN_RECTANGLE_SIZE, Math.min(value, Math.max(room, overlay.size[side])));
        showValue(input(id)!, String(overlay.size[side]));
        host.changed();
      });
    }
    bindColour(host, "prop-overlay-bg-color", (colour) => { (overlay.style ??= {}).backgroundColor = colour; });
    bindPercent("prop-overlay-bg-opacity", (opacity) => edit((style) => { style.backgroundOpacity = opacity; }));
    bindColour(host, "prop-overlay-border-color", (colour) => { (overlay.style ??= {}).borderColor = colour; });
    bindNumber("prop-overlay-border-width", (value) => edit((style) => { style.borderWidth = value; }));
    bindNumber("prop-overlay-border-radius", (value) => edit((style) => { style.borderRadius = value; }));
    document.getElementById("prop-delete-overlay")?.addEventListener("click", () => host.removeSelected());
  }
}
