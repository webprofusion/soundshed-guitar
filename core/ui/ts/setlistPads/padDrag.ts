/**
 * The Performance tab's setlist pads, dragged: a pad with a preset dropped on another trades
 * presets with it. (The Tones setlist builder's pads move instead: tonesPanel/setlistBuilder.ts.)
 */

import { TOUCH_DRAG_HOLD_MS, beginPointerDrag, type PointerDragTarget } from "../pointerDrag.js";
import { findPresetName, getActiveSetlist, swapSetlistPads } from "./actions.js";
import { slotPresetId } from "./model.js";

const PAD_WRAP_SELECTOR = ".performance-setlist-pad-wrap[data-slot-index]";

/** A pad a dragged pad can land on, its index read when the pointer reached it. */
interface PadDropTarget extends PointerDragTarget {
  index: number;
}

/** A press on the pads: on one with a preset it may turn into a drag. Bound to the view's root. */
export function beginSetlistPadDrag(event: PointerEvent): void {
  const root = event.currentTarget as HTMLElement;
  const pressed = event.target instanceof Element ? event.target : null;
  const wrap = pressed?.closest<HTMLElement>(PAD_WRAP_SELECTOR);
  // The save button is held, not dragged.
  if (!wrap || !root.contains(wrap) || pressed?.closest(".performance-pad-assign-btn")) {
    return;
  }
  const from = Number(wrap.dataset.slotIndex);
  const setlist = getActiveSetlist();
  const presetId = slotPresetId(setlist, from);
  // The pad's own button, not the wrap: the press captures the pointer to it, and the click of a
  // plain press goes to whatever holds the capture.
  const button = wrap.querySelector<HTMLElement>(".performance-setlist-pad");
  if (!presetId || !button) {
    return;
  }
  beginPointerDrag<PadDropTarget>(event, {
    source: button,
    sourceSelector: ".performance-setlist-pad",
    // As a preset dragged from the library: its name by the pointer, and the pads outlined.
    previewClass: "preset-drag-preview",
    bodyClass: "preset-dragging",
    buildPreview: () => {
      const preview = document.createElement("div");
      preview.textContent = findPresetName(presetId);
      return preview;
    },
    touchHoldMs: TOUCH_DRAG_HOLD_MS,
    resolveTarget: (moveEvent) => {
      const element = document.elementFromPoint(moveEvent.clientX, moveEvent.clientY)?.closest<HTMLElement>(PAD_WRAP_SELECTOR);
      const index = Number(element?.dataset.slotIndex);
      return element && root.contains(element) && index !== from ? { element, index } : null;
    },
    setTargetHighlight: (target, highlighted) => target.element.classList.toggle("drag-over", highlighted),
    // After the release, as presets/drag.ts explains: the swap redraws the pads.
    onDrop: (target) => {
      if (target) {
        const to = target.index;
        window.setTimeout(() => {
          // A footswitch can change the setlist during the drag.
          if (getActiveSetlist()?.id === setlist?.id) {
            swapSetlistPads(from, to);
          }
        }, 0);
      }
    },
  });
}
