/** A long list is drawn a part at a time, and the rest as its end comes into view. */
import { beforeEach, describe, expect, it, vi } from "vitest";

let intersect: (entries: Array<{ isIntersecting: boolean }>) => void = () => undefined;
const observe = vi.fn();
class FakeObserver {
  constructor(callback: typeof intersect) { intersect = callback; }
  observe = observe;
  disconnect = vi.fn();
}
vi.stubGlobal("IntersectionObserver", FakeObserver);

const { drawGrowingList, growListTo } = await import("../ts/growingList.js");

let list: HTMLElement;
const rows = () => list.querySelectorAll("p").length;
const spacer = () => list.querySelector<HTMLElement>(".growing-list-rest");
const draw = (key: string, total: number) => drawGrowingList(list, key, total, (from, to) =>
  Array.from({ length: to - from }, (_, index) => `<p>${from + index}</p>`).join(""));

beforeEach(() => {
  observe.mockClear();
  list = document.createElement("div");
});

describe("a growing list", () => {
  it("draws a short one whole", () => {
    draw("all", 40);
    expect(rows()).toBe(40);
    expect(spacer()).toBeNull();
    expect(observe).not.toHaveBeenCalled();
  });

  it("draws on as its end is reached, in order, until there is no more", () => {
    draw("all", 400);
    expect(rows()).toBe(150);
    expect(spacer()?.style.height).toContain("250");
    intersect([{ isIntersecting: false }]);
    expect(rows()).toBe(150);
    intersect([{ isIntersecting: true }]);
    expect(rows()).toBe(300);
    expect(list.lastElementChild).toBe(spacer());
    intersect([{ isIntersecting: true }]);
    expect(Array.from(list.querySelectorAll("p"), (row) => Number(row.textContent))).toEqual(Array.from({ length: 400 }, (_, index) => index));
    expect(spacer()).toBeNull();
  });

  it("draws as far as a row that is wanted", () => {
    draw("all", 4000);
    growListTo(list, 1000);
    expect(rows()).toBeGreaterThan(1000);
    growListTo(list, -1);
    growListTo(document.createElement("div"), 5);
  });

  it("keeps what it had drawn while it shows the same thing, and starts again for another", () => {
    draw("all", 4000);
    growListTo(list, 1000);
    const before = rows();
    draw("all", 4000);
    expect(rows()).toBe(before);
    draw("a search", 4000);
    expect(rows()).toBe(150);
    draw("a search", 3);
    expect(rows()).toBe(3);
  });

  it("goes back to the top for another list, and keeps its place in the same one", () => {
    draw("all", 4000);
    list.scrollTop = 500;
    list.dispatchEvent(new Event("scroll"));
    draw("all", 4000);
    expect(list.scrollTop).toBe(500);
    draw("a search", 4000);
    expect(list.scrollTop).toBe(0);
  });
});
