/** @vitest-environment jsdom */

/**
 * The picked project follows the tab view: the real project bar and tab session together, with
 * the engine and alphaTab stood in for.
 */

import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PracticeToolProject, PracticeToolState, PracticeToolTabBinding } from "../ts/types.js";

const requestTab = vi.fn();

vi.mock("../ts/bridge.js", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  loadPracticeToolFile: vi.fn(),
  requestPracticeToolTab: (id: string) => requestTab(id),
}));
vi.mock("../ts/practiceTool/tab/tabView.js", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  applySyncPoints: vi.fn(),
  closeScore: vi.fn(),
  getPlaybackOrder: () => [],
  openScore: async () => undefined,
  setTabReference: vi.fn(),
  showTrack: vi.fn(),
}));

const { uiState } = await import("../ts/state.js");
const { createDefaultPracticeToolEq } = await import("../ts/practiceTool/eq.js");
const { closeTab, onTabFileLoaded, onTrackLoaded, selectTrack, updateSyncPoints } = await import("../ts/practiceTool/tab/session.js");
const { getTabBinding } = await import("../ts/practiceTool/tab/tabState.js");
const { findPracticeToolProject } = await import("../ts/practiceTool/projects.js");
const { bindPracticeToolProjectActions, renderPracticeToolProjects, suggestPracticeToolProjectName } =
  await import("../ts/practiceTool/projectsPanel.js");

const SONG = "C:\\Music\\song.wav";

function binding(tabId: string, trackIndex = 0): PracticeToolTabBinding {
  return { tabId, fileName: `${tabId}.gp`, trackIndex, syncPoints: [] };
}

function project(id: string, tab?: PracticeToolTabBinding): PracticeToolProject {
  return { id, name: id, filePath: SONG, fileTitle: "song.wav", loops: [], savedAt: 5, ...(tab ? { tab } : {}) } as unknown as PracticeToolProject;
}

function pick(id: string): void {
  const select = document.getElementById("practice-tool-project-select") as HTMLSelectElement;
  select.value = id;
  select.dispatchEvent(new Event("change"));
}

/** The engine's answer with a score, opened by the user or asked for. */
function scoreArrives(id: string): void {
  onTabFileLoaded({ id, fileName: `${id}.gp`, data: "QUJD" });
}

beforeEach(() => {
  requestTab.mockReset();
  document.body.innerHTML = `
    <select id="practice-tool-project-select"></select>
    <input id="practice-tool-project-name" />
    <div id="practice-tool-project-hint"></div>
  `;
  uiState.practiceTool = {
    filePath: SONG, title: "song.wav", durationSec: 100, positionSec: 0, waveformPeaksL: [], waveformPeaksR: [],
    loops: [], activeLoopId: null, looping: false, playing: false, speed: 1, pitchSemitones: 0, gain: 1, balance: 0,
    eq: createDefaultPracticeToolEq(),
  } as PracticeToolState;
  uiState.appSettings = { "practiceTool.projects": [project("a", binding("tab-a", 2)), project("b")] as never };
  bindPracticeToolProjectActions();
  suggestPracticeToolProjectName("song.wav"); // lets go of the project the test before picked
  closeTab();
  renderPracticeToolProjects();
});

describe("a picked project and its tab", () => {
  it("brings back each project's own tab and keeps the last one used with it", () => {
    pick("a");
    expect(requestTab).toHaveBeenLastCalledWith("tab-a");
    scoreArrives("tab-a");
    expect(getTabBinding()).toEqual(binding("tab-a", 2));

    pick("b");
    expect(getTabBinding()).toBeNull();
    scoreArrives("tab-b");
    expect(findPracticeToolProject("b")!.tab).toEqual(binding("tab-b"));
    expect(document.getElementById("practice-tool-project-hint")!.textContent).toContain("tab-b.gp");
    selectTrack(1);
    const points = [{ barIndex: 0, barOccurence: 0, barPosition: 0, millisecondOffset: 500 }];
    updateSyncPoints(points);

    pick("a");
    expect(requestTab).toHaveBeenLastCalledWith("tab-a");
    scoreArrives("tab-a");
    expect(getTabBinding()).toEqual(binding("tab-a", 2));
    expect(findPracticeToolProject("a")!.tab).toEqual(binding("tab-a", 2));

    pick("b");
    expect(requestTab).toHaveBeenLastCalledWith("tab-b");
    scoreArrives("tab-b");
    expect(getTabBinding()).toEqual({ ...binding("tab-b", 1), syncPoints: points });
    closeTab();
    expect(findPracticeToolProject("b")!.tab).toBeUndefined();
    expect(findPracticeToolProject("b")!.savedAt).toBe(5);
  });

  it("is left alone with another track loaded, or with no project picked", () => {
    const before = JSON.stringify(uiState.appSettings["practiceTool.projects"]);
    scoreArrives("tab-x");
    expect(JSON.stringify(uiState.appSettings["practiceTool.projects"])).toBe(before);

    pick("a");
    scoreArrives("tab-a");
    uiState.practiceTool!.filePath = "C:\\Music\\other.wav";
    onTrackLoaded(null);
    scoreArrives("tab-x");
    closeTab();
    expect(findPracticeToolProject("a")!.tab).toEqual(binding("tab-a", 2));
  });
});
