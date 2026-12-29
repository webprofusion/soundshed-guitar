/**
 * One bar of controls over each Tones and Jam page while the window is phone-sized
 * (compactMode.ts's isCompactPhone). pageBar/bar.ts says what a bar is; tones.ts and jam.ts what is on
 * each.
 */

import { isCompactPhone } from "./compactMode.js";
import { openPageBar } from "./pageBar/bar.js";
import { JAM_BARS } from "./pageBar/jam.js";
import { TONES_BARS } from "./pageBar/tones.js";
import { closePopupMenu } from "./popupMenu.js";

let open: Array<{ close(): void }> | null = null;

function syncPageBars(): void {
  if (isCompactPhone() === (open !== null)) return;
  // A panel that is open holds controls of the page: they go back first.
  closePopupMenu();
  if (open) {
    open.forEach((bar) => bar.close());
    open = null;
    return;
  }
  open = [...TONES_BARS, ...JAM_BARS].flatMap((spec) => openPageBar(spec) ?? []);
}

/** Call once the page and the density are set up. */
export function initPageBars(): void {
  window.addEventListener("densityChanged", syncPageBars);
  syncPageBars();
}
