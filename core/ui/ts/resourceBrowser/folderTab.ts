/**
 * The Folder tab of the slot's resource dialog: one folder at a time, or the index across
 * subfolders and every saved folder (paged by the engine), with breadcrumbs, sorting, tag
 * filters, tagging that stays with the file, Tone3000 lookup and keyboard auditioning. Its rows
 * are the shared ones (resourceRow.ts) in pick mode; the Models & IRs page has its own list.
 */

import { postMessage } from "../bridge.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import { escapeHtml } from "../utils.js";
import { openPopupMenu } from "../popupMenu.js";
import { renderIcon } from "../iconAssets.js";
import type { EditPopoverOptions } from "./editPopover.js";
import { dispatchResourceItemDragStart, type ResourceItemDragPayload } from "../signalPath/resourceItemDragEvents.js";
import { isDoubleClickExempt } from "./helpers.js";
import { renderFolderRootOptions, toggleDefaultFolder, updateFolderDefaultControls } from "./folderRootControls.js";
import {
  addFolderRoot, getActiveRoot, getActiveRootId, getFolderRoots, normalizeFolderPath, rememberFolderLocation,
  removeFolderRoot, resolveFolderDefaultLocation, resolveFolderStartLocation, setActiveRootId,
} from "./folderRoots.js";
import type { FolderRowState } from "./folderRows.js";
import {
  folderFileLibraryEntry, folderFileLibraryMatch, folderFileTone3000Details, folderRowContext, getFolderFileTags,
  renderFolderFileRow, renderFolderTagFilters,
} from "./folderRows.js";
import { folderFilesInListOrder, folderVirtualEntries, groupFolderFiles, renderFolderGroupHeader } from "./folderGroups.js";
import {
  buildFolderTransferPayload, folderFileTitle, folderIndexQuery, indexReplyTagCounts, matchesFolderSearch, matchesFolderStatus,
  openLocalFolderTagManager, renderClickableBreadcrumbs, sendLocalIndexEdit, sortFolderFiles,
  type FolderSearchScope, type FolderSortMode, type FolderStatusFilter,
} from "./folderSuperpowers.js";
import {
  canLookUpFolderFile, FOLDER_LOOKUP_BATCH, folderFileTone3000Metadata, isFolderLookupRunning,
  lookUpFolderFileOnTone3000, lookUpFolderFiles, needsFolderLookup,
} from "./folderTone3000.js";
import { resourceRowMenu, rowFromFolderFile, type ResourceRow, type ResourceRowMenuAction } from "./resourceRow.js";
import { confirmRemoveFolder, copyPath, removeRowFromIndex, revealPath } from "./rowActions.js";
import { DEFAULT_RESOURCE_CONTEXT_KEY, FOLDER_VIRTUAL_ESTIMATED_DIR_HEIGHT, FOLDER_VIRTUAL_ESTIMATED_FILE_HEIGHT } from "./settings.js";
import { countTags, normalizeTagKey, type TagCountEntry } from "./tagBar.js";
import { VirtualList } from "./virtualList.js";
import type {
  FolderListing, FolderListingFile, FolderVirtualEntry, LocalIndexResultsPayload,
  ResourceBrowserOptions, ResourceNavigationState, ResourceType,
} from "./types.js";

export interface FolderTabHost {
  getOptions(): ResourceBrowserOptions | null;
  setLibraryPreviewActive(active: boolean): void;
  closeModal(): void;
  isResourceFavorite(resourceId: string): boolean;
  setResourceFavorite(resourceId: string, isFavorite: boolean): void;
  renderLibraryList(): void;
  openEditPopover(resourceId: string, resourceType: ResourceType): void;
  openEditPopoverForValues(options: EditPopoverOptions): void;
  resolveDefaultImportCategory(fallbackCategory: string): string;
  updateSelectButtonState(): void;
  rememberNavigationView(contextKey: string, view: "library" | "folder" | "tone3000"): void;
  idPrefix?: string;
  isActive?: () => boolean;
}

/** A page of index results; the next is asked for as the list nears its end. */
const NEAR_END_PX = 900;

export class FolderTab {
  private readonly virtualList = new VirtualList<FolderVirtualEntry>({
    getScrollElement: () => this.folderList,
    estimateHeight: (entry) => (entry.kind === "dir"
      ? FOLDER_VIRTUAL_ESTIMATED_DIR_HEIGHT
      : FOLDER_VIRTUAL_ESTIMATED_FILE_HEIGHT + (entry.kind === "file" && this.expandedFolderItemPath === entry.file.path ? 140 : 0)),
    renderEntry: (entry) => this.renderEntry(entry),
  });

  /** One pass of the window shares one row state. */
  private rowStateForPass: FolderRowState | null = null;

  private renderEntry(entry: FolderVirtualEntry): string {
    if (!this.rowStateForPass) {
      this.rowStateForPass = this.folderRowState();
      queueMicrotask(() => { this.rowStateForPass = null; });
    }
    const rowState = this.rowStateForPass;
    if (entry.kind === "file") return renderFolderFileRow(entry.file, rowState, entry.groupMember);
    if (entry.kind === "group") return renderFolderGroupHeader(entry, folderFileLibraryEntry);
    const lastVisited = Boolean(rowState.lastVisitedDirPath && normalizeFolderPath(entry.dir.path) === rowState.lastVisitedDirPath);
    return `<div class="resource-browser-folder-entry${lastVisited ? " is-last-visited" : ""}" data-kind="dir" data-path="${escapeHtml(entry.dir.path)}">`
      + `<div class="results-item resource-browser-item resource-browser-folder-dir-row"><div class="results-item-main resource-browser-item-info">`
      + `<div class="results-item-title resource-browser-item-title">${renderIcon("folder", "resource-browser-icon")}<span>${escapeHtml(entry.dir.name)}</span></div>`
      + `</div></div></div>`;
  }

  constructor(private readonly host: FolderTabHost) {}

  folderPreviewActive = false;
  folderPreviewPath: string | null = null;
  pendingFolderSelectPath: string | null = null;
  pendingFolderFavoritePaths = new Set<string>();
  selectedFolderPath = "";
  folderList: HTMLElement | null = null;
  folderCurrentPath = "";
  folderTagFilters: Set<string> = new Set();
  folderListing: FolderListing | null = null;
  folderNavigationStates: Map<string, ResourceNavigationState> = new Map();
  folderContextKey: string = DEFAULT_RESOURCE_CONTEXT_KEY;
  folderListingFallbackAttempted = false;

  private folderRootSelect: HTMLSelectElement | null = null;
  private folderAddBtn: HTMLButtonElement | null = null;
  private folderRemoveBtn: HTMLButtonElement | null = null;
  private folderSearch: HTMLInputElement | null = null;
  private folderScopeSelect: HTMLSelectElement | null = null;
  private folderSortSelect: HTMLSelectElement | null = null;
  private folderStatusSelect: HTMLSelectElement | null = null;
  private folderUpBtn: HTMLButtonElement | null = null;
  private folderGoDefaultBtn: HTMLButtonElement | null = null;
  private folderSetDefaultBtn: HTMLButtonElement | null = null;
  private folderPathLabel: HTMLElement | null = null;
  private folderTagFilterBar: HTMLElement | null = null;
  private folderStatus: HTMLElement | null = null;
  private folderLookupBtn: HTMLButtonElement | null = null;

  private listedFiles: FolderListingFile[] = [];
  private indexedResults: FolderListingFile[] | null = null;
  private indexedTagCounts: TagCountEntry[] = [];
  /** Every match, as the engine counts them; the rows held may be fewer. */
  private indexedTotalMatches = 0;
  private indexedHasMore = false;
  private indexedPageLoading = false;
  private indexedLoading = false;
  private indexedQuerySeq = 0;
  private indexedQueryTimer: ReturnType<typeof setTimeout> | null = null;
  /** The file whose every location is listed, after its "N copies" badge was pressed. */
  private copiesOf: { contentHash: string; name: string } | null = null;
  private lookupProgress = "";
  private readonly groupToggles = new Map<string, boolean>();
  private folderLoading = false;
  private folderRenderQueued = false;
  private expandedFolderItemPath: string | null = null;
  private readonly folderScrollPositions = new Map<string, number>();
  private readonly lastVisitedChildByParent = new Map<string, string>();
  private pendingRestoreScroll = false;

  private getScope(): FolderSearchScope {
    const val = this.folderScopeSelect?.value ?? "folder";
    return val === "subfolders" || val === "all" ? val : "folder";
  }

  private getSortMode(): FolderSortMode {
    const val = this.folderSortSelect?.value ?? "name";
    return val === "modified" || val === "size" || val === "library" ? val : "name";
  }

  getActiveStatusFilter(): FolderStatusFilter {
    const val = this.folderStatusSelect?.value ?? "all";
    if (
      val === "in-library" || val === "not-in-library" || val === "favorites"
      || val === "matched" || val === "duplicates" || val === "missing" || val === "offline"
    ) {
      return val;
    }
    return "all";
  }

  refreshCurrentView(): void {
    this.renderFolderPath();
    if (this.isIndexedQueryMode()) {
      this.requestIndexedQuery(true);
    } else if (this.folderListing?.path) {
      this.renderFolderList(true);
    }
  }

  private isIndexedQueryMode(): boolean {
    const scope = this.getScope();
    const status = this.getActiveStatusFilter();
    return this.copiesOf !== null || scope !== "folder" || status === "duplicates" || status === "missing" || status === "offline";
  }

  private folderRowState(): FolderRowState {
    const currentNorm = this.folderListing?.path ? normalizeFolderPath(this.folderListing.path) : "";
    const isIndexed = this.isIndexedQueryMode();
    return {
      wantedResourceType: this.host.getOptions()?.resourceType ?? null,
      isIndexedSearch: isIndexed,
      basePath: this.getScope() === "subfolders"
        ? (this.folderListing?.path || this.folderCurrentPath || getActiveRoot()?.path || "")
        : (getActiveRoot()?.path || ""),
      previewPath: this.folderPreviewPath,
      selectedPath: this.selectedFolderPath,
      expandedPath: this.expandedFolderItemPath,
      lastVisitedDirPath: currentNorm ? (this.lastVisitedChildByParent.get(currentNorm) ?? null) : null,
      isResourceFavorite: (resourceId) => this.host.isResourceFavorite(resourceId),
      tone3000: isFeatureEnabled(Features.Tone3000)
        ? { canLookUp: canLookUpFolderFile, metadataFor: folderFileTone3000Metadata }
        : undefined,
    };
  }

  initialize(): void {
    const prefix = this.host.idPrefix ?? "resource-browser-folder-";
    this.folderRootSelect = document.getElementById(`${prefix}root`) as HTMLSelectElement | null;
    this.folderAddBtn = document.getElementById(`${prefix}add`) as HTMLButtonElement | null;
    this.folderRemoveBtn = document.getElementById(`${prefix}remove`) as HTMLButtonElement | null;
    this.folderSearch = document.getElementById(`${prefix}search`) as HTMLInputElement | null;
    this.folderScopeSelect = document.getElementById(`${prefix}scope`) as HTMLSelectElement | null;
    this.folderSortSelect = document.getElementById(`${prefix}sort`) as HTMLSelectElement | null;
    this.folderStatusSelect = document.getElementById(`${prefix}status-filter`) as HTMLSelectElement | null;
    this.folderUpBtn = document.getElementById(`${prefix}up`) as HTMLButtonElement | null;
    this.folderGoDefaultBtn = document.getElementById(`${prefix}go-default`) as HTMLButtonElement | null;
    this.folderSetDefaultBtn = document.getElementById(`${prefix}set-default`) as HTMLButtonElement | null;
    this.folderPathLabel = document.getElementById(`${prefix}path`);
    this.folderTagFilterBar = document.getElementById(`${prefix}tag-filters`);
    this.folderStatus = document.getElementById(`${prefix}status`);
    this.folderList = document.getElementById(`${prefix}list`);
    this.folderLookupBtn = document.getElementById(`${prefix}lookup`) as HTMLButtonElement | null;

    this.folderLookupBtn?.addEventListener("click", () => void this.lookUpListedFiles());
    this.folderAddBtn?.addEventListener("click", () => postMessage({ type: "browseResourceFolder" }));
    this.folderRemoveBtn?.addEventListener("click", () => void this.removeActiveFolderRoot());
    this.folderRootSelect?.addEventListener("change", () => this.onFolderRootChanged());
    this.folderUpBtn?.addEventListener("click", () => this.navigateFolderUp());
    this.folderGoDefaultBtn?.addEventListener("click", () => this.goToDefaultFolder());
    this.folderSetDefaultBtn?.addEventListener("click", () => this.toggleDefaultFolder());
    this.folderSearch?.addEventListener("input", () => {
      this.copiesOf = null;
      if (this.isIndexedQueryMode()) this.requestIndexedQuery(false);
      else this.renderFolderList(true);
    });
    this.folderScopeSelect?.addEventListener("change", () => {
      this.copiesOf = null;
      this.refreshCurrentView();
    });
    this.folderStatus?.addEventListener("click", (event) => {
      if (!(event.target as Element | null)?.closest("[data-clear-copies]")) return;
      this.copiesOf = null;
      this.refreshCurrentView();
    });
    this.folderSortSelect?.addEventListener("change", () => {
      // The engine puts a paged result in order, so a new order is a new query.
      if (this.isIndexedQueryMode()) this.requestIndexedQuery(true);
      else this.renderFolderList(true);
    });
    this.folderStatusSelect?.addEventListener("change", () => {
      this.copiesOf = null;
      this.refreshCurrentView();
    });
    this.folderPathLabel?.addEventListener("click", (event) => {
      const crumb = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-crumb-path]");
      const crumbPath = crumb?.dataset.crumbPath ?? "";
      if (!crumbPath) return;
      this.exitIndexedViewToFolder(crumbPath);
    });
    this.folderTagFilterBar?.addEventListener("click", (event) => this.handleTagBarClick(event));
    this.folderList?.addEventListener("click", (event) => this.handleFolderClick(event));
    this.folderList?.addEventListener("dblclick", (event) => this.handleFolderDoubleClick(event));
    this.folderList?.addEventListener("keydown", (event) => this.handleFolderKeyDown(event));
    this.folderList?.addEventListener("pointerdown", (event: PointerEvent) => this.handleFolderPointerDown(event));
    this.folderList?.addEventListener("contextmenu", (event) => this.handleFolderContextMenu(event));
    this.folderList?.addEventListener("scroll", () => {
      this.saveCurrentScrollPosition();
      this.virtualList.queueWindowRender();
      if (this.isIndexedQueryMode() && this.virtualList.distanceFromEnd() < NEAR_END_PX) this.requestNextIndexedPage();
    }, { passive: true });

    document.addEventListener("resource-browser:folder-listing", this.handleFolderListingEvent as EventListener);
    document.addEventListener("resource-browser:folder-metadata", this.handleFolderMetadataEvent as EventListener);
    document.addEventListener("resource-browser:folder-listing-failed", this.handleFolderListingFailedEvent as EventListener);
    document.addEventListener("resource-browser:folder-picked", this.handleFolderPickedEvent as EventListener);
    document.addEventListener("resource-browser:local-index-results", this.handleLocalIndexResultsEvent as EventListener);
  }

  private exitIndexedViewToFolder(targetPath: string): void {
    this.copiesOf = null;
    if (this.folderScopeSelect) this.folderScopeSelect.value = "folder";
    const status = this.getActiveStatusFilter();
    if (status === "duplicates" || status === "missing" || status === "offline") {
      if (this.folderStatusSelect) this.folderStatusSelect.value = "all";
    }
    this.navigateFolderTo(targetPath);
  }

  private handleTagBarClick(event: Event): void {
    const chip = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>(".preset-tag-filter-chip");
    if (!chip) return;
    const tag = chip.dataset.tag ?? "";
    if (tag === "__manage__") {
      openLocalFolderTagManager({
        getTagCounts: () => this.currentTagCounts(),
        activeTags: this.folderTagFilters,
        onFiltersChanged: () => this.refreshCurrentView(),
        onTagsMutated: () => {
          if (this.isIndexedQueryMode()) this.requestIndexedQuery(true);
          else if (this.folderListing?.path) postMessage({ type: "listResourceFolder", path: this.folderListing.path });
        },
      });
      return;
    }
    if (!tag || tag === "__clear__") {
      this.folderTagFilters.clear();
    } else {
      const norm = normalizeTagKey(tag);
      const existing = Array.from(this.folderTagFilters).find((t) => normalizeTagKey(t) === norm);
      if (existing) this.folderTagFilters.delete(existing);
      else this.folderTagFilters.add(tag);
    }
    this.refreshCurrentView();
  }

  private currentTagCounts(): TagCountEntry[] {
    if (this.isIndexedQueryMode() && this.indexedTagCounts.length) {
      return this.indexedTagCounts;
    }
    const source = this.isIndexedQueryMode() ? (this.indexedResults ?? []) : (this.folderListing?.files ?? []);
    return countTags(source.map((f) => getFolderFileTags(f)));
  }

  private findFileByPath(path: string): FolderListingFile | undefined {
    return this.listedFiles.find((f) => f.path === path)
      ?? this.indexedResults?.find((f) => f.path === path)
      ?? this.folderListing?.files.find((f) => f.path === path);
  }

  private indexedQueryMessage(offset: number): Record<string, unknown> {
    return folderIndexQuery({
      scope: this.getScope(),
      status: this.getActiveStatusFilter(),
      sort: this.getSortMode(),
      folderPath: this.folderListing?.path || this.folderCurrentPath || getActiveRoot()?.path || "",
      query: this.folderSearch?.value ?? "",
      resourceType: this.host.getOptions()?.resourceType ?? "",
      tags: Array.from(this.folderTagFilters),
      copiesOfHash: this.copiesOf?.contentHash ?? "",
      offset,
      requestId: String(this.indexedQuerySeq),
    });
  }

  private requestIndexedQuery(immediate: boolean): void {
    if (this.indexedQueryTimer) {
      clearTimeout(this.indexedQueryTimer);
      this.indexedQueryTimer = null;
    }
    const run = (): void => {
      this.indexedLoading = true;
      this.indexedPageLoading = false;
      this.indexedQuerySeq += 1;
      if (this.folderStatus) this.folderStatus.textContent = "Loading…";
      postMessage(this.indexedQueryMessage(0));
    };
    if (immediate) run();
    else this.indexedQueryTimer = setTimeout(run, 140);
  }

  /** The next page of the same query, once the list nears its end. */
  private requestNextIndexedPage(): void {
    if (!this.indexedHasMore || this.indexedLoading || this.indexedPageLoading || !this.indexedResults) return;
    this.indexedPageLoading = true;
    postMessage(this.indexedQueryMessage(this.indexedResults.length));
  }

  private handleLocalIndexResultsEvent = (event: Event): void => {
    if (this.host.isActive && !this.host.isActive()) return;
    const detail = (event as CustomEvent<LocalIndexResultsPayload>).detail;
    if (!detail) return;
    if (detail.requestId && detail.requestId !== String(this.indexedQuerySeq)) return;
    const files = Array.isArray(detail.files) ? detail.files : [];
    const offset = typeof detail.offset === "number" && detail.offset > 0 ? detail.offset : 0;
    const continues = this.indexedPageLoading && offset > 0 && offset === (this.indexedResults?.length ?? 0);
    this.indexedLoading = false;
    this.indexedPageLoading = false;
    this.indexedResults = continues ? [...(this.indexedResults ?? []), ...files] : files;
    if (!continues) this.indexedTagCounts = indexReplyTagCounts(detail.tagCounts);
    // An engine that does not page says nothing of a total: what it sent is all there is.
    this.indexedTotalMatches = typeof detail.total === "number" ? Math.max(detail.total, this.indexedResults.length) : this.indexedResults.length;
    this.indexedHasMore = typeof detail.hasMore === "boolean"
      ? detail.hasMore && files.length > 0
      : typeof detail.total === "number" && this.indexedResults.length < detail.total && files.length > 0;
    if (continues) {
      this.renderFolderList();
      return;
    }
    this.virtualList.resetMeasurements();
    this.renderFolderList(true, 0);
  };

  private saveCurrentScrollPosition(): void {
    const currentPath = this.folderListing?.path;
    if (!currentPath || !this.folderList || this.isIndexedQueryMode()) return;
    this.folderScrollPositions.set(normalizeFolderPath(currentPath), this.folderList.scrollTop);
  }

  private handleFolderListingEvent = (event: Event): void => {
    if (this.host.isActive && !this.host.isActive()) return;
    const listing = (event as CustomEvent<FolderListing>).detail;
    if (!listing || typeof listing.path !== "string") return;
    this.folderLoading = false;
    this.folderListing = {
      path: listing.path,
      parent: listing.parent ?? "",
      name: listing.name ?? listing.path,
      dirs: Array.isArray(listing.dirs) ? listing.dirs : [],
      files: Array.isArray(listing.files) ? listing.files : [],
      truncated: Boolean(listing.truncated),
    };
    this.virtualList.resetMeasurements();
    const restoreScrollTop = this.pendingRestoreScroll
      ? (this.folderScrollPositions.get(normalizeFolderPath(listing.path)) ?? 0)
      : 0;
    this.pendingRestoreScroll = false;
    this.folderCurrentPath = listing.path;
    this.folderListingFallbackAttempted = false;
    rememberFolderLocation(this.folderContextKey, listing.path);
    this.renderFolderPath();
    if (this.isIndexedQueryMode()) this.requestIndexedQuery(true);
    else this.renderFolderList(true, restoreScrollTop);
  };

  private handleFolderMetadataEvent = (event: Event): void => {
    const detail = (event as CustomEvent<{ path?: string; items?: Array<{ path?: string; metadata?: Record<string, string> }> }>).detail;
    if (!detail || !Array.isArray(detail.items) || !detail.items.length || !this.folderListing) return;
    const norm = (p: string): string => p.replace(/\\/g, "/").toLowerCase();
    if (typeof detail.path === "string" && norm(detail.path) !== norm(this.folderListing.path)) return;
    const byPath = new Map(this.folderListing.files.map((f) => [norm(f.path), f]));
    let changed = false;
    for (const item of detail.items) {
      if (!item || typeof item.path !== "string") continue;
      const file = byPath.get(norm(item.path));
      if (!file) continue;
      file.metadata = item.metadata && typeof item.metadata === "object" ? item.metadata : {};
      file.metadataPending = false;
      changed = true;
    }
    if (changed) this.queueFolderListRender();
  };

  private queueFolderListRender(): void {
    if (this.folderRenderQueued) return;
    this.folderRenderQueued = true;
    requestAnimationFrame(() => {
      this.folderRenderQueued = false;
      this.renderFolderList();
    });
  }

  private handleFolderListingFailedEvent = (event: Event): void => {
    if (this.host.isActive && !this.host.isActive()) return;
    const detail = (event as CustomEvent<{ path?: string; message?: string }>).detail;
    this.folderLoading = false;
    this.folderListing = null;
    const activeRoot = getActiveRoot();
    if (activeRoot && !this.folderListingFallbackAttempted
      && normalizeFolderPath(this.folderCurrentPath) !== normalizeFolderPath(activeRoot.path)) {
      this.folderListingFallbackAttempted = true;
      this.requestFolderListing(activeRoot.path);
      return;
    }
    if (this.folderStatus) {
      this.folderStatus.textContent = detail?.message ? `Error: ${detail.message}` : "Unable to read folder.";
    }
    if (this.folderList) this.folderList.innerHTML = "";
  };

  private handleFolderPickedEvent = (event: Event): void => {
    if (this.host.isActive && !this.host.isActive()) return;
    const detail = (event as CustomEvent<{ success?: boolean; path?: string; name?: string }>).detail;
    if (!detail?.success || !detail.path) return;
    this.addFolderRoot(detail.path, detail.name ?? detail.path);
  };

  private openFolderEditPopover(path: string, resourceType: ResourceType): void {
    const file = this.findFileByPath(path);
    if (!file) {
      showNotification("Edit failed", "File no longer exists in this view.");
      return;
    }
    const match = folderFileLibraryMatch(file);
    if (match.inLibrary && match.id) {
      this.host.openEditPopover(match.id, resourceType);
      return;
    }
    this.host.openEditPopoverForValues({
      resourceId: "",
      resourceType,
      name: this.folderFileDisplayName(path),
      category: file.category || this.slotCategory(resourceType),
      tags: getFolderFileTags(file),
      folderPath: path,
      onSaveFolder: (values) => {
        sendLocalIndexEdit(file, values);
        this.renderFolderList();
      },
    });
  }

  initFolderTab(): void {
    const { root, path } = resolveFolderStartLocation(this.folderContextKey);
    if (root && root.id !== getActiveRootId()) setActiveRootId(root.id);
    this.renderFolderRootOptions();
    if (!root) {
      this.folderListing = null;
      this.folderCurrentPath = "";
      this.renderFolderPath();
      if (this.isIndexedQueryMode()) this.requestIndexedQuery(true);
      else this.renderFolderList();
      return;
    }
    const target = this.folderCurrentPath || path;
    this.pendingRestoreScroll = true;
    this.requestFolderListing(target);
  }

  private renderFolderRootOptions(): void {
    renderFolderRootOptions(this.folderRootSelect, this.folderRemoveBtn, this.folderContextKey);
  }

  private addFolderRoot(path: string, name: string): void {
    const { root } = addFolderRoot(path, name);
    setActiveRootId(root.id);
    this.folderCurrentPath = root.path;
    this.pendingRestoreScroll = false;
    this.renderFolderRootOptions();
    this.requestFolderListing(root.path);
  }

  private async removeActiveFolderRoot(): Promise<void> {
    const activeRoot = getActiveRoot();
    if (!activeRoot || !(await confirmRemoveFolder(activeRoot.label || activeRoot.path))) return;
    const next = removeFolderRoot(activeRoot.id)[0] ?? null;
    setActiveRootId(next?.id ?? "");
    this.folderCurrentPath = next?.path ?? "";
    this.folderListing = null;
    this.pendingRestoreScroll = false;
    this.renderFolderRootOptions();
    if (next) this.requestFolderListing(next.path);
    else { this.renderFolderPath(); this.renderFolderList(); }
  }

  private onFolderRootChanged(): void {
    const root = getFolderRoots().find((r) => r.id === (this.folderRootSelect?.value ?? ""));
    if (!root) return;
    this.copiesOf = null;
    this.saveCurrentScrollPosition();
    setActiveRootId(root.id);
    this.folderCurrentPath = root.path;
    this.pendingRestoreScroll = false;
    this.requestFolderListing(root.path);
  }

  private toggleDefaultFolder(): void {
    toggleDefaultFolder(this.folderContextKey, this.folderListing?.path || this.folderCurrentPath);
    this.renderFolderRootOptions();
    this.updateFolderDefaultControls();
  }

  private goToDefaultFolder(): void {
    const defaultLoc = resolveFolderDefaultLocation(this.folderContextKey);
    if (!defaultLoc) return;
    this.saveCurrentScrollPosition();
    if (defaultLoc.root.id !== getActiveRootId()) {
      setActiveRootId(defaultLoc.root.id);
      this.renderFolderRootOptions();
    }
    this.folderCurrentPath = defaultLoc.path;
    this.pendingRestoreScroll = false;
    this.requestFolderListing(defaultLoc.path);
  }

  private navigateFolderUp(): void {
    const parent = this.folderListing?.parent ?? "";
    if (!parent) return;
    const activeRoot = getActiveRoot();
    if (activeRoot && normalizeFolderPath(this.folderListing?.path ?? "") === normalizeFolderPath(activeRoot.path)) return;
    if (this.folderListing?.path) {
      this.lastVisitedChildByParent.set(normalizeFolderPath(parent), normalizeFolderPath(this.folderListing.path));
    }
    this.pendingRestoreScroll = true;
    this.requestFolderListing(parent);
  }

  private navigateFolderTo(path: string): void {
    this.saveCurrentScrollPosition();
    if (this.folderListing?.path) {
      this.lastVisitedChildByParent.set(normalizeFolderPath(this.folderListing.path), normalizeFolderPath(path));
    }
    this.pendingRestoreScroll = false;
    this.requestFolderListing(path);
  }

  private requestFolderListing(path: string): void {
    if (!path) return;
    this.folderLoading = true;
    this.folderCurrentPath = path;
    this.renderFolderPath();
    if (this.folderStatus) this.folderStatus.textContent = "Loading…";
    if (this.folderList) this.folderList.innerHTML = `<div class="resource-browser-empty">Loading…</div>`;
    postMessage({ type: "listResourceFolder", path });
  }

  private renderFolderPath(): void {
    const activeRoot = getActiveRoot();
    const currentPath = this.folderListing?.path ?? this.folderCurrentPath ?? "";
    renderClickableBreadcrumbs(this.folderPathLabel, currentPath, activeRoot?.path ?? "", activeRoot?.label, this.copiesOf ? "all" : this.getScope());
    if (this.folderUpBtn) {
      const atRoot = activeRoot ? normalizeFolderPath(currentPath) === normalizeFolderPath(activeRoot.path) : true;
      this.folderUpBtn.disabled = !this.folderListing?.parent || atRoot;
    }
    this.updateFolderDefaultControls();
  }

  private updateFolderDefaultControls(): void {
    updateFolderDefaultControls(this.folderSetDefaultBtn, this.folderGoDefaultBtn, this.folderContextKey, this.folderListing?.path || this.folderCurrentPath);
  }

  renderFolderList(resetVirtualScroll = false, targetScrollTop = 0): void {
    if (!this.folderList) return;
    const indexedMode = this.isIndexedQueryMode();
    if ((!indexedMode && this.folderLoading) || (indexedMode && this.indexedLoading)) return;

    // What the rows are drawn from may have changed since the last pass.
    this.rowStateForPass = null;
    this.listedFiles = [];
    this.updateLookupButton();
    const rowState = this.folderRowState();
    const query = (this.folderSearch?.value ?? "").trim().toLowerCase();
    const statusFilter = this.getActiveStatusFilter();
    const sortMode = this.getSortMode();

    let dirs: FolderListing["dirs"] = [];
    let files: FolderListingFile[] = [];
    let truncated = false;
    let totalDirs = 0;

    if (indexedMode) {
      const base = this.indexedResults ?? [];
      const typeFilter = this.host.getOptions()?.resourceType ?? null;
      const filtered = this.copiesOf
        ? base
        : base.filter((f) => (!typeFilter || f.resourceType === typeFilter) && matchesFolderStatus(f, statusFilter, rowState));
      const tagCounts = this.indexedTagCounts.length ? this.indexedTagCounts : countTags(filtered.map((f) => getFolderFileTags(f)));
      renderFolderTagFilters(this.folderTagFilterBar, tagCounts, this.folderTagFilters, true);
      // The engine orders a paged result; only "In library first" is put in order here.
      files = sortMode === "library" ? sortFolderFiles(filtered, sortMode) : filtered;
    } else {
      const activeRoot = getActiveRoot();
      if (!activeRoot) {
        this.folderList.innerHTML = `<div class="resource-browser-empty">No folder yet. Choose “Add Folder…” to list its models and IRs here.</div>`;
        if (this.folderStatus) this.folderStatus.textContent = "";
        renderFolderTagFilters(this.folderTagFilterBar, [], this.folderTagFilters, false);
        return;
      }
      const listing = this.folderListing;
      if (!listing) {
        this.folderList.innerHTML = `<div class="resource-browser-empty">Select a folder to browse.</div>`;
        renderFolderTagFilters(this.folderTagFilterBar, [], this.folderTagFilters, false);
        return;
      }
      totalDirs = listing.dirs.length;
      truncated = Boolean(listing.truncated);
      dirs = query ? listing.dirs.filter((d) => d.name.toLowerCase().includes(query)) : listing.dirs;
      const baseFiles = listing.files.filter((f) => matchesFolderSearch(f, query, rowState) && matchesFolderStatus(f, statusFilter, rowState));
      const tagCounts = countTags(baseFiles.map((f) => getFolderFileTags(f)));
      const availableNorm = new Set(tagCounts.map((e) => normalizeTagKey(e.tag)));
      for (const active of Array.from(this.folderTagFilters)) {
        if (!availableNorm.has(normalizeTagKey(active))) this.folderTagFilters.delete(active);
      }
      renderFolderTagFilters(this.folderTagFilterBar, tagCounts, this.folderTagFilters, true);
      const activeNorms = Array.from(this.folderTagFilters).map(normalizeTagKey);
      const tagged = activeNorms.length
        ? baseFiles.filter((file) => {
            const set = new Set(getFolderFileTags(file).map(normalizeTagKey));
            return activeNorms.every((t) => set.has(t));
          })
        : baseFiles;
      files = sortFolderFiles(tagged, sortMode);
    }

    const items = groupFolderFiles(files, (file) => folderFileTone3000Details(file, rowState));
    this.listedFiles = folderFilesInListOrder(items);
    this.virtualList.setEntries([
      ...dirs.map((dir): FolderVirtualEntry => ({ key: `dir:${dir.path}`, kind: "dir", dir })),
      ...folderVirtualEntries(items, {
        toggled: this.groupToggles,
        openAll: Boolean(query) || this.folderTagFilters.size > 0 || indexedMode,
        selectedPath: this.selectedFolderPath,
      }),
    ]);
    this.updateLookupButton();

    this.folderNavigationStates.set(this.folderContextKey, {
      resourceType: this.host.getOptions()?.resourceType ?? "nam",
      items: this.listedFiles
        .filter((file) => file.resourceType === this.host.getOptions()?.resourceType)
        .map((file) => {
          const match = folderFileLibraryMatch(file);
          return { resourceId: match.id || file.libraryId || "", filePath: file.path };
        }),
    });
    this.host.rememberNavigationView(this.folderContextKey, "folder");
    document.dispatchEvent(new CustomEvent("resource-browser:navigation-cache-updated", {
      detail: { resourceType: this.host.getOptions()?.resourceType ?? "nam", view: "folder" },
    }));

    if (this.folderStatus) {
      const parts: string[] = this.copiesOf
        ? [
            `<span class="resource-browser-status-count">Copies of ${escapeHtml(this.copiesOf.name)}: ${files.length}</span>`,
            `<button type="button" class="models-link-btn" data-clear-copies>Show all files</button>`,
          ]
        : indexedMode
        ? [
            `<span class="resource-browser-status-count">${this.indexedTotalMatches} file${this.indexedTotalMatches === 1 ? "" : "s"}</span>`,
            ...(this.indexedHasMore ? [`<span class="resource-browser-status-note">${files.length} listed so far</span>`] : []),
          ]
        : [
            `<span class="resource-browser-status-count">${totalDirs} folder${totalDirs === 1 ? "" : "s"}</span>`,
            `<span class="resource-browser-status-count">${files.length} file${files.length === 1 ? "" : "s"}</span>`,
          ];
      if (truncated) parts.push(`<span class="resource-browser-status-note">More than can be listed here. Search to find the rest.</span>`);
      this.folderStatus.innerHTML = parts.join("");
    }

    if (!this.virtualList.length) {
      this.folderList.classList.remove("is-virtualized");
      this.folderList.innerHTML = indexedMode
        ? `<div class="resource-browser-empty">Nothing matches in your folders.</div>`
        : `<div class="resource-browser-empty">Nothing matches in this folder.</div>`;
      return;
    }
    this.virtualList.renderWindow(resetVirtualScroll ? targetScrollTop : undefined);
  }

  private updateLookupButton(): void {
    const button = this.folderLookupBtn;
    if (!button) return;
    const enabled = isFeatureEnabled(Features.Tone3000);
    button.hidden = !enabled;
    if (!enabled) return;
    const running = isFolderLookupRunning();
    const pending = this.listedFiles.filter((file) => (file.indexStatus ?? "present") === "present" && needsFolderLookup(file)).length;
    const batch = Math.min(pending, FOLDER_LOOKUP_BATCH);
    button.disabled = running || pending === 0;
    button.textContent = running
      ? (this.lookupProgress || "Identifying…")
      : (pending > batch ? `Identify on Tone3000 (next ${batch} of ${pending})` : pending > 0 ? `Identify on Tone3000 (${pending})` : "Identify on Tone3000");
    button.title = pending === 0
      ? "Every file listed here has been looked up"
      : `Find out who made the files listed here and which tone they belong to (${batch} of ${pending} file${pending === 1 ? "" : "s"} this time)`;
  }

  private async lookUpListedFiles(): Promise<void> {
    if (isFolderLookupRunning()) return;
    const files = this.listedFiles.filter((file) => (file.indexStatus ?? "present") === "present");
    this.lookupProgress = "Identifying…";
    this.updateLookupButton();
    await lookUpFolderFiles(files, (done, total) => {
      this.lookupProgress = `Identifying ${Math.min(done + 1, total)} of ${total}…`;
      if (done > 0) {
        this.host.renderLibraryList();
        this.renderFolderList();
      } else {
        this.updateLookupButton();
      }
    });
    this.lookupProgress = "";
    this.renderFolderList();
  }

  /** The shared row model for a listed file, as the row builder sees it. */
  private rowFor(path: string): ResourceRow | null {
    const file = this.findFileByPath(path);
    return file ? rowFromFolderFile(file, folderRowContext(this.folderRowState())) : null;
  }

  private reloadCurrentView(): void {
    if (this.isIndexedQueryMode()) this.requestIndexedQuery(true);
    else if (this.folderListing?.path) postMessage({ type: "listResourceFolder", path: this.folderListing.path });
  }

  /** The ⋯ menu, which is also the right-click menu: the same one the Models & IRs page shows. */
  private async openRowMenu(path: string, anchor: HTMLElement | null, point?: { x: number; y: number }): Promise<void> {
    const row = this.rowFor(path);
    if (!row) return;
    const items = resourceRowMenu(row);
    if (!items.length) return;
    const choice = await openPopupMenu({ label: `Actions for ${row.name}`, anchor, point, alignEnd: true, items }) as ResourceRowMenuAction | null;
    if (choice === "edit") {
      this.openFolderEditPopover(path, row.resourceType);
    } else if (choice === "add") {
      this.addFolderFileToLibrary(path, row.resourceType);
    } else if (choice === "reveal") {
      revealPath(path);
    } else if (choice === "copyPath") {
      await copyPath(path);
    } else if (choice === "removeFromIndex" && await removeRowFromIndex(row)) {
      this.reloadCurrentView();
    }
  }

  private handleFolderContextMenu(event: MouseEvent): void {
    const entry = (event.target as Element | null)?.closest<HTMLElement>('[data-kind="file"]');
    const path = entry?.dataset.path ?? "";
    if (!path) return;
    event.preventDefault();
    void this.openRowMenu(path, null, { x: event.clientX, y: event.clientY });
  }

  private addFolderFileToLibrary(path: string, resourceType: ResourceType): void {
    const file = this.findFileByPath(path);
    postMessage(this.buildFolderImportPayload(path, resourceType));
    if (file) file.alreadyInLibrary = true;
    showNotification("Added to your library", this.folderFileDisplayName(path));
    this.host.renderLibraryList();
    this.renderFolderList();
  }

  private handleFolderClick(event: Event): void {
    const options = this.host.getOptions();
    const target = event.target as HTMLElement | null;
    if (!target) return;

    const entryPath = target.closest<HTMLElement>('[data-kind="file"]')?.dataset.path ?? "";
    const action = target.closest<HTMLElement>("[data-row-action]");
    if (action && entryPath) {
      const file = this.findFileByPath(entryPath);
      const kind = action.dataset.rowAction;
      if (kind === "listen") {
        this.previewFolderFile(entryPath);
      } else if (kind === "favourite" && file) {
        this.toggleFolderFavourite(entryPath, file.resourceType);
      } else if (kind === "details") {
        if (this.expandedFolderItemPath) this.virtualList.forgetMeasurement(`file:${this.expandedFolderItemPath}`);
        this.virtualList.forgetMeasurement(`file:${entryPath}`);
        this.expandedFolderItemPath = this.expandedFolderItemPath === entryPath ? null : entryPath;
        this.renderFolderList();
      } else if (kind === "menu") {
        void this.openRowMenu(entryPath, action);
      } else if (kind === "add" && file) {
        this.addFolderFileToLibrary(entryPath, file.resourceType);
      } else if (kind === "copies" && file?.contentHash) {
        // Every place this file is: the index answers, one row per location.
        this.copiesOf = { contentHash: file.contentHash, name: this.folderFileDisplayName(entryPath) };
        this.refreshCurrentView();
      }
      return;
    }

    const filterTagBtn = target.closest<HTMLElement>("[data-filter-tag]");
    if (filterTagBtn) {
      const tag = filterTagBtn.dataset.filterTag ?? "";
      if (tag) {
        const norm = normalizeTagKey(tag);
        const existing = Array.from(this.folderTagFilters).find((t) => normalizeTagKey(t) === norm);
        if (existing) this.folderTagFilters.delete(existing);
        else this.folderTagFilters.add(tag);
        this.refreshCurrentView();
      }
      return;
    }

    const creatorBtn = target.closest<HTMLElement>("[data-filter-creator]");
    if (creatorBtn) {
      if (this.folderSearch) this.folderSearch.value = creatorBtn.dataset.filterCreator ?? "";
      this.refreshCurrentView();
      return;
    }

    const jumpFolder = target.closest<HTMLElement>("[data-jump-folder]");
    if (jumpFolder) {
      const dir = jumpFolder.dataset.jumpFolder ?? "";
      if (dir) this.exitIndexedViewToFolder(dir);
      return;
    }

    const revealBtn = target.closest<HTMLElement>(".resource-browser-reveal-path-btn");
    if (revealBtn) {
      revealPath(revealBtn.dataset.path ?? "");
      return;
    }

    const copyBtn = target.closest<HTMLElement>(".resource-browser-local-path-copy-btn");
    if (copyBtn) {
      void copyPath(copyBtn.dataset.copyPath ?? copyBtn.dataset.path ?? "");
      return;
    }

    const groupHeader = target.closest<HTMLElement>(".resource-browser-pack-header");
    if (groupHeader) {
      const key = groupHeader.dataset.packKey ?? "";
      if (key) {
        this.groupToggles.set(key, groupHeader.getAttribute("aria-expanded") !== "true");
        this.renderFolderList();
      }
      return;
    }

    const lookupBtn = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-lookup-btn");
    if (lookupBtn) {
      const file = this.findFileByPath(entryPath || (lookupBtn.dataset.path ?? ""));
      if (file) {
        void lookUpFolderFileOnTone3000(lookupBtn, file, (matched) => {
          if (matched) {
            this.groupToggles.set(`tone:${matched.toneId}`, true);
            this.expandedFolderItemPath = matched.path;
          }
          this.host.renderLibraryList();
          this.renderFolderList();
          if (matched) {
            const row = this.folderList?.querySelector<HTMLElement>(`[data-kind="file"][data-path="${CSS.escape(matched.path)}"]`);
            row?.scrollIntoView({ behavior: "instant", block: "center" });
          }
        });
      }
      return;
    }
    if (target.closest("a, summary, button, input, .resource-browser-item-details-panel")) return;

    const fileRow = target.closest<HTMLElement>(".resource-browser-folder-file-row");
    if (fileRow && entryPath) {
      this.selectedFolderPath = entryPath;
      const file = this.findFileByPath(entryPath);
      if (options && file && file.resourceType === options.resourceType) this.previewFolderFile(entryPath);
      else this.applyFolderSelectionHighlight();
      return;
    }

    const dirRow = target.closest<HTMLElement>('[data-kind="dir"]');
    if (dirRow?.dataset.path) this.navigateFolderTo(dirRow.dataset.path);
  }

  private folderFilePayload(path: string): ResourceItemDragPayload | null {
    const file = this.findFileByPath(path);
    if (!file || (file.resourceType !== "nam" && file.resourceType !== "ir")) return null;
    const category = file.category || (file.resourceType === "ir" ? "cab" : "");
    return buildFolderTransferPayload(file, this.folderFileDisplayName(path), category, folderFileTone3000Metadata(file.path));
  }

  private handleFolderKeyDown(event: KeyboardEvent): void {
    const target = event.target as HTMLElement | null;
    if (target && (target.tagName === "INPUT" || target.tagName === "SELECT" || target.tagName === "TEXTAREA")) return;
    const files = this.listedFiles.filter((f) => f.indexStatus !== "missing" && f.indexStatus !== "offline");
    if (!files.length) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const idx = files.findIndex((f) => f.path === this.selectedFolderPath);
      const nextIdx = event.key === "ArrowDown"
        ? (idx < 0 ? 0 : Math.min(files.length - 1, idx + 1))
        : (idx <= 0 ? 0 : idx - 1);
      const next = files[nextIdx];
      if (!next) return;
      this.selectedFolderPath = next.path;
      if (next.resourceType === this.host.getOptions()?.resourceType) this.previewFolderFile(next.path);
      else this.applyFolderSelectionHighlight();
      const row = this.folderList?.querySelector<HTMLElement>(`[data-kind="file"][data-path="${CSS.escape(next.path)}"]`);
      row?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter" && this.selectedFolderPath) {
      event.preventDefault();
      this.confirmFolderSelection(this.selectedFolderPath);
    }
  }

  private handleFolderPointerDown(event: PointerEvent): void {
    if (event.button !== 0) return;
    const target = event.target as Element | null;
    if (!target || target.closest("button, a, input, select")) return;
    const fileEntry = target.closest<HTMLElement>('[data-kind="file"]');
    const path = fileEntry?.dataset.path ?? "";
    if (!fileEntry || !path || fileEntry.dataset.unavailable === "true") return;
    const payload = this.folderFilePayload(path);
    if (payload) dispatchResourceItemDragStart({ source: fileEntry, pointerEvent: event, payload });
  }

  private handleFolderDoubleClick(event: Event): void {
    const options = this.host.getOptions();
    const target = event.target as HTMLElement | null;
    if (!target || !options) return;
    if (isDoubleClickExempt(target) || target.closest('[data-kind="dir"], [data-kind="group"]')) return;
    const path = target.closest<HTMLElement>('[data-kind="file"]')?.dataset.path ?? this.selectedFolderPath;
    if (!path) return;
    const file = this.findFileByPath(path);
    if (!file || file.resourceType !== options.resourceType) return;
    this.selectedFolderPath = path;
    this.confirmFolderSelection(path);
  }

  /** The category of the slot being filled ("cab", "reverb", "pedal"), or "" when it should fall back to the file/folder. */
  private slotCategory(resourceType: ResourceType): string {
    const options = this.host.getOptions();
    const gear = options?.tone3000CategoryFilter;
    return resourceType === "ir" || (gear && gear !== "full-rig") ? this.host.resolveDefaultImportCategory("") : "";
  }

  buildFolderImportPayload(
    path: string,
    resourceType: ResourceType,
    overrides?: { name?: string; category?: string; tags?: string[] },
  ): Record<string, unknown> {
    const file = this.findFileByPath(path);
    const fileName = file?.name ?? path.split(/[\\/]/).pop() ?? path;
    const category = this.slotCategory(resourceType) || file?.category || "";
    const tags = overrides?.tags ?? getFolderFileTags(file ?? { name: fileName, path, resourceType });
    return {
      type: "saveLocalLibraryResource",
      resourceType,
      name: (overrides?.name ?? this.folderFileDisplayName(path)).trim(),
      category: (overrides?.category ?? category).trim(),
      tags,
      description: "",
      filePath: path,
      metadata: {
        ...folderFileTone3000Metadata(path),
        ...(file?.externalMetadata ?? {}),
        sourceFolder: getActiveRoot()?.path ?? this.folderListing?.path ?? "",
        sourceFileName: fileName,
        origin: "folder-browser",
      },
    };
  }

  private toggleFolderFavourite(path: string, resourceType: ResourceType): void {
    const file = this.findFileByPath(path);
    const match = file ? folderFileLibraryMatch(file) : { inLibrary: false, id: "" };
    const currentlyFavorite = Boolean(match.id) && this.host.isResourceFavorite(match.id);
    if (match.inLibrary && match.id) {
      this.host.setResourceFavorite(match.id, !currentlyFavorite);
      showNotification(currentlyFavorite ? "Removed from favourites" : "Added to favourites", this.folderFileDisplayName(path));
    } else {
      this.pendingFolderFavoritePaths.add(path.replace(/\\/g, "/").toLowerCase());
      postMessage(this.buildFolderImportPayload(path, resourceType));
      showNotification("Added to your library and favourites", this.folderFileDisplayName(path));
      if (file) file.alreadyInLibrary = true;
    }
    this.host.renderLibraryList();
    this.renderFolderList();
  }

  folderFileDisplayName(path: string): string {
    return folderFileTitle(this.findFileByPath(path), path);
  }

  private previewFolderFile(path: string): void {
    const options = this.host.getOptions();
    if (!options) return;
    this.selectedFolderPath = path;
    if (options.nodeId && (this.folderPreviewPath !== path || !this.folderPreviewActive)) {
      this.host.setLibraryPreviewActive(false);
      this.folderPreviewActive = true;
      this.folderPreviewPath = path;
      postMessage({
        type: "updateNodeResource",
        nodeId: options.nodeId,
        resourceType: options.resourceType,
        resourceId: "",
        filePath: path,
        resourceIndex: options.resourceIndex ?? 0,
      });
      showNotification("Previewing", `${this.folderFileDisplayName(path)} - click OK to confirm`);
    }
    this.host.updateSelectButtonState();
    this.applyFolderSelectionHighlight();
  }

  private applyFolderSelectionHighlight(): void {
    if (!this.folderList) return;
    this.folderList.querySelectorAll<HTMLElement>('[data-kind="file"][data-path]').forEach((entry) => {
      const path = entry.dataset.path ?? "";
      entry.classList.toggle("is-previewing", Boolean(path) && this.folderPreviewPath === path);
      entry.classList.toggle("is-selected", Boolean(path) && this.selectedFolderPath === path);
      const selectBtn = entry.querySelector(".resource-browser-folder-select-preview") as HTMLElement | null;
      const isSelected = Boolean(path) && this.selectedFolderPath === path;
      selectBtn?.classList.toggle("is-active", isSelected);
      selectBtn?.setAttribute("aria-pressed", isSelected ? "true" : "false");
    });
  }

  confirmFolderSelection(path: string): void {
    const options = this.host.getOptions();
    if (!options) return;
    const file = this.findFileByPath(path);
    const match = file ? folderFileLibraryMatch(file) : { inLibrary: false, id: "" };
    this.folderPreviewActive = false;
    this.folderPreviewPath = null;
    this.host.setLibraryPreviewActive(false);
    if (match.inLibrary && match.id) {
      this.finalizeFolderSelection(match.id, this.folderFileDisplayName(path));
      return;
    }
    this.pendingFolderSelectPath = path;
    postMessage(this.buildFolderImportPayload(path, options.resourceType));
    showNotification("Importing", `${this.folderFileDisplayName(path)} - selecting...`);
  }

  finalizeFolderSelection(resourceId: string, displayName: string): void {
    const options = this.host.getOptions();
    if (!options) return;
    this.pendingFolderSelectPath = null;
    this.folderPreviewActive = false;
    this.folderPreviewPath = null;
    this.host.setLibraryPreviewActive(false);
    options.onSelect(resourceId);
    showNotification("Selected", displayName);
    this.host.closeModal();
  }
}
