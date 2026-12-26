/** The small menu: no rule at its top, and facts drawn as notes, not as rows to press. */
import { afterEach, describe, expect, it } from "vitest";
import { closePopupMenu, openPopupMenu } from "../ts/popupMenu.js";

afterEach(() => closePopupMenu());

describe("popup menu", () => {
  it("draws a rule between groups but not above the first row", () => {
    void openPopupMenu({
      label: "More",
      point: { x: 0, y: 0 },
      items: [
        { id: "a", label: "Add", separator: true },
        { id: "b", label: "Delete", separator: true },
        { id: "size", label: "12 files", note: true },
      ],
    });
    const menu = document.querySelector(".popup-menu") as HTMLElement;
    expect(menu.querySelectorAll(".popup-menu-rule")).toHaveLength(1);
    expect(menu.firstElementChild?.classList.contains("popup-menu-rule")).toBe(false);
    expect(menu.querySelector(".popup-menu-note")?.tagName).toBe("DIV");
    expect(menu.querySelectorAll("button")).toHaveLength(2);
  });
});
