/**
 * Markup built from parts instead of one long template: every attribute value is escaped here,
 * once, so a builder with a dozen attributes cannot leave one raw.
 */

import { escapeHtml } from "./utils.js";

export type HtmlAttrs = Record<string, string | number | boolean | null | undefined>;

/** ` name="value"` for each entry; `true` gives a bare attribute, and false, null or undefined none. */
export function htmlAttrs(attrs: HtmlAttrs): string {
  let out = "";
  for (const [name, value] of Object.entries(attrs)) {
    if (value === false || value === null || value === undefined) continue;
    out += value === true ? ` ${name}` : ` ${name}="${escapeHtml(String(value))}"`;
  }
  return out;
}

/** `<name attrs>inner</name>`; `inner` is markup, already escaped by whoever built it. */
export function htmlTag(name: string, attrs: HtmlAttrs, inner = ""): string {
  return `<${name}${htmlAttrs(attrs)}>${inner}</${name}>`;
}

/** Text as markup. */
export function htmlText(value: unknown): string {
  return escapeHtml(value);
}

/**
 * Class names joined by a space; anything false, null or empty is left out. Use it in place of a
 * template that starts with a long run of class names (the attribute lint rule reads such a
 * literal very slowly).
 */
export function classNames(...names: Array<string | false | null | undefined>): string {
  return names.filter(Boolean).join(" ");
}
