/**
 * Between the parametric EQ's parameters and the bands its curve draws: what each band is with
 * these settings, what to ask the engine to draw, and what a dragged band writes back.
 */
import {
  EQ_BANDS_KEY,
  EQ_BAND_COUNTS,
  EQ_BAND_GAIN_DB,
  EQ_BAND_KEYS,
  EQ_BAND_LABELS,
  EQ_BAND_RANGES,
  EQ_FREQ_DEFAULTS,
  eqBandCount,
  eqBandType,
  eqBandTypeValue,
  type EqBandType,
} from "./eqBands.js";

export interface EqBandConfig {
  type: EqBandType;
  /** The value of the parameter that picks the type. */
  typeValue: number;
  freq: number;
  gainDb: number;
  q: number;
  defaultFreq: number;
  defaultGainDb: number;
  defaultQ: number;
  freqMin: number;
  freqMax: number;
  gainMin: number;
  gainMax: number;
  qMin: number;
  qMax: number;
  label: string;
}

/** The parametric EQ the bands of an EqCurveInteraction describe, for the engine to draw. */
export function parametricEqResponseQuery(
  bands: ReadonlyArray<Pick<EqBandConfig, "freq" | "gainDb" | "q" | "typeValue">>,
): { effectType: string; params: Record<string, number> } {
  const params: Record<string, number> = { [EQ_BANDS_KEY]: Math.max(0, EQ_BAND_COUNTS.indexOf(bands.length)) };
  bands.forEach((band, index) => {
    const keys = EQ_BAND_KEYS[index];
    params[keys.gain] = band.gainDb;
    params[keys.freq] = band.freq;
    params[keys.q] = band.q;
    if (keys.shape) params[keys.shape] = band.typeValue;
  });
  return { effectType: "eq_parametric", params };
}

/**
 * The bands that play, from a flat params dict using the canonical param keys.
 * Works for both global EQ node.params and signal-path node.params.
 */
export function buildEqBandConfigsFromParams(params: Record<string, number | undefined>): EqBandConfig[] {
  const normalize = (value: number | undefined, fallback: number, min: number, max: number): number => {
    if (typeof value !== "number" || !Number.isFinite(value)) {
      return fallback;
    }
    return Math.max(min, Math.min(max, value));
  };

  return EQ_BAND_KEYS.slice(0, eqBandCount(params)).map((keys, i) => {
    const range = EQ_BAND_RANGES[i];
    return {
      type: eqBandType(params, i),
      typeValue: eqBandTypeValue(params, i),
      freq: normalize(params[keys.freq], EQ_FREQ_DEFAULTS[i], range.freqMin, range.freqMax),
      gainDb: normalize(params[keys.gain], 0, -EQ_BAND_GAIN_DB, EQ_BAND_GAIN_DB),
      q: normalize(params[keys.q], range.qDefault, range.qMin, range.qMax),
      defaultFreq: EQ_FREQ_DEFAULTS[i],
      defaultGainDb: 0,
      defaultQ: range.qDefault,
      freqMin: range.freqMin,
      freqMax: range.freqMax,
      gainMin: -EQ_BAND_GAIN_DB,
      gainMax: EQ_BAND_GAIN_DB,
      qMin: range.qMin,
      qMax: range.qMax,
      label: EQ_BAND_LABELS[i],
    };
  });
}

/** A band change from EqCurveInteraction as a param-key to value dict. */
export function eqBandChangeToParams(bandIndex: number, freq: number, gainDb: number, q: number): Record<string, number> {
  const keys = EQ_BAND_KEYS[bandIndex];
  return keys ? { [keys.gain]: gainDb, [keys.freq]: freq, [keys.q]: q } : {};
}
