/**
 * The EQ bands' parameter keys, labels, types and limits, as ParametricEQEffect and
 * GraphicEQEffect take them. A leaf module: the practice tool reads these while
 * the state modules load, before the curve's own imports (eqCurve.ts) could be.
 */
import { tr } from "./i18n.js";

/** What a parametric EQ band does. */
export type EqBandType = "bell" | "lowShelf" | "highShelf" | "lowCut" | "highCut" | "notch";

/** The bands the parametric EQ always plays; the rest play while its Bands setting is 6 or 8. */
export const EQ_STANDARD_BANDS = 4;

/** The Bands setting's parameter, and how many bands each of its values plays. */
export const EQ_BANDS_KEY = "bands";
export const EQ_BAND_COUNTS: readonly number[] = [4, 6, 8];

/** Canonical param keys for each EQ band (matches ParametricEQEffect). `shape` picks its type. */
export const EQ_BAND_KEYS: ReadonlyArray<{ gain: string; freq: string; q: string; shape?: string }> = [
  { gain: "lowGain", freq: "lowFreq", q: "lowQ", shape: "lowShape" },
  { gain: "lowMidGain", freq: "lowMidFreq", q: "lowMidQ" },
  { gain: "highMidGain", freq: "highMidFreq", q: "highMidQ" },
  { gain: "highGain", freq: "highFreq", q: "highQ", shape: "highShape" },
  ...[5, 6, 7, 8].map((number) => ({
    gain: `band${number}Gain`, freq: `band${number}Freq`, q: `band${number}Q`, shape: `band${number}Type`,
  })),
];

export const EQ_BAND_LABELS: ReadonlyArray<string> = [
  tr("common.low"), tr("common.lowMid"), tr("common.highMid"), tr("common.high"),
  ...[5, 6, 7, 8].map((number) => tr("effects.bandNumber", { number })),
];

const EXTRA_BAND_TYPES: readonly EqBandType[] = ["bell", "lowShelf", "highShelf", "lowCut", "highCut", "notch"];
const BELL_ONLY: readonly EqBandType[] = ["bell"];

/** The types each band's `shape` parameter picks from, in value order. */
export const EQ_BAND_TYPES: ReadonlyArray<readonly EqBandType[]> = [
  ["lowShelf", "bell", "lowCut"], BELL_ONLY, BELL_ONLY, ["highShelf", "bell", "highCut"],
  EXTRA_BAND_TYPES, EXTRA_BAND_TYPES, EXTRA_BAND_TYPES, EXTRA_BAND_TYPES,
];

/** A type's name in a band's list. The outer bands have one shelf each, so theirs is just "Shelf". */
export function eqBandTypeLabel(bandIndex: number, type: EqBandType): string {
  switch (type) {
    case "bell": return tr("common.bell");
    case "lowShelf": return bandIndex < EQ_STANDARD_BANDS ? tr("common.shelf") : tr("effects.lowShelf");
    case "highShelf": return bandIndex < EQ_STANDARD_BANDS ? tr("common.shelf") : tr("effects.highShelf");
    case "lowCut": return tr("effects.lowCut");
    case "highCut": return tr("effects.highCut");
    case "notch": return tr("effects.notch");
  }
}

/** A type's curve, as the picture pickerIcons.ts has for it: the engine's own names. */
export const EQ_BAND_TYPE_ICONS: Readonly<Record<EqBandType, string>> = {
  bell: "eq-bell",
  lowShelf: "eq-low-shelf",
  highShelf: "eq-high-shelf",
  lowCut: "eq-low-cut",
  highCut: "eq-high-cut",
  notch: "eq-notch",
};

/** Whether a type has a gain: a cut and a notch only take away. */
export function eqTypeHasGain(type: EqBandType): boolean {
  return type === "bell" || type === "lowShelf" || type === "highShelf";
}

/** How many bands play with these parameters. */
export function eqBandCount(params: Record<string, number | undefined>): number {
  const value = params[EQ_BANDS_KEY];
  const index = typeof value === "number" && Number.isFinite(value) ? Math.round(value) : 0;
  return EQ_BAND_COUNTS[Math.max(0, Math.min(EQ_BAND_COUNTS.length - 1, index))];
}

/** The value of a band's `shape` parameter, on one of its types. */
export function eqBandTypeValue(params: Record<string, number | undefined>, bandIndex: number): number {
  const key = EQ_BAND_KEYS[bandIndex].shape;
  const value = key ? params[key] : 0;
  const index = typeof value === "number" && Number.isFinite(value) ? Math.round(value) : 0;
  return Math.max(0, Math.min(EQ_BAND_TYPES[bandIndex].length - 1, index));
}

/** What a band does with these parameters. */
export function eqBandType(params: Record<string, number | undefined>, bandIndex: number): EqBandType {
  return EQ_BAND_TYPES[bandIndex][eqBandTypeValue(params, bandIndex)];
}

/** Whether any band that plays changes the sound: a gain off 0 dB, or a cut or a notch. */
export function isEqShaping(params: Record<string, number | undefined>): boolean {
  return EQ_BAND_KEYS.slice(0, eqBandCount(params)).some((keys, index) =>
    !eqTypeHasGain(eqBandType(params, index)) || Math.abs(params[keys.gain] ?? 0) > 0.05);
}

const EXTRA_BAND_RANGE = { freqMin: 20, freqMax: 20000, qMin: 0.1, qMax: 10, qDefault: 1.0 };

/** Each band's limits as ParametricEQEffect clamps them: the curve draws what the engine plays. */
export const EQ_BAND_RANGES: ReadonlyArray<{
  freqMin: number; freqMax: number; qMin: number; qMax: number; qDefault: number;
}> = [
  { freqMin: 20, freqMax: 500, qMin: 0.1, qMax: 10, qDefault: 0.707 },
  { freqMin: 100, freqMax: 2000, qMin: 0.1, qMax: 10, qDefault: 1.0 },
  { freqMin: 500, freqMax: 8000, qMin: 0.1, qMax: 10, qDefault: 1.0 },
  { freqMin: 2000, freqMax: 16000, qMin: 0.1, qMax: 10, qDefault: 0.707 },
  EXTRA_BAND_RANGE, EXTRA_BAND_RANGE, EXTRA_BAND_RANGE, EXTRA_BAND_RANGE,
];

/** The gain ParametricEQEffect clamps every band to. */
export const EQ_BAND_GAIN_DB = 12;

export const EQ_FREQ_DEFAULTS: ReadonlyArray<number> = [100, 400, 2000, 8000, 200, 1000, 4000, 12000];

/** Each band's colour, on the curve and its button. */
export const EQ_BAND_COLORS: ReadonlyArray<string> = [
  "rgba(232, 168, 56, 0.9)",   // Low - warm amber
  "rgba(126, 207, 74, 0.9)",   // Low Mid - green
  "rgba(74, 200, 207, 0.9)",   // High Mid - cyan
  "rgba(207, 106, 232, 0.9)",  // High - purple
  "rgba(236, 106, 94, 0.9)",   // Band 5 - red
  "rgba(94, 140, 240, 0.9)",   // Band 6 - blue
  "rgba(240, 130, 180, 0.9)",  // Band 7 - pink
  "rgba(200, 200, 90, 0.9)",   // Band 8 - olive
];

export const GRAPHIC_EQ_FREQUENCIES = [31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000] as const;
