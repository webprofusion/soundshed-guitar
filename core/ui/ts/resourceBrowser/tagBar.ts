/** Counting tags, whatever their capitals and spacing. */

export interface TagCountEntry {
  tag: string;
  count: number;
}

export function normalizeTagKey(tag: string): string {
  return tag.trim().replace(/\s+/g, " ").toLowerCase();
}

/** Counts tags across items, preserving the first encountered casing per normalized key. */
export function countTags(tagLists: Iterable<string[]>): TagCountEntry[] {
  const byNorm = new Map<string, TagCountEntry>();
  for (const list of tagLists) {
    const seenInItem = new Set<string>();
    for (const raw of list) {
      const trimmed = raw.trim();
      const norm = normalizeTagKey(trimmed);
      if (!norm || seenInItem.has(norm)) continue;
      seenInItem.add(norm);
      const existing = byNorm.get(norm);
      if (existing) {
        existing.count += 1;
      } else {
        byNorm.set(norm, { tag: trimmed, count: 1 });
      }
    }
  }
  return Array.from(byNorm.values()).sort((a, b) => {
    if (b.count !== a.count) return b.count - a.count;
    return a.tag.localeCompare(b.tag, undefined, { sensitivity: "base" });
  });
}
