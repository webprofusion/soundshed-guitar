/**
 * The name a copy starts with: "Crunch" beside a "Crunch" is "Crunch 2".
 * The same rule as SuggestPresetCopyName (core/src/uiclient/PresetBrowse); logic-cases.json holds both to it.
 */
export function suggestPresetCopyName(name: string, taken: readonly string[]): string {
  const names = new Set(taken.map((other) => other.trim().toLowerCase()));
  let base = name.trim();
  if (!base || !names.has(base.toLowerCase())) return base;

  // "Crunch 2" beside a "Crunch" is that one's copy, so the next is "Crunch 3". On its own the
  // number is part of the name ("JCM 800").
  const stem = /^(.*) \d+$/.exec(base)?.[1]?.trim();
  if (stem && names.has(stem.toLowerCase())) base = stem;

  for (let number = 2; ; number += 1) {
    const candidate = `${base} ${number}`;
    if (!names.has(candidate.toLowerCase())) return candidate;
  }
}
