import { uiIcon, type UiIconName } from "./uiIcon.js";

/**
 * Pictures for picker choices, by the name an effect gives in a parameter's labelInfo (see
 * enumPicker.ts). The EQ's band types are their response curves. The pickups are drawn as a set,
 * looking down on the guitar's top: the cover, then the pole pieces that tell one from another at
 * a glance.
 *
 * - Single coil: a narrow rounded bar with one row of six poles.
 * - P-90: a wider "soapbar" with one row of poles.
 * - Humbucker: two coils side by side, a row of poles on each.
 * - Active: a closed cover with no poles showing, and a bolt for the battery.
 * - Other: a dashed outline with no detail.
 * - Custom: an outline with its winding drawn through it, for a pickup built from its parts.
 *
 * Wider than tall (32 x 20), like the pickups themselves. Static markup, so it is safe to assign
 * to innerHTML.
 */

const ICONS: Record<string, UiIconName> = {
  "pickup-single": "ui-pickup-single",
  "pickup-p90": "ui-pickup-p90",
  "pickup-humbucker": "ui-pickup-humbucker",
  "pickup-active": "ui-pickup-active",
  "pickup-other": "ui-pickup-other",
  "pickup-custom": "ui-pickup-custom",
  "eq-bell": "ui-eq-bell",
  "eq-low-shelf": "ui-eq-low-shelf",
  "eq-high-shelf": "ui-eq-high-shelf",
  "eq-low-cut": "ui-eq-low-cut",
  "eq-high-cut": "ui-eq-high-cut",
  "eq-notch": "ui-eq-notch",
};

/** The named picture, or a plain outline for a name this table does not know. */
export function pickerIcon(name: string | undefined): string {
  return uiIcon(ICONS[name ?? ""] ?? "ui-pickup-other");
}
