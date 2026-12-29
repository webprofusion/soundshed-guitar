import { afterEach, describe, expect, it, vi } from "vitest";

// Persisting a preference goes through the bridge; these tests are about the
// layout decision, not about a message to an engine that is not there.
vi.mock("../ts/bridge.js", () => ({ setAppSetting: vi.fn() }));

function setViewport(width: number, height: number): void {
  Object.defineProperty(window, "innerWidth", { configurable: true, value: width });
  Object.defineProperty(window, "innerHeight", { configurable: true, value: height });
}

// The module keeps its resolved density in module state, so each test gets a
// fresh copy rather than inheriting the last test's viewport.
async function loadCompactMode() {
  vi.resetModules();
  return import("../ts/compactMode.js");
}

function captureNextDensityChange(): unknown[] {
  const seen: unknown[] = [];
  window.addEventListener("densityChanged", (event) => seen.push((event as CustomEvent).detail), { once: true });
  return seen;
}

describe("compactLayoutForViewport", () => {
  it("puts a landscape viewport on the rail", async () => {
    const { compactLayoutForViewport } = await loadCompactMode();
    expect(compactLayoutForViewport(640, 400)).toBe("rail");
    expect(compactLayoutForViewport(844, 390)).toBe("rail");
  });

  it("keeps the stacked bars for a portrait or square viewport", async () => {
    const { compactLayoutForViewport } = await loadCompactMode();
    expect(compactLayoutForViewport(390, 844)).toBe("stack");
    expect(compactLayoutForViewport(600, 600)).toBe("stack");
  });
});

describe("compactPhoneForViewport", () => {
  it("is a phone held either way, and a window no bigger than one", async () => {
    const { compactPhoneForViewport } = await loadCompactMode();
    expect(compactPhoneForViewport(740, 336)).toBe(true);
    expect(compactPhoneForViewport(390, 844)).toBe(true);
    expect(compactPhoneForViewport(600, 800)).toBe(true);
    expect(compactPhoneForViewport(1000, 519)).toBe(true);
  });

  it("leaves tablets and desktop windows their tabs and toolbars", async () => {
    const { compactPhoneForViewport } = await loadCompactMode();
    expect(compactPhoneForViewport(601, 520)).toBe(false);
    expect(compactPhoneForViewport(768, 1024)).toBe(false);
    expect(compactPhoneForViewport(1024, 600)).toBe(false);
  });
});

describe("compactSplitForViewport", () => {
  it("shows the chain and the effect together in a tall, wide enough stacked window", async () => {
    const { compactSplitForViewport } = await loadCompactMode();
    expect(compactSplitForViewport(960, 1040)).toBe(true);
    expect(compactSplitForViewport(768, 1024)).toBe(true);
    expect(compactSplitForViewport(600, 800)).toBe(true);
  });

  it("keeps the tabs on a phone held upright and a short stacked window", async () => {
    const { compactSplitForViewport } = await loadCompactMode();
    expect(compactSplitForViewport(390, 844)).toBe(false);
    expect(compactSplitForViewport(700, 780)).toBe(false);
  });

  it("splits the rail on a tablet in landscape, even less its system bars", async () => {
    const { compactSplitForViewport } = await loadCompactMode();
    expect(compactSplitForViewport(1024, 768)).toBe(true);
    expect(compactSplitForViewport(1194, 834)).toBe(true);
    expect(compactSplitForViewport(900, 820)).toBe(true);
    expect(compactSplitForViewport(1024, 600)).toBe(true);
    expect(compactSplitForViewport(800, 600)).toBe(true);
    // A 1024x600 tablet less its status and navigation bars.
    expect(compactSplitForViewport(1024, 528)).toBe(true);
    expect(compactSplitForViewport(962, 520)).toBe(true);
  });

  it("keeps the rail's turn-taking on phones and short panels", async () => {
    const { compactSplitForViewport } = await loadCompactMode();
    expect(compactSplitForViewport(844, 390)).toBe(false);
    expect(compactSplitForViewport(667, 375)).toBe(false);
    expect(compactSplitForViewport(800, 480)).toBe(false);
    expect(compactSplitForViewport(1024, 519)).toBe(false);
  });
});

describe("compactShortForViewport", () => {
  it("takes in landscape phones and an 800x480 panel, not a 600px-tall one", async () => {
    const { compactShortForViewport } = await loadCompactMode();
    expect(compactShortForViewport(375)).toBe(true);
    expect(compactShortForViewport(430)).toBe(true);
    expect(compactShortForViewport(480)).toBe(true);
    expect(compactShortForViewport(600)).toBe(false);
  });
});

describe("densityForViewportSize", () => {
  it("keeps 980x620 for a mouse", async () => {
    const { densityForViewportSize } = await loadCompactMode();
    expect(densityForViewportSize(1280, 800, false)).toBe("full");
    expect(densityForViewportSize(1024, 768, false)).toBe("full");
    expect(densityForViewportSize(980, 900, false)).toBe("compact");
    expect(densityForViewportSize(1280, 620, false)).toBe("compact");
  });

  it("gives a finger the compact shell up to 1200x850", async () => {
    const { densityForViewportSize } = await loadCompactMode();
    expect(densityForViewportSize(1024, 768, true)).toBe("compact");
    expect(densityForViewportSize(1180, 820, true)).toBe("compact");
    expect(densityForViewportSize(1194, 834, true)).toBe("compact");
    expect(densityForViewportSize(768, 1024, true)).toBe("compact");
    expect(densityForViewportSize(1366, 1024, true)).toBe("full");
  });
});

describe("initCompactMode", () => {
  const root = document.documentElement;

  afterEach(() => {
    delete root.dataset.density;
    delete root.dataset.densityPref;
    delete root.dataset.compactLayout;
    delete root.dataset.compactSplit;
    delete root.dataset.compactShort;
  });

  it("stamps a short viewport at compact density only, and drops it when the window grows", async () => {
    setViewport(844, 390);
    const { initCompactMode, isCompactShort, applyDensityPreference } = await loadCompactMode();
    initCompactMode();
    expect(root.dataset.compactShort).toBe("");
    expect(isCompactShort()).toBe(true);

    setViewport(1024, 600);
    initCompactMode();
    expect(root.dataset.compactShort).toBeUndefined();
    expect(isCompactShort()).toBe(false);

    // Full pinned on a short window: the full shell has no short layout.
    setViewport(1280, 480);
    applyDensityPreference("full");
    expect(root.dataset.compactShort).toBeUndefined();
  });

  it("stamps the split on a window snapped to half a monitor, and drops it when it gets short", async () => {
    setViewport(960, 1040);
    const { initCompactMode, isCompactSplit, isCompactStaged } = await loadCompactMode();
    initCompactMode();
    expect(root.dataset.compactLayout).toBe("stack");
    expect(root.dataset.compactSplit).toBe("");
    expect(isCompactSplit()).toBe(true);
    expect(isCompactStaged()).toBe(false);

    const seen = captureNextDensityChange();
    // Short enough for the rail to take turns (under COMPACT_RAIL_SPLIT_MIN_HEIGHT).
    setViewport(960, 500);
    initCompactMode();
    expect(root.dataset.compactSplit).toBeUndefined();
    expect(isCompactStaged()).toBe(true);
    expect(seen).toHaveLength(1);
  });

  it("follows a coarse pointer: an iPad in landscape is compact and split", async () => {
    setViewport(1024, 768);
    const listeners: Array<() => void> = [];
    let coarse = true;
    const matchMedia = vi.fn((query: string) => ({
      get matches() { return query === "(pointer: coarse)" && coarse; },
      media: query,
      addEventListener: (_type: string, listener: () => void) => listeners.push(listener),
      removeEventListener: vi.fn(),
    }));
    vi.stubGlobal("matchMedia", matchMedia);
    try {
      const { initCompactMode, isCompactSplit } = await loadCompactMode();
      initCompactMode();
      expect(root.dataset.density).toBe("compact");
      expect(root.dataset.compactLayout).toBe("rail");
      expect(isCompactSplit()).toBe(true);
      expect(listeners).toHaveLength(1);

      // A mouse plugged in: the same window goes back to the full shell.
      coarse = false;
      initCompactMode();
      expect(root.dataset.density).toBe("full");
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("never splits at full density", async () => {
    setViewport(1280, 1040);
    const { initCompactMode, isCompactSplit, isCompactStaged } = await loadCompactMode();
    initCompactMode();
    expect(root.dataset.compactSplit).toBeUndefined();
    expect(isCompactSplit()).toBe(false);
    expect(isCompactStaged()).toBe(false);
  });

  it("stamps the rail on a phone held landscape", async () => {
    setViewport(844, 390);
    const { initCompactMode, getCompactLayout } = await loadCompactMode();
    initCompactMode();
    expect(root.dataset.density).toBe("compact");
    expect(root.dataset.compactLayout).toBe("rail");
    expect(getCompactLayout()).toBe("rail");
  });

  it("stacks the bars in a narrow portrait window", async () => {
    setViewport(600, 900);
    const { initCompactMode } = await loadCompactMode();
    initCompactMode();
    expect(root.dataset.density).toBe("compact");
    expect(root.dataset.compactLayout).toBe("stack");
  });

  it("carries no layout at full density", async () => {
    setViewport(1280, 800);
    const { initCompactMode, getCompactLayout } = await loadCompactMode();
    initCompactMode();
    expect(root.dataset.density).toBe("full");
    expect(root.dataset.compactLayout).toBeUndefined();
    expect(getCompactLayout()).toBeNull();
  });

  it("drops the layout when Full is pinned, and says so", async () => {
    setViewport(844, 390);
    const { initCompactMode, applyDensityPreference } = await loadCompactMode();
    initCompactMode();
    const seen = captureNextDensityChange();
    applyDensityPreference("full");
    expect(root.dataset.compactLayout).toBeUndefined();
    expect(seen).toEqual([{ density: "full", layout: null, preference: "full" }]);
  });

  it("announces a layout change even when the density stays compact", async () => {
    setViewport(900, 700);
    const { initCompactMode } = await loadCompactMode();
    initCompactMode();
    expect(root.dataset.compactLayout).toBe("rail");

    const seen = captureNextDensityChange();
    setViewport(700, 900);
    initCompactMode();
    expect(root.dataset.compactLayout).toBe("stack");
    expect(seen).toEqual([{ density: "compact", layout: "stack", preference: "auto" }]);
  });
});
