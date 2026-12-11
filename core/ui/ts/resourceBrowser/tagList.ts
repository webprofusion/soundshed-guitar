/**
 * The one reader of a list of tags somebody typed or pasted: split on commas, semicolons and
 * new lines; trim; drop empties; keep the first spelling of each tag, whatever its case. The
 * native UI reads a typed list the same way.
 */

export function parseTagList(raw: string): string[] {
  const seen = new Set<string>();
  const tags: string[] = [];
  for (const part of raw.split(/[,;\r\n]+/)) {
    const tag = part.trim().replace(/\s+/g, " ");
    const key = tag.toLowerCase();
    if (!tag || seen.has(key)) continue;
    seen.add(key);
    tags.push(tag);
  }
  return tags;
}

/** `tags` with each one kept once, whatever its case; the first spelling wins. */
export function uniqueTags(tags: Iterable<string>): string[] {
  return parseTagList(Array.from(tags).join("\n"));
}

/** Whether `tags` holds `tag`, whatever its case. */
export function hasTag(tags: Iterable<string>, tag: string): boolean {
  const key = tag.trim().toLowerCase();
  for (const candidate of tags) {
    if (candidate.trim().toLowerCase() === key) return true;
  }
  return false;
}
