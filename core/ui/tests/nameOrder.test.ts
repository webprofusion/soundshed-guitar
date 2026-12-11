import { describe, expect, it } from "vitest";
import { compareNames } from "../ts/resourceBrowser/nameOrder.js";

// core/tests/ModelsIrsTests.cpp (TestNameOrder) holds the same cases for the native UI.
describe("compareNames", () => {
  it("lists digits as numbers, punctuation before letters, without case, spaces trimmed", () => {
    const names = ["b", "Amp 10", "amp 2", "[AMP] x", "10 SLO", "2 SLO", " Vemuram", "Amp 2b", "A"];
    expect([...names].sort(compareNames)).toEqual(["2 SLO", "10 SLO", "[AMP] x", "A", "amp 2", "Amp 2b", "Amp 10", "b", " Vemuram"]);
  });

  it("takes leading zeros and case as no difference", () => {
    expect(compareNames("Amp 02", "Amp 2")).toBe(0);
    expect(compareNames("a", "A")).toBe(0);
    expect(compareNames("", "")).toBe(0);
  });

  it("puts a shorter name first and a digit before a letter", () => {
    expect(compareNames("Amp", "Amp 1")).toBeLessThan(0);
    expect(compareNames("Amp 1", "Amp")).toBeGreaterThan(0);
    expect(compareNames("9", "a")).toBeLessThan(0);
  });
});
