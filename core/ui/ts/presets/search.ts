/**
 * What a preset search looks in. No uiState, and the same answer in all three UIs
 * (data/logic-cases.json, presetSearch).
 */

export interface PresetSearchText {
  name?: string;
  description?: string;
  tags?: readonly string[];
  /** The preset's folder and those it is in, as shown on its row. */
  folder?: string;
  /** The names of its effects and of the models and IRs they play. */
  contents?: readonly string[];
}

/** The words of a search. Each must be found, in any order. */
export function presetSearchWords(query: string): string[] {
  return query.toLowerCase().split(/\s+/).filter(Boolean);
}

/** Whether every word is somewhere in the preset, not all of them in one place. */
export function presetMatchesSearch(text: PresetSearchText, words: readonly string[]): boolean {
  // Joined by a line break, which no word holds, so a word cannot match across two of them.
  const all = [text.name, text.description, text.folder, ...(text.tags ?? []), ...(text.contents ?? [])].join("\n").toLowerCase();
  return words.every((word) => all.includes(word));
}

/** By preset id, as the engine last sent them. Kept off the preset itself, which is sent back on a save. */
const contentsById = new Map<string, readonly string[]>();

export function notePresetContents(presetId: string, contents: unknown): void {
  if (Array.isArray(contents)) {
    contentsById.set(presetId, contents.filter((name): name is string => typeof name === "string"));
  }
}

export function getPresetContents(presetId: string): readonly string[] {
  return contentsById.get(presetId) ?? [];
}
