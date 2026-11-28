import { beforeEach, describe, expect, it } from "vitest";
import {
  TONE3000_SUGGESTION_GEARS,
  clearTone3000DiscoverCache,
  describeTone3000Contents,
  describeTone3000Gear,
  describeTone3000GearPlural,
  formatTone3000CompactCount,
  getCachedTone3000Discover,
  getTone3000CreatorLabel,
  isLoadableTone3000Tone,
  orderTone3000Suggestions,
  pickTone3000SuggestionGear,
  safeTone3000PictureUrl,
  storeTone3000Discover,
} from "../ts/tone3000DiscoverModel.js";
import type { Tone3000DiscoverData } from "../ts/tone3000DiscoverModel.js";
import { TONE3000_RESULTS_MAX_AGE_MS, tone3000ResultsKey } from "../ts/tone3000BrowserCache.js";
import { buildTone3000TrendingUrl, buildTone3000UsersUrl } from "../ts/tone3000Api.js";
import type { Tone3000Tone } from "../ts/tone3000ApiTypes.js";

const NOW = 1_800_000_000_000;

const tone = (id: number, overrides: Partial<Tone3000Tone> = {}): Tone3000Tone => ({ id, title: `Tone ${id}`, ...overrides });

const discover = (overrides: Partial<Tone3000DiscoverData> = {}): Tone3000DiscoverData => ({
  trending: [tone(1)],
  creators: [{ id: "a", username: "amalgamaudio", downloads_count: 537_000, tones_count: 8 }],
  suggestionGear: "cab",
  suggestions: [tone(2, { gear: "cab", format: "ir" })],
  fetchedAt: NOW,
  ...overrides,
});

beforeEach(() => {
  clearTone3000DiscoverCache();
});

describe("Discover cache", () => {
  it("serves what was fetched within the hour and nothing after it", () => {
    storeTone3000Discover(discover());
    expect(getCachedTone3000Discover(NOW + 59 * 60_000)?.trending[0].id).toBe(1);
    expect(getCachedTone3000Discover(NOW + TONE3000_RESULTS_MAX_AGE_MS)).toBeNull();
  });

  it("survives a restart through localStorage", () => {
    storeTone3000Discover(discover());
    const saved = localStorage.getItem("guitarfx.tone3000Discover.v1");
    clearTone3000DiscoverCache();
    expect(getCachedTone3000Discover(NOW)).toBeNull();
    localStorage.setItem("guitarfx.tone3000Discover.v1", saved ?? "");
    expect(getCachedTone3000Discover(NOW)?.creators[0].username).toBe("amalgamaudio");
  });

  it("ignores a stored entry of the wrong shape", () => {
    localStorage.setItem("guitarfx.tone3000Discover.v1", JSON.stringify({ trending: "no", fetchedAt: NOW }));
    expect(getCachedTone3000Discover(NOW)).toBeNull();
  });
});

describe("suggestions", () => {
  it("rotates the gear one step a day", () => {
    const first = pickTone3000SuggestionGear(new Date(Date.UTC(2026, 0, 1, 12)));
    const second = pickTone3000SuggestionGear(new Date(Date.UTC(2026, 0, 2, 12)));
    expect(TONE3000_SUGGESTION_GEARS).toContain(first);
    expect(second).not.toBe(first);
    expect(pickTone3000SuggestionGear(new Date(Date.UTC(2026, 0, 1 + TONE3000_SUGGESTION_GEARS.length, 12)))).toBe(first);
  });

  it("puts tones not in the library first and leaves out the trending ones", () => {
    const ordered = orderTone3000Suggestions(
      [tone(1), tone(2), tone(3), tone(4)],
      (candidate) => candidate.id === 2,
      [tone(3)],
    );
    expect(ordered.map((candidate) => candidate.id)).toEqual([1, 4, 2]);
  });
});

describe("labels", () => {
  it("describes what a tone holds", () => {
    expect(describeTone3000Contents(tone(1, { models_count: 1, a2_models_count: 1 }))).toBe("1 model · A2");
    expect(describeTone3000Contents(tone(1, { models_count: 12, a1_models_count: 12 }))).toBe("12 models · A1");
    expect(describeTone3000Contents(tone(1, { gear: "cab", format: "ir", models_count: 3, irs_count: 3 }))).toBe("3 IRs");
  });

  it("names gear for people", () => {
    expect(describeTone3000Gear("amp-cab")).toBe("Full rig");
    expect(describeTone3000Gear("outboard")).toBe("Preamp");
    expect(describeTone3000Gear("weird")).toBe("Weird");
    expect(describeTone3000GearPlural("cab")).toBe("cab IRs");
    expect(describeTone3000GearPlural("pedal")).toBe("pedals");
  });

  it("formats counts compactly", () => {
    expect(formatTone3000CompactCount(2310)).toBe("2.3K");
    expect(formatTone3000CompactCount(192_360)).toBe("192K");
    expect(formatTone3000CompactCount(1_200_000)).toBe("1.2M");
    expect(formatTone3000CompactCount(undefined)).toBe("0");
  });

  it("prefers a creator's display name", () => {
    expect(getTone3000CreatorLabel({ username: "amalgamaudio", display_name: "AmalgamAudio" })).toBe("AmalgamAudio");
    expect(getTone3000CreatorLabel({ username: "@flaviospanker", display_name: null })).toBe("flaviospanker");
    expect(getTone3000CreatorLabel(undefined)).toBe("community");
  });

  it("leaves out tones the app cannot load and pictures that are not http(s)", () => {
    expect(isLoadableTone3000Tone(tone(1, { format: "nam" }))).toBe(true);
    expect(isLoadableTone3000Tone(tone(1, { format: "ir" }))).toBe(true);
    expect(isLoadableTone3000Tone(tone(1))).toBe(true);
    expect(isLoadableTone3000Tone(tone(1, { format: "aida-x" }))).toBe(false);
    expect(safeTone3000PictureUrl("https://assets.tone3000.com/a.jpg")).toBe("https://assets.tone3000.com/a.jpg");
    expect(safeTone3000PictureUrl("javascript:alert(1)")).toBeNull();
    expect(safeTone3000PictureUrl(null)).toBeNull();
  });
});

describe("requests", () => {
  it("builds the trending and creators URLs", () => {
    expect(buildTone3000TrendingUrl()).toMatch(/\/tones\/trending$/);
    expect(buildTone3000TrendingUrl("cab")).toMatch(/\/tones\/trending\?gear=cab$/);
    expect(buildTone3000UsersUrl()).toMatch(/\/users\?sort=downloads&page=1&page_size=10$/);
  });

  it("keeps a creator's search apart from the category's", () => {
    const base = { mode: "search" as const, categoryId: "amp", query: "", sort: "popular", page: 1 };
    expect(tone3000ResultsKey({ ...base, creator: "AmalgamAudio" })).toBe(tone3000ResultsKey({ ...base, categoryId: "cab", creator: "amalgamaudio" }));
    expect(tone3000ResultsKey({ ...base, creator: "amalgamaudio" })).not.toBe(tone3000ResultsKey(base));
  });
});
