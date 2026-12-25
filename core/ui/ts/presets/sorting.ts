import type { Preset } from "../types.js";
export const presetNameCollator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

/** The "All presets" pseudo-folder: every preset, in no folder of its own. */
export const PRESET_FOLDER_ALL_ID = "__all__";

export const PRESET_FOLDER_FAVORITES_ID = "__favorites__";

export const PRESET_FOLDER_RECENTS_ID = "__recents__";

export function comparePresetNames(left: Preset, right: Preset): number {
  const leftName = left.name?.trim() || left.id;
  const rightName = right.name?.trim() || right.id;
  const nameComparison = presetNameCollator.compare(leftName, rightName);
  if (nameComparison !== 0) {
    return nameComparison;
  }
  return presetNameCollator.compare(left.id, right.id);
}

export function sortPresetsAlphabetically(presets: Preset[]): Preset[] {
  return [...presets].sort(comparePresetNames);
}

/** The order of the preset lists, kept in the setting presets.sort. */
export type PresetSort = "name" | "rating";

export function normalizePresetSort(value: unknown): PresetSort {
  return value === "rating" ? "rating" : "name";
}

/**
 * The presets in the order the lists show them. "rating" puts the highest rated first and the unrated
 * last, by name within a rating. `keepOrder` is for Recents, whose order is the point of the folder.
 */
export function sortPresets(presets: Preset[], sort: PresetSort, getRating: (presetId: string) => number | null, keepOrder = false): Preset[] {
  if (sort === "rating") {
    const byName = sortPresetsAlphabetically(presets);
    const ratings = new Map(byName.map((preset) => [preset.id, getRating(preset.id) ?? 0]));
    // Array.sort is stable, so presets with the same rating keep their name order.
    return byName.sort((left, right) => (ratings.get(right.id) ?? 0) - (ratings.get(left.id) ?? 0));
  }
  return keepOrder ? presets.slice() : sortPresetsAlphabetically(presets);
}
