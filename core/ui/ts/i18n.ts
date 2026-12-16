/**
 * The app's text, by key. The English is in data/strings/en.json, which the native UIs use too;
 * tools/gen-ui-strings.mjs builds it in as generated/strings.ts. Text in the page's markup
 * (ui-components/*.html) is `{{some.key}}`, filled in by scripts/assemble-html.js.
 *
 * A placeholder is `{name}`. An entry with "one" and "other" picks by its `count`.
 * data/strings/cases.json holds this, Nano Q's Strings.cpp and Rune's i18n.rs to the same answers.
 */

import { STRINGS } from "./generated/strings.js";
import type { StringKey } from "./generated/strings.js";

export type { StringKey };
export type StringArgs = Readonly<Record<string, unknown>>;
export type StringEntry = string | { readonly one: string; readonly other: string };

/** `entry` with its placeholders filled in; one that `args` does not have stays as it is. */
export function formatString(entry: StringEntry, args?: StringArgs): string {
  const text = typeof entry === "string" ? entry : Number(args?.count) === 1 ? entry.one : entry.other;
  return args ? text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in args ? String(args[name]) : whole)) : text;
}

/** The text for a key. */
export function tr(key: StringKey, args?: StringArgs): string {
  return formatString((STRINGS as Readonly<Record<string, StringEntry>>)[key] ?? key, args);
}

/** As utils.ts's escapeHtml; this module imports nothing but its text, so any other can use it. */
const escapeHtml = (text: string): string =>
  text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#039;");

/** The text for a key, for use in HTML. The arguments go in as they are, so escape them first. */
export function trHtml(key: StringKey, args?: StringArgs): string {
  const entry: StringEntry = (STRINGS as Readonly<Record<string, StringEntry>>)[key] ?? key;
  return formatString(
    typeof entry === "string" ? escapeHtml(entry) : { one: escapeHtml(entry.one), other: escapeHtml(entry.other) },
    args,
  );
}
