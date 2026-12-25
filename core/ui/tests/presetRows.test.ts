/**
 * The library's rows: one line each, with a heart and a "⋯" for what the cards used to carry in
 * full. The same rows whichever list draws them.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Preset } from "../ts/types";

const { openLocalPresetDetails } = vi.hoisted(() => ({ openLocalPresetDetails: vi.fn() }));
vi.mock("../ts/presets/localDetails.js", () => ({ openLocalPresetDetails }));
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);

const { AppSetting } = await import("../ts/generated/appConfig.js");
const { uiState } = await import("../ts/state.js");
const { closePopupMenu } = await import("../ts/popupMenu.js");
const { bindPresetRows, renderPresetRows } = await import("../ts/presets/presetRows.js");

const load = vi.fn();
const leave = vi.fn();
let list: HTMLElement;

const row = (id: string) => list.querySelector<HTMLElement>(`[data-id="${id}"]`)!;
const menuLabels = () => Array.from(document.querySelectorAll(".popup-menu-label"), (item) => item.textContent);
const choose = (id: string) => document.querySelector<HTMLElement>(`.popup-menu [data-menu-id="${id}"]`)!.click();

beforeEach(() => {
  sent.length = 0;
  vi.clearAllMocks();
  document.body.innerHTML = `<div id="list"></div>`;
  uiState.presets = [
    { id: "a", name: "Crunch", tags: ["rhythm", " "], description: "Old <b>stack</b>" },
    { id: "b", name: "<img src=x>" },
  ] as Preset[];
  uiState.presetCache = new Map();
  uiState.presetFolders = [{ id: "live", name: "Live", presetIds: [], children: [{ id: "sun", name: "Sunday", presetIds: ["a"], children: [] }] }];
  uiState.presetFavorites = new Set(["b"]);
  uiState.activePresetId = "a";
  uiState.appSettings = { [AppSetting.featuresMultiRigEnabled]: false };
  uiState.mixer = null;
  list = document.getElementById("list")!;
  bindPresetRows(list, { load, leave });
  list.innerHTML = renderPresetRows(uiState.presets);
});

afterEach(() => closePopupMenu());

describe("a preset's row", () => {
  it("shows the name, folder, tags and heart, and no stars", () => {
    const first = row("a");
    expect(first.querySelector(".preset-item-name")?.textContent).toBe("Crunch");
    expect(first.querySelector(".preset-item-folder")?.textContent).toBe("Sunday");
    expect(first.querySelector<HTMLElement>(".preset-item-folder")?.title).toBe("Live > Sunday");
    expect(Array.from(first.querySelectorAll(".preset-item-tag"), (tag) => tag.textContent)).toEqual(["rhythm"]);
    expect(first.title).toBe("Old <b>stack</b>");
    expect(first.classList.contains("active")).toBe(true);
    expect(first.querySelector(".preset-item-heart")?.getAttribute("aria-pressed")).toBe("false");
    expect(row("b").querySelector(".preset-item-heart")?.getAttribute("aria-pressed")).toBe("true");
    expect(list.querySelector("img, .preset-rating-star")).toBeNull();
  });

  it("loads on a press anywhere but its two buttons, the name being one for the keyboard", () => {
    row("b").click();
    row("a").querySelector<HTMLElement>(".preset-item-name")!.click();
    expect(load.mock.calls).toEqual([["b"], ["a"]]);
    row("a").querySelector<HTMLElement>(".preset-item-heart")!.click();
    row("a").querySelector<HTMLElement>(".preset-item-more")!.click();
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("keeps the heart where it was when pressed", () => {
    const heart = row("a").querySelector<HTMLElement>(".preset-item-heart")!;
    heart.focus();
    heart.click();
    expect(uiState.presetFavorites?.has("a")).toBe(true);
    expect(heart.getAttribute("aria-pressed")).toBe("true");
    expect(document.activeElement).toBe(heart);
    heart.click();
    expect(heart.getAttribute("aria-pressed")).toBe("false");
  });
});

describe("a preset's menu", () => {
  it("opens the details, after closing what covers them", async () => {
    row("b").querySelector<HTMLElement>(".preset-item-more")!.click();
    expect(menuLabels()).toEqual(["Details", "Move to folder..."]);
    choose("details");
    await vi.waitFor(() => expect(openLocalPresetDetails).toHaveBeenCalledWith("b"));
    expect(leave).toHaveBeenCalled();
  });

  it("opens on a right click too, and moves the preset to a folder", async () => {
    const press = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 5, clientY: 5 });
    row("b").dispatchEvent(press);
    expect(press.defaultPrevented).toBe(true);
    choose("move");
    await vi.waitFor(() => expect(document.querySelector('.popup-menu [data-menu-id="live"]')).not.toBeNull());
    expect(document.querySelector(".popup-menu-note")?.textContent).toContain("<img src=x>");
    expect(menuLabels().map((label) => label?.trim())).toEqual(["No folder", "Live", "Sunday"]);
    expect(document.querySelector<HTMLButtonElement>('.popup-menu [data-menu-id="__all__"]')?.disabled).toBe(true);
    choose("live");
    await vi.waitFor(() => expect(sent).toContainEqual({ type: "movePresetToFolder", presetId: "b", folderId: "live" }));
  });

  it("adds to the Multi-Rig, or takes out of it, only while that is on", async () => {
    uiState.appSettings = { [AppSetting.featuresMultiRigEnabled]: true };
    row("b").querySelector<HTMLElement>(".preset-item-more")!.click();
    expect(menuLabels()).toContain("Add to Multi-Rig");
    choose("rig");
    await vi.waitFor(() => expect(sent.some((message) => message.type === "addActivePreset" && message.presetId === "b")).toBe(true));

    uiState.mixer = { ...uiState.mixer!, activePresetIds: ["a", "b"] };
    row("b").querySelector<HTMLElement>(".preset-item-more")!.click();
    expect(menuLabels()).toContain("Remove from Multi-Rig");

    // Playing alone, it is in no mix.
    uiState.mixer = { ...uiState.mixer!, activePresetIds: ["b"] };
    row("b").querySelector<HTMLElement>(".preset-item-more")!.click();
    expect(menuLabels().some((label) => label?.includes("Multi-Rig"))).toBe(false);
  });
});
