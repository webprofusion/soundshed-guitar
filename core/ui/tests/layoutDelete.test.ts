/** Deleting a layout from the list of layouts, which asks and deletes as the designer does. */
import { beforeEach, describe, expect, it, vi } from "vitest";

const on = vi.hoisted(() => {
  document.body.innerHTML = `<input id="layout-search-input"><div id="layout-list"></div>`;
  return { confirm: vi.fn() };
});
vi.mock("../ts/bridge.js", () => ({ postMessage: vi.fn(), setAppSetting: vi.fn() }));
vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn() }));
vi.mock("../ts/dialogs.js", async (actual) => ({ ...(await actual<object>()), showConfirm: on.confirm }));

import { postMessage } from "../ts/bridge.js";
import { initLayoutManager, renderLayoutList } from "../ts/layoutManager.js";
import { getLayoutPreferenceRules, resolveLayoutForNode, setLayoutPreference } from "../ts/layoutPreferences.js";
import type { LayoutLibraryEntry } from "../ts/layoutTypes.js";
import { uiState } from "../ts/state.js";

const FX = "delay_digital";

function entry(layoutId: string, isDefault = false, isFactory = false): LayoutLibraryEntry {
  return {
    layoutId, isDefault, isFactory,
    layout: { effectType: FX, layoutId, version: 1, name: `Face ${layoutId}`, dimensions: { width: 400, height: 280 }, backgrounds: [], controls: [], overlays: [], textLabels: [] },
  };
}

const button = (id: string) => document.querySelector<HTMLButtonElement>(`.layout-delete-btn[data-layout-id="${id}"]`);
const deletions = () => vi.mocked(postMessage).mock.calls.map(([message]) => message as { type: string }).filter(({ type }) => type === "deleteLayout");

async function clickDelete(id: string, answer: boolean): Promise<string> {
  on.confirm.mockResolvedValue(answer);
  button(id)!.click();
  await new Promise((done) => setTimeout(done));
  return String(on.confirm.mock.calls.at(-1)?.[0]);
}

describe("Delete in the list of layouts", () => {
  beforeEach(() => {
    vi.mocked(postMessage).mockClear();
    on.confirm.mockReset();
    uiState.appSettings = {};
    uiState.layoutLibrary = { byEffectType: { [FX]: [entry("a", true), entry("b"), entry("f", false, true)] }, defaults: { [FX]: "a" }, images: [] };
    setLayoutPreference({ lookupKey: FX, scope: "effectType", layoutId: "a" });
    initLayoutManager();
    renderLayoutList();
  });

  it("asks about a layout in use, then drops the choices that name it", async () => {
    expect(button("a")!.disabled).toBe(false);
    expect(await clickDelete("a", true)).toContain("1 saved choice that names it is removed too");
    expect(deletions()).toEqual([{ type: "deleteLayout", effectType: FX, blendId: "", layoutId: "a" }]);
    expect(getLayoutPreferenceRules()).toEqual([]);
    expect(resolveLayoutForNode({ effectType: FX })?.layoutId).toBe("b");
    expect(button("a")).toBeNull();
  });

  it("keeps the layout and its choices when the question is refused", async () => {
    await clickDelete("a", false);
    expect(deletions()).toEqual([]);
    expect(getLayoutPreferenceRules()).toHaveLength(1);
    expect(button("a")).not.toBeNull();
  });

  it("leaves other layouts' choices alone, and offers no Delete for a factory layout", async () => {
    expect(await clickDelete("b", true)).not.toContain("saved choice");
    expect(getLayoutPreferenceRules().map((rule) => rule.layoutId)).toEqual(["a"]);
    expect(button("f")).toBeNull();
  });
});
