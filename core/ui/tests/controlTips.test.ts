/** The general tooltip rule: a control with no title of its own is named as the pointer comes over it. */
import { beforeAll, describe, expect, it } from "vitest";
import { initializeControlTips } from "../ts/controlTips";
import { GenericKnob } from "../ts/knob";
import { readPagePart } from "./pageParts";

beforeAll(() => initializeControlTips());

function hover(markup: string, selector: string, pointerType = "mouse"): HTMLElement {
  document.body.innerHTML = markup;
  return hoverAgain(selector, pointerType);
}

function hoverAgain(selector: string, pointerType = "mouse"): HTMLElement {
  const el = document.querySelector<HTMLElement>(selector);
  if (!el) throw new Error(`no ${selector}`);
  const event = new Event("pointerover", { bubbles: true });
  Object.defineProperty(event, "pointerType", { value: pointerType });
  el.dispatchEvent(event);
  return el;
}

describe("control tips", () => {
  it("names an icon button from its aria-label, also when the pointer is on the icon", () => {
    hover(`<button aria-label="Close"><i></i></button>`, "i");
    expect(document.querySelector("button")?.title).toBe("Close");
  });

  it("keeps a title the markup wrote", () => {
    expect(hover(`<button aria-label="Tuner" title="Open the tuner"></button>`, "button").title).toBe("Open the tuner");
  });

  it("does not repeat what a text button already says", () => {
    expect(hover(`<button>Save</button>`, "button").hasAttribute("title")).toBe(false);
  });

  it("shows the whole text of a button that cuts it short", () => {
    document.body.innerHTML = `<button style="overflow-x: hidden">A long preset name</button>`;
    const button = document.querySelector("button") as HTMLButtonElement;
    Object.defineProperty(button, "scrollWidth", { value: 200 });
    Object.defineProperty(button, "clientWidth", { value: 80 });
    expect(hoverAgain("button").title).toBe("A long preset name");
  });

  it("names a field from its label, without the options of the list inside it", () => {
    expect(hover(`<label>Zoom <select><option>100%</option></select></label>`, "select").title).toBe("Zoom");
    expect(hover(`<span id="k">Key</span><select aria-labelledby="k"></select>`, "select").title).toBe("Key");
  });

  it("names a switch from the caption beside it, but not from one of several", () => {
    const one = `<span class="node-param-label">Bright</span><label><input type="checkbox"><span></span></label>`;
    expect(hover(`<div>${one}</div>`, "label").title).toBe("Bright");
    expect(hover(`<div>${one}${one}</div>`, "label").title).toBe("");
  });

  it("reads the name again when it has changed", () => {
    hover(`<button aria-label="Play"></button>`, "button").setAttribute("aria-label", "Stop");
    expect(hoverAgain("button").title).toBe("Stop");
  });

  it("leaves a touch alone", () => {
    expect(hover(`<button aria-label="Close"></button>`, "button", "touch").title).toBe("");
  });

  it("tells how a knob and its value are used", () => {
    document.body.innerHTML = `<div class="knob-control" title="Output level"><div class="knob"></div><span>0 dB</span></div>`;
    const knobElement = document.querySelector<HTMLElement>(".knob") as HTMLElement;
    const valueDisplay = document.querySelector<HTMLElement>("span");
    new GenericKnob({ knobElement, valueDisplay, paramId: "output", minValue: 0, maxValue: 1, defaultValue: 0, displayFormat: String });
    expect(knobElement.getAttribute("aria-label")).toBe("Output level");
    expect(knobElement.title).toBe("Output level: drag up or down, double-click to reset");
    expect(valueDisplay?.title).toBe("Double-click to type a value");
  });

  it("finds a tip written on every control of the footer", () => {
    document.body.innerHTML = readPagePart("footer-bar.html");
    const bare = Array.from(document.querySelectorAll<HTMLElement>(".footer-bar button, .footer-bar input, .footer-bar select"))
      .filter((el) => !el.title)
      .map((el) => el.id);
    expect(bare).toEqual([]);
  });
});
