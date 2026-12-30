import { showNotification } from "./notifications.js";
import {
  ensureTone3000Session,
  isTone3000AuthReady,
  isTone3000ByokEnabled,
  isTone3000SignedIn,
  startTone3000SignIn,
  subscribeTone3000OAuthStatus,
  tone3000AuthenticatedFetch,
} from "./tone3000.js";
import {
  ensureTone3000FavoritesLoaded,
  recordTone3000FavoritePage,
  subscribeTone3000Favorites,
  toggleTone3000ToneFavorite,
} from "./tone3000Favorites.js";
import { escapeHtml } from "./utils.js";
import { dispatchResourceItemDragStart } from "./signalPath/resourceItemDragEvents.js";
import {
  backfillTone3000ResourceImages,
  fetchTone3000Models,
  importTone3000Models,
} from "./tone3000Shared.js";
import type { Tone3000Model, Tone3000SimilarModel, Tone3000Tone } from "./tone3000ApiTypes.js";
import { audioMatchesEmptyText, offersTone3000AudioMode } from "./tone3000AudioSearch.js";
import { Tone3000AudioSearchPanel } from "./tone3000AudioSearchPanel.js";
import {
  buildTone3000FavoritesUrl,
  buildTone3000SearchUrl,
  extractTone3000Tones,
  parseTone3000Pagination,
} from "./tone3000Api.js";
import {
  describeTone3000ResultsAge,
  getCachedTone3000Results,
  isTone3000ResultsFresh,
  loadLastTone3000Results,
  rememberLastTone3000Results,
  storeTone3000Results,
} from "./tone3000BrowserCache.js";
import type { Tone3000CachedResults, Tone3000ResultsRequest } from "./tone3000BrowserCache.js";
import {
  getTone3000DiscoverFetchedAt,
  initTone3000Discover,
  isTone3000DiscoverWaitingForAccess,
  loadTone3000Discover,
  refreshTone3000DiscoverOnShow,
  refreshTone3000DiscoverStatus,
} from "./tone3000Discover.js";
import { getTone3000ImportStatus } from "./tone3000LibraryStatus.js";
import { createTone3000BlendFromImport, importTone3000ToneFromButton, tone3000DragPayload } from "./tone3000BrowserActions.js";
import { TONE3000_CATEGORIES, buildTone3000SearchParams, filterTone3000TonesByPlatform, renderTone3000ResultCard } from "./tone3000ResultCards.js";
import {
  closeTone3000TonePage,
  initTone3000TonePage,
  isTone3000TonePageOpen,
  openTone3000TonePage,
  refreshTone3000TonePageStatus,
} from "./tone3000TonePage.js";
import { tr, trHtml } from "./i18n.js";

const PAGE_SIZE = 25;

const categoryListEl = document.getElementById("tone3000-category-list");
const resultsEl = document.getElementById("tone3000-results");
const searchControlsEl = document.getElementById("tone3000-search-controls");
const searchInputEl = document.getElementById("tone3000-search-input") as HTMLInputElement | null;
const sortSelectEl = document.getElementById("tone3000-sort-select") as HTMLSelectElement | null;
const searchButtonEl = document.getElementById("tone3000-search-button");
const searchModeTabEl = document.getElementById("tone3000-mode-search-tab") as HTMLButtonElement | null;
const audioModeTabEl = document.getElementById("tone3000-mode-audio-tab") as HTMLButtonElement | null;
const favoritesModeTabEl = document.getElementById("tone3000-mode-favorites-tab") as HTMLButtonElement | null;
const discoverModeTabEl = document.getElementById("tone3000-mode-discover-tab") as HTMLButtonElement | null;
const discoverEl = document.getElementById("tone3000-discover");
const audioPanelEl = document.getElementById("tone3000-audio-panel");
const browserEl = document.getElementById("tone3000-browser");
const creatorChipEl = document.getElementById("tone3000-creator-chip");
const tonePageEl = document.getElementById("tone3000-tone-page");
const paginationEl = document.getElementById("tone3000-pagination");
const prevButtonEl = document.getElementById("tone3000-prev-btn") as HTMLButtonElement | null;
const nextButtonEl = document.getElementById("tone3000-next-btn") as HTMLButtonElement | null;
const pageLabelEl = document.getElementById("tone3000-page-label");
const resultsAgeEl = document.getElementById("tone3000-results-age");
const refreshButtonEl = document.getElementById("tone3000-refresh-btn") as HTMLButtonElement | null;

const CATEGORIES = TONE3000_CATEGORIES;

let activeCategory = CATEGORIES[0];
let activeQuery = "";
let currentTones: Tone3000Tone[] = [];
let currentPage = 1;
let totalPages = 1;
/**
 * Discover (trending, a suggestion, top creators: tone3000Discover.ts), Search or Favourites.
 * The tab opens on Discover; the last search is restored behind it, so Search shows it again.
 */
type BrowseMode = "discover" | "search" | "audio" | "favorites";
let mode: BrowseMode = "discover";
/** Audio search panel controller & latest Tone2Vec matches. */
let audioSearchPanel: Tone3000AudioSearchPanel | null = null;
let audioMatchByToneId = new Map<string, Tone3000SimilarModel>();
let audioMatchResults: Tone3000SimilarModel[] = [];
/** The search page last shown, for coming back to Search from another mode. */
let lastSearchPage = 1;
/** A creator whose tones Search is limited to, picked in Discover; null for everyone's. */
let activeCreator: { username: string; label: string } | null = null;
/** The results on screen and when they were fetched; null while there are none (loading, an error). */
let shownResults: Tone3000CachedResults | null = null;

function canUseFavoritesMode(): boolean {
  return isTone3000ByokEnabled();
}

function syncBrowseModeUi(): void {
  const favoritesMode = mode === "favorites";
  const audioMode = mode === "audio";
  const discover = mode === "discover";
  const enabled = canUseFavoritesMode();
  if (favoritesModeTabEl) {
    favoritesModeTabEl.classList.toggle("active", favoritesMode);
    favoritesModeTabEl.setAttribute("aria-pressed", favoritesMode ? "true" : "false");
    favoritesModeTabEl.title = enabled
      ? tr("tone3000.showYourTone3000Favourites")
      : tr("common.signInWithTone3000To");
  }

  if (audioModeTabEl) {
    audioModeTabEl.hidden = !offersTone3000AudioMode(audioMode);
    audioModeTabEl.classList.toggle("active", audioMode);
    audioModeTabEl.setAttribute("aria-pressed", audioMode ? "true" : "false");
  }

  if (searchModeTabEl) {
    searchModeTabEl.classList.toggle("active", mode === "search");
    searchModeTabEl.setAttribute("aria-pressed", mode === "search" ? "true" : "false");
  }

  if (discoverModeTabEl) {
    discoverModeTabEl.classList.toggle("active", discover);
    discoverModeTabEl.setAttribute("aria-pressed", discover ? "true" : "false");
  }

  if (searchControlsEl) {
    searchControlsEl.style.display = favoritesMode || audioMode ? "none" : "";
  }

  // A creator's tones are listed whatever their gear, so the categories go while one is picked.
  if (categoryListEl) {
    categoryListEl.style.display = favoritesMode || audioMode || activeCreator ? "none" : "";
  }

  if (creatorChipEl) {
    creatorChipEl.toggleAttribute("hidden", !(mode === "search" && activeCreator));
    if (activeCreator) {
      creatorChipEl.innerHTML = `${trHtml("tone3000.tonesBy")} <strong>${escapeHtml(activeCreator.label)}</strong>
        <button type="button" class="tone3000-creator-chip-clear" aria-label="${trHtml("tone3000.showEveryCreatorsTones")}" title="${trHtml("tone3000.showEveryCreatorsTones")}">×</button>`;
    }
  }

  // A tone's page (tone3000TonePage.ts) covers the list it was opened from until Back.
  const pageOpen = isTone3000TonePageOpen();
  discoverEl?.toggleAttribute("hidden", !discover || pageOpen);
  audioPanelEl?.toggleAttribute("hidden", !audioMode || pageOpen);
  browserEl?.toggleAttribute("hidden", discover || pageOpen);
  paginationEl?.toggleAttribute("hidden", pageOpen || audioMode);
  // Discover has no pages: the row keeps only its age and Refresh.
  paginationEl?.classList.toggle("tone3000-pagination--discover", discover);
}

/** Closes a tone page that is open, without asking for a redraw: the caller is about to make one. */
function leaveTonePage(): void {
  closeTone3000TonePage(false);
}

/** Switches between Discover, Search and Favourites, and shows what the new one has. */
function setBrowseMode(next: BrowseMode): void {
  if (next === mode) {
    if (isTone3000TonePageOpen()) {
      leaveTonePage();
      syncBrowseModeUi();
    }
    return;
  }
  if (mode === "audio") {
    audioSearchPanel?.stopPlayback();
  }
  ++searchSequence;
  leaveTonePage();
  mode = next;
  syncBrowseModeUi();
  if (mode === "discover") {
    void loadTone3000Discover();
  } else if (mode === "audio") {
    renderResults(audioMatchResults.map((entry) => entry.tone));
    audioSearchPanel?.redraw();
  } else {
    void runSearch(mode === "search" ? lastSearchPage : 1);
  }
}

function renderFavoritesPrompt(): string {
  return `<div class="tone3000-empty">
    <p>${trHtml("library.signInWithYourTone3000")}</p>
    <button type="button" class="tone3000-oauth-signin-inline" data-tone3000-oauth-signin>${trHtml("common.signInWithTone3000")}</button>
  </div>`;
}

/**
 * Navigate the tone3000 browser to a specific query and optional category,
 * called externally (e.g. from the AI Tone Search panel).
 */
export function setTone3000Search(query: string, categoryId?: string): void {
  leaveTonePage();
  mode = "search";
  activeCreator = null;
  syncBrowseModeUi();

  if (categoryId) {
    const next = CATEGORIES.find((cat) => cat.id === categoryId);
    if (next) {
      activeCategory = next;
      renderCategories();
    }
  }
  if (searchInputEl) {
    searchInputEl.value = query;
  }
  void runSearch(1, { refresh: true });
}

/**
 * Puts Search back on the results it showed last time, if they are under an hour old, so that
 * picking Search draws them from the cache. The tab itself opens on Discover. (Loading them
 * also puts them back in the cache, so favourites shown last come from it too.)
 */
function restoreLastView(): void {
  const last = loadLastTone3000Results();
  if (!last || last.request.mode !== "search") {
    return;
  }
  activeCategory = CATEGORIES.find((category) => category.id === last.request.categoryId) ?? activeCategory;
  if (searchInputEl) {
    searchInputEl.value = last.request.query;
  }
  if (sortSelectEl && Array.from(sortSelectEl.options).some((option) => option.value === last.request.sort)) {
    sortSelectEl.value = last.request.sort;
  }
  activeCreator = last.request.creator ? { username: last.request.creator, label: last.request.creatorLabel || last.request.creator } : null;
  currentPage = last.request.page;
  lastSearchPage = last.request.page;
}

/**
 * Called when the browser's tab comes back on screen. Fetches only if what is showing has
 * gone stale (over an hour old), or if the last search had no way to reach Tone3000 and there
 * may be one now. Results still within the hour are left as they are.
 */
export function refreshTone3000BrowserOnShow(): void {
  if (isTone3000SignedIn()) {
    void ensureTone3000FavoritesLoaded();
  }
  if (isTone3000TonePageOpen()) {
    return;
  }
  if (mode === "discover") {
    refreshTone3000DiscoverOnShow();
    return;
  }
  if (mode === "audio") {
    audioSearchPanel?.redraw();
    return;
  }
  if (waitingForAccess) {
    retryTone3000BrowserAccess(true);
    return;
  }
  if (shownResults && !isTone3000ResultsFresh(shownResults)) {
    void runSearch(currentPage);
    return;
  }
  renderResultsAge();
}

function renderResultsAge(): void {
  if (resultsAgeEl) {
    const fetchedAt = mode === "discover" ? getTone3000DiscoverFetchedAt() : shownResults?.fetchedAt ?? null;
    resultsAgeEl.textContent = fetchedAt !== null ? tr("common.updated", { when: describeTone3000ResultsAge(fetchedAt) }) : "";
  }
}

/** Search limited to one creator's tones, from Discover. */
function browseCreator(username: string, label: string): void {
  leaveTonePage();
  activeCreator = { username, label };
  if (searchInputEl) {
    searchInputEl.value = "";
  }
  mode = "search";
  void runSearch(1);
}

/** Search sorted by trending, from Discover's chart. */
function browseTrending(): void {
  leaveTonePage();
  activeCreator = null;
  if (searchInputEl) {
    searchInputEl.value = "";
  }
  if (sortSelectEl) {
    sortSelectEl.value = "trending";
  }
  mode = "search";
  void runSearch(1);
}

/** A search from a tone page's tag, gear or Similar row, kept to the tone's gear category. */
function searchFor(query: string, gear?: string): void {
  leaveTonePage();
  const categoryGear = gear === "amp-cab" ? "full-rig" : gear;
  const category = CATEGORIES.find((entry) => entry.gear === categoryGear);
  if (category) {
    activeCategory = category;
    renderCategories();
  }
  activeCreator = null;
  if (searchInputEl) {
    searchInputEl.value = query;
  }
  mode = "search";
  void runSearch(1);
}

function describeBackTarget(): string {
  if (mode === "discover") return tr("tone3000.backToDiscover");
  if (mode === "audio") return tr("tone3000.backToAudioMatches");
  if (mode === "favorites") return tr("tone3000.backToFavourites");
  return activeCreator ? tr("common.backTo", { cleanCurrent: activeCreator.label }) : tr("tone3000.backToResults");
}

function openSimilarModelSearch(tone: Tone3000Tone, model: Tone3000Model): void {
  leaveTonePage();
  mode = "audio";
  syncBrowseModeUi();
  void audioSearchPanel?.searchSimilarToModel(tone, model);
}

export function initTone3000Browser(): void {
  if (tonePageEl) {
    initTone3000TonePage(tonePageEl, {
      // Results shown from the cache have not started a session; the first thing that needs
      // Tone3000 does.
      fetchModels: async (tone) => {
        await ensureTone3000Session();
        return fetchTone3000Models(tone);
      },
      importModels: async (tone, models, createBlend, onProgress) => {
        const imported = await importTone3000Models(tone, models, onProgress);
        refreshTone3000DiscoverStatus();
        renderResults(currentTones);
        if (createBlend) {
          createTone3000BlendFromImport(tone, imported);
        }
      },
      browseCreator,
      searchFor,
      findSimilarModel: openSimilarModelSearch,
      backLabel: describeBackTarget,
      onClose: () => {
        syncBrowseModeUi();
        refreshTone3000BrowserOnShow();
      },
    });
  }

  renderCategories();
  if (resultsEl) {
    resultsEl.addEventListener("click", (event) => {
      const target = event.target as HTMLElement | null;
      if (!target) return;
      const favoriteButton = target.closest(".tone3000-favorite-btn") as HTMLButtonElement | null;
      if (favoriteButton) {
        const toneId = favoriteButton.dataset.toneId;
        const tone = currentTones.find((item) => String(item.id) === toneId);
        if (tone) {
          void toggleTone3000ToneFavorite(tone);
        }
        return;
      }
      const detailsButton = target.closest(".tone3000-details-btn") as HTMLButtonElement | null;
      if (detailsButton) {
        const toneId = detailsButton.dataset.toneId;
        const tone = currentTones.find((item) => String(item.id) === toneId);
        if (!tone) {
          showNotification(tr("tone3000.detailsUnavailable"), tr("tone3000.toneNotFound"));
          return;
        }
        audioSearchPanel?.stopPlayback();
        openTone3000TonePage(tone);
        syncBrowseModeUi();
        return;
      }
      const button = target.closest(".tone3000-import-btn") as HTMLButtonElement | null;
      if (!button) return;

      const toneId = button.dataset.toneId;
      const tone = currentTones.find((item) => String(item.id) === toneId);
      if (!tone) {
        showNotification(tr("common.importFailed"), tr("tone3000.toneNotFound"));
        return;
      }

      const matched = mode === "audio" ? audioMatchByToneId.get(String(tone.id)) : undefined;
      showNotification(tr("tone3000.importStarted"), matched ? `${tone.title} - ${matched.model.name}` : (tone.title ?? "TONE3000"));
      void importToneModels(button, tone, matched ? [matched.model] : undefined);
    });
  }
  if (audioPanelEl) {
    audioSearchPanel = new Tone3000AudioSearchPanel(
      audioPanelEl,
      {
        onLoading: (message) => {
          if (mode === "audio" && resultsEl) {
            resultsEl.innerHTML = `<div class="tone3000-empty">${escapeHtml(message)}</div>`;
          }
        },
        onResults: (results) => {
          audioMatchResults = results;
          audioMatchByToneId = new Map(results.map((entry) => [String(entry.tone.id), entry]));
          if (mode === "audio") {
            renderResults(results.map((entry) => entry.tone));
          }
        },
        onError: (message) => {
          if (mode === "audio" && resultsEl) {
            resultsEl.innerHTML = `<div class="tone3000-empty">${escapeHtml(message)}</div>`;
          }
        },
        onCleared: () => {
          audioMatchResults = [];
          audioMatchByToneId.clear();
          if (mode === "audio") {
            renderResults([]);
          }
        },
      },
      { idPrefix: "panel-t3k-audio", defaultGear: "all" },
    );
  }
  if (discoverEl) {
    initTone3000Discover(discoverEl, {
      openDetails: (tone) => {
        openTone3000TonePage(tone);
        syncBrowseModeUi();
      },
      importTone: (button, tone) => {
        showNotification(tr("tone3000.importStarted"), tone.title ?? "TONE3000");
        void importToneModels(button, tone);
      },
      importStatus: (tone) => getTone3000ImportStatus(tone).status,
      browseCreator,
      browseTrending,
      onAgeChanged: () => renderResultsAge(),
    });
  }
  creatorChipEl?.addEventListener("click", (event) => {
    if ((event.target as HTMLElement | null)?.closest(".tone3000-creator-chip-clear")) {
      activeCreator = null;
      void runSearch(1);
    }
  });

  // Refresh asks Tone3000 again. Everything else (Search/Enter with unchanged criteria,
  // a category, the sort, a page, the mode) reuses results fetched within the hour. Searching
  // from Discover moves to Search.
  const searchFromField = (): void => {
    leaveTonePage();
    mode = "search";
    void runSearch(1);
  };
  searchButtonEl?.addEventListener("click", searchFromField);
  refreshButtonEl?.addEventListener("click", () => {
    if (mode === "discover") {
      void loadTone3000Discover({ refresh: true });
    } else {
      void runSearch(currentPage, { refresh: true });
    }
  });
  discoverModeTabEl?.addEventListener("click", () => setBrowseMode("discover"));
  searchModeTabEl?.addEventListener("click", () => setBrowseMode("search"));
  audioModeTabEl?.addEventListener("click", () => setBrowseMode("audio"));
  favoritesModeTabEl?.addEventListener("click", () => setBrowseMode("favorites"));
  searchInputEl?.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      searchFromField();
    }
  });
  sortSelectEl?.addEventListener("change", () => {
    if (mode !== "discover") {
      void runSearch();
    }
  });

  prevButtonEl?.addEventListener("click", () => {
    if (currentPage > 1) {
      void runSearch(currentPage - 1);
    }
  });

  nextButtonEl?.addEventListener("click", () => {
    if (currentPage < totalPages) {
      void runSearch(currentPage + 1);
    }
  });

  resultsEl?.addEventListener("click", (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest("[data-tone3000-oauth-signin]")) {
      startTone3000SignIn();
    }
  });
  resultsEl?.addEventListener("pointerdown", (event: PointerEvent) => {
    if (event.button !== 0) {
      return;
    }
    const target = event.target as Element | null;
    if (!target || target.closest("button, a, input")) {
      return;
    }
    const card = target.closest<HTMLElement>(".tone3000-item[data-tone-id]");
    const toneId = card?.dataset.toneId ?? "";
    if (!card || !toneId) {
      return;
    }
    const tone = currentTones.find((candidate) => String(candidate.id) === toneId);
    if (!tone) {
      return;
    }
    const matched = mode === "audio" ? audioMatchByToneId.get(toneId) : undefined;
    dispatchResourceItemDragStart({ source: card, pointerEvent: event, payload: tone3000DragPayload(tone, matched) });
  });

  subscribeTone3000OAuthStatus((payload) => {
    syncBrowseModeUi();
    if (payload.status === "connected") {
      void ensureTone3000FavoritesLoaded();
    }
    if (mode === "favorites" && (payload.status === "connected" || payload.status === "disconnected" || payload.status === "expired")) {
      void runSearch(1, { refresh: true });
    } else if (payload.status === "connected" || payload.status === "disconnected" || payload.status === "expired") {
      if (currentTones.length) {
        renderResults(currentTones);
      }
      refreshTone3000DiscoverStatus();
      refreshTone3000TonePageStatus();
    }
  });

  subscribeTone3000Favorites(() => {
    if (currentTones.length) {
      renderResults(currentTones);
    }
    refreshTone3000DiscoverStatus();
    refreshTone3000TonePageStatus();
  });

  restoreLastView();
  renderCategories();
  syncBrowseModeUi();
  renderResultsAge();
  if (mode === "discover") {
    void loadTone3000Discover();
  } else {
    void runSearch(currentPage);
  }
}

function renderCategories(): void {
  if (!categoryListEl) return;
  categoryListEl.innerHTML = CATEGORIES.map((category) => {
    const activeClass = category.id === activeCategory.id ? "active" : "";
    return `
      <button class="tone3000-category ${activeClass}" data-category="${escapeHtml(category.id)}">
        <span>${category.label}</span>
      </button>
    `;
  }).join("");

  categoryListEl.querySelectorAll(".tone3000-category").forEach((button) => {
    button.addEventListener("click", () => {
      const id = (button as HTMLElement).dataset.category;
      const next = CATEGORIES.find((cat) => cat.id === id);
      if (!next) return;
      activeCategory = next;
      renderCategories();
      void runSearch();
    });
  });
}

/** Bumped by every search, so a reply that is not the latest search's is dropped. */
let searchSequence = 0;

/** The last search stopped at "Add a Tone3000 API key": there was no way to reach Tone3000 yet. */
let waitingForAccess = false;

/**
 * Searches again if the last search had no access and there is some now. The browser can be
 * shown before the app settings that say how to reach Tone3000 have arrived (a saved view
 * that opens on this tab), and nothing else would take it off that message.
 *
 * `startSession` also tries when there is a key but no session yet, which costs a request to
 * Tone3000: for when the tab is shown again, not for every settings refresh.
 */
export function retryTone3000BrowserAccess(startSession = false): void {
  if (mode === "discover") {
    if (isTone3000DiscoverWaitingForAccess() && (isTone3000AuthReady() || (startSession && isTone3000ByokEnabled()))) {
      void loadTone3000Discover();
    }
    return;
  }
  if (waitingForAccess && (isTone3000AuthReady() || (startSession && isTone3000ByokEnabled()))) {
    void runSearch();
  }
}

/** Draws a page of results, fetched just now or taken from the cache, and makes it the one to reopen on. */
function showResults(results: Tone3000CachedResults): void {
  shownResults = results;
  currentPage = results.page;
  if (results.request.mode === "search") {
    lastSearchPage = results.page;
  }
  totalPages = results.totalPages;
  renderPagination(false);
  renderResults(results.tones);
  renderResultsAge();
  rememberLastTone3000Results(results);
}

/**
 * Shows the results for the browser's current mode, category, search and sort.
 *
 * Results fetched within the hour are shown from the cache and nothing is sent. `refresh`
 * asks Tone3000 regardless: it is what Search and Refresh do.
 */
async function runSearch(page = 1, options: { refresh?: boolean } = {}): Promise<void> {
  if (!resultsEl) return;

  // Searches overlap: change the category, the sort or the page while one is in flight and the
  // older reply could land last and overwrite the newer, filtered by the category current then.
  const sequence = ++searchSequence;
  const isStale = (): boolean => sequence !== searchSequence;
  const category = activeCategory;

  syncBrowseModeUi();

  const useFavoritesMode = mode === "favorites";
  if (!useFavoritesMode && isTone3000SignedIn()) {
    void ensureTone3000FavoritesLoaded();
  }
  if (useFavoritesMode && !canUseFavoritesMode()) {
    shownResults = null;
    resultsEl.innerHTML = renderFavoritesPrompt();
    updatePagination(false);
    renderResultsAge();
    return;
  }

  activeQuery = useFavoritesMode ? "" : (searchInputEl?.value.trim() ?? "");
  currentPage = page;

  const request: Tone3000ResultsRequest = {
    mode: useFavoritesMode ? "favorites" : "search",
    categoryId: category.id,
    query: activeQuery,
    sort: sortSelectEl?.value ?? "popular",
    page,
    ...(!useFavoritesMode && activeCreator ? { creator: activeCreator.username, creatorLabel: activeCreator.label } : {}),
  };

  // Before the session: in key mode starting one is a request to Tone3000 too.
  if (!options.refresh) {
    const cached = getCachedTone3000Results(request);
    if (cached) {
      waitingForAccess = false;
      showResults(cached);
      return;
    }
  }

  await ensureTone3000Session();

  if (isStale()) return;

  waitingForAccess = !isTone3000AuthReady();
  if (waitingForAccess) {
    shownResults = null;
    resultsEl.innerHTML = `<div class="tone3000-empty">${trHtml("tone3000.addATone3000ApiKeyTo")}</div>`;
    renderResultsAge();
    return;
  }

  shownResults = null;
  resultsEl.innerHTML = `<div class="tone3000-empty">${trHtml("common.loading2")}</div>`;
  updatePagination(true);
  renderResultsAge();

  try {
    const params = buildTone3000SearchParams(request, PAGE_SIZE, useFavoritesMode, category.gear);

    const endpoint = useFavoritesMode ? buildTone3000FavoritesUrl(params) : buildTone3000SearchUrl(params);
    const response = await tone3000AuthenticatedFetch(endpoint);

    if (isStale()) return;

    if (!response.ok) {
      if (useFavoritesMode && (response.status === 401 || response.status === 403 || response.status === 404)) {
        throw new Error(tr("tone3000.favouritesAreOnlyAvailableIn"));
      }
      throw new Error(tr("common.searchFailed", { status: response.status }));
    }

    const data = await response.json();

    if (isStale()) return;

    const tones = extractTone3000Tones(data);
    backfillTone3000ResourceImages(tones);

    const filtered = useFavoritesMode || request.creator ? tones : filterTone3000TonesByPlatform(tones, category.platform);

    updatePagination(false, data);
    if (useFavoritesMode) {
      recordTone3000FavoritePage(filtered, currentPage, totalPages);
    }
    const results: Tone3000CachedResults = { request, tones: filtered, page: currentPage, totalPages, fetchedAt: Date.now() };
    storeTone3000Results(results);
    showResults(results);
  } catch (error) {
    if (isStale()) return;

    const message = error instanceof Error ? error.message : String(error);
    resultsEl.innerHTML = `<div class="tone3000-empty">${escapeHtml(message)}</div>`;
    updatePagination(false);
  }
}

/** Takes the page and page count from a reply (or, with none, leaves them at the current page) and draws them. */
function updatePagination(loading: boolean, data?: Record<string, unknown>): void {
  const parsed = parseTone3000Pagination(data, currentPage, PAGE_SIZE);
  currentPage = parsed.page;
  totalPages = parsed.total ? parsed.totalPages : currentPage;
  renderPagination(loading);
}

function renderPagination(loading: boolean): void {
  if (!paginationEl || !pageLabelEl || !prevButtonEl || !nextButtonEl) {
    return;
  }

  // The page label alone dims, not the row: the results' age and Refresh sit in it too.
  pageLabelEl.style.opacity = loading ? "0.6" : "1";

  pageLabelEl.textContent = tr("common.page2", { page: currentPage, totalPages: totalPages ? tr("tone3000.of", { totalPages }) : "" });
  prevButtonEl.disabled = loading || currentPage <= 1;
  nextButtonEl.disabled = loading || (totalPages ? currentPage >= totalPages : false);
}

function renderResults(tones: Tone3000Tone[]): void {
  if (!resultsEl) return;

  currentTones = tones;

  if (!tones.length) {
    const emptyLabel = mode === "audio"
      ? audioMatchesEmptyText(tr("tone3000.chooseAnAudioFileAboveAnd"))
      : mode === "favorites"
        ? tr("tone3000.noFavouriteTonesFoundFavourite")
        : tr("tone3000.noTonesFoundInThis");
    resultsEl.innerHTML = `<div class="tone3000-empty">${escapeHtml(emptyLabel)}</div>`;
    return;
  }

  const audioMatches = mode === "audio" ? audioMatchByToneId : null;
  resultsEl.innerHTML = tones
    .map((tone) => renderTone3000ResultCard(tone, audioMatches?.get(String(tone.id))))
    .join("");

}

function importToneModels(button: HTMLButtonElement, tone: Tone3000Tone, specificModels?: Tone3000Model[]): Promise<void> {
  return importTone3000ToneFromButton(button, tone, specificModels, () => {
    renderResults(currentTones);
    refreshTone3000DiscoverStatus();
    refreshTone3000TonePageStatus();
  });
}
