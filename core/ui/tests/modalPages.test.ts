// @vitest-environment jsdom
/** In a small window the largest dialogs are pages beside the navigation and the bars. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { readFileSync, readdirSync } from "node:fs";

vi.stubGlobal("ResizeObserver", class { observe(): void {} unobserve(): void {} disconnect(): void {} });
const compactMode = await import("../ts/compactMode.js");
const { hasLayerAbove, initializeModalEscape, topOpenDialog, topOpenModal } = await import("../ts/modalEscape.js");
const { initializeModalFocus } = await import("../ts/modalFocus.js");
const { MODAL_PAGE_OPENED, initializeModalPages, leaveModalPages } = await import("../ts/modalPages.js");

const page = (id: string, extra = ""): string => `
  <div id="${id}" class="modal modal-page ${extra}" style="display: none;">
    <div class="modal-content" role="dialog" aria-modal="true"><button class="modal-close" id="${id}-x" type="button">×</button><input id="${id}-field" /></div>
  </div>`;
document.body.innerHTML = `
  <div id="app">
    <header class="icon-bar">
      <button class="nav-tab" id="jam" data-panel="jam"></button><button class="nav-tab" id="nav-rail-looper-btn"></button>
      <button class="nav-settings-btn" id="gear" data-panel="settings"></button>
    </header>
    <div class="control-bar" id="bar"><div class="preset-library-popover" id="library"></div></div>
    <main class="main-content" id="view"></main>
    <footer class="footer-bar" id="footer"></footer>
    ${page("first")}${page("second")}${page("tall", "modal-page-full")}
    <div id="question" class="modal" style="display: none;"><div class="modal-content" role="dialog" aria-modal="true">
      <button id="cancel" type="button">Cancel</button><button id="discard" type="button">Don't save</button></div></div>
  </div>`;

const el = (id: string): HTMLElement => document.getElementById(id) as HTMLElement;
const settled = (): Promise<void> => new Promise((resolve) => { setTimeout(resolve, 0); });
const isOpen = (id: string): boolean => el(id).style.display === "flex";
const show = async (id: string, shown = true): Promise<void> => {
  el(id).style.display = shown ? "flex" : "none";
  await settled();
};
const press = async (id: string): Promise<void> => {
  el(id).click();
  await settled();
  await settled();
};
const key = (name: string): KeyboardEvent => {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true });
  document.body.dispatchEvent(event);
  return event;
};
function setViewport(width: number, height: number): void {
  Object.defineProperty(window, "innerWidth", { configurable: true, value: width });
  Object.defineProperty(window, "innerHeight", { configurable: true, value: height });
  compactMode.initCompactMode();
}

const went = vi.fn();
let showing = false;
/** The first page has unsaved changes: its × asks. */
let unsaved = false;
["jam", "gear", "nav-rail-looper-btn"].forEach((id) => el(id).addEventListener("click", () => went(id)));
["first", "second", "tall"].forEach((id) => el(`${id}-x`).addEventListener("click", () => {
  el(id === "first" && unsaved ? "question" : id).style.display = id === "first" && unsaved ? "flex" : "none";
}));
el("cancel").addEventListener("click", () => { el("question").style.display = "none"; });
el("discard").addEventListener("click", () => {
  el("question").style.display = "none";
  // As a save that waits for the engine does.
  setTimeout(() => { el("first").style.display = "none"; }, 5);
});

setViewport(800, 360);
initializeModalEscape();
initializeModalPages(() => showing);
initializeModalFocus();

beforeEach(async () => {
  setViewport(800, 360);
  showing = unsaved = false;
  el("library").className = "preset-library-popover";
  for (const id of ["question", "tall", "second", "first"]) await show(id, false);
  went.mockClear();
});

describe("a page", () => {
  it("covers the view and leaves the bars in use", async () => {
    await show("first");
    expect(document.documentElement.dataset.modalPage).toBe("main");
    expect(el("first").dataset.page).toBe("main top");
    expect([el("view").inert, el("bar").inert, el("footer").inert]).toEqual([true, false, false]);
    expect(el("first").querySelector("[role=dialog]")!.getAttribute("aria-modal")).toBe("false");
    expect(topOpenModal()).toBe(el("first"));
    expect(topOpenDialog()).toBeNull();
    await show("first", false);
    expect(document.documentElement.dataset.modalPage).toBeUndefined();
    expect(el("view").inert).toBe(false);
  });

  it("covers the bars as well when it is a full-height one", async () => {
    await show("tall");
    expect(document.documentElement.dataset.modalPage).toBe("full");
    expect([el("view").inert, el("bar").inert, el("footer").inert]).toEqual([true, true, true]);
  });

  it("goes over the one it was opened from, and closes back to it", async () => {
    await show("first");
    await show("second");
    expect([el("first").dataset.page, el("second").dataset.page]).toEqual(["main under", "main top"]);
    expect([el("first").inert, el("second").inert]).toEqual([true, false]);
    key("Escape");
    await settled();
    expect([isOpen("first"), isOpen("second")]).toEqual([true, false]);
    expect(el("first").dataset.page).toBe("main top");
    expect(el("first").inert).toBe(false);
  });

  it("lets Tab go on to the navigation, where a dialog keeps it", async () => {
    await show("first");
    el("first-field").focus();
    const tabFrom = (id: string): boolean => {
      const event = new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true });
      el(id).dispatchEvent(event);
      return event.defaultPrevented;
    };
    expect(tabFrom("first-field")).toBe(false);
    setViewport(1600, 1000);
    expect(tabFrom("first-field")).toBe(true);
  });

  it("leaves Escape to what is open from the bars, and tells them to close when it opens", async () => {
    const opened = vi.fn();
    window.addEventListener(MODAL_PAGE_OPENED, opened);
    await show("first");
    expect(opened).toHaveBeenCalledTimes(1);
    el("library").classList.add("open");
    expect(hasLayerAbove()).toBe(true);
    key("Escape");
    expect(isOpen("first")).toBe(true);
    el("library").classList.remove("open");
    key("Escape");
    expect(isOpen("first")).toBe(false);
    window.removeEventListener(MODAL_PAGE_OPENED, opened);
  });

  it("becomes the dialog in a large window, and a page again, with what was typed", async () => {
    await show("first");
    (el("first-field") as HTMLInputElement).value = "typed";
    setViewport(1600, 1000);
    expect(el("first").dataset.page).toBeUndefined();
    expect(document.documentElement.dataset.modalPage).toBeUndefined();
    expect(el("view").inert).toBe(false);
    expect(el("first").querySelector("[role=dialog]")!.getAttribute("aria-modal")).toBe("true");
    expect(topOpenDialog()).toBe(el("first"));
    setViewport(800, 360);
    expect(el("first").dataset.page).toBe("main top");
    expect((el("first-field") as HTMLInputElement).value).toBe("typed");
  });
});

describe("the navigation over a page", () => {
  it("closes every page, then goes", async () => {
    await show("first");
    await show("second");
    await press("jam");
    expect([isOpen("first"), isOpen("second")]).toEqual([false, false]);
    expect(went.mock.calls).toEqual([["jam"]]);
  });

  it("only closes the page when its view is the one underneath", async () => {
    showing = true;
    await show("first");
    await press("gear");
    expect(isOpen("first")).toBe(false);
    expect(went).not.toHaveBeenCalled();
  });

  it("leaves the page for the looper's strip", async () => {
    await show("first");
    await press("nav-rail-looper-btn");
    expect(isOpen("first")).toBe(true);
    expect(went.mock.calls).toEqual([["nav-rail-looper-btn"]]);
  });

  it("waits for the answer about unsaved changes, then goes on", async () => {
    unsaved = true;
    await show("first");
    await show("second");
    await press("jam");
    expect([isOpen("second"), isOpen("first"), isOpen("question")]).toEqual([false, true, true]);
    expect(went).not.toHaveBeenCalled();
    await press("discard");
    await vi.waitFor(() => expect(went.mock.calls).toEqual([["jam"]]));
    expect(isOpen("first")).toBe(false);
  });

  it("stays when the answer is Cancel, whatever is pressed next", async () => {
    unsaved = true;
    await show("first");
    await press("jam");
    await press("cancel");
    window.dispatchEvent(new Event("pointerdown"));
    await settled();
    expect(isOpen("first")).toBe(true);
    unsaved = false;
    await press("first-x");
    expect(went).not.toHaveBeenCalled();
  });

  it("stays on a page that is busy", async () => {
    await show("first");
    (el("first-x") as HTMLButtonElement).disabled = true;
    expect(await leaveModalPages()).toBe(false);
    (el("first-x") as HTMLButtonElement).disabled = false;
    expect(isOpen("first")).toBe(true);
  });
});

it("marks the dialogs that are pages, and no others", () => {
  const html = readdirSync("ui-components/modals").map((file) => readFileSync(`ui-components/modals/${file}`, "utf8")).join("\n");
  const marked = (cls: string): string[] => Array.from(html.matchAll(/<div id="([\w-]+)" class="([^"]*)"/g))
    .filter((match) => match[2].split(" ").includes(cls)).map((match) => match[1]).sort();
  expect(marked("modal-page-full")).toEqual(["custom-effect-designer-modal", "layout-designer-modal"]);
  expect(marked("modal-page")).toEqual([
    "blend-add-models-modal", "blend-editor-modal", "custom-effect-designer-modal", "eq-modal", "layout-designer-modal", "midi-modal",
    "preset-details-modal", "resource-browser-modal", "tone-sharing-pack-modal", "tone-sharing-pack-view-modal", "tone-sharing-publish-modal",
  ]);
});

describe("on a phone held sideways", () => {
  const css = readFileSync("css/compact/modal-pages-short.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  const html = ["eq-modal", "blend-editor-modal", "tone-sharing-publish-modal", "tone-sharing-pack-modal"]
    .map((file) => readFileSync(`ui-components/modals/${file}.html`, "utf8")).join("\n");

  it("lays out four pages afresh, and nothing on a taller screen or in the full window", () => {
    const selectors = Array.from(css.matchAll(/([^{}]+)\{/g)).map((match) => match[1].trim()).filter((selector) => !selector.startsWith("@"));
    expect(selectors.length).toBeGreaterThan(20);
    selectors.forEach((selector) => {
      expect(selector).toMatch(/^html\[data-compact-short\] (:is\()?#(eq|blend-editor|tone-sharing-publish|tone-sharing-pack)-modal/);
      expect(selector).not.toContain("practice");
    });
  });

  it("names only parts these pages have, so none is left where the taller page had it", () => {
    // Made by the scripts: the band controls, the blend's table and the tag chips.
    const made = readFileSync("ts/eqPanel.ts", "utf8") + readFileSync("ts/eqBandStrip.ts", "utf8") + readFileSync("ts/blendEditor/table.ts", "utf8")
      + readFileSync("ts/signalPath/paramsPanel/enumPicker.ts", "utf8") + readFileSync("ts/toneSharingPanel/publish.ts", "utf8");
    const names = new Set(Array.from(css.matchAll(/[.#]([a-z][\w-]*[a-z])/g)).map((match) => match[1]));
    names.forEach((name) => expect(html + made, name).toContain(name));
  });

  it("keeps the Try strip and its note together, to be a column beside the table", () => {
    const host = document.createElement("div");
    host.innerHTML = html;
    const side = host.querySelector(".blend-editor-side");
    expect(Array.from(side?.children ?? []).map((child) => child.className)).toEqual(["blend-editor-try", "blend-test-note"]);
    // The name field takes the title's place on screen; the title still names the dialog.
    expect(host.querySelector(".blend-editor-modal")?.getAttribute("aria-labelledby")).toBe(host.querySelector("#blend-editor-modal h3")?.id);
  });
});
