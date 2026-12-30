/**
 * Shared Tone3000 "Search by Audio" (Tone2Vec) & "Find Similar Model" control panel.
 *
 * Mounted by both the Resource Browser modal (Tone 3000 tab) and the Tones panel
 * (Tone 3000 tab). Handles file picking / drag-and-drop, browser audio decoding,
 * waveform range selection (reusing `waveform/render.ts` and `waveform/rangeSelect.ts`),
 * local snippet playback, 48 kHz mono 24-bit WAV conversion, embedding caching across
 * filter changes, and model-ID similarity searches.
 */

import { getPlaySvg, getStopSvg } from "./iconAssets.js";
import type { Tone3000Model, Tone3000SimilarModel, Tone3000Tone } from "./tone3000ApiTypes.js";
import {
  embedTone3000AudioWav,
  findSimilarTone3000Models,
  mapGearFilterToApi,
  TONE2VEC_GEAR_FILTERS,
} from "./tone3000AudioSearch.js";
import {
  computePeakTrace,
  computeRms,
  downmixToMono,
  encodeMono24BitWav,
  pickInitialSnippetRange,
  renderSnippetToMono48k,
  TONE2VEC_MAX_SECONDS,
  TONE2VEC_MIN_SECONDS,
  TONE2VEC_SILENCE_RMS_THRESHOLD,
} from "./tone3000WavEncoder.js";
import { isMobileApp } from "./mobileApp.js";
import { escapeHtml } from "./utils.js";
import type { RangeHandle, RatioRange } from "./waveform/range.js";
import { bindRangeSelect, type RangeSelectController } from "./waveform/rangeSelect.js";
import { drawWaveform } from "./waveform/render.js";
import { tr, trHtml } from "./i18n.js";

const WAVEFORM_BINS = 240;
const SIMILAR_RESULT_LIMIT = 20;
const ACCEPTED_AUDIO_EXTENSIONS = ".wav,.mp3,.m4a,.aac,.ogg,.flac,.aif,.aiff,audio/*";

export interface Tone3000AudioSearchSource {
  kind: "audio" | "model";
  label: string;
  tone?: Tone3000Tone;
  model?: Tone3000Model;
  snippetStartSec?: number;
  snippetEndSec?: number;
}

export interface Tone3000AudioSearchCallbacks {
  onLoading(message: string): void;
  onResults(results: Tone3000SimilarModel[], source: Tone3000AudioSearchSource): void;
  onError(message: string): void;
  onCleared(): void;
}

interface LoadedAudioFile {
  key: string;
  name: string;
  buffer: AudioBuffer;
  peaks: number[];
  durationSec: number;
  startSec: number;
  endSec: number;
}

interface CachedAudioEmbedding {
  fileKey: string;
  startKey: number;
  endKey: number;
  embedding: number[];
}

function formatTimeSec(sec: number): string {
  const safe = Math.max(0, Number.isFinite(sec) ? sec : 0);
  const mins = Math.floor(safe / 60);
  const rem = safe - mins * 60;
  const whole = Math.floor(rem);
  const tenths = Math.floor((rem - whole) * 10);
  return `${mins}:${String(whole).padStart(2, "0")}.${tenths}`;
}

function roundTenth(sec: number): number {
  return Math.round(sec * 10) / 10;
}

function clampMaxSpan(
  startRatio: number,
  endRatio: number,
  durationSec: number,
  movedHandle: RangeHandle,
): RatioRange {
  if (durationSec <= TONE2VEC_MAX_SECONDS) {
    return { startRatio, endRatio };
  }
  const maxRatio = TONE2VEC_MAX_SECONDS / durationSec;
  if (endRatio - startRatio <= maxRatio) {
    return { startRatio, endRatio };
  }
  if (movedHandle === "start") {
    return { startRatio, endRatio: Math.min(1, startRatio + maxRatio) };
  }
  return { startRatio: Math.max(0, endRatio - maxRatio), endRatio };
}

export class Tone3000AudioSearchPanel {
  private readonly idPrefix: string;
  private fileInputEl: HTMLInputElement | null = null;
  private dropZoneEl: HTMLElement | null = null;
  private waveformWrapEl: HTMLElement | null = null;
  private canvasEl: HTMLCanvasElement | null = null;
  private fileMetaEl: HTMLElement | null = null;
  private rangeReadoutEl: HTMLElement | null = null;
  private playBtnEl: HTMLButtonElement | null = null;
  private gearSelectEl: HTMLSelectElement | null = null;
  private verifiedCheckboxEl: HTMLInputElement | null = null;
  private searchBtnEl: HTMLButtonElement | null = null;
  private statusEl: HTMLElement | null = null;
  private modelBannerEl: HTMLElement | null = null;
  private audioSectionEl: HTMLElement | null = null;
  private rangeController: RangeSelectController | null = null;
  private resizeObserver: ResizeObserver | null = null;

  private loadedAudio: LoadedAudioFile | null = null;
  private cachedEmbedding: CachedAudioEmbedding | null = null;
  private similarTarget: { tone: Tone3000Tone; model: Tone3000Model } | null = null;
  private selectedGear = "all";
  private verifiedOnly = false;
  private busy = false;
  private requestSeq = 0;
  private decodeSeq = 0;
  private playbackSeq = 0;

  // Local snippet playback state
  private audioCtx: AudioContext | null = null;
  private activeSource: AudioBufferSourceNode | null = null;
  private playStartedAtCtx = 0;
  private playOffsetSec = 0;
  private playEndSec = 0;
  private playRafId: number | null = null;

  constructor(
    private readonly container: HTMLElement,
    private readonly callbacks: Tone3000AudioSearchCallbacks,
    options: { idPrefix: string; defaultGear?: string },
  ) {
    this.idPrefix = options.idPrefix;
    this.selectedGear = options.defaultGear ?? "all";
    this.mount();
  }

  setDefaultGear(gearValue: string): void {
    const normalized = gearValue === "full-rig"
      ? "amp-cab"
      : gearValue === "preamp"
        ? "outboard"
        : TONE2VEC_GEAR_FILTERS.some((entry) => entry.value === gearValue)
          ? gearValue
          : "all";
    this.selectedGear = normalized;
    if (this.gearSelectEl) {
      this.gearSelectEl.value = normalized;
    }
  }

  getActiveSource(): Tone3000AudioSearchSource | null {
    if (this.similarTarget) {
      const title = this.similarTarget.tone.title || this.similarTarget.tone.name || tr("common.tone");
      return {
        kind: "model",
        label: `${title} — ${this.similarTarget.model.name}`,
        tone: this.similarTarget.tone,
        model: this.similarTarget.model,
      };
    }
    if (this.loadedAudio) {
      return {
        kind: "audio",
        label: this.loadedAudio.name,
        snippetStartSec: this.loadedAudio.startSec,
        snippetEndSec: this.loadedAudio.endSec,
      };
    }
    return null;
  }

  async searchSimilarToModel(tone: Tone3000Tone, model: Tone3000Model): Promise<void> {
    this.stopPlayback();
    this.similarTarget = { tone, model };
    this.syncVisibility();
    await this.runSimilarByModel();
  }

  clearModelTarget(): void {
    if (!this.similarTarget) return;
    ++this.requestSeq;
    this.busy = false;
    this.similarTarget = null;
    this.syncVisibility();
    this.syncSearchButton();
    this.setStatus("");
    this.callbacks.onCleared();
  }

  stopPlayback(): void {
    ++this.playbackSeq;
    if (this.playRafId !== null) {
      cancelAnimationFrame(this.playRafId);
      this.playRafId = null;
    }
    if (this.activeSource) {
      try {
        this.activeSource.onended = null;
        this.activeSource.stop();
        this.activeSource.disconnect();
      } catch {
        // Already stopped.
      }
      this.activeSource = null;
    }
    this.updatePlayButton();
    this.draw();
  }

  redraw(): void {
    this.draw();
  }

  destroy(): void {
    this.stopPlayback();
    this.rangeController?.destroy();
    this.rangeController = null;
    this.resizeObserver?.disconnect();
    this.resizeObserver = null;
    if (this.audioCtx) {
      void this.audioCtx.close().catch(() => undefined);
      this.audioCtx = null;
    }
  }

  private mount(): void {
    const p = escapeHtml(this.idPrefix);
    const gearOptions = TONE2VEC_GEAR_FILTERS.map((entry) => {
      const selected = entry.value === this.selectedGear ? " selected" : "";
      return `<option value="${escapeHtml(entry.value)}"${selected}>${escapeHtml(entry.label)}</option>`;
    }).join("");

    this.container.innerHTML = `
      <div class="t3k-audio-panel">
        <div class="t3k-audio-model-banner" id="${p}-model-banner" hidden></div>
        <div class="t3k-audio-section" id="${p}-audio-section">
          <input type="file" id="${p}-file-input" accept="${ACCEPTED_AUDIO_EXTENSIONS}" hidden />
          <div class="t3k-audio-dropzone" id="${p}-dropzone" tabindex="0" role="button" aria-label="${trHtml("tone3000.chooseOrDropAnAudio")}">
            <div class="t3k-audio-dropzone-text">
              <strong>${trHtml("tone3000.dropAGuitarAudioFile")}</strong> ${trHtml("tone3000.or")}
              <button type="button" class="btn btn-secondary t3k-audio-browse-btn" data-t3k-audio-browse>${trHtml("tone3000.chooseAudioFile")}</button>
            </div>
            <div class="t3k-audio-dropzone-hint">${trHtml("tone3000.wavMp3M4aFlacOgg")}</div>
          </div>
          <div class="t3k-audio-editor" id="${p}-editor" hidden>
            <div class="t3k-audio-editor-head">
              <span class="t3k-audio-file-meta" id="${p}-file-meta"></span>
              <button type="button" class="btn btn-secondary t3k-audio-change-btn" data-t3k-audio-browse>${trHtml("tone3000.changeFile")}</button>
            </div>
            <div class="t3k-audio-waveform-wrap">
              <canvas class="t3k-audio-waveform" id="${p}-canvas" tabindex="0" aria-label="${trHtml("tone3000.audioSnippetWaveformSelection")}"></canvas>
            </div>
            <div class="t3k-audio-snippet-bar">
              <button type="button" class="btn btn-secondary t3k-audio-play-btn" id="${p}-play-btn" title="${trHtml("tone3000.auditionSelectedSnippet")}">${getPlaySvg()} <span>${trHtml("tone3000.playSnippet")}</span></button>
              <span class="t3k-audio-range-readout" id="${p}-range-readout"></span>
            </div>
            <p class="t3k-audio-privacy-note">${trHtml("tone3000.dragHandlesToPick2")}</p>
          </div>
        </div>
        <div class="t3k-audio-controls">
          <label class="t3k-audio-filter">
            <span>${trHtml("common.gear")}</span>
            <select id="${p}-gear" class="themed-select">${gearOptions}</select>
          </label>
          <label class="t3k-audio-verified">
            <input type="checkbox" id="${p}-verified" />
            <span>${trHtml("tone3000.verifiedCreatorsOnly")}</span>
          </label>
          <button type="button" class="btn btn-primary t3k-audio-search-btn" id="${p}-search-btn" disabled>${trHtml("tone3000.findMatchingTones")}</button>
        </div>
        <div class="t3k-audio-status" id="${p}-status" aria-live="polite"></div>
      </div>
    `;

    this.fileInputEl = this.container.querySelector(`#${this.idPrefix}-file-input`);
    this.dropZoneEl = this.container.querySelector(`#${this.idPrefix}-dropzone`);
    this.waveformWrapEl = this.container.querySelector(`#${this.idPrefix}-editor`);
    this.canvasEl = this.container.querySelector(`#${this.idPrefix}-canvas`);
    this.fileMetaEl = this.container.querySelector(`#${this.idPrefix}-file-meta`);
    this.rangeReadoutEl = this.container.querySelector(`#${this.idPrefix}-range-readout`);
    this.playBtnEl = this.container.querySelector(`#${this.idPrefix}-play-btn`);
    this.gearSelectEl = this.container.querySelector(`#${this.idPrefix}-gear`);
    this.verifiedCheckboxEl = this.container.querySelector(`#${this.idPrefix}-verified`);
    this.searchBtnEl = this.container.querySelector(`#${this.idPrefix}-search-btn`);
    this.statusEl = this.container.querySelector(`#${this.idPrefix}-status`);
    this.modelBannerEl = this.container.querySelector(`#${this.idPrefix}-model-banner`);
    this.audioSectionEl = this.container.querySelector(`#${this.idPrefix}-audio-section`);

    this.bindEvents();
    this.syncVisibility();
  }

  private bindEvents(): void {
    this.container.addEventListener("click", (event) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("[data-t3k-audio-browse]")) {
        event.stopPropagation();
        this.fileInputEl?.click();
        return;
      }
      if (target?.closest("[data-t3k-audio-clear-model]")) {
        this.clearModelTarget();
      }
    });

    this.fileInputEl?.addEventListener("change", () => {
      const file = this.fileInputEl?.files?.[0];
      if (this.fileInputEl) {
        this.fileInputEl.value = "";
      }
      if (file) {
        void this.loadFile(file);
      }
    });

    const wireDropTarget = (el: HTMLElement | null): void => {
      if (!el) return;
      el.addEventListener("dragover", (event) => {
        event.preventDefault();
        el.classList.add("is-drag-over");
      });
      el.addEventListener("dragleave", () => {
        el.classList.remove("is-drag-over");
      });
      el.addEventListener("drop", (event) => {
        event.preventDefault();
        el.classList.remove("is-drag-over");
        const file = event.dataTransfer?.files?.[0];
        if (file) {
          void this.loadFile(file);
        }
      });
    };
    wireDropTarget(this.dropZoneEl);
    wireDropTarget(this.waveformWrapEl);

    this.dropZoneEl?.addEventListener("click", () => this.fileInputEl?.click());
    this.dropZoneEl?.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        this.fileInputEl?.click();
      }
    });

    this.playBtnEl?.addEventListener("click", () => {
      if (this.activeSource) {
        this.stopPlayback();
      } else {
        void this.startPlayback();
      }
    });

    this.gearSelectEl?.addEventListener("change", () => {
      this.selectedGear = this.gearSelectEl?.value ?? "all";
      void this.rerunWithFiltersIfReady();
    });

    this.verifiedCheckboxEl?.addEventListener("change", () => {
      this.verifiedOnly = Boolean(this.verifiedCheckboxEl?.checked);
      void this.rerunWithFiltersIfReady();
    });

    this.searchBtnEl?.addEventListener("click", () => {
      if (this.similarTarget) {
        void this.runSimilarByModel();
      } else {
        void this.runAudioSearch();
      }
    });

    if (this.canvasEl) {
      this.rangeController = bindRangeSelect({
        canvas: this.canvasEl,
        isEnabled: () => Boolean(this.loadedAudio && this.loadedAudio.durationSec >= TONE2VEC_MIN_SECONDS),
        getRange: () => this.getRangeRatio(),
        getMinSpanRatio: () => {
          const dur = this.loadedAudio?.durationSec ?? 0;
          return dur > 0 ? Math.min(1, TONE2VEC_MIN_SECONDS / dur) : 0;
        },
        getDurationSec: () => this.loadedAudio?.durationSec ?? 0,
        nudgeStepSec: { fine: 0.2, coarse: 1.0 },
        onResize: (range, handle) => {
          if (!this.loadedAudio) return;
          const clamped = clampMaxSpan(range.startRatio, range.endRatio, this.loadedAudio.durationSec, handle);
          this.loadedAudio.startSec = clamped.startRatio * this.loadedAudio.durationSec;
          this.loadedAudio.endSec = clamped.endRatio * this.loadedAudio.durationSec;
          this.updateRangeReadout();
        },
        onCreate: (range) => {
          if (!this.loadedAudio) return;
          const clamped = clampMaxSpan(range.startRatio, range.endRatio, this.loadedAudio.durationSec, "end");
          this.loadedAudio.startSec = clamped.startRatio * this.loadedAudio.durationSec;
          this.loadedAudio.endSec = clamped.endRatio * this.loadedAudio.durationSec;
          this.updateRangeReadout();
        },
        onSeek: (ratio) => {
          if (!this.loadedAudio) return;
          const pos = ratio * this.loadedAudio.durationSec;
          if (pos >= this.loadedAudio.startSec && pos < this.loadedAudio.endSec) {
            void this.startPlayback(pos);
          }
        },
        onCommit: () => {
          this.stopPlayback();
          this.updateRangeReadout();
          this.syncSearchButton();
        },
        render: () => this.draw(),
      });

      if (typeof ResizeObserver !== "undefined") {
        this.resizeObserver = new ResizeObserver(() => this.draw());
        this.resizeObserver.observe(this.canvasEl);
      }
    }
  }

  private getRangeRatio(): RatioRange | null {
    if (!this.loadedAudio || this.loadedAudio.durationSec <= 0) {
      return null;
    }
    return {
      startRatio: this.loadedAudio.startSec / this.loadedAudio.durationSec,
      endRatio: this.loadedAudio.endSec / this.loadedAudio.durationSec,
    };
  }

  private ensureAudioContext(): AudioContext {
    if (!this.audioCtx) {
      const Ctor = globalThis.AudioContext
        ?? (globalThis as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!Ctor) {
        throw new Error(tr("tone3000.webAudioApiIsNot"));
      }
      this.audioCtx = new Ctor();
    }
    return this.audioCtx;
  }

  private async loadFile(file: File): Promise<void> {
    const decodeId = ++this.decodeSeq;
    ++this.requestSeq;
    this.busy = false;
    this.stopPlayback();
    this.similarTarget = null;
    this.callbacks.onCleared();
    this.setStatus(tr("tone3000.decoding", { name: file.name }));

    try {
      const arrayBuffer = await file.arrayBuffer();
      if (decodeId !== this.decodeSeq) return;
      const ctx = this.ensureAudioContext();
      const decoded = await ctx.decodeAudioData(arrayBuffer.slice(0));
      if (decodeId !== this.decodeSeq) return;
      const mono = downmixToMono(decoded);
      const peaks = computePeakTrace(mono, WAVEFORM_BINS);
      const durationSec = decoded.duration;
      const initial = pickInitialSnippetRange(durationSec, mono, decoded.sampleRate);

      this.loadedAudio = {
        key: `${file.name}:${file.size}:${file.lastModified}`,
        name: file.name,
        buffer: decoded,
        peaks,
        durationSec,
        startSec: initial.startSec,
        endSec: initial.endSec,
      };
      this.cachedEmbedding = null;
      this.syncVisibility();
      this.updateFileMeta();
      this.updateRangeReadout();
      this.syncSearchButton();

      if (durationSec < TONE2VEC_MIN_SECONDS) {
        this.setStatus(tr("tone3000.clipIsSTone3000Requires", { durationSec: durationSec.toFixed(1), min: TONE2VEC_MIN_SECONDS }), true);
      } else {
        this.setStatus("");
      }
      this.draw();
    } catch (error) {
      if (decodeId !== this.decodeSeq) return;
      const msg = error instanceof Error ? error.message : String(error);
      this.setStatus(tr("tone3000.couldNotDecodeAudioFile", { msg }), true);
    }
  }

  private async startPlayback(fromSec?: number): Promise<void> {
    if (!this.loadedAudio) return;
    this.stopPlayback();
    const playId = ++this.playbackSeq;
    const expectedAudio = this.loadedAudio;
    try {
      const ctx = this.ensureAudioContext();
      if (ctx.state === "suspended") await ctx.resume();
      if (playId !== this.playbackSeq || this.loadedAudio !== expectedAudio) return;
      const start = fromSec !== undefined
        ? Math.max(this.loadedAudio.startSec, Math.min(this.loadedAudio.endSec - 0.05, fromSec))
        : this.loadedAudio.startSec;
      const duration = Math.max(0.05, this.loadedAudio.endSec - start);

      const source = ctx.createBufferSource();
      source.buffer = this.loadedAudio.buffer;
      source.connect(ctx.destination);
      source.onended = () => {
        if (this.activeSource === source) {
          this.stopPlayback();
        }
      };

      this.activeSource = source;
      this.playStartedAtCtx = ctx.currentTime;
      this.playOffsetSec = start;
      this.playEndSec = this.loadedAudio.endSec;
      source.start(0, start, duration);
      this.updatePlayButton();
      this.tickPlayhead();
    } catch (error) {
      this.stopPlayback();
      this.setStatus(error instanceof Error ? error.message : tr("tone3000.couldNotPlayAudioSnippet"), true);
    }
  }

  private tickPlayhead(): void {
    this.draw();
    if (!this.activeSource || !this.audioCtx) {
      return;
    }
    const elapsed = this.audioCtx.currentTime - this.playStartedAtCtx;
    if (this.playOffsetSec + elapsed >= this.playEndSec) {
      this.stopPlayback();
      return;
    }
    this.playRafId = requestAnimationFrame(() => this.tickPlayhead());
  }

  private updatePlayButton(): void {
    if (!this.playBtnEl) return;
    const playing = Boolean(this.activeSource);
    this.playBtnEl.innerHTML = playing
      ? `${getStopSvg()} <span>${trHtml("common.stop")}</span>`
      : `${getPlaySvg()} <span>${trHtml("tone3000.playSnippet")}</span>`;
    this.playBtnEl.title = playing ? tr("tone3000.stopSnippetPlayback") : tr("tone3000.auditionSelectedSnippet");
  }

  private updateFileMeta(): void {
    if (!this.fileMetaEl || !this.loadedAudio) return;
    const { name, buffer, durationSec } = this.loadedAudio;
    const khz = (buffer.sampleRate / 1000).toFixed(1).replace(/\.0$/, "");
    const ch = buffer.numberOfChannels === 1 ? tr("common.monoLower") : `${buffer.numberOfChannels}ch`;
    this.fileMetaEl.textContent = `${name} · ${formatTimeSec(durationSec)} · ${khz} kHz ${ch}`;
  }

  private updateRangeReadout(): void {
    if (!this.rangeReadoutEl || !this.loadedAudio) return;
    const span = Math.max(0, this.loadedAudio.endSec - this.loadedAudio.startSec);
    const valid = span >= TONE2VEC_MIN_SECONDS - 0.01 && span <= TONE2VEC_MAX_SECONDS + 0.01;
    this.rangeReadoutEl.textContent = tr("tone3000.snippetS", { startSec: formatTimeSec(this.loadedAudio.startSec), endSec: formatTimeSec(this.loadedAudio.endSec), span: span.toFixed(1) });
    this.rangeReadoutEl.classList.toggle("is-invalid", !valid);
  }

  private syncVisibility(): void {
    const hasModelTarget = Boolean(this.similarTarget);
    const hasAudio = Boolean(this.loadedAudio);

    if (this.modelBannerEl) {
      this.modelBannerEl.hidden = !hasModelTarget;
      if (this.similarTarget) {
        const toneTitle = this.similarTarget.tone.title || this.similarTarget.tone.name || tr("common.tone");
        const modelName = this.similarTarget.model.name || String(this.similarTarget.model.id);
        this.modelBannerEl.innerHTML = `
          <div class="t3k-audio-model-banner-info">
            <span class="t3k-audio-model-banner-eyebrow">${trHtml("tone3000.similarToA2Model")}</span>
            <strong>${escapeHtml(toneTitle)}</strong>
            <span class="t3k-audio-model-banner-model">${escapeHtml(modelName)}</span>
          </div>
          ${isMobileApp() ? "" : `<button type="button" class="btn btn-secondary" data-t3k-audio-clear-model>${trHtml("tone3000.searchByAudioFileInstead")}</button>`}
        `;
      }
    }

    if (this.audioSectionEl) {
      this.audioSectionEl.hidden = hasModelTarget;
    }
    if (this.dropZoneEl) {
      this.dropZoneEl.hidden = hasAudio;
    }
    if (this.waveformWrapEl) {
      this.waveformWrapEl.hidden = !hasAudio;
    }
    this.syncSearchButton();
  }

  private syncSearchButton(): void {
    if (!this.searchBtnEl) return;
    if (this.similarTarget) {
      this.searchBtnEl.textContent = this.busy ? tr("common.searching") : tr("tone3000.refreshSimilar");
      this.searchBtnEl.disabled = this.busy;
      return;
    }
    const span = this.loadedAudio ? this.loadedAudio.endSec - this.loadedAudio.startSec : 0;
    const valid = Boolean(this.loadedAudio)
      && this.loadedAudio!.durationSec >= TONE2VEC_MIN_SECONDS
      && span >= TONE2VEC_MIN_SECONDS - 0.01
      && span <= TONE2VEC_MAX_SECONDS + 0.01;
    this.searchBtnEl.textContent = this.busy ? tr("common.matching") : tr("tone3000.findMatchingTones");
    this.searchBtnEl.disabled = this.busy || !valid;
  }

  private setStatus(message: string, isError = false): void {
    if (!this.statusEl) return;
    this.statusEl.textContent = message;
    this.statusEl.classList.toggle("is-error", isError);
  }

  private draw(): void {
    if (!this.canvasEl || !this.loadedAudio) {
      return;
    }
    const range = this.getRangeRatio();
    let playhead: { ratio: number; tone: "range" } | null = null;
    if (this.activeSource && this.audioCtx && this.loadedAudio.durationSec > 0) {
      const pos = this.playOffsetSec + (this.audioCtx.currentTime - this.playStartedAtCtx);
      playhead = {
        ratio: Math.max(0, Math.min(1, pos / this.loadedAudio.durationSec)),
        tone: "range",
      };
    }

    drawWaveform(this.canvasEl, {
      lanes: [this.loadedAudio.peaks],
      range: range
        ? {
            startRatio: range.startRatio,
            endRatio: range.endRatio,
            selectedHandle: this.rangeController?.getSelectedHandle() ?? "start",
            tone: "active",
            emphasis: "shade",
          }
        : null,
      playhead,
    });
  }

  private currentFilters(): { gear?: string[]; verified?: boolean; limit: number } {
    const gear = mapGearFilterToApi(this.selectedGear);
    return {
      limit: SIMILAR_RESULT_LIMIT,
      ...(gear ? { gear } : {}),
      ...(this.verifiedOnly ? { verified: true } : {}),
    };
  }

  private isEmbeddingCachedForCurrentSnippet(): boolean {
    if (!this.cachedEmbedding || !this.loadedAudio) {
      return false;
    }
    return this.cachedEmbedding.fileKey === this.loadedAudio.key
      && this.cachedEmbedding.startKey === roundTenth(this.loadedAudio.startSec)
      && this.cachedEmbedding.endKey === roundTenth(this.loadedAudio.endSec);
  }

  private async rerunWithFiltersIfReady(): Promise<void> {
    if (this.similarTarget) {
      await this.runSimilarByModel();
      return;
    }
    if (this.isEmbeddingCachedForCurrentSnippet()) {
      await this.runAudioSearch();
    }
  }

  private async runSimilarByModel(): Promise<void> {
    const target = this.similarTarget;
    if (!target) return;
    const modelIdNum = Number(target.model.id);
    if (!Number.isInteger(modelIdNum) || modelIdNum <= 0) {
      this.setStatus(tr("tones.invalidModelIdForSimilarity"), true);
      return;
    }

    const seq = ++this.requestSeq;
    this.busy = true;
    this.syncSearchButton();
    this.setStatus(tr("tone3000.findingSimilarA2Captures"));
    this.callbacks.onLoading(tr("tone3000.findingSimilarA2Captures"));

    try {
      const results = await findSimilarTone3000Models({
        model_id: modelIdNum,
        ...this.currentFilters(),
      });
      if (seq !== this.requestSeq) return;
      this.setStatus(results.length ? tr("tone3000.foundSimilarA2Captures", { count: results.length }) : tr("tone3000.noMatchingCapturesFoundFor"));
      this.callbacks.onResults(results, this.getActiveSource()!);
    } catch (error) {
      if (seq !== this.requestSeq) return;
      const msg = error instanceof Error ? error.message : String(error);
      this.setStatus(msg, true);
      this.callbacks.onError(msg);
    } finally {
      if (seq === this.requestSeq) {
        this.busy = false;
        this.syncSearchButton();
      }
    }
  }

  private async runAudioSearch(): Promise<void> {
    const audio = this.loadedAudio;
    if (!audio) return;

    const span = audio.endSec - audio.startSec;
    if (span < TONE2VEC_MIN_SECONDS - 0.01 || span > TONE2VEC_MAX_SECONDS + 0.01) {
      this.setStatus(tr("tone3000.selectASnippetBetweenAnd", { min: TONE2VEC_MIN_SECONDS, max: TONE2VEC_MAX_SECONDS }), true);
      return;
    }

    const seq = ++this.requestSeq;
    this.busy = true;
    this.syncSearchButton();

    try {
      let embedding: number[];
      if (this.isEmbeddingCachedForCurrentSnippet() && this.cachedEmbedding) {
        embedding = this.cachedEmbedding.embedding;
        this.setStatus(tr("tone3000.updatingMatches"));
        this.callbacks.onLoading(tr("tone3000.updatingMatches"));
      } else {
        this.setStatus(tr("tone3000.preparing48KhzMonoWav"));
        this.callbacks.onLoading(tr("tone3000.preparing48KhzMonoWav"));

        const mono48k = await renderSnippetToMono48k(audio.buffer, audio.startSec, audio.endSec);
        if (seq !== this.requestSeq) return;

        if (computeRms(mono48k) < TONE2VEC_SILENCE_RMS_THRESHOLD) {
          throw new Error(tr("tone3000.theSelectedSnippetAppearsToBe"));
        }

        const wav = encodeMono24BitWav(mono48k);
        const embedded = await embedTone3000AudioWav(wav, audio.name, (stage) => {
          if (seq !== this.requestSeq) return;
          const label = stage === "uploading" ? tr("tone3000.uploadingSnippetToTone3000") : tr("tone3000.analysingGuitarToneWithTone2vec");
          this.setStatus(label);
          this.callbacks.onLoading(label);
        });
        if (seq !== this.requestSeq) return;

        embedding = embedded.embedding;
        this.cachedEmbedding = {
          fileKey: audio.key,
          startKey: roundTenth(audio.startSec),
          endKey: roundTenth(audio.endSec),
          embedding,
        };
      }

      this.setStatus(tr("tone3000.findingClosestA2Captures"));
      this.callbacks.onLoading(tr("tone3000.findingClosestA2Captures"));
      const results = await findSimilarTone3000Models({
        embedding,
        ...this.currentFilters(),
      });
      if (seq !== this.requestSeq) return;

      this.setStatus(results.length ? tr("tone3000.foundClosestA2Captures", { count: results.length }) : tr("tone3000.noMatchingCapturesFoundFor"));
      this.callbacks.onResults(results, this.getActiveSource()!);
    } catch (error) {
      if (seq !== this.requestSeq) return;
      const msg = error instanceof Error ? error.message : String(error);
      this.setStatus(msg, true);
      this.callbacks.onError(msg);
    } finally {
      if (seq === this.requestSeq) {
        this.busy = false;
        this.syncSearchButton();
      }
    }
  }
}
