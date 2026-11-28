/**
 * What the Tone 3000 tab's Discover view shows, and how long it keeps it.
 *
 * Discover is three requests: this week's trending top 10, the most downloaded creators, and
 * the trending tones of one other kind of gear for the "Something different" card. They are
 * fetched together, kept for an hour in memory and in localStorage (so a restart within the
 * hour sends nothing), and fetched again only when they are older than that or the user asks
 * (Refresh, Retry). Nothing here touches the DOM or the network; tone3000Discover.ts does.
 */

import type { Tone3000PublicUser, Tone3000Tone } from "./tone3000ApiTypes.js";
import { isTone3000ResultsFresh } from "./tone3000BrowserCache.js";

const STORAGE_KEY = "guitarfx.tone3000Discover.v1";

export interface Tone3000DiscoverData {
  /** This week's trending tones, best first, without the ones the app cannot load. */
  trending: Tone3000Tone[];
  /** The most downloaded creators. Empty when that request failed (`creatorsFailed`). */
  creators: Tone3000PublicUser[];
  creatorsFailed?: boolean;
  /** The gear the suggestions are trending tones of, e.g. "cab". */
  suggestionGear: string;
  suggestions: Tone3000Tone[];
  fetchedAt: number;
}

let memory: Tone3000DiscoverData | null = null;

function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function isDiscoverData(value: unknown): value is Tone3000DiscoverData {
  const data = value as Partial<Tone3000DiscoverData> | null;
  return Boolean(data)
    && Array.isArray(data?.trending)
    && Array.isArray(data?.creators)
    && Array.isArray(data?.suggestions)
    && typeof data?.suggestionGear === "string"
    && typeof data?.fetchedAt === "number" && Number.isFinite(data.fetchedAt);
}

/** What Discover last fetched, if it was within the hour: from memory, else from the last session. */
export function getCachedTone3000Discover(now = Date.now()): Tone3000DiscoverData | null {
  if (!memory) {
    try {
      const raw = storage()?.getItem(STORAGE_KEY);
      const parsed: unknown = raw ? JSON.parse(raw) : null;
      memory = isDiscoverData(parsed) ? parsed : null;
    } catch {
      memory = null;
    }
  }
  if (memory && !isTone3000ResultsFresh(memory, now)) {
    return null;
  }
  return memory;
}

export function storeTone3000Discover(data: Tone3000DiscoverData): void {
  memory = data;
  try {
    storage()?.setItem(STORAGE_KEY, JSON.stringify(data));
  } catch {
    // Full or unavailable: the next restart fetches again.
  }
}

export function clearTone3000DiscoverCache(): void {
  memory = null;
  try {
    storage()?.removeItem(STORAGE_KEY);
  } catch {
    // Nothing to forget.
  }
}

/** The kinds of gear "Something different" rotates through, one a day. */
export const TONE3000_SUGGESTION_GEARS: readonly string[] = ["cab", "pedal", "outboard", "space", "amp"];

/** Today's gear for the suggestions, so the card changes from day to day without a timer. */
export function pickTone3000SuggestionGear(date: Date): string {
  const startOfYear = Date.UTC(date.getUTCFullYear(), 0, 1);
  const day = Math.floor((date.getTime() - startOfYear) / 86_400_000);
  return TONE3000_SUGGESTION_GEARS[((day % TONE3000_SUGGESTION_GEARS.length) + TONE3000_SUGGESTION_GEARS.length) % TONE3000_SUGGESTION_GEARS.length];
}

/** The app loads NAM models and IRs; a tone listing neither (AIDA-X) is left out. */
export function isLoadableTone3000Tone(tone: Tone3000Tone): boolean {
  const format = String(tone.format ?? tone.platform ?? "").toLowerCase();
  return !format || format === "nam" || format === "ir";
}

export function isTone3000IrTone(tone: Tone3000Tone): boolean {
  const format = String(tone.format ?? tone.platform ?? "").toLowerCase();
  return format === "ir" || tone.gear === "cab" || tone.gear === "space";
}

/**
 * Suggestions to offer, the ones not in the library first (in trending order), then the rest.
 * A tone already in the trending top 10 is left out: the hero has it already.
 */
export function orderTone3000Suggestions(
  suggestions: readonly Tone3000Tone[],
  isInLibrary: (tone: Tone3000Tone) => boolean,
  exclude: readonly Tone3000Tone[] = [],
): Tone3000Tone[] {
  const excluded = new Set(exclude.map((tone) => String(tone.id)));
  const candidates = suggestions.filter((tone) => !excluded.has(String(tone.id)));
  return [
    ...candidates.filter((tone) => !isInLibrary(tone)),
    ...candidates.filter((tone) => isInLibrary(tone)),
  ];
}

const GEAR_LABELS: Record<string, string> = {
  amp: "Amp",
  "amp-cab": "Full rig",
  "full-rig": "Full rig",
  pedal: "Pedal",
  outboard: "Preamp",
  cab: "Cab IR",
  space: "Room IR",
  ir: "IR",
  experimental: "Experimental",
};

export function describeTone3000Gear(gear: string | null | undefined): string {
  const key = String(gear ?? "").toLowerCase();
  return GEAR_LABELS[key] ?? (key ? key.charAt(0).toUpperCase() + key.slice(1) : "Tone");
}

/** What the suggestion card calls a gear in a sentence: "trending cab IRs". */
export function describeTone3000GearPlural(gear: string): string {
  switch (gear) {
    case "cab":
      return "cab IRs";
    case "space":
      return "room IRs";
    case "outboard":
      return "preamps";
    case "amp-cab":
    case "full-rig":
      return "full rigs";
    default:
      return `${describeTone3000Gear(gear).toLowerCase()}s`;
  }
}

function plural(count: number, noun: string): string {
  return `${count.toLocaleString()} ${noun}${count === 1 ? "" : "s"}`;
}

/** "3 IRs", "1 model · A2": what the tone holds. */
export function describeTone3000Contents(tone: Tone3000Tone): string {
  const models = tone.models_count ?? 0;
  if (isTone3000IrTone(tone)) {
    return plural(tone.irs_count || models, "IR");
  }
  const parts = [plural(models, "model")];
  if ((tone.a2_models_count ?? 0) > 0) {
    parts.push("A2");
  } else if ((tone.a1_models_count ?? 0) > 0) {
    parts.push("A1");
  }
  return parts.join(" · ");
}

/** 1234 → "1.2K", 192360 → "192K". */
export function formatTone3000CompactCount(value: number | null | undefined): string {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) {
    return "0";
  }

  const whole = Math.floor(value);
  if (whole >= 1_000_000) {
    const scaled = whole / 1_000_000;
    return `${(scaled >= 10 ? scaled.toFixed(0) : scaled.toFixed(1)).replace(/\.0$/, "")}M`;
  }
  if (whole >= 1_000) {
    const scaled = whole / 1_000;
    return `${(scaled >= 10 ? scaled.toFixed(0) : scaled.toFixed(1)).replace(/\.0$/, "")}K`;
  }
  return String(whole);
}

/** Two letters for a tone or creator with no picture. */
export function getTone3000Initials(label: string): string {
  const normalized = label.trim().replace(/\s+/g, " ");
  if (!normalized) {
    return "T3";
  }
  const parts = normalized.split(" ").filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }
  const compact = parts[0].replace(/[^A-Za-z0-9]/g, "").slice(0, 2).toUpperCase();
  return compact || "T3";
}

/** The name to show for a creator: their display name, else their username. */
export function getTone3000CreatorLabel(user: { username?: string; display_name?: string | null; name?: string } | null | undefined): string {
  const display = (user?.display_name ?? user?.name ?? "").trim();
  if (display) {
    return display;
  }
  return (user?.username ?? "").replace(/^@+/, "").trim() || "community";
}

/** An http(s) picture URL from the API, or null: nothing else goes into an img's src. */
export function safeTone3000PictureUrl(value: unknown): string | null {
  const url = typeof value === "string" ? value.trim() : "";
  return url.startsWith("https://") || url.startsWith("http://") ? url : null;
}
