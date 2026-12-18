/**
 * The resource browser's Tone3000 tab: searching the remote catalog, auditioning
 * a model before committing to it, and importing the one that is chosen.
 *
 * It also owns the navigation state a Tone3000 selection leaves behind, so the
 * node's prev/next controls keep walking that result set after the modal has
 * closed — including fetching and importing models that were never downloaded.
 *
 * It reaches back into the modal only through `Tone3000TabHost`.
 */

import { ensureTone3000Session, isTone3000AuthReady, isTone3000ByokEnabled, isTone3000SignedIn, startTone3000SignIn, subscribeTone3000OAuthStatus, tone3000AuthenticatedFetch } from "../tone3000.js";
import { buildTone3000FavoritesUrl, buildTone3000SearchUrl, extractTone3000Tones, parseTone3000Pagination } from "../tone3000Api.js";
import type { Tone3000Architecture, Tone3000Model, Tone3000SimilarModel, Tone3000Tone } from "../tone3000ApiTypes.js";
import { Tone3000AudioSearchPanel } from "../tone3000AudioSearchPanel.js";
import {
  ensureTone3000FavoritesLoaded,
  recordTone3000FavoritePage,
  subscribeTone3000Favorites,
} from "../tone3000Favorites.js";
import {
  describeTone3000ResultsAge,
  getCachedTone3000Results,
  loadLastResourceBrowserTone3000Results,
  rememberLastResourceBrowserTone3000Results,
  storeTone3000Results,
} from "../tone3000BrowserCache.js";
import type { Tone3000CachedResults, Tone3000ResultsRequest } from "../tone3000BrowserCache.js";
import { applyTone3000Match, canLookUpOnTone3000, findTone3000ByContentHash } from "../tone3000ContentHash.js";
import { backfillTone3000ResourceImages, fetchTone3000Models } from "../tone3000Shared.js";
import type { LibraryResource } from "../types.js";
import { escapeHtml } from "../utils.js";
import { Tone3000BulkImporter } from "./tone3000BulkImport.js";
import { applyTone3000ModeUi, buildTone3000TabSearchParams, renderTone3000ToneList, tone3000TabGear } from "./tone3000ToneList.js";
import type { Tone3000ToneListView } from "./tone3000ToneList.js";
import { handleTone3000ListClick, handleTone3000ListDoubleClick } from "./tone3000ListClicks.js";
import type { Tone3000ListClickContext, Tone3000ModelClick } from "./tone3000ListClicks.js";
import { loadTone3000SourceTone } from "./tone3000SourceTone.js";
import { Tone3000Navigator } from "./tone3000Navigation.js";
import type { PersistedResourceBrowserState, PreviewLoadingState, PreviewState, ResourceBrowserOptions, ResourceType } from "./types.js";
import { tr, trHtml } from "../i18n.js";

/**
 * What the Tone3000 tab needs from the modal around it.
 *
 * As with the Folder tab, the modal builds this as an object of closures, so
 * nothing in `ResourceBrowserModal` has to become public for the tab to move.
 */
export interface Tone3000TabHost {
  /** What the modal was opened for: the node, the resource type, the callback. */
  getOptions(): ResourceBrowserOptions | null;
  /** The architecture filter, which the Library tab shares. */
  getSelectedArchitecture(): Tone3000Architecture | null;
  /** The effect-role key that navigation state is filed under. */
  getContextKey(): string;
  rememberNavigationView(contextKey: string, view: "library" | "folder" | "tone3000"): void;
  getNavigationView(contextKey: string): "library" | "folder" | "tone3000" | undefined;
  /** The preview currently playing through the node, if any. */
  getPreviewState(): PreviewState | null;
  /** The model whose download is still in flight, if any. */
  getPreviewLoading(): PreviewLoadingState | null;
  startPreview(toneId: string, modelId: string, modelUrl: string): Promise<void>;
  cancelPreview(restoreOriginal?: boolean): void;
  selectAndImportModel(toneId: string, modelId: string, modelUrl: string, modelName: string): Promise<void>;
  /** Close the picker, reverting any preview; Create Blend leaves it for the blend editor. */
  closeModal(): void;
  /** The "sign in to see favourites" placeholder, shared with the Library tab. */
  renderFavoritesPrompt(): string;
  /** Persist the per-resource-type state after a filter change. */
  saveState(): void;
}

export class Tone3000Tab {
  /**
   * Where a Tone3000 selection leaves the node pointing, so its prev/next
   * controls keep walking this result set once the modal has closed.
   */
  readonly navigation = new Tone3000Navigator({
    getOptions: () => this.host.getOptions(),
    getSelectedArchitecture: () => this.host.getSelectedArchitecture(),
    getContextKey: () => this.host.getContextKey(),
    rememberNavigationView: (contextKey, view) => this.host.rememberNavigationView(contextKey, view),
    getNavigationView: (contextKey) => this.host.getNavigationView(contextKey),
    getTones: () => this.tone3000Tones,
    getModelsCache: () => this.toneModelsCache,
  });

  /** A tone's Import All and Create Blend, and which of its models are in the library. */
  private readonly bulkImport = new Tone3000BulkImporter({
    navigation: this.navigation,
    getOptions: () => this.host.getOptions(),
    closeModal: () => this.host.closeModal(),
    render: () => this.renderTone3000List(),
  });

  constructor(private readonly host: Tone3000TabHost) {}
  /**
   * Look up this tab's DOM and bind it. Called once from the modal's own
   * initialize(), so every tab is wired at the same point.
   */
  initialize(): void {
    this.tone3000ModeSearchTab = document.getElementById("resource-browser-tone3000-mode-search-tab") as HTMLButtonElement | null;
    this.tone3000ModeAudioTab = document.getElementById("resource-browser-tone3000-mode-audio-tab") as HTMLButtonElement | null;
    this.tone3000ModeFavoritesTab = document.getElementById("resource-browser-tone3000-mode-favorites-tab") as HTMLButtonElement | null;
    this.tone3000AudioPanelEl = document.getElementById("resource-browser-tone3000-audio-panel");
    this.tone3000SearchControls = document.getElementById("resource-browser-tone3000-search-controls");
    this.tone3000Search = document.getElementById("resource-browser-tone3000-search") as HTMLInputElement | null;
    this.tone3000SearchBtn = document.getElementById("resource-browser-tone3000-search-btn") as HTMLButtonElement | null;
    this.tone3000Category = document.getElementById("resource-browser-tone3000-category") as HTMLSelectElement | null;
    this.tone3000Sort = document.getElementById("resource-browser-tone3000-sort") as HTMLSelectElement | null;
    this.tone3000Architecture = document.getElementById("resource-browser-tone3000-architecture") as HTMLSelectElement | null;
    this.tone3000List = document.getElementById("resource-browser-tone3000-list");
    this.tone3000Pagination = document.getElementById("resource-browser-tone3000-pagination");
    this.tone3000PaginationNav = document.getElementById("resource-browser-tone3000-pagination-nav");
    this.tone3000ResultsAge = document.getElementById("resource-browser-tone3000-results-age");
    this.tone3000RefreshBtn = document.getElementById("resource-browser-tone3000-refresh") as HTMLButtonElement | null;
    this.tone3000PrevBtn = document.getElementById("resource-browser-tone3000-prev") as HTMLButtonElement | null;
    this.tone3000NextBtn = document.getElementById("resource-browser-tone3000-next") as HTMLButtonElement | null;
    this.tone3000PageLabel = document.getElementById("resource-browser-tone3000-page-label");
    this.tone3000Status = document.getElementById("resource-browser-tone3000-status");

    this.tone3000Search?.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        void this.runTone3000Search();
      }
    });
    this.tone3000SearchBtn?.addEventListener("click", () => void this.runTone3000Search());
    this.tone3000ModeSearchTab?.addEventListener("click", () => {
      if (this.tone3000FavoritesOnly || this.tone3000AudioMode) {
        this.tone3000FavoritesOnly = false;
        this.tone3000AudioMode = false;
        this.audioSearchPanel?.stopPlayback();
        this.syncTone3000ModeUi();
        this.host.saveState();
        void this.runTone3000Search(1);
      }
    });
    this.tone3000ModeAudioTab?.addEventListener("click", () => {
      if (!this.tone3000AudioMode) {
        this.enterAudioMode();
      }
    });
    this.tone3000ModeFavoritesTab?.addEventListener("click", () => {
      if (!this.tone3000FavoritesOnly || this.tone3000AudioMode) {
        this.tone3000FavoritesOnly = true;
        this.tone3000AudioMode = false;
        this.audioSearchPanel?.stopPlayback();
        this.syncTone3000ModeUi();
        this.host.saveState();
        void this.runTone3000Search(1);
      }
    });
    if (this.tone3000AudioPanelEl) {
      this.audioSearchPanel = new Tone3000AudioSearchPanel(
        this.tone3000AudioPanelEl,
        {
          onLoading: (message) => {
            if (this.tone3000AudioMode && this.tone3000List) {
              this.tone3000List.innerHTML = `<div class="resource-browser-empty">${escapeHtml(message)}</div>`;
            }
          },
          onResults: (results) => {
            this.applySimilarResults(results);
          },
          onError: (message) => {
            if (this.tone3000AudioMode && this.tone3000List) {
              this.tone3000List.innerHTML = `<div class="resource-browser-empty">${escapeHtml(message)}</div>`;
            }
          },
          onCleared: () => {
            this.similarResults = [];
            this.similarMatchesByToneId.clear();
            if (this.tone3000AudioMode) {
              this.tone3000Tones = [];
              this.renderTone3000List();
            }
          },
        },
        { idPrefix: "rb-t3k-audio", defaultGear: "all" },
      );
    }
    this.tone3000Category?.addEventListener("change", () => void this.runTone3000Search());
    this.tone3000Sort?.addEventListener("change", () => void this.runTone3000Search());
    this.tone3000Architecture?.addEventListener("change", () => {
      this.expandedToneId = null;
      this.toneModelsCache.clear();
      this.fullPackLoadedToneIds.clear();
      this.toneModelErrors.clear();
      ++this.toneModelsGeneration;
      this.host.saveState();
      void this.runTone3000Search();
    });

    this.tone3000RefreshBtn?.addEventListener("click", () => {
      this.expandedToneId = null;
      this.toneModelsCache.clear();
      this.fullPackLoadedToneIds.clear();
      this.toneModelErrors.clear();
      ++this.toneModelsGeneration;
      void this.runTone3000Search(this.tone3000Page, { refresh: true });
    });
    this.tone3000PrevBtn?.addEventListener("click", () => {
      if (this.tone3000Page > 1) {
        void this.runTone3000Search(this.tone3000Page - 1);
      }
    });
    this.tone3000NextBtn?.addEventListener("click", () => {
      if (this.tone3000Page < this.tone3000TotalPages) {
        void this.runTone3000Search(this.tone3000Page + 1);
      }
    });

    this.tone3000List?.addEventListener("click", (event) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("[data-tone3000-oauth-signin]")) {
        startTone3000SignIn();
        return;
      }
      void handleTone3000ListClick(event, this.clickContext());
    });
    this.tone3000List?.addEventListener("dblclick", (event) => void handleTone3000ListDoubleClick(event, this.clickContext()));

    subscribeTone3000OAuthStatus((payload) => {
      this.syncTone3000ModeUi();
      if (payload.status === "connected" && this.host.getOptions()) {
        void ensureTone3000FavoritesLoaded();
      }
      if (this.tone3000FavoritesOnly && this.host.getOptions() && (payload.status === "connected" || payload.status === "disconnected" || payload.status === "expired")) {
        void this.runTone3000Search(1, { refresh: true });
      } else if (this.tone3000Tones.length && (payload.status === "connected" || payload.status === "disconnected" || payload.status === "expired")) {
        this.renderTone3000List();
      }
    });

    subscribeTone3000Favorites(() => {
      if (this.tone3000Tones.length) {
        this.renderTone3000List();
      }
    });
  }

  /** The model row the last click landed on, for a double click whose second click lands on a repainted list. */
  private lastClickedModelSelect: Tone3000ModelClick | null = null;

  // Tone3000 tab elements
  private tone3000ModeSearchTab: HTMLButtonElement | null = null;
  private tone3000ModeAudioTab: HTMLButtonElement | null = null;
  private tone3000ModeFavoritesTab: HTMLButtonElement | null = null;
  private tone3000AudioPanelEl: HTMLElement | null = null;
  private audioSearchPanel: Tone3000AudioSearchPanel | null = null;
  private tone3000SearchControls: HTMLElement | null = null;
  private tone3000Search: HTMLInputElement | null = null;
  private tone3000SearchBtn: HTMLButtonElement | null = null;
  tone3000Category: HTMLSelectElement | null = null;
  private tone3000Sort: HTMLSelectElement | null = null;
  tone3000Architecture: HTMLSelectElement | null = null;
  tone3000List: HTMLElement | null = null;
  private tone3000Pagination: HTMLElement | null = null;
  private tone3000PaginationNav: HTMLElement | null = null;
  private tone3000ResultsAge: HTMLElement | null = null;
  private tone3000RefreshBtn: HTMLButtonElement | null = null;
  private tone3000PrevBtn: HTMLButtonElement | null = null;
  private tone3000NextBtn: HTMLButtonElement | null = null;
  tone3000PageLabel: HTMLElement | null = null;
  tone3000Status: HTMLElement | null = null;

  // Tone3000 state
  private tone3000Query = "";
  tone3000Tones: Tone3000Tone[] = [];
  tone3000Page = 1;
  tone3000TotalPages = 1;
  tone3000FavoritesOnly = false;
  tone3000AudioMode = false;
  private similarResults: Tone3000SimilarModel[] = [];
  private similarMatchesByToneId: Map<string, Tone3000SimilarModel> = new Map();
  private fullPackLoadedToneIds: Set<string> = new Set();
  private tone3000FetchedAt: number | null = null;
  private expandedToneId: string | null = null;
  private expandedToneSection: "models" | "details" = "models";

  toneModelsCache: Map<string, Tone3000Model[]> = new Map();
  /** A tone whose models failed to load, with why: shown, and retried on the next expand, never
   *  cached (the cache is persisted, so a passing network error read "No models" for good). */
  private toneModelErrors: Map<string, string> = new Map();
  /** Bumped when the cache is cleared for an architecture change, so a fetch for the old one is dropped. */
  private toneModelsGeneration = 0;
  /** Content hashes already checked on Tone3000 this session, so switching tabs never re-queries misses. */
  private lookedUpContentHashes: Set<string> = new Set();

  /** The Tone3000 half of the per-resource-type state the modal remembers. */
  captureTone3000State(persisted: PersistedResourceBrowserState, resourceType: ResourceType): void {
    persisted.tone3000Search = this.tone3000Search?.value ?? "";
    persisted.tone3000Category = this.tone3000Category?.value ?? (resourceType === "ir" ? "cab" : "amp");
    persisted.tone3000Sort = this.tone3000Sort?.value ?? "popular";
    persisted.tone3000Architecture = this.tone3000Architecture?.value ?? (resourceType === "ir" ? "all" : "2");
    persisted.tone3000FavoritesOnly = this.tone3000FavoritesOnly;
    persisted.tone3000Page = this.tone3000Page;
    persisted.tone3000TotalPages = this.tone3000TotalPages;
    persisted.tone3000Tones = [...this.tone3000Tones];
    persisted.expandedToneId = this.expandedToneId;
    persisted.toneModelsCache = Array.from(this.toneModelsCache.entries());
  }

  /** The Tone3000 controls: search box, filters, and the favourites toggle. */
  restoreTone3000Controls(persisted: PersistedResourceBrowserState, resourceType: ResourceType): void {
    if (this.tone3000Search) {
      this.tone3000Search.value = persisted.tone3000Search;
      this.tone3000Search.placeholder = resourceType === "ir"
        ? tr("common.searchIrs")
        : tr("tone3000.searchAmpsAndPedals");
    }

    if (this.tone3000Category) {
      this.tone3000Category.value = persisted.tone3000Category;
    }

    if (this.tone3000Sort) {
      this.tone3000Sort.value = persisted.tone3000Sort;
    }

    if (this.tone3000Architecture) {
      this.tone3000Architecture.value = persisted.tone3000Architecture;
    }

    this.tone3000FavoritesOnly = Boolean(persisted.tone3000FavoritesOnly);
    if (resourceType === "ir" && this.tone3000AudioMode) {
      this.tone3000AudioMode = false;
    }
    if (resourceType === "nam") {
      this.audioSearchPanel?.setDefaultGear(this.tone3000Category?.value ?? "all");
    }
    this.syncTone3000ModeUi();
  }

  /** The result set itself, so reopening the modal shows the same page again. */
  restoreTone3000Results(persisted: PersistedResourceBrowserState): void {
    this.tone3000Query = persisted.tone3000Search;
    this.tone3000Page = persisted.tone3000Page;
    this.tone3000TotalPages = persisted.tone3000TotalPages;
    this.tone3000Tones = [...persisted.tone3000Tones];
    this.expandedToneId = persisted.expandedToneId;
    this.toneModelsCache = new Map(persisted.toneModelsCache);
  }

  private canUseTone3000FavoritesMode(): boolean {
    return isTone3000ByokEnabled();
  }

  private syncTone3000ModeUi(): void {
    const isIr = this.host.getOptions()?.resourceType === "ir";
    if (isIr && this.tone3000AudioMode) {
      this.tone3000AudioMode = false;
    }
    const audioActive = !isIr && this.tone3000AudioMode;
    applyTone3000ModeUi({
      audioTab: this.tone3000ModeAudioTab,
      favoritesTab: this.tone3000ModeFavoritesTab,
      searchTab: this.tone3000ModeSearchTab,
      searchControls: this.tone3000SearchControls,
      audioPanel: this.tone3000AudioPanelEl,
      pagination: this.tone3000Pagination,
    }, { isIr, audioActive, favActive: !audioActive && this.tone3000FavoritesOnly, favoritesEnabled: this.canUseTone3000FavoritesMode() });
  }

  private enterAudioMode(): void {
    this.invalidateRequests();
    this.tone3000AudioMode = true;
    this.tone3000FavoritesOnly = false;
    this.expandedToneId = null;
    this.syncTone3000ModeUi();
    this.tone3000Tones = this.similarResults.map((entry) => entry.tone);
    this.renderTone3000List();
    this.audioSearchPanel?.redraw();
  }

  private applySimilarResults(results: Tone3000SimilarModel[]): void {
    this.similarResults = results;
    this.similarMatchesByToneId.clear();
    for (const entry of results) {
      const toneId = String(entry.tone.id);
      this.similarMatchesByToneId.set(toneId, entry);
      if (!this.fullPackLoadedToneIds.has(toneId)) {
        this.toneModelsCache.set(toneId, [entry.model]);
      }
    }
    if (this.tone3000AudioMode) {
      this.expandedToneId = null;
      this.tone3000Tones = results.map((entry) => entry.tone);
      this.renderTone3000List();
    }
  }

  /** Bumped by every search, so a reply that is not the latest search's is dropped. */
  private tone3000SearchSequence = 0;

  invalidateRequests(): void {
    ++this.tone3000SearchSequence;
    ++this.toneModelsGeneration;
    this.audioSearchPanel?.stopPlayback();
    if (this.expandedToneId && !this.toneModelsCache.has(this.expandedToneId)) {
      this.expandedToneId = null;
    }
  }

  /**
   * Shows the one tone a model came from, with its models. Resolves to why it could not be
   * shown (no session, the model list refused or failed, no models left), so the picker can
   * fall back to the model in the Library; null once shown, or once the picker has moved on.
   */
  async openSourceTone(
    tone: Tone3000Tone,
    architectureVersion?: string,
    sourceResource?: LibraryResource,
  ): Promise<string | null> {
    const options = this.host.getOptions();
    if (!this.tone3000List || !options) {
      return null;
    }

    this.invalidateRequests();
    const sequence = this.tone3000SearchSequence;
    const isStale = (): boolean => sequence !== this.tone3000SearchSequence || this.host.getOptions() !== options;
    const architecture = options.resourceType === "nam"
      && (architectureVersion === "1" || architectureVersion === "2" || architectureVersion === "custom")
      ? architectureVersion : undefined;
    if (this.tone3000Architecture) {
      this.tone3000Architecture.value = architecture ?? "all";
    }
    if (this.tone3000Search) {
      this.tone3000Search.value = "";
    }
    this.tone3000Query = "";
    this.tone3000FavoritesOnly = false;
    this.tone3000AudioMode = false;
    this.syncTone3000ModeUi();
    if (isTone3000SignedIn()) {
      void ensureTone3000FavoritesLoaded();
    }
    this.tone3000Tones = [];
    this.toneModelsCache.clear();
    this.toneModelErrors.clear();
    this.expandedToneId = null;
    this.expandedToneSection = "models";
    this.tone3000Page = 1;
    this.tone3000TotalPages = 1;
    this.tone3000FetchedAt = null;
    this.tone3000List.innerHTML = `<div class="resource-browser-empty">${trHtml("tone3000.loadingSourcePack")}</div>`;
    if (this.tone3000Status) {
      this.tone3000Status.textContent = "";
    }
    this.updateTone3000Pagination(true);

    return loadTone3000SourceTone({
      resourceType: options.resourceType,
      isStale,
      showTone: async (shown) => {
        this.tone3000Tones = [shown];
        await this.toggleToneExpanded(String(shown.id));
      },
      modelError: (toneId) => this.toneModelErrors.get(toneId),
      models: (toneId) => this.toneModelsCache.get(toneId),
      showAllModels: (toneId, models) => {
        if (this.tone3000Architecture) {
          this.tone3000Architecture.value = "all";
        }
        this.toneModelsCache.set(toneId, models);
        this.renderTone3000List();
      },
      reopen: (match, version) => this.openSourceTone(match, version),
      finish: () => {
        this.updateTone3000PaginationFromData({ page: 1, total: 1, total_pages: 1 }, 1);
        this.host.saveState();
      },
      fail: (message) => {
        if (this.tone3000List) {
          this.tone3000List.innerHTML = `<div class="resource-browser-empty">${trHtml("tone3000.couldNotOpenSourcePack", { message: escapeHtml(message) })}</div>`;
        }
        this.updateTone3000PaginationFromData({ page: 1, total: 1, total_pages: 1 }, 1);
      },
    }, tone, architecture, architectureVersion, sourceResource);
  }

  /**
   * Looks up a selected library resource on Tone3000 by its content hash so its tone collection
   * and sibling models can be shown when switching to the Tone 3000 tab. Returns true if the
   * collection was opened, false if no match was found (or this hash was already checked).
   */
  async openSourceToneByContentHash(resource: LibraryResource | undefined): Promise<boolean> {
    const options = this.host.getOptions();
    const hash = resource?.metadata?.contentHash?.trim() ?? "";
    if (!this.tone3000List || !options || !resource || !hash || !canLookUpOnTone3000(resource) || this.lookedUpContentHashes.has(hash)) {
      return false;
    }

    this.lookedUpContentHashes.add(hash);
    this.invalidateRequests();
    const sequence = this.tone3000SearchSequence;
    const isStale = (): boolean => sequence !== this.tone3000SearchSequence || this.host.getOptions() !== options;

    this.tone3000List.innerHTML = `<div class="resource-browser-empty">${trHtml("library.lookingUpModelOnTone3000")}</div>`;
    this.updateTone3000Pagination(true);

    try {
      await ensureTone3000Session();
      if (isStale() || !isTone3000AuthReady()) {
        return false;
      }
      const match = await findTone3000ByContentHash(resource);
      if (isStale() || !match) {
        return false;
      }
      applyTone3000Match(options.resourceType, resource, match);
      const reason = await this.openSourceTone(match.tone, resource.metadata?.architectureVersion);
      return reason === null;
    } catch {
      return false;
    }
  }

  async runTone3000Search(page = 1, options: { refresh?: boolean } = {}): Promise<void> {
    const browserOptions = this.host.getOptions();
    if (!this.tone3000List || !browserOptions) {
      return;
    }
    if (this.tone3000AudioMode && browserOptions.resourceType === "nam") {
      this.syncTone3000ModeUi();
      this.tone3000Tones = this.similarResults.map((entry) => entry.tone);
      this.renderTone3000List();
      this.audioSearchPanel?.redraw();
      return;
    }

    // The picker is one modal shared by every slot: a model search still in flight when it is
    // opened for an IR slot (or the category, sort or page changes) could land last and fill it.
    this.invalidateRequests();
    const sequence = this.tone3000SearchSequence;
    const isStale = (): boolean => sequence !== this.tone3000SearchSequence;

    this.syncTone3000ModeUi();
    
    const useFavoritesMode = this.canUseTone3000FavoritesMode() && this.tone3000FavoritesOnly;
    if (!useFavoritesMode && isTone3000SignedIn()) {
      void ensureTone3000FavoritesLoaded();
    }
    if (this.tone3000FavoritesOnly && !this.canUseTone3000FavoritesMode()) {
      this.tone3000FetchedAt = null;
      this.tone3000List.innerHTML = this.host.renderFavoritesPrompt();
      this.updateTone3000Pagination(false);
      return;
    }

    const resourceType: "nam" | "ir" = browserOptions.resourceType === "ir" ? "ir" : "nam";
    const isIr = resourceType === "ir";
    this.tone3000Query = this.tone3000Search?.value.trim() ?? "";
    this.tone3000Page = page;

    const categoryValue = this.tone3000Category?.value
      ?? (isIr ? "cab" : (browserOptions.tone3000CategoryFilter ?? "amp"));
    const gear = tone3000TabGear(isIr, categoryValue);

    const sortValue = this.tone3000Sort?.value ?? "popular";
    const architecture = this.host.getSelectedArchitecture();

    const cacheRequest: Tone3000ResultsRequest = {
      scope: "resource-browser",
      resourceType,
      mode: useFavoritesMode ? "favorites" : "search",
      categoryId: gear,
      query: useFavoritesMode ? "" : this.tone3000Query,
      sort: sortValue,
      architecture: architecture ?? "",
      page,
    };

    if (!options.refresh) {
      let cached = getCachedTone3000Results(cacheRequest);
      if (!cached) {
        loadLastResourceBrowserTone3000Results(resourceType);
        cached = getCachedTone3000Results(cacheRequest);
      }
      if (cached) {
        this.tone3000Tones = [...cached.tones];
        this.tone3000Page = cached.page;
        this.tone3000TotalPages = cached.totalPages;
        this.tone3000FetchedAt = cached.fetchedAt;
        this.updateTone3000Pagination(false);
        this.renderTone3000List();
        this.host.saveState();
        return;
      }
    }

    await ensureTone3000Session();
    if (isStale()) {
      return;
    }
    if (!isTone3000AuthReady()) {
      this.tone3000FetchedAt = null;
      this.tone3000List.innerHTML = `<div class="resource-browser-empty">${trHtml("tone3000.addATone3000ApiKey")}</div>`;
      this.updateTone3000Pagination(false);
      return;
    }
    
    this.tone3000List.innerHTML = `<div class="resource-browser-empty">${trHtml("common.loading2")}</div>`;
    this.updateTone3000Pagination(true);
    
    try {
      const params = buildTone3000TabSearchParams(page, useFavoritesMode, { query: this.tone3000Query, gear, sort: sortValue, architecture });

      const endpoint = useFavoritesMode ? buildTone3000FavoritesUrl(params) : buildTone3000SearchUrl(params);
      const response = await tone3000AuthenticatedFetch(endpoint);
      if (isStale()) {
        return;
      }
      
      if (!response.ok) {
        if (useFavoritesMode && (response.status === 401 || response.status === 403 || response.status === 404)) {
          throw new Error(tr("tone3000.favouritesAreOnlyAvailableIn"));
        }
        throw new Error(tr("common.searchFailed", { status: response.status }));
      }
      
      const data = await response.json();
      if (isStale()) {
        return;
      }
      const tones = extractTone3000Tones(data);
      backfillTone3000ResourceImages(tones);

      // No client-side filtering needed - the API gear param already filters
      this.tone3000Tones = tones;
      const fetchedAt = Date.now();
      this.tone3000FetchedAt = fetchedAt;
      this.updateTone3000PaginationFromData(data, tones.length);
      if (useFavoritesMode) {
        recordTone3000FavoritePage(tones, this.tone3000Page, this.tone3000TotalPages);
      }
      const cachedEntry: Tone3000CachedResults = {
        request: cacheRequest,
        tones,
        page: this.tone3000Page,
        totalPages: this.tone3000TotalPages,
        fetchedAt,
      };
      storeTone3000Results(cachedEntry);
      rememberLastResourceBrowserTone3000Results(resourceType, cachedEntry);
      this.renderTone3000List();
      this.host.saveState();
    } catch (error) {
      if (isStale()) {
        return;
      }
      const message = error instanceof Error ? error.message : String(error);
      this.tone3000FetchedAt = null;
      this.tone3000List.innerHTML = `<div class="resource-browser-empty">${trHtml("common.error2", { message: escapeHtml(message) })}</div>`;
      this.updateTone3000Pagination(false);
    }
  }

  private renderResultsAge(): void {
    if (this.tone3000ResultsAge) {
      this.tone3000ResultsAge.textContent = this.tone3000FetchedAt !== null
        ? tr("common.updated", { when: describeTone3000ResultsAge(this.tone3000FetchedAt) })
        : "";
    }
  }

  updateTone3000Pagination(loading: boolean): void {
    if (!this.tone3000Pagination || !this.tone3000PageLabel || !this.tone3000PrevBtn || !this.tone3000NextBtn) {
      return;
    }

    const blockedBySignIn = this.tone3000FavoritesOnly && !this.canUseTone3000FavoritesMode();
    this.tone3000Pagination.toggleAttribute("hidden", this.tone3000AudioMode || blockedBySignIn);
    this.tone3000Pagination.style.opacity = loading ? "0.6" : "1";
    if (this.tone3000RefreshBtn) {
      this.tone3000RefreshBtn.disabled = loading;
    }
    this.tone3000PaginationNav?.toggleAttribute("hidden", !loading && this.tone3000Tones.length === 0);
    this.tone3000PageLabel.textContent = this.tone3000TotalPages > 1
      ? tr("common.pageOf", { page: this.tone3000Page, total: this.tone3000TotalPages })
      : tr("common.page", { page: this.tone3000Page });
    this.tone3000PrevBtn.disabled = loading || this.tone3000Page <= 1;
    this.tone3000NextBtn.disabled = loading || this.tone3000Page >= this.tone3000TotalPages;
    this.renderResultsAge();
  }

  private updateTone3000PaginationFromData(data: Record<string, unknown>, _pageSize: number): void {
    const parsed = parseTone3000Pagination(data, this.tone3000Page, 20);
    this.tone3000Page = parsed.page;
    this.tone3000TotalPages = parsed.total ? parsed.totalPages : this.tone3000Page;
    this.updateTone3000Pagination(false);
  }

  renderTone3000List(): void {
    if (this.tone3000List) {
      this.tone3000List.innerHTML = renderTone3000ToneList(this.listView());
    }
  }

  private listView(): Tone3000ToneListView {
    return {
      tones: this.tone3000Tones,
      audioMode: this.tone3000AudioMode,
      favoritesOnly: this.tone3000FavoritesOnly,
      expandedToneId: this.expandedToneId,
      expandedToneSection: this.expandedToneSection,
      similarMatchesByToneId: this.similarMatchesByToneId,
      toneModelsCache: this.toneModelsCache,
      toneModelErrors: this.toneModelErrors,
      fullPackLoadedToneIds: this.fullPackLoadedToneIds,
      options: this.host.getOptions(),
      previewState: this.host.getPreviewState(),
      previewLoading: this.host.getPreviewLoading(),
      bulkImport: this.bulkImport,
    };
  }

  private clickContext(): Tone3000ListClickContext {
    return {
      list: this.tone3000List,
      tones: this.tone3000Tones,
      expandedToneId: this.expandedToneId,
      toneModelsCache: this.toneModelsCache,
      similarMatchesByToneId: this.similarMatchesByToneId,
      lastModelClick: this.lastClickedModelSelect,
      rememberModelClick: (click) => {
        this.lastClickedModelSelect = click;
      },
      showSection: (section) => {
        this.expandedToneSection = section;
        this.renderTone3000List();
      },
      toggleExpanded: (toneId) => this.toggleToneExpanded(toneId),
      importAll: (tone, models, createBlend) => this.bulkImport.importAll(tone, models, createBlend),
      findSimilar: async (tone, model) => {
        if (!this.audioSearchPanel) {
          return false;
        }
        this.enterAudioMode();
        await this.audioSearchPanel.searchSimilarToModel(tone, model);
        return true;
      },
      host: this.host,
    };
  }

  private async toggleToneExpanded(toneId: string): Promise<void> {
    if (this.expandedToneId === toneId) {
      this.expandedToneId = null;
      this.expandedToneSection = "models";
      this.renderTone3000List();
      return;
    }
    
    this.expandedToneId = toneId;
    this.expandedToneSection = "models";
    this.renderTone3000List();
    
    // Load full pack models if not yet fetched
    if (!this.toneModelsCache.has(toneId) || (this.similarMatchesByToneId.has(toneId) && !this.fullPackLoadedToneIds.has(toneId))) {
      const tone = this.tone3000Tones.find((t) => String(t.id) === toneId);
      if (tone) {
        // Models are fetched for the architecture selected now. A change of architecture while
        // this is in flight clears the cache, and this tone's list for the old one must not
        // come back into it to show, and import, the wrong architecture's models.
        const generation = this.toneModelsGeneration;
        this.toneModelErrors.delete(toneId);
        try {
          const models = await this.fetchToneModels(tone);
          if (generation !== this.toneModelsGeneration) {
            return;
          }
          this.toneModelsCache.set(toneId, models);
          this.fullPackLoadedToneIds.add(toneId);
          this.renderTone3000List();
        } catch (error) {
          console.error("Failed to fetch models:", error);
          if (generation !== this.toneModelsGeneration) {
            return;
          }
          this.toneModelErrors.set(toneId, error instanceof Error ? error.message : String(error));
          this.renderTone3000List();
        }
      }
    }
  }

  private async fetchToneModels(tone: Tone3000Tone): Promise<Tone3000Model[]> {
    await ensureTone3000Session();
    if (!isTone3000AuthReady()) {
      throw new Error(tr("tone3000.noSession"));
    }

    return fetchTone3000Models(tone, this.host.getSelectedArchitecture() ?? undefined);
  }
}
