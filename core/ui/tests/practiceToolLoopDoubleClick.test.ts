// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createDefaultPracticeToolEq } from "../ts/practiceTool/eq.js";
import { createDefaultPracticeToolSmartMetronome, createDefaultPracticeToolStems } from "../ts/practiceTool/stems.js";

const {
  setPracticeToolLoopRegion,
  setPracticeToolLooping,
  setPracticeToolTransport,
  setPracticeToolSpeed,
  setPracticeToolPitch,
  setPracticeToolGain,
  setPracticeToolBalance,
} = vi.hoisted(() => ({
  setPracticeToolLoopRegion: vi.fn(),
  setPracticeToolLooping: vi.fn(),
  setPracticeToolTransport: vi.fn(),
  setPracticeToolSpeed: vi.fn(),
  setPracticeToolPitch: vi.fn(),
  setPracticeToolGain: vi.fn(),
  setPracticeToolBalance: vi.fn(),
}));

vi.mock("../ts/bridge.js", () => ({
  browsePracticeToolFile: vi.fn(),
  loadPracticeToolFile: vi.fn(),
  seekPracticeToolFile: vi.fn(),
  setAppSetting: vi.fn(),
  setPracticeToolBalance,
  setPracticeToolEq: vi.fn(),
  setPracticeToolGain,
  setPracticeToolLoopRegion,
  setPracticeToolLooping,
  setPracticeToolPitch,
  setPracticeToolSpeed,
  setPracticeToolTransport,
}));

vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));
vi.mock("../ts/dialogs.js", () => ({ showConfirm: vi.fn().mockResolvedValue(true) }));

const { uiState } = await import("../ts/state.js");
const { initializePracticeToolPanel, renderPracticeToolPanel } = await import("../ts/practiceTool.js");

function mountDom(): void {
  document.body.innerHTML = `<div id="practice-tool-loop-list"></div>`;
}

beforeEach(() => {
  vi.clearAllMocks();
  mountDom();
  uiState.appSettings = {};
  uiState.practiceTool = {
    filePath: "song.mp3",
    title: "song.mp3",
    durationSec: 120,
    positionSec: 45,
    waveformPeaksL: [],
    waveformPeaksR: [],
    loops: [
      {
        id: "loop-1",
        name: "Solo",
        startSec: 12,
        endSec: 24,
        settings: { gain: 1, balance: 0, speed: 0.75, pitchSemitones: 0 },
      },
    ],
    activeLoopId: null,
    looping: false,
    playing: false,
    speed: 1,
    pitchSemitones: 0,
    gain: 1,
    balance: 0,
    eq: createDefaultPracticeToolEq(),
    stems: createDefaultPracticeToolStems(),
    smartMetronome: createDefaultPracticeToolSmartMetronome(),
  };
  initializePracticeToolPanel();
  vi.clearAllMocks();
});

describe("Practice Tool loop row double-click", () => {
  it("activates the loop from its start and starts main playback", () => {
    const rowMain = document.querySelector<HTMLElement>('.practice-tool-loop-row-main[data-loop-id="loop-1"]');
    expect(rowMain).not.toBeNull();

    rowMain!.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 1 }));
    rowMain!.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 2 }));
    rowMain!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));

    expect(uiState.practiceTool?.activeLoopId).toBe("loop-1");
    expect(uiState.practiceTool?.looping).toBe(true);
    expect(setPracticeToolLooping).not.toHaveBeenCalledWith(false);
    expect(setPracticeToolLoopRegion).toHaveBeenLastCalledWith({ startSec: 12, endSec: 24 }, { restart: true });
    expect(setPracticeToolTransport).toHaveBeenLastCalledWith("play");
  });

  it("restarts from loop start and keeps playing when double-clicking an already playing loop", () => {
    uiState.practiceTool!.activeLoopId = "loop-1";
    uiState.practiceTool!.looping = true;
    uiState.practiceTool!.playing = true;
    renderPracticeToolPanel();
    vi.clearAllMocks();

    const rowMain = document.querySelector<HTMLElement>('.practice-tool-loop-row-main[data-loop-id="loop-1"]');
    rowMain!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));

    expect(uiState.practiceTool?.activeLoopId).toBe("loop-1");
    expect(setPracticeToolLoopRegion).toHaveBeenLastCalledWith({ startSec: 12, endSec: 24 }, { restart: true });
    expect(setPracticeToolTransport).toHaveBeenLastCalledWith("play");
  });

  it("does not trigger playback when double-clicking while editing a loop", () => {
    const renameBtn = document.querySelector<HTMLButtonElement>('.practice-tool-loop-rename-btn[data-loop-id="loop-1"]');
    renameBtn!.click();
    vi.clearAllMocks();

    const input = document.querySelector<HTMLInputElement>('.practice-tool-loop-name-input[data-loop-id="loop-1"]');
    expect(input).not.toBeNull();
    input!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));

    expect(setPracticeToolTransport).not.toHaveBeenCalled();
  });
});
