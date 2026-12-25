/**
 * List rendering helpers for the consolidated Effect Resource Picker:
 * Library list (pack-grouped pick rows) and Folders list (virtualized folder/index entries).
 */

import { Features, isFeatureEnabled } from "../featureFlags.js";
import { renderIcon } from "../iconAssets.js";
import { deduplicateResourcesByHashAndPath, resolveResourceIdAlias } from "../resourceDedup.js";
import { inferResourceOrigin } from "../settings/libraryData.js";
import { buildUsedResourceSet, getActiveChainResources } from "../settings/resourceUsage.js";
import { uiState } from "../state.js";
import { canLookUpOnTone3000 } from "../tone3000ContentHash.js";
import { tone3000ToneFromResource } from "../tone3000Shared.js";
import {
  filterFolderFiles, filterLibraryRows, isFilterActive, mergeAllRows, sortRows, type ModelsFilter,
} from "../tonesPanel/models/model.js";
import { renderEmpty, type EmptyState } from "../tonesPanel/models/view.js";
import type { LibraryResource } from "../types.js";
import { escapeHtml } from "../utils.js";
import { folderFilesInListOrder, folderVirtualEntries, groupFolderFiles, renderFolderGroupHeader } from "./folderGroups.js";
import { getFolderRoots, normalizeFolderPath } from "./folderRoots.js";
import {
  folderFileLibraryEntry, folderFileLibraryMatch, folderFileTone3000Details, folderRowContext, renderFolderFileRow,
  type FolderRowState,
} from "./folderRows.js";
import { canLookUpFolderFile, folderFileTone3000Metadata } from "./folderTone3000.js";
import { renderLibraryItemDetailsPanel, renderLibraryPackDetailsPanel } from "./libraryDetails.js";
import type { LibraryPack, LibraryPackGrouping } from "./libraryPacks.js";
import type { PickerFolderState } from "./pickerFolderState.js";
import { pickerAllCount } from "./pickerLibraryModel.js";
import {
  isRowAvailable, renderResourceRow, rowFromFolderFile, rowFromLibraryResource, type ResourceRowContext,
} from "./resourceRow.js";
import { slotLibraryCategoryHint } from "./slot.js";
import type {
  FolderListingFile, FolderRoot, FolderVirtualEntry, ResourceBrowserOptions, ResourceNavigationState,
  ResourceType,
} from "./types.js";
import type { VirtualList } from "./virtualList.js";
import { tr, trHtml } from "../i18n.js";

export interface PickerRenderContext {
  list: HTMLElement;
  options: ResourceBrowserOptions;
  filter: ModelsFilter;
  effectiveFilter: ModelsFilter;
  selectedResourceId: string;
  expandedLibraryItemId: string | null;
  expandedFolderItemPath: string | null;
  resourceUsageInfo: Map<string, { inUse: boolean }>;
  packGrouping: LibraryPackGrouping;
  folders: PickerFolderState;
  folderVirtualList: VirtualList<FolderVirtualEntry>;
  groupToggles: Map<string, boolean>;
  isIndexView: boolean;
  activeFolderRoot: FolderRoot | null;
  isResourceFavorite: (id: string) => boolean;
  recordLibraryNavigation(resourceType: ResourceType, category: string, hint: string | undefined, state: ResourceNavigationState, aliasById: Map<string, string>): void;
  rememberNavigationView(contextKey: string, view: "library" | "folder" | "tone3000"): void;
  drawToolbar(shown: number, total: number, empty: EmptyState | null): void;
  observeVisibleUsage(resourceType: string): void;
  setListedFolderFiles(files: FolderListingFile[]): void;
  clearRowStateCache(): void;
}

export function buildPickerLibraryRowContext(
  resourceUsageInfo: Map<string, { inUse: boolean }>,
  isResourceFavorite: (id: string) => boolean,
): ResourceRowContext {
  const usedKeys = buildUsedResourceSet();
  resourceUsageInfo.forEach((usage, key) => { if (usage.inUse) usedKeys.add(key); });
  return {
    isFavourite: isResourceFavorite,
    usedKeys,
    activeChain: getActiveChainResources(),
    sourceOf: (resource) => inferResourceOrigin(resource.filePath ?? "", resource.metadata, resource.inAppData),
  };
}

export function renderPickerLibraryItemRow(
  res: LibraryResource,
  opts: {
    resourceType: ResourceType;
    rowContext: ResourceRowContext;
    selected: boolean;
    expanded: boolean;
    tone3000: boolean;
    hideCategory: boolean;
    titleInPack?: string;
  },
): string {
  return renderResourceRow(rowFromLibraryResource(res, opts.resourceType, opts.rowContext), {
    mode: "pick",
    selected: opts.selected,
    expanded: opts.expanded,
    detailsHtml: opts.expanded
      ? renderLibraryItemDetailsPanel(res, {
        tone3000Title: opts.tone3000 ? tone3000ToneFromResource(res)?.title : undefined,
        tone3000Lookup: opts.tone3000 && canLookUpOnTone3000(res),
      })
      : "",
    groupMember: opts.titleInPack !== undefined,
    title: opts.titleInPack,
    wantedType: opts.resourceType,
    hideKind: true,
    hideCategory: opts.hideCategory,
  });
}

export function renderPickerLibraryList(ctx: PickerRenderContext): void {
  const { list, options, effectiveFilter: filter, selectedResourceId: selectedId } = ctx;
  const resourceType = options.resourceType;
  const raw = uiState.resourceLibrary[resourceType] ?? [];
  const dedup = deduplicateResourcesByHashAndPath(raw, { preferredResourceIds: selectedId ? [selectedId] : [] });
  const rowContext = buildPickerLibraryRowContext(ctx.resourceUsageInfo, ctx.isResourceFavorite);
  const filterContext = { usedKeys: rowContext.usedKeys ?? new Set<string>() };
  const rows = dedup.deduped.map((res) => rowFromLibraryResource(res, resourceType, rowContext));
  const filteredRows = sortRows(filterLibraryRows(rows, filter, filterContext), filter.sort, filterContext);
  const byId = new Map(dedup.deduped.map((res) => [res.id, res]));
  const filtered = filteredRows.map((row) => byId.get(row.libraryId)!).filter(Boolean);

  const navState: ResourceNavigationState = {
    resourceType,
    items: ctx.packGrouping.order(filtered, ctx.isResourceFavorite)
      .filter((res) => !res.fileMissing)
      .map((res) => ({ resourceId: res.id })),
  };
  ctx.recordLibraryNavigation(resourceType, filter.category, slotLibraryCategoryHint(options), navState, dedup.aliasById);
  ctx.rememberNavigationView(ctx.folders.folderContextKey, "library");

  const empty: EmptyState | null = filtered.length ? null : dedup.deduped.length ? "no-match" : "library-empty";
  ctx.drawToolbar(filtered.length, dedup.deduped.length, empty);
  list.classList.remove("is-virtualized");

  if (empty) {
    list.innerHTML = empty === "no-match"
      ? `<div class="results-empty resource-browser-empty">${trHtml("library.nothingMatchesClearTheSearch")}</div>`
      : `<div class="results-empty resource-browser-empty">${trHtml("library.nothingInYourLibraryYet")}</div>`;
    return;
  }

  const resolvedCurrentId = resolveResourceIdAlias(selectedId, dedup.aliasById);
  const packOptions = {
    selectedId: resolvedCurrentId,
    openAll: Boolean(filter.query.trim()) || filter.favouritesOnly,
    isFavorite: ctx.isResourceFavorite,
    resourceType,
    // The blend editor's own picker adds to the blend being edited instead.
    blendOf: (pack: LibraryPack, items: LibraryResource[]) => resourceType === "nam" && !options.onImportMany
      ? { packKey: pack.key, title: pack.title, modelIds: items.map((item) => item.id) }
      : undefined,
  };
  const tone3000 = isFeatureEnabled(Features.OnlineTones);
  list.innerHTML = ctx.packGrouping.render(list, filtered, packOptions, (res, titleInPack) => renderPickerLibraryItemRow(res, {
    resourceType,
    rowContext,
    selected: res.id === selectedId || res.id === resolvedCurrentId,
    expanded: ctx.expandedLibraryItemId === res.id,
    tone3000,
    hideCategory: filter.category !== "all",
    titleInPack,
  }), (_pack, items) => {
    const toneItem = tone3000 ? items.find((item) => tone3000ToneFromResource(item)) : undefined;
    return renderLibraryPackDetailsPanel(items, {
      tone3000Title: toneItem ? tone3000ToneFromResource(toneItem)?.title : undefined,
      representativeId: toneItem?.id,
      resourceType,
    });
  });
  ctx.observeVisibleUsage(resourceType);
}

export function buildPickerFolderRowState(
  options: ResourceBrowserOptions | null,
  root: FolderRoot | null,
  folders: PickerFolderState,
  isIndexView: boolean,
  expandedFolderItemPath: string | null,
  isResourceFavorite: (id: string) => boolean,
): FolderRowState {
  const currentNorm = normalizeFolderPath(folders.folderListing?.path ?? folders.folderCurrentPath);
  const tone3000On = isFeatureEnabled(Features.OnlineTones);
  return {
    wantedResourceType: options?.resourceType ?? "nam",
    canOpenTone: tone3000On,
    isIndexedSearch: isIndexView,
    basePath: root ? (folders.folderCurrentPath || root.path) : "",
    selectedPath: folders.selectedFolderPath,
    previewPath: folders.folderPreviewPath,
    expandedPath: expandedFolderItemPath,
    lastVisitedDirPath: folders.lastVisitedChildByParent.get(currentNorm) ?? "",
    isResourceFavorite,
    tone3000: tone3000On ? { canLookUp: canLookUpFolderFile, metadataFor: folderFileTone3000Metadata } : undefined,
  };
}

export function renderPickerFolderEntry(
  entry: FolderVirtualEntry,
  rowState: FolderRowState,
  renderLibraryItem?: (resource: LibraryResource) => string,
): string {
  if (entry.kind === "file") return renderFolderFileRow(entry.file, rowState, entry.groupMember);
  if (entry.kind === "group") return renderFolderGroupHeader(entry, folderFileLibraryEntry);
  if (entry.kind === "library") return renderLibraryItem ? renderLibraryItem(entry.resource) : "";
  if (entry.kind === "foot") return `<div class="models-list-foot">${escapeHtml(entry.text)}</div>`;
  const lastVisited = Boolean(rowState.lastVisitedDirPath && normalizeFolderPath(entry.dir.path) === rowState.lastVisitedDirPath);
  return `<div class="resource-browser-folder-entry${lastVisited ? " is-last-visited" : ""}" data-kind="dir" data-path="${escapeHtml(entry.dir.path)}">`
    + `<div class="results-item resource-browser-item resource-browser-folder-dir-row"><div class="results-item-main resource-browser-item-info">`
    + `<div class="results-item-title resource-browser-item-title">${renderIcon("ui-folder", "resource-browser-icon")}<span>${escapeHtml(entry.dir.name)}</span></div>`
    + `</div></div></div>`;
}

export function renderPickerAllList(
  ctx: PickerRenderContext,
  resetScroll: boolean,
  targetScrollTop?: number,
): void {
  const { list, options, effectiveFilter: filter, selectedResourceId: selectedId, folders } = ctx;
  const resourceType = options.resourceType;
  const raw = uiState.resourceLibrary[resourceType] ?? [];
  const dedup = deduplicateResourcesByHashAndPath(raw, { preferredResourceIds: selectedId ? [selectedId] : [] });
  const rowContext = buildPickerLibraryRowContext(ctx.resourceUsageInfo, ctx.isResourceFavorite);
  const filterContext = { usedKeys: rowContext.usedKeys ?? new Set<string>() };
  const libRows = filterLibraryRows(
    dedup.deduped.map((res) => rowFromLibraryResource(res, resourceType, rowContext)),
    filter,
    filterContext,
  );

  const wantsIndex = ctx.isIndexView;
  const listing = wantsIndex ? folders.indexListing : null;
  const loading = Boolean(wantsIndex && (!listing || (listing.loading && !listing.files.length)));
  const folderRowState = buildPickerFolderRowState(options, null, folders, true, ctx.expandedFolderItemPath, ctx.isResourceFavorite);
  const fileCtx = { ...folderRowContext(folderRowState), showFolder: true, basePath: "" };
  const idxFiles = wantsIndex && listing ? listing.files.filter((f) => f.resourceType === resourceType) : [];
  const idxRows = idxFiles.map((file) => rowFromFolderFile(file, fileCtx));
  const merged = mergeAllRows({
    libraryRows: libRows,
    indexRows: idxRows,
    indexTotal: wantsIndex && listing ? listing.total : 0,
    indexHasMore: Boolean(wantsIndex && listing?.hasMore),
    sort: filter.sort,
  });

  const listedFiles: FolderListingFile[] = [];
  const entries: FolderVirtualEntry[] = [];
  const navItems: ResourceNavigationState["items"] = [];
  for (const row of merged.rows) {
    if (row.origin === "library" && row.resource) {
      entries.push({ key: row.key, kind: "library", resource: row.resource });
      if (!row.resource.fileMissing) navItems.push({ resourceId: row.resource.id });
    } else if (row.origin === "file" && row.file) {
      listedFiles.push(row.file);
      entries.push({ key: row.key, kind: "file", file: row.file });
      if (isRowAvailable(row)) navItems.push({ filePath: row.file.path });
    }
  }
  if (merged.hasMore || (loading && entries.length > 0)) {
    entries.push({ key: "foot", kind: "foot", text: tr("library.loadingMore") });
  }

  ctx.setListedFolderFiles(listedFiles);
  ctx.recordLibraryNavigation(
    resourceType,
    filter.category,
    slotLibraryCategoryHint(options),
    { resourceType, items: navItems },
    dedup.aliasById,
  );
  ctx.rememberNavigationView(folders.folderContextKey, "library");

  const total = Math.max(pickerAllCount(resourceType), merged.shown);
  const empty: EmptyState | null = entries.length
    ? null
    : loading ? "loading" : isFilterActive(filter) ? "no-match" : "library-empty";
  ctx.drawToolbar(merged.shown, total, empty);
  ctx.clearRowStateCache();
  if (empty) {
    ctx.folderVirtualList.setEntries([]);
    list.classList.remove("is-virtualized");
    list.innerHTML = empty === "loading"
      ? renderEmpty("loading")
      : empty === "no-match"
        ? `<div class="results-empty resource-browser-empty">${trHtml("library.nothingMatchesClearTheSearch")}</div>`
        : `<div class="results-empty resource-browser-empty">${trHtml("library.nothingInYourLibraryYet")}</div>`;
    return;
  }

  if (resetScroll) ctx.folderVirtualList.resetMeasurements();
  ctx.folderVirtualList.setEntries(entries);
  ctx.folderVirtualList.renderWindow(targetScrollTop !== undefined ? targetScrollTop : (resetScroll ? 0 : list.scrollTop));
  ctx.observeVisibleUsage(resourceType);
}

export function renderPickerFoldersList(
  ctx: PickerRenderContext,
  resetScroll: boolean,
  targetScrollTop?: number,
): void {
  const { list, options, folders, activeFolderRoot: root, isIndexView: indexed } = ctx;
  let entries: FolderVirtualEntry[] = [];
  let listedFiles: FolderListingFile[] = [];
  let shown = 0;
  let total = 0;
  let empty: EmptyState | null = null;
  let message = "";

  if (indexed) {
    const listing = folders.indexListing;
    if (!listing || (listing.loading && !listing.files.length)) {
      empty = "loading";
    } else {
      listedFiles = listing.files.filter((f) => f.resourceType === options.resourceType);
      entries = listedFiles.map((file) => ({ key: `file:${file.path}`, kind: "file" as const, file }));
      shown = listing.total;
      total = listing.total;
      if (!listedFiles.length) {
        empty = isFilterActive(ctx.effectiveFilter) || Boolean(root)
          ? "no-match"
          : getFolderRoots().length ? "index-empty" : "no-folders";
      }
    }
  } else {
    const listing = folders.folderListing;
    if (!root) {
      empty = "no-folders";
    } else if (folders.folderLoading && !listing) {
      empty = "loading";
    } else if (!listing) {
      empty = "error";
      message = folders.folderError;
    } else {
      const sortedFiles = filterFolderFiles(listing.files, { ...ctx.filter, type: "all" });
      const rowState = buildPickerFolderRowState(
        options, root, folders, indexed, ctx.expandedFolderItemPath, ctx.isResourceFavorite,
      );
      const groups = groupFolderFiles(sortedFiles, (file) => folderFileTone3000Details(file, rowState));
      const query = ctx.filter.query.trim().toLowerCase();
      const dirs = query ? listing.dirs.filter((d) => d.name.toLowerCase().includes(query)) : listing.dirs;
      const dirEntries: FolderVirtualEntry[] = dirs.map((dir) => ({ key: `dir:${dir.path}`, kind: "dir", dir }));
      entries = [...dirEntries, ...folderVirtualEntries(groups, {
        toggled: ctx.groupToggles,
        selectedPath: folders.selectedFolderPath,
        openAll: Boolean(query),
      })];
      listedFiles = folderFilesInListOrder(groups).filter((f) => f.resourceType === options.resourceType);
      shown = listedFiles.length;
      total = listing.files.filter((f) => f.resourceType === options.resourceType).length;
      if (!entries.length) empty = listing.files.length ? "no-match" : "folder-empty";
    }
  }

  ctx.setListedFolderFiles(listedFiles);
  if (listedFiles.length > 0) {
    folders.folderNavigationStates.set(folders.folderContextKey, {
      resourceType: options.resourceType,
      items: listedFiles.map((file) => {
        const match = folderFileLibraryMatch(file);
        return { filePath: file.path, resourceId: match.inLibrary ? match.id : undefined };
      }),
    });
    ctx.rememberNavigationView(folders.folderContextKey, "folder");
  }

  ctx.drawToolbar(shown, total, empty);
  ctx.clearRowStateCache();
  if (empty) {
    ctx.folderVirtualList.setEntries([]);
    list.classList.remove("is-virtualized");
    list.innerHTML = renderEmpty(empty, message);
    return;
  }

  if (resetScroll) ctx.folderVirtualList.resetMeasurements();
  ctx.folderVirtualList.setEntries(entries);
  ctx.folderVirtualList.renderWindow(targetScrollTop !== undefined ? targetScrollTop : (resetScroll ? 0 : list.scrollTop));
}

export function applyPickerLibrarySelectionHighlight(
  list: HTMLElement,
  resourceType: ResourceType,
  selectedId: string,
  clearFiles: boolean,
): void {
  const dedup = deduplicateResourcesByHashAndPath(uiState.resourceLibrary[resourceType] ?? [], { preferredResourceIds: selectedId ? [selectedId] : [] });
  const resolvedId = resolveResourceIdAlias(selectedId, dedup.aliasById);
  list.querySelectorAll<HTMLElement>(".resource-browser-item-row[data-resource-id]").forEach((row) => {
    const id = row.dataset.resourceId ?? "";
    const isSelected = Boolean(id) && (id === selectedId || id === resolvedId);
    row.classList.toggle("is-selected", isSelected);
    const btn = row.querySelector<HTMLElement>(".resource-browser-item-select");
    btn?.classList.toggle("is-active", isSelected);
    btn?.setAttribute("aria-pressed", isSelected ? "true" : "false");
  });
  if (clearFiles) {
    list.querySelectorAll<HTMLElement>('[data-kind="file"][data-path]').forEach((entry) => {
      entry.classList.remove("is-previewing", "is-selected");
      const btn = entry.querySelector<HTMLElement>(".resource-browser-folder-select-preview");
      btn?.classList.remove("is-active");
      btn?.setAttribute("aria-pressed", "false");
    });
  }
}

export function applyPickerFolderSelectionHighlight(
  list: HTMLElement,
  selectedPath: string,
  previewPath: string | null,
  clearLibrary: boolean,
): void {
  list.querySelectorAll<HTMLElement>('[data-kind="file"][data-path]').forEach((entry) => {
    const p = entry.dataset.path ?? "";
    const isSelected = Boolean(p) && selectedPath === p;
    entry.classList.toggle("is-previewing", Boolean(p) && previewPath === p);
    entry.classList.toggle("is-selected", isSelected);
    const btn = entry.querySelector<HTMLElement>(".resource-browser-folder-select-preview");
    btn?.classList.toggle("is-active", isSelected);
    btn?.setAttribute("aria-pressed", isSelected ? "true" : "false");
  });
  if (clearLibrary) {
    list.querySelectorAll<HTMLElement>(".resource-browser-item-row[data-resource-id]").forEach((row) => {
      row.classList.remove("is-selected");
      const btn = row.querySelector<HTMLElement>(".resource-browser-item-select");
      btn?.classList.remove("is-active");
      btn?.setAttribute("aria-pressed", "false");
    });
  }
}
