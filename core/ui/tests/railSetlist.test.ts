// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.stubGlobal("ResizeObserver", class { observe(): void {} unobserve(): void {} disconnect(): void {} });

const { applyCompactStage, getCompactStage, revealCompactNodeDetail } = await import("../ts/compactStage.js");
const { applyDensityPreference } = await import("../ts/compactMode.js");
const { initPerformTab, initCompactStagePersistence, initializeIconBarTabs, initializePlayFooterPadsToggle, switchMainPanel } =
  await import("../ts/navigation.js");

const root = document.documentElement;
const click = (selector: string): void => document.querySelector<HTMLElement>(selector)!.click();
const padsShown = (): boolean => document.getElementById("panel-visualizer")!.classList.contains("show-performance-pads");

initCompactStagePersistence();

beforeEach(() => {
  document.body.innerHTML = `
    <header class="icon-bar">
      <button class="icon-btn" data-panel="visualizer"></button>
      <button class="icon-btn" data-panel="sharing"></button>
      <button class="icon-btn nav-tab-perform"></button>
    </header>
    <button id="footer-compact-pads-btn"></button>
    <main class="main-content">
      <div class="tab-panel" id="panel-visualizer"></div>
      <div class="tab-panel" id="panel-performance"></div>
    </main>`;
  root.dataset.compactLayout = "rail";
  initPerformTab();
  initializeIconBarTabs();
  initializePlayFooterPadsToggle();
  switchMainPanel("visualizer");
  click('[data-panel="visualizer"]');
});

describe("the rail's Perform button", () => {
  it("opens the pads from the chain, and stays on them when pressed again", () => {
    click('.nav-tab-perform');
    click('.nav-tab-perform');
    expect(padsShown()).toBe(true);
    expect(getCompactStage()).toBe("detail");
    expect(root.dataset.playView).toBe("pads");
  });

  it("opens the pads from another view", () => {
    root.dataset.mainPanel = "settings";
    click('.nav-tab-perform');
    expect(root.dataset.mainPanel).toBe("visualizer");
    expect(padsShown()).toBe(true);
  });

  it("gives way to Play, which shows the chain", () => {
    click(".nav-tab-perform");
    click('[data-panel="visualizer"]');
    expect(padsShown()).toBe(false);
    expect(root.dataset.playView).toBe("visualizer");
    expect(getCompactStage()).toBe("chain");
  });
});

describe("the full layout's Perform tab", () => {
  const lit = (): string[] =>
    [...document.querySelectorAll(".icon-bar .icon-btn.active")].map((tab) => tab.className.includes("perform") ? "perform" : "other");

  it("opens the pads from any view, and is lit in place of Play", () => {
    delete root.dataset.compactLayout;
    expect(lit()).toEqual(["other"]);
    click('[data-panel="sharing"]');
    click(".nav-tab-perform");
    expect(root.dataset.mainPanel).toBe("visualizer");
    expect(padsShown()).toBe(true);
    expect(lit()).toEqual(["perform"]);
  });

  it("gives way to Play, from another view too", () => {
    delete root.dataset.compactLayout;
    click(".nav-tab-perform");
    click('[data-panel="sharing"]');
    click('[data-panel="visualizer"]');
    expect(padsShown()).toBe(false);
    expect(lit()).toEqual(["other"]);
  });
});

describe("Play in an upright small window", () => {
  it("keeps the pads, which the footer's button switches", () => {
    // Tall enough for the chain and the pads together, so neither takes the other's turn.
    Object.assign(window, { innerWidth: 700, innerHeight: 900 });
    applyDensityPreference("compact");
    expect(root.dataset.compactLayout).toBe("stack");
    click("#footer-compact-pads-btn");
    click('[data-panel="visualizer"]');
    expect(padsShown()).toBe(true);
    expect(document.querySelector('[data-panel="visualizer"]')!.classList.contains("active")).toBe(true);
    applyDensityPreference("full");
  });
});

describe("picking an effect in the chain", () => {
  it("puts the pads away", () => {
    click('.nav-tab-perform');
    window.dispatchEvent(new CustomEvent("compactNodeDetailRevealed"));
    expect(padsShown()).toBe(false);
    applyCompactStage("chain");
    revealCompactNodeDetail(); // full density: nothing takes turns, so nothing moves
    expect(getCompactStage()).toBe("chain");
  });
});
