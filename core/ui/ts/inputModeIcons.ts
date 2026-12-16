import { uiIcon, type UiIconName } from "./uiIcon.js";

/**
 * Routing icons for the input modes, drawn the same way so they read as a set: the two inputs
 * on the left (filled when the mode uses them), the chain as a box in the middle, and the two
 * sides leaving on the right. Wider than tall (30 x 20), so the box and the curves stay
 * legible at the trigger's 24 x 16.
 *
 * - Mono: the input runs into one small box, which splits to both sides.
 * - Stereo: two lanes through one tall box, a single chain carrying both sides.
 * - Dual mono: two lanes, each through a box of its own, kept apart.
 *
 * Static markup, so it is safe to assign to innerHTML.
 */

export type InputModeIconName = "mono1" | "mono2" | "monoSum" | "stereo" | "dualMono" | "mono";

const ICONS: Record<InputModeIconName, UiIconName> = {
  mono1: "ui-im-mono1",
  mono2: "ui-im-mono2",
  monoSum: "ui-im-monoSum",
  stereo: "ui-im-stereo",
  dualMono: "ui-im-dualMono",
  // One input and no choice of which: a DAW's mono track.
  mono: "ui-im-mono",
};

export function inputModeIcon(name: InputModeIconName): string {
  return uiIcon(ICONS[name]);
}
