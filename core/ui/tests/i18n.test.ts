import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { formatString, testLanguageText, tr, trHtml, translateMarkup } from "../ts/i18n";
import type { StringArgs, StringEntry } from "../ts/i18n";

// The same cases as Nano Q's lookup (UiStringsTests.cpp) and Rune's (i18n.rs).
const { strings, cases, testLanguage } = JSON.parse(
  readFileSync(join(__dirname, "..", "data", "strings", "cases.json"), "utf8"),
) as { strings: Record<string, StringEntry>; cases: { key: string; args: StringArgs; text: string }[]; testLanguage: { text: string; test: string }[] };

describe("the app's text", () => {
  it.each(cases)("fills in $key with $args", ({ key, args, text }) => {
    expect(formatString(strings[key] ?? key, args)).toBe(text);
  });

  it.each(testLanguage)("puts $text in the test language", ({ text, test }) => {
    expect(testLanguageText(text)).toBe(test);
  });

  it("leaves English markup alone in English", () => {
    const root = document.createElement("div");
    root.innerHTML = '<button title="Cancel"> Save <b>x</b></button>';
    const before = root.innerHTML;
    translateMarkup(root);
    expect(root.innerHTML).toBe(before);
  });

  it("gives the English for a key", () => {
    expect(tr("common.cancel")).toBe("Cancel");
  });

  it("escapes the text for HTML, and leaves its arguments to the caller", () => {
    expect(trHtml("practice.trackMixAndEq")).not.toMatch(/&(?!amp;)/);
    expect(trHtml("common.by", { author: "<b>A</b>" })).toBe("by <b>A</b>");
  });
});
