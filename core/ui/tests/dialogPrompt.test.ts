/**
 * showPrompt: the in-page prompt that stands in for window.prompt(), which a WKWebView
 * answers with null on iOS and macOS.
 */
import { beforeAll, beforeEach, describe, expect, it } from "vitest";
import { askToSave, initializeDialogModals, isDialogOpen, showAlert, showChoice, showConfirm, showPrompt } from "../ts/dialogs";
import { initializeModalFocus } from "../ts/modalFocus";
import { readPagePart } from "./pageParts";

const markup = readPagePart("modals/dialog-modal.html");

const byId = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;

beforeAll(() => {
  document.body.innerHTML = markup;
  initializeDialogModals();
});

beforeEach(() => {
  // Leave no dialog open from the test before.
  if (isDialogOpen()) byId<HTMLButtonElement>("dialog-cancel").click();
});

describe("showPrompt", () => {
  it("opens with the default text selected in a single-line field, and answers it on OK", async () => {
    const answer = showPrompt("Name", "Clean Boost", { title: "Save Custom Effect" });
    const input = byId<HTMLInputElement>("dialog-input");

    expect(isDialogOpen()).toBe(true);
    expect(byId("dialog-title").textContent).toBe("Save Custom Effect");
    expect(byId("dialog-message").textContent).toBe("Name");
    expect(input.style.display).toBe("block");
    expect(byId("dialog-textarea").style.display).toBe("none");
    expect(byId("dialog-cancel").style.display).not.toBe("none");
    expect(input.value).toBe("Clean Boost");
    expect(document.activeElement).toBe(input);
    expect(input.selectionStart).toBe(0);
    expect(input.selectionEnd).toBe("Clean Boost".length);

    input.value = "Edge Boost";
    byId<HTMLButtonElement>("dialog-ok").click();
    await expect(answer).resolves.toBe("Edge Boost");
    expect(isDialogOpen()).toBe(false);
    expect(input.style.display).toBe("none");
  });

  it("answers null for Cancel, the close button and Escape", async () => {
    const cancelled = showPrompt("Name", "x");
    byId<HTMLButtonElement>("dialog-cancel").click();
    await expect(cancelled).resolves.toBeNull();

    const closed = showPrompt("Name", "x");
    byId<HTMLButtonElement>("dialog-close").click();
    await expect(closed).resolves.toBeNull();

    const escaped = showPrompt("Name", "x");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await expect(escaped).resolves.toBeNull();
  });

  it("answers an empty string, not null, for an emptied field", async () => {
    const answer = showPrompt("Description", "old");
    byId<HTMLInputElement>("dialog-input").value = "";
    byId<HTMLButtonElement>("dialog-ok").click();
    await expect(answer).resolves.toBe("");
  });

  it("accepts on Enter in a single-line field", async () => {
    const answer = showPrompt("Name", "Lead");
    byId("dialog-input").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await expect(answer).resolves.toBe("Lead");
  });

  it("edits multi-line text in the textarea, where Enter is a new line", async () => {
    const json = JSON.stringify({ a: "1" }, null, 2);
    const answer = showPrompt("Metadata JSON", json, { multiline: true });
    const textarea = byId<HTMLTextAreaElement>("dialog-textarea");

    expect(textarea.style.display).toBe("block");
    expect(byId("dialog-input").style.display).toBe("none");
    expect(textarea.value).toBe(json);
    textarea.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(isDialogOpen()).toBe(true);

    byId<HTMLButtonElement>("dialog-ok").click();
    await expect(answer).resolves.toBe(json);
  });

  it("is cancelled by a dialog opened over it, which hides its field", async () => {
    const answer = showPrompt("Name", "x");
    const confirmed = showConfirm("Sure?", "Delete", { ok: "Delete", danger: true });
    await expect(answer).resolves.toBeNull();
    expect(byId("dialog-input").style.display).toBe("none");
    byId<HTMLButtonElement>("dialog-ok").click();
    await expect(confirmed).resolves.toBe(true);
  });

  it("leaves window.prompt() reporting the bug instead of returning a value", async () => {
    expect(window.prompt("Name", "x")).toBeNull();
    expect(byId("dialog-message").textContent).toContain("showPrompt()");
    byId<HTMLButtonElement>("dialog-ok").click();
  });
});

describe("keyboard focus", () => {
  it("puts a confirm's focus on Cancel, an alert's on OK, and gives it back on close", async () => {
    const opener = document.createElement("button");
    document.body.appendChild(opener);
    opener.focus();

    const confirmed = showConfirm("Delete it?", "Delete", { ok: "Delete", danger: true });
    expect(document.activeElement).toBe(byId("dialog-cancel"));
    byId<HTMLButtonElement>("dialog-cancel").click();
    await expect(confirmed).resolves.toBe(false);
    expect(document.activeElement).toBe(opener);

    const alerted = showAlert("Done");
    expect(document.activeElement).toBe(byId("dialog-ok"));
    byId<HTMLButtonElement>("dialog-ok").click();
    await alerted;
    expect(document.activeElement).toBe(opener);
    opener.remove();
  });

  it("paints only an answer that takes something away as dangerous, and says what it does", async () => {
    const ok = byId<HTMLButtonElement>("dialog-ok");
    const looks = (): string[] => [ok.textContent ?? "", ...["btn-primary", "btn-danger"].filter((name) => ok.classList.contains(name))];

    const deleting = showConfirm("Delete it?", "Delete preset", { ok: "Delete", danger: true });
    expect(looks()).toEqual(["Delete", "btn-danger"]);
    expect(byId("dialog-cancel").classList.contains("btn-secondary")).toBe(true);
    byId<HTMLButtonElement>("dialog-cancel").click();
    await deleting;

    const importing = showConfirm("Import it?", "Import Pack", { ok: "Import" });
    expect(looks()).toEqual(["Import", "btn-primary"]);
    byId<HTMLButtonElement>("dialog-cancel").click();
    await importing;

    const alerted = showAlert("Done");
    expect(looks()).toEqual(["OK", "btn-primary"]);
    ok.click();
    await alerted;
  });

  it("leaves window.confirm() reporting the bug and answering no", () => {
    expect(window.confirm("Delete it?")).toBe(false);
    expect(byId("dialog-message").textContent).toContain("showConfirm()");
    byId<HTMLButtonElement>("dialog-ok").click();
  });

  it("keeps Tab inside the dialog", () => {
    initializeModalFocus();
    void showConfirm("Discard?", "Delete", { ok: "Delete", danger: true });
    const ok = byId<HTMLButtonElement>("dialog-ok");
    ok.focus();
    byId("dialog-modal").dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", bubbles: true }));
    // From the last control Tab wraps to the first, the ×.
    expect(document.activeElement).toBe(byId("dialog-close"));
  });
});

describe("askToSave", () => {
  it("offers Save, Don't save and Cancel, with the keyboard on Save", async () => {
    const saving = askToSave("Save the changes to Plexi first?");
    expect(Array.from(document.querySelectorAll<HTMLElement>(".dialog-footer button"), (button) => button.textContent)).toEqual(["Cancel", "Don't save", "Save"]);
    expect(byId("dialog-other").style.display).not.toBe("none");
    expect(byId("dialog-title").textContent).toBe("Unsaved changes");
    expect(document.activeElement).toBe(byId("dialog-ok"));
    byId<HTMLButtonElement>("dialog-ok").click();
    await expect(saving).resolves.toBe("save");

    const discarding = askToSave("Save?");
    byId<HTMLButtonElement>("dialog-other").click();
    await expect(discarding).resolves.toBe("discard");
  });

  it("takes every other way out as Cancel", async () => {
    for (const leave of [
      () => byId<HTMLButtonElement>("dialog-cancel").click(),
      () => byId<HTMLButtonElement>("dialog-close").click(),
      () => document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })),
      () => byId("dialog-modal").dispatchEvent(new MouseEvent("mousedown", { bubbles: true })),
    ]) {
      const asked = askToSave("Save?");
      leave();
      await expect(asked).resolves.toBe("cancel");
    }
  });

  it("offers two ways on for a choice, and goes back to Don't save after it", async () => {
    const other = byId<HTMLButtonElement>("dialog-other");
    const choice = showChoice("Import it?", "Preset Pack Drop", { ok: "Import", other: "Open without importing" });
    expect(other.textContent).toBe("Open without importing");
    other.click();
    await expect(choice).resolves.toBe("other");

    const imported = showChoice("Import it?", "Preset Pack Drop", { ok: "Import", other: "Open without importing" });
    byId<HTMLButtonElement>("dialog-ok").click();
    await expect(imported).resolves.toBe("ok");
    const left = showChoice("Import it?", "Preset Pack Drop", { ok: "Import", other: "Open without importing" });
    byId<HTMLButtonElement>("dialog-close").click();
    await expect(left).resolves.toBe("cancel");

    void askToSave("Save?");
    expect(other.textContent).toBe("Don't save");
  });

  it("leaves no third button on the next confirm", async () => {
    const asked = showConfirm("Delete it?", "Delete", { ok: "Delete", danger: true });
    expect(byId("dialog-other").style.display).toBe("none");
    byId<HTMLButtonElement>("dialog-ok").click();
    await expect(asked).resolves.toBe(true);
  });
});

describe("a required name", () => {
  it("cannot be answered while it is blank", async () => {
    const answer = showPrompt("Name", "", { required: true });
    const input = byId<HTMLInputElement>("dialog-input");
    const ok = byId<HTMLButtonElement>("dialog-ok");
    expect(ok.disabled).toBe(true);
    input.value = "  ";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    expect(ok.disabled).toBe(true);
    input.value = "Leads";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    expect(ok.disabled).toBe(false);
    ok.click();
    await expect(answer).resolves.toBe("Leads");

    const next = showPrompt("Name", "");
    expect(ok.disabled).toBe(false);
    ok.click();
    await next;
  });
});
