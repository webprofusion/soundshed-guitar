/**
 * The Models & IRs page's rules, with no DOM and no app state in them: what a source is, what
 * the toolbar's filter holds, the Kind list, which rows of the library pass a filter and in what
 * order, how an index listing is asked for and paged, and what happens to a selection when the
 * list under it changes. Nano Q's page follows the same rules (nanoq/src/ui/models).
 */

import type { PopupMenuItem } from "../../popupMenu.js";
import { compareNames } from "../../resourceBrowser/nameOrder.js";
import { kindName, type ResourceRow } from "../../resourceBrowser/resourceRow.js";
import type { FolderListingFile, LocalIndexCategoryCount, LocalIndexResultsPayload } from "../../resourceBrowser/types.js";
import type { LibraryFilterState } from "../savedFilters.js";
import { tr } from "../../i18n.js";

// ── Sources (the rail) ─────────────────────────────────────────────────────────

export type ModelsSourceGroup = "all" | "library" | "folders";

export type ModelsSource =
  | { group: "all"; id: "all" }
  | { group: "library"; id: "all" | "favourites" }
  | { group: "library"; id: "saved"; name: string }
  | { group: "folders"; id: "all" }
  | { group: "folders"; id: "root"; rootId: string };

export const ALL_SOURCES: ModelsSource = { group: "all", id: "all" };
export const LIBRARY_ALL: ModelsSource = { group: "library", id: "all" };
export const FOLDERS_ALL: ModelsSource = { group: "folders", id: "all" };

/** What the page's last source is remembered as. */
export function sourceKey(source: ModelsSource): string {
  if (source.group === "all") return "all";
  if (source.group === "library") return source.id === "saved" ? `library:saved:${source.name}` : `library:${source.id}`;
  return source.id === "root" ? `folders:root:${source.rootId}` : "folders:all";
}

/** The same, for one of the player's own lists (collections.ts), which is not a source of files. */
export const COLLECTION_KEY = "collections:";
export const collectionKey = (id: string): string => COLLECTION_KEY + id;

export function parseSourceKey(key: unknown): ModelsSource | null {
  if (typeof key !== "string") return null;
  if (key === "all") return ALL_SOURCES;
  if (key === "library:all" || key === "library:favourites") return { group: "library", id: key.slice(8) as "all" | "favourites" };
  if (key.startsWith("library:saved:") && key.length > 14) return { group: "library", id: "saved", name: key.slice(14) };
  if (key === "folders:all") return FOLDERS_ALL;
  if (key.startsWith("folders:root:") && key.length > 13) return { group: "folders", id: "root", rootId: key.slice(13) };
  return null;
}

export function sameSource(a: ModelsSource, b: ModelsSource): boolean {
  return sourceKey(a) === sourceKey(b);
}

/**
 * The source to show: the one asked for when it still exists, else the nearest that does. The
 * library group is only there with the Resource Library feature on; a saved filter or a folder
 * may have been deleted since the page was left.
 */
export function resolveSource(
  wanted: ModelsSource | null,
  available: { library: boolean; savedFilterNames: string[]; rootIds: string[] },
): ModelsSource {
  const fallback: ModelsSource = available.library
    ? LIBRARY_ALL
    : available.rootIds.length ? { group: "folders", id: "root", rootId: available.rootIds[0] } : FOLDERS_ALL;
  if (!wanted) return fallback;
  if (wanted.group === "all") return available.library ? ALL_SOURCES : fallback;
  if (wanted.group === "library") {
    if (!available.library) return fallback;
    if (wanted.id === "saved") {
      const name = available.savedFilterNames.find((candidate) => candidate.toLowerCase() === wanted.name.toLowerCase());
      return name ? { group: "library", id: "saved", name } : LIBRARY_ALL;
    }
    return wanted;
  }
  if (wanted.id === "root" && !available.rootIds.includes(wanted.rootId)) {
    return available.rootIds.length ? { group: "folders", id: "root", rootId: available.rootIds[0] } : FOLDERS_ALL;
  }
  return wanted;
}

// ── The toolbar's filter ───────────────────────────────────────────────────────

export type ModelsSort = "name" | "recent" | "size" | "creator" | "used";
export type ModelsStatus = "all" | "used" | "unused" | "missing" | "in-library" | "not-in-library" | "not-found" | "offline";

export interface CopiesOf {
  contentHash: string;
  resourceType: string;
  name: string;
}

export interface ModelsFilter {
  query: string;
  type: "all" | "nam" | "ir";
  /** "all", or a category as the data spells it. */
  category: string;
  favouritesOnly: boolean;
  tags: string[];
  sort: ModelsSort;
  architecture: "all" | "A1" | "A2";
  source: "all" | "built-in" | "local" | "tone3000" | "imported";
  status: ModelsStatus;
  /** "" or the creator a row's "by …" was clicked for. */
  creator: string;
  copiesOf: CopiesOf | null;
}

export const EMPTY_FILTER: ModelsFilter = {
  query: "",
  type: "all",
  category: "all",
  favouritesOnly: false,
  tags: [],
  sort: "name",
  architecture: "all",
  source: "all",
  status: "all",
  creator: "",
  copiesOf: null,
};

const SORTS: readonly ModelsSort[] = ["name", "recent", "size", "creator", "used"];
const LIBRARY_STATUSES: readonly ModelsStatus[] = ["all", "used", "unused", "missing"];
const FOLDER_STATUSES: readonly ModelsStatus[] = ["all", "in-library", "not-in-library", "not-found", "offline"];

export const SORT_LABELS: Record<ModelsSort, string> = {
  name: tr("common.nameAZ"),
  recent: tr("library.newestFirst"),
  size: tr("library.largestFirst"),
  creator: tr("common.creator"),
  used: tr("library.inUseFirst"),
};

export const STATUS_LABELS: Record<ModelsStatus, string> = {
  all: tr("common.any"),
  used: tr("common.inUse2"),
  unused: tr("common.unused"),
  missing: tr("library.fileNotFound"),
  "in-library": tr("common.inLibrary"),
  "not-in-library": tr("library.notInLibrary"),
  "not-found": tr("library.notFound"),
  offline: tr("library.driveNotConnected"),
};

export const SOURCE_LABELS: Record<string, string> = { "built-in": tr("library.builtIn"), local: tr("library.local"), tone3000: "Tone3000", imported: tr("common.imported2") };

/** The sorts a source offers: folders and All have no creator or usage to sort by. */
export function sortsFor(group: ModelsSourceGroup): ModelsSort[] {
  return group === "library" ? [...SORTS] : ["name", "recent", "size"];
}

/** The statuses the Filters popover offers; "Not found" and "Drive not connected" come from the path row's chips. */
export function statusesFor(group: ModelsSourceGroup): ModelsStatus[] {
  return group === "library" ? [...LIBRARY_STATUSES] : ["all", "in-library", "not-in-library"];
}

/** `filter` with whatever the other group of sources cannot show put back to its default. */
export function filterForGroup(filter: ModelsFilter, group: ModelsSourceGroup): ModelsFilter {
  const statuses = group === "library" ? LIBRARY_STATUSES : FOLDER_STATUSES;
  return {
    ...filter,
    tags: [...filter.tags],
    sort: sortsFor(group).includes(filter.sort) ? filter.sort : "name",
    status: statuses.includes(filter.status) ? filter.status : "all",
    source: group === "library" ? filter.source : "all",
    architecture: group === "library" ? filter.architecture : "all",
    creator: group === "library" ? filter.creator : "",
    copiesOf: null,
  };
}

/** What sits behind the Filters button: how many of its settings are on. */
export function popoverFilterCount(filter: ModelsFilter): number {
  return [filter.architecture !== "all", filter.source !== "all", filter.status !== "all"].filter(Boolean).length;
}

/** Whether anything narrows the list (the sort order does not). */
export function isFilterActive(filter: ModelsFilter): boolean {
  return Boolean(filter.query.trim()) || filter.type !== "all" || filter.category !== "all" || filter.favouritesOnly
    || filter.tags.length > 0 || popoverFilterCount(filter) > 0 || Boolean(filter.creator) || filter.copiesOf !== null;
}

/** The filter as `resources.savedFilters` keeps it; the shape is shared with the native UI. */
export function toSavedFilter(filter: ModelsFilter): LibraryFilterState {
  return {
    query: filter.query.trim(),
    type: filter.type,
    category: filter.category,
    architecture: filter.architecture,
    creator: filter.creator || "all",
    source: filter.source,
    usage: LIBRARY_STATUSES.includes(filter.status) ? filter.status : "all",
    sort: filter.sort,
    favoritesOnly: filter.favouritesOnly,
    tags: [...filter.tags],
  };
}

export function fromSavedFilter(saved: LibraryFilterState): ModelsFilter {
  const oneOf = <T extends string>(value: string, allowed: readonly T[], fallback: T): T =>
    (allowed as readonly string[]).includes(value) ? value as T : fallback;
  return {
    query: saved.query,
    type: oneOf(saved.type, ["all", "nam", "ir"] as const, "all"),
    category: saved.category || "all",
    favouritesOnly: saved.favoritesOnly,
    tags: [...saved.tags],
    sort: oneOf(saved.sort, SORTS, "name"),
    architecture: oneOf(saved.architecture, ["all", "A1", "A2"] as const, "all"),
    source: oneOf(saved.source, ["all", "built-in", "local", "tone3000", "imported"] as const, "all"),
    status: oneOf(saved.usage, LIBRARY_STATUSES, "all"),
    creator: saved.creator && saved.creator !== "all" ? saved.creator : "",
    copiesOf: null,
  };
}

export interface FilterChip {
  /** What clearing the chip resets: "tag:<tag>", "creator", "status", "architecture", "source", "copies". */
  id: string;
  label: string;
}

/** The chips row: only what is not already plain to see in the toolbar. */
export function filterChips(filter: ModelsFilter): FilterChip[] {
  const chips: FilterChip[] = filter.tags.map((tag) => ({ id: `tag:${tag}`, label: tr("library.tag", { tag }) }));
  if (filter.creator) chips.push({ id: "creator", label: tr("library.by", { authorUsername: filter.creator }) });
  if (filter.status !== "all") chips.push({ id: "status", label: STATUS_LABELS[filter.status] });
  if (filter.architecture !== "all") chips.push({ id: "architecture", label: filter.architecture });
  if (filter.source !== "all") chips.push({ id: "source", label: SOURCE_LABELS[filter.source] ?? filter.source });
  if (filter.copiesOf) chips.push({ id: "copies", label: tr("library.copiesOf", { name: filter.copiesOf.name }) });
  return chips;
}

export function withoutChip(filter: ModelsFilter, chipId: string): ModelsFilter {
  if (chipId.startsWith("tag:")) {
    const key = chipId.slice(4).toLowerCase();
    return { ...filter, tags: filter.tags.filter((tag) => tag.toLowerCase() !== key) };
  }
  if (chipId === "creator") return { ...filter, creator: "" };
  if (chipId === "status") return { ...filter, status: "all" };
  if (chipId === "architecture") return { ...filter, architecture: "all" };
  if (chipId === "source") return { ...filter, source: "all" };
  if (chipId === "copies") return { ...filter, copiesOf: null };
  return filter;
}

/** `tags` with `tag` taken out if it is there, whatever its case, and added if it is not. */
export function toggleTag(tags: string[], tag: string): string[] {
  const key = tag.trim().toLowerCase();
  if (!key) return tags;
  return tags.some((candidate) => candidate.toLowerCase() === key)
    ? tags.filter((candidate) => candidate.toLowerCase() !== key)
    : [...tags, tag.trim()];
}

// ── Kind ───────────────────────────────────────────────────────────────────────

export { kindName };

/** Two spellings of one kind ("cab", "Cabs") are one category to filter by. */
export function sameCategory(a: string, b: string): boolean {
  return kindName(a).toLowerCase() === kindName(b).toLowerCase();
}

export interface KindOption {
  type: "all" | "nam" | "ir";
  category: string;
  label: string;
  count: number;
  indent: boolean;
}

/**
 * Builds the Kind list from aggregated `(resourceType, category, count)` rows. When `filterType`
 * is `"nam"` or `"ir"`, returns `"All Categories"` followed by that type's categories only (used
 * by single-type effect slot pickers).
 */
export function buildKindOptionsFromCounts(
  counts: LocalIndexCategoryCount[],
  withCategories = true,
  filterType?: "nam" | "ir",
): KindOption[] {
  const byType = { nam: 0, ir: 0 };
  const categories = new Map<string, { label: string; spelling: Map<string, number>; nam: number; ir: number }>();
  for (const row of counts) {
    if (row.count <= 0) continue;
    const type = row.resourceType === "ir" ? "ir" : "nam";
    byType[type] += row.count;
    const category = row.category.trim();
    if (!category) continue;
    const label = kindName(category);
    const key = label.toLowerCase();
    let entry = categories.get(key);
    if (!entry) {
      entry = { label, spelling: new Map(), nam: 0, ir: 0 };
      categories.set(key, entry);
    }
    entry[type] += row.count;
    entry.spelling.set(category, (entry.spelling.get(category) ?? 0) + row.count);
  }

  // The order the kinds are listed in; a custom category follows them, A to Z.
  const order = ["amps", "pedals", "preamps", "full rigs", "cabs", "reverbs"];
  const rank = (label: string): number => {
    const at = order.indexOf(label.toLowerCase());
    return at < 0 ? order.length : at;
  };
  const categoriesForType = (type: "nam" | "ir", indent: boolean): KindOption[] => {
    const owned = [...categories.values()]
      .filter((entry) => (type === "nam" ? entry.nam >= entry.ir : entry.ir > entry.nam))
      .sort((a, b) => rank(a.label) - rank(b.label) || a.label.localeCompare(b.label));
    return owned.map((entry) => {
      // The spelling most entries use is the one a saved filter keeps.
      const category = [...entry.spelling.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0][0];
      return { type, category, label: entry.label, count: entry.nam + entry.ir, indent };
    });
  };

  if (filterType) {
    return [
      { type: filterType, category: "all", label: tr("library.allCategories"), count: byType[filterType], indent: false },
      ...(withCategories ? categoriesForType(filterType, false) : []),
    ];
  }

  const options: KindOption[] = [
    { type: "all", category: "all", label: tr("common.allKinds"), count: byType.nam + byType.ir, indent: false },
  ];
  for (const type of ["nam", "ir"] as const) {
    options.push({ type, category: "all", label: type === "nam" ? tr("common.models") : tr("common.irs"), count: byType[type], indent: false });
    if (withCategories) options.push(...categoriesForType(type, true));
  }
  return options;
}

/**
 * The Kind list: "All kinds", "Models" and the model categories in the data, "IRs" and the IR
 * categories. A category belongs to the type most of its entries have.
 */
export function buildKindOptions(rows: Array<Pick<ResourceRow, "resourceType" | "category">>, withCategories: boolean): KindOption[] {
  return buildKindOptionsFromCounts(
    rows.map((row) => ({ resourceType: row.resourceType === "ir" ? "ir" : "nam", category: row.category, count: 1 })),
    withCategories,
  );
}

export function kindLabelFor(filter: Pick<ModelsFilter, "type" | "category">): string {
  if (filter.category !== "all") return kindName(filter.category);
  return filter.type === "nam" ? tr("common.models") : filter.type === "ir" ? tr("common.irs") : tr("common.allKinds");
}

export function kindMenuItems(options: KindOption[], filter: Pick<ModelsFilter, "type" | "category">): PopupMenuItem[] {
  return options.map((option, index) => ({
    id: String(index),
    label: option.label,
    hint: String(option.count),
    indent: option.indent,
    radio: true,
    checked: option.category === "all"
      ? filter.category === "all" && filter.type === option.type
      : filter.category !== "all" && sameCategory(filter.category, option.category),
    separator: !option.indent && index > 0,
  }));
}

// ── Library rows: filter and sort ──────────────────────────────────────────────

export interface LibraryFilterContext {
  /** `type:id` of the entries a preset or blend uses. */
  usedKeys: Set<string>;
}

function rowUsageKey(row: ResourceRow): string {
  return `${row.resourceType}:${row.libraryId}`;
}

/** What the search box looks through: name, tags, gear, creator, file name, and the pack's title. */
export function rowSearchText(row: ResourceRow): string {
  const metadata = row.resource?.metadata ?? row.file?.metadata ?? {};
  return [
    row.name,
    row.category,
    row.creator,
    row.gear,
    metadata.gearMake,
    metadata.gearModel,
    metadata.toneTitle,
    row.filePath.split(/[\\/]/).pop(),
    ...row.tags,
  ].filter(Boolean).join(" ").toLowerCase();
}

export function filterLibraryRows(rows: ResourceRow[], filter: ModelsFilter, context: LibraryFilterContext): ResourceRow[] {
  const query = filter.query.trim().toLowerCase();
  const tagKeys = filter.tags.map((tag) => tag.toLowerCase());
  const creator = filter.creator.trim().toLowerCase();
  return rows.filter((row) => {
    if (filter.copiesOf) {
      return row.contentHash === filter.copiesOf.contentHash && row.resourceType === filter.copiesOf.resourceType;
    }
    if (filter.type !== "all" && row.resourceType !== filter.type) return false;
    if (filter.category !== "all" && !sameCategory(row.category, filter.category)) return false;
    if (filter.favouritesOnly && !row.favourite) return false;
    if (filter.architecture !== "all" && row.architecture !== filter.architecture) return false;
    if (filter.source !== "all" && row.source !== filter.source) return false;
    if (filter.status === "used" && !context.usedKeys.has(rowUsageKey(row))) return false;
    if (filter.status === "unused" && context.usedKeys.has(rowUsageKey(row))) return false;
    if ((filter.status === "missing" || filter.status === "not-found") && row.status !== "notFound") return false;
    if (filter.status === "not-in-library" || filter.status === "offline") return false;
    if (creator && row.creator.trim().toLowerCase() !== creator) return false;
    if (tagKeys.length) {
      const have = row.tags.map((tag) => tag.toLowerCase());
      if (!tagKeys.every((tag) => have.includes(tag))) return false;
    }
    return !query || rowSearchText(row).includes(query);
  });
}

/** The one name order of both UIs (nameOrder.ts), then the entry's id so equal names keep one order. */
function byName(a: ResourceRow, b: ResourceRow): number {
  const order = compareNames(a.name, b.name);
  if (order) return order;
  const ia = a.libraryId ?? a.filePath;
  const ib = b.libraryId ?? b.filePath;
  return ia < ib ? -1 : ia > ib ? 1 : 0;
}

function addedAt(row: ResourceRow): string {
  const metadata = row.resource?.metadata ?? {};
  return String(metadata.importedAt ?? metadata.createdAt ?? "");
}

/** "Name (A–Z)" is plain A to Z: favourites are not put first. */
export function sortRows(rows: ResourceRow[], sort: ModelsSort, context: LibraryFilterContext): ResourceRow[] {
  return [...rows].sort((a, b) => {
    if (sort === "recent") {
      const order = addedAt(b).localeCompare(addedAt(a));
      if (order) return order;
    } else if (sort === "size") {
      if (a.sizeBytes !== b.sizeBytes) return b.sizeBytes - a.sizeBytes;
    } else if (sort === "creator") {
      const ca = a.creator.toLowerCase();
      const cb = b.creator.toLowerCase();
      if (Boolean(ca) !== Boolean(cb)) return ca ? -1 : 1;
      if (ca !== cb) return ca.localeCompare(cb);
    } else if (sort === "used") {
      const ua = context.usedKeys.has(rowUsageKey(a));
      const ub = context.usedKeys.has(rowUsageKey(b));
      if (ua !== ub) return ua ? -1 : 1;
    }
    return byName(a, b);
  });
}

/** A folder's own files (a directory listing), filtered and sorted here: there are few enough. */
export function filterFolderFiles(files: FolderListingFile[], filter: ModelsFilter): FolderListingFile[] {
  const kept = filter.type === "all" ? [...files] : files.filter((file) => file.resourceType === filter.type);
  const name = (file: FolderListingFile): string => file.displayName?.trim() || file.name;
  return kept.sort((a, b) => {
    if (filter.sort === "recent" && (a.mtimeNs ?? 0) !== (b.mtimeNs ?? 0)) return (b.mtimeNs ?? 0) - (a.mtimeNs ?? 0);
    if (filter.sort === "size" && (a.sizeBytes ?? 0) !== (b.sizeBytes ?? 0)) return (b.sizeBytes ?? 0) - (a.sizeBytes ?? 0);
    return compareNames(name(a), name(b)) || (a.path < b.path ? -1 : a.path > b.path ? 1 : 0);
  });
}

// ── Folder sources: directory or index ─────────────────────────────────────────

/**
 * Whether a source lists from the index: for "All" whenever unimported folder files can match,
 * always for "All folders", and for a saved folder as soon as there is search text, a category,
 * a tag, a status, the favourites switch or a copies view. Otherwise a saved folder is listed as
 * a directory, subfolders first.
 */
export function usesIndex(source: ModelsSource, filter: ModelsFilter): boolean {
  if (source.group === "all") return filter.status !== "in-library";
  if (source.group !== "folders") return false;
  if (source.id === "all") return true;
  return Boolean(filter.query.trim()) || filter.category !== "all" || filter.tags.length > 0 || filter.status !== "all" || filter.favouritesOnly || filter.copiesOf !== null;
}

export const INDEX_PAGE_SIZE = 200;

/** The `queryLocalIndex` request for one page; filtering, sorting and the total are the engine's. */
export function buildIndexQuery(options: {
  filter: ModelsFilter;
  /** The saved folder the listing is limited to, or "" for every folder. */
  folderPath: string;
  offset: number;
  requestId: string;
  /** Exclude files already in the Resource Library (used by the combined "All" source). */
  excludeInLibrary?: boolean;
}): Record<string, unknown> {
  const { filter } = options;
  const copies = filter.copiesOf;
  const library = options.excludeInLibrary && filter.status !== "offline"
    ? "notIn"
    : copies ? "" : filter.status === "in-library" ? "in" : filter.status === "not-in-library" ? "notIn" : "";
  return {
    type: "queryLocalIndex",
    scope: options.folderPath && !copies ? "subfolders" : "all",
    folderPath: copies ? "" : options.folderPath,
    query: copies ? "" : filter.query.trim(),
    resourceType: copies ? "" : filter.type === "all" ? "" : filter.type,
    ...(copies || filter.category === "all" ? {} : { category: filter.category }),
    status: copies ? "" : filter.status === "not-found" ? "missing" : filter.status === "offline" ? "offline" : "",
    duplicatesOnly: false,
    tags: copies ? [] : [...filter.tags],
    library,
    favorites: !copies && filter.favouritesOnly,
    ...(copies ? { contentHash: copies.contentHash } : {}),
    sort: filter.sort === "recent" ? "modified" : filter.sort === "size" ? "size" : "name",
    sortDescending: filter.sort === "recent" || filter.sort === "size",
    offset: options.offset,
    limit: INDEX_PAGE_SIZE,
    requestId: options.requestId,
  };
}

/**
 * Earlier Windows builds overflowed signed 64-bit `file_time_type` nanoseconds (`filetime_ns - 2^64`).
 * Adding `2^64 - 11644473600e9` recovers the exact Unix-epoch nanoseconds if an unmigrated value arrives.
 */
const WRAPPED_FILETIME_THRESHOLD_NS = -1e18;
const WRAPPED_FILETIME_TO_UNIX_NS = 6802270473709551616;

function fileTimestampMs(mtimeNs: number | undefined): number {
  if (typeof mtimeNs !== "number" || !Number.isFinite(mtimeNs) || mtimeNs === 0) return 0;
  const unixNs = mtimeNs < WRAPPED_FILETIME_THRESHOLD_NS ? mtimeNs + WRAPPED_FILETIME_TO_UNIX_NS : mtimeNs;
  return Math.floor(unixNs / 1e6);
}

function rowTimestampMs(row: ResourceRow): number {
  if (row.origin === "file") return fileTimestampMs(row.file?.mtimeNs);
  const raw = addedAt(row);
  if (!raw) return 0;
  const parsed = Date.parse(raw);
  return Number.isFinite(parsed) ? parsed : 0;
}

export function compareAllRows(a: ResourceRow, b: ResourceRow, sort: ModelsSort): number {
  if (sort === "recent") {
    const ta = rowTimestampMs(a);
    const tb = rowTimestampMs(b);
    if (ta !== tb) return tb - ta;
  } else if (sort === "size") {
    if (a.sizeBytes !== b.sizeBytes) return b.sizeBytes - a.sizeBytes;
  }
  const order = compareNames(a.name, b.name);
  if (order) return order;
  if (a.origin !== b.origin) return a.origin === "library" ? -1 : 1;
  return a.key < b.key ? -1 : a.key > b.key ? 1 : 0;
}

/**
 * Merges filtered Library rows and paged unimported Indexed Folder rows into one deduplicated,
 * sorted list for the top-level "All" source. While more index pages remain (`indexHasMore`),
 * library rows sorting after the last loaded index row wait for subsequent pages.
 */
export function mergeAllRows(options: {
  libraryRows: ResourceRow[];
  indexRows: ResourceRow[];
  indexTotal: number;
  indexHasMore: boolean;
  sort: ModelsSort;
}): { rows: ResourceRow[]; shown: number; hasMore: boolean } {
  const norm = (path: string): string => path.replace(/\\/g, "/").toLowerCase();
  const libIds = new Set<string>();
  const libPaths = new Set<string>();
  const libHashes = new Set<string>();
  for (const row of options.libraryRows) {
    if (row.libraryId) libIds.add(row.libraryId);
    if (row.filePath) libPaths.add(norm(row.filePath));
    if (row.contentHash) libHashes.add(`${row.resourceType}:${row.contentHash}`);
  }

  let dropped = 0;
  const uniqueIndex: ResourceRow[] = [];
  for (const row of options.indexRows) {
    const duplicate = (row.libraryId && row.libraryId !== "?" && libIds.has(row.libraryId))
      || (row.filePath && libPaths.has(norm(row.filePath)))
      || (row.contentHash && libHashes.has(`${row.resourceType}:${row.contentHash}`));
    if (duplicate) {
      dropped += 1;
      continue;
    }
    uniqueIndex.push(row);
  }

  const cmp = (a: ResourceRow, b: ResourceRow): number => compareAllRows(a, b, options.sort);
  const libSorted = [...options.libraryRows].sort(cmp);
  const idxSorted = uniqueIndex.sort(cmp);
  const merged: ResourceRow[] = [];
  let i = 0;
  let j = 0;
  while (i < libSorted.length && j < idxSorted.length) {
    if (cmp(libSorted[i], idxSorted[j]) <= 0) merged.push(libSorted[i++]);
    else merged.push(idxSorted[j++]);
  }
  while (j < idxSorted.length) merged.push(idxSorted[j++]);
  if (!(options.indexHasMore && idxSorted.length > 0)) {
    while (i < libSorted.length) merged.push(libSorted[i++]);
  }

  const shown = libSorted.length + Math.max(0, options.indexTotal - dropped);
  return { rows: merged, shown, hasMore: options.indexHasMore };
}

export interface IndexListing {
  /** The request whose pages these are; a reply to any other is stale. */
  requestId: string;
  files: FolderListingFile[];
  /** Every match, as the engine counts them: never the page size. */
  total: number;
  hasMore: boolean;
  loading: boolean;
  tagCounts: Array<{ tag: string; count: number }>;
}

export function emptyIndexListing(requestId: string): IndexListing {
  return { requestId, files: [], total: 0, hasMore: false, loading: true, tagCounts: [] };
}

/**
 * The listing with a reply's page added. A reply to another request changes nothing. An engine
 * that does not page yet sends no `total`: its page is then the whole listing.
 */
export function applyIndexReply(listing: IndexListing, reply: LocalIndexResultsPayload): IndexListing {
  if ((reply.requestId ?? "") !== listing.requestId) return listing;
  const page = Array.isArray(reply.files) ? reply.files : [];
  const offset = typeof reply.offset === "number" && reply.offset >= 0 ? reply.offset : 0;
  // A page that does not continue what is held (a repeat, or one out of order) starts over at its offset.
  const files = offset === 0 ? page : [...listing.files.slice(0, offset), ...page];
  const paged = typeof reply.total === "number";
  const total = paged ? Math.max(reply.total as number, files.length) : files.length;
  const tagCounts = Array.isArray(reply.tagCounts)
    ? reply.tagCounts
      .filter((pair): pair is [string, number] => Array.isArray(pair) && typeof pair[0] === "string")
      .map(([tag, count]) => ({ tag, count: Number(count) || 0 }))
    : listing.tagCounts;
  return {
    requestId: listing.requestId,
    files,
    total,
    hasMore: paged ? (typeof reply.hasMore === "boolean" ? reply.hasMore : files.length < total) && page.length > 0 : false,
    loading: false,
    tagCounts: offset === 0 ? tagCounts : listing.tagCounts.length ? listing.tagCounts : tagCounts,
  };
}

/** "728", or "12 of 728" when a filter narrows the list. */
export function countLabel(shown: number, total: number): string {
  const format = (value: number): string => value.toLocaleString("en-GB");
  return shown < total ? tr("common.of", { count: format(shown), total: format(total) }) : format(shown);
}

// ── Selection ──────────────────────────────────────────────────────────────────

/** The selection, less every row that is no longer listed: nothing unseen is ever acted on. */
export function pruneSelection(selected: ReadonlySet<string>, listedKeys: Iterable<string>): Set<string> {
  const listed = listedKeys instanceof Set ? listedKeys as Set<string> : new Set(listedKeys);
  const kept = new Set<string>();
  for (const key of selected) {
    if (listed.has(key)) kept.add(key);
  }
  return kept;
}

/** The keys from `anchor` to `target` in list order, both included; just `target` without an anchor in the list. */
export function rangeKeys(orderedKeys: string[], anchor: string | null, target: string): string[] {
  const to = orderedKeys.indexOf(target);
  if (to < 0) return [];
  const from = anchor === null ? -1 : orderedKeys.indexOf(anchor);
  if (from < 0) return [target];
  return orderedKeys.slice(Math.min(from, to), Math.max(from, to) + 1);
}

// ── Results ────────────────────────────────────────────────────────────────────

/**
 * What a delete, a bulk delete or a cleanup did, in the engine's own counts
 * (`resourceCleanupResult`): "Removed 12. Skipped 3 that are in use." `skipped` counts what was
 * left for any other reason. The native UI says the same (CleanupResultText).
 */
export function cleanupResultText(result: { removed?: unknown; skipped?: unknown; skippedUsed?: unknown }): string {
  const count = (value: unknown): number => (typeof value === "number" && value > 0 ? Math.floor(value) : 0);
  const removed = count(result.removed);
  const inUse = count(result.skippedUsed);
  const other = count(result.skipped);
  if (!removed && !inUse && !other) return tr("library.nothingToRemove");
  let text = tr("library.removed2", { removed });
  if (inUse) text += tr("library.skippedThatAreInUse", { count: inUse });
  if (other) text += tr("library.skippedOthers", { count: other });
  return text;
}