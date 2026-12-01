import { describe, expect, it } from "vitest";
import { matchesRiffFilter, renderRiffCard } from "../ts/riffLibraryList.js";
import type { RiffEntry } from "../ts/types.js";

function makeRiff(overrides: Partial<RiffEntry> = {}): RiffEntry {
  return {
    id: "r1",
    title: "Drop D Chug",
    categories: [],
    tags: [],
    notes: "",
    favorite: false,
    used: false,
    preferredTakeId: "t1",
    takes: [
      {
        id: "t1",
        filePath: "C:/riffs/t1.wav",
        durationSec: 8,
        bars: 4,
        tempoBpm: 120,
        timeSigNum: 4,
        timeSigDen: 4,
        presetName: "Heavy American",
      },
    ],
    ...overrides,
  };
}

describe("riffLibraryList", () => {
  it("filters by mode and search query across title, tags, categories, notes, and preset", () => {
    const fav = makeRiff({ id: "r1", title: "Blues Turnaround", favorite: true, used: true, tags: ["shuffle"] });
    const unused = makeRiff({ id: "r2", title: "Clean Arpeggio", favorite: false, used: false, notes: "strat neck" });

    expect(matchesRiffFilter(fav, "all", "")).toBe(true);
    expect(matchesRiffFilter(fav, "favorites", "")).toBe(true);
    expect(matchesRiffFilter(unused, "favorites", "")).toBe(false);
    expect(matchesRiffFilter(fav, "unused", "")).toBe(false);
    expect(matchesRiffFilter(unused, "unused", "")).toBe(true);

    expect(matchesRiffFilter(fav, "all", "shuf")).toBe(true);
    expect(matchesRiffFilter(unused, "all", "strat")).toBe(true);
    expect(matchesRiffFilter(unused, "all", "heavy american")).toBe(true);
    expect(matchesRiffFilter(unused, "all", "metal")).toBe(false);
  });

  it("renders clean riff cards without empty category/tag placeholders and toggles playing + looper states", () => {
    const riff = makeRiff({ favorite: true, used: true, usedSongTitle: "Track 1" });
    const html = renderRiffCard(riff, "t1", true);

    expect(html).toContain("riff-card is-playing");
    expect(html).toContain("4 bars");
    expect(html).toContain("120 BPM");
    expect(html).toContain("Used · Track 1");
    expect(html).toContain("Heavy American");
    expect(html).toContain("riff-looper-btn");
    expect(html).toContain("riff-fav-active");
    expect(html).toContain("riff-used-active");
    expect(html).not.toContain("Categories:");
    expect(html).not.toContain("riff-card-tags");

    const idleNoLooper = renderRiffCard(makeRiff({ tags: ["djent"] }), "", false);
    expect(idleNoLooper).not.toContain("is-playing");
    expect(idleNoLooper).not.toContain("riff-looper-btn");
    expect(idleNoLooper).toContain("riff-tag-chip");
    expect(idleNoLooper).toContain("djent");
  });
});
