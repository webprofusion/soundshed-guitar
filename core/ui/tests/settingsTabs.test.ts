/** Settings opens on the audio devices where the app has them, and on General in a plugin. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { readPagePart } from "./pageParts";

const sent: Array<{ type: string; patch?: { settings?: { equipmentTab?: string } } }> = [];
vi.mock("../ts/bridge.js", () => ({ postMessage: (message: (typeof sent)[number]) => sent.push(message) }));
vi.mock("../ts/dspPerformancePlot.js", () => ({ scheduleDSPPerformancePlotUpdate: vi.fn() }));
vi.mock("../ts/views.js", () => ({ updateSignalDiagnosticsView: vi.fn() }));

const panel = readPagePart("panels/settings-panel.html").replace(/<!--#include:.*?-->/g, "");
const PANELS = ["audio-midi", "settings", "performance", "ui", "help"];
document.body.innerHTML = panel + PANELS.map((id) => `<div class="equipment-tab-panel" id="equipment-tab-${id}"></div>`).join("");

const { activateEquipmentTab, arrangeEquipmentTabs, initEquipmentTabs } = await import("../ts/settings/tabs.js");
const { replaceNavigationViewState } = await import("../ts/navigationState.js");
initEquipmentTabs();

const order = () => Array.from(document.querySelectorAll<HTMLElement>(".equipment-tab-btn"), (tab) => tab.dataset.equipmentTab);
const open = () => PANELS.filter((id) => !document.getElementById(`equipment-tab-${id}`)?.hidden);

describe("the Settings tabs", () => {
  beforeEach(() => {
    replaceNavigationViewState({});
    sent.length = 0;
  });

  it("puts Audio first in the standalone app, and opens on it", () => {
    arrangeEquipmentTabs(true);
    expect(order().slice(0, 3)).toEqual(["audio-midi", "settings", "performance"]);
    expect(open()).toEqual(["audio-midi"]);
  });

  it("puts General first in a plugin, whose host has the devices", () => {
    arrangeEquipmentTabs(false);
    expect(order()).toEqual(["settings", "audio-midi", "performance", "ui", "help"]);
    expect(open()).toEqual(["settings"]);
    arrangeEquipmentTabs(true);
    expect(order()[0]).toBe("audio-midi");
  });

  it("does not remember a tab it opened itself, and does not leave one the player chose", () => {
    arrangeEquipmentTabs(false);
    expect(sent).toEqual([]);
    document.querySelector<HTMLElement>('[data-equipment-tab="ui"]')?.click();
    expect(sent).toEqual([{ type: "uiViewStateChanged", patch: { settings: { equipmentTab: "ui" } } }]);
    arrangeEquipmentTabs(true);
    expect(open()).toEqual(["ui"]);
  });

  it("goes to the first tab when the one asked for is unknown", () => {
    arrangeEquipmentTabs(true);
    // Collections, as an older version may have saved it.
    activateEquipmentTab("library");
    expect(open()).toEqual(["audio-midi"]);
    arrangeEquipmentTabs(false);
    activateEquipmentTab("nowhere");
    expect(open()).toEqual(["settings"]);
  });
});
