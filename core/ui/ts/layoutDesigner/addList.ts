/**
 * Everything that can be put on the layout: the controls not on it yet, and the decoration. Shown
 * down the designer's left side, or as a flyout or a tab where there is less room.
 */

import { tr } from "../i18n.js";
import {
  DEFAULT_LAYOUT_DIMENSIONS, createEmptyLayout, generateLabelId, generateOverlayId, layoutGridSize, nextFreeBackgroundLayer, snapToGrid,
} from "../layoutTypes.js";
import type { EffectLayout, LayoutBackground, LayoutControl } from "../layoutTypes.js";
import { isToggleParam } from "../parameterControlMarkup.js";
import type { ParameterDef } from "../presetV2.js";
import { uiIcon, type UiIconName } from "../uiIcon.js";
import { escapeHtml } from "../utils.js";
import { NEW_BACKGROUND } from "./canvasProperties.js";
import { DEFAULT_LABEL_COLOUR, DEFAULT_LABEL_FONT_SIZE, NEW_RECTANGLE_STYLE } from "./elementProperties.js";
import type { ElementNames, LayoutElement } from "./elements.js";
import { centredSpot, freeSpot, type Box, type Point, type Size } from "./geometry.js";
import type { LayoutResourceCandidate } from "./types.js";

/** About a knob's size with its name and value; a switch is no bigger. */
const CONTROL_SIZE: Size = { width: 80, height: 72 };
const SELECTOR_SIZE: Size = { width: 180, height: 36 };
/** The room a selector takes, with its name over it. */
const SELECTOR_ROOM: Size = { width: 180, height: 64 };
const LABEL_SIZE: Size = { width: 80, height: 20 };
const RECTANGLE_SIZE: Size = { width: 160, height: 100 };
const FOOTSWITCH_SIZE = 64;

export type AddChoice =
  | { type: "param" | "slot"; key: string }
  | { type: "all" | "label" | "rectangle" | "footswitch" | "background" | "backgroundImage" };

/** Where things can go: what is on the layout already, and the middle of what is in view. */
export interface AddPlaces {
  taken: Box[];
  viewCentre: Point;
}

function unplaced(layout: EffectLayout, names: ElementNames): { slots: LayoutResourceCandidate[]; params: ParameterDef[] } {
  const used = new Set(layout.controls.map((control) => control.paramKey));
  return {
    slots: names.resources.filter((slot) => !used.has(slot.controlKey)),
    params: names.paramDefs.filter((param) => !used.has(param.key)),
  };
}

function rowHtml(id: string, name: string, kind: string, options: { icon?: UiIconName; disabled?: boolean; accent?: boolean } = {}): string {
  return `<button type="button" class="layout-add-item${options.accent ? " is-accent" : ""}" data-add="${escapeHtml(id)}"${options.disabled ? " disabled" : ""}>`
    + `${options.icon ? uiIcon(options.icon, { size: 16 }) : ""}<span class="layout-add-name">${escapeHtml(name)}</span>${kind ? `<span class="layout-add-kind">${escapeHtml(kind)}</span>` : ""}</button>`;
}

export function addListHtml(layout: EffectLayout, names: ElementNames): string {
  const { slots, params } = unplaced(layout, names);
  const remaining = slots.length + params.length;
  const note = (text: string) => `<div class="layout-add-note">${escapeHtml(text)}</div>`;
  const controls = layout.useDefaultControls ? note(tr("layouts.theStandardControlsStayOn"))
    : remaining === 0 ? note(tr("layouts.everyControlIsPlaced"))
      : [
        remaining > 1 ? rowHtml("all", tr("layouts.allRemainingControls", { remaining }), "", { icon: "ui-plus", accent: true }) : "",
        ...slots.map((slot) => rowHtml(`slot:${slot.controlKey}`, slot.displayName, tr("common.slot"))),
        ...params.map((param) => rowHtml(`param:${param.key}`, param.name || param.key,
          isToggleParam(param) ? tr("layouts.switch") : param.advanced ? tr("common.advanced") : tr("common.knob"))),
      ].join("");
  const full = nextFreeBackgroundLayer(layout.backgrounds) === null;
  const fullNote = full ? tr("layouts.bothLayersUsed") : "";
  return `
    <div class="layout-layer-heading">${escapeHtml(tr("layouts.decoration"))}</div>
    ${rowHtml("label", tr("common.textLabel"), "", { icon: "ui-text" })}
    ${rowHtml("rectangle", tr("layouts.rectangle2"), "", { icon: "ui-add-rectangle" })}
    ${rowHtml("footswitch", tr("app.bypassFootswitch"), "", { icon: "ui-power" })}
    ${rowHtml("backgroundImage", tr("layouts.backgroundImage"), fullNote, { icon: "ui-image", disabled: full })}
    ${rowHtml("background", tr("layouts.background"), fullNote, { icon: "ui-add-background", disabled: full })}
    <div class="layout-layer-heading">${escapeHtml(tr("common.controls"))}</div>${controls}`;
}

/** The choice a press inside the list makes, and the row pressed. */
export function addChoiceOf(target: EventTarget | null): { choice: AddChoice; row: HTMLElement } | null {
  const row = target instanceof Element ? target.closest<HTMLButtonElement>("[data-add]") : null;
  if (!row || row.disabled) return null;
  const id = row.dataset.add ?? "";
  const keyed = id.match(/^(param|slot):(.*)$/s);
  return { row, choice: keyed ? { type: keyed[1] as "param" | "slot", key: keyed[2] } : { type: id } as AddChoice };
}

function paramControl(param: ParameterDef, position: Point): LayoutControl {
  return {
    paramKey: param.key,
    bindingType: "parameter",
    type: isToggleParam(param) ? "toggle" : "knob",
    position,
    style: { labelPosition: "top", showValue: true, valuePosition: "bottom", knobStyle: "default" },
  };
}

function slotControl(slot: LayoutResourceCandidate, position: Point): LayoutControl {
  return {
    paramKey: slot.controlKey,
    bindingType: "resource",
    type: "dropdown",
    resourceType: slot.resourceType,
    resourceIndex: slot.resourceIndex,
    exposedResourceId: slot.exposedResourceId,
    allowBrowseFile: slot.allowBrowseFile,
    position,
    size: { ...SELECTOR_SIZE },
    style: { labelPosition: "top", showValue: false, valuePosition: "bottom" },
    labelOverride: slot.displayName,
  };
}

/** Adds the next background layer; null when both are used. */
export function addBackground(layout: EffectLayout, layer: Pick<LayoutBackground, "type" | "value" | "size">): LayoutElement | null {
  const layerIndex = nextFreeBackgroundLayer(layout.backgrounds);
  if (layerIndex === null) return null;
  layout.backgrounds.push({ layerIndex, opacity: 1, ...layer });
  return { type: "background", layerIndex };
}

/** Puts what was chosen on the layout, and answers with what to select: nothing after "all". */
export function addToLayout(layout: EffectLayout, choice: AddChoice, names: ElementNames, places: AddPlaces): LayoutElement | null {
  const grid = layoutGridSize(layout);
  const taken = [...places.taken];
  const nextSpot = (size: Size): Point => {
    const spot = freeSpot(size, taken, layout.dimensions, grid);
    taken.push({ ...spot, ...size });
    return spot;
  };
  const rectangle = (size: Size, style: object): LayoutElement => {
    const id = generateOverlayId();
    layout.overlays ??= [];
    layout.overlays.push({
      id,
      position: centredSpot(places.viewCentre, size, layout.dimensions, grid),
      size: { ...size },
      style: { visibilityMode: "always", toggleBypassOnClick: false, ...NEW_RECTANGLE_STYLE, ...style },
    });
    return { type: "overlay", id };
  };

  switch (choice.type) {
    case "param":
    case "slot":
    case "all": {
      const key = "key" in choice ? choice.key : null;
      const { slots, params } = unplaced(layout, names);
      const wanted = (candidate: string) => key === null || key === candidate;
      slots.filter((slot) => wanted(slot.controlKey)).forEach((slot) => layout.controls.push(slotControl(slot, nextSpot(SELECTOR_ROOM))));
      params.filter((param) => wanted(param.key)).forEach((param) => layout.controls.push(paramControl(param, nextSpot(CONTROL_SIZE))));
      return key === null ? null : { type: "control", paramKey: key };
    }
    case "label": {
      const id = generateLabelId();
      layout.textLabels.push({
        id, text: tr("layouts.newLabel"), position: nextSpot(LABEL_SIZE), fontSize: DEFAULT_LABEL_FONT_SIZE, fontWeight: "normal", color: DEFAULT_LABEL_COLOUR, textAlign: "center",
      });
      return { type: "label", id };
    }
    case "rectangle": return rectangle(RECTANGLE_SIZE, {});
    case "footswitch": return rectangle({ width: FOOTSWITCH_SIZE, height: FOOTSWITCH_SIZE }, {
      toggleBypassOnClick: true, backgroundColor: "#ef4444", borderColor: "#ef4444", borderWidth: 1.5, borderRadius: FOOTSWITCH_SIZE / 2,
    });
    case "background": return addBackground(layout, { type: "color", value: NEW_BACKGROUND.color });
    case "backgroundImage": return null; // The picker adds it, once an image is chosen.
  }
}

/** The effect's name, numbered when another of its layouts has it. */
export function uniqueLayoutName(name: string, taken: readonly string[]): string {
  const used = new Set(taken.map((other) => other.trim().toLowerCase()));
  for (let number = 1; ; ++number) {
    const candidate = number === 1 ? name : `${name} ${number}`;
    if (!used.has(candidate.toLowerCase())) return candidate;
  }
}

/** What a new layout starts from: the effect's main parameters in rows of four. */
export function createDefaultLayout(effectType: string, paramDefs: ParameterDef[]): EffectLayout {
  const layout = createEmptyLayout(effectType);
  const main = paramDefs.filter((param) => !param.advanced);
  const shown = main.length ? main : paramDefs;
  const perRow = 4, spacing = 80, left = 40, top = 60;
  shown.forEach((param, index) => layout.controls.push(paramControl(param, {
    x: snapToGrid(left + (index % perRow) * spacing),
    y: snapToGrid(top + Math.floor(index / perRow) * spacing),
  })));
  const rows = Math.ceil(shown.length / perRow);
  layout.dimensions.height = Math.max(DEFAULT_LAYOUT_DIMENSIONS.height, snapToGrid(top + rows * spacing + 40));
  return layout;
}
