/**
 * Suggested tags: what a model or IR could be tagged with, worked out from what is already
 * known about it. Nothing is applied until a suggestion is clicked.
 *
 * In order of confidence: tags its pack-mates already carry, the user's own tags that its
 * name spells out, its tone type and gear, a speaker layout in its name ("4x12"), and a few
 * voicing words. The native UI makes the same suggestions (LibraryManager's SuggestTags).
 */

import { uiState } from "../state.js";
import type { LibraryResource } from "../types.js";
import { getResourceTags } from "./helpers.js";
import { libraryPackOf } from "./libraryPacks.js";
import { normalizeTagKey } from "./tagBar.js";
import type { TagPillController } from "./tagPillInput.js";
import { tr } from "../i18n.js";

export interface TagSuggestionSubject {
  name: string;
  gear?: string;
  toneType?: string;
  /** The folder a file sits in, which often names the amp or the pack. */
  folder?: string;
  tags: string[];
}

const VOICINGS: Array<[tag: string, pattern: RegExp]> = [
  ["clean", / clean /],
  ["crunch", / crunch /],
  ["high gain", / (high|hi) gain | higain /],
  ["lead", / lead /],
  ["rhythm", / rhythm /],
  ["boost", / boost(ed)? /],
  ["fuzz", / fuzz /],
  ["acoustic", / acoustic /],
  ["stereo", / stereo /],
];

const SPEAKER_LAYOUT = / ([1248]) ?x ?(8|10|12|15) /;
const MAX_GEAR_TAG_LENGTH = 32;

/**
 * Gear (or a tone type) a capture was never given: a "…-make …-model" left as it came, a
 * "…-Null" filled in by an uploader, or a word for nothing.
 */
export function isPlaceholderGear(gear: string): boolean {
  const words = asWords(gear);
  return (
    (words.includes(" make ") && words.includes(" model ")) ||
    words.includes(" null ") ||
    [" unknown ", " n a ", " none ", " other "].includes(words)
  );
}

/** Lower case, each run of anything but letters and digits as one space, padded to match whole words. */
function asWords(text: string): string {
  return ` ${text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim()} `;
}

export function suggestTags(
  subject: TagSuggestionSubject,
  knownTags: string[],
  siblingTags: string[][] = [],
  limit = 6,
): string[] {
  const have = new Set(subject.tags.map(normalizeTagKey));
  const text = asWords([subject.name, subject.gear ?? "", subject.toneType ?? "", subject.folder ?? ""].join(" "));
  const spelling = new Map<string, string>();
  const scores = new Map<string, number>();

  const offer = (tag: string, score: number): void => {
    const key = normalizeTagKey(tag);
    if (!key || have.has(key)) return;
    if (!spelling.has(key)) spelling.set(key, tag.trim());
    if ((scores.get(key) ?? 0) < score) scores.set(key, score);
  };

  // The library's spelling of a tag wins over one made up here.
  for (const tag of knownTags) {
    const key = normalizeTagKey(tag);
    if (key && !spelling.has(key)) spelling.set(key, tag.trim());
  }

  const siblingCounts = new Map<string, number>();
  for (const tags of siblingTags) {
    for (const key of new Set(tags.map(normalizeTagKey))) {
      siblingCounts.set(key, (siblingCounts.get(key) ?? 0) + 1);
    }
  }
  for (const tags of siblingTags) {
    for (const tag of tags) offer(tag, 1000 + (siblingCounts.get(normalizeTagKey(tag)) ?? 0));
  }

  for (const tag of knownTags) {
    const spelled = asWords(tag);
    if (spelled.length >= 4 && text.includes(spelled)) offer(tag, 500 + spelled.length);
  }

  if (subject.toneType?.trim() && !isPlaceholderGear(subject.toneType)) offer(subject.toneType, 300);
  const gear = subject.gear?.trim() ?? "";
  if (gear && gear.length <= MAX_GEAR_TAG_LENGTH && !isPlaceholderGear(gear)) offer(gear, 200);

  const layout = SPEAKER_LAYOUT.exec(text);
  if (layout) offer(`${layout[1]}x${layout[2]}`, 100);

  VOICINGS.forEach(([tag, pattern], index) => {
    if (pattern.test(text)) offer(tag, 50 - index);
  });

  return [...scores.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, limit)
    .map(([key]) => spelling.get(key) ?? key);
}

/** For several items at once: what suits the most of them comes first. */
export function suggestTagsForMany(subjects: TagSuggestionSubject[], knownTags: string[], limit = 6): string[] {
  const counts = new Map<string, { tag: string; count: number; order: number }>();
  for (const subject of subjects) {
    for (const tag of suggestTags(subject, knownTags, [], 12)) {
      const key = normalizeTagKey(tag);
      const entry = counts.get(key);
      if (entry) entry.count += 1;
      else counts.set(key, { tag, count: 1, order: counts.size });
    }
  }
  return [...counts.values()]
    .sort((a, b) => b.count - a.count || a.order - b.order)
    .slice(0, limit)
    .map((entry) => entry.tag);
}

function gearOf(resource: LibraryResource): string {
  const metadata = resource.metadata ?? {};
  return [metadata.gearMake, metadata.gearModel].map((part) => (part ?? "").trim()).filter(Boolean).join(" ");
}

export function tagSubjectForResource(resource: LibraryResource, tags = getResourceTags(resource)): TagSuggestionSubject {
  return {
    name: resource.name?.trim() || resource.id,
    gear: gearOf(resource),
    toneType: resource.metadata?.toneType,
    tags,
  };
}

function allLibraryResources(): LibraryResource[] {
  return [...(uiState.resourceLibrary.nam ?? []), ...(uiState.resourceLibrary.ir ?? [])];
}

function knownLibraryTags(): string[] {
  const seen = new Map<string, string>();
  for (const resource of allLibraryResources()) {
    for (const tag of getResourceTags(resource)) {
      const key = normalizeTagKey(tag);
      if (key && !seen.has(key)) seen.set(key, tag);
    }
  }
  return [...seen.values()];
}

/**
 * Suggestions for the item being edited: a library entry by id, with its pack-mates' tags, or
 * a file in a folder, known only by its name and where it is.
 */
export function suggestTagsForEdit(options: {
  resourceId: string;
  resourceType: string;
  name: string;
  tags: string[];
  folderPath?: string;
}): string[] {
  const known = knownLibraryTags();
  const resource = options.resourceId
    ? (uiState.resourceLibrary[options.resourceType] ?? []).find((r) => r.id === options.resourceId)
    : undefined;
  if (!resource) {
    const folder = (options.folderPath ?? "").split(/[\\/]/).slice(-2, -1)[0] ?? "";
    return suggestTags({ name: options.name, folder, tags: options.tags }, known);
  }
  const packKey = libraryPackOf(resource)?.key;
  const siblings = packKey
    ? allLibraryResources().filter((r) => r !== resource && libraryPackOf(r)?.key === packKey).map((r) => getResourceTags(r))
    : [];
  return suggestTags({ ...tagSubjectForResource(resource, options.tags), name: options.name }, known, siblings);
}

export function suggestTagsForResources(resources: LibraryResource[]): string[] {
  return suggestTagsForMany(resources.map((r) => tagSubjectForResource(r)), knownLibraryTags());
}

/**
 * Draws the suggestions as a row of chips after `anchor`; a click moves one into the tag box.
 * Called again for the next item, it replaces the row, and with none it takes the row away.
 */
export function showTagSuggestions(pill: TagPillController, anchor: HTMLElement, suggestions: string[]): void {
  const parent = anchor.parentElement;
  if (!parent) return;
  let row = parent.querySelector<HTMLElement>(":scope > .tag-suggest-row");
  if (!suggestions.length) {
    row?.remove();
    return;
  }
  if (!row) {
    row = document.createElement("div");
    row.className = "tag-suggest-row";
    anchor.after(row);
  }

  const label = document.createElement("span");
  label.className = "tag-suggest-label";
  label.textContent = tr("common.suggested");
  row.replaceChildren(label);
  for (const tag of suggestions) {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "tag-suggest-chip";
    chip.dataset.suggestedTag = tag;
    chip.title = tr("library.addTheTag", { tag });
    chip.textContent = `+ ${tag}`;
    row.appendChild(chip);
  }

  const shown = row;
  shown.onclick = (event) => {
    const chip = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-suggested-tag]");
    if (!chip) return;
    pill.setTags([...pill.getTags(), chip.dataset.suggestedTag ?? ""]);
    chip.remove();
    if (!shown.querySelector("[data-suggested-tag]")) shown.remove();
  };
}
