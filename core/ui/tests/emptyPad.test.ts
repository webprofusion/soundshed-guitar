/** A press on an empty pad puts the preset playing on it, and the message can take it off again. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Setlist } from "../ts/types.js";

const postMessage = vi.fn();
vi.mock("../ts/bridge.js", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), postMessage: (...args: unknown[]): unknown => postMessage(...args) }));

document.body.innerHTML = `<div id="notification-area"></div>`;
const { uiState } = await import("../ts/state.js");
const { selectSetlistPad } = await import("../ts/setlistPads/actions.js");
const { renderSetlistBankView } = await import("../ts/setlistPads/view.js");

const toast = document.getElementById("notification-area")!;
const undo = (): HTMLButtonElement | null => toast.querySelector("button");
const slots = (): string[] => uiState.setlists![0].slots.map((slot) => slot.presetId ?? "");

function pads(variant: "performance" | "builder" = "performance"): HTMLElement[] {
  const host = document.createElement("div");
  host.innerHTML = renderSetlistBankView(uiState.setlists![0], { variant, padCount: 4, editing: false, nameInputId: "x" });
  return [...host.querySelectorAll<HTMLElement>(".performance-setlist-pad-wrap")];
}

beforeEach(() => {
  postMessage.mockClear();
  toast.replaceChildren();
  uiState.setlists = [{ id: "bank-1", name: "Setlist 1", bank: 1, slots: [{ presetId: "other" }] } as unknown as Setlist];
  uiState.activeSetlistId = "bank-1";
  uiState.presets = [{ id: "clean", name: "Clean <1>" }, { id: "other", name: "Other" }] as unknown as typeof uiState.presets;
  uiState.activePresetId = "clean";
  uiState.activePresetIsNew = false;
  uiState.presetDirty = false;
});

describe("an empty pad", () => {
  it("says what a press will add, and has no second button", () => {
    for (const variant of ["performance", "builder"] as const) {
      const empty = pads(variant)[2];
      expect(empty.querySelector(".performance-pad-main")?.textContent).toBe("Empty");
      expect(empty.querySelector(".performance-pad-sub")?.textContent).toBe("Press to add Clean <1>");
      expect(empty.querySelectorAll("button")).toHaveLength(1);
      expect(pads(variant)[0].querySelectorAll("button")).toHaveLength(2);
    }
  });

  it("takes the preset playing on one press, and Undo empties it again", async () => {
    await selectSetlistPad(2);
    expect(slots()).toEqual(["other", "", "clean"]);
    expect(postMessage).toHaveBeenCalledWith({ type: "setSetlistSlot", setlistId: "bank-1", index: 2, presetId: "clean" });
    expect(toast.textContent).toContain("Pad 3: Clean <1>");

    undo()!.click();
    expect(slots()).toEqual(["other", "", ""]);
  });

  it("leaves a pad alone that was given something else before Undo", async () => {
    await selectSetlistPad(1);
    const button = undo()!;
    uiState.setlists![0].slots[1] = { presetId: "other" };
    button.click();
    expect(slots()).toEqual(["other", "other"]);
  });

  it.each([
    ["never saved", (): void => { uiState.activePresetIsNew = true; }],
    ["a preview", (): void => { uiState.activePresetId = "preview-item"; }],
    ["nothing", (): void => { uiState.activePresetId = null; }],
  ])("asks for a saved preset when what is playing is %s", async (_name, arrange) => {
    arrange();
    expect(pads()[2].querySelector(".performance-pad-sub")?.textContent).toBe("");
    await selectSetlistPad(2);
    expect(slots()).toEqual(["other"]);
    expect(postMessage).not.toHaveBeenCalled();
    expect(toast.textContent).toBe("Save a preset first, then press the pad to add it.");
    expect(undo()).toBeNull();
  });
});
