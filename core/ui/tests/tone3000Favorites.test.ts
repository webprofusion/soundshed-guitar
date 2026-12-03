import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { uiState } from "../ts/state.js";
import { onTone3000OAuthStatus } from "../ts/tone3000.js";
import type { Tone3000Tone } from "../ts/tone3000ApiTypes.js";
import {
  clearTone3000ResultsCache,
  getCachedTone3000Results,
  storeTone3000Results,
} from "../ts/tone3000BrowserCache.js";
import {
  clearTone3000FavoritesCache,
  ensureTone3000FavoritesLoaded,
  isTone3000ToneFavorited,
  recordTone3000FavoritePage,
  toggleTone3000ToneFavorite,
} from "../ts/tone3000Favorites.js";

function makeJsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => (typeof body === "string" ? body : JSON.stringify(body)),
    headers: new Headers(),
  } as Response;
}

describe("tone3000Favorites", () => {
  const originalFetch = globalThis.fetch;

  beforeEach(() => {
    clearTone3000FavoritesCache();
    clearTone3000ResultsCache();
    uiState.appSettings = {
      ...uiState.appSettings,
      "tone3000.oauthAccessToken": "oauth-token-abc",
      "tone3000.oauthExpiresAt": Date.now() + 600_000,
      "tone3000.oauthUsername": "alice",
    };
  });

  afterEach(() => {
    vi.restoreAllMocks();
    globalThis.fetch = originalFetch;
    clearTone3000FavoritesCache();
    clearTone3000ResultsCache();
    delete uiState.appSettings["tone3000.oauthAccessToken"];
    delete uiState.appSettings["tone3000.oauthRefreshToken"];
    delete uiState.appSettings["tone3000.oauthExpiresAt"];
    delete uiState.appSettings["tone3000.oauthUsername"];
  });

  it("does not query Tone3000 when signed out", async () => {
    delete uiState.appSettings["tone3000.oauthAccessToken"];
    const fetchMock = vi.fn();
    globalThis.fetch = fetchMock as typeof fetch;

    await ensureTone3000FavoritesLoaded();

    expect(fetchMock).not.toHaveBeenCalled();
    expect(isTone3000ToneFavorited("10")).toBe(false);
  });

  it("loads paginated favourites with OAuth Bearer and reuses the cache on repeat calls", async () => {
    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes("page=1")) {
        return makeJsonResponse({
          data: [{ id: 101, title: "Amp A" }, { id: 102, title: "Amp B" }],
          page: 1,
          total: 3,
          total_pages: 2,
        });
      }
      if (url.includes("page=2")) {
        return makeJsonResponse({
          data: [{ id: 103, title: "Cab C" }],
          page: 2,
          total: 3,
          total_pages: 2,
        });
      }
      throw new Error(`Unexpected URL: ${url}`);
    });
    globalThis.fetch = fetchMock as typeof fetch;

    await ensureTone3000FavoritesLoaded();
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(isTone3000ToneFavorited(101)).toBe(true);
    expect(isTone3000ToneFavorited("102")).toBe(true);
    expect(isTone3000ToneFavorited(103)).toBe(true);
    expect(isTone3000ToneFavorited("999")).toBe(false);

    // Second call hits cache with zero requests.
    await ensureTone3000FavoritesLoaded();
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(String(fetchMock.mock.calls[0]?.[0])).toContain("https://www.tone3000.com/api/v1/tones/favorited?");
  });

  it("toggles favourite via PUT and DELETE directly on the official API and invalidates only favourites result cache", async () => {
    const fetchMock = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === "PUT") {
        return makeJsonResponse({ id: "42" }, 200);
      }
      if (init?.method === "DELETE") {
        return makeJsonResponse("", 204);
      }
      throw new Error(`Unexpected method: ${init?.method}`);
    });
    globalThis.fetch = fetchMock as typeof fetch;

    const searchReq = { mode: "search" as const, categoryId: "amp", query: "jcm", sort: "popular", page: 1 };
    const favReq = { mode: "favorites" as const, categoryId: "amp", query: "", sort: "popular", page: 1 };
    storeTone3000Results({ request: searchReq, tones: [], page: 1, totalPages: 1, fetchedAt: Date.now() });
    storeTone3000Results({ request: favReq, tones: [], page: 1, totalPages: 1, fetchedAt: Date.now() });

    const tone: Tone3000Tone = { id: 42, title: "JCM800", favorites_count: 5 };

    const added = await toggleTone3000ToneFavorite(tone);
    expect(added).toBe(true);
    expect(isTone3000ToneFavorited(42)).toBe(true);
    expect(tone.favorites_count).toBe(6);
    expect(String(fetchMock.mock.calls[0]?.[0])).toBe("https://www.tone3000.com/api/v1/tones/42/favorite");
    expect((fetchMock.mock.calls[0]?.[1] as RequestInit)?.method).toBe("PUT");
    expect(new Headers((fetchMock.mock.calls[0]?.[1] as RequestInit)?.headers).get("authorization")).toBe("Bearer oauth-token-abc");
    expect(getCachedTone3000Results(favReq)).toBeNull();
    expect(getCachedTone3000Results(searchReq)).not.toBeNull();

    const removed = await toggleTone3000ToneFavorite(tone);
    expect(removed).toBe(false);
    expect(isTone3000ToneFavorited(42)).toBe(false);
    expect(tone.favorites_count).toBe(5);
    expect((fetchMock.mock.calls[1]?.[1] as RequestInit)?.method).toBe("DELETE");
  });

  it("rolls back optimistic state when the API request fails", async () => {
    globalThis.fetch = vi.fn(async () => makeJsonResponse("Server error", 500)) as typeof fetch;
    const tone: Tone3000Tone = { id: 77, title: "Twin", favorites_count: 10 };

    const result = await toggleTone3000ToneFavorite(tone);
    expect(result).toBe(false);
    expect(isTone3000ToneFavorited(77)).toBe(false);
    expect(tone.favorites_count).toBe(10);
  });

  it("hydrates the cache from a single-page Favourites tab fetch and clears on sign-out", async () => {
    const fetchMock = vi.fn();
    globalThis.fetch = fetchMock as typeof fetch;

    recordTone3000FavoritePage([{ id: 55, title: "Plexi" }], 1, 1);
    expect(isTone3000ToneFavorited(55)).toBe(true);

    // Already fresh: should not issue a network request.
    await ensureTone3000FavoritesLoaded();
    expect(fetchMock).not.toHaveBeenCalled();

    delete uiState.appSettings["tone3000.oauthAccessToken"];
    onTone3000OAuthStatus({ status: "disconnected" });
    expect(isTone3000ToneFavorited(55)).toBe(false);
  });
});
