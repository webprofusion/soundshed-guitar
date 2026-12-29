import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ts/bridge.js", () => ({ postMessage: vi.fn(), setAppSetting: vi.fn() }));
vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn() }));

import { postMessage } from "../ts/bridge.js";
import { showNotification } from "../ts/notifications.js";
import { LayoutStore } from "../ts/layoutDesigner/layoutStore.js";
import type { LayoutStoreHost } from "../ts/layoutDesigner/layoutStore.js";
import { blendLayoutParamDefs } from "../ts/blendUtils.js";
import { getLayoutPreferenceRules, resolveLayoutForNode, setLayoutPreference } from "../ts/layoutPreferences.js";
import type { EffectLayout } from "../ts/layoutTypes.js";
import { uiState } from "../ts/state.js";

function makeLayout(layoutId?: string): EffectLayout {
  return {
    effectType: "delay_digital",
    layoutId,
    version: 1,
    name: "Echo Face",
    dimensions: { width: 400, height: 280 },
    backgrounds: [],
    controls: [],
    overlays: [],
    textLabels: [],
  };
}

function makeHost(layout: EffectLayout) {
  const host = {
    layout: layout as EffectLayout | null,
    saving: false,
    savedAs: JSON.stringify(layout),
    problem: null as string | null,
    closed: [] as boolean[],
    getLayout: () => host.layout,
    getEffectType: () => "delay_digital",
    getBlendId: () => "",
    getKnownControlKeys: () => new Set<string>(),
    commitPendingEdit: vi.fn(),
    setSaving: (saving: boolean) => { host.saving = saving; },
    showSaveProblem: (message: string | null) => { host.problem = message; },
    notifySaved: vi.fn((_: EffectLayout, savedAs: string) => { host.savedAs = savedAs; }),
    importLayout: vi.fn(),
    takeImportFile: () => null,
    isDirty: () => JSON.stringify(host.layout) !== host.savedAs,
    closeModal: (didSave?: boolean) => { host.closed.push(Boolean(didSave)); },
  };
  return host satisfies LayoutStoreHost;
}

function lastSaveMessage(): { type: string; layoutId?: string } | undefined {
  const calls = vi.mocked(postMessage).mock.calls.map(([message]) => message as { type: string; layoutId?: string });
  return calls.filter((message) => message.type === "saveEffectLayout").at(-1);
}

describe("LayoutStore.save", () => {
  beforeEach(() => {
    vi.mocked(postMessage).mockClear();
    vi.mocked(showNotification).mockClear();
    uiState.layoutLibrary = { byEffectType: {}, defaults: {}, images: [] };
    // jsdom has no 2D canvas; the thumbnail is skipped.
    HTMLCanvasElement.prototype.getContext = (() => null) as typeof HTMLCanvasElement.prototype.getContext;
  });

  it("stays open, and says why until the next save when the engine refuses", async () => {
    const host = makeHost(makeLayout("layout-1"));
    const store = new LayoutStore(host);

    await store.save();
    expect(lastSaveMessage()?.layoutId).toBe("layout-1");
    expect(host.saving).toBe(true);
    expect(host.closed).toEqual([]);

    expect(store.handleSaveResult({ layoutId: "layout-1", ok: false, message: "disk full" })).toBe(true);
    expect(host.closed).toEqual([]);
    expect(host.saving).toBe(false);
    expect(host.problem).toContain("disk full");
    expect(uiState.layoutLibrary?.byEffectType.delay_digital).toBeUndefined();

    await store.save();
    expect(host.problem).toBeNull();
    expect(store.handleSaveResult({ layoutId: "layout-1", ok: true })).toBe(true);
    expect(host.closed).toEqual([]);
    expect(uiState.layoutLibrary?.byEffectType.delay_digital?.[0]?.layoutId).toBe("layout-1");
    expect(vi.mocked(showNotification).mock.calls.filter(([text]) => text === "Layout saved")).toHaveLength(1);
  });

  it("closes only when closing asked for it, and not over changes made meanwhile", async () => {
    const host = makeHost(makeLayout("layout-1"));
    const store = new LayoutStore(host);
    await store.save({ thenClose: true });
    host.layout!.name = "Renamed while saving";
    store.handleSaveResult({ layoutId: "layout-1", ok: true });
    expect(host.closed).toEqual([]);
    expect(host.isDirty()).toBe(true);
    expect(uiState.layoutLibrary?.byEffectType.delay_digital?.[0]?.layout.name).toBe("Echo Face");

    await store.save({ thenClose: true });
    store.handleSaveResult({ layoutId: "layout-1", ok: true });
    expect(host.closed).toEqual([true]);
  });

  it("stops waiting for an engine that does not answer, and says so", async () => {
    vi.useFakeTimers();
    try {
      const host = makeHost(makeLayout("layout-1"));
      const store = new LayoutStore(host);
      await store.save();
      vi.advanceTimersByTime(14000);
      expect(host.saving).toBe(true);
      vi.advanceTimersByTime(1000);
      expect(host.saving).toBe(false);
      expect(host.problem).toBeTruthy();
    } finally {
      vi.useRealTimers();
    }
  });

  it("ignores an answer for a save it is not waiting on", async () => {
    const host = makeHost(makeLayout("layout-1"));
    const store = new LayoutStore(host);
    expect(store.handleSaveResult({ layoutId: "layout-1", ok: true })).toBe(false);

    await store.save();
    expect(store.handleSaveResult({ layoutId: "layout-2", ok: true })).toBe(false);
    expect(host.closed).toEqual([]);
  });

  it("gives a layout without an id one before sending it, so the engine and the cache agree", async () => {
    const host = makeHost(makeLayout(undefined));
    const store = new LayoutStore(host);

    await store.save();
    const sent = lastSaveMessage();
    expect(sent?.layoutId).toMatch(/^layout-/);
    expect(host.layout?.layoutId).toBe(sent?.layoutId);

    store.handleSaveResult({ layoutId: sent?.layoutId, ok: true });
    expect(uiState.layoutLibrary?.byEffectType.delay_digital?.[0]?.layoutId).toBe(sent?.layoutId);
  });

  it("sends only one save while one is in flight", async () => {
    const host = makeHost(makeLayout("layout-1"));
    const store = new LayoutStore(host);
    await store.save();
    await store.save();
    expect(vi.mocked(postMessage).mock.calls.filter(([message]) => (message as { type: string }).type === "saveEffectLayout")).toHaveLength(1);

    store.cancelPendingSave();
    expect(host.saving).toBe(false);
    expect(store.handleSaveResult({ layoutId: "layout-1", ok: true })).toBe(false);
  });

  it("sends one save for a double click, though the thumbnail is still rendering", async () => {
    const host = makeHost(makeLayout("layout-1"));
    const store = new LayoutStore(host);
    await Promise.all([store.save(), store.save()]);
    expect(vi.mocked(postMessage).mock.calls.filter(([message]) => (message as { type: string }).type === "saveEffectLayout")).toHaveLength(1);
  });
});

describe("LayoutStore.deleteCurrentLayout", () => {
  it("drops the choices that name the layout, so the effect goes on to the next one", () => {
    const entry = (layoutId: string, isDefault: boolean) => ({ layout: makeLayout(layoutId), layoutId, isDefault });
    const entries = [entry("layout-1", true), entry("layout-2", false)];
    uiState.appSettings = {};
    uiState.layoutLibrary = { byEffectType: { delay_digital: entries }, defaults: { delay_digital: "layout-1" }, images: [] };
    setLayoutPreference({ lookupKey: "delay_digital", scope: "effectType", layoutId: "layout-1" });

    new LayoutStore(makeHost(makeLayout("layout-1"))).deleteCurrentLayout("delay_digital", entries, entries[0]);
    expect(getLayoutPreferenceRules()).toEqual([]);
    expect(resolveLayoutForNode({ effectType: "delay_digital" })?.layoutId).toBe("layout-2");
  });
});

describe("a blend's layout", () => {
  it("offers every blend knob and the effect's own parameters, but not the sweep", () => {
    const param = (key: string) => ({ key, name: key, default: 0, min: 0, max: 1, unit: "amount" });
    const keys = blendLayoutParamDefs([param("blend"), param("outputGain")]).map((def) => def.key);
    expect(keys).toContain("gain");
    expect(keys).toContain("outputGain");
    expect(keys).not.toContain("blend");
    expect(new Set(keys).size).toBe(keys.length);
  });
});
