import { beforeEach, describe, expect, it } from "vitest";
import { STANDARD_TAGS, getTagPickerValue, initializeTagPicker, setTagPickerValue } from "../ts/presetTags.js";

const CHIP = "preset-tag-chip";

describe("a preset tag picker", () => {
  let picker: HTMLElement;
  const chips = () => Array.from(picker.querySelectorAll<HTMLButtonElement>(`.${CHIP}`), (chip) => chip.dataset.tag);

  beforeEach(() => {
    picker = document.createElement("div");
    initializeTagPicker(picker, CHIP);
  });

  it("shows and keeps the preset's own tags beside the standard ones", () => {
    setTagPickerValue(picker, ["my band", STANDARD_TAGS[0]], CHIP);
    expect(chips()).toEqual([...STANDARD_TAGS, "my band"]);
    expect(getTagPickerValue(picker, CHIP).sort()).toEqual(["my band", STANDARD_TAGS[0]].sort());
  });

  it("lets an own tag be taken off", () => {
    setTagPickerValue(picker, ["my band"], CHIP);
    picker.querySelector<HTMLButtonElement>('[data-tag="my band"]')!.click();
    expect(getTagPickerValue(picker, CHIP)).toEqual([]);
  });

  it("does not offer the last preset's own tags for the next", () => {
    setTagPickerValue(picker, ["my band"], CHIP);
    setTagPickerValue(picker, [], CHIP);
    expect(chips()).toEqual([...STANDARD_TAGS]);
    expect(getTagPickerValue(picker, CHIP)).toEqual([]);
  });
});
