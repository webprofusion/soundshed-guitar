import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { uiState } from "../ts/state.js";
import {
  applySharedTone3000Settings,
  downloadTone3000ResourceByReference,
  isTone3000SignedIn,
  subscribeTone3000OAuthStatus,
  tone3000AuthenticatedFetch,
} from "../ts/tone3000.js";

describe("downloadTone3000ResourceByReference", () => {
  const originalFetch = globalThis.fetch;

  beforeEach(() => {
    uiState.appSettings = {
      ...uiState.appSettings,
      "tone3000.useSoundshedToneSearchApi": true,
    };
  });

  afterEach(() => {
    vi.restoreAllMocks();
    globalThis.fetch = originalFetch;
  });

  it("resolves a known model id without forcing an architecture filter", async () => {
    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const url = typeof input === "string" ? input : input.toString();

      if (url.includes("/models") && !url.includes("/models/known-a1-model")) {
        return {
          ok: true,
          status: 200,
          json: async () => ({
            models: [
              { id: "known-a1-model", model_url: "https://www.tone3000.com/api/v1/models/known-a1-model" },
            ],
          }),
          text: async () => "",
          headers: new Headers(),
        } as Response;
      }

      if (url.includes("/models/known-a1-model")) {
        return {
          ok: true,
          status: 200,
          arrayBuffer: async () => new Uint8Array([1, 2, 3]).buffer,
          headers: new Headers({ "content-type": "application/octet-stream" }),
          text: async () => "",
        } as Response;
      }

      throw new Error(`Unexpected fetch URL: ${url}`);
    });

    globalThis.fetch = fetchMock as typeof fetch;

    await downloadTone3000ResourceByReference({ toneId: "tone-123", modelId: "known-a1-model" });

    expect(fetchMock).toHaveBeenCalledTimes(2);
    const modelLookupUrl = fetchMock.mock.calls[0]?.[0];
    expect(String(modelLookupUrl)).toContain("tone_id=tone-123");
    expect(String(modelLookupUrl)).not.toContain("architecture=");
  });
});

describe("Tone3000 OAuth routing", () => {
  const originalFetch = globalThis.fetch;

  afterEach(() => {
    vi.restoreAllMocks();
    globalThis.fetch = originalFetch;
    delete uiState.appSettings["tone3000.oauthAccessToken"];
    delete uiState.appSettings["tone3000.oauthRefreshToken"];
    delete uiState.appSettings["tone3000.oauthExpiresAt"];
    delete uiState.appSettings["tone3000.oauthUsername"];
  });

  it("routes public search through the Soundshed proxy and Favourites directly with OAuth Bearer", async () => {
    uiState.appSettings["tone3000.oauthAccessToken"] = "oauth-access-123";
    uiState.appSettings["tone3000.oauthExpiresAt"] = Date.now() + 600_000;

    const fetchMock = vi.fn(async () => ({
      ok: true,
      status: 200,
      json: async () => ({ data: [] }),
      text: async () => "",
      headers: new Headers(),
    } as Response));
    globalThis.fetch = fetchMock as typeof fetch;

    await tone3000AuthenticatedFetch("https://www.tone3000.com/api/v1/tones/search?page=1");
    await tone3000AuthenticatedFetch("https://www.tone3000.com/api/v1/tones/favorited?page=1");

    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(String(fetchMock.mock.calls[0]?.[0])).toContain("api-guitar.soundshed.com/v1/resourcesearch/tones/search");
    expect(String(fetchMock.mock.calls[1]?.[0])).toBe("https://www.tone3000.com/api/v1/tones/favorited?page=1");
    const favInit = fetchMock.mock.calls[1]?.[1] as RequestInit;
    expect(new Headers(favInit?.headers).get("authorization")).toBe("Bearer oauth-access-123");
  });
});

describe("applySharedTone3000Settings", () => {
  afterEach(() => {
    delete uiState.appSettings["tone3000.oauthAccessToken"];
    delete uiState.appSettings["tone3000.oauthRefreshToken"];
    delete uiState.appSettings["tone3000.oauthUsername"];
  });

  it("does not emit OAuth status when another instance changed an unrelated setting", () => {
    const listener = vi.fn();
    const unsub = subscribeTone3000OAuthStatus(listener);
    const previous = { "tone3000.oauthAccessToken": "tok-a", "tone3000.oauthUsername": "chris", theme: "dark" };
    uiState.appSettings = { ...previous, theme: "light" };

    applySharedTone3000Settings(previous);
    unsub();

    expect(listener).not.toHaveBeenCalled();
    expect(isTone3000SignedIn()).toBe(true);
  });

  it("emits connected when another instance signed in and disconnected when it signed out", () => {
    const listener = vi.fn();
    const unsub = subscribeTone3000OAuthStatus(listener);

    uiState.appSettings = { "tone3000.oauthAccessToken": "tok-b", "tone3000.oauthUsername": "chris" };
    applySharedTone3000Settings({});
    expect(listener).toHaveBeenLastCalledWith({ status: "connected", username: "chris" });

    const prev = { ...uiState.appSettings };
    uiState.appSettings = {};
    applySharedTone3000Settings(prev);
    expect(listener).toHaveBeenLastCalledWith({ status: "disconnected" });
    unsub();
  });
});
