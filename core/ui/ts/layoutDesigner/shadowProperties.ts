/**
 * The designer's settings for generated control shadows (layoutShadows.ts): the layout's light,
 * in the canvas panel's Shadows group, and each knob's or toggle's Cast Shadow switch.
 */

import { CONTROL_SHADOW_DEFAULTS, usableControlShadow } from "../layoutShadows.js";
import type { EffectLayout, LayoutControl, LayoutControlShadow } from "../layoutTypes.js";
import { escapeHtml } from "../utils.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";
import { tr, trHtml } from "../i18n.js";

const DIRECTIONS: ReadonlyArray<[number, string]> = [
  [0, tr("layouts.top")], [45, tr("layouts.topRight")], [90, tr("common.right")], [135, tr("layouts.bottomRight")],
  [180, tr("layouts.bottom")], [225, tr("layouts.bottomLeft")], [270, tr("common.left")], [315, tr("layouts.topLeft")],
];

function numberRow(id: string, label: string, value: number, min: number, max: number, step: number, title: string): string {
  return `
        <div class="layout-property-row">
          <span class="layout-property-label">${escapeHtml(label)}</span>
          <div class="layout-property-input">
            <input type="number" id="${escapeHtml(id)}" min="${min}" max="${max}" step="${step}" value="${value}" title="${escapeHtml(title)}">
          </div>
        </div>`;
}

/** The canvas panel's Shadows group: on or off, then where the light is and how the shadows look. */
export function renderShadowGroup(layout: EffectLayout): string {
  const light = usableControlShadow(layout.controlShadow);
  let rows = `
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.castShadows")}</span>
          <div class="layout-property-input">
            <input type="checkbox" id="prop-shadow-on" ${light ? "checked" : ""} title="${trHtml("layouts.knobsAndTogglesCastShadows")}">
          </div>
        </div>`;
  if (light) {
    const angle = Math.round(light.angle);
    const options = DIRECTIONS.some(([value]) => value === angle) ? DIRECTIONS : [...DIRECTIONS, [angle, `${angle}°`] as [number, string]];
    rows += `
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.lightFrom")}</span>
          <div class="layout-property-input">
            <select id="prop-shadow-angle" title="${trHtml("layouts.whereTheLightComesFrom")}">
              ${options.map(([value, label]) => `<option value="${value}" ${value === angle ? "selected" : ""}>${escapeHtml(label)}</option>`).join("")}
            </select>
          </div>
        </div>`
      + numberRow("prop-shadow-elevation", tr("layouts.lightHeight"), Math.round(light.elevation), 15, 80, 5, tr("layouts.howHighTheLightIs"))
      + numberRow("prop-shadow-softness", tr("layouts.softness"), Math.round(light.softness * 100), 0, 100, 5, tr("layouts.howBlurredTheShadowsAre"))
      + numberRow("prop-shadow-opacity", tr("layouts.darkness"), Math.round(light.opacity * 100), 0, 100, 5, tr("layouts.howDarkTheShadowsAre"));
  }
  return `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("layouts.shadows")}</div>
        <div class="layout-property-hint">
          ${trHtml("layouts.eachKnobAndToggleStands")}
        </div>${rows}
      </div>`;
}

export function bindShadowGroup(layout: EffectLayout, host: LayoutPropertiesHost): void {
  const edit = (change: (light: LayoutControlShadow) => void) => {
    host.pushSidebarUndoOnce();
    layout.controlShadow ??= {};
    change(layout.controlShadow);
    host.renderCanvas();
  };
  const toggle = document.getElementById("prop-shadow-on") as HTMLInputElement | null;
  toggle?.addEventListener("change", () => {
    host.pushSidebarUndoOnce();
    if (toggle.checked) layout.controlShadow = { ...CONTROL_SHADOW_DEFAULTS };
    else delete layout.controlShadow;
    host.renderCanvas();
    host.renderSidebar();
  });
  const angle = document.getElementById("prop-shadow-angle") as HTMLSelectElement | null;
  angle?.addEventListener("change", () => edit((light) => { light.angle = Number(angle.value); }));
  const onNumber = (id: string, min: number, max: number, apply: (light: LayoutControlShadow, value: number) => void) => {
    const input = document.getElementById(id) as HTMLInputElement | null;
    input?.addEventListener("change", () => {
      const value = parseFloat(input.value);
      if (!Number.isFinite(value)) return;
      edit((light) => apply(light, Math.max(min, Math.min(max, value))));
    });
  };
  onNumber("prop-shadow-elevation", 15, 80, (light, value) => { light.elevation = value; });
  onNumber("prop-shadow-softness", 0, 100, (light, value) => { light.softness = value / 100; });
  onNumber("prop-shadow-opacity", 0, 100, (light, value) => { light.opacity = value / 100; });
}

/** Whether `control` is drawn as a knob or a toggle, the controls that cast shadows. */
function castsShadows(control: LayoutControl, isResourceControl: boolean): boolean {
  return !isResourceControl && control.type !== "slider";
}

/** A knob's or toggle's Cast Shadow switch, when the layout casts shadows. */
export function renderControlShadowRow(control: LayoutControl, layout: EffectLayout, isResourceControl: boolean): string {
  if (!usableControlShadow(layout.controlShadow) || !castsShadows(control, isResourceControl)) return "";
  return `
      <div class="layout-property-group">
        <div class="layout-property-group-title">${trHtml("common.shadow")}</div>
        <div class="layout-property-row">
          <span class="layout-property-label">${trHtml("layouts.castShadow")}</span>
          <div class="layout-property-input">
            <input type="checkbox" id="prop-cast-shadow" ${control.style?.castShadow !== false ? "checked" : ""} title="${trHtml("layouts.castAShadowFromThe")}">
          </div>
        </div>
      </div>`;
}

export function bindControlShadowRow(control: LayoutControl, host: LayoutPropertiesHost): void {
  const check = document.getElementById("prop-cast-shadow") as HTMLInputElement | null;
  check?.addEventListener("change", () => {
    host.pushSidebarUndoOnce();
    control.style ??= {};
    if (check.checked) delete control.style.castShadow;
    else control.style.castShadow = false;
    host.renderCanvas();
  });
}
