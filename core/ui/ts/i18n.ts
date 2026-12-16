/**
 * The app's text, by key. The English is in data/strings/en.json, which the native UIs use too;
 * tools/gen-ui-strings.mjs builds it in as generated/strings.ts. Text in the page's markup
 * (ui-components/*.html) is `{{some.key}}`, filled in by scripts/assemble-html.js.
 *
 * A placeholder is `{name}`. An entry with "one" and "other" picks by its `count`.
 * A translation (data/strings/<code>.json) may lack a key, which is then English. The engine chooses
 * the language (useLanguage below). The test language, "qps", is the English accented, a third
 * longer and in brackets, so that text which is typed in, cut off or in a font without its letters
 * shows.
 *
 * data/strings/cases.json holds this, Nano Q's Strings.cpp and Rune's i18n.rs to the same answers.
 */

import { DATA_STRINGS, STRINGS, TRANSLATIONS } from "./generated/strings.js";
import type { StringKey } from "./generated/strings.js";

export type { StringKey };
export type StringArgs = Readonly<Record<string, unknown>>;
export type StringEntry = string | { readonly one: string; readonly other: string };

/** `entry` with its placeholders filled in; one that `args` does not have stays as it is. */
export function formatString(entry: StringEntry, args?: StringArgs): string {
  const text = typeof entry === "string" ? entry : Number(args?.count) === 1 ? entry.one : entry.other;
  return args ? text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in args ? String(args[name]) : whole)) : text;
}

const ENGLISH: Readonly<Record<string, StringEntry>> = STRINGS;
const LANGUAGE_KEY = "soundshed.language";
const TEST_LANGUAGE = "qps";

/** `text` in the test language. */
export function testLanguageText(text: string): string {
  const plain = "AaCcEeIiLlNnOoSsUuYyZz";
  const marked = "ĄąČčĘęĮįŁłŇňŐőŠšŮůŸÿŽž";
  const [, before = "", middle = "", after = ""] = /^([ \n]*)([^]*?)([ \n]*)$/.exec(text) ?? [];
  const spoken = middle.replace(/\{[^}]*\}/g, "");
  if (!/[A-Za-z]/.test(spoken)) {
    return text;
  }
  const padding = "one two three four five six seven eight nine ten ";
  const length = Math.ceil((Array.from(spoken).length * 35) / 100);
  const words = padding.repeat(Math.ceil(length / padding.length)).slice(0, length).replace(/ +$/, "");
  const letters = middle.replace(/\{[^}]*\}|[A-Za-z]/g, (c) => (c.length === 1 && plain.includes(c) ? marked[plain.indexOf(c)] : c));
  return `${before}[${letters} ${words}]${after}`;
}

function readStoredLanguage(): string {
  try {
    return localStorage.getItem(LANGUAGE_KEY) ?? "en";
  } catch {
    return "en";
  }
}

const language = readStoredLanguage();
const translation: Readonly<Record<string, StringEntry>> = TRANSLATIONS[language] ?? {};

/** The entry for a key in the app's language; undefined when there is no such key. */
function entryFor(key: string): StringEntry | undefined {
  const entry = translation[key] ?? ENGLISH[key];
  if (language !== TEST_LANGUAGE || entry === undefined) {
    return entry;
  }
  return typeof entry === "string" ? testLanguageText(entry) : { one: testLanguageText(entry.one), other: testLanguageText(entry.other) };
}

/**
 * The engine's language, from its first state. The page learns it too late to be drawn in it, so it
 * keeps the code and loads again: once, when the language has changed since the app last ran.
 */
export function useLanguage(code: string | undefined): void {
  if (!code || code === language) {
    return;
  }
  try {
    localStorage.setItem(LANGUAGE_KEY, code);
    if (localStorage.getItem(LANGUAGE_KEY) === code && sessionStorage.getItem(LANGUAGE_KEY) !== code) {
      sessionStorage.setItem(LANGUAGE_KEY, code);
      location.reload();
    }
  } catch {
    // No storage: the page stays in English.
  }
}

/** The text for a key. */
export function tr(key: StringKey, args?: StringArgs): string {
  return formatString(entryFor(key) ?? key, args);
}

let dataTexts: Map<string, string> | undefined;

/** Text from the shared data files (a help topic, a feature's name) in the app's language, found by its English. */
export function trText(english: string): string {
  if (language === "en") {
    return english;
  }
  dataTexts ??= new Map(Object.keys(DATA_STRINGS).map((key) => {
    const text = DATA_STRINGS[key];
    const translated = translation[key];
    return [text, language === TEST_LANGUAGE ? testLanguageText(text) : typeof translated === "string" ? translated : text];
  }));
  return dataTexts.get(english) ?? english;
}

/** As utils.ts's escapeHtml; this module imports nothing but its text, so any other can use it. */
const escapeHtml = (text: string): string =>
  text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#039;");

/** The text for a key, for use in HTML. The arguments go in as they are, so escape them first. */
export function trHtml(key: StringKey, args?: StringArgs): string {
  const entry: StringEntry = entryFor(key) ?? key;
  return formatString(
    typeof entry === "string" ? escapeHtml(entry) : { one: escapeHtml(entry.one), other: escapeHtml(entry.other) },
    args,
  );
}

const TEXT_ATTRIBUTES = ["title", "aria-label", "placeholder", "alt", "aria-valuetext"];

/** Puts the page's own markup, which is written in English, in the app's language. */
export function translateMarkup(root: ParentNode): void {
  const byEnglish = new Map<string, string>();
  for (const key of Object.keys(ENGLISH)) {
    const entry = ENGLISH[key];
    const translated = entryFor(key);
    if (typeof entry === "string" && typeof translated === "string") {
      byEnglish.set(entry.trim(), translated.trim());
    }
  }
  const translate = (text: string): string => {
    const english = text.trim();
    const found = english && (byEnglish.get(english) ?? trText(english));
    return found && found !== english ? text.replace(english, () => found) : text;
  };
  for (const element of Array.from(root.querySelectorAll("*"))) {
    for (const name of TEXT_ATTRIBUTES) {
      const value = element.getAttribute(name);
      if (value) {
        element.setAttribute(name, translate(value));
      }
    }
    if (element.tagName === "SCRIPT" || element.tagName === "STYLE") {
      continue;
    }
    for (const node of Array.from(element.childNodes)) {
      if (node.nodeType === Node.TEXT_NODE && node.nodeValue) {
        node.nodeValue = translate(node.nodeValue);
      }
    }
  }
}

// Every module that reads the page imports this one, so the markup is done before they do.
if (language !== "en" && typeof document !== "undefined") {
  document.documentElement.lang = language;
  translateMarkup(document);
}
