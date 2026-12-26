/**
 * Which tags a preset list offers as filters. No DOM and no uiState, and the same answer in all
 * three UIs (data/logic-cases.json, presetTagFilter).
 */

import type { Preset } from "../types.js";
import { presetNameCollator } from "./sorting.js";

const NOTHING_CHOSEN: ReadonlySet<string> = new Set<string>();

/**
 * The tags worth offering, each with how many presets it finds together with the ones already chosen:
 * those that find any, and the chosen ones, which must be there to be turned off. In name order.
 * `presets` are the folder's, before any tag or search has narrowed them.
 */
export function offeredPresetTags(presets: ReadonlyArray<Pick<Preset, "tags">>, chosen: ReadonlySet<string> = NOTHING_CHOSEN): Array<{ tag: string; count: number }> {
  const counts = new Map(Array.from(chosen, (tag) => [tag, 0]));
  for (const preset of presets) {
    const tags = new Set((preset.tags ?? []).filter((tag) => typeof tag === "string" && tag.trim()));
    if (Array.from(chosen).every((tag) => tags.has(tag))) {
      tags.forEach((tag) => counts.set(tag, (counts.get(tag) ?? 0) + 1));
    }
  }
  return Array.from(counts, ([tag, count]) => ({ tag, count })).sort((left, right) => presetNameCollator.compare(left.tag, right.tag));
}
