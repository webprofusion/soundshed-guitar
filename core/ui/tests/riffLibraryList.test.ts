// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import {
  bindRiffLibraryToolbar,
  collectRiffTagCounts,
  matchesRiffFilter,
  renderRiffCard,
  renderRiffLibraryListDom,
  toggleRiffTag,
} from "../ts/riffLibraryList.js";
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

describe("riffLibraryList tag filtering", () => {
  const sampleRiffs: RiffEntry[] = [
    makeRiff({ id: "1", title: "Drop D Chug", categories: ["Metal", "Rhythm"], tags: ["drop d", "metal", "verse"], favorite: true }),
    makeRiff({ id: "2", title: "Clean Arpeggio", categories: ["Clean"], tags: ["intro", "arpeggio"] }),
    makeRiff({ id: "3", title: "Melodic Lead", categories: ["Metal", "Lead"], tags: ["solo", "drop d"] }),
  ];

  beforeEach(() => {
    document.body.innerHTML = `
      <span id="riff-library-count"></span>
      <input type="text" id="riff-library-search" />
      <button id="riff-library-tags-btn" type="button">
        <span>Tags</span>
        <span class="models-count-badge" hidden></span>
      </button>
      <div id="riff-filter-group">
        <button type="button" class="riff-filter-pill active" data-riff-filter="all">All</button>
        <button type="button" class="riff-filter-pill" data-riff-filter="favorites">Favourites</button>
        <button type="button" class="riff-filter-pill" data-riff-filter="unused">Unused</button>
      </div>
      <input type="checkbox" id="riff-library-use-preset" />
      <div id="riff-library-chips" hidden></div>
      <div id="riff-library-list"></div>
    `;
  });

  it("aggregates categories and tags case-insensitively without double-counting within a riff", () => {
    const counts = collectRiffTagCounts(sampleRiffs);
    expect(counts).toEqual([
      { tag: "arpeggio", count: 1 },
      { tag: "Clean", count: 1 },
      { tag: "drop d", count: 2 },
      { tag: "intro", count: 1 },
      { tag: "Lead", count: 1 },
      { tag: "Metal", count: 2 },
      { tag: "Rhythm", count: 1 },
      { tag: "solo", count: 1 },
      { tag: "verse", count: 1 },
    ]);
  });

  it("filters riffs using multi-tag AND semantics across categories and tags", () => {
    expect(sampleRiffs.filter((r) => matchesRiffFilter(r, "all", "", ["metal"])).map((r) => r.id)).toEqual(["1", "3"]);
    expect(sampleRiffs.filter((r) => matchesRiffFilter(r, "all", "", ["metal", "solo"])).map((r) => r.id)).toEqual(["3"]);
    expect(sampleRiffs.filter((r) => matchesRiffFilter(r, "favorites", "", ["drop d"])).map((r) => r.id)).toEqual(["1"]);
    expect(sampleRiffs.filter((r) => matchesRiffFilter(r, "all", "chug", ["drop d"])).map((r) => r.id)).toEqual(["1"]);
    expect(sampleRiffs.filter((r) => matchesRiffFilter(r, "all", "", ["clean", "metal"])).map((r) => r.id)).toEqual([]);
  });

  it("opens the searchable Tags popover, renders active filter chips, and supports removing or clearing tags", () => {
    let selectedTags: string[] = [];
    const draw = () => {
      renderRiffLibraryListDom({
        riffs: sampleRiffs,
        filterMode: "all",
        searchQuery: "",
        selectedTags,
        activePreviewTakeId: "",
        looperOn: false,
      });
    };

    bindRiffLibraryToolbar({
      onRefresh: () => {},
      onImportFile: () => {},
      onSearch: () => {},
      onFilter: () => {},
      onToggleTag: (tag) => {
        selectedTags = toggleRiffTag(selectedTags, tag);
        draw();
      },
      onClearTags: () => {
        selectedTags = [];
        draw();
      },
      getRiffs: () => sampleRiffs,
      getSelectedTags: () => selectedTags,
    });
    draw();

    const tagsBtn = document.getElementById("riff-library-tags-btn") as HTMLButtonElement;
    const tagsCount = document.querySelector("#riff-library-tags-btn .models-count-badge") as HTMLElement;
    const chipsEl = document.getElementById("riff-library-chips") as HTMLElement;
    const countEl = document.getElementById("riff-library-count") as HTMLElement;

    expect(tagsCount.hidden).toBe(true);
    expect(chipsEl.hidden).toBe(true);
    expect(countEl.textContent).toBe("3 riffs");

    tagsBtn.click();
    const popoverSearch = document.querySelector<HTMLInputElement>(".models-popover-search")!;
    expect(popoverSearch).not.toBeNull();
    expect(document.querySelector("[data-popover='manage']")).toBeNull();

    popoverSearch.value = "drop";
    popoverSearch.dispatchEvent(new Event("input", { bubbles: true }));
    const dropItem = document.querySelector<HTMLButtonElement>(".models-popover-list [data-tag='drop d']")!;
    expect(dropItem).not.toBeNull();
    dropItem.click();

    expect(selectedTags).toEqual(["drop d"]);
    expect(tagsCount.hidden).toBe(false);
    expect(tagsCount.textContent).toBe("1");
    expect(chipsEl.hidden).toBe(false);
    expect(countEl.textContent).toBe("2 of 3");
    expect(document.querySelectorAll("#riff-library-list .riff-card").length).toBe(2);
    expect(document.querySelector(".riff-tag-chip[data-riff-tag='drop d']")?.classList.contains("is-active")).toBe(true);

    popoverSearch.value = "solo";
    popoverSearch.dispatchEvent(new Event("input", { bubbles: true }));
    document.querySelector<HTMLButtonElement>(".models-popover-list [data-tag='solo']")!.click();
    expect(selectedTags).toEqual(["drop d", "solo"]);
    expect(tagsCount.textContent).toBe("2");
    expect(countEl.textContent).toBe("1 of 3");

    document.querySelector<HTMLButtonElement>("#riff-library-chips [data-chip='tag:solo']")!.click();
    expect(selectedTags).toEqual(["drop d"]);
    expect(countEl.textContent).toBe("2 of 3");

    document.querySelector<HTMLButtonElement>("#riff-library-chips [data-chip='all']")!.click();
    expect(selectedTags).toEqual([]);
    expect(chipsEl.hidden).toBe(true);
    expect(tagsCount.hidden).toBe(true);
    expect(countEl.textContent).toBe("3 riffs");
  });
});
