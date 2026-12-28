// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PracticeToolLoop, PracticeToolProject } from "../ts/types";

const bridge = vi.hoisted(() => new Proxy({} as Record<string, unknown>, {
  get: (target, name: string) => (name === "then" ? undefined : (target[name] ??= vi.fn())),
  has: (_target, name) => name !== "then",
}));

vi.mock("../ts/bridge.js", () => bridge);
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));
vi.mock("../ts/dialogs.js", () => ({ showConfirm: vi.fn().mockResolvedValue(true) }));

const { uiState } = await import("../ts/state.js");
const { applyPracticeToolFileLoaded } = await import("../ts/practiceTool.js");
const { persistLoopsForCurrentFile, setPendingProjectRecall } = await import("../ts/practiceTool/projects.js");

const loop = (id: string): PracticeToolLoop => ({
  id, name: id, startSec: 1, endSec: 2, settings: { gain: 1, balance: 0, speed: 1, pitchSemitones: 0 },
});
const project = {
  id: "p", name: "Song", filePath: "C:/song.mp3", fileTitle: "song.mp3", loops: [loop("saved")],
  gain: 1, balance: 0, speed: 1, pitchSemitones: 0,
} as unknown as PracticeToolProject;
const load = () => applyPracticeToolFileLoaded({ path: "C:/song.mp3", title: "song.mp3", durationSec: 60 });
const loopIds = () => uiState.practiceTool!.loops.map(({ id }) => id);

describe("a project's loops when its track loads", () => {
  beforeEach(() => {
    uiState.appSettings = {};
    uiState.practiceTool = null;
    setPendingProjectRecall(null);
    load();
    uiState.practiceTool!.loops = [loop("saved"), loop("newer")];
    persistLoopsForCurrentFile();
  });

  it("keeps the track's newer loops when the project opened by itself", () => {
    setPendingProjectRecall(project, true);
    load();
    expect(loopIds()).toEqual(["saved", "newer"]);
  });

  it("brings back the project's own when it was picked, or the track has none", () => {
    setPendingProjectRecall(project);
    load();
    expect(loopIds()).toEqual(["saved"]);

    uiState.appSettings = {};
    setPendingProjectRecall(project, true);
    load();
    expect(loopIds()).toEqual(["saved"]);
  });
});
