import { beforeEach, describe, expect, it, vi } from "vitest";
import type * as SearchModule from "../ts/jam/search";
import type { JamVideoSummary } from "../ts/types";

const { fetchBackingTracks } = vi.hoisted(() => ({ fetchBackingTracks: vi.fn<(query: string, apiKey: string) => Promise<JamVideoSummary[]>>() }));
vi.mock("../ts/bridge.js", () => ({ postMessage: vi.fn(), setAppSetting: vi.fn() }));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));
vi.mock("../ts/buildFlags.js", () => ({ isJamEnabled: () => true }));
vi.mock("../ts/featureFlags.js", () => ({
  FEATURE_FLAGS_CHANGED_EVENT: "featureFlagsChanged",
  Features: { Jam: "jam" },
  isFeatureEnabled: () => true,
  isJamExperienceEnabled: () => true,
}));
vi.mock("../ts/riffLibrary.js", () => ({ renderRiffLibraryPanel: vi.fn() }));
vi.mock("../ts/practiceTool.js", () => ({ renderPracticeToolPanel: vi.fn() }));
vi.mock("../ts/jam/player.js", () => ({ openPlayer: vi.fn(), renderFloatingPlayer: vi.fn(), toggleFavorite: vi.fn() }));
vi.mock("../ts/scaleGuide/panel.js", () => ({ renderScaleGuidePanel: vi.fn() }));
vi.mock("../ts/jam/search.js", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), fetchBackingTracks }));

function video(id: string): JamVideoSummary {
  return { videoId: id, title: id, channelTitle: "c", thumbnailUrl: "" };
}

function deferred<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => { resolve = r; });
  return { promise, resolve };
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

// The panel binds its input once per module, so each test starts from a fresh copy.
async function loadJam(appSettings: Record<string, unknown>) {
  vi.resetModules();
  document.body.innerHTML = `<input id="jam-search-input"><button id="jam-search-button"></button>
    <div id="jam-results"></div>`;
  const { uiState } = await import("../ts/state.js");
  uiState.appSettings = { "jam.youtubeApiKey": "key", ...appSettings } as never;
  const { initializeJamPanel, handleJamPanelActivated } = await import("../ts/jam.js");
  const { JamSearchError } = await import("../ts/jam/search.js");
  initializeJamPanel();
  handleJamPanelActivated();
  return { uiState, JamSearchError };
}

function search(query: string): void {
  const input = document.getElementById("jam-search-input") as HTMLInputElement;
  input.value = query;
  input.dispatchEvent(new Event("input"));
  input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
}

/** The videos on the page, in order. */
function shown(): (string | undefined)[] {
  return [...document.querySelectorAll<HTMLElement>("#jam-results .jam-result-card")].map((card) => card.dataset.videoId);
}

beforeEach(() => {
  fetchBackingTracks.mockReset();
});

describe("jam search", () => {
  it("caches the results under the query that was searched, not what the box says now", async () => {
    const { uiState } = await loadJam({});
    const blues = deferred<JamVideoSummary[]>();
    fetchBackingTracks.mockReturnValueOnce(blues.promise);

    search("blues");
    const input = document.getElementById("jam-search-input") as HTMLInputElement;
    input.value = "blues slow";
    input.dispatchEvent(new Event("input"));
    blues.resolve([video("b1")]);
    await flush();

    const cache = uiState.appSettings?.["jam.searchCache"] as { query: string; normalizedQuery: string } | undefined;
    expect(cache?.query).toBe("blues");
    expect(cache?.normalizedQuery).toBe("blues backing track");
  });

  it("keeps a cache hit over an older reply that lands after it", async () => {
    const { uiState } = await loadJam({
      "jam.searchCache": { query: "blues", normalizedQuery: "blues backing track", results: [video("cached")] },
    });
    const rock = deferred<JamVideoSummary[]>();
    fetchBackingTracks.mockReturnValueOnce(rock.promise);

    search("rock");
    search("blues");
    expect(uiState.jam?.results.map((r) => r.videoId)).toEqual(["cached"]);

    rock.resolve([video("r1")]);
    await flush();
    expect(uiState.jam?.results.map((r) => r.videoId)).toEqual(["cached"]);
  });

  it("does not search until asked, and offers ready-made searches to press", async () => {
    await loadJam({});
    await flush();
    expect(fetchBackingTracks).not.toHaveBeenCalled();
    const words = [...document.querySelectorAll<HTMLButtonElement>("#jam-results .jam-start-word")];
    expect(words.length).toBeGreaterThan(2);

    fetchBackingTracks.mockResolvedValueOnce([video("a1")]);
    words[0].click();
    await flush();
    expect(fetchBackingTracks).toHaveBeenCalledTimes(1);
    expect(fetchBackingTracks.mock.calls[0][0]).toBe(`${words[0].textContent} backing track`);
    expect((document.getElementById("jam-search-input") as HTMLInputElement).value).toBe(words[0].textContent);
    expect(document.querySelector("#jam-results .jam-result-card")).not.toBeNull();
  });

  it("opens on the favourites when there are some, without searching", async () => {
    const { uiState } = await loadJam({ "jam.favorites": [video("f1")] });
    await flush();
    expect(fetchBackingTracks).not.toHaveBeenCalled();
    expect(uiState.jam?.results).toEqual([]);
    expect(shown()).toEqual(["f1"]);
    expect(document.querySelector("#jam-results h3")?.textContent).toBe("Favourites");
  });

  it("shows one list: a search takes the favourites' place, and emptying the field brings them back", async () => {
    await loadJam({ "jam.favorites": [video("f1")] });
    fetchBackingTracks.mockResolvedValueOnce([video("b1"), video("b2")]);
    search("blues");
    await flush();
    expect(shown()).toEqual(["b1", "b2"]);

    const input = document.getElementById("jam-search-input") as HTMLInputElement;
    input.value = "";
    input.dispatchEvent(new Event("input"));
    expect(shown()).toEqual(["f1"]);
  });

  it("keeps the favourites under a search that failed", async () => {
    await loadJam({ "jam.favorites": [video("f1")] });
    fetchBackingTracks.mockResolvedValueOnce([]);
    search("zzz");
    await flush();
    expect(document.querySelector("#jam-results [role='alert']")?.textContent).toBe("No matching backing tracks found.");
    expect(shown()).toEqual(["f1"]);
  });

  it("goes back to the ready-made searches when the box is emptied, and drops a late answer", async () => {
    await loadJam({});
    const blues = deferred<JamVideoSummary[]>();
    fetchBackingTracks.mockReturnValueOnce(blues.promise);
    search("blues");
    search("  ");
    expect(document.querySelector("#jam-results .jam-start-word")).not.toBeNull();
    blues.resolve([video("b1")]);
    await flush();
    expect(document.querySelector("#jam-results .jam-result-card")).toBeNull();
  });

  it("shows a failure once, in the page, in plain words", async () => {
    const { JamSearchError } = await loadJam({});
    fetchBackingTracks.mockRejectedValueOnce(new JamSearchError("Busy.", "403 Quota exceeded for project_number:123"));
    search("blues");
    await flush();
    expect(document.getElementById("jam-results")?.textContent).toBe("Busy.");

    fetchBackingTracks.mockRejectedValueOnce(new TypeError("x is undefined"));
    search("rock");
    await flush();
    expect(document.getElementById("jam-results")?.textContent).toBe("The search did not work. Check your connection and try again.");
  });
});

describe("a refused search", () => {
  const QUOTA = { error: { message: "Quota exceeded for quota metric 'Search Queries' of project_number:1", errors: [{ reason: "quotaExceeded" }] } };

  it.each([
    [403, QUOTA, true],
    [429, null, true],
    [403, { error: { message: "Requests from this referrer are blocked." } }, false],
    [500, "nonsense", false],
  ])("status %i says %#", async (status, payload, busy) => {
    const { describeFetchError } = await vi.importActual<typeof SearchModule>("../ts/jam/search");
    const error = describeFetchError(status, payload);
    expect(error.message).toBe(busy
      ? "Backing track search is busy. Try again tomorrow, or open a file in the Practice Tool."
      : "The search did not work. Check your connection and try again.");
    expect(error.message).not.toContain("project_number");
    expect(error.detail).toContain(String(status));
  });
});
