/**
 * Saved filters for the library of models and IRs: a search, its filters, the favourites switch
 * and its tags, kept under a name and brought back with one click (the Models & IRs page's rail).
 *
 * They live in the app setting "resources.savedFilters", one flat object per filter, so the
 * native UI shows the same ones (LibraryManager's SavedFilters reads the same shape).
 */

import { getAppSetting, updateAppSetting } from "../appSettingsStore.js";
import { normalizeTagKey } from "../resourceBrowser/tagBar.js";
import type { AppSettingValue } from "../types.js";
import { AppSetting } from "../generated/appConfig.js";
import { tr } from "../i18n.js";

export const SAVED_LIBRARY_FILTERS_SETTING = AppSetting.resourcesSavedFilters;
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

const TYPE_LABELS: Record<string, string> = { nam: tr("common.models"), ir: tr("common.irs") };
const USAGE_LABELS: Record<string, string> = { used: tr("common.inUse2"), unused: tr("common.unused"), missing: tr("library.fileNotFound") };
const SOURCE_LABELS: Record<string, string> = { "built-in": tr("library.builtIn"), local: tr("library.local"), tone3000: "Tone3000", imported: tr("common.imported2") };

/** What a filter keeps, in a few words: the name it is offered under, and a chip's tooltip. */
export function describeLibraryFilter(filter: LibraryFilterState): string {
  const parts = [
    filter.favoritesOnly ? "♥" : "",
    filter.type !== "all" ? (TYPE_LABELS[filter.type] ?? filter.type) : "",
    filter.category !== "all" ? filter.category : "",
    filter.architecture !== "all" ? filter.architecture : "",
    filter.creator !== "all" ? tr("common.by", { author: filter.creator }) : "",
    filter.source !== "all" ? (SOURCE_LABELS[filter.source] ?? filter.source) : "",
    filter.usage !== "all" ? (USAGE_LABELS[filter.usage] ?? filter.usage) : "",
    ...filter.tags.map((tag) => `#${tag}`),
    filter.query.trim() ? `"${filter.query.trim()}"` : "",
  ].filter(Boolean);
  return parts.length ? parts.join(" ") : tr("common.everything");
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

/** The saved filters, as the setting holds them now. */
export function readSavedLibraryFilters(): SavedLibraryFilter[] {
  return parseSavedLibraryFilters(getAppSetting(SAVED_LIBRARY_FILTERS_SETTING));
}

export function writeSavedLibraryFilters(filters: SavedLibraryFilter[]): void {
  updateAppSetting(SAVED_LIBRARY_FILTERS_SETTING, filters.map((f) => ({ ...f })));
}
