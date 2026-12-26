import { describe, expect, it } from "vitest";
import { pickerIcon } from "../ts/pickerIcons";

describe("pickerIcon", () => {
  it("draws a curve of its own for each EQ band type", () => {
    const types = ["eq-bell", "eq-low-shelf", "eq-high-shelf", "eq-low-cut", "eq-high-cut", "eq-notch"];
    const drawings = new Set([undefined, ...types].map((name) => pickerIcon(name)));

    // The plain outline an unknown name gets, and one drawing per type.
    expect(drawings.size).toBe(types.length + 1);
  });
});
