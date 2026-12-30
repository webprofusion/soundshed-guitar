/**
 * EqPanel — the reusable parametric EQ control surface.
 *
 * One EQ UI, however many EQs the app grows. It renders the band knobs, owns
 * the draggable curve and the live spectrum behind it (`spectrumSource`), and
 * wires the enable toggle; everything specific to a
 * *particular* EQ — where its parameter values live and how a change reaches
 * the engine — arrives as an `EqPanelBinding`. The Global EQ binds to the
 * post-chain `global_eq` graph node; the Practice Tool binds to its own
 * backing-track EQ state. Neither owns any of the code below.
 *
 * The band topology, ranges and defaults all come from `eqCurve.ts`
 * (`EQ_BAND_KEYS` / `EQ_BAND_RANGES` / `EQ_FREQ_DEFAULTS`), which already
 * mirrors `ParametricEQEffect`, so a band added there appears in every panel
 * with no further work.
 *
 * Markup: give it a host element and it fills in `.eq-bands` with one
 * `.eq-band` per band, matching the structure the EQ modal used to carry by
 * hand — the existing `.eq-band` / `.eq-knob-*` styles apply unchanged.
 */

import { eqShowsOneBand, renderEqBandStrip } from "./eqBandStrip.js";
import {
  EQ_BANDS_KEY,
  EQ_BAND_COUNTS,
  EQ_BAND_GAIN_DB,
  EQ_BAND_KEYS,
  EQ_BAND_LABELS,
  EQ_BAND_RANGES,
  EQ_BAND_TYPES,
  EQ_BAND_TYPE_ICONS,
  EQ_FREQ_DEFAULTS,
  EQ_STANDARD_BANDS,
  eqBandCount,
  eqBandType,
  eqBandTypeLabel,
  eqBandTypeValue,
  eqTypeHasGain,
} from "./eqBands.js";
import { EqCurveInteraction, buildEqBandConfigsFromParams, eqBandChangeToParams } from "./eqCurve.js";
import { EqSpectrumWatcher, type EqSpectrum, type EqSpectrumSource } from "./eqSpectrum.js";
import { GenericKnob } from "./knob.js";
import { appendLog } from "./logging.js";
import type { ParameterDef } from "./presetV2.js";
import { bindEnumPickerTriggers, buildEnumPickerButtonHtml, showEnumPickerChoice, type EnumPickerOwner } from "./signalPath/paramsPanel/enumPicker.js";
import { escapeHtml } from "./utils.js";
import { tr, trHtml } from "./i18n.js";

/**
 * Everything an EQ panel needs to know about the specific EQ it is editing.
 * Implementations own storage and transport; the panel owns the UI.
 */
export interface EqPanelBinding {
  /** Short name for log lines, e.g. "eq" or "practice tool EQ". */
  label: string;
  /** Current values, keyed by ParametricEQEffect parameter names. Missing keys
   * fall back to the band defaults. */
  readParams(): Record<string, number | undefined>;
  /**
   * Applies changed parameters — locally and to the engine. `commit` is false
   * for in-progress drag ticks, letting a binding coalesce its sends, and true
   * at the end of a gesture or for a typed/reset value.
   */
  writeParams(changed: Record<string, number>, commit: boolean): void;
  readEnabled(): boolean;
  writeEnabled(enabled: boolean): void;
}

export interface EqPanelOptions {
  /** Host for the generated band rows. */
  bandsHost: HTMLElement | null;
  /** Host for the Bands choice (4, 6 or 8) and the buttons that pick a band when there are more
   * than four. Without one the EQ has its four standard bands only — the Practice Tool's. */
  bandPickerHost?: HTMLElement | null;
  /** Curve canvas. Without one the panel is knobs only, which is still valid. */
  canvas: HTMLCanvasElement | null;
  /** Enable checkbox. Optional — an always-on EQ simply omits it. */
  toggle?: HTMLInputElement | null;
  /** Button that returns every band to its default. Optional. */
  resetButton?: HTMLElement | null;
  /**
   * Prefix for the generated knob ids, so two panels on the same page never
   * collide (the Global EQ and the Practice Tool EQ can both be open).
   */
  idPrefix: string;
  /**
   * Called after the panel changes anything, so a host can refresh whatever
   * *it* shows about the EQ — a mirrored toggle elsewhere in the app, a
   * "this EQ is doing something" badge, a section's enabled class.
   */
  onChanged?: () => void;
  /**
   * The graph node whose input the curve shows as a live spectrum, asked each
   * time the curve comes into view. Omit it, or return null, for an EQ with no
   * node to tap — the Practice Tool's backing-track EQ.
   */
  spectrumSource?: () => EqSpectrumSource | null;
}

type BandKnobs = { gain: GenericKnob; freq: GenericKnob; q: GenericKnob };

function formatGain(value: number): string {
  return `${value >= 0 ? "+" : ""}${value.toFixed(1)} dB`;
}

function formatFreq(value: number): string {
  return value >= 1000 ? `${(value / 1000).toFixed(2)}k Hz` : tr("common.hz", { value: Math.round(value) });
}

function formatQ(value: number): string {
  return value.toFixed(2);
}

export class EqPanel {
  private readonly options: EqPanelOptions;
  private readonly binding: EqPanelBinding;
  private bandKnobs: BandKnobs[] = [];
  private curve: EqCurveInteraction | null = null;
  private spectrumWatcher: EqSpectrumWatcher | null = null;
  private sizeWatcher: ResizeObserver | null = null;
  // Guards the feedback loop: writing a knob's value fires its own change
  // handler, which would write straight back to the binding mid-render.
  private syncing = false;
  private selectedBand = 0;
  /** Whether it was tapped, on its handle or its button, and so shows its Q handles. */
  private bandTapped = false;

  constructor(options: EqPanelOptions, binding: EqPanelBinding) {
    this.options = options;
    this.binding = binding;
    this.buildBandPicker();
    this.buildBandControls();
    this.bindToggle();
    this.bindResetButton();
    this.render();
    this.bindSpectrum();
    this.watchSize();
  }

  /** Redraws knobs, curve and toggle from the binding. Safe to call as often
   * as the host likes — it is the single "the EQ changed underneath me" entry
   * point, used after a preset load as much as after a local edit. */
  render(): void {
    const params = this.binding.readParams();

    this.syncing = true;
    try {
      this.bandKeys().forEach((keys, index) => {
        const knobs = this.bandKnobs[index];
        if (!knobs) {
          return;
        }
        knobs.gain.setValue(this.valueFor(params, keys.gain, 0));
        knobs.freq.setValue(this.valueFor(params, keys.freq, EQ_FREQ_DEFAULTS[index]));
        knobs.q.setValue(this.valueFor(params, keys.q, EQ_BAND_RANGES[index].qDefault));
      });
    } finally {
      this.syncing = false;
    }

    this.syncEnabledState();
    this.syncBands(params);
    this.renderCurve(params);
  }

  destroy(): void {
    this.spectrumWatcher?.destroy();
    this.spectrumWatcher = null;
    this.sizeWatcher?.disconnect();
    this.sizeWatcher = null;
    this.curve?.destroy();
    this.curve = null;
  }

  /** Returns every band to its default and commits that in one go. How many bands there are stays,
   * as on the graphic EQ: this flattens the curve, not the choice of EQ. */
  resetToDefaults(): void {
    const changed: Record<string, number> = {};
    this.bandKeys().forEach((keys, index) => {
      changed[keys.gain] = 0;
      changed[keys.freq] = EQ_FREQ_DEFAULTS[index];
      changed[keys.q] = EQ_BAND_RANGES[index].qDefault;
      if (keys.shape) changed[keys.shape] = 0;
    });
    this.binding.writeParams(changed, true);
    // The curve keeps its own copies of the bands, so a wholesale reset has to
    // rebuild it rather than nudging the values it already holds.
    this.curve?.destroy();
    this.curve = null;
    this.render();
    this.options.onChanged?.();
    appendLog(`${this.binding.label} reset to flat`);
  }

  /** Pushes the enabled flag onto the toggle and onto the bands host, which
   * dims while the EQ is off. Owned here rather than by a host's own "enabled"
   * class, so every panel gets the affordance without arranging for it — and
   * called from the toggle handler too, not just render(), so flipping it
   * updates the dimming immediately. */
  private syncEnabledState(): void {
    const enabled = this.binding.readEnabled();
    if (this.options.toggle) {
      this.options.toggle.checked = enabled;
    }
    const state = this.options.toggle?.closest(".modal")?.querySelector("[data-eq-state]");
    if (state) state.textContent = enabled ? tr("common.on2") : tr("common.off");
    this.options.bandsHost?.classList.toggle("is-eq-enabled", enabled);
  }

  private valueFor(params: Record<string, number | undefined>, key: string, fallback: number): number {
    const value = params[key];
    return typeof value === "number" && Number.isFinite(value) ? value : fallback;
  }

  /** The bands this EQ can have, whether or not they play now. */
  private bandKeys(): typeof EQ_BAND_KEYS {
    return this.options.bandPickerHost ? EQ_BAND_KEYS : EQ_BAND_KEYS.slice(0, EQ_STANDARD_BANDS);
  }

  /** Shows the controls that mean something now: the bands that play (one at a time when there are
   * more than four), and no gain on a cut or a notch. */
  private syncBands(params: Record<string, number | undefined>): void {
    const count = this.options.bandPickerHost ? eqBandCount(params) : EQ_STANDARD_BANDS;
    const oneBand = eqShowsOneBand(count);
    if (this.selectedBand >= count) {
      this.selectedBand = count - 1;
      this.bandTapped = false;
    }
    this.options.bandsHost?.querySelectorAll<HTMLElement>(".eq-band").forEach((band, index) => {
      band.hidden = index >= count || (oneBand && index !== this.selectedBand);
      const gain = band.querySelector<HTMLElement>(".eq-knob-control");
      if (gain) gain.hidden = !eqTypeHasGain(eqBandType(params, index));
      const shape = band.querySelector<HTMLButtonElement>(".enum-picker-trigger");
      if (shape) showEnumPickerChoice(shape, this.shapeParam(index), eqBandTypeValue(params, index));
    });
    const picker = this.options.bandPickerHost;
    const select = picker?.querySelector<HTMLSelectElement>(`[data-eq-bands]`);
    if (select) select.value = `${EQ_BAND_COUNTS.indexOf(count)}`;
    const strip = picker?.querySelector<HTMLElement>("[data-eq-band-strip]");
    if (strip) renderEqBandStrip(strip, count, this.selectedBand, (band) => this.selectBand(band));
    this.curve?.setSelectedBand(oneBand || this.bandTapped ? this.selectedBand : -1, this.bandTapped);
  }

  private selectBand(bandIndex: number): void {
    this.selectedBand = bandIndex;
    this.bandTapped = true;
    this.syncBands(this.binding.readParams());
  }

  /** A band's shape, as the flyout of shapes picks it. */
  private shapeParam(bandIndex: number): ParameterDef {
    const types = EQ_BAND_TYPES[bandIndex];
    return {
      key: EQ_BAND_KEYS[bandIndex].shape ?? "",
      name: tr("app.bandShape", { index: EQ_BAND_LABELS[bandIndex] }),
      default: 0,
      min: 0,
      max: types.length - 1,
      step: 1,
      unit: "enum",
      labels: types.map((type) => eqBandTypeLabel(bandIndex, type)),
      labelInfo: types.map((type) => ({ icon: EQ_BAND_TYPE_ICONS[type] })),
      control: "picker",
    };
  }

  private buildBandPicker(): void {
    const host = this.options.bandPickerHost;
    if (!host) {
      return;
    }
    host.classList.add("eq-band-picker");
    host.innerHTML = `
      <label class="eq-band-count">${trHtml("effects.bands")}
        <select class="eq-band-count-select" data-eq-bands>
          ${EQ_BAND_COUNTS.map((count, index) => `<option value="${index}">${count}</option>`).join("")}
        </select>
      </label>
      <div data-eq-band-strip hidden></div>`;
    host.querySelector<HTMLSelectElement>("[data-eq-bands]")?.addEventListener("change", (event) => {
      this.onKnobChanged(EQ_BANDS_KEY, Number((event.target as HTMLSelectElement).value), true);
    });
  }

  /**
   * Emits the band rows and constructs a knob per control. This replaces what
   * used to be ~120 lines of hand-written markup plus twelve near-identical
   * `new GenericKnob({...})` blocks per EQ.
   */
  private buildBandControls(): void {
    const host = this.options.bandsHost;
    if (!host) {
      return;
    }

    const knobHtml = (id: string, label: string, value: number) => `
      <div class="eq-knob-control">
        <span class="knob-label">${label}</span>
        <div class="knob" data-param="${escapeHtml(id)}" data-value="${value}">
          <div class="knob-indicator"></div>
        </div>
        <span class="knob-value" data-knob-value="${escapeHtml(id)}"></span>
      </div>`;

    const params = this.binding.readParams();
    host.classList.add("eq-bands");
    host.innerHTML = this.bandKeys().map((keys, index) => {
      const prefix = `${this.options.idPrefix}_${index}`;
      return `
        <div class="eq-band">
          <span class="eq-band-title">${EQ_BAND_LABELS[index].toUpperCase()}
          ${keys.shape ? buildEnumPickerButtonHtml(this.options.idPrefix, this.shapeParam(index), eqBandTypeValue(params, index)) : ""}
          </span>
          <div class="eq-knob-group">
            ${knobHtml(`${prefix}_gain`, tr("common.gain"), this.valueFor(params, keys.gain, 0))}
            ${knobHtml(`${prefix}_freq`, tr("common.freq"), this.valueFor(params, keys.freq, EQ_FREQ_DEFAULTS[index]))}
            ${knobHtml(`${prefix}_q`, "Q", this.valueFor(params, keys.q, EQ_BAND_RANGES[index].qDefault))}
          </div>
        </div>`;
    }).join("");

    // The flyout reads the EQ's values as a node's, whichever EQ this is.
    const binding = this.binding;
    const settings: EnumPickerOwner = {
      id: this.options.idPrefix,
      get params() {
        return binding.readParams();
      },
    };
    const shapes = this.bandKeys().flatMap((keys, index) => (keys.shape ? [this.shapeParam(index)] : []));
    bindEnumPickerTriggers(host, settings, shapes, (def, value) => this.onKnobChanged(def.key, value, true));

    this.bandKnobs = this.bandKeys().map((keys, index) => {
      const range = EQ_BAND_RANGES[index];
      const prefix = `${this.options.idPrefix}_${index}`;
      const make = (
        suffix: string, min: number, max: number, def: number,
        format: (value: number) => string, sensitivity: number, paramKey: string
      ): GenericKnob | null => {
        const id = `${prefix}_${suffix}`;
        const element = host.querySelector<HTMLElement>(`.knob[data-param="${id}"]`);
        if (!element) {
          return null;
        }
        return new GenericKnob({
          knobElement: element,
          paramId: id,
          minValue: min,
          maxValue: max,
          defaultValue: def,
          displayFormat: format,
          valueDisplay: host.querySelector<HTMLElement>(`[data-knob-value="${id}"]`),
          sensitivity,
          taper: suffix === "freq" || suffix === "q" ? "log" : "linear",
          stepValue: suffix === "freq" ? 1 : undefined,
          // The panel routes every change through the binding itself; the knob
          // must never take its own shortcut to the engine.
          sendParameter: false,
          onValueChange: (value) => this.onKnobChanged(paramKey, value, false),
          onValueCommit: (value) => this.onKnobChanged(paramKey, value, true),
        });
      };

      // Sensitivities scale with each control's range so every knob feels the
      // same under the hand regardless of what it spans.
      const gain = make("gain", -EQ_BAND_GAIN_DB, EQ_BAND_GAIN_DB, 0, formatGain, 0.1, keys.gain);
      const freq = make("freq", range.freqMin, range.freqMax, EQ_FREQ_DEFAULTS[index], formatFreq,
                        Math.max(1, (range.freqMax - range.freqMin) / 240), keys.freq);
      const q = make("q", range.qMin, range.qMax, range.qDefault, formatQ, 0.05, keys.q);
      return gain && freq && q ? { gain, freq, q } : null;
    }).filter((entry): entry is BandKnobs => entry !== null);
  }

  private onKnobChanged(paramKey: string, value: number, commit: boolean): void {
    if (this.syncing) {
      return;
    }
    this.binding.writeParams({ [paramKey]: value }, commit);
    this.syncBands(this.binding.readParams());
    this.renderCurve(this.binding.readParams());
    if (commit) {
      appendLog(`${this.binding.label} ${paramKey} → ${value.toFixed(2)}`);
    }
    this.options.onChanged?.();
  }

  private renderCurve(params: Record<string, number | undefined>): void {
    const canvas = this.options.canvas;
    if (!canvas) {
      return;
    }
    const configs = buildEqBandConfigsFromParams(params);
    if (this.curve) {
      this.curve.updateBands(configs);
      return;
    }
    // Built lazily: inside a modal the canvas has no size until it is shown,
    // and a curve constructed against a zero-sized canvas draws nothing.
    if (canvas.clientWidth <= 0 || canvas.clientHeight <= 0) {
      return;
    }
    this.curve = new EqCurveInteraction(
      canvas,
      configs,
      (bandIndex, freq, gainDb, q) => this.onCurveBandChanged(bandIndex, freq, gainDb, q, false),
      (bandIndex, freq, gainDb, q) => this.onCurveBandChanged(bandIndex, freq, gainDb, q, true),
      (bandIndex) => this.selectBand(bandIndex)
    );
    this.syncBands(params);
    this.curve.setSpectrum(this.spectrumWatcher?.spectrum ?? null);
  }

  /** Keeps the source's spectrum behind the curve while the curve is on screen. */
  private bindSpectrum(): void {
    const { canvas, spectrumSource } = this.options;
    if (!canvas || !spectrumSource) {
      return;
    }
    this.spectrumWatcher = new EqSpectrumWatcher(canvas, spectrumSource, (spectrum) => this.showSpectrum(spectrum));
  }

  /** Draws the curve at its new size: turning a phone, or choosing more bands, changes it. */
  private watchSize(): void {
    const { canvas } = this.options;
    if (!canvas || typeof ResizeObserver === "undefined") {
      return;
    }
    this.sizeWatcher = new ResizeObserver(() => {
      if (canvas.clientWidth !== canvas.width || canvas.clientHeight !== canvas.height) {
        this.renderCurve(this.binding.readParams());
      }
    });
    this.sizeWatcher.observe(canvas);
  }

  private showSpectrum(spectrum: EqSpectrum | null): void {
    if (this.curve) {
      this.curve.setSpectrum(spectrum);
    } else if (spectrum) {
      // The first frame can beat the host's own render after a modal opens;
      // building the curve now is what puts the spectrum on screen.
      this.renderCurve(this.binding.readParams());
    }
  }

  private onCurveBandChanged(bandIndex: number, freq: number, gainDb: number, q: number, commit: boolean): void {
    const changed = eqBandChangeToParams(bandIndex, freq, gainDb, q);
    this.binding.writeParams(changed, commit);

    // Keep the knobs showing what the curve is doing. Guarded, or each
    // setValue would call straight back into onKnobChanged.
    const knobs = this.bandKnobs[bandIndex];
    if (knobs) {
      this.syncing = true;
      try {
        knobs.gain.setValue(gainDb);
        knobs.freq.setValue(freq);
        knobs.q.setValue(q);
      } finally {
        this.syncing = false;
      }
    }

    if (commit) {
      appendLog(`${this.binding.label} ${EQ_BAND_LABELS[bandIndex]}: ${Math.round(freq)}Hz ${gainDb >= 0 ? "+" : ""}${gainDb.toFixed(1)}dB Q:${q.toFixed(1)}`);
    }
    this.options.onChanged?.();
  }

  private bindToggle(): void {
    const toggle = this.options.toggle;
    if (!toggle || toggle.dataset.eqPanelBound === "true") {
      return;
    }
    toggle.dataset.eqPanelBound = "true";
    toggle.addEventListener("change", () => {
      this.binding.writeEnabled(toggle.checked);
      this.syncEnabledState();
      appendLog(`${this.binding.label} → ${toggle.checked ? "on" : "off"}`);
      this.options.onChanged?.();
    });
  }

  private bindResetButton(): void {
    const button = this.options.resetButton;
    if (!button || button.dataset.eqPanelBound === "true") {
      return;
    }
    button.dataset.eqPanelBound = "true";
    button.addEventListener("click", () => this.resetToDefaults());
  }
}
