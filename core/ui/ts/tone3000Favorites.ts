/**
 * The signed-in player's Tone3000 favourite tone IDs, shared by the main Tones → Tone 3000
 * browser (Discover, Search, Favourites, Tone Page) and the Resource Browser's Tone 3000 tab.
 *
 * Public Tone3000 listings go through the Soundshed proxy, so any `is_favorite` field they
 * carry reflects the proxy account rather than the player's own. We instead track the player's
 * favourites via user-scoped OAuth requests (`GET /tones/favorited`, `PUT/DELETE
 * /tones/{id}/favorite`) and cache the ID set for an hour per signed-in username.
 */

import { appendLog } from "./logging.js";
import { showNotification } from "./notifications.js";
import {
  getTone3000SignedInUsername,
  isTone3000SignedIn,
  subscribeTone3000OAuthStatus,
  tone3000AuthenticatedFetch,
} from "./tone3000.js";
import {
  buildTone3000FavoriteUrl,
  buildTone3000FavoritesUrl,
  extractTone3000Tones,
  parseTone3000Pagination,
} from "./tone3000Api.js";
import type { Tone3000PaginatedLike } from "./tone3000Api.js";
import type { Tone3000Tone } from "./tone3000ApiTypes.js";
import { clearTone3000FavoritesResultsCache, isTone3000ResultsFresh } from "./tone3000BrowserCache.js";
import { tr } from "./i18n.js";

const STORAGE_KEY = "guitarfx.tone3000Favorites.v1";
const FAVORITES_PAGE_SIZE = 25;
const MAX_FAVORITES_PAGES = 20;

interface StoredFavorites {
  username: string;
  ids: string[];
  fetchedAt: number;
}

type FavoritesListener = () => void;

const favoriteIds = new Set<string>();
const pendingIds = new Set<string>();
const listeners = new Set<FavoritesListener>();

let loadedAt: number | null = null;
let loadedUsername = "";
let generation = 0;
let inFlightLoad: Promise<void> | null = null;
let pendingOverrides: Map<string, boolean> | null = null;

function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function emitChanged(): void {
  for (const listener of listeners) {
    try {
      listener();
    } catch {
      // Keep notifying other listeners.
    }
  }
}

function saveToStorage(): void {
  if (loadedAt === null) {
    return;
  }
  const payload: StoredFavorites = {
    username: loadedUsername,
    ids: Array.from(favoriteIds),
    fetchedAt: loadedAt,
  };
  try {
    storage()?.setItem(STORAGE_KEY, JSON.stringify(payload));
  } catch {
    // Full or unavailable: keep working from memory.
  }
}

function hydrateFromStorage(now = Date.now()): boolean {
  const username = getTone3000SignedInUsername();
  try {
    const raw = storage()?.getItem(STORAGE_KEY);
    if (!raw) {
      return false;
    }
    const parsed = JSON.parse(raw) as Partial<StoredFavorites> | null;
    if (
      !parsed
      || typeof parsed.username !== "string"
      || parsed.username !== username
      || !Array.isArray(parsed.ids)
      || typeof parsed.fetchedAt !== "number"
      || !isTone3000ResultsFresh({ fetchedAt: parsed.fetchedAt }, now)
    ) {
      return false;
    }
    favoriteIds.clear();
    for (const id of parsed.ids) {
      if (typeof id === "string" && id.trim()) {
        favoriteIds.add(id.trim());
      }
    }
    loadedAt = parsed.fetchedAt;
    loadedUsername = parsed.username;
    return true;
  } catch {
    return false;
  }
}

export function subscribeTone3000Favorites(listener: FavoritesListener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function isTone3000ToneFavorited(toneId: string | number): boolean {
  if (!isTone3000SignedIn()) {
    return false;
  }
  return favoriteIds.has(String(toneId));
}

export function isTone3000ToneFavoritePending(toneId: string | number): boolean {
  return pendingIds.has(String(toneId));
}

export function clearTone3000FavoritesCache(): void {
  generation += 1;
  inFlightLoad = null;
  pendingOverrides = null;
  favoriteIds.clear();
  pendingIds.clear();
  loadedAt = null;
  loadedUsername = "";
  try {
    storage()?.removeItem(STORAGE_KEY);
  } catch {
    // Nothing to forget.
  }
  emitChanged();
}

/**
 * Merges a page of `/tones/favorited` already fetched by a Favourites tab so we never ask
 * Tone3000 twice for the same list. When the entire list fits on page 1, marks the cache fresh.
 */
export function recordTone3000FavoritePage(
  tones: readonly Tone3000Tone[],
  page: number,
  totalPages: number,
  now = Date.now(),
): void {
  if (!isTone3000SignedIn()) {
    return;
  }
  const username = getTone3000SignedInUsername();
  let changed = false;

  if (page <= 1 && totalPages <= 1) {
    const nextIds = new Set(tones.map((tone) => String(tone.id)));
    if (nextIds.size !== favoriteIds.size || Array.from(nextIds).some((id) => !favoriteIds.has(id))) {
      favoriteIds.clear();
      nextIds.forEach((id) => favoriteIds.add(id));
      changed = true;
    }
    loadedAt = now;
    loadedUsername = username;
    saveToStorage();
  } else {
    for (const tone of tones) {
      const id = String(tone.id);
      if (!favoriteIds.has(id)) {
        favoriteIds.add(id);
        changed = true;
      }
    }
    if (loadedAt !== null && loadedUsername === username) {
      saveToStorage();
    }
  }

  if (changed) {
    emitChanged();
  }
}

/**
 * Loads the signed-in user's favourite tone IDs if not already cached within the hour.
 * Does nothing when the user is signed out.
 */
export async function ensureTone3000FavoritesLoaded(options: { force?: boolean } = {}): Promise<void> {
  if (!isTone3000SignedIn()) {
    if (favoriteIds.size || loadedAt !== null) {
      clearTone3000FavoritesCache();
    }
    return;
  }

  const username = getTone3000SignedInUsername();
  if (!options.force) {
    if (loadedAt !== null && loadedUsername === username && isTone3000ResultsFresh({ fetchedAt: loadedAt })) {
      return;
    }
    if (loadedAt === null && hydrateFromStorage()) {
      emitChanged();
      return;
    }
  }

  if (inFlightLoad && !options.force) {
    return inFlightLoad;
  }

  const loadGeneration = generation;
  const overrides = new Map<string, boolean>();
  pendingOverrides = overrides;

  const promise = (async () => {
    const collected = new Set<string>();
    try {
      for (let page = 1; page <= MAX_FAVORITES_PAGES; page += 1) {
        const params = new URLSearchParams({
          page: String(page),
          page_size: String(FAVORITES_PAGE_SIZE),
        });
        const response = await tone3000AuthenticatedFetch(buildTone3000FavoritesUrl(params));
        if (loadGeneration !== generation || !isTone3000SignedIn()) {
          return;
        }
        if (!response.ok) {
          throw new Error(tr("common.http", { status: response.status }));
        }
        const payload = await response.json();
        if (loadGeneration !== generation || !isTone3000SignedIn()) {
          return;
        }
        const tones = extractTone3000Tones(payload);
        let added = 0;
        for (const tone of tones) {
          const id = String(tone.id);
          if (!collected.has(id)) {
            collected.add(id);
            added += 1;
          }
        }
        const rawPagination = (payload && typeof payload === "object" ? payload : undefined) as Tone3000PaginatedLike | undefined;
        const reportsPages = Boolean(rawPagination) && [
          rawPagination?.total_pages,
          rawPagination?.totalPages,
          rawPagination?.pages,
          rawPagination?.total,
          rawPagination?.total_count,
          rawPagination?.count,
        ].some((value) => typeof value === "number");
        const pagination = parseTone3000Pagination(rawPagination, page, FAVORITES_PAGE_SIZE);
        const lastPage = reportsPages ? page >= pagination.totalPages : tones.length < FAVORITES_PAGE_SIZE;
        if (added === 0 || lastPage) {
          break;
        }
      }

      if (loadGeneration !== generation || !isTone3000SignedIn()) {
        return;
      }

      for (const [id, fav] of overrides) {
        if (fav) {
          collected.add(id);
        } else {
          collected.delete(id);
        }
      }

      favoriteIds.clear();
      collected.forEach((id) => favoriteIds.add(id));
      loadedAt = Date.now();
      loadedUsername = getTone3000SignedInUsername();
      saveToStorage();
      emitChanged();
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      appendLog(`tone3000 favourites sync failed: ${message}`);
    }
  })().finally(() => {
    if (inFlightLoad === promise) {
      inFlightLoad = null;
    }
    if (pendingOverrides === overrides) {
      pendingOverrides = null;
    }
  });

  inFlightLoad = promise;
  return promise;
}

function adjustFavoritesCount(tone: Tone3000Tone, delta: number): void {
  if (typeof tone.favorites_count === "number" && Number.isFinite(tone.favorites_count)) {
    tone.favorites_count = Math.max(0, tone.favorites_count + delta);
  }
}

/**
 * Toggles the signed-in user's favourite status for `tone` via PUT/DELETE `/tones/{id}/favorite`.
 * Applies optimistically and rolls back if the request fails.
 */
export async function toggleTone3000ToneFavorite(tone: Tone3000Tone): Promise<boolean> {
  const toneId = String(tone.id);
  if (!isTone3000SignedIn()) {
    return false;
  }
  if (pendingIds.has(toneId)) {
    return favoriteIds.has(toneId);
  }

  const toggleGeneration = generation;
  const wasFavorite = favoriteIds.has(toneId);
  const nextFavorite = !wasFavorite;

  if (nextFavorite) {
    favoriteIds.add(toneId);
  } else {
    favoriteIds.delete(toneId);
  }
  pendingOverrides?.set(toneId, nextFavorite);
  adjustFavoritesCount(tone, nextFavorite ? 1 : -1);
  pendingIds.add(toneId);
  emitChanged();

  try {
    const response = await tone3000AuthenticatedFetch(buildTone3000FavoriteUrl(toneId), {
      method: nextFavorite ? "PUT" : "DELETE",
    });
    if (!response.ok) {
      const detail = await response.text().catch(() => "");
      throw new Error(tr("tone3000.http", { status: response.status, value: detail ? ` - ${detail}` : "" }));
    }
    if (toggleGeneration === generation && isTone3000SignedIn()) {
      if (loadedAt !== null) {
        saveToStorage();
      }
      clearTone3000FavoritesResultsCache();
    }
    return nextFavorite;
  } catch (error) {
    if (toggleGeneration === generation) {
      if (wasFavorite) {
        favoriteIds.add(toneId);
      } else {
        favoriteIds.delete(toneId);
      }
      pendingOverrides?.set(toneId, wasFavorite);
      adjustFavoritesCount(tone, nextFavorite ? -1 : 1);
    }
    const message = error instanceof Error ? error.message : String(error);
    appendLog(`tone3000 favourite toggle failed (${toneId}): ${message}`);
    showNotification(
      nextFavorite ? tr("tone3000.couldNotFavouriteTone") : tr("tone3000.couldNotRemoveFavourite"),
      tone.title?.trim() || "Tone3000",
    );
    return wasFavorite;
  } finally {
    pendingIds.delete(toneId);
    emitChanged();
  }
}

subscribeTone3000OAuthStatus((payload) => {
  if (payload.status === "disconnected" || payload.status === "expired") {
    clearTone3000FavoritesCache();
    clearTone3000FavoritesResultsCache();
  } else if (payload.status === "connected") {
    if (loadedUsername !== getTone3000SignedInUsername()) {
      clearTone3000FavoritesCache();
    }
    emitChanged();
  }
});
