/**
 * Shared Folder tab used by both the Effect Resource Picker modal and Tones → Local Folders.
 * Supports single-folder browsing, recursive / global LocalResourceIndex search, index health
 * views (Duplicates, Missing, Offline), clickable breadcrumbs, sorting, compact tag filtering
 * with Manage Tags…, direct local tagging (persisted by content hash), Tone3000 lookup,
 * keyboard auditioning, and drag-to-chain.
 */

import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import { copyTextToClipboard, escapeHtml } from "../utils.js";
import { dispatchResourceItemDragStart, dispatchResourceItemQuickLoad, type ResourceItemDragPayload } from "../signalPath/resourceItemDragEvents.js";
import { isDoubleClickExempt } from "./helpers.js";
import {
  clearFolderDefaultLocation, clearSessionFolderLocationsForRoot, getActiveRoot, getActiveRootId,
  getFolderDefaultLocations, getFolderLastLocations, getFolderRoots, normalizeFolderPath,
  rememberFolderLocation, resolveFolderDefaultLocation, resolveFolderStartLocation,
  setActiveRootId, setFolderDefaultLocation, setFolderDefaultLocations, setFolderLastLocations, setFolderRoots,
} from "./folderRoots.js";
import type { FolderRowState } from "./folderRows.js";
import { folderFileLibraryMatch, folderFileTone3000Details, getFolderFileTags, renderFolderTagFilters } from "./folderRows.js";
import { folderFilesInListOrder, folderVirtualEntries, groupFolderFiles } from "./folderGroups.js";
import {
  buildFolderTransferPayload, folderFileTitle, folderStepSource, matchesFolderSearch, matchesFolderStatus,
  openLocalFolderTagManager, renderClickableBreadcrumbs, sendLocalIndexEdit, sortFolderFiles,
  type FolderSearchScope, type FolderSortMode, type FolderStatusFilter,
} from "./folderSuperpowers.js";
import {
  canLookUpFolderFile, FOLDER_LOOKUP_BATCH, folderFileTone3000Metadata, isFolderLookupRunning,
  lookUpFolderFileOnTone3000, lookUpFolderFiles, needsFolderLookup,
} from "./folderTone3000.js";
import { FolderVirtualList } from "./folderVirtualList.js";
import { DEFAULT_RESOURCE_CONTEXT_KEY, folderRoleLabel } from "./settings.js";
import { countTags, normalizeTagKey, type TagCountEntry } from "./tagBar.js";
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
  openEditPopoverForValues(options: {
    resourceId: string;
    resourceType: ResourceType;
    name: string;
    category: string;
    tags: string[];
    provider?: string;
    folderPath?: string;
    onSaveFolder?: (values: { name: string; category: string; tags: string[] }) => void;
  }): void;
  resolveDefaultImportCategory(fallbackCategory: string): string;
  updateSelectButtonState(): void;
  rememberNavigationView(contextKey: string, view: "library" | "folder" | "tone3000"): void;
  idPrefix?: string;
  isActive?: () => boolean;
  isStandalone?: boolean;
  getTypeFilter?: () => ResourceType | null;
  getSelectedPaths?: () => Set<string>;
  onToggleSelection?: (path: string, checked: boolean, shiftKey: boolean) => void;
  onListedFilesChanged?: (files: FolderListingFile[]) => void;
  onJumpToLibrary?: (query: string) => void;
  onOpenTone3000?: (tone: { toneId: string; title?: string; url?: string }) => void;
  onStatusFilterChanged?: () => void;
}

export class FolderTab {
  private readonly virtualList = new FolderVirtualList({
    getScrollElement: () => this.folderList,
    getExpandedPath: () => this.expandedFolderItemPath,
    getRowState: () => this.folderRowState(),
  });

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
  private indexedTotalMatches = 0;
  private indexedTruncated = false;
  private indexedLoading = false;
  private indexedQuerySeq = 0;
  private indexedQueryTimer: ReturnType<typeof setTimeout> | null = null;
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

  getListedFiles(): FolderListingFile[] {
    return this.listedFiles;
  }

  setHealthFilter(status: FolderStatusFilter): void {
    const current = this.getActiveStatusFilter();
    const next: FolderStatusFilter = current === status ? "all" : status;
    if (this.folderStatusSelect) {
      this.folderStatusSelect.value = next;
    }
    if (this.folderScopeSelect) {
      this.folderScopeSelect.value = next === "all" ? "folder" : "all";
    }
    this.host.onStatusFilterChanged?.();
    this.refreshCurrentView();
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
    return scope !== "folder" || status === "duplicates" || status === "missing" || status === "offline";
  }

  private folderRowState(): FolderRowState {
    const currentNorm = this.folderListing?.path ? normalizeFolderPath(this.folderListing.path) : "";
    const isIndexed = this.isIndexedQueryMode();
    return {
      wantedResourceType: this.host.getOptions()?.resourceType ?? this.host.getTypeFilter?.() ?? null,
      isStandalone: Boolean(this.host.isStandalone),
      isIndexedSearch: isIndexed,
      basePath: this.getScope() === "subfolders"
        ? (this.folderListing?.path || this.folderCurrentPath || getActiveRoot()?.path || "")
        : (getActiveRoot()?.path || ""),
      selectedPaths: this.host.getSelectedPaths?.(),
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
    this.folderRemoveBtn?.addEventListener("click", () => this.removeActiveFolderRoot());
    this.folderRootSelect?.addEventListener("change", () => this.onFolderRootChanged());
    this.folderUpBtn?.addEventListener("click", () => this.navigateFolderUp());
    this.folderGoDefaultBtn?.addEventListener("click", () => this.goToDefaultFolder());
    this.folderSetDefaultBtn?.addEventListener("click", () => this.toggleDefaultFolder());
    this.folderSearch?.addEventListener("input", () => {
      if (this.isIndexedQueryMode()) this.requestIndexedQuery(false);
      else this.renderFolderList(true);
    });
    this.folderScopeSelect?.addEventListener("change", () => this.refreshCurrentView());
    this.folderSortSelect?.addEventListener("change", () => this.renderFolderList(true));
    this.folderStatusSelect?.addEventListener("change", () => {
      this.host.onStatusFilterChanged?.();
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
    this.folderList?.addEventListener("scroll", () => {
      this.saveCurrentScrollPosition();
      this.virtualList.queueWindowRender();
    }, { passive: true });

    document.addEventListener("resource-browser:folder-listing", this.handleFolderListingEvent as EventListener);
    document.addEventListener("resource-browser:folder-metadata", this.handleFolderMetadataEvent as EventListener);
    document.addEventListener("resource-browser:folder-listing-failed", this.handleFolderListingFailedEvent as EventListener);
    document.addEventListener("resource-browser:folder-picked", this.handleFolderPickedEvent as EventListener);
    document.addEventListener("resource-browser:local-index-results", this.handleLocalIndexResultsEvent as EventListener);
  }

  private exitIndexedViewToFolder(targetPath: string): void {
    if (this.folderScopeSelect) this.folderScopeSelect.value = "folder";
    const status = this.getActiveStatusFilter();
    if (status === "duplicates" || status === "missing" || status === "offline") {
      if (this.folderStatusSelect) this.folderStatusSelect.value = "all";
      this.host.onStatusFilterChanged?.();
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

  private requestIndexedQuery(immediate: boolean): void {
    if (this.indexedQueryTimer) {
      clearTimeout(this.indexedQueryTimer);
      this.indexedQueryTimer = null;
    }
    const run = (): void => {
      const scope = this.getScope();
      const status = this.getActiveStatusFilter();
      const folderPath = scope === "subfolders" || scope === "folder"
        ? (this.folderListing?.path || this.folderCurrentPath || getActiveRoot()?.path || "")
        : "";
      const resourceType = this.host.getOptions()?.resourceType ?? this.host.getTypeFilter?.() ?? "";
      this.indexedLoading = true;
      const reqId = String(++this.indexedQuerySeq);
      if (this.folderStatus) this.folderStatus.textContent = "Searching index…";
      postMessage({
        type: "queryLocalIndex",
        scope: scope === "folder" ? "subfolders" : scope,
        folderPath,
        query: (this.folderSearch?.value ?? "").trim(),
        resourceType,
        status: status === "missing" || status === "offline" ? status : "",
        duplicatesOnly: status === "duplicates",
        tags: Array.from(this.folderTagFilters),
        limit: 400,
        requestId: reqId,
      });
    };
    if (immediate) run();
    else this.indexedQueryTimer = setTimeout(run, 140);
  }

  private handleLocalIndexResultsEvent = (event: Event): void => {
    if (this.host.isActive && !this.host.isActive()) return;
    const detail = (event as CustomEvent<LocalIndexResultsPayload>).detail;
    if (!detail) return;
    if (detail.requestId && detail.requestId !== String(this.indexedQuerySeq)) return;
    this.indexedLoading = false;
    this.indexedResults = Array.isArray(detail.files) ? detail.files : [];
    this.indexedTagCounts = Array.isArray(detail.tagCounts)
      ? detail.tagCounts
          .filter((pair): pair is [string, number] => Array.isArray(pair) && typeof pair[0] === "string")
          .map(([tag, count]) => ({ tag, count: Number(count) || 0 }))
      : [];
    this.indexedTotalMatches = this.indexedResults.length;
    this.indexedTruncated = this.indexedResults.length >= 400;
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
    const defaultCategory = file.category
      || this.host.resolveDefaultImportCategory(
        resourceType === "ir" ? "cab" : ((this.folderListing?.name || "Folder").trim() || "Folder"),
      );
    this.host.openEditPopoverForValues({
      resourceId: "",
      resourceType,
      name: this.folderFileDisplayName(path),
      category: defaultCategory,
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
    if (!this.folderRootSelect) return;
    const roots = getFolderRoots();
    const activeRoot = getActiveRoot();
    const defaultLoc = resolveFolderDefaultLocation(this.folderContextKey);
    if (!roots.length) {
      this.folderRootSelect.innerHTML = `<option value="">No folder selected</option>`;
      this.folderRootSelect.value = "";
    } else {
      this.folderRootSelect.innerHTML = roots
        .map((r) => {
          const suffix = defaultLoc && defaultLoc.root.id === r.id ? " (Default)" : "";
          return `<option value="${escapeHtml(r.id)}">${escapeHtml((r.label || r.path) + suffix)}</option>`;
        })
        .join("");
      this.folderRootSelect.value = activeRoot?.id ?? roots[0].id;
    }
    if (this.folderRemoveBtn) this.folderRemoveBtn.disabled = roots.length === 0;
  }

  private addFolderRoot(path: string, name: string): void {
    const normalized = path.replace(/\\/g, "/").toLowerCase();
    const roots = getFolderRoots();
    let existing = roots.find((r) => r.path.replace(/\\/g, "/").toLowerCase() === normalized);
    if (!existing) {
      existing = { id: `folder-${Date.now()}-${Math.floor(Math.random() * 1e6)}`, label: name || path, path };
      roots.push(existing);
      setFolderRoots(roots);
    }
    setActiveRootId(existing.id);
    this.folderCurrentPath = existing.path;
    this.pendingRestoreScroll = false;
    this.renderFolderRootOptions();
    this.requestFolderListing(existing.path);
  }

  private removeActiveFolderRoot(): void {
    const activeRoot = getActiveRoot();
    if (!activeRoot) return;
    void showConfirm(`Remove folder "${activeRoot.label || activeRoot.path}" from saved folders?`, "Remove Folder").then((ok) => {
      if (!ok) return;
      const roots = getFolderRoots().filter((r) => r.id !== activeRoot.id);
      setFolderRoots(roots);
      clearSessionFolderLocationsForRoot(activeRoot.id);
      const prune = <T extends { rootId: string }>(map: Record<string, T>): [Record<string, T>, boolean] => {
        const next = Object.fromEntries(Object.entries(map).filter(([, loc]) => loc.rootId !== activeRoot.id));
        return [next, Object.keys(next).length !== Object.keys(map).length];
      };
      const [prunedLocs, locsChanged] = prune(getFolderLastLocations());
      if (locsChanged) setFolderLastLocations(prunedLocs);
      const [prunedDefs, defsChanged] = prune(getFolderDefaultLocations());
      if (defsChanged) setFolderDefaultLocations(prunedDefs);

      const next = roots[0] ?? null;
      setActiveRootId(next?.id ?? "");
      this.folderCurrentPath = next?.path ?? "";
      this.folderListing = null;
      this.pendingRestoreScroll = false;
      this.renderFolderRootOptions();
      if (next) this.requestFolderListing(next.path);
      else { this.renderFolderPath(); this.renderFolderList(); }
    });
  }

  private onFolderRootChanged(): void {
    const root = getFolderRoots().find((r) => r.id === (this.folderRootSelect?.value ?? ""));
    if (!root) return;
    this.saveCurrentScrollPosition();
    setActiveRootId(root.id);
    this.folderCurrentPath = root.path;
    this.pendingRestoreScroll = false;
    this.requestFolderListing(root.path);
  }

  private toggleDefaultFolder(): void {
    const activeRoot = getActiveRoot();
    const currentPath = this.folderListing?.path || this.folderCurrentPath;
    if (!activeRoot || !currentPath) return;
    const roleLabel = folderRoleLabel(this.folderContextKey);
    const existingDefault = resolveFolderDefaultLocation(this.folderContextKey);
    const isCurrentDefault = Boolean(existingDefault && normalizeFolderPath(existingDefault.path) === normalizeFolderPath(currentPath));
    if (isCurrentDefault) {
      clearFolderDefaultLocation(this.folderContextKey);
      showNotification("Default folder cleared", `Cleared default folder for ${roleLabel}.`);
    } else {
      setFolderDefaultLocation(this.folderContextKey, activeRoot.id, currentPath);
      showNotification("Default folder set", `${currentPath} is now the default for ${roleLabel}.`);
    }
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
    renderClickableBreadcrumbs(this.folderPathLabel, currentPath, activeRoot?.path ?? "", activeRoot?.label, this.getScope());
    if (this.folderUpBtn) {
      const atRoot = activeRoot ? normalizeFolderPath(currentPath) === normalizeFolderPath(activeRoot.path) : true;
      this.folderUpBtn.disabled = !this.folderListing?.parent || atRoot;
    }
    this.updateFolderDefaultControls();
  }

  private updateFolderDefaultControls(): void {
    const roleLabel = folderRoleLabel(this.folderContextKey);
    const activeRoot = getActiveRoot();
    const currentPath = this.folderListing?.path || this.folderCurrentPath;
    const defaultLoc = resolveFolderDefaultLocation(this.folderContextKey);
    const isCurrentDefault = Boolean(defaultLoc && currentPath && normalizeFolderPath(defaultLoc.path) === normalizeFolderPath(currentPath));

    if (this.folderSetDefaultBtn) {
      this.folderSetDefaultBtn.disabled = !activeRoot || !currentPath;
      this.folderSetDefaultBtn.classList.toggle("is-active", isCurrentDefault);
      this.folderSetDefaultBtn.setAttribute("aria-pressed", isCurrentDefault ? "true" : "false");
      const label = isCurrentDefault
        ? `Default folder for ${roleLabel} (click to clear)`
        : `Set as default folder for ${roleLabel}`;
      this.folderSetDefaultBtn.title = label;
      this.folderSetDefaultBtn.setAttribute("aria-label", label);
    }
    if (this.folderGoDefaultBtn) {
      this.folderGoDefaultBtn.hidden = !(defaultLoc && !isCurrentDefault);
      if (defaultLoc) {
        const label = `Go to default folder for ${roleLabel} (${defaultLoc.path})`;
        this.folderGoDefaultBtn.title = label;
        this.folderGoDefaultBtn.setAttribute("aria-label", label);
      }
    }
  }

  renderFolderList(resetVirtualScroll = false, targetScrollTop = 0): void {
    if (!this.folderList) return;
    const indexedMode = this.isIndexedQueryMode();
    if ((!indexedMode && this.folderLoading) || (indexedMode && this.indexedLoading)) return;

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
      const typeFilter = this.host.getOptions()?.resourceType ?? this.host.getTypeFilter?.() ?? null;
      const filtered = base
        .filter((f) => (!typeFilter || f.resourceType === typeFilter) && matchesFolderStatus(f, statusFilter, rowState));
      const tagCounts = this.indexedTagCounts.length ? this.indexedTagCounts : countTags(filtered.map((f) => getFolderFileTags(f)));
      renderFolderTagFilters(this.folderTagFilterBar, tagCounts, this.folderTagFilters, true);
      files = sortFolderFiles(filtered, sortMode);
      truncated = this.indexedTruncated;
    } else {
      const activeRoot = getActiveRoot();
      if (!activeRoot) {
        this.folderList.innerHTML = `<div class="resource-browser-empty">No folder selected. Click “Add Folder…” to browse NAM/IR/WAV files.</div>`;
        if (this.folderStatus) this.folderStatus.textContent = "";
        renderFolderTagFilters(this.folderTagFilterBar, [], this.folderTagFilters, false);
        this.host.onListedFilesChanged?.([]);
        return;
      }
      const listing = this.folderListing;
      if (!listing) {
        this.folderList.innerHTML = `<div class="resource-browser-empty">Select a folder to browse.</div>`;
        renderFolderTagFilters(this.folderTagFilterBar, [], this.folderTagFilters, false);
        this.host.onListedFilesChanged?.([]);
        return;
      }
      totalDirs = listing.dirs.length;
      truncated = Boolean(listing.truncated);
      dirs = query ? listing.dirs.filter((d) => d.name.toLowerCase().includes(query)) : listing.dirs;
      const typeFilter = this.host.getOptions() ? null : (this.host.getTypeFilter?.() ?? null);
      const baseFiles = listing.files.filter((f) =>
        (!typeFilter || f.resourceType === typeFilter)
        && matchesFolderSearch(f, query, rowState)
        && matchesFolderStatus(f, statusFilter, rowState),
      );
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
    this.host.onListedFilesChanged?.(this.listedFiles);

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
      const parts: string[] = indexedMode
        ? [
            `<span class="resource-browser-status-count">${files.length} match${files.length === 1 ? "" : "es"}</span>`,
            ...(this.indexedTotalMatches > files.length ? [`<span class="resource-browser-status-note">(of ${this.indexedTotalMatches} indexed)</span>`] : []),
          ]
        : [
            `<span class="resource-browser-status-count">${totalDirs} folder${totalDirs === 1 ? "" : "s"}</span>`,
            `<span class="resource-browser-status-count">${files.length} file${files.length === 1 ? "" : "s"}</span>`,
          ];
      if (truncated) parts.push(`<span class="resource-browser-status-note">(truncated)</span>`);
      this.folderStatus.innerHTML = parts.join("");
    }

    if (!this.virtualList.length) {
      this.folderList.classList.remove("is-virtualized");
      this.folderList.innerHTML = indexedMode
        ? `<div class="resource-browser-empty">No matching files in your Local Index.</div>`
        : `<div class="resource-browser-empty">No matching items in this folder.</div>`;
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
    const pending = this.listedFiles.filter(needsFolderLookup).length;
    const batch = Math.min(pending, FOLDER_LOOKUP_BATCH);
    button.disabled = running || pending === 0;
    button.textContent = running
      ? (this.lookupProgress || "Looking up…")
      : (pending > 0 ? `Look up details (${batch} of ${pending})` : "Look up details");
    button.title = pending === 0
      ? "Every file listed here has been looked up"
      : `Find out who made the files listed here and which tone they belong to (${batch} of ${pending} file${pending === 1 ? "" : "s"} this time)`;
  }

  private async lookUpListedFiles(): Promise<void> {
    if (isFolderLookupRunning()) return;
    const files = [...this.listedFiles];
    this.lookupProgress = "Looking up…";
    this.updateLookupButton();
    await lookUpFolderFiles(files, (done, total) => {
      this.lookupProgress = `Looking up ${Math.min(done + 1, total)} of ${total}…`;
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

  private handleFolderClick(event: Event): void {
    const options = this.host.getOptions();
    const target = event.target as HTMLElement | null;
    if (!target) return;

    const check = target.closest<HTMLInputElement>(".tones-folder-row-check");
    if (check) {
      const path = check.dataset.path ?? "";
      if (path) this.host.onToggleSelection?.(path, check.checked, (event as MouseEvent).shiftKey);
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

    const jumpLib = target.closest<HTMLElement>("[data-jump-library-name]");
    if (jumpLib) {
      const name = jumpLib.dataset.jumpLibraryName ?? "";
      if (name) this.host.onJumpToLibrary?.(name);
      return;
    }

    const jumpFolder = target.closest<HTMLElement>(".resource-browser-folder-jump-btn");
    if (jumpFolder) {
      const dir = jumpFolder.dataset.jumpFolder ?? "";
      if (dir) this.exitIndexedViewToFolder(dir);
      return;
    }

    const revealBtn = target.closest<HTMLElement>(".resource-browser-reveal-path-btn");
    if (revealBtn) {
      const path = revealBtn.dataset.path ?? "";
      if (path) postMessage({ type: "revealFileInFolder", path });
      return;
    }

    const copyBtn = target.closest<HTMLElement>(".resource-browser-local-path-copy-btn");
    if (copyBtn) {
      const path = copyBtn.dataset.path ?? "";
      if (path) {
        void copyTextToClipboard(path);
        showNotification("Copied path", path);
      }
      return;
    }

    const openToneBtn = target.closest<HTMLElement>(".resource-browser-details-tone3000-btn");
    if (openToneBtn) {
      const file = this.findFileByPath(openToneBtn.dataset.path ?? "");
      const t3k = file ? folderFileTone3000Details(file, this.folderRowState()) : undefined;
      if (t3k?.toneId) {
        this.host.onOpenTone3000?.({ toneId: t3k.toneId, title: t3k.toneTitle || t3k.groupName, url: t3k.toneUrl });
      }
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

    const favBtn = target.closest<HTMLButtonElement>(".resource-browser-item-fav-toggle");
    if (favBtn) {
      const path = favBtn.dataset.path ?? "";
      const resourceType = (favBtn.dataset.resourceType ?? "") as ResourceType;
      if (path && (resourceType === "nam" || resourceType === "ir")) this.toggleFolderFavourite(path, resourceType);
      return;
    }

    const previewBtn = target.closest<HTMLButtonElement>(".resource-browser-folder-select-preview");
    if (previewBtn) {
      const path = previewBtn.dataset.path ?? "";
      if (path) this.previewFolderFile(path);
      return;
    }

    const lookupBtn = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-lookup-btn");
    if (lookupBtn) {
      const file = this.findFileByPath(lookupBtn.dataset.path ?? "");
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

    const detailsBtn = target.closest<HTMLButtonElement>(".resource-browser-item-details-btn");
    if (detailsBtn) {
      const path = detailsBtn.dataset.path ?? "";
      if (path) {
        this.expandedFolderItemPath = this.expandedFolderItemPath === path ? null : path;
        this.renderFolderList();
      }
      return;
    }

    const quickLoadBtn = target.closest<HTMLButtonElement>(".resource-browser-folder-quick-load");
    if (quickLoadBtn) {
      this.quickLoadFolderFile(quickLoadBtn.dataset.path ?? "");
      return;
    }

    const removeIndexBtn = target.closest<HTMLButtonElement>(".resource-browser-item-remove-index-btn");
    if (removeIndexBtn) {
      const entryId = removeIndexBtn.dataset.entryId ?? "";
      if (entryId) {
        postMessage({ type: "removeLocalIndexEntry", entryId });
        if (this.isIndexedQueryMode()) this.requestIndexedQuery(true);
        else if (this.folderListing?.path) postMessage({ type: "listResourceFolder", path: this.folderListing.path });
      }
      return;
    }

    const editBtn = target.closest<HTMLButtonElement>(".resource-browser-item-edit-btn");
    if (editBtn) {
      const path = editBtn.dataset.path ?? "";
      const resourceType = editBtn.dataset.resourceType as ResourceType;
      if (path && (resourceType === "nam" || resourceType === "ir")) this.openFolderEditPopover(path, resourceType);
      return;
    }

    const fileRow = target.closest<HTMLElement>(".resource-browser-folder-file-row");
    if (fileRow) {
      const path = fileRow.closest<HTMLElement>('[data-kind="file"]')?.dataset.path ?? "";
      if (path) {
        this.selectedFolderPath = path;
        if (options) {
          const file = this.findFileByPath(path);
          if (file && file.resourceType === options.resourceType) this.previewFolderFile(path);
        } else {
          this.applyFolderSelectionHighlight();
        }
      }
      return;
    }

    const dirRow = target.closest<HTMLElement>('[data-kind="dir"]');
    if (dirRow?.dataset.path) this.navigateFolderTo(dirRow.dataset.path);
  }

  private folderFilePayload(path: string): ResourceItemDragPayload | null {
    const file = this.findFileByPath(path);
    if (!file || (file.resourceType !== "nam" && file.resourceType !== "ir")) return null;
    const category = this.host.resolveDefaultImportCategory(
      file.category || (file.resourceType === "ir" ? "cab" : (file.path.split(/[\\/]/).slice(-2, -1)[0] ?? "").trim() || "Folder"),
    );
    return buildFolderTransferPayload(file, this.folderFileDisplayName(path), category, folderFileTone3000Metadata(file.path));
  }

  private quickLoadFolderFile(path: string): void {
    const payload = this.folderFilePayload(path);
    if (payload) dispatchResourceItemQuickLoad(payload, folderStepSource(() => this.listedFiles, (p) => this.folderFilePayload(p)));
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
      if (this.host.getOptions()) {
        if (next.resourceType === this.host.getOptions()?.resourceType) this.previewFolderFile(next.path);
      } else {
        this.applyFolderSelectionHighlight();
      }
      const row = this.folderList?.querySelector<HTMLElement>(`[data-kind="file"][data-path="${CSS.escape(next.path)}"]`);
      row?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter" && this.selectedFolderPath) {
      event.preventDefault();
      if (this.host.getOptions()) this.confirmFolderSelection(this.selectedFolderPath);
      else this.quickLoadFolderFile(this.selectedFolderPath);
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

  buildFolderImportPayload(
    path: string,
    resourceType: ResourceType,
    overrides?: { name?: string; category?: string; tags?: string[] },
  ): Record<string, unknown> {
    const file = this.findFileByPath(path);
    const fileName = file?.name ?? path.split(/[\\/]/).pop() ?? path;
    const category = this.host.resolveDefaultImportCategory(file?.category || this.folderListing?.name || "Folder");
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
      showNotification("Adding to favourites", this.folderFileDisplayName(path));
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
