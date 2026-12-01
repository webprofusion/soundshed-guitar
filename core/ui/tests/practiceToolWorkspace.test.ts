// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { FEATURE_FLAGS_CHANGED_EVENT } from "../ts/featureFlags.js";
import { createDefaultPracticeToolEq } from "../ts/practiceTool/eq.js";
import {
  applyPracticeToolStemsState,
  createDefaultPracticeToolSmartMetronome,
  createDefaultPracticeToolStems,
} from "../ts/practiceTool/stems.js";
import {
  bindPracticeToolWorkspace,
  closePracticeToolMixPopover,
  getActivePracticeToolSubTab,
  renderPracticeToolLinksBadge,
  renderPracticeToolMixIndicator,
  renderPracticeToolSpeedPresets,
  renderPracticeToolWorkspace,
  setActivePracticeToolSubTab,
} from "../ts/practiceTool/workspace.js";
import { uiState } from "../ts/state.js";

function mountDom(): void {
  document.body.innerHTML = `
    <div class="practice-tool-panel">
      <div class="practice-tool-speed-presets">
        <button type="button" class="practice-tool-speed-chip" data-speed-preset="0.75">75%</button>
        <button type="button" class="practice-tool-speed-chip" data-speed-preset="1">100%</button>
      </div>
      <button id="practice-tool-loop-clear" type="button">✕</button>
      <div class="practice-tool-mix-anchor">
        <button id="practice-tool-mix-btn" type="button" aria-expanded="false">
          <span>Mix</span>
          <span id="practice-tool-mix-dot" hidden></span>
        </button>
        <div id="practice-tool-mix-popover" hidden>
          <input id="practice-tool-volume" type="range" value="500" />
        </div>
      </div>
      <div class="practice-tool-subtabs" role="tablist">
        <button id="practice-tool-subtab-loops" class="practice-tool-subtab is-active" data-practice-tab="loops">
          <span>Loops</span>
          <span id="practice-tool-tab-badge-loops" hidden></span>
        </button>
        <button id="practice-tool-subtab-tab" class="practice-tool-subtab" data-practice-tab="tab">
          <span>Tablature</span>
          <span id="practice-tool-tab-badge-tab" hidden></span>
        </button>
        <button id="practice-tool-subtab-stems" class="practice-tool-subtab" data-practice-tab="stems" hidden>
          <span>Stems &amp; Beat</span>
          <span id="practice-tool-tab-badge-stems" hidden></span>
        </button>
        <button id="practice-tool-subtab-links" class="practice-tool-subtab" data-practice-tab="links">
          <span>Links</span>
          <span id="practice-tool-tab-badge-links" hidden></span>
        </button>
      </div>
      <div id="practice-tool-tabpanel-loops"></div>
      <div id="practice-tool-tabpanel-tab" hidden></div>
      <div id="practice-tool-tabpanel-stems" hidden>
        <div id="practice-tool-stems-section" hidden>
          <div id="practice-tool-stem-mixer" hidden></div>
        </div>
      </div>
      <div id="practice-tool-tabpanel-links" hidden></div>
    </div>
  `;
}

function byId<T extends HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(`Missing #${id}`);
  return el as T;
}

beforeEach(() => {
  mountDom();
  uiState.appSettings = {};
  uiState.practiceTool = {
    filePath: "song.mp3",
    title: "song.mp3",
    durationSec: 120,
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
    stems: createDefaultPracticeToolStems(),
    smartMetronome: createDefaultPracticeToolSmartMetronome(),
  };
  setActivePracticeToolSubTab("loops");
  renderPracticeToolLinksBadge(0);
  closePracticeToolMixPopover();
});

describe("Practice Tool workspace tabs", () => {
  it("switches between supporting tabs and notifies on activation", () => {
    const onTabActivated = vi.fn();
    bindPracticeToolWorkspace({ onTabActivated });
    renderPracticeToolWorkspace();

    expect(getActivePracticeToolSubTab()).toBe("loops");
    expect(byId("practice-tool-tabpanel-loops").hidden).toBe(false);
    expect(byId("practice-tool-tabpanel-tab").hidden).toBe(true);

    byId("practice-tool-subtab-tab").click();
    expect(getActivePracticeToolSubTab()).toBe("tab");
    expect(byId("practice-tool-tabpanel-loops").hidden).toBe(true);
    expect(byId("practice-tool-tabpanel-tab").hidden).toBe(false);
    expect(onTabActivated).toHaveBeenCalledWith("tab");

    byId("practice-tool-subtab-links").click();
    expect(getActivePracticeToolSubTab()).toBe("links");
    expect(byId("practice-tool-tabpanel-links").hidden).toBe(false);
  });

  it("hides the Stems tab when the feature flag is off and falls back to Loops", () => {
    uiState.appSettings = { "features.practiceStems.enabled": false };
    bindPracticeToolWorkspace();
    renderPracticeToolWorkspace();
    expect(byId("practice-tool-subtab-stems").hidden).toBe(true);

    uiState.appSettings = { "features.practiceStems.enabled": true };
    document.dispatchEvent(new Event(FEATURE_FLAGS_CHANGED_EVENT));
    expect(byId("practice-tool-subtab-stems").hidden).toBe(false);

    byId("practice-tool-subtab-stems").click();
    expect(getActivePracticeToolSubTab()).toBe("stems");
    expect(byId("practice-tool-tabpanel-stems").hidden).toBe(false);

    uiState.appSettings = { "features.practiceStems.enabled": false };
    document.dispatchEvent(new Event(FEATURE_FLAGS_CHANGED_EVENT));
    expect(byId("practice-tool-subtab-stems").hidden).toBe(true);
    expect(getActivePracticeToolSubTab()).toBe("loops");
    expect(byId("practice-tool-tabpanel-loops").hidden).toBe(false);
  });

  it("shows loop and link count badges only when non-empty", () => {
    renderPracticeToolWorkspace();
    expect(byId("practice-tool-tab-badge-loops").hidden).toBe(true);
    expect(byId("practice-tool-tab-badge-links").hidden).toBe(true);

    uiState.practiceTool!.loops = [
      { id: "l1", name: "Verse 1", startSec: 10, endSec: 20 },
      { id: "l2", name: "Chorus 1", startSec: 30, endSec: 45 },
    ];
    renderPracticeToolLinksBadge(3);
    renderPracticeToolWorkspace();

    expect(byId("practice-tool-tab-badge-loops").hidden).toBe(false);
    expect(byId("practice-tool-tab-badge-loops").textContent).toBe("2");
    expect(byId("practice-tool-tab-badge-links").hidden).toBe(false);
    expect(byId("practice-tool-tab-badge-links").textContent).toBe("3");
  });
});

describe("Practice Tool Mix popover", () => {
  it("opens on button click and closes on outside click or Escape", () => {
    bindPracticeToolWorkspace();

    const btn = byId<HTMLButtonElement>("practice-tool-mix-btn");
    const popover = byId("practice-tool-mix-popover");

    expect(popover.hidden).toBe(true);
    btn.click();
    expect(popover.hidden).toBe(false);
    expect(btn.getAttribute("aria-expanded")).toBe("true");

    // Clicking inside the popover keeps it open.
    byId("practice-tool-volume").click();
    expect(popover.hidden).toBe(false);

    // Clicking outside closes it.
    document.body.click();
    expect(popover.hidden).toBe(true);
    expect(btn.getAttribute("aria-expanded")).toBe("false");

    // Escape also closes it.
    btn.click();
    expect(popover.hidden).toBe(false);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(popover.hidden).toBe(true);
  });

  it("lights up the Mix indicator when Volume, Balance, or EQ is non-default", () => {
    renderPracticeToolMixIndicator();
    expect(byId("practice-tool-mix-dot").hidden).toBe(true);
    expect(byId("practice-tool-mix-btn").classList.contains("is-active")).toBe(false);

    uiState.practiceTool!.gain = 0.75;
    renderPracticeToolMixIndicator();
    expect(byId("practice-tool-mix-dot").hidden).toBe(false);
    expect(byId("practice-tool-mix-btn").classList.contains("is-active")).toBe(true);

    uiState.practiceTool!.gain = 1;
    uiState.practiceTool!.balance = -0.3;
    renderPracticeToolMixIndicator();
    expect(byId("practice-tool-mix-dot").hidden).toBe(false);

    uiState.practiceTool!.balance = 0;
    renderPracticeToolMixIndicator();
    expect(byId("practice-tool-mix-dot").hidden).toBe(true);
  });
});

describe("Practice Tool stem track rows", () => {
  it("renders a row per stem with title, controls, and waveform canvas and preserves peaks across mix updates", () => {
    uiState.appSettings = { "features.practiceStems.enabled": true };
    applyPracticeToolStemsState({
      status: "ready",
      stems: [
        { id: "guitar", label: "Guitar", gain: 1, muted: false, solo: false, waveformPeaks: [0.1, 0.5, 0.8] },
        { id: "drums", label: "Drums", gain: 1, muted: false, solo: false, waveformPeaks: [0.9, 0.2, 0.7] },
      ],
    });

    const rows = document.querySelectorAll<HTMLElement>(".practice-tool-stem-row");
    expect(rows.length).toBe(2);
    expect(rows[0].querySelector(".practice-tool-stem-label")?.textContent).toBe("Guitar");
    expect(rows[0].querySelector<HTMLCanvasElement>(".practice-tool-stem-wave")?.dataset.stemId).toBe("guitar");
    const firstRowRef = rows[0];

    // Follow-up mix update without waveformPeaks preserves existing peaks and updates row in place.
    applyPracticeToolStemsState({
      status: "ready",
      stems: [
        { id: "guitar", label: "Guitar", gain: 0.5, muted: true, solo: false },
        { id: "drums", label: "Drums", gain: 1, muted: false, solo: false },
      ],
    });

    expect(document.querySelector(".practice-tool-stem-row")).toBe(firstRowRef);
    expect(firstRowRef.classList.contains("is-silenced")).toBe(true);
    expect(uiState.practiceTool?.stems?.stems[0].waveformPeaks).toEqual([0.1, 0.5, 0.8]);
  });
});

describe("Practice Tool speed presets & loop clear", () => {
  it("highlights matching speed preset and invokes callbacks on click", () => {
    const onSetSpeed = vi.fn();
    const onClearLoop = vi.fn();
    bindPracticeToolWorkspace({ onSetSpeed, onClearLoop });

    renderPracticeToolSpeedPresets(0.75);
    const chip75 = document.querySelector<HTMLButtonElement>("[data-speed-preset='0.75']")!;
    const chip100 = document.querySelector<HTMLButtonElement>("[data-speed-preset='1']")!;
    expect(chip75.classList.contains("is-active")).toBe(true);
    expect(chip100.classList.contains("is-active")).toBe(false);

    chip100.click();
    expect(onSetSpeed).toHaveBeenCalledWith(1);

    byId("practice-tool-loop-clear").click();
    expect(onClearLoop).toHaveBeenCalledTimes(1);
  });
});
