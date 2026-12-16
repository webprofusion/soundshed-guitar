/**
 * What the Tone 3000 tab's tone page works out without the DOM or the network: what "Similar
 * tones" searches for, the description as safe markup, the licence's label, and the short-lived
 * cache its two rows share. tone3000TonePage.ts draws the page.
 */

import type { Tone3000Model, Tone3000Tone } from "./tone3000ApiTypes.js";
import { isTone3000ResultsFresh } from "./tone3000BrowserCache.js";
import { escapeHtml } from "./utils.js";
import { normaliseLicenceId } from "./remoteResources.js";
import { tr } from "./i18n.js";

/** Tags that say nothing about the sound: formats, architectures, sizes. */
const GENERIC_TAGS = new Set(["nam", "ir", "irs", "a1", "a2", "aida-x", "aidax", "standard", "lite", "feather", "nano", "capture", "captures"]);

export interface Tone3000SimilarSearch {
  /** What the row searches for, and what "See all" puts in the search field. */
  query: string;
  /** A gear to keep it to, when the query is only a tag; none when it names the gear itself. */
  gear?: string;
  /** "Marshall JCM800", "british crunch": what the row's heading names. */
  label: string;
}

/** Searches take `full-rig` for what listings call `amp-cab`. */
function searchGear(gear: string | undefined): string | undefined {
  if (!gear) return undefined;
  return gear === "amp-cab" ? "full-rig" : gear;
}

/**
 * What "Similar tones" looks for: the tone's make (the gear it captures), else its first tag
 * that describes a sound, kept to the tone's gear. Null when it has neither.
 */
export function pickTone3000SimilarSearch(tone: Tone3000Tone): Tone3000SimilarSearch | null {
  const make = (tone.makes ?? []).map((entry) => entry?.name?.trim() ?? "").find(Boolean);
  if (make) {
    return { query: make, label: make };
  }
  const tag = (tone.tags ?? [])
    .map((entry) => entry?.name?.trim() ?? "")
    .find((name) => name && !GENERIC_TAGS.has(name.toLowerCase()));
  if (tag) {
    return { query: tag, gear: searchGear(String(tone.gear ?? "") || undefined), label: tag };
  }
  return null;
}

const URL_PATTERN = /\bhttps?:\/\/[^\s<>"']+[^\s<>"'.,;:!?)\]]/g;

/**
 * A tone's description as markup: escaped, links made into links (the app opens those in the
 * system browser), and blank lines into paragraphs.
 */
export function formatTone3000Description(text: string | null | undefined): string {
  const trimmed = (text ?? "").replace(/\r\n?/g, "\n").trim();
  if (!trimmed) {
    return "";
  }
  return trimmed
    .split(/\n{2,}/)
    .map((paragraph) => {
      let html = "";
      let last = 0;
      const pattern = new RegExp(URL_PATTERN.source, "g");
      for (let match = pattern.exec(paragraph); match; match = pattern.exec(paragraph)) {
        html += escapeHtml(paragraph.slice(last, match.index));
        html += `<a href="${escapeHtml(match[0])}" rel="noopener">${escapeHtml(match[0])}</a>`;
        last = match.index + match[0].length;
      }
      html += escapeHtml(paragraph.slice(last));
      return `<p>${html.replace(/\n/g, "<br />")}</p>`;
    })
    .join("");
}

/** "CC BY-NC", "Tone3000 licence". */
export function describeTone3000Licence(licence: string | null | undefined): string | null {
  const id = normaliseLicenceId(licence);
  if (!id) return null;
  if (id === "t3k") return tr("tone3000.tone3000Licence");
  if (id === "cc0") return "CC0";
  if (id.startsWith("cc-")) return tr("tone3000.cc", { slice: id.slice(3).toUpperCase() });
  return id.toUpperCase();
}

/** "1 Sep 2026", from when the tone was published (or made, for older listings). */
export function describeTone3000Published(tone: Tone3000Tone): string | null {
  const raw = tone.published_at || tone.created_at;
  const date = raw ? new Date(raw) : null;
  if (!date || Number.isNaN(date.getTime())) {
    return null;
  }
  return date.toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}

/**
 * The models to tick when the page opens: the ones not in the library yet, or all of them when
 * every one already is (importing again then refreshes them).
 */
export function initialTone3000ModelSelection(models: readonly Tone3000Model[], imported: ReadonlySet<string>): Set<string> {
  const missing = models.filter((model) => !imported.has(String(model.id))).map((model) => String(model.id));
  return new Set(missing.length ? missing : models.map((model) => String(model.id)));
}

// ── The rows' cache ─────────────────────────────────────────────────────────────
//
// "More from" and "Similar tones" are a request each. Kept here for an hour, in memory only, so
// opening the same tone again (or another by the same creator) sends nothing.

const ROW_LIMIT = 24;
const rows = new Map<string, { tones: Tone3000Tone[]; fetchedAt: number }>();

export function getCachedTone3000Row(key: string, now = Date.now()): Tone3000Tone[] | null {
  const entry = rows.get(key);
  if (!entry) {
    return null;
  }
  if (!isTone3000ResultsFresh(entry, now)) {
    rows.delete(key);
    return null;
  }
  return entry.tones;
}

export function storeTone3000Row(key: string, tones: Tone3000Tone[], now = Date.now()): void {
  rows.delete(key);
  rows.set(key, { tones, fetchedAt: now });
  while (rows.size > ROW_LIMIT) {
    const oldest = rows.keys().next().value;
    if (oldest === undefined) break;
    rows.delete(oldest);
  }
}

export function clearTone3000RowCache(): void {
  rows.clear();
}
