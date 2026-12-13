import { readFileSync } from "node:fs";
import { join } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";

const postMessage = vi.fn();
vi.mock("../ts/bridge.js", () => ({
  setAppSetting: (key: string, value: unknown) => postMessage({ type: "setSetting", key, value }),
}));

const GENERAL_PANEL = readFileSync(join(__dirname, "..", "ui-components", "panels", "settings-general.html"), "utf8");
const KEY = "resources.folderBrowser.activeIndexing";

const { uiState } = await import("../ts/state.js");
const toggleModule = await import("../ts/settings/activeIndexing.js");

function toggle(): HTMLInputElement {
  return document.getElementById("library-active-indexing-toggle") as HTMLInputElement;
}

beforeEach(() => {
  postMessage.mockClear();
  document.body.innerHTML = GENERAL_PANEL;
  uiState.appSettings = {};
});

describe("Active indexing", () => {
  it("is under Library Indexing in the General settings", () => {
    const section = document.getElementById("settings-library-indexing-section");
    expect(section?.querySelector("h3")?.textContent).toBe("Library Indexing");
    expect(section?.contains(toggle())).toBe(true);
  });

  it("is off until it is turned on", () => {
    toggleModule.refreshActiveIndexingToggle();
    expect(toggle().checked).toBe(false);

    uiState.appSettings = { [KEY]: true };
    toggleModule.refreshActiveIndexingToggle();
    expect(toggle().checked).toBe(true);
  });

  it("sends a change, once however often it is bound", () => {
    toggleModule.initActiveIndexingToggle();
    toggleModule.initActiveIndexingToggle();

    toggle().checked = true;
    toggle().dispatchEvent(new Event("change"));
    expect(postMessage).toHaveBeenCalledTimes(1);
    expect(postMessage).toHaveBeenCalledWith({ type: "setSetting", key: KEY, value: true });
  });
});
