/**
 * Consolidated Library + Folders view for the Effect Resource Picker modal:
 * brings the Tones → Models & IRs rail, unified toolbar, aggregated Category/Tags selectors,
 * chips, folder path/default controls, and pick-mode virtualized list into the slot dialog.
 */

import { postMessage } from "../bridge.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import type { Tone3000Tone } from "../tone3000ApiTypes.js";
import {
  countLabel, EMPTY_FILTER, filterChips, filterForGroup, fromSavedFilter, parseSourceKey, popoverFilterCount,
  resolveSource, sameSource, SORT_LABELS, sourceKey, usesIndex, withoutChip, type KindOption, type ModelsFilter,
  type ModelsSource,
} from "../tonesPanel/models/model.js";
import { renderChips, renderProblems, renderRail, sourceLabel, type EmptyState } from "../tonesPanel/models/view.js";
import { readSavedLibraryFilters } from "../tonesPanel/savedFilters.js";
import type { LibraryResource } from "../types.js";
import type { EditPopoverOptions } from "./editPopover.js";
import { toggleDefaultFolder, updateFolderDefaultControls } from "./folderRootControls.js";
import {
  addFolderRoot, getActiveRootId, getFolderRoots, isPathWithinRoot, normalizeFolderPath,
  resolveFolderDefaultLocation, resolveFolderStartLocation, setActiveRootId,
} from "./folderRoots.js";
import type { FolderRowState } from "./folderRows.js";
import { renderClickableBreadcrumbs } from "./folderSuperpowers.js";
import { LibraryPackGrouping } from "./libraryPacks.js";
import { localIndexStatus, requestLocalIndexStatus } from "./localIndexStore.js";
import { PickerFolderState } from "./pickerFolderState.js";
import {
  pickerCategoryLabel, pickerKindOptions, pickerRailModel, pickerSavedFilterNames, resolveInitialSlotCategory,
} from "./pickerLibraryModel.js";
import {
  handlePickerListClick, handlePickerListContextMenu, handlePickerListDoubleClick, handlePickerListPointerDown,
  type PickerListActionsHost,
} from "./pickerListActions.js";
import {
  applyPickerFolderSelectionHighlight, applyPickerLibrarySelectionHighlight, buildPickerFolderRowState,
  buildPickerLibraryRowContext, renderPickerAllList, renderPickerFolderEntry, renderPickerFoldersList,
  renderPickerLibraryItemRow, renderPickerLibraryList, type PickerRenderContext,
} from "./pickerListRender.js";
import {
  deletePickerSavedFilter, openPickerFiltersMenu, openPickerFolderMenu, openPickerKindMenu, openPickerSortMenu,
  openPickerSourceMenu, openPickerTagsMenu, openPickerToolsMenu, type PickerMenusHost,
  useResourceLabel,
} from "./pickerToolbarMenus.js";
import type { ResourceRowContext } from "./resourceRow.js";
import {
  DEFAULT_RESOURCE_CONTEXT_KEY, FOLDER_VIRTUAL_ESTIMATED_DIR_HEIGHT, FOLDER_VIRTUAL_ESTIMATED_FILE_HEIGHT,
} from "./settings.js";
import type {
  FolderListingFile, FolderRoot, FolderVirtualEntry, PersistedResourceBrowserState, ResourceBrowserOptions,
  ResourceNavigationState, ResourceType,
} from "./types.js";
import { VirtualList } from "./virtualList.js";
import { tr } from "../i18n.js";

const SEARCH_DELAY_MS = 140;
const NEAR_END_PX = 900;

export interface PickerLibraryViewHost {
  getOptions(): ResourceBrowserOptions | null;
  isModalOpen(): boolean;
  isLibraryTabActive(): boolean;
  getSelectedResourceId(): string;
  setSelectedResourceId(id: string): void;
  setLibraryPreviewActive(active: boolean): void;
  previewLibraryResource(id: string): void;
  cancelTone3000Preview(): void;
  confirmSelection(): void;
  closeModal(): void;
  isResourceFavorite(id: string): boolean;
  setResourceFavorite(id: string, favourite: boolean): void;
  openEditPopover(id: string, type: ResourceType): void;
  openEditPopoverForValues(options: EditPopoverOptions): void;
  resolveDefaultImportCategory(fallback: string): string;
  openTone3000Source(tone: Tone3000Tone, arch?: string, resource?: LibraryResource): void;
  updateSelectButtonState(): void;
  saveState(): void;
  rememberNavigationView(contextKey: string, view: "library" | "folder" | "tone3000"): void;
  recordLibraryNavigation(resourceType: ResourceType, category: string, hint: string | undefined, state: ResourceNavigationState, aliasById: Map<string, string>): void;
  stepSelection(offset: number): void;
  canStep(offset: number): boolean;
  browseForFile(): void;
}

interface PickerElements {
  rail: HTMLElement;
  sourceBtn: HTMLButtonElement;
  sourceLabel: HTMLElement;
  search: HTMLInputElement;
  kindBtn: HTMLButtonElement;
  kindLabel: HTMLElement;
  favBtn: HTMLButtonElement;
  tagsBtn: HTMLButtonElement;
  tagsCount: HTMLElement;
  sortBtn: HTMLButtonElement;
  sortLabel: HTMLElement;
  filtersBtn: HTMLButtonElement;
  filtersCount: HTMLElement;
  prevBtn: HTMLButtonElement;
  nextBtn: HTMLButtonElement;
  toolsBtn: HTMLButtonElement;
  count: HTMLElement;
  chips: HTMLElement;
  path: HTMLElement;
  upBtn: HTMLButtonElement;
  goDefaultBtn: HTMLButtonElement;
  setDefaultBtn: HTMLButtonElement;
  crumbs: HTMLElement;
  problems: HTMLElement;
  list: HTMLElement;
}

export class PickerLibraryView {
  readonly folders: PickerFolderState;
  readonly packGrouping = new LibraryPackGrouping(() => this.draw(false));

  source: ModelsSource = { group: "library", id: "all" };
  filter: ModelsFilter = { ...EMPTY_FILTER, tags: [] };

  private els: PickerElements | null = null;
  private initialized = false;
  private searchTimer: ReturnType<typeof setTimeout> | null = null;
  private browsingForFolder = false;
  private expandedLibraryItemId: string | null = null;
  private expandedFolderItemPath: string | null = null;
  private categoryFromSlotHint = false;
  private kindOptions: KindOption[] = [];
  private listedFolderFiles: FolderListingFile[] = [];
  private readonly offlineFolders = new Set<string>();
  private readonly groupToggles = new Map<string, boolean>();
  private readonly resourceUsageInfo = new Map<string, { inUse: boolean; presetName?: string }>();
  private readonly requestedUsageKeys = new Set<string>();
  private usageObserver: IntersectionObserver | null = null;
  private rowStateForPass: FolderRowState | null = null;

  private readonly folderVirtualList = new VirtualList<FolderVirtualEntry>({
    getScrollElement: () => this.els?.list ?? null,
    estimateHeight: (entry) => (entry.kind === "dir"
      ? FOLDER_VIRTUAL_ESTIMATED_DIR_HEIGHT
      : entry.kind === "foot"
        ? 32
        : FOLDER_VIRTUAL_ESTIMATED_FILE_HEIGHT
          + (entry.kind === "file" && this.expandedFolderItemPath === entry.file.path ? 140 : 0)
          + (entry.kind === "library" && this.expandedLibraryItemId === entry.resource.id ? 160 : 0)),
    renderEntry: (entry) => this.renderFolderEntry(entry),
  });

  private readonly actionsHost: PickerListActionsHost;
  private readonly menusHost: PickerMenusHost;

  constructor(private readonly host: PickerLibraryViewHost) {
    this.folders = new PickerFolderState({
      getOptions: () => this.host.getOptions(),
      isModalOpen: () => this.host.isModalOpen(),
      isFolderSourceActive: () => this.source.group === "folders" || this.source.group === "all",
      setLibraryPreviewActive: (active) => this.host.setLibraryPreviewActive(active),
      setResourceFavorite: (id, fav) => this.host.setResourceFavorite(id, fav),
      resolveDefaultImportCategory: (fallback) => this.host.resolveDefaultImportCategory(fallback),
      updateSelectButtonState: () => this.host.updateSelectButtonState(),
      closeModal: () => this.host.closeModal(),
      onDataChanged: (resetScroll = false, targetScrollTop = 0) => {
        if (this.source.group === "folders" || this.source.group === "all") {
          const root = this.activeFolderRoot();
          if (root) this.offlineFolders.delete(root.id);
          this.draw(resetScroll, targetScrollTop);
        }
      },
      onDirectoryFailed: (path) => {
        const root = this.activeFolderRoot();
        if (root) {
          this.offlineFolders.add(root.id);
          if (normalizeFolderPath(path) !== normalizeFolderPath(root.path)) {
            this.folders.requestDirectory(root.path, false);
            return;
          }
        }
        this.draw(true, 0);
      },
      getScrollTop: () => this.els?.list.scrollTop ?? 0,
    });

    this.actionsHost = {
      getOptions: () => this.host.getOptions(),
      getSourceGroup: () => this.source.group,
      getFilter: () => this.filter,
      setFilter: (patch) => this.setFilter(patch),
      clearFilters: () => this.clearFilters(),
      addFolder: () => this.addFolder(),
      openFolderPath: (path, rootId, restore) => this.openFolderPath(path, rootId, restore),
      activeFolderRootId: () => this.activeFolderRoot()?.id,
      folders: this.folders,
      getSelectedResourceId: () => this.host.getSelectedResourceId(),
      setSelectedResourceId: (id) => this.host.setSelectedResourceId(id),
      previewLibraryResource: (id) => this.host.previewLibraryResource(id),
      previewFolderFile: (path) => this.previewFolderFile(path),
      cancelTone3000Preview: () => this.host.cancelTone3000Preview(),
      confirmSelection: () => this.host.confirmSelection(),
      closeModal: () => this.host.closeModal(),
      isResourceFavorite: (id) => this.host.isResourceFavorite(id),
      setResourceFavorite: (id, fav) => this.host.setResourceFavorite(id, fav),
      openEditPopover: (id, type) => this.host.openEditPopover(id, type),
      openEditPopoverForValues: (opts) => this.host.openEditPopoverForValues(opts),
      resolveDefaultImportCategory: (fallback) => this.host.resolveDefaultImportCategory(fallback),
      openTone3000Source: (tone, arch, res) => this.host.openTone3000Source(tone, arch, res),
      updateSelectButtonState: () => this.host.updateSelectButtonState(),
      revealPack: (key) => this.packGrouping.revealPack(key),
      toggleGroup: (key, open) => this.groupToggles.set(key, open),
      isExpanded: (kind, key) => (kind === "library" ? this.expandedLibraryItemId : this.expandedFolderItemPath) === key,
      toggleExpandedLibraryItem: (id) => this.setExpandedKey("library", this.expandedLibraryItemId === id ? null : id),
      setExpandedLibraryItem: (id) => this.setExpandedKey("library", id),
      toggleExpandedFolderPath: (path) => this.setExpandedKey("file", this.expandedFolderItemPath === path ? null : path),
      libraryRowContext: () => this.libraryRowContext(),
      buildFolderRowState: () => this.buildFolderRowState(),
      applyLibrarySelectionHighlight: () => this.applyLibrarySelectionHighlight(),
      scrollSelectedLibraryItemIntoView: () => this.scrollSelectedLibraryItemIntoView(),
      draw: (reset = false) => this.draw(reset),
      reload: () => this.load(false),
    };

    this.menusHost = {
      getOptions: () => this.host.getOptions(),
      getSource: () => this.source,
      setSource: (source) => this.setSource(source),
      getFilter: () => this.filter,
      effectiveFilter: () => this.effectiveFilter(),
      setFilter: (patch) => this.setFilter(patch),
      clearFilters: () => this.clearFilters(),
      getKindOptions: () => this.kindOptions,
      getListedFolderFiles: () => this.listedFolderFiles,
      offlineFolders: this.offlineFolders,
      addFolder: () => this.addFolder(),
      browseForFile: () => this.host.browseForFile(),
      draw: (reset = false) => this.draw(reset),
    };
  }

  initialize(): void {
    if (this.initialized) return;
    this.initialized = true;
    const byId = <T extends HTMLElement>(id: string): T | null => document.getElementById(id) as T | null;
    const found = {
      rail: byId("resource-browser-rail"),
      sourceBtn: byId<HTMLButtonElement>("resource-browser-source"),
      sourceLabel: byId("resource-browser-source-label"),
      search: byId<HTMLInputElement>("resource-browser-library-search"),
      kindBtn: byId<HTMLButtonElement>("resource-browser-kind"),
      kindLabel: byId("resource-browser-kind-label"),
      favBtn: byId<HTMLButtonElement>("resource-browser-fav"),
      tagsBtn: byId<HTMLButtonElement>("resource-browser-tags"),
      tagsCount: byId("resource-browser-tags-count"),
      sortBtn: byId<HTMLButtonElement>("resource-browser-sort"),
      sortLabel: byId("resource-browser-sort-label"),
      filtersBtn: byId<HTMLButtonElement>("resource-browser-filters"),
      filtersCount: byId("resource-browser-filters-count"),
      prevBtn: byId<HTMLButtonElement>("resource-browser-library-prev"),
      nextBtn: byId<HTMLButtonElement>("resource-browser-library-next"),
      toolsBtn: byId<HTMLButtonElement>("resource-browser-tools"),
      count: byId("resource-browser-count"),
      chips: byId("resource-browser-chips"),
      path: byId("resource-browser-path"),
      upBtn: byId<HTMLButtonElement>("resource-browser-folder-up"),
      goDefaultBtn: byId<HTMLButtonElement>("resource-browser-folder-go-default"),
      setDefaultBtn: byId<HTMLButtonElement>("resource-browser-folder-set-default"),
      crumbs: byId("resource-browser-crumbs"),
      problems: byId("resource-browser-problems"),
      list: byId("resource-browser-library-list"),
    };
    if (!Object.values(found).every(Boolean)) return;
    this.els = found as PickerElements;
    this.folders.initialize();
    this.bindEvents(this.els);
  }

  private bindEvents(els: PickerElements): void {
    els.rail.addEventListener("click", (event) => this.onRailClick(event));
    els.rail.addEventListener("contextmenu", (event) => {
      const source = parseSourceKey((event.target as Element | null)?.closest<HTMLElement>("[data-source]")?.dataset.source);
      if (source?.group !== "folders" || source.id !== "root") return;
      event.preventDefault();
      void this.openFolderMenu(source.rootId, null, { x: event.clientX, y: event.clientY });
    });
    els.sourceBtn.addEventListener("click", () => void this.openSourceMenu());
    els.search.addEventListener("input", () => {
      this.filter = { ...this.filter, query: els.search.value };
      this.host.saveState();
      if (this.source.group === "library") { this.draw(true, 0); return; }
      if (this.searchTimer) clearTimeout(this.searchTimer);
      this.searchTimer = setTimeout(() => this.load(true), SEARCH_DELAY_MS);
    });
    els.search.addEventListener("keydown", (event) => {
      if (event.key === "Enter") { event.preventDefault(); this.load(true); }
    });
    els.kindBtn.addEventListener("click", () => void this.openKindMenu());
    els.favBtn.addEventListener("click", () => this.setFilter({ favouritesOnly: !this.filter.favouritesOnly }));
    els.tagsBtn.addEventListener("click", () => this.openTagsMenu());
    els.sortBtn.addEventListener("click", () => void this.openSortMenu());
    els.filtersBtn.addEventListener("click", () => this.openFiltersMenu());
    els.prevBtn.addEventListener("click", () => this.host.stepSelection(-1));
    els.nextBtn.addEventListener("click", () => this.host.stepSelection(1));
    els.toolsBtn.addEventListener("click", () => void this.openToolsMenu());
    els.chips.addEventListener("click", (event) => {
      const chip = (event.target as Element | null)?.closest<HTMLElement>("[data-chip]")?.dataset.chip;
      if (chip === "all") this.clearFilters();
      else if (chip) this.setFilter(withoutChip(this.filter, chip));
    });
    els.upBtn.addEventListener("click", () => this.navigateFolderUp());
    els.goDefaultBtn.addEventListener("click", () => this.goToDefaultFolder());
    els.setDefaultBtn.addEventListener("click", () => {
      toggleDefaultFolder(this.folders.folderContextKey, this.folders.folderListing?.path || this.folders.folderCurrentPath);
      this.drawToolbar(0, 0, null);
    });
    els.crumbs.addEventListener("click", (event) => {
      const path = (event.target as Element | null)?.closest<HTMLElement>("[data-crumb-path]")?.dataset.crumbPath;
      if (path) this.openFolderPath(path, this.activeFolderRoot()?.id);
    });
    els.problems.addEventListener("click", (event) => {
      const problem = (event.target as Element | null)?.closest<HTMLElement>("[data-problem]")?.dataset.problem;
      if (problem !== "not-found" && problem !== "offline") return;
      const status = this.filter.status === problem ? "all" : problem;
      if ((this.source.group === "folders" && this.source.id === "all") || this.source.group === "all") this.setFilter({ status, copiesOf: null });
      else { this.filter = { ...this.filter, status, copiesOf: null }; this.setSource({ group: "folders", id: "all" }); }
    });

    els.list.addEventListener("click", (event) => void handlePickerListClick(event, this.actionsHost));
    els.list.addEventListener("dblclick", (event) => handlePickerListDoubleClick(event, this.actionsHost));
    els.list.addEventListener("contextmenu", (event) => handlePickerListContextMenu(event, this.actionsHost));
    els.list.addEventListener("pointerdown", (event) => handlePickerListPointerDown(event, this.actionsHost));
    els.list.addEventListener("scroll", () => {
      if (this.source.group !== "folders" && this.source.group !== "all") return;
      this.folderVirtualList.renderWindow();
      if (this.isIndexView() && this.folders.indexListing?.hasMore && !this.folders.indexListing.loading) {
        const remaining = els.list.scrollHeight - (els.list.scrollTop + els.list.clientHeight);
        if (remaining < NEAR_END_PX && this.folders.requestNextIndexPage()) this.draw(false);
      }
    });

    document.addEventListener("resource-browser:folder-picked", (event) => {
      if (!this.browsingForFolder) return;
      this.browsingForFolder = false;
      const detail = (event as CustomEvent<{ success?: boolean; path?: string; name?: string }>).detail;
      if (!detail?.success || !detail.path) return;
      const { root, added } = addFolderRoot(detail.path, detail.name ?? "");
      this.setSource({ group: "folders", id: "root", rootId: root.id });
      if (added) showNotification(tr("library.folderAdded"), tr("library.itsFilesAreListedWhere"));
    });
    document.addEventListener("resource-browser:local-index-status", (event) => {
      if (!this.host.isModalOpen() || !this.host.isLibraryTabActive()) return;
      const changed = Boolean((event as CustomEvent<{ changed?: boolean }>).detail?.changed);
      if (changed && (this.source.group === "folders" || this.source.group === "all")) this.load(false);
      else this.draw(false);
    });
    document.addEventListener("resource-browser:usage-info", (event) => {
      const detail = (event as CustomEvent<{ resourceType?: string; id?: string; inUse?: boolean; presetName?: string }>).detail;
      const type = (detail?.resourceType ?? "").trim();
      const id = (detail?.id ?? "").trim();
      if (type && id) this.resourceUsageInfo.set(`${type}:${id}`, { inUse: detail.inUse ?? false, presetName: detail.presetName });
    });
  }

  open(options: ResourceBrowserOptions, persisted: PersistedResourceBrowserState): void {
    this.initialize();
    const contextKey = options.contextKey || DEFAULT_RESOURCE_CONTEXT_KEY;
    this.folders.resetForOpen(contextKey);
    this.expandedLibraryItemId = null;
    this.expandedFolderItemPath = null;

    if (this.els) {
      this.els.search.placeholder = options.resourceType === "ir" ? tr("library.searchIrs") : tr("common.searchModels");
    }

    this.kindOptions = pickerKindOptions(options.resourceType);
    const initialCategory = resolveInitialSlotCategory(options, this.host.getSelectedResourceId(), this.kindOptions);
    this.categoryFromSlotHint = initialCategory !== "all";
    this.filter = {
      ...EMPTY_FILTER,
      query: persisted.librarySearch ?? "",
      type: options.resourceType,
      category: initialCategory,
      favouritesOnly: Boolean(persisted.libraryFavoritesOnly),
      tags: Array.isArray(persisted.libraryTagFilters) ? [...persisted.libraryTagFilters] : [],
      sort: persisted.librarySort ?? "name",
      architecture: (options.resourceType === "nam" ? persisted.libraryArchitecture : "all") as ModelsFilter["architecture"],
      creator: persisted.libraryCreator && persisted.libraryCreator !== "all" ? persisted.libraryCreator : "",
      status: persisted.libraryStatus ?? "all",
    };

    const roots = getFolderRoots();
    let wantedSource = parseSourceKey(persisted.sourceKey);
    if (options.initialTab === "folder") {
      const start = resolveFolderStartLocation(contextKey);
      wantedSource = start.root ? { group: "folders", id: "root", rootId: start.root.id } : { group: "folders", id: "all" };
    }
    this.source = resolveSource(wantedSource, {
      savedFilterNames: pickerSavedFilterNames(options.resourceType),
      rootIds: roots.map((r) => r.id),
    });
    if ((this.source.group === "folders" || this.source.group === "all") && this.categoryFromSlotHint) {
      this.filter.category = "all";
      this.categoryFromSlotHint = false;
    }
    this.filter = { ...filterForGroup(this.filter, this.source.group), type: options.resourceType };

    if (this.els) this.els.search.value = this.filter.query;
    requestLocalIndexStatus();
    postMessage({ type: "requestResourceLibrary" });
    if (this.source.group === "folders") this.prepareFolderSourcePath();
    this.load(true);
  }

  close(): void {
    if (this.searchTimer) { clearTimeout(this.searchTimer); this.searchTimer = null; }
    this.resourceUsageInfo.clear();
    this.requestedUsageKeys.clear();
    this.usageObserver?.disconnect();
    this.usageObserver = null;
    this.folders.clearOnClose();
  }

  capturePersistedState(persisted: PersistedResourceBrowserState): void {
    persisted.sourceKey = sourceKey(this.source);
    persisted.librarySearch = this.filter.query;
    persisted.libraryCategory = this.filter.category;
    persisted.libraryArchitecture = this.filter.architecture;
    persisted.libraryCreator = this.filter.creator || "all";
    persisted.libraryTagFilters = [...this.filter.tags];
    persisted.libraryFavoritesOnly = this.filter.favouritesOnly;
    persisted.librarySort = this.filter.sort;
    persisted.libraryStatus = this.filter.status;
  }

  refreshAfterLibraryChange(): void {
    if (this.source.group === "all") this.load(false);
    else this.draw(false);
  }

  isFolderMode(): boolean { return this.source.group === "folders"; }
  isAllMode(): boolean { return this.source.group === "all"; }
  isIndexView(): boolean { return usesIndex(this.source, this.effectiveFilter()); }

  activeFolderRoot(): FolderRoot | null {
    return this.source.group === "folders" && this.source.id === "root"
      ? getFolderRoots().find((r) => r.id === (this.source as { rootId: string }).rootId) ?? null
      : null;
  }

  effectiveFilter(): ModelsFilter {
    const type = this.host.getOptions()?.resourceType ?? "nam";
    return this.source.group === "library" && this.source.id === "favourites"
      ? { ...this.filter, type, favouritesOnly: true }
      : { ...this.filter, type };
  }

  private prepareFolderSourcePath(): void {
    const root = this.activeFolderRoot();
    if (!root) { this.folders.folderCurrentPath = ""; return; }
    const start = resolveFolderStartLocation(this.folders.folderContextKey);
    if (start.root?.id === root.id && isPathWithinRoot(start.path, root.path)) {
      this.folders.folderCurrentPath = start.path;
    } else if (!this.folders.folderCurrentPath || !isPathWithinRoot(this.folders.folderCurrentPath, root.path)) {
      this.folders.folderCurrentPath = root.path;
    }
    if (getActiveRootId() !== root.id) setActiveRootId(root.id);
  }

  setSource(next: ModelsSource): void {
    const options = this.host.getOptions();
    if (!options) return;
    if (this.source.group === "folders" && !this.isIndexView()) this.folders.saveCurrentScrollPosition();
    const previous = this.source;
    const resolved = resolveSource(next, {
      savedFilterNames: pickerSavedFilterNames(options.resourceType),
      rootIds: getFolderRoots().map((r) => r.id),
    });
    this.source = resolved;
    if (resolved.group === "library" && resolved.id === "saved") {
      const saved = readSavedLibraryFilters().find((entry) => entry.name === resolved.name);
      if (saved) {
        this.filter = { ...fromSavedFilter(saved), type: options.resourceType };
        this.categoryFromSlotHint = false;
      }
    } else if (previous.group === "library" && previous.id === "saved" && !sameSource(previous, resolved)) {
      this.filter = { ...EMPTY_FILTER, type: options.resourceType, tags: [], sort: this.filter.sort };
      this.categoryFromSlotHint = false;
    }
    if ((resolved.group === "folders" || resolved.group === "all") && this.categoryFromSlotHint) {
      this.filter = { ...this.filter, category: "all" };
      this.categoryFromSlotHint = false;
    }
    this.filter = { ...filterForGroup(this.filter, resolved.group), type: options.resourceType };
    if (this.els) this.els.search.value = this.filter.query;
    this.expandedLibraryItemId = null;
    this.expandedFolderItemPath = null;
    if (resolved.group === "folders") this.prepareFolderSourcePath();
    else this.folders.clearListings();
    this.host.saveState();
    this.host.updateSelectButtonState();
    this.load(true);
  }

  openFolderPath(path: string, rootId?: string, restoreScroll = false): void {
    const options = this.host.getOptions();
    if (!options) return;
    const roots = getFolderRoots();
    const root = (rootId ? roots.find((r) => r.id === rootId) : null)
      ?? roots.find((r) => isPathWithinRoot(path, r.path))
      ?? this.activeFolderRoot();
    if (!root) return;
    if (!restoreScroll) this.folders.saveCurrentScrollPosition();
    this.source = { group: "folders", id: "root", rootId: root.id };
    this.filter = {
      ...filterForGroup(this.filter, "folders"),
      type: options.resourceType,
      query: "",
      category: "all",
      tags: [],
      status: "all",
      favouritesOnly: false,
      copiesOf: null,
    };
    if (this.els) this.els.search.value = "";
    if (getActiveRootId() !== root.id) setActiveRootId(root.id);
    this.folders.folderCurrentPath = path || root.path;
    this.expandedFolderItemPath = null;
    this.host.saveState();
    this.folders.requestDirectory(this.folders.folderCurrentPath, restoreScroll);
    this.draw(true, 0);
  }

  setFilter(patch: Partial<ModelsFilter>): void {
    const type = this.host.getOptions()?.resourceType ?? "nam";
    if (patch.category !== undefined) this.categoryFromSlotHint = false;
    this.filter = { ...this.filter, ...patch, type };
    this.host.saveState();
    this.load(true);
  }

  clearFilters(): void {
    const type = this.host.getOptions()?.resourceType ?? "nam";
    this.categoryFromSlotHint = false;
    this.filter = { ...EMPTY_FILTER, type, tags: [], sort: this.filter.sort };
    if (this.els) this.els.search.value = "";
    this.host.saveState();
    this.load(true);
  }

  load(resetScroll = true): void {
    if (this.searchTimer) { clearTimeout(this.searchTimer); this.searchTimer = null; }
    if (this.source.group === "folders" || this.source.group === "all") {
      const root = this.activeFolderRoot();
      if (this.isIndexView()) {
        this.folders.requestIndex(this.effectiveFilter(), root ? (this.folders.folderCurrentPath || root.path) : "", this.source.group === "all");
      } else if (this.source.group === "folders" && root) {
        this.folders.requestDirectory(this.folders.folderCurrentPath || root.path, false);
      } else {
        this.folders.clearListings();
      }
    }
    this.draw(resetScroll, 0);
  }

  draw(resetScroll = false, targetScrollTop?: number): void {
    if (!this.els || !this.host.getOptions()) return;
    const options = this.host.getOptions()!;
    this.kindOptions = pickerKindOptions(options.resourceType);
    if (this.source.group === "all") renderPickerAllList(this.renderContext(options), resetScroll, targetScrollTop);
    else if (this.source.group === "library") renderPickerLibraryList(this.renderContext(options));
    else renderPickerFoldersList(this.renderContext(options), resetScroll, targetScrollTop);
    this.updateNavigationButtons();
    this.host.updateSelectButtonState();
  }

  private drawToolbar(shown: number, total: number, empty: EmptyState | null): void {
    const els = this.els;
    const options = this.host.getOptions();
    if (!els || !options) return;
    const filter = this.filter;
    const rail = pickerRailModel(options.resourceType, this.source, this.offlineFolders, Boolean(options.nodeId));
    els.rail.innerHTML = renderRail(rail);
    els.sourceLabel.textContent = sourceLabel(rail);
    if (document.activeElement !== els.search && els.search.value !== filter.query) els.search.value = filter.query;
    els.kindLabel.textContent = pickerCategoryLabel(filter.category);
    els.kindBtn.dataset.category = filter.category;
    els.kindBtn.classList.toggle("is-set", filter.category !== "all");
    els.favBtn.hidden = this.source.group === "library" && this.source.id === "favourites";
    els.favBtn.setAttribute("aria-pressed", String(filter.favouritesOnly));
    els.tagsCount.hidden = filter.tags.length === 0;
    els.tagsCount.textContent = String(filter.tags.length);
    els.tagsBtn.classList.toggle("is-set", filter.tags.length > 0);
    els.sortLabel.textContent = SORT_LABELS[filter.sort];
    const behind = popoverFilterCount(filter);
    els.filtersCount.hidden = behind === 0;
    els.filtersCount.textContent = String(behind);
    els.filtersBtn.classList.toggle("is-set", behind > 0);
    els.count.textContent = empty === "loading" ? "" : countLabel(shown, total);

    const chips = renderChips(filterChips(filter));
    els.chips.hidden = !chips;
    els.chips.innerHTML = chips;

    const root = this.activeFolderRoot();
    const stats = localIndexStatus().stats ?? {};
    const problem = filter.status === "not-found" || filter.status === "offline" ? filter.status : "";
    const problems = (this.source.group === "folders" || this.source.group === "all")
      ? renderProblems(stats.missingLocations ?? 0, stats.offlineLocations ?? 0, problem)
      : "";
    els.path.hidden = !(root || problems);
    els.upBtn.hidden = !root;
    els.crumbs.hidden = !root;
    els.goDefaultBtn.hidden = !root;
    els.setDefaultBtn.hidden = !root;
    if (root) {
      const here = this.folders.folderListing?.path || this.folders.folderCurrentPath || root.path;
      renderClickableBreadcrumbs(els.crumbs, here, root.path, root.label, this.isIndexView() ? "subfolders" : "folder");
      els.upBtn.disabled = normalizeFolderPath(here) === normalizeFolderPath(root.path);
      updateFolderDefaultControls(els.setDefaultBtn, els.goDefaultBtn, this.folders.folderContextKey, here);
    }
    els.problems.innerHTML = problems;
  }

  private libraryRowContext(): ResourceRowContext { return buildPickerLibraryRowContext(this.resourceUsageInfo, (id) => this.host.isResourceFavorite(id)); }

  private renderContext(options: ResourceBrowserOptions): PickerRenderContext {
    return {
      list: this.els!.list, options, filter: this.filter, effectiveFilter: this.effectiveFilter(),
      selectedResourceId: this.host.getSelectedResourceId(), expandedLibraryItemId: this.expandedLibraryItemId,
      expandedFolderItemPath: this.expandedFolderItemPath, resourceUsageInfo: this.resourceUsageInfo,
      packGrouping: this.packGrouping, folders: this.folders, folderVirtualList: this.folderVirtualList,
      groupToggles: this.groupToggles, isIndexView: this.isIndexView(), activeFolderRoot: this.activeFolderRoot(),
      isResourceFavorite: (id) => this.host.isResourceFavorite(id),
      recordLibraryNavigation: (type, category, hint, state, aliasById) => this.host.recordLibraryNavigation(type, category, hint, state, aliasById),
      rememberNavigationView: (key, view) => this.host.rememberNavigationView(key, view),
      drawToolbar: (shown, total, empty) => this.drawToolbar(shown, total, empty),
      observeVisibleUsage: (type) => this.observeVisibleUsage(type),
      setListedFolderFiles: (files) => { this.listedFolderFiles = files; },
      clearRowStateCache: () => { this.rowStateForPass = null; this.libraryRowContextForPass = null; },
    };
  }

  private libraryRowContextForPass: ResourceRowContext | null = null;

  private setExpandedKey(kind: "library" | "file", next: string | null): void {
    const prev = kind === "library" ? this.expandedLibraryItemId : this.expandedFolderItemPath;
    if (prev) this.folderVirtualList.forgetMeasurement(`${kind}:${prev}`);
    if (kind === "library") this.expandedLibraryItemId = next;
    else this.expandedFolderItemPath = next;
    if (next) this.folderVirtualList.forgetMeasurement(`${kind}:${next}`);
  }

  private buildFolderRowState(): FolderRowState {
    return buildPickerFolderRowState(this.host.getOptions(), this.activeFolderRoot(), this.folders, this.isIndexView(), this.expandedFolderItemPath, (id) => this.host.isResourceFavorite(id));
  }

  private renderFolderEntry(entry: FolderVirtualEntry): string {
    if (!this.rowStateForPass) {
      this.rowStateForPass = this.buildFolderRowState();
      this.libraryRowContextForPass = this.libraryRowContext();
      queueMicrotask(() => { this.rowStateForPass = null; this.libraryRowContextForPass = null; });
    }
    const options = this.host.getOptions();
    const rowContext = this.libraryRowContextForPass ?? this.libraryRowContext();
    return renderPickerFolderEntry(entry, this.rowStateForPass, options ? (res) => renderPickerLibraryItemRow(res, {
      resourceType: options.resourceType,
      rowContext,
      selected: Boolean(this.host.getSelectedResourceId()) && res.id === this.host.getSelectedResourceId(),
      expanded: this.expandedLibraryItemId === res.id,
      tone3000: isFeatureEnabled(Features.OnlineTones),
      hideCategory: this.filter.category !== "all",
    }) : undefined);
  }

  scrollSelectedLibraryItemIntoView(): void {
    const selectedId = this.host.getSelectedResourceId();
    if (!this.els || (this.source.group !== "library" && this.source.group !== "all") || !selectedId) return;
    if (this.source.group === "all") {
      const idx = this.folderVirtualList.indexOfKey(`library:${selectedId}`);
      if (idx >= 0) { this.folderVirtualList.scrollToIndex(idx); return; }
    }
    this.els.list.querySelector<HTMLElement>(`.resource-browser-item[data-resource-id="${CSS.escape(selectedId)}"]`)?.scrollIntoView({ behavior: "instant", block: "center" });
  }

  applyLibrarySelectionHighlight(): void {
    const options = this.host.getOptions();
    if (!this.els || !options || (this.source.group !== "library" && this.source.group !== "all")) return;
    applyPickerLibrarySelectionHighlight(this.els.list, options.resourceType, this.host.getSelectedResourceId(), this.source.group === "all");
    this.updateNavigationButtons();
  }

  private previewFolderFile(path: string): void {
    const options = this.host.getOptions();
    if (!options) return;
    this.host.cancelTone3000Preview();
    if (this.source.group === "all") this.host.setSelectedResourceId("");
    this.folders.selectedFolderPath = path;
    if (options.nodeId && (this.folders.folderPreviewPath !== path || !this.folders.folderPreviewActive)) {
      this.host.setLibraryPreviewActive(false);
      this.folders.folderPreviewActive = true;
      this.folders.folderPreviewPath = path;
      postMessage({
        type: "updateNodeResource",
        nodeId: options.nodeId,
        resourceType: options.resourceType,
        resourceId: "",
        filePath: path,
        resourceIndex: options.resourceIndex ?? 0,
      });
      showNotification(tr("common.previewing"), tr("library.pressToKeepIt", { name: this.folders.folderFileDisplayName(path), action: useResourceLabel(options.resourceType) }));
    }
    this.host.updateSelectButtonState();
    if (!this.els) return;
    applyPickerFolderSelectionHighlight(this.els.list, this.folders.selectedFolderPath, this.folders.folderPreviewPath, this.source.group === "all");
    this.updateNavigationButtons();
  }

  selectFolderPathAndPreview(path: string): void {
    this.previewFolderFile(path);
    this.draw(false);
  }

  updateNavigationButtons(): void {
    if (!this.els) return;
    const prev = this.host.canStep(-1);
    const next = this.host.canStep(1);
    this.els.prevBtn.disabled = !prev;
    this.els.prevBtn.setAttribute("aria-disabled", prev ? "false" : "true");
    this.els.nextBtn.disabled = !next;
    this.els.nextBtn.setAttribute("aria-disabled", next ? "false" : "true");
  }

  private observeVisibleUsage(resourceType: string): void {
    if (!this.els) return;
    const request = (row: HTMLElement): void => {
      const id = row.dataset.resourceId;
      if (!id) return;
      const key = `${resourceType}:${id}`;
      if (this.resourceUsageInfo.has(key) || this.requestedUsageKeys.has(key)) return;
      this.requestedUsageKeys.add(key);
      postMessage({ type: "queryResourceUsage", resourceType, resourceId: id });
    };
    const rows = this.els.list.querySelectorAll<HTMLElement>(".resource-browser-item-row[data-resource-id]");
    if (typeof IntersectionObserver === "undefined") { rows.forEach(request); return; }
    this.usageObserver?.disconnect();
    this.usageObserver = new IntersectionObserver((entries, observer) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        request(entry.target as HTMLElement);
        observer.unobserve(entry.target);
      }
    });
    rows.forEach((row) => this.usageObserver!.observe(row));
  }

  // ── Rail & Toolbar Popovers ──────────────────────────────────────────────────

  private onRailClick(event: Event): void {
    const target = event.target instanceof Element ? event.target : null;
    const remove = target?.closest<HTMLElement>("[data-delete-filter]");
    if (remove) { void deletePickerSavedFilter(remove.dataset.deleteFilter ?? "", this.menusHost); return; }
    const menu = target?.closest<HTMLElement>("[data-folder-menu]");
    if (menu) { void openPickerFolderMenu(menu.dataset.folderMenu ?? "", menu, undefined, this.menusHost); return; }
    if (target?.closest("[data-add-file]")) { this.host.browseForFile(); return; }
    if (target?.closest("[data-add-folder]")) { this.addFolder(); return; }
    const source = parseSourceKey(target?.closest<HTMLElement>("[data-source]")?.dataset.source);
    if (source) this.setSource(source);
  }

  private addFolder(): void {
    this.browsingForFolder = true;
    postMessage({ type: "browseResourceFolder" });
  }

  private openFolderMenu(rootId: string, anchor: HTMLElement | null, point?: { x: number; y: number }): Promise<void> { return openPickerFolderMenu(rootId, anchor, point, this.menusHost); }
  private openSourceMenu(): Promise<void> { return this.els ? openPickerSourceMenu(this.els.sourceBtn, this.menusHost) : Promise.resolve(); }
  private openKindMenu(): Promise<void> { return this.els ? openPickerKindMenu(this.els.kindBtn, this.menusHost) : Promise.resolve(); }
  private openTagsMenu(): void { if (this.els) openPickerTagsMenu(this.els.tagsBtn, this.menusHost); }
  private openSortMenu(): Promise<void> { return this.els ? openPickerSortMenu(this.els.sortBtn, this.menusHost) : Promise.resolve(); }
  private openFiltersMenu(): void { if (this.els) openPickerFiltersMenu(this.els.filtersBtn, this.menusHost); }
  private openToolsMenu(): Promise<void> { return this.els ? openPickerToolsMenu(this.els.toolsBtn, this.menusHost) : Promise.resolve(); }

  private navigateFolderUp(): void {
    const root = this.activeFolderRoot();
    const here = this.folders.folderListing?.path || this.folders.folderCurrentPath;
    if (!root || !here || normalizeFolderPath(here) === normalizeFolderPath(root.path)) return;
    const raw = this.folders.folderListing?.parent || here.replace(/[\\/]+$/, "").replace(/[\\/][^\\/]*$/, "");
    const parent = /^[a-z]:$/i.test(raw) ? `${raw}\\` : raw || (here.startsWith("/") ? "/" : "");
    if (!parent || !isPathWithinRoot(parent, root.path)) return;
    this.folders.lastVisitedChildByParent.set(normalizeFolderPath(parent), normalizeFolderPath(here));
    this.openFolderPath(parent, root.id, true);
  }

  private goToDefaultFolder(): void {
    const def = resolveFolderDefaultLocation(this.folders.folderContextKey);
    if (def) this.openFolderPath(def.path, def.root.id, false);
  }
}
