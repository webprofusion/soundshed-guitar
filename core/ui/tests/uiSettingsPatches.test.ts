import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const postMessage = vi.fn();
vi.mock("../ts/bridge.js", async (original) => ({ ...(await original<object>()), postMessage }));

const { adoptEngineUiSettings, applyUiSettings, getCurrentUiSettings, updateUiSettings } = await import("../ts/windowSettings.js");
const { initControlBarCollapse } = await import("../ts/navigation.js");
const { updateSettingsViewState } = await import("../ts/settings/viewState.js");

// The engine owns the UI settings and the view, and other UIs change them too: only what the
// player changed here is sent.

beforeEach(() => {
  vi.useFakeTimers();
  postMessage.mockClear();
});
afterEach(() => {
  vi.runAllTimers();
  vi.useRealTimers();
  document.body.replaceChildren();
});

describe("shared UI settings", () => {
  it("send only the changed values, together", () => {
    applyUiSettings({ zoom: 1.25, signalPathHeight: 96, fxFavorites: ["a"] });
    adoptEngineUiSettings({ presetRecents: ["p"] });
    updateUiSettings({ signalPathHeight: 48 });
    updateUiSettings({ signalPathCollapsed: true });
    vi.runAllTimers();
    expect(postMessage.mock.calls).toEqual([
      [{ type: "uiSettingsChanged", patch: { signalPathHeight: 48, signalPathCollapsed: true } }],
    ]);
  });

  it("keep a change not yet sent when an older state arrives", () => {
    updateUiSettings({ signalPathHeight: 48 });
    applyUiSettings({ zoom: 1, signalPathHeight: 96 });
    expect(getCurrentUiSettings().signalPathHeight).toBe(48);
    vi.runAllTimers();
    applyUiSettings({ zoom: 1, signalPathHeight: 96 });
    expect(getCurrentUiSettings().signalPathHeight).toBe(96);
  });

  it("fold the control bar, here or from another UI", () => {
    document.body.innerHTML = '<div class="control-bar"><button id="control-bar-collapse-btn"></button></div>';
    applyUiSettings({ zoom: 1, controlBarCollapsed: false });
    initControlBarCollapse();
    const bar = document.querySelector(".control-bar")!;
    applyUiSettings({ zoom: 1, controlBarCollapsed: true });
    expect(bar.classList.contains("is-collapsed")).toBe(true);
    document.getElementById("control-bar-collapse-btn")!.click();
    expect(bar.classList.contains("is-collapsed")).toBe(false);
    vi.runAllTimers();
    expect(postMessage).toHaveBeenCalledWith({ type: "uiSettingsChanged", patch: { controlBarCollapsed: false } });
  });

  it("send a settings tab without the rest of the view", () => {
    updateSettingsViewState({ libraryTab: "blends" });
    expect(postMessage).toHaveBeenCalledWith({ type: "uiViewStateChanged", patch: { settings: { libraryTab: "blends" } } });
  });
});
