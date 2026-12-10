/**
 * Saved filters for the Resource Library: a search, its selects, the favourites switch and the
 * tag chips, kept under a name and brought back with one click.
 *
 * They live in the app setting "resources.savedFilters", one flat object per filter, so the
 * native UI shows the same ones (LibraryManager's SavedFilters reads the same shape).
 */

import { getAppSetting, updateAppSetting } from "../appSettingsStore.js";
import { showPrompt } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { normalizeTagKey } from "../resourceBrowser/tagBar.js";
import type { AppSettingValue } from "../types.js";
import { escapeHtml } from "../utils.js";

export const SAVED_LIBRARY_FILTERS_SETTING = "resources.savedFilters";
const MAX_SAVED_FILTERS = 24;
const MAX_NAME_LENGTH = 40;

export interface LibraryFilterState {
  query: string;
  type: string;
  category: string;
  architecture: string;
  creator: string;
  source: string;
  usage: string;
  sort: string;
  favoritesOnly: boolean;
  tags: string[];
}

export interface SavedLibraryFilter extends LibraryFilterState {
  name: string;
}

export const EMPTY_LIBRARY_FILTER: LibraryFilterState = {
  query: "",
  type: "all",
  category: "all",
  architecture: "all",
  creator: "all",
  source: "all",
  usage: "all",
  sort: "name",
  favoritesOnly: false,
  tags: [],
};

const SELECT_KEYS = ["type", "category", "architecture", "creator", "source", "usage"] as const;

/** Whether anything is narrowing the list. The sort order is not a filter. */
export function isLibraryFilterActive(filter: LibraryFilterState): boolean {
  return Boolean(filter.query.trim()) || filter.favoritesOnly || filter.tags.length > 0
    || SELECT_KEYS.some((key) => filter[key] !== "all");
}

/** The same search, selects, favourites switch and tags, whatever the sort order. */
export function sameLibraryFilter(a: LibraryFilterState, b: LibraryFilterState): boolean {
  const tagKey = (tags: string[]): string => [...new Set(tags.map(normalizeTagKey))].sort().join("\n");
  return a.query.trim().toLowerCase() === b.query.trim().toLowerCase()
    && a.favoritesOnly === b.favoritesOnly
    && SELECT_KEYS.every((key) => a[key] === b[key])
    && tagKey(a.tags) === tagKey(b.tags);
}

const TYPE_LABELS: Record<string, string> = { nam: "NAM", ir: "IRs" };
const USAGE_LABELS: Record<string, string> = { used: "In use", unused: "Unused", missing: "Missing file" };
const SOURCE_LABELS: Record<string, string> = { "built-in": "Built-in", local: "Local", tone3000: "Tone3000", imported: "Imported" };

/** What a filter keeps, in a few words: the name it is offered under, and a chip's tooltip. */
export function describeLibraryFilter(filter: LibraryFilterState): string {
  const parts = [
    filter.favoritesOnly ? "★" : "",
    filter.type !== "all" ? (TYPE_LABELS[filter.type] ?? filter.type) : "",
    filter.category !== "all" ? filter.category : "",
    filter.architecture !== "all" ? filter.architecture : "",
    filter.creator !== "all" ? `by ${filter.creator}` : "",
    filter.source !== "all" ? (SOURCE_LABELS[filter.source] ?? filter.source) : "",
    filter.usage !== "all" ? (USAGE_LABELS[filter.usage] ?? filter.usage) : "",
    ...filter.tags.map((tag) => `#${tag}`),
    filter.query.trim() ? `"${filter.query.trim()}"` : "",
  ].filter(Boolean);
  return parts.length ? parts.join(" ") : "Everything";
}

function asText(value: AppSettingValue | undefined, fallback: string): string {
  return typeof value === "string" && value.trim() ? value.trim() : fallback;
}

/** Reads the setting, dropping anything that is not a named filter. */
export function parseSavedLibraryFilters(raw: AppSettingValue | undefined): SavedLibraryFilter[] {
  if (!Array.isArray(raw)) return [];
  const filters: SavedLibraryFilter[] = [];
  for (const entry of raw) {
    if (!entry || typeof entry !== "object" || Array.isArray(entry)) continue;
    const name = asText(entry.name, "");
    if (!name) continue;
    filters.push({
      name,
      query: asText(entry.query, ""),
      type: asText(entry.type, "all"),
      category: asText(entry.category, "all"),
      architecture: asText(entry.architecture, "all"),
      creator: asText(entry.creator, "all"),
      source: asText(entry.source, "all"),
      usage: asText(entry.usage, "all"),
      sort: asText(entry.sort, "name"),
      favoritesOnly: entry.favoritesOnly === true,
      tags: Array.isArray(entry.tags) ? entry.tags.filter((t): t is string => typeof t === "string" && Boolean(t.trim())) : [],
    });
  }
  return filters.slice(0, MAX_SAVED_FILTERS);
}

/** `filters` with `filter` saved as `name`: in place of one of that name, otherwise at the end. */
export function withSavedLibraryFilter(
  filters: SavedLibraryFilter[],
  name: string,
  filter: LibraryFilterState,
): SavedLibraryFilter[] {
  const saved: SavedLibraryFilter = { ...filter, tags: [...filter.tags], query: filter.query.trim(), name: name.trim().slice(0, MAX_NAME_LENGTH) };
  const at = filters.findIndex((f) => f.name.toLowerCase() === saved.name.toLowerCase());
  const next = at >= 0 ? filters.map((f, i) => (i === at ? saved : f)) : [...filters, saved];
  return next.slice(-MAX_SAVED_FILTERS);
}

function readSaved(): SavedLibraryFilter[] {
  return parseSavedLibraryFilters(getAppSetting(SAVED_LIBRARY_FILTERS_SETTING));
}

function writeSaved(filters: SavedLibraryFilter[]): void {
  updateAppSetting(SAVED_LIBRARY_FILTERS_SETTING, filters.map((f) => ({ ...f })));
}

/** Sets a select to `value`, adding the option when the list has not been filled in yet. */
export function setSelectValue(select: HTMLSelectElement | null, value: string): void {
  if (!select) return;
  if (!Array.from(select.options).some((option) => option.value === value)) {
    select.add(new Option(value, value));
  }
  select.value = value;
}

/**
 * Draws the saved filters into `bar` and wires its clicks. Returns the function that redraws
 * it, to call whenever the filters on screen change.
 */
export function bindSavedFilterBar(
  bar: HTMLElement | null,
  read: () => LibraryFilterState,
  apply: (filter: LibraryFilterState) => void,
): () => void {
  if (!bar) return () => {};

  const refresh = (): void => {
    const saved = readSaved();
    const current = read();
    const active = isLibraryFilterActive(current);
    const matching = active ? saved.findIndex((f) => sameLibraryFilter(f, current)) : -1;
    bar.hidden = !saved.length && !active;
    if (bar.hidden) {
      bar.innerHTML = "";
      return;
    }
    const chips = saved.map((filter, index) => {
      const name = escapeHtml(filter.name);
      return `<span class="tones-saved-filter${index === matching ? " is-active" : ""}">`
        + `<button type="button" class="tones-saved-filter-apply" data-saved-filter="${index}" aria-pressed="${index === matching ? "true" : "false"}" title="${escapeHtml(describeLibraryFilter(filter))}">${name}</button>`
        + `<button type="button" class="tones-saved-filter-delete" data-delete-saved-filter="${index}" title="Delete this saved filter" aria-label="Delete saved filter ${name}">×</button>`
        + `</span>`;
    });
    const save = active && matching < 0
      ? `<button type="button" class="tones-saved-filter-add" data-save-filter title="Keep this search and its filters under a name">+ Save this filter</button>`
      : "";
    bar.innerHTML = `${saved.length ? `<span class="tones-saved-filters-label">Saved</span>` : ""}${chips.join("")}${save}`;
  };

  bar.addEventListener("click", (event) => {
    const target = event.target as HTMLElement | null;
    const saved = readSaved();

    const applyBtn = target?.closest<HTMLElement>("[data-saved-filter]");
    if (applyBtn) {
      const filter = saved[Number(applyBtn.dataset.savedFilter)];
      if (!filter) return;
      // A second click on the one in force lifts it.
      const current = read();
      apply(sameLibraryFilter(filter, current) ? { ...EMPTY_LIBRARY_FILTER, sort: current.sort } : filter);
      return;
    }

    const deleteBtn = target?.closest<HTMLElement>("[data-delete-saved-filter]");
    if (deleteBtn) {
      const index = Number(deleteBtn.dataset.deleteSavedFilter);
      const removed = saved[index];
      if (!removed) return;
      writeSaved(saved.filter((_, i) => i !== index));
      showNotification("Saved filter deleted", removed.name);
      refresh();
      return;
    }

    if (target?.closest("[data-save-filter]")) {
      const current = read();
      void showPrompt("Name this filter", describeLibraryFilter(current).slice(0, MAX_NAME_LENGTH), {
        title: "Save filter",
        okLabel: "Save",
      }).then((name) => {
        if (!name?.trim()) return;
        writeSaved(withSavedLibraryFilter(saved, name, current));
        showNotification("Filter saved", name.trim());
        refresh();
      });
    }
  });

  refresh();
  return refresh;
}
