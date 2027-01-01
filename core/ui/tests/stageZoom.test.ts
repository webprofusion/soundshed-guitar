/** The chain and the effect panel grow with the window; the bars round them do not. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { replaceAppSettings } from "../ts/appSettingsStore.js";
import { AppSetting } from "../ts/generated/appConfig.js";
import { markLayoutText, setLayoutScale } from "../ts/layoutTextFloor.js";
import { getEffectiveZoom } from "../ts/pointerDrag.js";
import { chainZoomForViewport, fitStagePanel, panelZoomForViewport } from "../ts/stageZoom.js";

const compact = vi.hoisted(() => ({ value: false }));
vi.mock("../ts/compactMode.js", () => ({
  isCompact: () => compact.value,
  effectiveViewport: () => ({ width: 1920, height: 1080 }),
}));

afterEach(() => replaceAppSettings({}));

describe("panelZoomForViewport", () => {
  it("leaves windows up to the default size alone", () => {
    expect(panelZoomForViewport(1200, 850)).toBe(1);
    expect(panelZoomForViewport(1024, 700)).toBe(1);
    expect(panelZoomForViewport(300, 100)).toBe(1);
  });

  it("follows whichever of width and height has less room, in steps", () => {
    expect(panelZoomForViewport(1400, 1080)).toBe(1.15);
    expect(panelZoomForViewport(1200, 2000)).toBe(1);
    expect(panelZoomForViewport(4000, 850)).toBe(1);
  });
});

describe("the player's limit", () => {
  const both = (width: number, height: number) => [
    chainZoomForViewport(width, height),
    panelZoomForViewport(width, height),
  ];

  it("is 120% for the chain and the panel unless changed", () => {
    expect(both(1920, 1080)).toEqual([1.2, 1.2]);
    expect(both(3840, 2160)).toEqual([1.2, 1.2]);
  });

  it("stops both at the same size", () => {
    replaceAppSettings({ [AppSetting.uiStageZoomMax]: 110 });
    expect(both(1920, 1080)).toEqual([1.1, 1.1]);
    replaceAppSettings({ [AppSetting.uiStageZoomMax]: 200 });
    expect(both(1920, 1080)).toEqual([1.35, 1.35]);
    expect(both(2560, 1440)).toEqual([1.9, 1.9]);
    expect(both(3840, 2160)).toEqual([2, 2]);
  });

  it("leaves the chain to shrink in a small window", () => {
    replaceAppSettings({ [AppSetting.uiStageZoomMax]: 100 });
    expect(both(1100, 850)).toEqual([0.9, 1]);
  });

  it("is never under the normal size nor over twice it", () => {
    replaceAppSettings({ [AppSetting.uiStageZoomMax]: 20 });
    expect(both(3840, 2160)).toEqual([1, 1]);
    replaceAppSettings({ [AppSetting.uiStageZoomMax]: 500 });
    expect(both(3840, 2160)).toEqual([2, 2]);
  });
});

describe("chainZoomForViewport", () => {
  it("shrinks a little in a window under the default size", () => {
    expect(chainZoomForViewport(1100, 850)).toBe(0.9);
    expect(chainZoomForViewport(1200, 790)).toBe(0.9);
    expect(chainZoomForViewport(981, 621)).toBe(0.85);
    expect(chainZoomForViewport(300, 100)).toBe(0.85);
  });
});

describe("fitStagePanel", () => {
  /** A scroller 800 high round a panel of `height` at its own size, which jsdom does not lay out. */
  function layOut(height: number): HTMLElement {
    document.body.innerHTML = `<div id="visualization-panel"><section id="node-params-panel"></section></div>`;
    const panel = document.getElementById("node-params-panel") as HTMLElement;
    const scroller = document.getElementById("visualization-panel") as HTMLElement;
    const zoom = () => Number(panel.style.zoom || 1);
    Object.defineProperty(panel, "offsetHeight", { get: () => height });
    Object.defineProperty(scroller, "clientHeight", { get: () => 800 });
    Object.defineProperty(scroller, "scrollHeight", { get: () => Math.max(800, height * zoom()) });
    return panel;
  }

  beforeEach(() => {
    compact.value = false;
  });

  it("gives a panel the window's zoom, less where it would need scrolling, never under 1", () => {
    const zoomFor = (height: number) => {
      const panel = layOut(height);
      fitStagePanel();
      return panel.style.zoom;
    };
    expect(zoomFor(300)).toBe("1.2");
    expect(zoomFor(700)).toBe("1.1");
    expect(zoomFor(1200)).toBe("");
  });

  it("leaves compact density to its own sizes", () => {
    const panel = layOut(300);
    fitStagePanel();
    compact.value = true;
    fitStagePanel();
    expect(panel.style.zoom).toBe("");
  });

  it("does nothing without a panel", () => {
    document.body.innerHTML = "";
    expect(fitStagePanel).not.toThrow();
  });
});

describe("getEffectiveZoom", () => {
  it("multiplies the zooms an element sits in", () => {
    document.body.innerHTML = `<div style="zoom: 1.5"><i style="zoom: 2"></i></div>`;
    expect(getEffectiveZoom(document.querySelector("i") as HTMLElement)).toBeCloseTo(3);
  });
});

describe("a custom layout's text", () => {
  it("is told its own size and the scale it is drawn at, and is otherwise left as it was saved", () => {
    document.body.innerHTML = `<div class="custom-layout-container">
      <span class="custom-control-label" style="font-size: 9px;"></span><span class="custom-control-label"></span>
      <div class="custom-layout-default-controls" style="transform: scale(0.5, 0.8)"></div></div>`;
    const container = document.querySelector(".custom-layout-container") as HTMLElement;
    markLayoutText(container);
    setLayoutScale(container, 0.7);
    const [sized, unsized] = Array.from(container.querySelectorAll<HTMLElement>(".custom-control-label"));
    expect(sized.style.fontSize).toBe("9px");
    expect(sized.style.getPropertyValue("--own-size")).toBe("9px");
    expect(unsized.style.getPropertyValue("--own-size")).toBe("");
    expect(container.style.getPropertyValue("--layout-scale")).toBe("0.7");
    const controls = container.querySelector(".custom-layout-default-controls") as HTMLElement;
    expect(controls.style.getPropertyValue("--controls-scale")).toBe("0.8");
  });
});
