// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.stubGlobal("ResizeObserver", class { observe(): void {} unobserve(): void {} disconnect(): void {} });

const { applyCompactStage, getCompactStage, revealCompactNodeDetail } = await import("../ts/compactStage.js");
const { initCompactStageDestinations, initCompactStagePersistence, initializeIconBarTabs, initializePlayFooterPadsToggle, switchMainPanel } =
  await import("../ts/navigation.js");

const root = document.documentElement;
const click = (selector: string): void => document.querySelector<HTMLElement>(selector)!.click();
const padsShown = (): boolean => document.getElementById("panel-visualizer")!.classList.contains("show-performance-pads");

initCompactStagePersistence();

beforeEach(() => {
  document.body.innerHTML = `
    <header class="icon-bar">
      <button data-compact-destination="chain"></button>
      <button data-compact-destination="detail"></button>
      <button class="icon-btn" data-panel="visualizer"></button>
      <button data-compact-destination="setlist"></button>
      <button class="icon-btn" data-panel="sharing"></button>
    </header>
    <button id="footer-compact-pads-btn"></button>
    <main class="main-content">
      <div class="tab-panel" id="panel-visualizer"></div>
      <div class="tab-panel" id="panel-performance"></div>
    </main>`;
  root.dataset.compactLayout = "rail";
  initCompactStageDestinations();
  initializeIconBarTabs();
  initializePlayFooterPadsToggle();
  switchMainPanel("visualizer");
  click('[data-compact-destination="chain"]');
});

describe("the rail's Setlist button", () => {
  it("opens the pads from the chain, and stays on them when pressed again", () => {
    click('[data-compact-destination="setlist"]');
    click('[data-compact-destination="setlist"]');
    expect(padsShown()).toBe(true);
    expect(getCompactStage()).toBe("detail");
    expect(root.dataset.playView).toBe("pads");
  });

  it("opens the pads from another view", () => {
    root.dataset.mainPanel = "settings";
    click('[data-compact-destination="setlist"]');
    expect(root.dataset.mainPanel).toBe("visualizer");
    expect(padsShown()).toBe(true);
  });

  it("gives way to Effect, and to a split rail's Play", () => {
    for (const other of ['[data-compact-destination="detail"]', '[data-panel="visualizer"]']) {
      click('[data-compact-destination="setlist"]');
      click(other);
      expect(padsShown()).toBe(false);
      expect(root.dataset.playView).toBe("visualizer");
    }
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
  it("puts the pads away on the rail alone", () => {
    for (const [layout, pads] of [["rail", false], ["stack", true]] as const) {
      click('[data-compact-destination="setlist"]');
      root.dataset.compactLayout = layout;
      window.dispatchEvent(new CustomEvent("compactNodeDetailRevealed"));
      expect(padsShown()).toBe(pads);
      root.dataset.compactLayout = "rail";
    }
    applyCompactStage("chain");
    revealCompactNodeDetail(); // full density: nothing takes turns, so nothing moves
    expect(getCompactStage()).toBe("chain");
  });
});
