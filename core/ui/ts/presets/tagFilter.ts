/**
 * Which tags a preset list offers as filters. No DOM and no uiState, and the same answer in all
 * three UIs (data/logic-cases.json, presetTagFilter).
 */

import type { Preset } from "../types.js";
import { presetNameCollator } from "./sorting.js";

const NOTHING_CHOSEN: ReadonlySet<string> = new Set<string>();

/**
 * The tags worth a button: those that still find something together with the ones already chosen,
 * and the chosen ones themselves, which must be there to be turned off. In name order.
 * `presets` are the folder's, before any tag or search has narrowed them.
 */
export function offeredPresetTags(presets: ReadonlyArray<Pick<Preset, "tags">>, chosen: ReadonlySet<string> = NOTHING_CHOSEN): string[] {
  const offered = new Set(chosen);
  for (const preset of presets) {
    const tags = (preset.tags ?? []).filter((tag) => typeof tag === "string" && tag.trim());
    if (Array.from(chosen).every((tag) => tags.includes(tag))) {
      tags.forEach((tag) => offered.add(tag));
    }
  }
  return Array.from(offered).sort((left, right) => presetNameCollator.compare(left, right));
}
