import { describe, expect, it } from "vitest";
import { addToLayout, createDefaultLayout, uniqueLayoutName } from "../ts/layoutDesigner/addList.js";
import { hexToHsl, hslToHex } from "../ts/layoutDesigner/colourField.js";
import { EditHistory, MAX_UNDO_STEPS } from "../ts/layoutDesigner/editHistory.js";
import { elementMenuItems } from "../ts/layoutDesigner/elementMenu.js";
import {
  copyElement, elementExists, elementName, isMissingControl, pasteElement, removeElement, restackElement, setElementPosition, type ElementNames,
} from "../ts/layoutDesigner/elements.js";
import { centredSpot, clampPan, fitZoom, freeSpot, keepPointInside, resizeBox, snapMove } from "../ts/layoutDesigner/geometry.js";
import { runShortcut, type DesignerActions } from "../ts/layoutDesigner/shortcuts.js";
import { statusText } from "../ts/layoutDesigner/statusLine.js";
import { fittedSize, parseGradient } from "../ts/layoutDesigner/thumbnail.js";
import type { EffectLayout } from "../ts/layoutTypes.js";
import type { ParameterDef } from "../ts/presetV2.js";

const param = (key: string, more: Partial<ParameterDef> = {}): ParameterDef => ({ key, name: key.toUpperCase(), default: 0, min: 0, max: 1, unit: "amount", ...more });
const CANVAS = { width: 400, height: 280 };

function layout(more: Partial<EffectLayout> = {}): EffectLayout {
  return { effectType: "fx", version: 1, name: "Face", dimensions: { ...CANVAS }, backgrounds: [], controls: [], overlays: [], textLabels: [], ...more };
}

const NAMES: ElementNames = {
  paramDefs: [param("gain"), param("tone"), param("bias", { advanced: true })],
  resources: [{ controlKey: "__resource__:primary:0", displayName: "Model", resourceType: "nam", resourceIndex: 0, allowBrowseFile: true }],
};
const NOWHERE = { taken: [], viewCentre: { x: 200, y: 140 } };

describe("undo steps", () => {
  const setup = () => {
    let time = 0;
    const design = layout();
    const history = new EditHistory(() => time);
    history.reset(design);
    const edit = (width: number, key: string | null, after = 0) => {
      time += after;
      design.dimensions.width = width;
      return history.record(design, key);
    };
    return { design, history, edit };
  };

  it("records nothing for an edit that changed nothing, and keeps redo through it", () => {
    const { design, history, edit } = setup();
    expect(edit(400, "w")).toBe(false);
    edit(410, null);
    design.dimensions.width = history.undo()!.dimensions.width;
    expect(edit(400, null)).toBe(false);
    expect([history.undoCount, history.redoCount]).toEqual([0, 1]);
  });

  it("joins edits of one property within a second, and no others", () => {
    const { history, edit } = setup();
    edit(401, "layout/width");
    edit(402, "layout/width", 900);
    edit(403, "layout/width", 900);
    expect(history.undoCount).toBe(1);
    edit(404, "layout/width", 1001);
    edit(405, "layout/height");
    edit(406, null);
    edit(407, null);
    expect(history.undoCount).toBe(5);
  });

  it("makes one step of a held slider or picker however long it takes", () => {
    const { history, edit } = setup();
    history.hold();
    edit(401, "layout/width");
    edit(402, "layout/width", 5000);
    edit(403, "layout/width", 5000);
    history.release();
    expect(history.undoCount).toBe(1);
    expect(history.undo()?.dimensions.width).toBe(400);
    expect(history.redo()?.dimensions.width).toBe(403);
  });

  it("keeps the last fifty", () => {
    const { history, edit } = setup();
    for (let i = 1; i <= MAX_UNDO_STEPS + 5; ++i) edit(400 + i, null);
    expect(history.undoCount).toBe(MAX_UNDO_STEPS);
  });
});

describe("placing elements", () => {
  const box = (x: number, y: number, width = 40, height = 20) => ({ x, y, width, height });

  it("keeps an element inside by its drawn size, and does not throw in one that is outside", () => {
    expect(keepPointInside({ x: 390, y: -5 }, { width: 80, height: 70 }, CANVAS, { x: 0, y: 0 })).toEqual({ x: 320, y: 0 });
    expect(keepPointInside({ x: 370, y: 10 }, { width: 80, height: 70 }, CANVAS, { x: 360, y: 10 })).toEqual({ x: 360, y: 10 });
    expect(keepPointInside({ x: 350, y: 10 }, { width: 80, height: 70 }, CANVAS, { x: 360, y: 10 })).toEqual({ x: 350, y: 10 });
  });

  it("lines up with other elements with the grid off, and with neither held off", () => {
    const others = [box(103, 50)];
    expect(snapMove(box(101, 200), others, CANVAS, { grid: null, reach: 6 })).toMatchObject({ point: { x: 103 }, guides: { vertical: [103] } });
    expect(snapMove(box(101, 200), others, CANVAS, { grid: null, reach: null }).point).toEqual({ x: 101, y: 200 });
    expect(snapMove(box(61, 203), [], CANVAS, { grid: 8, reach: null }).point).toEqual({ x: 64, y: 200 });
  });

  it("sizes from a corner with the opposite one still, no smaller than 16 px and inside the layout", () => {
    const start = box(100, 100, 60, 40);
    expect(resizeBox(start, "bottom-right", { x: 20, y: 10 }, CANVAS, null)).toEqual(box(100, 100, 80, 50));
    expect(resizeBox(start, "top-left", { x: 200, y: 200 }, CANVAS, null)).toEqual(box(144, 124, 16, 16));
    expect(resizeBox(start, "bottom-right", { x: 900, y: 900 }, CANVAS, null)).toEqual(box(100, 100, 300, 180));
  });

  it("finds a free spot for a control, and the middle of the view for decoration", () => {
    const first = freeSpot({ width: 80, height: 70 }, [], CANVAS, 8);
    const second = freeSpot({ width: 80, height: 70 }, [{ ...first, width: 80, height: 70 }], CANVAS, 8);
    expect(first).toEqual({ x: 16, y: 16 });
    expect(second.x).toBeGreaterThanOrEqual(first.x + 80);
    // No room for the whole margin: nearer to the edge before the middle.
    const crowded = [{ x: 40, y: 64, width: 320, height: 148 }];
    expect(freeSpot({ width: 180, height: 48 }, crowded, CANVAS, 8)).toEqual({ x: 8, y: 8 });
    expect(freeSpot({ width: 180, height: 64 }, crowded, CANVAS, 8)).toEqual({ x: 0, y: 0 });
    const covered = { x: 0, y: 0, ...CANVAS };
    const middle = freeSpot({ width: 80, height: 72 }, [covered], CANVAS, 8);
    expect(freeSpot({ width: 80, height: 72 }, [covered, { ...middle, width: 80, height: 72 }], CANVAS, 8)).toEqual({ x: middle.x + 16, y: middle.y + 16 });
    expect(centredSpot({ x: 390, y: 10 }, { width: 64, height: 64 }, CANVAS, 8)).toEqual({ x: 336, y: 0 });
  });

  it("fits the whole layout in view, and keeps it from being lost off the side", () => {
    expect(fitZoom({ width: 1200, height: 576 }, { width: 900, height: 780 }, 24, 1)).toBe(0.7);
    expect(fitZoom(CANVAS, { width: 900, height: 780 }, 24, 1)).toBe(1);
    expect(clampPan(-9999, 400, 900, 24)).toBe(250);
    expect(clampPan(-9999, 1000, 900, 24)).toBe(-124);
  });
});

describe("what can be done with an element", () => {
  const full = () => layout({
    controls: [{ paramKey: "gain", type: "knob", position: { x: 8, y: 8 } }, { paramKey: "old", type: "knob", position: { x: 80, y: 8 } }],
    textLabels: [{ id: "l", text: "ECHO", position: { x: 0, y: 0 }, fontSize: 14 }],
    backgrounds: [{ layerIndex: 0, type: "color", value: "#111111" }, { layerIndex: 1, type: "color", value: "#222222" }],
  });

  it("copies text under a new id, and a control only when it is not there already", () => {
    const l = full();
    const copied = copyElement(l, { type: "label", id: "l" })!;
    const pasted = pasteElement(l, copied, 16);
    expect(l.textLabels[1]).toMatchObject({ text: "ECHO", position: { x: 16, y: 16 } });
    expect(pasted).toEqual({ type: "label", id: l.textLabels[1].id });
    expect(l.textLabels[1].id).not.toBe("l");

    const control = copyElement(l, { type: "control", paramKey: "gain" })!;
    expect(pasteElement(l, control, 16)).toBeNull();
    expect(removeElement(l, { type: "control", paramKey: "gain" })).toBe(true);
    expect(pasteElement(l, control, 0)).toEqual({ type: "control", paramKey: "gain" });
  });

  it("swaps the two backgrounds, and follows the one that moved", () => {
    const l = full();
    expect(restackElement(l, { type: "background", layerIndex: 0 }, true)).toEqual({ type: "background", layerIndex: 1 });
    expect(l.backgrounds.find((bg) => bg.layerIndex === 1)?.value).toBe("#111111");
    expect(restackElement(l, { type: "background", layerIndex: 1 }, true)).toEqual({ type: "background", layerIndex: 1 });
  });

  it("leaves what does not apply out of the menu", () => {
    const ids = (element: Parameters<typeof elementMenuItems>[1], l = full()) => elementMenuItems(l, element, true).map((item) => item.id);
    expect(ids({ type: "control", paramKey: "gain" })).toEqual(["cut", "copy", "paste", "forward", "delete"]);
    expect(ids({ type: "label", id: "l" })).toEqual(["cut", "copy", "paste", "duplicate", "delete"]);
    expect(ids({ type: "background", layerIndex: 1 })).toEqual(["paste", "backward", "delete"]);
    expect(ids({ type: "defaultControls" }, layout({ useDefaultControls: true }))).toEqual(["paste"]);
    expect(ids(null)).toEqual(["paste", "add"]);
  });

  it("marks a control whose parameter the effect does not have", () => {
    const l = full();
    expect(l.controls.map((control) => isMissingControl(control, NAMES))).toEqual([false, true]);
    expect(elementName(l, { type: "control", paramKey: "old" }, NAMES)).toEqual({ name: "old", kind: "Missing" });
  });

  it("hides placed controls while the standard ones are used, and changes nothing for a drag that got nowhere", () => {
    const l = full();
    l.useDefaultControls = true;
    expect(elementExists(l, { type: "control", paramKey: "gain" })).toBe(false);
    setElementPosition(l, { type: "defaultControls" }, { x: 0, y: 0 });
    expect(l.defaultControlsOffset).toBeUndefined();
    setElementPosition(l, { type: "defaultControls" }, { x: 8, y: 0 });
    expect(l.defaultControlsOffset).toEqual({ x: 8, y: 0 });
  });
});

describe("adding", () => {
  it("starts a new layout with the main parameters only, in rows of four", () => {
    const made = createDefaultLayout("fx", [param("a"), param("b"), param("c"), param("d"), param("e"), param("f", { advanced: true })]);
    expect(made.controls.map((control) => control.paramKey)).toEqual(["a", "b", "c", "d", "e"]);
    expect(made.controls[3].position.y).toBe(made.controls[0].position.y);
    expect(made.controls[4].position.x).toBe(made.controls[0].position.x);
    expect(createDefaultLayout("fx", [param("f", { advanced: true })]).controls).toHaveLength(1);
  });

  it("numbers the name when another layout of the effect has it", () => {
    expect(uniqueLayoutName("Delay", [])).toBe("Delay");
    expect(uniqueLayoutName("Delay", ["delay", "Delay 2"])).toBe("Delay 3");
  });

  it("adds all that is left without one landing on another, and a footswitch that switches", () => {
    const l = layout();
    expect(addToLayout(l, { type: "all" }, NAMES, NOWHERE)).toBeNull();
    expect(l.controls.map((control) => control.paramKey)).toEqual(["__resource__:primary:0", "gain", "tone", "bias"]);
    expect(new Set(l.controls.map(({ position }) => `${position.x},${position.y}`)).size).toBe(4);
    expect(addToLayout(l, { type: "footswitch" }, NAMES, NOWHERE)?.type).toBe("overlay");
    expect(l.overlays?.[0]).toMatchObject({ size: { width: 64, height: 64 }, style: { toggleBypassOnClick: true } });
  });

  it("has room for two backgrounds", () => {
    const l = layout();
    expect(addToLayout(l, { type: "background" }, NAMES, NOWHERE)).toEqual({ type: "background", layerIndex: 0 });
    expect(addToLayout(l, { type: "background" }, NAMES, NOWHERE)).toEqual({ type: "background", layerIndex: 1 });
    expect(addToLayout(l, { type: "background" }, NAMES, NOWHERE)).toBeNull();
  });
});

describe("the keys", () => {
  const run = (key: string, options: KeyboardEventInit = {}, target: HTMLElement = document.body) => {
    const did: string[] = [];
    const actions = new Proxy({}, { get: (_, name) => (...args: unknown[]) => { did.push([String(name), ...args].join(" ")); } }) as DesignerActions;
    let used = false;
    document.body.append(target === document.body ? "" : target);
    target.addEventListener("keydown", (event) => { used = runShortcut(event, actions); }, { once: true });
    target.dispatchEvent(new KeyboardEvent("keydown", { key, ...options }));
    return used ? did.join() : null;
  };

  it("leaves a field its own keys, but saves from anywhere", () => {
    const field = document.createElement("input");
    expect(run("Delete", {}, field)).toBeNull();
    expect(run("ArrowLeft", {}, field)).toBeNull();
    expect(run("z", { ctrlKey: true }, field)).toBeNull();
    expect(run("g", {}, field)).toBeNull();
    expect(run("s", { ctrlKey: true }, field)).toBe("save");
  });

  it("nudges by one, or with Shift by a grid step", () => {
    expect(run("ArrowLeft")).toBe("nudge -1 0 false");
    expect(run("ArrowDown", { shiftKey: true })).toBe("nudge 0 1 true");
  });

  it("undoes and redoes", () => {
    expect(run("z", { ctrlKey: true })).toBe("undo");
    expect(run("Z", { ctrlKey: true, shiftKey: true })).toBe("redo");
    expect(run("y", { ctrlKey: true })).toBe("redo");
  });

  it("leaves a list its arrows", () => {
    expect(run("ArrowDown", {}, document.createElement("select"))).toBeNull();
    expect(run("Escape", {}, document.createElement("select"))).toBe("goBack");
  });
});

describe("the status line", () => {
  const state = { layout: layout({ controls: [{ paramKey: "gain", type: "knob", position: { x: 8, y: 12 } }] }), names: NAMES, size: { width: 80, height: 68 }, previewing: false, isLive: false, short: false };

  it("says what is selected, where and how large, and leaves the keys out when short", () => {
    const selected = { type: "control" as const, paramKey: "gain" };
    expect(statusText({ ...state, selected, short: true })).toBe("Knob: GAIN  ·  x 8  y 12  ·  80×68");
    expect(statusText({ ...state, selected })).toContain("Arrows nudge");
    expect(statusText({ ...state, selected: null, short: true })).toBe("Layout 400 × 280");
  });

  it("says in preview when there is no effect to play", () => {
    expect(statusText({ ...state, selected: null, previewing: true })).not.toBe(statusText({ ...state, selected: null, previewing: true, isLive: true }));
  });
});

describe("the thumbnail", () => {
  it("reads a gradient's direction and colours, brackets and all", () => {
    expect(parseGradient("linear-gradient(to right, rgba(0, 0, 0, 0.5) 10%, #fff)")).toEqual({
      radial: false, angle: 90, stops: [{ colour: "rgba(0, 0, 0, 0.5)", at: 0.1 }, { colour: "#fff", at: 1 }],
    });
    expect(parseGradient("linear-gradient(#000, #888, #fff)")?.stops.map((stop) => stop.at)).toEqual([0, 0.5, 1]);
    expect(parseGradient("radial-gradient(circle at 50% 50%, red, blue)")).toMatchObject({ radial: true, stops: [{ colour: "red" }, { colour: "blue" }] });
    expect(parseGradient("url(x.png)")).toBeNull();
  });

  it("sizes an image as the layout does", () => {
    const image = { width: 200, height: 100 }, room = { width: 400, height: 400 };
    expect(fittedSize(image, room, "contain")).toEqual({ width: 400, height: 200 });
    expect(fittedSize(image, room, "cover")).toEqual({ width: 800, height: 400 });
    expect(fittedSize(image, room, "stretch")).toEqual(room);
    expect(fittedSize(image, room, "custom", 0.5)).toEqual({ width: 200, height: 100 });
  });
});

describe("the colour picker", () => {
  it("goes to hue, saturation and lightness and back", () => {
    for (const colour of ["#ff0000", "#1a1a2e", "#ffffff", "#000000", "#27ae60"]) {
      const back = hslToHex(hexToHsl(colour));
      const channels = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
      channels(colour).forEach((value, index) => expect(Math.abs(value - channels(back)[index])).toBeLessThanOrEqual(3));
    }
  });
});
