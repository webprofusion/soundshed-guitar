// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.stubGlobal("ResizeObserver", class { observe(): void {} unobserve(): void {} disconnect(): void {} });

const { applyCompactStage, getCompactStage, revealCompactNodeDetail } = await import("../ts/compactStage.js");
const { initDensity } = await import("../ts/compactMode.js");
const { initRailSetlistButton, initCompactStagePersistence, initializeIconBarTabs, initializePlayFooterPadsToggle, switchMainPanel } =
  await import("../ts/navigation.js");

const root = document.documentElement;
const click = (selector: string): void => document.querySelector<HTMLElement>(selector)!.click();
const padsShown = (): boolean => document.getElementById("panel-visualizer")!.classList.contains("show-performance-pads");

initCompactStagePersistence();

beforeEach(() => {
  document.body.innerHTML = `
    <header class="icon-bar">
      <button class="icon-btn" data-panel="visualizer"></button>
      <button class="nav-rail-setlist"></button>
      <button class="icon-btn" data-panel="sharing"></button>
    </header>
    <button id="footer-compact-pads-btn"></button>
    <main class="main-content">
      <div class="tab-panel" id="panel-visualizer"></div>
      <div class="tab-panel" id="panel-performance"></div>
    </main>`;
  root.dataset.compactLayout = "rail";
  initRailSetlistButton();
  initializeIconBarTabs();
  initializePlayFooterPadsToggle();
  switchMainPanel("visualizer");
  click('[data-panel="visualizer"]');
});

describe("the rail's Setlist button", () => {
  it("opens the pads from the chain, and stays on them when pressed again", () => {
    click('.nav-rail-setlist');
    click('.nav-rail-setlist');
    expect(padsShown()).toBe(true);
    expect(getCompactStage()).toBe("detail");
    expect(root.dataset.playView).toBe("pads");
  });

  it("opens the pads from another view", () => {
    root.dataset.mainPanel = "settings";
    click('.nav-rail-setlist');
    expect(root.dataset.mainPanel).toBe("visualizer");
    expect(padsShown()).toBe(true);
  });

  it("gives way to Play, which shows the chain", () => {
    click(".nav-rail-setlist");
    click('[data-panel="visualizer"]');
    expect(padsShown()).toBe(false);
    expect(root.dataset.playView).toBe("visualizer");
    expect(getCompactStage()).toBe("chain");
  });
});

describe("Play off the rail", () => {
  it("keeps the pads, which the footer's button switches", () => {
    root.dataset.compactLayout = "stack";
    click("#footer-compact-pads-btn");
    click('[data-panel="visualizer"]');
    expect(padsShown()).toBe(true);
  });
});

describe("picking an effect in the chain", () => {
  it("puts the pads away", () => {
    click('.nav-rail-setlist');
    window.dispatchEvent(new CustomEvent("compactNodeDetailRevealed"));
    expect(padsShown()).toBe(false);
    applyCompactStage("chain");
    revealCompactNodeDetail(); // full density: nothing takes turns, so nothing moves
    expect(getCompactStage()).toBe("chain");
  });
});
