import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { readPagePart } from "./pageParts.js";

// In a DAW the host records and the project sets the tempo, so the footer offers neither.
const HIDDEN_IN_A_PLUGIN = ["#footer-riff-record-btn", "#footer-tap-btn"];
const KEPT_IN_A_PLUGIN = ["#footer-bpm-btn", "#footer-metronome-btn", "#footer-metronome-toggle", "#footer-tuner-btn"];

function display(selector: string): string {
  const element = document.querySelector(selector);
  expect(element, selector).not.toBeNull();
  return getComputedStyle(element as Element).display;
}

describe("the footer in a plugin", () => {
  let style: HTMLStyleElement;

  beforeEach(() => {
    style = document.createElement("style");
    style.textContent = readFileSync(join(__dirname, "../css/base.css"), "utf8");
    document.head.append(style);
    document.body.className = "";
    document.body.innerHTML = readPagePart("footer-bar.html");
  });

  afterEach(() => {
    style.remove();
    document.body.className = "";
    document.body.innerHTML = "";
  });

  it("hides Rec and TAP, and keeps the tempo and the metronome", () => {
    for (const selector of HIDDEN_IN_A_PLUGIN) {
      expect(display(selector), selector).toBe("none");
    }
    for (const selector of KEPT_IN_A_PLUGIN) {
      expect(display(selector), selector).not.toBe("none");
    }
  });

  it("shows them all in the standalone app", () => {
    document.body.classList.add("is-standalone");
    for (const selector of [...HIDDEN_IN_A_PLUGIN, ...KEPT_IN_A_PLUGIN]) {
      expect(display(selector), selector).not.toBe("none");
    }
  });
});
