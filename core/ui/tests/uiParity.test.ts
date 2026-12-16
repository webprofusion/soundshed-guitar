import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { FEATURE_DEFINITIONS } from "../ts/featureFlags";
import { SHARED_PRACTICE_FADER_SPECS } from "../ts/generated/uiShared";

// Tables the native UIs still keep by hand. Until each is generated from one file, this reads
// their sources and holds them to the web UI's (docs/ui-duplication-review-2026-12-16.md).
const source = (path: string): string => readFileSync(resolve(__dirname, "../../..", path), "utf8");

/** The body of one C++ function, up to its closing brace at the start of a line. */
function cppBody(text: string, signature: string): string {
  const start = text.indexOf(signature);
  expect(start, `${signature} is in FeatureFlags.cpp`).toBeGreaterThanOrEqual(0);
  return text.slice(start, text.indexOf("\n}", start));
}

/** C++ escapes a non-ASCII character as its UTF-8 bytes. */
function unescapeCpp(text: string): string {
  return text.replace(/(?:\\x[0-9A-Fa-f]{2})+/g, (run) =>
    Buffer.from(run.replace(/\\x/g, ""), "hex").toString("utf8"));
}

describe("feature switches", () => {
  const cpp = source("core/src/uiclient/FeatureFlags.cpp");

  const cppStrings = (signature: string): Map<string, string> =>
    new Map([...cppBody(cpp, signature).matchAll(/case Feature::(\w+):\s*return "((?:[^"\\]|\\.)*)";/g)]
      .map((m) => [m[1], unescapeCpp(m[2])]));

  it("are the same in Nano Q", () => {
    const keys = cppStrings("const char* FeatureSettingKey(");
    const labels = cppStrings("const char* FeatureLabel(");
    const descriptions = cppStrings("const char* FeatureDescription(");
    const defaultsOn = new Set([...cppBody(cpp, "bool FeatureDefault(").matchAll(/case Feature::(\w+):/g)].map((m) => m[1]));
    const legacy = new Set([...cppBody(cpp, "bool FeatureFollowsLegacyAdvanced(").matchAll(/case Feature::(\w+):/g)].map((m) => m[1]));

    const native = [...keys].map(([id, key]) => ({
      key,
      label: labels.get(id),
      description: descriptions.get(id),
      defaultEnabled: defaultsOn.has(id),
      legacyAdvanced: legacy.has(id),
    }));
    const web = FEATURE_DEFINITIONS.map(({ key, label, description, defaultEnabled, legacyAdvanced }) => ({
      key, label, description, defaultEnabled, legacyAdvanced: legacyAdvanced ?? false,
    }));
    const byKey = (a: { key: string }, b: { key: string }): number => a.key.localeCompare(b.key);
    expect(native.sort(byKey)).toEqual(web.sort(byKey));
  });

  it("are the same in Rune", () => {
    const settings = source("nano-rune/src/ui/settings.rs");
    const model = source("nano-rune/src/model_ext.rs");
    for (const feature of FEATURE_DEFINITIONS) {
      expect(settings).toContain(`("${feature.key}", "${feature.label}", "${feature.description}")`);
      expect(model).toContain(`("${feature.key}", ${feature.defaultEnabled}, ${feature.legacyAdvanced ?? false})`);
    }
  });
});

describe("shared values", () => {
  it("give the Practice Tool speed the engine's range", () => {
    const support = source("core/src/controller/internal/PracticeToolSupport.h");
    const limit = (name: string): number => Number(new RegExp(`${name} = ([\\d.]+);`).exec(support)?.[1]);
    expect(SHARED_PRACTICE_FADER_SPECS.speed.min).toBe(limit("kPracticeToolMinSpeed"));
    expect(SHARED_PRACTICE_FADER_SPECS.speed.max).toBe(limit("kPracticeToolMaxSpeed"));
  });
});
