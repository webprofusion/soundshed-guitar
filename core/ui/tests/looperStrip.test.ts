/**
 * The looper strip: the Loop button appears with the Looper flag in the standalone app, the
 * engine is switched on and off with the flag, the strip sends the transport, the modes and the
 * layer edits, shows a count-in in large type, and collapses at compact density.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
vi.mock("../ts/dialogs.js", () => ({ showConfirm: vi.fn(async () => true), askToSave: vi.fn(async () => "discard") }));

document.body.innerHTML = `
  <div class="looper-strip" id="looper-strip" hidden></div>
  <section id="looper-settings" hidden>
    <select data-looper-option="memoryBudgetMb"></select>
    <span data-looper-memory></span>
    <input type="number" data-looper-option="alignOffsetMs" />
  </section>
  <button id="footer-looper-btn" type="button" hidden></button>
  <button id="nav-rail-looper-btn" type="button" hidden></button>
  <button id="footer-metronome-btn" type="button"></button>
`;

type Sent = Record<string, unknown> & { type: string };
let sent: Sent[] = [];
window.IPlugSendMsg = (payload: string) => {
  sent.push(JSON.parse(payload) as Sent);
};

const { uiState } = await import("../ts/state.js");
const { FEATURE_FLAGS_CHANGED_EVENT } = await import("../ts/featureFlags.js");
const { initializeLooper } = await import("../ts/looper.js");
const { onLooperLayers, onLooperProjects, onLooperState } = await import("../ts/messages/looperHandlers.js");
const { askToSave } = await import("../ts/dialogs.js");
const { showNotification } = await import("../ts/notifications.js");

const strip = document.getElementById("looper-strip") as HTMLElement;
const button = document.getElementById("footer-looper-btn") as HTMLButtonElement;

function setFlag(on: boolean): void {
  uiState.appSettings = { ...(uiState.appSettings ?? {}), "features.recording.enabled": on };
  document.dispatchEvent(new Event(FEATURE_FLAGS_CHANGED_EVENT));
}

function state(fields: Record<string, unknown> = {}, settings: Record<string, unknown> = {}): void {
  onLooperState({
    type: "looperState",
    available: true,
    enabled: true,
    state: "empty",
    playing: false,
    positionSec: 0,
    lengthSec: 0,
    canUndo: false,
    canRedo: false,
    layerCount: 0,
    memoryMb: 70,
    tempoLocked: false,
    settings: { enabled: true, start: "press", length: "free", bars: 4, countInBars: 1, ...settings },
    ...fields,
  });
}

initializeLooper();

describe("the looper strip", () => {
  beforeEach(() => {
    sent = [];
  });

  it("asks for the looper's state when it starts", () => {
    initializeLooper();
    expect(sent.some((m) => m.type === "getLooperState")).toBe(true);
  });

  it("switches the engine on with the flag, and shows the Loop button", () => {
    setFlag(true);
    state({ enabled: false }, { enabled: false });
    expect(sent).toContainEqual({ type: "setLooper", enabled: true });
    expect(button.hidden).toBe(false);
    expect(strip.hidden).toBe(true);
  });

  it("opens from the Loop button and sends the transport", () => {
    setFlag(true);
    state();
    button.click();
    expect(strip.hidden).toBe(false);
    const rec = strip.querySelector<HTMLButtonElement>('[data-looper-command="recPlayDub"]');
    expect(rec?.textContent).toBe("Rec");
    rec?.click();
    expect(sent).toContainEqual({ type: "looperCommand", command: "recPlayDub" });
  });

  it("sends the record modes and the bar count", () => {
    state({}, { length: "bars", bars: 4 });
    strip.querySelector<HTMLButtonElement>('[data-looper-set="start"][data-value="armed"]')?.click();
    strip.querySelector<HTMLButtonElement>('[data-looper-bars="1"]')?.click();
    expect(sent).toContainEqual({ type: "setLooper", start: "armed" });
    expect(sent).toContainEqual({ type: "setLooper", bars: 5 });
  });

  it("switches the loop's click, which is the metronome", () => {
    state({ click: false });
    const toggle = () => strip.querySelector<HTMLButtonElement>("[data-looper-click]");
    expect(toggle()?.getAttribute("aria-pressed")).toBe("false");
    toggle()?.click();
    expect(sent).toContainEqual({ type: "setMetronome", enabled: true });
    state({ click: true });
    expect(toggle()?.getAttribute("aria-pressed")).toBe("true");
    toggle()?.click();
    expect(sent).toContainEqual({ type: "setMetronome", enabled: false });
  });

  it("shows the count-in in large type and the state the loop is in", () => {
    state({ state: "countIn", countInBeatsLeft: 3 }, { length: "bars" });
    expect(strip.querySelector(".looper-countin")?.textContent).toBe("3");
    state({ state: "playing", playing: true, lengthSec: 8, positionSec: 2, bars: 4, barIndex: 2, layerCount: 1 });
    expect(strip.dataset.looperState).toBe("playing");
    expect(strip.querySelector(".looper-time")?.textContent).toBe("0:02.0 / 0:08.0");
    expect(strip.querySelector(".looper-bar")?.textContent).toBe("bar 2 of 4");
    expect(strip.querySelector('[data-looper-command="recPlayDub"]')?.textContent).toBe("Dub");
  });

  it("edits a layer from the layers panel", () => {
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1 });
    onLooperLayers({
      type: "looperLayers",
      layers: [{ id: "L1", title: "Layer 1", order: 1, level: 1, balance: 0, muted: false, solo: false, tone: { presetName: "Clean <Amp>" } }],
    });
    strip.querySelector<HTMLButtonElement>("[data-looper-layers]")?.click();
    const row = strip.querySelector<HTMLElement>('.looper-layer-row[data-layer-id="L1"]');
    expect(row?.querySelector(".looper-tone-chip")?.innerHTML).toContain("Clean &lt;Amp&gt;");
    row?.querySelector<HTMLButtonElement>("[data-looper-layer-mute]")?.click();
    const level = row?.querySelector<HTMLInputElement>("[data-looper-layer-level]");

    if (level) {
      level.value = "0.5";
      level.dispatchEvent(new Event("input", { bubbles: true }));
    }

    row?.querySelector<HTMLButtonElement>("[data-looper-layer-remove]")?.click();
    expect(sent).toContainEqual({ type: "setLooperLayer", layerId: "L1", muted: true });
    expect(sent).toContainEqual({ type: "setLooperLayer", layerId: "L1", level: 0.5 });
    expect(sent).toContainEqual({ type: "removeLooperLayer", layerId: "L1" });
  });

  it("saves the loop under the name typed, and opens, deletes and exports", async () => {
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1, dirty: true });
    onLooperProjects({ type: "looperProjects", projects: [{ id: "p1", title: "Verse", lengthSec: 8, layerCount: 2 }] });
    const title = strip.querySelector<HTMLInputElement>("[data-looper-title]");

    if (title) {
      title.value = "Chorus";
    }

    strip.querySelector<HTMLButtonElement>("[data-looper-save]")?.click();
    expect(sent).toContainEqual({ type: "saveLooperProject", title: "Chorus" });

    const row = strip.querySelector<HTMLElement>('.looper-project-row[data-project-id="p1"]');
    expect(row?.textContent).toContain("Verse");
    row?.querySelector<HTMLButtonElement>("[data-looper-open]")?.click();
    await Promise.resolve();
    await Promise.resolve();
    expect(vi.mocked(askToSave)).toHaveBeenCalled();
    expect(sent).toContainEqual({ type: "loadLooperProject", projectId: "p1" });
    row?.querySelector<HTMLButtonElement>("[data-looper-delete]")?.click();
    await Promise.resolve();
    await Promise.resolve();
    expect(sent).toContainEqual({ type: "deleteLooperProject", projectId: "p1" });

    onLooperLayers({ type: "looperLayers", layers: [{ id: "L1", title: "Layer 1", order: 1, tone: {} }] });
    if (strip.querySelector(".looper-layers")?.hasAttribute("hidden")) {
      strip.querySelector<HTMLButtonElement>("[data-looper-layers]")?.click();
    }
    strip.querySelector<HTMLButtonElement>('[data-looper-layer-export="riff"]')?.click();
    expect(sent).toContainEqual({ type: "exportLooperLayer", layerId: "L1", as: "riff" });
  });

  it("saves the loop playing before it opens another, and keeps it when the save fails", async () => {
    const open = async () => {
      onLooperProjects({ type: "looperProjects", projects: [{ id: "p1", title: "Verse", lengthSec: 8, layerCount: 2 }] });
      strip.querySelector<HTMLButtonElement>('.looper-project-row[data-project-id="p1"] [data-looper-open]')?.click();
      await Promise.resolve();
      await Promise.resolve();
    };
    const playing = { state: "playing", playing: true, lengthSec: 8, layerCount: 1, dirty: true };
    const loads = () => sent.filter((message) => message.type === "loadLooperProject");
    state(playing);
    vi.mocked(askToSave).mockResolvedValueOnce("save");
    await open();
    expect(sent).toContainEqual({ type: "saveLooperProject", title: "" });
    state({ ...playing, notice: "saveFailed" });
    state({ ...playing, dirty: false });
    expect(loads()).toEqual([]);

    state(playing);
    vi.mocked(askToSave).mockResolvedValueOnce("save");
    await open();
    state(playing);
    expect(loads()).toEqual([]);
    state({ ...playing, dirty: false });
    state({ ...playing, dirty: false });
    expect(loads()).toEqual([{ type: "loadLooperProject", projectId: "p1" }]);

    state(playing);
    vi.mocked(askToSave).mockResolvedValueOnce("cancel");
    await open();
    expect(loads()).toHaveLength(1);
  });

  it("re-amps a layer, reverts it, re-amps them all, and adds a riff as a layer", () => {
    uiState.riffLibrary = { path: "", riffs: [{ id: "r1", title: "Intro riff", categories: [], tags: [], takes: [{ id: "t1" } as never] }] };
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1 });
    onLooperLayers({
      type: "looperLayers",
      layers: [{ id: "L1", title: "Layer 1", order: 1, wetSource: "reamp", canRevert: true, tone: { presetName: "Lead" } }],
    });

    if (strip.querySelector(".looper-layers")?.hasAttribute("hidden")) {
      strip.querySelector<HTMLButtonElement>("[data-looper-layers]")?.click();
    }

    strip.querySelector<HTMLButtonElement>("[data-looper-layer-retone]")?.click();
    strip.querySelector<HTMLButtonElement>("[data-looper-layer-revert]")?.click();
    strip.querySelector<HTMLButtonElement>("[data-looper-retone-all]")?.click();
    expect(sent).toContainEqual({ type: "retoneLooperLayer", layerIds: ["L1"] });
    expect(sent).toContainEqual({ type: "retoneLooperLayer", layerIds: ["L1"], revert: true });
    expect(sent).toContainEqual({ type: "retoneLooperLayer", layerIds: "all" });

    onLooperLayers({
      type: "looperLayers",
      layers: [{ id: "L1", title: "Layer 1", order: 1, retone: { progress: 0.4 }, tone: { presetName: "Lead" } }],
    });
    const chip = strip.querySelector<HTMLButtonElement>("[data-looper-layer-retone]");
    expect(chip?.textContent).toContain("Re-amping 40%");
    expect(chip?.disabled).toBe(true);

    onLooperProjects({ type: "looperProjects", projects: [] });
    strip.querySelector<HTMLButtonElement>('[data-looper-add-riff="t1"]')?.click();
    expect(sent).toContainEqual({ type: "addRiffAsLooperLayer", takeId: "t1" });
  });

  it("says how far a riff being added has come, without redrawing the strip, unless a take is in progress", () => {
    const word = (): string => strip.querySelector(".looper-status")?.textContent ?? "";
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1, addingRiffs: [{ takeId: "t1", progress: 0 }] });
    expect(word()).toBe("Adding riff 0%");
    const menu = strip.querySelector("[data-looper-projects]");
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1, addingRiffs: [{ takeId: "t1", progress: 0.45 }] });
    expect(word()).toBe("Adding riff 45%");
    expect(strip.querySelector("[data-looper-projects]")).toBe(menu);
    state({ state: "overdubbing", playing: true, lengthSec: 8, layerCount: 1, addingRiffs: [{ takeId: "t1", progress: 0.5 }] });
    expect(word()).toBe("Overdubbing");
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 2, addingRiffs: [] });
    expect(word()).toBe("Playing");
  });

  it("exports the loop from the Export menu, which closes", () => {
    state({ state: "empty", layerCount: 0 });
    const buttons = (): HTMLButtonElement[] => Array.from(strip.querySelectorAll<HTMLButtonElement>("[data-looper-export]"));
    expect(buttons().map((b) => b.disabled)).toEqual([true, true, true]);
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1 });
    const menu = strip.querySelector<HTMLDetailsElement>(".looper-export-menu");
    expect(menu).not.toBeNull();

    for (const [index, expected] of [
      { as: "mix", repeats: 1 },
      { as: "mix", repeats: 4 },
      { as: "stems", repeats: 1 },
    ].entries()) {
      if (menu) {
        menu.open = true;
      }

      buttons()[index]?.click();
      expect(sent).toContainEqual({ type: "exportLooperProject", ...expected });
      expect(menu?.open).toBe(false);
    }

    vi.mocked(showNotification).mockClear();
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1, notice: "projectExported" });
    expect(vi.mocked(showNotification).mock.calls[0]?.[0]).toBe("Loop saved as a WAV file.");
  });

  it("keeps Redo, Clear and the modes in a More sheet, and the loop's project in the row where there is room", async () => {
    const { applyDensityPreference } = await import("../ts/compactMode.js");
    const sheet = () => strip.querySelector<HTMLElement>(".looper-more-sheet");
    const more = () => strip.querySelector<HTMLButtonElement>("[data-looper-more]");
    const inSheet = (selector: string): boolean => {
      expect(strip.querySelectorAll(selector)).toHaveLength(1);
      return Boolean(sheet()?.querySelector(selector));
    };
    applyDensityPreference("full");
    state({ state: "empty", layerCount: 0 });
    expect(inSheet("[data-looper-save]")).toBe(true);
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1, canRedo: true }, { length: "bars", bars: 4 });
    expect(inSheet("[data-looper-save]")).toBe(false);
    expect(inSheet("[data-looper-projects]")).toBe(false);
    expect(inSheet(".looper-modes")).toBe(true);

    applyDensityPreference("compact");
    expect(more()?.getAttribute("aria-label")).toBe("More looper controls");
    for (const selector of ['[data-looper-command="redo"]', '[data-looper-command="clear"]', ".looper-modes", "[data-looper-save]", "[data-looper-projects]"]) {
      expect(inSheet(selector)).toBe(true);
    }

    more()?.click();
    expect(strip.classList.contains("is-more-open")).toBe(true);
    expect(more()?.getAttribute("aria-expanded")).toBe("true");

    // Using a control in the sheet leaves it open, through the redraw the engine's answer causes.
    strip.querySelector<HTMLButtonElement>('[data-looper-bars="1"]')?.click();
    expect(sent).toContainEqual({ type: "setLooper", bars: 5 });
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1 }, { length: "bars", bars: 5 });
    expect(strip.classList.contains("is-more-open")).toBe(true);
    expect(more()?.getAttribute("aria-expanded")).toBe("true");

    // A tap elsewhere closes it, and so does Escape.
    document.body.click();
    expect(strip.classList.contains("is-more-open")).toBe(false);
    more()?.click();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(strip.classList.contains("is-more-open")).toBe(false);

    // Save closes it.
    more()?.click();
    strip.querySelector<HTMLButtonElement>("[data-looper-save]")?.click();
    expect(sent.some((m) => m.type === "saveLooperProject")).toBe(true);
    expect(strip.classList.contains("is-more-open")).toBe(false);

    applyDensityPreference("auto");
  });

  it("keeps the memory limit and the timing offset in Settings", () => {
    const section = document.getElementById("looper-settings") as HTMLElement;
    state({}, { memoryBudgetMb: 256, alignOffsetMs: 3 });
    expect(section.hidden).toBe(false);
    expect(strip.querySelector("[data-looper-option='memoryBudgetMb'], [data-looper-option='alignOffsetMs']")).toBeNull();
    const memory = section.querySelector("select") as HTMLSelectElement;
    expect(memory.value).toBe("256");
    memory.value = "512";
    memory.dispatchEvent(new Event("change", { bubbles: true }));
    expect(sent).toContainEqual({ type: "setLooper", memoryBudgetMb: 512 });
    const offset = section.querySelector("input") as HTMLInputElement;
    expect(offset.value).toBe("3");
    offset.value = "-5";
    offset.dispatchEvent(new Event("change", { bubbles: true }));
    expect(sent).toContainEqual({ type: "setLooper", alignOffsetMs: -5 });
  });

  it("explains a refused press once", () => {
    state({ notice: "noSpare" });
    state({ notice: "noSpare" });
    expect(vi.mocked(showNotification)).toHaveBeenCalledTimes(1);
  });

  it("preserves layer slider DOM across level/balance echoes, supports dblclick reset, recovery badge, and Enter-to-save", () => {
    setFlag(true);
    state({ state: "playing", playing: true, lengthSec: 8, layerCount: 1, recoverable: true });
    if (strip.hidden) {
      button.click();
    }

    expect(strip.querySelector(".looper-projects-menu .looper-badge")).not.toBeNull();
    expect(strip.querySelector("[data-looper-layers]")?.textContent).toBe("Layers (1)");

    onLooperLayers({
      type: "looperLayers",
      layers: [{ id: "L1", title: "Layer 1", order: 1, level: 1, balance: 0, muted: false, solo: false, tone: { presetName: "Clean" } }],
    });
    if (strip.querySelector(".looper-layers")?.hasAttribute("hidden")) {
      strip.querySelector<HTMLButtonElement>("[data-looper-layers]")?.click();
    }

    const levelBefore = strip.querySelector<HTMLInputElement>("[data-looper-layer-level]");
    const balanceBefore = strip.querySelector<HTMLInputElement>("[data-looper-layer-balance]");
    expect(levelBefore).not.toBeNull();
    expect(balanceBefore).not.toBeNull();

    // Engine echoing a new level/balance must not rebuild the DOM mid-drag.
    onLooperLayers({
      type: "looperLayers",
      layers: [{ id: "L1", title: "Layer 1", order: 1, level: 0.75, balance: -0.5, muted: false, solo: false, tone: { presetName: "Clean" } }],
    });
    expect(strip.querySelector<HTMLInputElement>("[data-looper-layer-level]")).toBe(levelBefore);
    expect(strip.querySelector<HTMLElement>("[data-looper-layer-level-val]")?.textContent).toBe("75%");
    expect(strip.querySelector<HTMLElement>("[data-looper-layer-balance-val]")?.textContent).toBe("L50");

    // Double-click resets level to 1 and balance to 0.
    sent = [];
    levelBefore?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    balanceBefore?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    expect(sent).toContainEqual({ type: "setLooperLayer", layerId: "L1", level: 1 });
    expect(sent).toContainEqual({ type: "setLooperLayer", layerId: "L1", balance: 0 });

    // Enter in the project title input saves.
    sent = [];
    const title = strip.querySelector<HTMLInputElement>("[data-looper-title]");
    if (title) {
      title.value = "Bridge";
      title.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    }
    expect(sent).toContainEqual({ type: "saveLooperProject", title: "Bridge" });
  });

  it("has the metronome as a drums row, with or without layers", () => {
    setFlag(true);
    state();

    if (strip.hidden) {
      button.click();
    }

    onLooperLayers({ type: "looperLayers", layers: [] });

    if (strip.querySelector(".looper-layers")?.hasAttribute("hidden")) {
      strip.querySelector<HTMLButtonElement>("[data-looper-layers]")?.click();
    }

    const find = <T extends HTMLElement>(name: string): T => strip.querySelector(`[data-looper-drums-${name}]`) as T;
    const metronome = (fields: object): void => {
      uiState.metronome = { ...uiState.metronome, ...fields };
      window.dispatchEvent(new Event("metronomeStateChanged"));
    };
    metronome({ enabled: false, volumeDb: -12, pan: 0, clickType: "k", clickTypes: [{ id: "k", label: "Rock <Kit>" }] });
    expect(strip.querySelector(".looper-drums-row .looper-tone-chip")?.textContent).toBe("Rock <Kit>");
    sent = [];
    find("toggle").click();
    expect(sent).toContainEqual({ type: "setMetronome", enabled: true });
    metronome({ enabled: true });
    expect(find("toggle").getAttribute("aria-label")).toBe("Stop the drums");

    // A new level or pan moves the sliders without redrawing the row.
    const level = find<HTMLInputElement>("level");
    const pan = find<HTMLInputElement>("pan");
    metronome({ volumeDb: -6, pan: -0.5 });
    expect(find("level")).toBe(level);
    expect([level.value, find("level-val").textContent]).toEqual(["-6", "-6 dB"]);
    expect([pan.value, find("pan-val").textContent]).toEqual(["-0.5", "L50"]);

    sent = [];
    level.value = "3";
    level.dispatchEvent(new Event("input", { bubbles: true }));
    pan.value = "0.25";
    pan.dispatchEvent(new Event("input", { bubbles: true }));
    level.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    pan.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    expect(sent).toEqual([
      { type: "setMetronome", volumeDb: 3 },
      { type: "setMetronome", pan: 0.25 },
      { type: "setMetronome", volumeDb: -12 },
      { type: "setMetronome", pan: 0 },
    ]);
  });

  it("says what the looper is doing on the Loop buttons, with the strip shut too", () => {
    const rail = document.getElementById("nav-rail-looper-btn") as HTMLButtonElement;
    const shown = (): (string | null | undefined)[] => [button, rail].flatMap((b) => [b.dataset.looperState, b.getAttribute("aria-label"), b.title]);

    if (!strip.hidden) {
      button.click();
    }

    expect(strip.hidden).toBe(true);
    state({ state: "recording" });
    const recording = ["recording", "Looper: Recording", "Show or hide the looper · Recording"];
    expect(shown()).toEqual([...recording, ...recording]);
    state({ state: "playing", lengthSec: 2, layerCount: 1 });
    expect(button.dataset.looperState).toBe("playing");
    expect(button.getAttribute("aria-label")).toBe("Looper: Playing");
    state();
    const empty = ["empty", "Looper", "Show or hide the looper"];
    expect(shown()).toEqual([...empty, ...empty]);
  });

  it("switches the engine off and hides everything with the flag", () => {
    setFlag(false);
    state();
    expect(sent).toContainEqual({ type: "setLooper", enabled: false });
    expect(button.hidden).toBe(true);
    expect(strip.hidden).toBe(true);
  });
});
