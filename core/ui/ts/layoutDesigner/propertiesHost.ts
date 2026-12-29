/**
 * What the properties panels need from the layout designer around them.
 *
 * The designer builds this as an object of closures rather than passing itself,
 * so the members the panels use stay private to `LayoutDesignerModal`.
 *
 * A panel changes the layout and then calls `changed()`, which records the undo step and draws
 * the layout again. The step is named after the selected element and the field being used, so a
 * run of changes to one property is one step and two properties are two.
 */

import type { LayoutImageCategory } from "../layoutImageCategories.js";
import type { EffectLayout, LayoutControl } from "../layoutTypes.js";
import type { ParameterDef } from "../presetV2.js";
import type { Size } from "./geometry.js";
import type { LayoutResourceCandidate } from "./types.js";

export interface LayoutPropertiesHost {
  /** The layout being edited. Null before one is opened. */
  getLayout(): EffectLayout | null;
  /** The parameters the effect exposes, which a control can be bound to. */
  getParamDefs(): ParameterDef[];
  /** Resources the effect can point a control at (models, IRs). */
  getResourceCandidates(): LayoutResourceCandidate[];
  /** The panel these render into. */
  getSidebarContent(): HTMLElement | null;

  /** The layout was changed: records the step and draws it again. */
  changed(): void;
  /** Draws the panel again, for a change that adds or removes fields. */
  renderSidebar(): void;
  /** Keeps what follows one undo step until `releaseStep`: a colour picker that stays open. */
  holdStep(): void;
  releaseStep(): void;
  /** Takes the selected element off the layout. */
  removeSelected(): void;
  /** The size the selected element is drawn at. */
  getDrawnSize(): Size;

  /** The <option> list of images already in this layout's library. */
  renderImageOptionsHtml(purpose: LayoutImageCategory, selectedImageId?: string): string;
  /** Whether this control picks a resource rather than driving a parameter. */
  isResourceControl(control: LayoutControl): boolean;
}
