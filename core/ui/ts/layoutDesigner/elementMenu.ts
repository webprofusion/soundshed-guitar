/** The menu of what can be done with an element, or with an empty part of the surface. */

import { tr } from "../i18n.js";
import type { EffectLayout } from "../layoutTypes.js";
import type { PopupMenuItem } from "../popupMenu.js";
import { canRestack } from "./elements.js";
import type { SelectedElement } from "./types.js";

export type ElementAction = "cut" | "copy" | "paste" | "duplicate" | "forward" | "backward" | "delete" | "add";

/** The items for `element`; what does not apply to it is left out. */
export function elementMenuItems(layout: EffectLayout, element: SelectedElement, canPaste: boolean): PopupMenuItem[] {
  const paste: PopupMenuItem = { id: "paste", label: tr("layouts.paste"), hint: "Ctrl+V", disabled: !canPaste };
  if (!element) return [paste, { id: "add", label: tr("layouts.add"), separator: true }];

  const items: PopupMenuItem[] = [];
  const copies = element.type === "control" || element.type === "label" || element.type === "overlay";
  if (copies) {
    items.push({ id: "cut", label: tr("layouts.cut"), hint: "Ctrl+X" }, { id: "copy", label: tr("common.copy2"), hint: "Ctrl+C" });
  }
  items.push(paste);
  // A control is on the layout once, so it has no second copy.
  if (copies && element.type !== "control") items.push({ id: "duplicate", label: tr("common.duplicate"), hint: "Ctrl+D" });
  const restack: PopupMenuItem[] = [];
  if (canRestack(layout, element, true)) restack.push({ id: "forward", label: tr("layouts.bringForward"), hint: "]" });
  if (canRestack(layout, element, false)) restack.push({ id: "backward", label: tr("layouts.sendBackward"), hint: "[" });
  if (restack.length) restack[0].separator = true;
  items.push(...restack);
  if (element.type !== "defaultControls") items.push({ id: "delete", label: tr("common.delete"), hint: "Del", danger: true, separator: true });
  return items;
}
