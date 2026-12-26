import { beforeEach, describe, expect, it } from "vitest";
import { uiState } from "../ts/state.js";
import { createDefaultPracticeToolEq } from "../ts/practiceTool/eq.js";
import type { PracticeToolTabSyncPoint } from "../ts/types.js";
import {
  buildPlaybackOrder,
  describeTarget,
  findSyncPoint,
  formatSyncTime,
  nextBarTarget,
  removeSyncPoint,
  sanitizeSyncPoints,
  setSyncPoint,
  shiftSyncPoints,
  slotForBarNearTick,
  sortSyncPoints,
  stepTarget,
  targetAt,
} from "../ts/practiceTool/tab/syncPoints.js";
import { parseYouTubeStartSeconds, parseYouTubeVideoId } from "../ts/practiceTool/tab/youtubeUrl.js";
import { capturePracticeToolProject, parsePracticeToolProject } from "../ts/practiceTool/projects.js";
import {
  getReferenceKey,
  loadBindingForReference,
  parseTabBinding,
  persistBindingForReference,
  setReferenceKind,
  setTabBinding,
  setYouTubeReference,
} from "../ts/practiceTool/tab/tabState.js";

/** Bars 0..4 where 1..2 repeat once: 0 1 2 1 2 3 4, each 960 ticks. */
const REPEATED = buildPlaybackOrder(
  [0, 1, 2, 1, 2, 3, 4].map((index, position) => ({ masterBar: { index }, start: position * 960 }))
);

function point(barIndex: number, barOccurence: number, millisecondOffset: number): PracticeToolTabSyncPoint {
  return { barIndex, barOccurence, barPosition: 0, millisecondOffset };
}

/** Notes on every beat of a bar, except bar 2, which is a rest. */
const notes = (barIndex: number): number[] => (barIndex === 2 ? [] : [0, 0.25, 0.5, 0.75]);

/** The same call with a bar's start, for what a point on beat 1 does. */
function setBarStart(order: typeof REPEATED, points: PracticeToolTabSyncPoint[], slot: { barIndex: number; occurrence: number }, ms: number): PracticeToolTabSyncPoint[] {
  return setSyncPoint(order, points, targetAt(slot, 0, notes), ms);
}

describe("playback order", () => {
  it("numbers each pass through a repeated bar", () => {
    expect(REPEATED.map((slot) => `${slot.barIndex}.${slot.occurrence}`)).toEqual(["0.0", "1.0", "2.0", "1.1", "2.1", "3.0", "4.0"]);
  });

  it("goes on a bar at a time in the order they play", () => {
    expect(nextBarTarget(REPEATED, targetAt({ barIndex: 0, occurrence: 0 }, 0.5, notes), notes)).toEqual({ barIndex: 1, occurrence: 0, barPosition: 0, note: 1 });
    expect(nextBarTarget(REPEATED, targetAt({ barIndex: 2, occurrence: 0 }, 0, notes), notes)).toMatchObject({ barIndex: 1, occurrence: 1 });
    const last = targetAt({ barIndex: 4, occurrence: 0 }, 0, notes);
    expect(nextBarTarget(REPEATED, last, notes)).toBe(last);
  });

  it("steps from note to note, over bars of rests and through repeats", () => {
    const at = (barIndex: number, occurrence: number, position: number) => targetAt({ barIndex, occurrence }, position, notes);
    expect(stepTarget(REPEATED, at(0, 0, 0), 1, notes)).toEqual({ barIndex: 0, occurrence: 0, barPosition: 0.25, note: 2 });
    expect(stepTarget(REPEATED, at(1, 0, 0.75), 1, notes)).toEqual({ barIndex: 1, occurrence: 1, barPosition: 0, note: 1 });
    expect(stepTarget(REPEATED, at(1, 1, 0), -1, notes)).toEqual({ barIndex: 1, occurrence: 0, barPosition: 0.75, note: 4 });
    // From a place that is not a note, to the one next to it.
    expect(stepTarget(REPEATED, at(0, 0, 0.3), -1, notes)).toMatchObject({ barPosition: 0.25 });
    expect(stepTarget(REPEATED, at(0, 0, 0), -1, notes)).toEqual(at(0, 0, 0));
    expect(stepTarget(REPEATED, at(4, 0, 0.75), 1, notes)).toEqual(at(4, 0, 0.75));
  });

  it("names a place by its note, its bar and its pass", () => {
    const text = (key: string, args: Record<string, string | number>): string => `${key.split(".")[1]}${JSON.stringify(Object.values(args))}`;
    expect(describeTarget(targetAt({ barIndex: 1, occurrence: 0 }, 0.5, notes), text)).toBe('noteOfBar[3,2,""]');
    expect(describeTarget(targetAt({ barIndex: 2, occurrence: 1 }, 0, notes), text)).toContain("bar[3,");
    expect(describeTarget(targetAt({ barIndex: 2, occurrence: 1 }, 0, notes), text)).toContain("2nd");
  });

  it("takes a clicked repeated bar as the pass nearest the cursor", () => {
    expect(slotForBarNearTick(REPEATED, 1, 0)).toMatchObject({ occurrence: 0 });
    expect(slotForBarNearTick(REPEATED, 1, 4000)).toMatchObject({ occurrence: 1 });
    expect(slotForBarNearTick(REPEATED, 7, 0)).toBeNull();
  });
});

describe("setBarStart", () => {
  it("adds a point and keeps the list in playback order", () => {
    let points = setBarStart(REPEATED, [], { barIndex: 3, occurrence: 0 }, 10_000);
    points = setBarStart(REPEATED, points, { barIndex: 1, occurrence: 1 }, 6_000);
    points = setBarStart(REPEATED, points, { barIndex: 0, occurrence: 0 }, 500.4);
    expect(points).toEqual([point(0, 0, 500), point(1, 1, 6_000), point(3, 0, 10_000)]);
  });

  it("replaces the point already on that pass", () => {
    const points = setBarStart(REPEATED, [point(1, 0, 2_000)], { barIndex: 1, occurrence: 0 }, 2_100);
    expect(points).toEqual([point(1, 0, 2_100)]);
  });

  it("keeps a second pass separate from the first", () => {
    const points = setBarStart(REPEATED, [point(1, 0, 2_000)], { barIndex: 1, occurrence: 1 }, 6_000);
    expect(points).toEqual([point(1, 0, 2_000), point(1, 1, 6_000)]);
  });

  it("drops points that would make time run backwards", () => {
    const before = [point(0, 0, 0), point(1, 0, 2_000), point(2, 0, 4_000), point(3, 0, 10_000)];
    // Bar 1's second pass marked at 3 s: bar 2 at 4 s (earlier in playback) now contradicts it.
    const points = setBarStart(REPEATED, before, { barIndex: 1, occurrence: 1 }, 3_000);
    expect(points).toEqual([point(0, 0, 0), point(1, 0, 2_000), point(1, 1, 3_000), point(3, 0, 10_000)]);
  });

  it("ignores a pass the score doesn't have, and drops stored ones", () => {
    expect(setBarStart(REPEATED, [], { barIndex: 3, occurrence: 1 }, 1_000)).toEqual([]);
    expect(sortSyncPoints(REPEATED, [point(9, 0, 1_000), point(0, 0, 0)])).toEqual([point(0, 0, 0)]);
  });

  it("removes one pass's point", () => {
    expect(removeSyncPoint([point(1, 0, 2_000), point(1, 1, 6_000)], targetAt({ barIndex: 1, occurrence: 1 }, 0, notes))).toEqual([point(1, 0, 2_000)]);
  });

  it("syncs notes inside a bar beside its start", () => {
    const third = targetAt({ barIndex: 0, occurrence: 0 }, 0.5, notes);
    const onThird = { ...point(0, 0, 1_000), barPosition: 0.5 };
    let points = setSyncPoint(REPEATED, [point(0, 0, 0), point(1, 0, 2_000)], third, 1_000);
    expect(points).toEqual([point(0, 0, 0), onThird, point(1, 0, 2_000)]);
    expect(findSyncPoint(points, third)).toEqual(onThird);
    // Moved, not doubled; and the bar after it, now earlier than it, goes.
    points = setSyncPoint(REPEATED, points, third, 2_500);
    expect(points).toEqual([point(0, 0, 0), { ...onThird, millisecondOffset: 2_500 }]);
    expect(removeSyncPoint(points, third)).toEqual([point(0, 0, 0)]);
    expect(findSyncPoint(points, targetAt({ barIndex: 0, occurrence: 0 }, 0.25, notes))).toBeNull();
  });
});

describe("shiftSyncPoints", () => {
  it("moves every point, never before zero", () => {
    expect(shiftSyncPoints([point(0, 0, 30), point(1, 0, 2_000)], -10)).toEqual([point(0, 0, 20), point(1, 0, 1_990)]);
    expect(shiftSyncPoints([point(0, 0, 5), point(1, 0, 2_000)], -10)).toEqual([point(0, 0, 0), point(1, 0, 1_995)]);
    expect(shiftSyncPoints([], 10)).toEqual([]);
  });
});

describe("sanitizeSyncPoints", () => {
  it("keeps well-formed points and drops the rest", () => {
    expect(sanitizeSyncPoints([
      point(0, 0, 0),
      { barIndex: -1, barOccurence: 0, barPosition: 0, millisecondOffset: 0 },
      { barIndex: 1.5, barOccurence: 0, barPosition: 0, millisecondOffset: 0 },
      { barIndex: 2, barOccurence: 0, barPosition: 3, millisecondOffset: 10 },
      { barIndex: 3, barOccurence: 0, barPosition: 0, millisecondOffset: Number.NaN },
      "junk",
    ])).toEqual([point(0, 0, 0), { barIndex: 2, barOccurence: 0, barPosition: 1, millisecondOffset: 10 }]);
    expect(sanitizeSyncPoints({})).toEqual([]);
  });

  it("formats sync times", () => {
    expect(formatSyncTime(65_432)).toBe("1:05.43");
    expect(formatSyncTime(0)).toBe("0:00.00");
  });
});

describe("parseYouTubeVideoId", () => {
  it.each([
    ["dQw4w9WgXcQ", "dQw4w9WgXcQ"],
    ["https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s", "dQw4w9WgXcQ"],
    ["youtube.com/watch?v=dQw4w9WgXcQ", "dQw4w9WgXcQ"],
    ["https://youtu.be/dQw4w9WgXcQ?si=abc", "dQw4w9WgXcQ"],
    ["https://m.youtube.com/watch?v=dQw4w9WgXcQ", "dQw4w9WgXcQ"],
    ["https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=x", "dQw4w9WgXcQ"],
    ["https://www.youtube.com/shorts/dQw4w9WgXcQ", "dQw4w9WgXcQ"],
    ["https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ", "dQw4w9WgXcQ"],
    ["https://www.youtube.com/live/dQw4w9WgXcQ", "dQw4w9WgXcQ"],
  ])("reads %s", (input, expected) => {
    expect(parseYouTubeVideoId(input)).toBe(expected);
  });

  it.each([
    "",
    "not a link",
    "https://www.youtube.com/playlist?list=PL123",
    "https://example.com/watch?v=dQw4w9WgXcQ",
    "https://www.youtube.com/watch?v=short",
    "javascript:alert(1)",
  ])("refuses %s", (input) => {
    expect(parseYouTubeVideoId(input)).toBeNull();
  });

  it("reads a start time", () => {
    expect(parseYouTubeStartSeconds("https://youtu.be/dQw4w9WgXcQ?t=90")).toBe(90);
    expect(parseYouTubeStartSeconds("https://youtu.be/dQw4w9WgXcQ?t=1m30s")).toBe(90);
    expect(parseYouTubeStartSeconds("https://www.youtube.com/watch?v=dQw4w9WgXcQ&start=12")).toBe(12);
    expect(parseYouTubeStartSeconds("https://youtu.be/dQw4w9WgXcQ")).toBe(0);
  });
});

describe("tab bindings", () => {
  beforeEach(() => {
    uiState.appSettings = {};
    uiState.practiceTool = {
      filePath: "C:\\Music\\Song.wav",
      title: "Song.wav",
      durationSec: 200,
      positionSec: 0,
      waveformPeaksL: [],
      waveformPeaksR: [],
      loops: [],
      activeLoopId: null,
      looping: false,
      playing: false,
      speed: 1,
      pitchSemitones: 0,
      gain: 1,
      balance: 0,
      eq: createDefaultPracticeToolEq(),
    };
    setReferenceKind("track");
    setYouTubeReference(null);
    setTabBinding(null, { persist: false });
  });

  it("remembers the tab against the track it was synced to", () => {
    setTabBinding({ tabId: "abc", fileName: "song.gp5", trackIndex: 1, syncPoints: [point(0, 0, 1_200)] });
    expect(getReferenceKey()).toBe("track:c:\\music\\song.wav");
    expect(loadBindingForReference("track:c:\\music\\song.wav")).toEqual({
      tabId: "abc",
      fileName: "song.gp5",
      trackIndex: 1,
      syncPoints: [point(0, 0, 1_200)],
    });
    setTabBinding(null);
    expect(loadBindingForReference("track:c:\\music\\song.wav")).toBeNull();
  });

  it("keys a YouTube reference by its video", () => {
    setReferenceKind("youtube");
    setYouTubeReference({ videoId: "dQw4w9WgXcQ", title: "" });
    setTabBinding({ tabId: "abc", fileName: "song.gp5", trackIndex: 0, syncPoints: [] });
    persistBindingForReference();
    expect(loadBindingForReference("yt:dQw4w9WgXcQ")?.tabId).toBe("abc");
  });

  it("refuses a stored binding with no file", () => {
    expect(parseTabBinding({ fileName: "x.gp" })).toBeNull();
    expect(parseTabBinding({ tabId: "abc", trackIndex: -2, syncPoints: "junk" })).toEqual({
      tabId: "abc",
      fileName: "Tablature",
      trackIndex: 0,
      syncPoints: [],
    });
  });

  it("saves and restores a project's tab", () => {
    const tab = { tabId: "abc", fileName: "song.gp5", trackIndex: 2, syncPoints: [point(0, 0, 900)] };
    const project = capturePracticeToolProject("Song", { includePreset: false, tab: { tab } });
    expect(project?.tab).toEqual(tab);
    expect(parsePracticeToolProject(JSON.parse(JSON.stringify(project)))?.tab).toEqual(tab);
  });

  it("saves a project that follows only a YouTube video", () => {
    uiState.practiceTool!.filePath = "";
    expect(capturePracticeToolProject("Video", { includePreset: false })).toBeNull();
    const project = capturePracticeToolProject("Video", {
      includePreset: false,
      tab: { youtube: { videoId: "dQw4w9WgXcQ", title: "A video" } },
    });
    expect(project).toMatchObject({ filePath: "", fileTitle: "Song.wav", youtube: { videoId: "dQw4w9WgXcQ", title: "A video" } });
    const parsed = parsePracticeToolProject(JSON.parse(JSON.stringify(project)));
    expect(parsed?.youtube?.videoId).toBe("dQw4w9WgXcQ");
    expect(parsePracticeToolProject({ id: "p", name: "No reference", filePath: "" })).toBeNull();
    expect(parsePracticeToolProject({ id: "p", name: "Bad video", filePath: "", youtube: { videoId: "x" } })).toBeNull();
  });
});
