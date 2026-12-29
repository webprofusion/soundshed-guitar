/**
 * The settings of the standard controls' block, on a layout that is a backdrop behind the
 * effect's own controls: which of them are drawn, the box they stay in, and how they are scaled.
 */

import { tr, trHtml } from "../i18n.js";
import { usableControlsArea } from "../layoutControlsArea.js";
import { bindAlignGroup, renderAlignGroup } from "./alignTools.js";
import { elementPosition, setElementPosition } from "./elements.js";
import { bindCheck, bindNumber, bindOptionalNumber, checkRow, group, numberRow } from "./fields.js";
import type { LayoutPropertiesHost } from "./propertiesHost.js";

export const CONTROLS_SCALE_LIMITS = { min: 0.1, max: 3 };

export function renderDefaultControlsProperties(host: LayoutPropertiesHost): void {
  const layout = host.getLayout();
  const sidebar = host.getSidebarContent();
  if (!sidebar || !layout) return;
  const offset = layout.defaultControlsOffset ?? { x: 0, y: 0 };
  const scale = layout.defaultControlsScale ?? { x: 1, y: 1 };
  const area = usableControlsArea(layout.defaultControlsArea);

  sidebar.innerHTML = group(tr("common.standardControls"), `
        <div class="layout-property-hint">${trHtml("layouts.drawnByTheEffectPage")}</div>`
      + checkRow("prop-dc-main-only", tr("layouts.mainTabOnly"), layout.defaultControlsMainOnly === true, tr("layouts.showOnlyTheMainTabs"))
      + checkRow("prop-dc-panels", tr("layouts.groupPanels"), layout.defaultControlsPanels !== false, tr("layouts.drawEachGroupsHeadingAnd")))
    + group(tr("common.position"), numberRow({ id: "prop-dc-offset-x", label: tr("layouts.leftPx"), value: offset.x })
      + numberRow({ id: "prop-dc-offset-y", label: tr("layouts.topPx"), value: offset.y })
      + numberRow({ id: "prop-dc-area-w", label: tr("layouts.widthPx"), value: area?.width, min: 1, placeholder: tr("layouts.canvas"), title: tr("layouts.widthOfTheBoxThe") })
      + numberRow({ id: "prop-dc-area-h", label: tr("layouts.heightPx"), value: area?.height, min: 1, placeholder: tr("common.any"), title: tr("layouts.heightTheControlsShrinkTo") })
      + `
        <div class="layout-property-row">
          <button type="button" class="btn btn-secondary btn-sm" id="prop-dc-area-fill" title="${trHtml("layouts.sizeTheBoxToThe")}">${trHtml("layouts.fitToCanvas")}</button>
          ${area ? `<button type="button" class="btn btn-secondary btn-sm" id="prop-dc-area-clear" title="${trHtml("layouts.letTheControlsWrapAt")}">${trHtml("common.clear")}</button>` : ""}
        </div>
        <div class="layout-property-hint">${trHtml("layouts.theBoxTheControlsStay")}</div>`)
    + renderAlignGroup()
    + group(tr("common.scale"), numberRow({ id: "prop-dc-scale-x", label: tr("layouts.scaleX"), value: scale.x, ...CONTROLS_SCALE_LIMITS, step: 0.05 })
      + numberRow({ id: "prop-dc-scale-y", label: tr("layouts.scaleY"), value: scale.y, ...CONTROLS_SCALE_LIMITS, step: 0.05 })
      + `
        <div class="layout-property-row">
          <button type="button" class="btn btn-secondary btn-sm" id="prop-dc-scale-reset">${trHtml("layouts.resetTo11")}</button>
        </div>`);

  const redraw = () => {
    host.changed();
    host.renderSidebar();
  };
  // Each is stored only when it differs from what the panel draws by default.
  bindCheck("prop-dc-main-only", (checked) => {
    if (checked) layout.defaultControlsMainOnly = true;
    else delete layout.defaultControlsMainOnly;
    host.changed();
  });
  bindCheck("prop-dc-panels", (checked) => {
    if (checked) delete layout.defaultControlsPanels;
    else layout.defaultControlsPanels = false;
    host.changed();
  });

  for (const axis of ["x", "y"] as const) {
    bindNumber(`prop-dc-offset-${axis}`, (value) => {
      layout.defaultControlsOffset = { ...(layout.defaultControlsOffset ?? { x: 0, y: 0 }), [axis]: Math.round(value) };
      host.changed();
    });
    bindNumber(`prop-dc-scale-${axis}`, (value) => {
      layout.defaultControlsScale = { ...(layout.defaultControlsScale ?? { x: 1, y: 1 }), [axis]: value };
      host.changed();
    });
  }
  document.getElementById("prop-dc-scale-reset")?.addEventListener("click", () => {
    layout.defaultControlsScale = { x: 1, y: 1 };
    redraw();
  });

  // The box: one side alone takes the other from the space left on the layout; emptying either clears it.
  const at = () => layout.defaultControlsOffset ?? { x: 0, y: 0 };
  const spaceLeft = () => ({
    width: Math.max(1, layout.dimensions.width - at().x),
    height: Math.max(1, layout.dimensions.height - at().y),
  });
  for (const [id, side] of [["prop-dc-area-w", "width"], ["prop-dc-area-h", "height"]] as const) {
    bindOptionalNumber(id, (value) => {
      if (value === undefined) delete layout.defaultControlsArea;
      else layout.defaultControlsArea = { ...(usableControlsArea(layout.defaultControlsArea) ?? spaceLeft()), [side]: Math.round(value) };
      redraw(); // The other size and the Clear button
    });
  }
  document.getElementById("prop-dc-area-fill")?.addEventListener("click", () => {
    layout.defaultControlsArea = {
      width: Math.max(1, layout.dimensions.width - 2 * at().x),
      height: Math.max(1, layout.dimensions.height - 2 * at().y),
    };
    redraw();
  });
  document.getElementById("prop-dc-area-clear")?.addEventListener("click", () => {
    delete layout.defaultControlsArea;
    redraw();
  });
  const block = { type: "defaultControls" } as const;
  bindAlignGroup(host, () => elementPosition(layout, block)!, (to) => setElementPosition(layout, block, to));
}
