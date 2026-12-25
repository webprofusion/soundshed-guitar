/**
 * Resource Browser Modal
 *
 * Modal for selecting NAM models and IRs for an effect slot with:
 * - Consolidated Library tab (Models & IRs layout with Library and Folders sources,
 *   aggregated Category and Tags selectors, in-place preview, and pick-mode rows)
 * - Tone3000 tab (browse, By Audio, and favourites with remote preview/import)
 */

import { recordAppSetting } from "./appSettingsStore.js";
import { postMessage, restoreNodeResource, sendResourceFavorite } from "./bridge.js";
import { FEATURE_FLAGS_CHANGED_EVENT, Features, isFeatureEnabled } from "./featureFlags.js";
import { showNotification } from "./notifications.js";
import { ResourceEditPopover, type EditPopoverOptions } from "./resourceBrowser/editPopover.js";
import { getResourceCreator, getResourceTags, normalizeFilterValue, normalizeNamArchitectureBadge, resolveLibraryCategoryFromHint } from "./resourceBrowser/helpers.js";
import { NavigationLists } from "./resourceBrowser/navigationListing.js";
import { PickerLibraryView } from "./resourceBrowser/pickerLibraryView.js";
import { useResourceLabel } from "./resourceBrowser/pickerToolbarMenus.js";
import { DEFAULT_RESOURCE_CONTEXT_KEY, RESOURCE_FAVORITES_SETTING } from "./resourceBrowser/settings.js";
import { TONE3000_IR_GEAR_OPTIONS, slotImportCategory, slotLibraryCategoryHint, slotStateKey, slotTitle, slotTone3000IrGear } from "./resourceBrowser/slot.js";
import { tone3000PreviewPayload } from "./resourceBrowser/tone3000Navigation.js";
import { Tone3000Tab } from "./resourceBrowser/tone3000Tab.js";
import type {
  LibraryFilterSnapshot, NavigationCacheOptions, PersistedResourceBrowserState, PreviewLoadingState,
  PreviewState, ResourceBrowserOptions, ResourceBrowserTab, ResourceImportedDetail, ResourceNavigationResult,
  ResourceNavigationState, ResourceType,
} from "./resourceBrowser/types.js";
import { deduplicateResourcesByHashAndPath, resolveResourceIdAlias } from "./resourceDedup.js";
import { uiState } from "./state.js";
import { isTone3000AuthReady, tone3000AuthenticatedFetch } from "./tone3000.js";
import type { Tone3000Architecture, Tone3000Tone } from "./tone3000ApiTypes.js";
import { canLookUpOnTone3000 } from "./tone3000ContentHash.js";
import { tone3000ToneFromResource } from "./tone3000Shared.js";
import { sameCategory } from "./tonesPanel/models/model.js";
import type { LibraryResource } from "./types.js";
import { escapeHtml, findResourceById } from "./utils.js";
import { tr, trHtml } from "./i18n.js";

export type { ResourceNavigationResult } from "./resourceBrowser/types.js";

export class ResourceBrowserModal {
  /** Consolidated Library + Folders view (Models & IRs layout in pick mode). */
  readonly libraryView: PickerLibraryView;

  /** The Tone3000 tab. */
  private readonly tone3000Tab: Tone3000Tab;

  /** Each slot's next/prev list as rows, for the lists drawn beside the slots. */
  readonly navigationLists: NavigationLists;

  constructor() {
    this.libraryView = new PickerLibraryView({
      getOptions: () => this.options,
      isModalOpen: () => this.modal?.style.display === "flex",
      isLibraryTabActive: () => this.activeTab === "library",
      getSelectedResourceId: () => this.selectedResourceId,
      setSelectedResourceId: (id) => { this.selectedResourceId = id; },
      setLibraryPreviewActive: (active) => { this.libraryPreviewActive = active; },
      previewLibraryResource: (id) => this.previewLibraryResource(id),
      cancelTone3000Preview: () => { if (this.previewState?.active) this.cancelPreview(); },
      confirmSelection: () => this.confirmSelection(),
      closeModal: () => this.close(),
      isResourceFavorite: (id) => this.isResourceFavorite(id),
      setResourceFavorite: (id, fav) => this.setResourceFavorite(id, fav),
      openEditPopover: (id, type) => this.editPopover.open(id, type),
      openEditPopoverForValues: (opts) => this.editPopover.openForValues(opts),
      resolveDefaultImportCategory: (fallback) => this.resolveDefaultImportCategory(fallback),
      openTone3000Source: (tone, arch, res) => this.openTone3000FromLibrary(tone, arch, res),
      updateSelectButtonState: () => this.updateSelectButtonState(),
      saveState: () => this.saveCurrentStateForResourceType(),
      rememberNavigationView: (contextKey, view) => this.lastNavigationViewByContext.set(contextKey, view),
      recordLibraryNavigation: (type, category, hint, navState, aliasById) => {
        this.libraryResourceAliases.set(type, aliasById);
        const contextKey = this.libraryView.folders.folderContextKey;
        const cacheKey = this.buildLibraryNavigationCacheKey(type, category, contextKey);
        this.libraryNavigationStates.set(cacheKey, navState);
        const hintCacheKey = this.buildLibraryNavigationCacheKey(type, hint, contextKey);
        if (hintCacheKey !== cacheKey) this.libraryNavigationStates.set(hintCacheKey, navState);
        this.dispatchLibraryNavigationCacheUpdated(type, category);
      },
      stepSelection: (offset) => this.navigateSelection(offset),
      canStep: (offset) => Boolean(this.adjacentForCurrentMode(offset)),
      browseForFile: () => this.browseForLibraryFile(),
    });

    this.tone3000Tab = new Tone3000Tab({
      getOptions: () => this.options,
      getSelectedArchitecture: () => this.getSelectedArchitecture(),
      getContextKey: () => this.libraryView.folders.folderContextKey,
      rememberNavigationView: (contextKey, view) => this.lastNavigationViewByContext.set(contextKey, view),
      getNavigationView: (contextKey) => this.lastNavigationViewByContext.get(contextKey),
      getPreviewState: () => this.previewState,
      getPreviewLoading: () => this.previewLoading,
      startPreview: (toneId, modelId, modelUrl) => this.startPreview(toneId, modelId, modelUrl),
      cancelPreview: (restoreOriginal) => this.cancelPreview(restoreOriginal),
      selectAndImportModel: (toneId, modelId, modelUrl, modelName) =>
        this.selectAndImportModel(toneId, modelId, modelUrl, modelName),
      closeModal: () => this.close(),
      renderFavoritesPrompt: () => this.renderFavoritesPrompt(),
      saveState: () => this.saveCurrentStateForResourceType(),
    });

    this.navigationLists = new NavigationLists({
      views: this.lastNavigationViewByContext,
      folderStates: this.libraryView.folders.folderNavigationStates,
      navigator: this.tone3000Tab.navigation,
      getLibraryState: (type, options) => this.getOrBuildLibraryNavigationState(type, options),
    });
  }

  /** Whether the node prev/next controls should keep walking a Tone3000 result set. */
  isTone3000NavigationActive(resourceType: ResourceType, options?: NavigationCacheOptions): boolean {
    return this.tone3000Tab.navigation.isTone3000NavigationActive(resourceType, options);
  }

  /** Move to the next or previous model in that result set, importing if needed. */
  stepTone3000Resource(
    resourceType: ResourceType,
    currentResourceId: string,
    offset: number,
    options?: NavigationCacheOptions,
  ): Promise<ResourceNavigationResult | null> {
    return this.tone3000Tab.navigation.stepTone3000Resource(resourceType, currentResourceId, offset, options);
  }

  private initialized = false;
  private options: ResourceBrowserOptions | null = null;
  private previewState: PreviewState | null = null;
  private originalResourceId = "";
  private libraryPreviewActive = false;
  private selectedResourceId = "";

  // Modal chrome DOM
  private modal: HTMLElement | null = null;
  private title: HTMLElement | null = null;
  private closeBtn: HTMLButtonElement | null = null;
  private cancelBtn: HTMLButtonElement | null = null;
  private selectBtn: HTMLButtonElement | null = null;
  private footerHint: HTMLElement | null = null;
  private defaultFooterHint = "";
  private tabsContainer: HTMLElement | null = null;
  private tone3000BrandLink: HTMLElement | null = null;
  private tabButtons: HTMLButtonElement[] = [];
  private tabPanels: HTMLElement[] = [];
  private activeTab: ResourceBrowserTab = "library";

  private readonly editPopover = new ResourceEditPopover({
    buildFolderImportPayload: (path, resourceType, values) => this.libraryView.folders.buildFolderImportPayload(path, resourceType, values),
    folderFileDisplayName: (path) => this.libraryView.folders.folderFileDisplayName(path),
  });

  // Per-slot navigation & state caches
  private libraryNavigationStates = new Map<string, ResourceNavigationState>();
  private pendingLibraryNavigationRefreshes = new Map<string, number>();
  private libraryResourceAliases = new Map<string, Map<string, string>>();
  private lastNavigationViewByContext = new Map<string, "library" | "folder" | "tone3000">();
  private previewLoading: PreviewLoadingState | null = null;
  private tone3000SelectInFlight = false;
  private persistedStateBySlot = new Map<string, PersistedResourceBrowserState>();
  private previewSequence = 0;

  private handleResourceImportedEvent = (event: Event): void => {
    const detail = (event as CustomEvent<ResourceImportedDetail>).detail;
    if (!this.options || !this.modal || this.modal.style.display !== "flex") return;

    if (this.libraryView.folders.handleResourceImported(detail)) {
      return;
    }

    const importedType = detail?.resourceType;
    if (importedType && importedType === this.options.resourceType && !this.libraryView.isFolderMode()) {
      const resources = uiState.resourceLibrary[importedType] ?? [];
      const normalizedPath = (detail?.filePath ?? "").trim().replace(/\\/g, "/").toLowerCase();
      const matchedId = (detail?.id ?? "").trim()
        || resources.find((resource) => {
          const resourcePath = (resource.filePath ?? "").trim().replace(/\\/g, "/").toLowerCase();
          return normalizedPath.length > 0 && resourcePath === normalizedPath;
        })?.id
        || "";
      // Ensure freshly imported local resources are visible even when a category filter is active.
      this.libraryView.filter = { ...this.libraryView.filter, category: "all" };
      if (matchedId) {
        this.selectedResourceId = matchedId;
        this.libraryView.refreshAfterLibraryChange();
        this.libraryView.scrollSelectedLibraryItemIntoView();
        this.updateSelectButtonState();
        this.saveCurrentStateForResourceType();
        return;
      }
    }
    this.libraryView.refreshAfterLibraryChange();
  };

  private handleResourceRemovedEvent = (event: Event): void => {
    if (!this.options || !this.modal || this.modal.style.display !== "flex") return;
    const detail = (event as CustomEvent<{ id?: string; resourceType?: string }>).detail;
    const removedId = (detail?.id ?? "").trim();
    if (removedId) {
      this.setResourceFavorite(removedId, false);
      if (this.selectedResourceId === removedId) {
        this.selectedResourceId = "";
        this.updateSelectButtonState();
      }
    }
    this.libraryView.refreshAfterLibraryChange();
  };

  private initialize(): void {
    if (this.initialized) return;
    this.initialized = true;

    this.modal = document.getElementById("resource-browser-modal");
    if (!this.modal) {
      console.warn("ResourceBrowserModal: modal element not found");
      return;
    }

    this.title = document.getElementById("resource-browser-title");
    this.closeBtn = document.getElementById("resource-browser-close") as HTMLButtonElement | null;
    this.cancelBtn = document.getElementById("resource-browser-cancel") as HTMLButtonElement | null;
    this.selectBtn = document.getElementById("resource-browser-select") as HTMLButtonElement | null;
    this.footerHint = this.modal.querySelector(".resource-browser-footer-hint") as HTMLElement | null;
    this.defaultFooterHint = this.footerHint?.textContent ?? "";

    this.tabsContainer = this.modal.querySelector(".resource-browser-tabs") as HTMLElement | null;
    this.tone3000BrandLink = document.getElementById("resource-browser-tone3000-brand");
    this.tabButtons = Array.from(this.modal.querySelectorAll(".resource-browser-tab-btn")) as HTMLButtonElement[];
    this.tabPanels = Array.from(this.modal.querySelectorAll(".resource-browser-tab-panel")) as HTMLElement[];

    this.closeBtn?.addEventListener("click", () => this.close());
    this.cancelBtn?.addEventListener("click", () => this.close());
    this.selectBtn?.addEventListener("click", () => this.confirmSelection());
    this.modal.addEventListener("mousedown", (event) => {
      if (event.target === this.modal) this.close();
    });

    this.tabButtons.forEach((btn) => {
      btn.addEventListener("click", () => {
        const tab = btn.dataset.tab as ResourceBrowserTab | undefined;
        if (tab) this.setActiveTab(tab);
      });
    });

    this.libraryView.initialize();
    this.tone3000Tab.initialize();

    document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => this.handleFeatureFlagsChanged());
    document.addEventListener("resource-browser:resource-imported", this.handleResourceImportedEvent as EventListener);
    document.addEventListener("resource-browser:resource-removed", this.handleResourceRemovedEvent as EventListener);
    this.syncAvailableTabs();
  }

  private createDefaultPersistedState(options: ResourceBrowserOptions): PersistedResourceBrowserState {
    const isIr = options.resourceType === "ir";
    return {
      activeTab: "library",
      sourceKey: "library:all",
      librarySearch: "",
      libraryCategory: "all",
      libraryArchitecture: "all",
      libraryCreator: "all",
      libraryTagFilters: [],
      libraryFavoritesOnly: false,
      librarySort: "name",
      libraryStatus: "all",
      tone3000Search: "",
      tone3000Category: isIr ? slotTone3000IrGear(options) : (options.tone3000CategoryFilter ?? "amp"),
      tone3000Sort: "popular",
      tone3000Architecture: isIr ? "all" : "2",
      tone3000FavoritesOnly: false,
      tone3000Page: 1,
      tone3000TotalPages: 1,
      tone3000Tones: [],
      expandedToneId: null,
      toneModelsCache: [],
    };
  }

  private getOrCreatePersistedState(options: ResourceBrowserOptions): PersistedResourceBrowserState {
    const key = slotStateKey(options);
    const existing = this.persistedStateBySlot.get(key);
    if (existing) return existing;
    const created = this.createDefaultPersistedState(options);
    this.persistedStateBySlot.set(key, created);
    return created;
  }

  private saveCurrentStateForResourceType(): void {
    if (!this.options) return;
    const persisted = this.getOrCreatePersistedState(this.options);
    persisted.activeTab = this.activeTab;
    this.libraryView.capturePersistedState(persisted);
    this.tone3000Tab.captureTone3000State(persisted, this.options.resourceType);
  }

  private renderFavoritesPrompt(): string {
    return `<div class="resource-browser-empty">
      <p>${trHtml("library.signInWithYourTone3000")}</p>
      <button type="button" class="btn btn-primary" data-tone3000-oauth-signin>${trHtml("common.signInWithTone3000")}</button>
    </div>`;
  }

  private resolveDefaultImportCategory(fallbackCategory: string): string {
    return slotImportCategory(this.options, fallbackCategory);
  }

  private browseForLibraryFile(): void {
    if (!this.options?.nodeId) return;
    postMessage({
      type: "browseNodeResource",
      nodeId: this.options.nodeId,
      resourceType: this.options.resourceType,
      resourceIndex: this.options.resourceIndex,
      exposedResourceId: this.options.exposedResourceId,
      category: this.resolveDefaultImportCategory("Local"),
    });
  }

  private openTone3000FromLibrary(tone: Tone3000Tone, arch?: string, resource?: LibraryResource): void {
    this.setActiveTab("tone3000", false);
    void this.tone3000Tab.openSourceTone(tone, arch, resource).then((reason) => this.fallBackToLibrary(reason));
  }

  private fallBackToLibrary(reason: string | null): void {
    if (!reason || !this.options) return;
    showNotification(tr("library.tone3000PackUnavailable"), tr("library.showingTheModelInYour", { reason }));
    this.setActiveTab("library");
    this.libraryView.draw(false);
    if (this.selectedResourceId && !document.querySelector("#resource-browser-library-list .resource-browser-item-row.is-selected")) {
      this.libraryView.clearFilters();
    }
    requestAnimationFrame(() => this.libraryView.scrollSelectedLibraryItemIntoView());
  }

  private updateTone3000CategoryControls(options: ResourceBrowserOptions): void {
    const resourceType = options.resourceType;
    if (this.tone3000Tab.tone3000Category) {
      if (resourceType === "ir") {
        this.tone3000Tab.tone3000Category.innerHTML = TONE3000_IR_GEAR_OPTIONS
          .map((gear) => `<option value="${escapeHtml(gear.value)}">${escapeHtml(gear.label)}</option>`).join("");
        this.tone3000Tab.tone3000Category.value = slotTone3000IrGear(options);
        this.tone3000Tab.tone3000Category.disabled = false;
      } else {
        this.tone3000Tab.tone3000Category.innerHTML = `
          <option value="amp" selected>${trHtml("common.amps")}</option>
          <option value="pedal">${trHtml("common.pedalsFx")}</option>
          <option value="preamp">${trHtml("common.preamps")}</option>
          <option value="full-rig">${trHtml("common.fullRigs")}</option>
        `;
        this.tone3000Tab.tone3000Category.value = options.tone3000CategoryFilter ?? "amp";
        this.tone3000Tab.tone3000Category.disabled = false;
      }
    }
    if (this.tone3000Tab.tone3000Architecture) {
      const isIr = resourceType === "ir";
      this.tone3000Tab.tone3000Architecture.disabled = isIr;
      this.tone3000Tab.tone3000Architecture.value = isIr ? "all" : "2";
    }
  }

  open(options: ResourceBrowserOptions): void {
    this.initialize();
    if (!this.modal) return;

    this.tone3000Tab.invalidateRequests();
    this.options = options;
    this.selectedResourceId = options.currentId ?? "";
    this.originalResourceId = options.currentId ?? "";
    this.previewState = null;
    this.previewLoading = null;
    this.libraryPreviewActive = false;
    this.editPopover.close();

    if (this.title) this.title.textContent = options.title ?? slotTitle(options);
    if (this.footerHint) this.footerHint.textContent = options.hint ?? this.defaultFooterHint;

    const persisted = this.getOrCreatePersistedState(options);
    this.updateTone3000CategoryControls(options);
    this.tone3000Tab.restoreTone3000Controls(persisted, options.resourceType);
    this.tone3000Tab.restoreTone3000Results(persisted);
    this.activeTab = persisted.activeTab === "tone3000" ? "tone3000" : "library";

    this.libraryView.open(options, persisted);

    if (this.tone3000Tab.tone3000List) {
      if (this.tone3000Tab.tone3000Tones.length > 0) {
        this.tone3000Tab.renderTone3000List();
      } else {
        this.tone3000Tab.tone3000List.innerHTML = this.tone3000Tab.tone3000FavoritesOnly
          ? `<div class="resource-browser-empty">${trHtml("tone3000.noFavouriteTonesFoundFavourite")}</div>`
          : `<div class="resource-browser-empty">${trHtml("library.enterASearchQueryTo")}</div>`;
      }
    }
    this.tone3000Tab.updateTone3000Pagination(false);
    if (this.tone3000Tab.tone3000PageLabel) {
      this.tone3000Tab.tone3000PageLabel.textContent = this.tone3000Tab.tone3000TotalPages > 1
        ? tr("common.pageOf", { page: this.tone3000Tab.tone3000Page, total: this.tone3000Tab.tone3000TotalPages })
        : tr("common.page", { page: this.tone3000Tab.tone3000Page });
    }
    this.syncAvailableTabs();

    const currentResource = findResourceById(uiState.resourceLibrary[options.resourceType] ?? [], options.currentId ?? "");
    const sourceTone = isFeatureEnabled(Features.OnlineTones) ? tone3000ToneFromResource(currentResource) : null;
    const requestedTab: ResourceBrowserTab = options.initialTab === "tone3000"
      ? "tone3000"
      : options.initialTab === "folder" || options.initialTab === "library"
        ? "library"
        : this.activeTab;
    this.setActiveTab(sourceTone ? "tone3000" : requestedTab, !sourceTone);
    if (sourceTone) {
      void this.tone3000Tab.openSourceTone(sourceTone, currentResource?.metadata?.architectureVersion, currentResource)
        .then((reason) => this.fallBackToLibrary(reason));
    }

    this.updateSelectButtonState();
    this.saveCurrentStateForResourceType();
    this.modal.style.display = "flex";
    requestAnimationFrame(() => this.libraryView.scrollSelectedLibraryItemIntoView());
  }

  close(): void {
    if (!this.modal) return;
    this.tone3000Tab.invalidateRequests();
    if (this.previewState?.active) this.cancelPreview();

    const original = {
      id: this.originalResourceId,
      filePath: this.options?.currentPath ?? "",
      source: this.options?.currentSource,
    };
    const needLibraryRevert = this.libraryPreviewActive
      && (this.selectedResourceId !== original.id || Boolean(original.filePath || original.source));
    const needFolderRevert = this.libraryView.folders.folderPreviewActive;
    if (this.options?.nodeId && (needLibraryRevert || needFolderRevert)) {
      restoreNodeResource(this.options.nodeId, this.options.resourceType, original, this.options.resourceIndex ?? 0);
    }

    this.libraryPreviewActive = false;
    this.libraryView.close();
    this.editPopover.close();
    this.modal.style.display = "none";
    this.saveCurrentStateForResourceType();
    this.options = null;
  }

  private handleFeatureFlagsChanged(): void {
    if (!this.initialized) return;
    if (!isFeatureEnabled(Features.OnlineTones)) {
      this.tone3000Tab.invalidateRequests();
      if (this.previewState?.active) this.cancelPreview();
      this.previewLoading = null;
      if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = "";
    }
    this.syncAvailableTabs();
    this.updateSelectButtonState();
  }

  private syncAvailableTabs(): void {
    const tone3000Enabled = isFeatureEnabled(Features.OnlineTones);
    const tone3000TabButton = this.tabButtons.find((button) => button.dataset.tab === "tone3000") ?? null;
    const tone3000TabPanel = this.tabPanels.find((panel) => panel.dataset.tabPanel === "tone3000") ?? null;

    this.tabsContainer?.toggleAttribute("hidden", !tone3000Enabled);
    tone3000TabButton?.toggleAttribute("hidden", !tone3000Enabled);
    tone3000TabPanel?.toggleAttribute("hidden", !tone3000Enabled);

    if (!tone3000Enabled && this.activeTab === "tone3000") {
      this.setActiveTab("library");
      return;
    }

    this.tabButtons.forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.tab === this.activeTab && !btn.hasAttribute("hidden"));
    });
    this.tabPanels.forEach((panel) => {
      panel.classList.toggle("active", panel.dataset.tabPanel === this.activeTab && !panel.hasAttribute("hidden"));
    });
    this.tone3000BrandLink?.toggleAttribute("hidden", !tone3000Enabled || this.activeTab !== "tone3000");
  }

  private setActiveTab(tab: ResourceBrowserTab, loadInitialResults = true): void {
    const normalized: ResourceBrowserTab = tab === "tone3000" && isFeatureEnabled(Features.OnlineTones) ? "tone3000" : "library";
    this.activeTab = normalized;

    this.tabButtons.forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.tab === normalized && !btn.hasAttribute("hidden"));
    });
    this.tabPanels.forEach((panel) => {
      panel.classList.toggle("active", panel.dataset.tabPanel === normalized && !panel.hasAttribute("hidden"));
    });
    this.tone3000BrandLink?.toggleAttribute("hidden", normalized !== "tone3000");

    if (loadInitialResults && normalized === "tone3000") {
      const resourceType = this.options?.resourceType ?? "nam";
      const selected = findResourceById(uiState.resourceLibrary[resourceType] ?? [], this.selectedResourceId || this.options?.currentId || "");
      if (selected && !tone3000ToneFromResource(selected) && canLookUpOnTone3000(selected)) {
        void this.tone3000Tab.openSourceToneByContentHash(selected).then((opened) => {
          if (!opened && this.activeTab === "tone3000" && !this.tone3000Tab.tone3000Tones.length) {
            void this.tone3000Tab.runTone3000Search();
          }
        });
      } else if (!this.tone3000Tab.tone3000Tones.length) {
        void this.tone3000Tab.runTone3000Search();
      }
    }

    if (normalized === "library") {
      requestAnimationFrame(() => this.libraryView.scrollSelectedLibraryItemIntoView());
    }

    this.updateSelectButtonState();
    this.saveCurrentStateForResourceType();
  }

  private getSelectedArchitecture(): Tone3000Architecture | null {
    if (!this.tone3000Tab.tone3000Architecture || this.options?.resourceType === "ir") return null;
    const selected = this.tone3000Tab.tone3000Architecture.value;
    return selected === "1" || selected === "2" || selected === "custom" ? selected : null;
  }

  private getLibraryResourceArchitecture(resource: LibraryResource): string {
    const metadata = resource.metadata ?? {};
    return normalizeNamArchitectureBadge(metadata.architectureVersion || metadata.architecture_version || metadata.architecture || "");
  }

  private getLibraryFilterSnapshot(resourceType: ResourceType, options?: NavigationCacheOptions): LibraryFilterSnapshot {
    const slot: ResourceBrowserOptions = {
      resourceType,
      contextKey: options?.contextKey,
      onSelect: () => {},
      libraryCategoryHint: resourceType === "ir" ? options?.categoryHint : undefined,
      tone3000CategoryFilter: resourceType === "nam" ? options?.categoryHint as ResourceBrowserOptions["tone3000CategoryFilter"] : undefined,
    };
    const persisted = this.getOrCreatePersistedState(slot);
    if (!this.options || slotStateKey(this.options) !== slotStateKey(slot)) {
      return {
        query: persisted.librarySearch.trim().toLowerCase(),
        category: persisted.libraryCategory,
        architecture: persisted.libraryArchitecture,
        creator: persisted.libraryCreator,
        tags: [...persisted.libraryTagFilters],
        favoritesOnly: Boolean(persisted.libraryFavoritesOnly),
      };
    }
    const filter = this.libraryView.effectiveFilter();
    return {
      query: filter.query.trim().toLowerCase(),
      category: filter.category,
      architecture: filter.architecture,
      creator: filter.creator || "all",
      tags: [...filter.tags],
      favoritesOnly: filter.favouritesOnly,
    };
  }

  private buildLibraryNavigationCacheKey(resourceType: ResourceType, categoryHint?: string, contextKey?: string): string {
    const normalizedHint = (categoryHint ?? "").trim().toLowerCase();
    return `${normalizedHint ? `${resourceType}:${normalizedHint}` : resourceType}@${contextKey || DEFAULT_RESOURCE_CONTEXT_KEY}`;
  }

  private dispatchLibraryNavigationCacheUpdated(resourceType: ResourceType, categoryHint?: string): void {
    document.dispatchEvent(new CustomEvent("resource-browser:navigation-cache-updated", {
      detail: { resourceType, categoryHint: (categoryHint ?? "").trim().toLowerCase(), view: "library" },
    }));
  }

  private navigationStatesEqual(left: ResourceNavigationState | null | undefined, right: ResourceNavigationState | null | undefined): boolean {
    if (!left || !right) return left === right;
    if (left.resourceType !== right.resourceType || left.items.length !== right.items.length) return false;
    return left.items.every((item, index) => item.resourceId === right.items[index].resourceId && item.filePath === right.items[index].filePath);
  }

  private buildLibraryNavigationState(resourceType: ResourceType, options?: NavigationCacheOptions): ResourceNavigationState {
    const resources = uiState.resourceLibrary[resourceType] ?? [];
    const filters = this.getLibraryFilterSnapshot(resourceType, options);
    const dedupResult = deduplicateResourcesByHashAndPath(resources, {
      preferredResourceIds: this.selectedResourceId ? [this.selectedResourceId] : [],
    });
    this.libraryResourceAliases.set(resourceType, dedupResult.aliasById);

    const dedupedResources = dedupResult.deduped;
    const availableCategories = Array.from(new Set(dedupedResources.map((res) => (res.category ?? "").trim() || "Uncategorized")));
    const resolvedCategoryHint = options?.categoryHint
      ? (resolveLibraryCategoryFromHint(options.categoryHint, availableCategories) ?? options.categoryHint)
      : "";
    const effectiveCategory = resolvedCategoryHint || filters.category;

    let filtered = [...dedupedResources];
    if (effectiveCategory !== "all") {
      filtered = filtered.filter((res) => sameCategory((res.category ?? "").trim() || "Uncategorized", effectiveCategory));
    }
    if (resourceType === "nam" && filters.architecture !== "all") {
      filtered = filtered.filter((res) => this.getLibraryResourceArchitecture(res) === filters.architecture);
    }
    if (filters.creator !== "all") {
      const creatorFilter = normalizeFilterValue(filters.creator);
      filtered = filtered.filter((res) => normalizeFilterValue(getResourceCreator(res)) === creatorFilter);
    }
    if (filters.tags.length > 0) {
      filtered = filtered.filter((res) => {
        const resourceTags = getResourceTags(res).map(normalizeFilterValue);
        return filters.tags.every((tag) => resourceTags.includes(normalizeFilterValue(tag)));
      });
    }
    if (filters.favoritesOnly) {
      filtered = filtered.filter((res) => this.isResourceFavorite(res.id));
    }
    if (filters.query) {
      filtered = filtered.filter((res) => [
        res.name, res.id, res.category, res.description, getResourceCreator(res), ...getResourceTags(res),
      ].join(" ").toLowerCase().includes(filters.query));
    }

    filtered.sort((a, b) => {
      const byName = (a.name || a.id).localeCompare(b.name || b.id);
      return byName !== 0 ? byName : (a.filePath ?? "").localeCompare(b.filePath ?? "");
    });

    return {
      resourceType,
      items: this.libraryView.packGrouping.order(filtered, (id) => this.isResourceFavorite(id))
        .filter((res) => !res.fileMissing)
        .map((res) => ({ resourceId: res.id })),
    };
  }

  public preloadLibraryNavigationCache(resourceType: ResourceType, options?: NavigationCacheOptions): void {
    const categoryHint = options?.categoryHint;
    const cacheKey = this.buildLibraryNavigationCacheKey(resourceType, categoryHint, options?.contextKey);
    if (this.pendingLibraryNavigationRefreshes.has(cacheKey)) return;

    const handle = window.setTimeout(() => {
      this.pendingLibraryNavigationRefreshes.delete(cacheKey);
      const state = this.buildLibraryNavigationState(resourceType, options);
      const previous = this.libraryNavigationStates.get(cacheKey) ?? null;
      this.libraryNavigationStates.set(cacheKey, state);
      if (!this.navigationStatesEqual(previous, state)) {
        this.dispatchLibraryNavigationCacheUpdated(resourceType, categoryHint);
      }
    }, 0);
    this.pendingLibraryNavigationRefreshes.set(cacheKey, handle);
  }

  private isResourceFavorite(resourceId: string): boolean {
    const raw = uiState.appSettings?.[RESOURCE_FAVORITES_SETTING];
    return Array.isArray(raw) && raw.includes(resourceId);
  }

  private setResourceFavorite(resourceId: string, isFavorite: boolean): void {
    if (this.isResourceFavorite(resourceId) === isFavorite) return;
    const raw = uiState.appSettings?.[RESOURCE_FAVORITES_SETTING];
    const favorites = Array.isArray(raw) ? raw.filter((val): val is string => typeof val === "string") : [];
    recordAppSetting(RESOURCE_FAVORITES_SETTING, isFavorite ? [...favorites, resourceId] : favorites.filter((id) => id !== resourceId));
    sendResourceFavorite(resourceId, isFavorite);
  }

  private previewLibraryResource(resourceId: string): void {
    if (!this.options?.nodeId) return;
    this.libraryPreviewActive = true;
    this.libraryView.folders.folderPreviewActive = false;
    this.libraryView.folders.folderPreviewPath = null;
    postMessage({
      type: "updateNodeResource",
      nodeId: this.options.nodeId,
      resourceType: this.options.resourceType,
      resourceId,
      filePath: "",
      resourceIndex: this.options.resourceIndex ?? 0,
    });
    const resource = findResourceById(uiState.resourceLibrary[this.options.resourceType] ?? [], resourceId);
    showNotification(tr("common.previewing"), tr("library.pressToKeepIt", { name: resource?.name || resourceId, action: useResourceLabel(this.options.resourceType) }));
  }

  public openEditResource(resourceId: string, resourceType: ResourceType): void {
    this.editPopover.open(resourceId, resourceType);
  }

  public openEditResourceValues(options: EditPopoverOptions): void {
    this.editPopover.openForValues(options);
  }

  private async startPreview(toneId: string, modelId: string, modelUrl: string): Promise<void> {
    if (!this.options) return;
    const options = this.options;
    const sequence = ++this.previewSequence;
    const isStale = (): boolean => this.options !== options || sequence !== this.previewSequence;

    if (!isTone3000AuthReady()) {
      showNotification(tr("common.previewFailed"), tr("library.noTone3000Session"));
      return;
    }

    this.previewLoading = { toneId, modelId };
    this.tone3000Tab.renderTone3000List();
    if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = tr("library.downloadingForPreview");

    try {
      const response = await tone3000AuthenticatedFetch(modelUrl);
      if (!response.ok) throw new Error(tr("common.downloadFailed2", { status: response.status }));
      const buffer = await response.arrayBuffer();
      if (isStale()) return;
      const contentType = response.headers.get("content-type") ?? "";
      const isZip = contentType.includes("zip") || modelUrl.toLowerCase().endsWith(".zip");
      const tempResourceId = `preview:tone3000:${toneId}:${modelId}`;
      const resourceType = options.resourceType;
      const tone = this.tone3000Tab.tone3000Tones.find((t) => String(t.id) === toneId);
      const model = this.tone3000Tab.toneModelsCache.get(toneId)?.find((entry) => String(entry.id) === modelId);
      const category = resourceType === "ir" ? slotImportCategory(options, "") : undefined;
      const payload = await tone3000PreviewPayload(tone, modelId, model, buffer, isZip, resourceType, category);
      if (isStale()) return;
      postMessage({ type: "previewRemoteResource", resourceType, tempResourceId, nodeId: options.nodeId, resourceIndex: options.resourceIndex, ...payload });
      this.previewState = { active: true, toneId, modelId, tempFilePath: "", tempResourceId };
      this.tone3000Tab.renderTone3000List();
      if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = tr("library.previewActivePlayingDownloadedModel");
      showNotification(tr("library.previewStarted"), tr("library.playingTone3000Model"));
    } catch (error) {
      if (isStale()) return;
      showNotification(tr("common.previewFailed"), error instanceof Error ? error.message : String(error));
      if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = "";
    } finally {
      if (this.previewLoading?.toneId === toneId && this.previewLoading?.modelId === modelId) {
        this.previewLoading = null;
        this.tone3000Tab.renderTone3000List();
      }
    }
  }

  private cancelPreview(restoreOriginal = true): void {
    if (!this.previewState?.active || !this.options) return;
    postMessage({
      type: "cancelPreviewResource",
      nodeId: this.options.nodeId,
      resourceIndex: this.options.resourceIndex,
      restoreOriginal,
    });
    this.previewState = null;
    this.previewLoading = null;
    this.tone3000Tab.renderTone3000List();
    if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = "";
  }

  private async selectAndImportModel(toneId: string, modelId: string, modelUrl: string, modelName: string): Promise<void> {
    if (!this.options || this.tone3000SelectInFlight) return;
    const options = this.options;
    const isStale = (): boolean => this.options !== options;

    const importedId = this.tone3000Tab.navigation.findImportedTone3000ResourceId(options.resourceType, modelId);
    if (importedId) {
      this.tone3000Tab.navigation.captureTone3000NavigationState();
      this.selectedResourceId = importedId;
      this.confirmSelection();
      return;
    }

    if (!isTone3000AuthReady()) {
      showNotification(tr("common.importFailed"), tr("library.noTone3000Session"));
      return;
    }

    const tone = this.tone3000Tab.tone3000Tones.find((t) => String(t.id) === toneId);
    if (!tone) {
      showNotification(tr("common.importFailed"), tr("tone3000.toneNotFound"));
      return;
    }

    const modelArchitecture = this.tone3000Tab.toneModelsCache.get(toneId)?.find((m) => String(m.id) === modelId)?.architecture_version;
    if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = tr("common.importing");

    this.tone3000SelectInFlight = true;
    try {
      const response = await tone3000AuthenticatedFetch(modelUrl);
      if (!response.ok) throw new Error(tr("common.downloadFailed2", { status: response.status }));
      const buffer = await response.arrayBuffer();
      if (isStale()) return;
      const contentType = response.headers.get("content-type") ?? "";
      const isZip = contentType.includes("zip") || modelUrl.toLowerCase().endsWith(".zip");
      const resourceType = options.resourceType;
      const resourceId = await this.tone3000Tab.navigation.importTone3000Resource(
        tone, modelId, modelName, modelArchitecture ?? "", buffer, isZip, resourceType,
        resourceType === "ir" ? slotImportCategory(options, "") : undefined,
      );
      if (isStale()) return;
      if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = "";
      showNotification(tr("common.imported2"), modelName);
      this.tone3000Tab.navigation.captureTone3000NavigationState();
      this.selectedResourceId = resourceId;
      this.confirmSelection();
    } catch (error) {
      if (isStale()) return;
      showNotification(tr("common.importFailed"), error instanceof Error ? error.message : String(error));
      if (this.tone3000Tab.tone3000Status) this.tone3000Tab.tone3000Status.textContent = "";
    } finally {
      this.tone3000SelectInFlight = false;
    }
  }

  private updateSelectButtonState(): void {
    if (this.footerHint) this.footerHint.hidden = this.activeTab === "tone3000";
    if (!this.selectBtn) return;
    const inLibraryTab = this.activeTab === "library";
    const hasSelection = inLibraryTab && (this.libraryView.isFolderMode()
      ? Boolean(this.libraryView.folders.selectedFolderPath)
      : Boolean(this.selectedResourceId || (this.libraryView.isAllMode() && this.libraryView.folders.selectedFolderPath)));
    this.selectBtn.disabled = !hasSelection;
    this.selectBtn.textContent = useResourceLabel(this.options?.resourceType);
  }

  private getOrBuildLibraryNavigationState(resourceType: ResourceType, options?: NavigationCacheOptions): ResourceNavigationState | null {
    const cacheKey = this.buildLibraryNavigationCacheKey(resourceType, options?.categoryHint, options?.contextKey);
    let state = this.libraryNavigationStates.get(cacheKey) ?? null;
    if (!state) {
      state = this.buildLibraryNavigationState(resourceType, options);
      this.libraryNavigationStates.set(cacheKey, state);
    }
    if (state.items.length) return state;
    if (!options?.categoryHint) return null;
    const unfilteredKey = this.buildLibraryNavigationCacheKey(resourceType, undefined, options.contextKey);
    let unfiltered = this.libraryNavigationStates.get(unfilteredKey) ?? null;
    if (!unfiltered) {
      unfiltered = this.buildLibraryNavigationState(resourceType, { contextKey: options.contextKey });
      this.libraryNavigationStates.set(unfilteredKey, unfiltered);
    }
    return unfiltered.items.length ? unfiltered : null;
  }

  public getAdjacentResourceSelection(
    resourceType: ResourceType,
    currentResourceId: string,
    currentFilePath: string,
    offset: number,
    options?: NavigationCacheOptions,
  ): ResourceNavigationResult | null {
    const contextKey = options?.contextKey || DEFAULT_RESOURCE_CONTEXT_KEY;
    const folderState = this.libraryView.folders.folderNavigationStates.get(contextKey) ?? null;
    const usingFolderState = this.lastNavigationViewByContext.get(contextKey) === "folder"
      && folderState?.resourceType === resourceType
      && folderState.items.length > 0;

    const state = usingFolderState ? folderState : this.getOrBuildLibraryNavigationState(resourceType, options);
    if (!state || state.resourceType !== resourceType || !state.items.length) return null;

    const toResult = (item: ResourceNavigationResult): ResourceNavigationResult => (usingFolderState
      ? { filePath: item.filePath, resourceId: item.resourceId }
      : { resourceId: item.resourceId, filePath: item.filePath });

    const currentKeys = usingFolderState
      ? [currentFilePath, currentResourceId]
      : [resolveResourceIdAlias(currentResourceId, this.libraryResourceAliases.get(resourceType) ?? new Map()), currentResourceId, currentFilePath];
    const currentIndex = state.items.findIndex((item) => currentKeys.some((key) => key && (item.filePath === key || item.resourceId === key)));

    if (currentIndex < 0) return toResult(offset >= 0 ? state.items[0] : state.items[state.items.length - 1]);
    if (state.items.length < 2) return null;

    const count = state.items.length;
    const nextIndex = (((currentIndex + offset) % count) + count) % count;
    return nextIndex === currentIndex ? null : toResult(state.items[nextIndex]);
  }

  private adjacentForCurrentMode(offset: number): ResourceNavigationResult | null {
    if (!this.options) return null;
    const navOptions: NavigationCacheOptions = {
      categoryHint: slotLibraryCategoryHint(this.options),
      contextKey: this.libraryView.folders.folderContextKey,
    };
    return this.getAdjacentResourceSelection(
      this.options.resourceType,
      this.selectedResourceId,
      this.libraryView.folders.selectedFolderPath,
      offset,
      navOptions,
    );
  }

  private navigateSelection(offset: number): void {
    const next = this.adjacentForCurrentMode(offset);
    if (!next) return;
    if (next.filePath && (this.libraryView.isFolderMode() || !next.resourceId)) {
      this.selectedResourceId = ""; this.libraryView.selectFolderPathAndPreview(next.filePath); return;
    }
    if (!next.resourceId) return;
    this.libraryView.folders.selectedFolderPath = "";
    this.selectedResourceId = next.resourceId;
    this.libraryView.draw(false);
    this.updateSelectButtonState();
    this.previewLibraryResource(next.resourceId);
  }

  private confirmSelection(): void {
    if (!this.options) return;
    const path = this.libraryView.folders.selectedFolderPath;
    if (this.activeTab === "library" && path && (this.libraryView.isFolderMode() || this.libraryView.isAllMode())) {
      this.libraryView.folders.confirmFolderSelection(path); return;
    }
    if (!this.selectedResourceId) return;
    if (this.previewState?.active) this.cancelPreview(false);
    this.libraryPreviewActive = false;
    this.originalResourceId = this.selectedResourceId;
    const resource = findResourceById(uiState.resourceLibrary[this.options.resourceType] ?? [], this.selectedResourceId);
    this.options.onSelect(this.selectedResourceId);
    showNotification(tr("library.selected"), resource?.name || this.selectedResourceId);
    this.close();
  }
}

export const resourceBrowserModal = new ResourceBrowserModal();
