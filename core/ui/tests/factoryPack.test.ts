/**
 * The factory presets carry what the library filters and searches on: standard tags and a
 * description. Data only, so this reads the pack that ships.
 */
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import JSZip from "jszip";
import { describe, expect, it } from "vitest";
import { STANDARD_TAGS } from "../ts/presetTags.js";

const PACKS = join(__dirname, "../presets/factory");

interface PackPreset { id: string; name: string; tags?: string[]; description?: string }

describe("the factory presets", () => {
  it.each(readdirSync(PACKS))("in %s have a description and standard tags", async (file) => {
    const zip = await JSZip.loadAsync(readFileSync(join(PACKS, file)));
    const { presets } = JSON.parse(await zip.file("presets.json")!.async("string")) as { presets: PackPreset[] };

    expect(presets.length).toBeGreaterThan(0);
    expect(new Set(presets.map((preset) => preset.id)).size).toBe(presets.length);
    for (const preset of presets) {
      expect(preset.description?.trim(), preset.name).toBeTruthy();
      expect(preset.tags?.length, preset.name).toBeGreaterThan(0);
      expect(preset.tags!.filter((tag) => !STANDARD_TAGS.includes(tag)), preset.name).toEqual([]);
    }
  });
});
