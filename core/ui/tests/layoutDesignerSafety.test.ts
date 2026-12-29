import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ts/bridge.js", () => ({ postMessage: vi.fn(), setAppSetting: vi.fn() }));
vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn() }));

import { postMessage } from "../ts/bridge.js";
import { initializeDialogModals } from "../ts/dialogs.js";
import { layoutDesigner } from "../ts/layoutDesigner.js";
import type { EffectLayout, LayoutBackground } from "../ts/layoutTypes.js";
import { EffectTypeRegistry } from "../ts/presetV2.js";
import { setLayoutPreference } from "../ts/layoutPreferences.js";
import { showNotification } from "../ts/notifications.js";
import { uiState } from "../ts/state.js";
import type { GraphNode, Preset } from "../ts/types.js";
import { readPagePart } from "./pageParts";


function el<T extends HTMLElement = HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`#${id} missing`);
  return found as T;
}

const designerOpen = () => el("layout-designer-modal").style.display !== "none";
const dialogOpen = () => el("dialog-modal").style.display !== "none";
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
const pressKey = (key: string, options: KeyboardEventInit = {}, target: EventTarget = document.body) =>
  target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...options }));
const add = (choice: string) => document.querySelector<HTMLElement>(`#layout-designer-add-panel [data-add="${choice}"]`)!.click();
const pointer = (target: EventTarget, type: string, at: { x: number; y: number }) =>
  target.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, pointerId: 1, pointerType: "mouse", buttons: type === "pointerup" ? 0 : 1, clientX: at.x, clientY: at.y }));
/** A press on the surface, which selects what is under it. */
const press = (selector: string) => {
  const target = document.querySelector<HTMLElement>(selector)!;
  pointer(target, "pointerdown", { x: 10, y: 10 });
  pointer(target, "pointerup", { x: 10, y: 10 });
};
const saved = () => layoutDesigner.handleSaveResult({ layoutId: sentSaves().at(-1)?.layoutId, ok: true });
const unsavedShown = () => !el("layout-designer-unsaved").hidden;
const setValue = (id: string, value: string) => {
  const field = el<HTMLInputElement>(id);
  field.value = value;
  field.dispatchEvent(new Event("change", { bubbles: true }));
};

function layoutWith(backgrounds: LayoutBackground[] = []): EffectLayout {
  return {
    effectType: "delay_digital",
    layoutId: "layout-under-test",
    version: 1,
    name: "Echo Face",
    dimensions: { width: 400, height: 280 },
    backgrounds,
    controls: [],
    overlays: [],
    textLabels: [],
  };
}

function sentSaves(): Array<{ layoutId?: string; layout?: EffectLayout }> {
  return vi.mocked(postMessage).mock.calls
    .map(([message]) => message as { type: string; layoutId?: string; layout?: EffectLayout })
    .filter((message) => message.type === "saveEffectLayout");
}

describe("layout designer: nothing is lost by accident", () => {
  beforeAll(() => {
    document.body.innerHTML = [
      readPagePart("modals/layout-designer-modal.html"),
      readPagePart("modals/dialog-modal.html"),
    ].join("\n");
    initializeDialogModals();
    // The designer draws a control as the panel does, which draws only the effect's own parameters.
    const delay = EffectTypeRegistry.resolve("delay_digital");
    EffectTypeRegistry.register(delay, {
      type: delay,
      displayName: "Digital Delay",
      category: "delay",
      requiresResource: false,
      parameters: [{ key: "time", name: "Time", default: 0.3, min: 0, max: 2, unit: "s" }],
    });
    HTMLCanvasElement.prototype.getContext = (() => null) as typeof HTMLCanvasElement.prototype.getContext;
  });

  beforeEach(() => {
    vi.mocked(postMessage).mockClear();
    uiState.layoutLibrary = { byEffectType: {}, defaults: {}, images: [] };
    if (designerOpen()) layoutDesigner.close();
  });

  it("closes without asking when nothing changed", async () => {
    layoutDesigner.open("delay_digital", layoutWith());
    el("layout-designer-close").click();
    await flush();
    expect(dialogOpen()).toBe(false);
    expect(designerOpen()).toBe(false);
  });

  it("asks before × or Escape throws edits away", async () => {
    layoutDesigner.open("delay_digital", layoutWith());
    add("background");

    el("layout-designer-close").click();
    await flush();
    expect(dialogOpen()).toBe(true);
    el("dialog-cancel").click(); // Keep editing
    await flush();
    expect(designerOpen()).toBe(true);

    el("layout-designer-close").click();
    await flush();
    expect(dialogOpen()).toBe(true);

    // Escape answers the dialog, and must not also close the designer underneath it.
    pressKey("Escape");
    await flush();
    expect(dialogOpen()).toBe(false);
    expect(designerOpen()).toBe(true);

    // With nothing selected, Escape asks to close.
    pressKey("Escape"); // deselect the new layer
    pressKey("Escape");
    await flush();
    expect(dialogOpen()).toBe(true);
    el("dialog-other").click(); // Don't save
    await flush();
    expect(designerOpen()).toBe(false);
  });

  it("asks when only the name field was edited", async () => {
    layoutDesigner.open("delay_digital", layoutWith());
    const name = el<HTMLInputElement>("layout-designer-name");
    name.focus();
    name.value = "Renamed"; // and still being typed
    el("layout-designer-close").click();
    await flush();
    expect(dialogOpen()).toBe(true);
    el("dialog-other").click(); // Don't save
    await flush();
  });

  it("adds a layer under the remaining one after the bottom layer is deleted", async () => {
    layoutDesigner.open("delay_digital", layoutWith([
      { layerIndex: 0, type: "color", value: "#111111" },
      { layerIndex: 1, type: "color", value: "#222222" },
    ]));
    press(".layout-designer-background.layer-0");
    pressKey("Delete");
    add("background");
    el("layout-designer-save").click();
    await flush();

    const saved = sentSaves().at(-1)?.layout;
    expect(saved?.backgrounds.map((bg) => [bg.layerIndex, bg.value]).sort()).toEqual([[0, "#1a1a2e"], [1, "#222222"]]);
    layoutDesigner.handleSaveResult({ layoutId: "layout-under-test", ok: true });
  });

  it("separates layers an older build saved with the same index", async () => {
    layoutDesigner.open("delay_digital", layoutWith([
      { layerIndex: 1, type: "color", value: "#111111" },
      { layerIndex: 1, type: "color", value: "#222222" },
    ]));
    expect(document.querySelectorAll(".layout-designer-background.layer-0")).toHaveLength(1);
    expect(document.querySelectorAll(".layout-designer-background.layer-1")).toHaveLength(1);
    layoutDesigner.close();
  });

  it("keeps the layout's id and name through Reset, so Save overwrites it", async () => {
    layoutDesigner.open("delay_digital", layoutWith([{ layerIndex: 0, type: "color", value: "#111111" }]));
    el("layout-designer-reset").click();
    el("layout-designer-save").click();
    await flush();

    const sent = sentSaves().at(-1);
    expect(sent?.layoutId).toBe("layout-under-test");
    expect(sent?.layout?.name).toBe("Echo Face");
    expect(sent?.layout?.backgrounds).toEqual([]);
    saved();
    expect(designerOpen()).toBe(true);
    expect(unsavedShown()).toBe(false);
  });

  it("brings the Controls choice back in line on undo", () => {
    layoutDesigner.open("delay_digital", layoutWith());
    setValue("prop-layout-controls", "standard");
    expect(document.querySelector(".layout-default-controls-frame")).not.toBeNull();
    el("layout-designer-undo").click();
    expect(el<HTMLSelectElement>("prop-layout-controls").value).toBe("placed");
    expect(document.querySelector(".layout-default-controls-frame")).toBeNull();
  });

  // The sidebar's Remove and Delete buttons used to push no undo step, unlike the Delete key.
  it("lets the sidebar's Remove Background be undone", () => {
    layoutDesigner.open("delay_digital", layoutWith([{ layerIndex: 0, type: "color", value: "#111111" }]));
    press(".layout-designer-background.layer-0");
    el("prop-delete-bg").click();
    expect(document.querySelectorAll(".layout-designer-background")).toHaveLength(0);

    el("layout-designer-undo").click();
    expect(document.querySelectorAll(".layout-designer-background")).toHaveLength(1);
    layoutDesigner.close();
  });

  it("lets the sidebar's Delete Label be undone", () => {
    layoutDesigner.open("delay_digital", layoutWith());
    add("label");
    el("prop-delete-label").click();
    expect(document.querySelectorAll(".layout-text-label")).toHaveLength(0);

    el("layout-designer-undo").click();
    expect(document.querySelectorAll(".layout-text-label")).toHaveLength(1);
    layoutDesigner.close();
  });

  it("sets the layout's label and value colours, and a control's own over them", async () => {
    const layout = layoutWith();
    layout.controls = [{ paramKey: "time", type: "knob", position: { x: 0, y: 0 } }];
    layoutDesigner.open("delay_digital", layout);
    const placeholder = () => document.querySelector<HTMLElement>(".layout-control-placeholder")!;

    setValue("prop-layout-label-color", "#112233");
    setValue("prop-layout-value-color", "#445566");
    expect(placeholder().querySelector<HTMLElement>(".custom-control-label")!.style.color).toBe("rgb(17, 34, 51)");
    expect(placeholder().querySelector<HTMLElement>(".node-param-value")!.style.color).toBe("rgb(68, 85, 102)");

    press(".layout-control-placeholder");
    expect(el<HTMLInputElement>("prop-value-color").value).toBe("#445566"); // shows the inherited colour
    setValue("prop-value-color", "#ffffff");
    expect(placeholder().querySelector<HTMLElement>(".node-param-value")!.style.color).toBe("rgb(255, 255, 255)");
    el("prop-value-color-reset").click();
    expect(placeholder().querySelector<HTMLElement>(".node-param-value")!.style.color).toBe("rgb(68, 85, 102)");
    setValue("prop-value-color", "#ffffff");

    el("layout-designer-save").click();
    await flush();
    const saved = sentSaves().at(-1)?.layout;
    expect([saved?.controlLabelColor, saved?.controlValueColor]).toEqual(["#112233", "#445566"]);
    expect(saved?.controls[0].style).toMatchObject({ valueColor: "#ffffff" });
    expect(saved?.controls[0].style?.labelColor).toBeUndefined();
    layoutDesigner.handleSaveResult({ layoutId: "layout-under-test", ok: true });
  });

  it("duplicates into a new layout, leaving the original as it was saved", async () => {
    const original = layoutWith();
    original.controls = [{ paramKey: "time", type: "knob", position: { x: 8, y: 8 } }];
    uiState.layoutLibrary.byEffectType.delay_digital = [{ layoutId: "layout-under-test", layout: structuredClone(original), isDefault: true }];
    layoutDesigner.open("delay_digital", original);
    expect(el<HTMLButtonElement>("layout-designer-delete").disabled).toBe(false);

    add("label"); // an edit made before duplicating goes to the copy
    el("layout-designer-duplicate").click();
    expect(el<HTMLInputElement>("layout-designer-name").value).toBe("Echo Face (copy)");
    expect(el<HTMLButtonElement>("layout-designer-undo").disabled).toBe(true); // cannot undo back onto the original
    expect(el<HTMLButtonElement>("layout-designer-delete").disabled).toBe(true);

    el("layout-designer-save").click();
    await flush();
    const sent = sentSaves().at(-1);
    expect(sent?.layoutId).toBeTruthy();
    expect(sent?.layoutId).not.toBe("layout-under-test");
    expect(sent?.layout?.name).toBe("Echo Face (copy)");
    expect(sent?.layout?.textLabels).toHaveLength(1);
    expect(sent?.layout?.controls).toHaveLength(1);
    expect(uiState.layoutLibrary.byEffectType.delay_digital[0].layout.textLabels).toHaveLength(0);
    layoutDesigner.handleSaveResult({ layoutId: sent?.layoutId, ok: true });
  });

  it("keeps redo through a press on an element that does not move it", () => {
    // A press used to be an undo step from the mousedown, which cleared the redo stack: undo,
    // then click to select something, and the undone edit was gone for good.
    layoutDesigner.open("delay_digital", layoutWith());
    add("label");
    add("label");
    el("layout-designer-undo").click();
    expect(document.querySelectorAll(".layout-text-label")).toHaveLength(1);

    press(".layout-text-label");

    el("layout-designer-redo").click();
    expect(document.querySelectorAll(".layout-text-label")).toHaveLength(2);
    layoutDesigner.close();
  });

  it("moves an element as one step, and Escape during the drag puts it back", () => {
    const layout = layoutWith();
    layout.textLabels = [{ id: "l", text: "ECHO", position: { x: 40, y: 40 }, fontSize: 14 }];
    layoutDesigner.open("delay_digital", layout);
    const label = () => document.querySelector<HTMLElement>(".layout-text-label")!;
    const drag = () => {
      pointer(label(), "pointerdown", { x: 0, y: 0 });
      pointer(label(), "pointermove", { x: 30, y: 30 });
      pointer(label(), "pointermove", { x: 80, y: 80 });
    };
    drag();
    expect(label().style.left).toBe("120px");
    pressKey("Escape");
    expect(label().style.left).toBe("40px");
    expect(unsavedShown()).toBe(false);

    drag();
    pointer(label(), "pointerup", { x: 80, y: 80 });
    expect(label().style.left).toBe("120px");
    el("layout-designer-undo").click();
    expect(label().style.left).toBe("40px");
    expect(el<HTMLButtonElement>("layout-designer-undo").disabled).toBe(true);
    expect(el<HTMLInputElement>("prop-label-pos-x").value).toBe("40"); // still selected
  });

  it("joins a run of arrow keys into one step, and shows where the element is", () => {
    const layout = layoutWith();
    layout.textLabels = [{ id: "l", text: "ECHO", position: { x: 40, y: 40 }, fontSize: 14 }];
    layoutDesigner.open("delay_digital", layout);
    press(".layout-text-label");
    for (let i = 0; i < 3; ++i) pressKey("ArrowRight");
    pressKey("ArrowDown", { shiftKey: true });
    expect([el<HTMLInputElement>("prop-label-pos-x").value, el<HTMLInputElement>("prop-label-pos-y").value]).toEqual(["43", "48"]);
    pressKey("z", { ctrlKey: true });
    expect(el<HTMLInputElement>("prop-label-pos-x").value).toBe("40");
    expect(unsavedShown()).toBe(false);
  });

  it("keeps a value still being typed when another element is picked, or the layout is saved", async () => {
    const layout = layoutWith();
    layout.textLabels = [{ id: "l", text: "ECHO", position: { x: 40, y: 40 }, fontSize: 14 }];
    layoutDesigner.open("delay_digital", layout);
    press(".layout-text-label");
    const type = (id: string, value: string) => {
      el<HTMLInputElement>(id).focus();
      el<HTMLInputElement>(id).value = value;
    };
    type("prop-label-pos-x", "77");
    document.querySelector<HTMLElement>(".layout-layer-item")!.click();
    expect(document.querySelector<HTMLElement>(".layout-text-label")!.style.left).toBe("77px");

    type("layout-designer-name", "Renamed");
    pressKey("s", { ctrlKey: true }, el("layout-designer-name"));
    await flush();
    expect(sentSaves().at(-1)?.layout).toMatchObject({ name: "Renamed", textLabels: [{ position: { x: 77 } }] });
    saved();
  });

  it("goes back one step at a time with Escape: the preview, the selection, then the designer", async () => {
    layoutDesigner.open("delay_digital", layoutWith([{ layerIndex: 0, type: "color", value: "#111111" }]));
    press(".layout-designer-background.layer-0");
    pressKey("p");
    expect(el("layout-designer-canvas").classList.contains("preview-mode")).toBe(true);
    pressKey("Escape");
    expect(el("layout-designer-canvas").classList.contains("preview-mode")).toBe(false);
    expect(document.querySelector(".layout-designer-background.selected")).not.toBeNull();
    pressKey("Escape");
    expect(document.querySelector(".layout-designer-background.selected")).toBeNull();
    expect(designerOpen()).toBe(true);
    pressKey("Escape");
    await flush();
    expect(designerOpen()).toBe(false);
  });

  it("changes nothing in preview", () => {
    const layout = layoutWith();
    layout.textLabels = [{ id: "l", text: "ECHO", position: { x: 40, y: 40 }, fontSize: 14 }];
    layoutDesigner.open("delay_digital", layout);
    press(".layout-text-label");
    el("layout-designer-preview-toggle").click();
    pressKey("Delete");
    pressKey("ArrowRight");
    pressKey("x", { ctrlKey: true });
    el("layout-designer-preview-toggle").click();
    expect(document.querySelector<HTMLElement>(".layout-text-label")!.style.left).toBe("40px");
    expect(unsavedShown()).toBe(false);
  });

  it("sizes a knob from its Diameter, and gives an emptied one its own size back", () => {
    const layout = layoutWith();
    layout.controls = [{ paramKey: "time", type: "knob", position: { x: 40, y: 40 } }];
    layoutDesigner.open("delay_digital", layout);
    press('[data-element="control:time"]');
    setValue("prop-knob-diameter", "72");
    expect(document.querySelector<HTMLElement>('[data-element="control:time"] .knob')!.getAttribute("style")).toContain("zoom: 1.8947");
    setValue("prop-knob-diameter", "9999");
    expect(el<HTMLInputElement>("prop-knob-diameter").value).toBe("512");
    setValue("prop-knob-diameter", "");
    expect(document.querySelector<HTMLElement>('[data-element="control:time"] .knob')!.getAttribute("style")).not.toContain("zoom");
  });

  it("changes the effect's own model in preview, and follows what is chosen there", () => {
    const amp = EffectTypeRegistry.resolve("amp_nam");
    EffectTypeRegistry.register(amp, { type: amp, displayName: "Amp", category: "amp", requiresResource: true, resourceType: "nam", parameters: [] });
    const node = { id: "amp-1", type: amp, params: {}, resources: [{ type: "nam", id: "first" }] } as unknown as GraphNode;
    uiState.activePresetDraft = { id: "p", graph: { nodes: [node], edges: [] } } as unknown as Preset;
    uiState.resourceLibrary = { nam: [{ id: "first", type: "nam", name: "First Amp", filePath: "a.nam" }, { id: "second", type: "nam", name: "Second Amp", filePath: "b.nam" }] } as unknown as typeof uiState.resourceLibrary;
    const layout = { ...layoutWith(), effectType: "amp_nam" };
    layout.controls = [{ paramKey: "__resource__:primary:0", type: "dropdown", bindingType: "resource", resourceType: "nam", resourceIndex: 0, position: { x: 20, y: 20 } }];
    layoutDesigner.open("amp_nam", layout, { nodeId: "amp-1" });
    pressKey("p");
    const name = () => document.querySelector("#layout-designer-canvas .resource-picker-label")!.textContent;
    expect(name()).toContain("First Amp");

    document.querySelector<HTMLElement>("#layout-designer-canvas .resource-clear-btn")!.click();
    expect(vi.mocked(postMessage).mock.calls.map(([message]) => message)).toContainEqual(expect.objectContaining({ nodeId: "amp-1", resourceType: "nam", resourceId: "" }));

    node.resources = [{ type: "nam", id: "second" }] as unknown as GraphNode["resources"];
    layoutDesigner.chainChanged();
    expect(name()).toContain("Second Amp");
    expect(unsavedShown()).toBe(false);
    uiState.activePresetDraft = null;
  });

  it("opens a factory layout as a copy, so saving leaves the original", async () => {
    const factory = layoutWith();
    uiState.layoutLibrary.byEffectType.delay_digital = [{ layoutId: "layout-under-test", layout: factory, isDefault: true, isFactory: true }];
    layoutDesigner.open("delay_digital", factory);
    expect(el<HTMLInputElement>("layout-designer-name").value).toBe("Echo Face (copy)");
    expect(vi.mocked(showNotification)).toHaveBeenCalled();
    pressKey("s", { ctrlKey: true });
    await flush();
    expect(sentSaves().at(-1)?.layoutId).not.toBe("layout-under-test");
    saved();
    expect(el<HTMLButtonElement>("layout-designer-delete").disabled).toBe(false);
  });

  it("says in the question how many choices go with a layout, and closes once it is deleted", async () => {
    const own = layoutWith();
    uiState.layoutLibrary.byEffectType.delay_digital = [{ layoutId: "layout-under-test", layout: own, isDefault: true }];
    setLayoutPreference({ lookupKey: "delay_digital", scope: "effectType", layoutId: "layout-under-test" });
    layoutDesigner.open("delay_digital", own);
    el("layout-designer-delete").click();
    await flush();
    expect(el("dialog-modal").textContent).toMatch(/Echo Face[^]*1 /);
    el("dialog-ok").click();
    await flush();
    expect(designerOpen()).toBe(false);
    expect(uiState.layoutLibrary.byEffectType.delay_digital).toBeUndefined();
  });

  it("keeps showing why a save failed until the next one", async () => {
    layoutDesigner.open("delay_digital", layoutWith());
    el("layout-designer-save").click();
    await flush();
    layoutDesigner.handleSaveResult({ layoutId: "layout-under-test", ok: false, message: "disk full" });
    expect(el("layout-designer-message").textContent).toContain("disk full");
    add("label");
    expect(el("layout-designer-message").hidden).toBe(false);
    el("layout-designer-save").click();
    await flush();
    expect(el("layout-designer-message").hidden).toBe(true);
    saved();
  });
});
