/**
 * Compact, frequency-sorted tag filter bar shared across:
 *   - Tones → Resource Library
 *   - Tones → Local Folders
 *   - Effect Resource Picker (Library & Folder tabs)
 *
 * Active tags are pinned at the front with a remove × cue; remaining tags are
 * ordered by frequency (most used first) and capped cleanly with a "+N more" /
 * "Manage Tags…" trigger so libraries with 200+ tags never push the list off-screen.
 */

import { truncateTagLabel } from "../settings/libraryData.js";
import { escapeHtml } from "../utils.js";
import { tr, trHtml } from "../i18n.js";

export interface TagCountEntry {
  tag: string;
  count: number;
}

export interface CompactTagBarOptions {
  /** Tag counts (already sorted by frequency desc, or will be sorted). */
  tagCounts: TagCountEntry[];
  /** Currently active filter tags. */
  activeTags: Set<string>;
  /** Max inactive chips to display inline before showing "+N more". */
  maxInline?: number;
  /** Whether to show the "Manage Tags…" button. */
  showManageButton?: boolean;
  /** Label shown when there are no tags at all (empty hides the bar). */
  emptyMessage?: string;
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

export function renderCompactTagBar(bar: HTMLElement | null, options: CompactTagBarOptions): void {
  if (!bar) return;

  const { tagCounts, activeTags, maxInline = 14, showManageButton = true, emptyMessage = "" } = options;

  const activeNorms = new Map<string, string>();
  for (const tag of activeTags) {
    const norm = normalizeTagKey(tag);
    if (norm) activeNorms.set(norm, tag);
  }

  const countByNorm = new Map<string, TagCountEntry>();
  for (const entry of tagCounts) {
    const norm = normalizeTagKey(entry.tag);
    if (norm && !countByNorm.has(norm)) {
      countByNorm.set(norm, entry);
    }
  }

  if (countByNorm.size === 0 && activeNorms.size === 0) {
    if (emptyMessage) {
      bar.innerHTML = `<span class="results-empty">${escapeHtml(emptyMessage)}</span>`;
      bar.classList.add("is-active");
    } else {
      bar.innerHTML = "";
      bar.classList.remove("is-active");
    }
    return;
  }

  const activeChips: string[] = Array.from(activeNorms.entries())
    .map(([norm, tag]) => {
      const entry = countByNorm.get(norm);
      return { tag, label: entry?.tag ?? tag, entry };
    })
    .sort((a, b) => a.label.localeCompare(b.label, undefined, { sensitivity: "base" }))
    .map(({ tag, label, entry }) => {
      const countHtml = entry ? `<span class="tag-chip-count">${entry.count}</span>` : "";
      return `<button class="preset-tag-filter-chip active" type="button" data-tag="${escapeHtml(tag)}" title="${trHtml("library.clickToRemoveFilter", { label: escapeHtml(label) })}">${escapeHtml(truncateTagLabel(label))}${countHtml}<span class="tag-chip-remove" aria-hidden="true">×</span></button>`;
    });

  const inactive = tagCounts
    .filter((entry) => !activeNorms.has(normalizeTagKey(entry.tag)))
    .sort((a, b) => a.tag.localeCompare(b.tag, undefined, { sensitivity: "base" }));
  const shownInactive = inactive.slice(0, maxInline);
  const hiddenCount = Math.max(0, inactive.length - shownInactive.length);

  const inactiveChips = shownInactive.map((entry) => {
    const safeTag = escapeHtml(entry.tag);
    return `<button class="preset-tag-filter-chip" type="button" data-tag="${safeTag}" title="${safeTag} (${entry.count})">${escapeHtml(truncateTagLabel(entry.tag))}<span class="tag-chip-count">${entry.count}</span></button>`;
  });

  const parts: string[] = [
    `<button class="preset-tag-filter-chip${activeNorms.size === 0 ? " active" : ""}" type="button" data-tag="">${trHtml("common.allTags2")}</button>`,
    ...activeChips,
    ...inactiveChips,
  ];

  if (hiddenCount > 0) {
    parts.push(
      `<button class="preset-tag-filter-chip tag-chip-more" type="button" data-tag="__manage__" title="${trHtml("library.browseFilterRenameMergeOr")}">${trHtml("library.more2", { hiddenCount })}</button>`,
    );
  }

  if (activeNorms.size > 0) {
    parts.push(
      `<button class="preset-tag-filter-chip" type="button" data-tag="__clear__">${trHtml("common.clear")}</button>`,
    );
  }

  if (showManageButton) {
    parts.push(
      `<button class="preset-tag-filter-chip tag-chip-manage" type="button" data-tag="__manage__" title="${trHtml("library.searchRenameMergeOrDelete")}">${trHtml("library.manageTags2")}</button>`,
    );
  }

  bar.innerHTML = parts.join("");
  bar.classList.add("is-active");
  fitTagBarToOneRow(bar, hiddenCount);
}

/**
 * Keeps the bar to one row at any width: tags that would wrap are folded into the
 * "+N more…" chip, least used first, so "Manage Tags…" never ends up alone on a second line.
 */
function fitTagBarToOneRow(bar: HTMLElement, hiddenCount: number): void {
  const first = bar.firstElementChild as HTMLElement | null;
  if (!first || !bar.offsetParent) return; // not laid out (hidden tab): nothing to measure
  const wraps = (): boolean => (bar.lastElementChild as HTMLElement).offsetTop > first.offsetTop;
  const foldable = Array.from(bar.querySelectorAll<HTMLElement>(".preset-tag-filter-chip:not(.active)"))
    .filter((chip) => Boolean(chip.dataset.tag) && !chip.dataset.tag?.startsWith("__"));
  let more = bar.querySelector<HTMLElement>(".tag-chip-more");
  let hidden = hiddenCount;
  while (foldable.length > 1 && wraps()) {
    const dropped = foldable.pop() as HTMLElement;
    if (!more) {
      more = document.createElement("button");
      more.className = "preset-tag-filter-chip tag-chip-more";
      more.setAttribute("type", "button");
      more.dataset.tag = "__manage__";
      more.title = tr("library.browseFilterRenameMergeOr");
      dropped.after(more);
    }
    dropped.remove();
    hidden += 1;
    more.textContent = tr("library.more2", { hiddenCount: hidden });
  }
}
