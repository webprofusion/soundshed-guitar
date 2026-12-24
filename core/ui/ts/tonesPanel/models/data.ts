/**
 * What the Models & IRs page lists, and where it comes from: the library (app state), a folder's
 * own files (a directory listing from the engine) and the index (paged queries the engine
 * filters, sorts and counts). The page asks; this module talks to the engine and says when
 * there is something new to draw.
 */

import { getAppSetting, recordAppSetting } from "../../appSettingsStore.js";
import { postMessage, sendResourceFavorite } from "../../bridge.js";
import { folderFileLibraryEntry, folderFileLibraryMatch, getFolderFileTags } from "../../resourceBrowser/folderRows.js";
import { folderFileTone3000Metadata } from "../../resourceBrowser/folderTone3000.js";
import {
  countLibraryCopies, rowFromFolderFile, rowFromLibraryResource, type ResourceRow, type ResourceRowContext,
} from "../../resourceBrowser/resourceRow.js";
import type { IncomingPayload } from "../../messages/types.js";
import {
  aggregatedFacets, applyLocalIndexStatus, localIndexStatus, requestLocalIndexStatus, type AggregatedFacets,
} from "../../resourceBrowser/localIndexStore.js";
import { RESOURCE_FAVORITES_SETTING } from "../../resourceBrowser/settings.js";
import type {
  FolderListing, FolderListingFile, LocalIndexResultsPayload, ResourceType,
} from "../../resourceBrowser/types.js";
import { inferResourceOrigin } from "../../settings/libraryData.js";
import { buildUsedResourceSet, getActiveChainResources } from "../../settings/resourceUsage.js";
import { uiState } from "../../state.js";
import { applyIndexReply, buildIndexQuery, emptyIndexListing, filterLibraryRows, isFilterActive, mergeAllRows, type IndexListing, type ModelsFilter } from "./model.js";
import { tr } from "../../i18n.js";

// ── Favourites ─────────────────────────────────────────────────────────────────

export function favouriteIds(): Set<string> {
  const raw = getAppSetting(RESOURCE_FAVORITES_SETTING);
  return new Set(Array.isArray(raw) ? raw.filter((value): value is string => typeof value === "string") : []);
}

/**
 * Adds entries to the favourites or takes them out. The engine edits one entry at a time and answers with the whole
 * setting; the local copy changes now so the hearts redraw without waiting for it.
 */
export function setFavourites(resourceIds: string[], favourite: boolean): void {
  const next = favouriteIds();
  const changed = resourceIds.filter((id) => id && next.has(id) !== favourite);
  if (!changed.length) return;
  for (const id of changed) {
    if (favourite) next.add(id);
    else next.delete(id);
  }
  recordAppSetting(RESOURCE_FAVORITES_SETTING, Array.from(next));
  for (const id of changed) sendResourceFavorite(id, favourite);
}

// ── Rows ───────────────────────────────────────────────────────────────────────

export interface RowWorld {
  context: ResourceRowContext;
  usedKeys: Set<string>;
}

/** What rows are told about the app around them, read once per draw. */
export function readRowWorld(index?: { basePath: string }): RowWorld {
  const favourites = favouriteIds();
  const usedKeys = buildUsedResourceSet();
  return {
    usedKeys,
    context: {
      isFavourite: (id) => favourites.has(id),
      usedKeys,
      activeChain: getActiveChainResources(),
      copiesByHash: countLibraryCopies(uiState.resourceLibrary),
      sourceOf: (resource) => inferResourceOrigin(resource.filePath ?? "", resource.metadata, resource.inAppData),
      libraryEntryOf: folderFileLibraryEntry,
      libraryMatchOf: folderFileLibraryMatch,
      tagsOf: getFolderFileTags,
      pictureOf: (file) => folderFileTone3000Metadata(file.path)?.imageUrl ?? file.externalMetadata?.imageUrl,
      basePath: index?.basePath,
      showFolder: Boolean(index),
    },
  };
}

/** Every model and IR in the library: all of them, copies included. */
export function libraryRows(world: RowWorld): ResourceRow[] {
  const rows: ResourceRow[] = [];
  for (const type of ["nam", "ir"] as ResourceType[]) {
    for (const resource of uiState.resourceLibrary[type] ?? []) {
      rows.push(rowFromLibraryResource(resource, type, world.context));
    }
  }
  return rows;
}

export function fileRows(files: FolderListingFile[], world: RowWorld): ResourceRow[] {
  return files.map((file) => rowFromFolderFile(file, world.context));
}

/** Deduplicated total of models and IRs across Library and Indexed Folders. */
export function aggregatedTotalCount(resourceType?: ResourceType): number {
  let total = 0;
  for (const entry of aggregatedFacets().categories) {
    if (entry.count <= 0) continue;
    if (resourceType && entry.resourceType !== resourceType) continue;
    total += entry.count;
  }
  return total;
}

/** Builds the merged Library + Indexed Folders row list for the top-level "All" source. */
export function buildAllRows(filter: ModelsFilter, wantsIndex: boolean): {
  rows: ResourceRow[];
  shown: number;
  total: number;
  loading: boolean;
  hasMore: boolean;
  narrowed: boolean;
} {
  const world = readRowWorld({ basePath: "" });
  const libMatches = filterLibraryRows(libraryRows(world), filter, world);
  const listing = wantsIndex ? indexListing() : null;
  const idxRows = wantsIndex && listing ? fileRows(listing.files, world) : [];
  const merged = mergeAllRows({
    libraryRows: libMatches,
    indexRows: idxRows,
    indexTotal: wantsIndex && listing ? listing.total : 0,
    indexHasMore: Boolean(wantsIndex && listing?.hasMore),
    sort: filter.sort,
  });
  const total = Math.max(aggregatedTotalCount(), merged.shown);
  const loading = Boolean(wantsIndex && (!listing || (listing.loading && !listing.files.length)));
  return { rows: merged.rows, shown: merged.shown, total, loading, hasMore: merged.hasMore, narrowed: isFilterActive(filter) };
}

/** What arrived: a directory, its files' details, an index page, the index's totals, or word that the index itself changed. */
export type ModelsDataChange = "listing" | "metadata" | "index" | "status" | "index-changed";

// ── Engine listings ────────────────────────────────────────────────────────────

function samePath(a: string, b: string): boolean {
  const norm = (path: string): string => path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  return norm(a) === norm(b);
}

export interface FolderView {
  /** The directory asked for; "" when none is. */
  path: string;
  listing: FolderListing | null;
  loading: boolean;
  error: string;
}

const folder: FolderView = { path: "", listing: null, loading: false, error: "" };
let index: IndexListing | null = null;
let indexQuery: { filter: ModelsFilter; folderPath: string; excludeInLibrary: boolean } | null = null;
let indexSeq = 0;
let listener: (what: ModelsDataChange) => void = () => {};
let bound = false;

export function folderView(): FolderView {
  return folder;
}

export function indexListing(): IndexListing | null {
  return index;
}

export { aggregatedFacets, localIndexStatus, requestLocalIndexStatus, type AggregatedFacets };

/** Lists a directory. The reply comes through the listener ("listing"). */
export function requestFolderListing(path: string): void {
  folder.path = path;
  folder.loading = true;
  folder.error = "";
  if (!folder.listing || !samePath(folder.listing.path, path)) folder.listing = null;
  postMessage({ type: "listResourceFolder", path });
}

export function clearFolderListing(): void {
  folder.path = "";
  folder.listing = null;
  folder.loading = false;
  folder.error = "";
}

/** Starts an index listing at its first page; whatever was held is replaced when the reply lands. */
export function requestIndexListing(filter: ModelsFilter, folderPath: string, excludeInLibrary = false): void {
  indexSeq += 1;
  const requestId = `models-${indexSeq}`;
  indexQuery = { filter: { ...filter, tags: [...filter.tags] }, folderPath, excludeInLibrary };
  index = { ...emptyIndexListing(requestId), files: index?.files ?? [], total: index?.total ?? 0, tagCounts: index?.tagCounts ?? [] };
  postMessage(buildIndexQuery({ filter, folderPath, offset: 0, requestId, excludeInLibrary }));
}

export function clearIndexListing(): void {
  index = null;
  indexQuery = null;
}

/** Asks for the page after the ones held, unless one is on its way or there is none. */
export function requestNextIndexPage(): boolean {
  if (!index || !indexQuery || index.loading || !index.hasMore) return false;
  index = { ...index, loading: true };
  postMessage(buildIndexQuery({ ...indexQuery, offset: index.files.length, requestId: index.requestId }));
  return true;
}

/** `localIndexStatus` from the engine (messages.ts): a scan's progress, and the index's totals. */
export function onLocalIndexStatus(payload: IncomingPayload): void {
  const { changed } = applyLocalIndexStatus(payload);
  listener(changed ? "index-changed" : "status");
}

/** Binds the engine's replies once; `onChange` is told what arrived. */
export function bindModelsData(onChange: (what: ModelsDataChange) => void): void {
  listener = onChange;
  if (bound) return;
  bound = true;

  document.addEventListener("resource-browser:folder-listing", (event) => {
    const listing = (event as CustomEvent<FolderListing>).detail;
    // The slot dialog lists folders through the same message: only our own directory is ours.
    if (!listing || typeof listing.path !== "string" || !folder.path || !samePath(listing.path, folder.path)) return;
    folder.loading = false;
    folder.error = "";
    folder.listing = {
      path: listing.path,
      parent: listing.parent ?? "",
      name: listing.name ?? listing.path,
      dirs: Array.isArray(listing.dirs) ? listing.dirs : [],
      files: Array.isArray(listing.files) ? listing.files : [],
      truncated: Boolean(listing.truncated),
    };
    listener("listing");
  });

  document.addEventListener("resource-browser:folder-listing-failed", (event) => {
    const detail = (event as CustomEvent<{ path?: string; message?: string }>).detail;
    if (!folder.path || !folder.loading || (typeof detail?.path === "string" && detail.path && !samePath(detail.path, folder.path))) return;
    folder.loading = false;
    folder.listing = null;
    folder.error = detail?.message?.trim() || tr("library.thisFolderCouldNotBe");
    listener("listing");
  });

  document.addEventListener("resource-browser:folder-metadata", (event) => {
    const detail = (event as CustomEvent<{ path?: string; items?: Array<{ path?: string; metadata?: Record<string, string> }> }>).detail;
    const listing = folder.listing;
    if (!detail || !Array.isArray(detail.items) || !detail.items.length || !listing) return;
    if (typeof detail.path === "string" && !samePath(detail.path, listing.path)) return;
    const norm = (path: string): string => path.replace(/\\/g, "/").toLowerCase();
    const byPath = new Map(listing.files.map((file) => [norm(file.path), file]));
    let changed = false;
    for (const item of detail.items) {
      const file = typeof item?.path === "string" ? byPath.get(norm(item.path)) : undefined;
      if (!file) continue;
      file.metadata = item.metadata && typeof item.metadata === "object" ? item.metadata : {};
      file.metadataPending = false;
      changed = true;
    }
    if (changed) listener("metadata");
  });

  document.addEventListener("resource-browser:local-index-results", (event) => {
    const detail = (event as CustomEvent<LocalIndexResultsPayload>).detail;
    if (!detail || !index || (detail.requestId ?? "") !== index.requestId) return;
    index = applyIndexReply(index, detail);
    listener("index");
  });
}
