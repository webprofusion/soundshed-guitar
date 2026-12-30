// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

const { postMessage } = vi.hoisted(() => ({ postMessage: vi.fn() }));
vi.mock("../ts/bridge.js", async (original) => ({ ...(await original<object>()), postMessage }));
vi.mock("../ts/logging.js", () => ({ appendLog: vi.fn() }));
vi.stubGlobal("ResizeObserver", class { observe(): void {} unobserve(): void {} disconnect(): void {} });

const root = document.documentElement;
const contentIn = (): string | undefined => document.querySelector(".tuner-content")?.parentElement?.id;
const click = (id: string): void => document.getElementById(id)!.click();
const pressEscape = (): void => void document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
const sent = (action: string): number => postMessage.mock.calls.filter(([m]) => m.type === "tuner" && m.action === action).length;

function setViewport(width: number, height: number): void {
  Object.defineProperty(window, "innerWidth", { configurable: true, value: width });
  Object.defineProperty(window, "innerHeight", { configurable: true, value: height });
  compactMode.initCompactMode(); // at once, not on the next frame
}

const compactMode = await import("../ts/compactMode.js");
const stage = await import("../ts/compactStage.js");
const navigation = await import("../ts/navigation.js");
const tuner = await import("../ts/tuner.js");

document.body.innerHTML = `
  <button id="nav-rail-tuner-btn"></button>
  <main class="main-content">
    <div class="tab-panel" id="panel-visualizer"><button class="effect-back-btn" id="back"></button></div>
    <div class="tab-panel" id="panel-sharing"></div>
    <div class="tab-panel" id="panel-tuner"></div>
  </main>
  <div id="tuner-modal" class="modal" style="display: none;">
    <div class="tuner-content" aria-modal="true"><button id="tuner-close-btn"></button><button id="tuner-mute-btn"></button></div>
  </div>`;
setViewport(800, 360);
navigation.initCompactStagePersistence();
navigation.initSettingsClose();
tuner.initializeTuner({ open: navigation.openTunerPanel, close: navigation.closeTunerPanel });

beforeEach(() => {
  setViewport(800, 360);
  tuner.closeTuner();
  navigation.switchMainPanel("sharing");
  postMessage.mockClear();
});

describe("the tuner in a small window", () => {
  it("is a view, which its button opens and closes, back to the view before", () => {
    click("nav-rail-tuner-btn");
    expect(contentIn()).toBe("panel-tuner");
    expect(root.dataset.mainPanel).toBe("tuner");
    expect(document.getElementById("nav-rail-tuner-btn")!.getAttribute("aria-pressed")).toBe("true");
    click("nav-rail-tuner-btn");
    expect(root.dataset.mainPanel).toBe("sharing");
    expect(tuner.isTunerOpen()).toBe(false);
    expect(sent("stop")).toBe(1);
  });

  it("closes from its × and on Escape", () => {
    for (const close of [() => click("tuner-close-btn"), pressEscape]) {
      click("nav-rail-tuner-btn");
      close();
      expect(root.dataset.mainPanel).toBe("sharing");
      expect(tuner.isTunerOpen()).toBe(false);
    }
  });

  it("stops when another view is chosen, and stays on that view", () => {
    click("nav-rail-tuner-btn");
    navigation.switchMainPanel("visualizer");
    expect(root.dataset.mainPanel).toBe("visualizer");
    expect(tuner.isTunerOpen()).toBe(false);
    expect(sent("stop")).toBe(1);
  });

  it("closes when the engine says it stopped, without asking it to stop again", () => {
    tuner.handleTunerStarted(440);
    expect(root.dataset.mainPanel).toBe("tuner");
    tuner.handleTunerStopped();
    expect(root.dataset.mainPanel).toBe("sharing");
    expect(sent("stop")).toBe(0);
  });

  it("stays up when the saved view arrives again", () => {
    click("nav-rail-tuner-btn");
    navigation.applyUiViewState({ mainPanel: "sharing" });
    expect(root.dataset.mainPanel).toBe("tuner");
  });

  it("becomes the dialog when the window grows, still listening", () => {
    click("nav-rail-tuner-btn");
    setViewport(1600, 1000);
    expect(contentIn()).toBe("tuner-modal");
    expect(root.dataset.mainPanel).toBe("sharing");
    expect(tuner.isTunerOpen()).toBe(true);
    expect(sent("stop")).toBe(0);
  });
});

describe("an effect over the chain", () => {
  it("goes back to the chain from its header and on Escape", () => {
    navigation.switchMainPanel("visualizer");
    for (const back of [() => click("back"), pressEscape]) {
      stage.revealCompactNodeDetail();
      expect(stage.getCompactStage()).toBe("detail");
      back();
      expect(stage.getCompactStage()).toBe("chain");
    }
  });
});
