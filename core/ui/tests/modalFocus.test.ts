/** Opening a modal takes the keyboard, Tab stays in it, and closing gives the keyboard back. */
import { beforeEach, describe, expect, it } from "vitest";

const { initializeModalFocus } = await import("../ts/modalFocus.js");

document.body.innerHTML = `
  <button id="opener" type="button">Open</button>
  <button id="other" type="button">Other</button>
  <div id="plain" class="modal" style="display: none;">
    <div class="modal-content" role="dialog"><button id="first" type="button">×</button><button disabled type="button">no</button><input id="field" /><button id="last" type="button">Save</button></div>
  </div>
  <div id="over" class="modal" style="display: none;">
    <div class="modal-content" role="dialog"><button id="over-close" type="button">×</button></div>
  </div>`;
initializeModalFocus();

const el = (id: string): HTMLElement => document.getElementById(id) as HTMLElement;
const settled = (): Promise<void> => new Promise((resolve) => { setTimeout(resolve, 0); });
const setShown = async (id: string, shown: boolean): Promise<void> => {
  el(id).style.display = shown ? "flex" : "none";
  await settled();
};
const tab = (shiftKey = false): KeyboardEvent => {
  const event = new KeyboardEvent("keydown", { key: "Tab", shiftKey, bubbles: true, cancelable: true });
  (document.activeElement ?? document.body).dispatchEvent(event);
  return event;
};

beforeEach(async () => {
  await setShown("over", false);
  await setShown("plain", false);
  el("opener").focus();
});

describe("modal focus", () => {
  it("goes to the dialog when it opens and back to the button when it closes", async () => {
    await setShown("plain", true);
    expect(el("plain").contains(document.activeElement)).toBe(true);
    el("last").focus();
    await setShown("plain", false);
    expect(document.activeElement).toBe(el("opener"));
  });

  it("leaves a field the dialog focused itself, and focus something else took on closing", async () => {
    el("plain").style.display = "flex";
    el("field").focus();
    await settled();
    expect(document.activeElement).toBe(el("field"));
    el("plain").style.display = "none";
    el("other").focus();
    await settled();
    expect(document.activeElement).toBe(el("other"));
  });

  it("goes back to the button when the dialog took the focus itself and the page can hold it", async () => {
    document.documentElement.tabIndex = 0;
    el("plain").tabIndex = -1;
    el("plain").style.display = "flex";
    el("plain").focus();
    await settled();
    await setShown("plain", false);
    expect(document.activeElement).toBe(el("opener"));
    document.documentElement.removeAttribute("tabindex");
  });

  it("keeps Tab inside", async () => {
    await setShown("plain", true);
    el("last").focus();
    tab();
    expect(document.activeElement).toBe(el("first"));
    tab(true);
    expect(document.activeElement).toBe(el("last"));
    el("field").focus();
    expect(tab().defaultPrevented).toBe(false);
    el("other").focus();
    tab();
    expect(document.activeElement).toBe(el("first"));
  });

  it("goes back down through two dialogs", async () => {
    await setShown("plain", true);
    el("last").focus();
    await setShown("over", true);
    expect(el("over").contains(document.activeElement)).toBe(true);
    await setShown("over", false);
    expect(document.activeElement).toBe(el("last"));
    await setShown("plain", false);
    expect(document.activeElement).toBe(el("opener"));
  });

  it("follows a modal added to the page, and one opened by a menu that has gone", async () => {
    const menuItem = document.createElement("button");
    document.body.append(menuItem);
    menuItem.focus();
    menuItem.remove();
    const added = document.createElement("div");
    added.className = "modal";
    added.innerHTML = `<div class="modal-content" role="dialog"><button type="button">Done</button></div>`;
    document.body.append(added);
    await settled();
    expect(added.contains(document.activeElement)).toBe(true);
    added.remove();
    await settled();
    expect(document.activeElement).toBe(el("opener"));
  });
});
