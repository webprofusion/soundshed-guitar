import { appendLog } from "./logging.js";
import { showNotification } from "./notifications.js";
import { postMessage } from "./bridge.js";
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
  isTone3000ToneFavoritePending,
  isTone3000ToneFavorited,
  recordTone3000FavoritePage,
  subscribeTone3000Favorites,
  toggleTone3000ToneFavorite,
} from "./tone3000Favorites.js";
import { escapeHtml } from "./utils.js";
import { dispatchResourceItemDragStart, inferTone3000ResourceType } from "./signalPath/resourceItemDragEvents.js";
import { openBlendEditorWithDefinition } from "./signalPathBlend.js";
import {
  createTone3000BlendDefinition,
  backfillTone3000ResourceImages,
  fetchTone3000Models,
  getTone3000ImageUrl,
  importTone3000Models,
} from "./tone3000Shared.js";
import type { Tone3000Gear, Tone3000Model, Tone3000Platform, Tone3000SimilarModel, Tone3000Tone } from "./tone3000ApiTypes.js";
import { formatSimilarityPercent } from "./tone3000AudioSearch.js";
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
import { formatTone3000CompactCount, getTone3000Initials } from "./tone3000DiscoverModel.js";
import { getTone3000ImportStatus } from "./tone3000LibraryStatus.js";
import {
  closeTone3000TonePage,
  initTone3000TonePage,
  isTone3000TonePageOpen,
  openTone3000TonePage,
  refreshTone3000TonePageStatus,
} from "./tone3000TonePage.js";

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

interface CategoryConfig {
  id: string;
  label: string;
  gear?: Tone3000Gear;
  platform?: Tone3000Platform;
}

const CATEGORIES: CategoryConfig[] = [
  { id: "pedal", label: "Pedals (FX)", gear: "pedal", platform: "nam" },
  { id: "preamp", label: "Preamps", gear: "outboard", platform: "nam" },
  { id: "amp", label: "Amps", gear: "amp", platform: "nam" },
  { id: "full-rig", label: "Full Rigs", gear: "full-rig", platform: "nam" },
  { id: "cab", label: "Cab IRs", gear: "cab", platform: "ir" },
  { id: "space", label: "Room & Reverb IRs", gear: "space", platform: "ir" },
];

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
      ? "Show your Tone3000 favourites"
      : "Sign in with Tone3000 to view your favourites";
  }

  if (audioModeTabEl) {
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
      creatorChipEl.innerHTML = `Tones by <strong>${escapeHtml(activeCreator.label)}</strong>
        <button type="button" class="tone3000-creator-chip-clear" aria-label="Show every creator's tones" title="Show every creator's tones">×</button>`;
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
    <p>Sign in with your Tone3000 account to view your favourites.</p>
    <button type="button" class="tone3000-oauth-signin-inline" data-tone3000-oauth-signin>Sign in with Tone3000</button>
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
    resultsAgeEl.textContent = fetchedAt !== null ? `Updated ${describeTone3000ResultsAge(fetchedAt)}` : "";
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
  if (mode === "discover") return "Back to Discover";
  if (mode === "audio") return "Back to audio matches";
  if (mode === "favorites") return "Back to favourites";
  return activeCreator ? `Back to ${activeCreator.label}` : "Back to results";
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
          const blendIds = imported.importedNamIds.length ? Array.from(new Set(imported.importedNamIds)) : [];
          if (!blendIds.length) {
            showNotification("Blend creation failed", "No NAM models were imported.");
            return;
          }
          const blend = createTone3000BlendDefinition(tone, blendIds, imported.importedNamNames);
          postMessage({
            type: "saveBlendDefinition",
            blend,
          });
          openBlendEditorWithDefinition(blend);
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
          showNotification("Details unavailable", "Tone not found");
          return;
        }
        audioSearchPanel?.stopPlayback();
        openTone3000TonePage(tone);
        syncBrowseModeUi();
        return;
      }
      const similarButton = target.closest(".tone3000-similar-btn") as HTMLButtonElement | null;
      if (similarButton) {
        const toneId = similarButton.dataset.toneId ?? "";
        const match = audioMatchByToneId.get(toneId);
        if (match) {
          openSimilarModelSearch(match.tone, match.model);
        }
        return;
      }
      const button = target.closest(".tone3000-import-btn") as HTMLButtonElement | null;
      if (!button) return;

      const toneId = button.dataset.toneId;
      const tone = currentTones.find((item) => String(item.id) === toneId);
      if (!tone) {
        showNotification("Import failed", "Tone not found");
        return;
      }

      const matched = mode === "audio" ? audioMatchByToneId.get(String(tone.id)) : undefined;
      showNotification("Import started", matched ? `${tone.title} - ${matched.model.name}` : (tone.title ?? "Tone3000"));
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
        showNotification("Import started", tone.title ?? "Tone3000");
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
    dispatchResourceItemDragStart({
      source: card,
      pointerEvent: event,
      payload: matched
        ? {
            kind: "tone3000-model",
            resourceType: inferTone3000ResourceType(tone),
            tone,
            model: matched.model,
            name: matched.model.name || tone.title || toneId,
          }
        : {
            kind: "tone3000-tone",
            resourceType: inferTone3000ResourceType(tone),
            tone,
            name: tone.title || tone.name || toneId,
          },
    });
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
    resultsEl.innerHTML = `<div class="tone3000-empty">Add a Tone3000 API key to browse models.</div>`;
    renderResultsAge();
    return;
  }

  shownResults = null;
  resultsEl.innerHTML = `<div class="tone3000-empty">Loading...</div>`;
  updatePagination(true);
  renderResultsAge();

  try {
    const params = new URLSearchParams({
      page: String(page),
      page_size: PAGE_SIZE.toString(),
    });
    if (!useFavoritesMode) {
      if (activeQuery) {
        params.set("query", activeQuery);
      }
      if (request.creator) {
        // Every one of the creator's tones, whatever the category.
        params.set("creators", request.creator);
      } else if (category.gear) {
        params.set("gear", category.gear);
      }
      const sortValue = request.sort;
      if (sortValue === "popular") {
        params.set("sort", "downloads-all-time");
      } else if (sortValue === "recent") {
        params.set("sort", "newest");
      } else if (sortValue === "trending") {
        params.set("sort", "trending");
      } else if (sortValue === "name") {
        params.set("sort", "best-match");
      }
    }

    const endpoint = useFavoritesMode ? buildTone3000FavoritesUrl(params) : buildTone3000SearchUrl(params);
    const response = await tone3000AuthenticatedFetch(endpoint);

    if (isStale()) return;

    if (!response.ok) {
      if (useFavoritesMode && (response.status === 401 || response.status === 403 || response.status === 404)) {
        throw new Error("Favourites are only available in BYOK direct API mode.");
      }
      throw new Error(`Search failed: ${response.status}`);
    }

    const data = await response.json();

    if (isStale()) return;

    const tones = extractTone3000Tones(data);
    backfillTone3000ResourceImages(tones);

    const filtered = useFavoritesMode || request.creator
      ? tones
      : category.platform
      ? tones.filter((tone) => {
          const platform = (tone.platform ?? "").toLowerCase();
          const platforms = (tone as { platforms?: string[] }).platforms;
          if (!platform && !Array.isArray(platforms)) {
            return true;
          }
          if (platform === category.platform) {
            return true;
          }
          return Array.isArray(platforms)
            ? platforms.some((value) => value.toLowerCase() === category.platform)
            : false;
        })
      : tones;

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

  pageLabelEl.textContent = `Page ${currentPage}${totalPages ? ` of ${totalPages}` : ""}`;
  prevButtonEl.disabled = loading || currentPage <= 1;
  nextButtonEl.disabled = loading || (totalPages ? currentPage >= totalPages : false);
}

function renderResults(tones: Tone3000Tone[]): void {
  if (!resultsEl) return;

  currentTones = tones;

  if (!tones.length) {
    const emptyLabel = mode === "audio"
      ? "Choose an audio file above and select a 2–60 s snippet, or click Find similar on any A2 model."
      : mode === "favorites"
        ? "No favourite tones found. Favourite them on Tone3000 first, then refresh."
        : "No tones found in this category.";
    resultsEl.innerHTML = `<div class="tone3000-empty">${escapeHtml(emptyLabel)}</div>`;
    return;
  }

  resultsEl.innerHTML = tones
    .map((tone) => {
      const toneId = String(tone.id);
      const matched = mode === "audio" ? audioMatchByToneId.get(toneId) : undefined;
      const modelCount = tone.models_count ?? 0;
      const equipmentImageUrl = getTone3000ImageUrl(tone);
      const importStatus = getTone3000ImportStatus(tone);
      const statusLabel =
        importStatus.status === "imported"
          ? "Imported"
          : importStatus.status === "partial"
            ? "Partial"
            : "";
      const statusBadge = statusLabel ? `<span class="tone3000-status">${escapeHtml(statusLabel)}</span>` : "";
      const similarityBadge = matched
        ? `<span class="tone3000-similarity-badge">${escapeHtml(formatSimilarityPercent(matched.similarity))}</span>`
        : "";
      const matchedModelLine = matched
        ? `<div class="tone3000-matched-model">Matched capture: <strong>${escapeHtml(matched.model.name || String(matched.model.id))}</strong></div>`
        : "";
      const buttonLabel = matched
        ? "Import Match"
        : importStatus.status === "none" ? "Import" : "Re-import";
      const safeTitle = escapeHtml(tone.title?.trim() || "Untitled Tone");
      const safeGear = escapeHtml(tone.gear ?? "tone");
      const safePlatform = escapeHtml((tone.platform ?? "unknown").toUpperCase());
      const creatorRaw = (tone.user?.username ?? "community").replace(/^@+/, "");
      const safeCreator = escapeHtml(creatorRaw || "community");
      const imageMarkup = equipmentImageUrl
        ? `
          <div class="tone3000-item-hero tone3000-item-hero--image">
            <img src="${escapeHtml(equipmentImageUrl)}" alt="${escapeHtml(tone.gear ?? "Equipment")}" loading="lazy" />
          </div>
        `
        : `
          <div class="tone3000-item-hero tone3000-item-hero--placeholder">
            <span class="tone3000-item-hero-initials">${escapeHtml(getTone3000Initials(tone.title ?? "Tone"))}</span>
          </div>
        `;

      const signedIn = isTone3000SignedIn();
      const favorited = signedIn && isTone3000ToneFavorited(toneId);
      const favPending = signedIn && isTone3000ToneFavoritePending(toneId);
      const favTitle = favorited ? "Remove from Tone3000 favourites" : "Add to Tone3000 favourites";
      const favButton = signedIn
        ? `<button class="tone3000-favorite-btn${favorited ? " is-active" : ""}"`
          + ` data-tone-id="${escapeHtml(toneId)}" type="button"`
          + ` title="${escapeHtml(favTitle)}" aria-label="${escapeHtml(favTitle)}"`
          + ` aria-pressed="${favorited ? "true" : "false"}"${favPending ? " disabled" : ""}>`
          + `${favorited ? "♥" : "♡"}</button>`
        : "";
      const similarButton = matched
        ? `<button class="tone3000-similar-btn" data-tone-id="${escapeHtml(toneId)}" type="button" title="Find tones similar to this A2 capture">Similar</button>`
        : "";

      return `
        <div class="results-item tone3000-item" data-resource-drag-item="true" data-tone-id="${escapeHtml(toneId)}">
          ${imageMarkup}
          <div class="results-item-main tone3000-item-main">
            <div class="tone3000-item-header">
              <div class="results-item-title tone3000-item-title">${safeTitle}</div>
              ${similarityBadge}
              ${statusBadge}
            </div>
            ${matchedModelLine}
            <div class="results-item-meta tone3000-item-meta">
              <span class="tone3000-meta-chip">${safeGear}</span>
              <span class="tone3000-meta-chip">${safePlatform}</span>
              <span class="tone3000-meta-chip">@${safeCreator}</span>
            </div>
            <div class="tone3000-item-stats">
              <span><strong>${formatTone3000CompactCount(modelCount)}</strong> models</span>
              <span><strong>${formatTone3000CompactCount(tone.downloads_count ?? 0)}</strong> downloads</span>
            </div>
          </div>
          <div class="results-item-actions tone3000-item-actions">
            ${favButton}
            ${similarButton}
            <button class="tone3000-details-btn" data-tone-id="${escapeHtml(toneId)}" type="button">Details</button>
            <button class="tone3000-import-btn" data-tone-id="${escapeHtml(toneId)}" type="button">${buttonLabel}</button>
          </div>
        </div>
      `;
    })
    .join("");

}

async function importToneModels(button: HTMLButtonElement, tone: Tone3000Tone, specificModels?: Tone3000Model[]): Promise<void> {
  // Results shown from the cache have not started a session yet.
  await ensureTone3000Session();
  if (!isTone3000AuthReady()) {
    showNotification("Tone3000 session missing");
    return;
  }

  button.disabled = true;
  button.textContent = "Importing...";

  try {
    const models = specificModels?.length ? specificModels : await fetchTone3000Models(tone);
    if (!models.length) {
      throw new Error("No models found for tone");
    }

    await importTone3000Models(tone, models, (completed, total) => {
      button.textContent = `Importing ${completed}/${total}...`;
    });

    appendLog(`tone3000 import complete (${tone.title})`);
    showNotification("Import complete", specificModels?.length === 1 ? `${tone.title} - ${specificModels[0].name}` : (tone.title ?? "Tone3000"));
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    appendLog(`tone3000 import failed: ${message}`);
    showNotification("Import failed", message);
  } finally {
    button.disabled = false;
    renderResults(currentTones);
    refreshTone3000DiscoverStatus();
    refreshTone3000TonePageStatus();
  }
}
