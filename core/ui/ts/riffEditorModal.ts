/**
 * Riff Editor & Save Take modal (`#riff-save-modal`).
 *
 * Handles both:
 *  - Editing an existing library riff in-place (`updateRiff`, non-destructive trim bounds,
 *    no duplicate takes or WAV rewrites), with interactive pill tagging, live Metronome modal
 *    integration, and a collapsible Advanced section (expanded by default) for Start/End waveform
 *    editing, live trimmed preview, and DI / Rendered WAV export.
 *  - Saving a freshly imported audio file (`saveRiffTake`).
 */

import { exportRiffTake, loadRiffTakeForEdit, previewRiffTake, saveRiffTake, setMetronome, setRiffPreviewRegion, stopPreviewPlayback, updateRiff } from "./bridge.js";
import { askToSave } from "./dialogs.js";
import { getPlaySvg, getStopSvg } from "./iconAssets.js";
import { appendLog } from "./logging.js";
import { openMetronomeModal } from "./metronome.js";
import { showNotification } from "./notifications.js";
import { createTagPillInput, type TagPillController } from "./resourceBrowser/tagPillInput.js";
import { buildDefaultRiffTitle, byId, collectRiffSuggestions, computeBarsForDuration, getEffectiveTakeDurationSec, getRiffEditorDom, getSelectedRenderSampleRate, isUseRiffPresetOnPlaybackEnabled, MIN_TRIM_SPAN_RATIO, populateRenderSampleRates, populateRiffPresetSelect, populateTimingFields, readTimingInputs, REGION_SEND_DEBOUNCE_MS, resolveRiffPresetChoice, syncPresetUseActiveButton, syncUsedSongInput, TRIM_NUDGE_STEP_SEC } from "./riffEditorSupport.js";
import { getActivePresetForRender, uiState } from "./state.js";
import type { RiffEntry } from "./types.js";
import { clampRatioRange } from "./waveform/range.js";
import type { RangeHandle, RatioRange } from "./waveform/range.js";
import { bindRangeSelect } from "./waveform/rangeSelect.js";
import { drawWaveform } from "./waveform/render.js";
import { tr } from "./i18n.js";

type ModalMode = "closed" | "edit" | "saveImport";

let modalMode: ModalMode = "closed";
/** The form as it opened: what Cancel compares with. */
let openedAs = "";
/** Told when an import is not kept. */
let onImportDiscarded: (() => void) | null = null;
let editingRiffId = "";
let editingTakeId = "";
let editingBeatPattern = "";
let editingSavedPresetId = "";
let editingSavedPresetName = "";
let advancedOpen = false;
let audioLoadedForTakeId = "";
let audioLoading = false;
let waveformPeaks: number[] = [];
let fullDurationSec = 0;
let trimStartRatio = 0;
let trimEndRatio = 1;
let trimDirty = false;
let selectedHandle: RangeHandle = "start";
let previewActive = false;
let previewStartMs = 0;
let previewStartRatio = 0; // the start the preview plays from
let previewProgress = 0;
let previewAnimFrame: number | null = null;
let regionSendTimer: ReturnType<typeof setTimeout> | null = null;
let exportBusy = false;
let metronomeSyncActive = false;
let categoriesPill: TagPillController | null = null;
let tagsPill: TagPillController | null = null;

function ensurePillInputs(): void {
  const riffs = uiState.riffLibrary?.riffs ?? [];
  const categoriesHost = byId<HTMLElement>("riff-save-categories-pills");
  if (categoriesHost && (!categoriesPill || !categoriesHost.querySelector(".tag-pill-box"))) {
    categoriesPill = createTagPillInput({
      container: categoriesHost,
      placeholder: tr("riffs.addCategory"),
      suggestions: collectRiffSuggestions(riffs, "categories"),
    });
  }
  const tagsHost = byId<HTMLElement>("riff-save-tags-pills");
  if (tagsHost && (!tagsPill || !tagsHost.querySelector(".tag-pill-box"))) {
    tagsPill = createTagPillInput({
      container: tagsHost,
      placeholder: tr("common.addTag"),
      suggestions: collectRiffSuggestions(riffs, "tags"),
    });
  }
}

function getTrimRange(): { start: number; end: number } {
  const range = clampRatioRange(trimStartRatio, trimEndRatio, MIN_TRIM_SPAN_RATIO);
  return { start: range.startRatio, end: range.endRatio };
}

function getTrimWindowSec(): number {
  const range = getTrimRange();
  return Math.max(0, fullDurationSec * (range.end - range.start));
}

function computeTrimBars(): number {
  const { tempoBpm, timeSigNum, timeSigDen } = readTimingInputs();
  return computeBarsForDuration(getTrimWindowSec(), tempoBpm, timeSigNum, timeSigDen);
}

function isRepeatEnabled(): boolean {
  const input = document.getElementById("riff-edit-repeat") as HTMLInputElement | null;
  return input ? input.checked : true;
}

function sendPreviewRegionNow(includeClick = false): void {
  const range = getTrimRange();
  // The engine plays from a start that moved at once, so the playhead goes there too.
  if (range.start !== previewStartRatio) {
    previewStartRatio = range.start;
    previewStartMs = performance.now();
  }
  if (includeClick) {
    const { tempoBpm, timeSigNum, timeSigDen, clickEnabled } = readTimingInputs();
    setRiffPreviewRegion(range.start, range.end, isRepeatEnabled(), {
      metronomeClickEnabled: clickEnabled,
      tempoBpm,
      timeSigNum,
      timeSigDen,
      ...(editingBeatPattern ? { beatPattern: editingBeatPattern } : {}),
    });
    return;
  }
  setRiffPreviewRegion(range.start, range.end, isRepeatEnabled());
}

function scheduleRegionSend(): void {
  if (regionSendTimer !== null) {
    clearTimeout(regionSendTimer);
  }
  regionSendTimer = setTimeout(() => {
    regionSendTimer = null;
    if (previewActive) {
      sendPreviewRegionNow();
    }
  }, REGION_SEND_DEBOUNCE_MS);
}

function syncTimingFromMetronome(): void {
  if (modalMode === "closed" || !uiState.metronome) {
    return;
  }
  const metro = uiState.metronome;
  const tempoInput = document.getElementById("riff-save-tempo") as HTMLInputElement | null;
  const numInput = document.getElementById("riff-save-timesig-num") as HTMLInputElement | null;
  const denInput = document.getElementById("riff-save-timesig-den") as HTMLInputElement | null;
  const clickInput = document.getElementById("riff-save-click") as HTMLInputElement | null;

  if (tempoInput && typeof metro.bpm === "number" && metro.bpm > 0) {
    tempoInput.value = String(Math.round(metro.bpm));
  }
  if (numInput && typeof metro.timeSigNum === "number" && metro.timeSigNum > 0) {
    numInput.value = String(metro.timeSigNum);
  }
  if (denInput && typeof metro.timeSigDen === "number" && metro.timeSigDen > 0) {
    denInput.value = String(metro.timeSigDen);
  }
  if (typeof metro.beatPattern === "string" && metro.beatPattern) {
    editingBeatPattern = metro.beatPattern;
  }
  if (clickInput && typeof metro.enabled === "boolean") {
    clickInput.checked = metro.enabled;
  }
  if (advancedOpen) {
    updateTrimReadout();
  }
  if (previewActive) {
    sendPreviewRegionNow(true);
  }
}

function updateTrimReadout(): void {
  const startEl = document.getElementById("riff-edit-trim-start");
  const endEl = document.getElementById("riff-edit-trim-end");
  const summaryEl = document.getElementById("riff-edit-trim-summary");
  const resetBtn = document.getElementById("riff-edit-trim-reset") as HTMLButtonElement | null;

  const range = getTrimRange();
  const startSec = fullDurationSec * range.start;
  const endSec = fullDurationSec * range.end;
  const spanSec = Math.max(0, endSec - startSec);
  const bars = computeTrimBars();

  if (startEl) startEl.textContent = `${startSec.toFixed(2)}s`;
  if (endEl) endEl.textContent = `${endSec.toFixed(2)}s`;
  if (summaryEl) {
    summaryEl.textContent = `${spanSec.toFixed(2)}s · ${tr("looper.bars", { count: bars })}`;
  }
  if (resetBtn) {
    resetBtn.disabled = range.start <= 1e-6 && range.end >= 1 - 1e-6;
  }
}

function renderEditWaveform(): void {
  const canvas = document.getElementById("riff-edit-waveform") as HTMLCanvasElement | null;
  if (!canvas || !advancedOpen) {
    return;
  }

  const hasAudio = waveformPeaks.length > 0 && fullDurationSec > 0;
  const range = getTrimRange();
  drawWaveform(canvas, {
    lanes: hasAudio ? [waveformPeaks] : [],
    empty: { text: audioLoading ? tr("riffs.loadingWaveform") : tr("riffs.waveformUnavailable") },
    range: hasAudio
      ? {
          startRatio: range.start,
          endRatio: range.end,
          selectedHandle,
          tone: "active",
          emphasis: "shade",
        }
      : null,
    playhead: hasAudio && previewActive
      ? {
          ratio: range.start + previewProgress * (range.end - range.start),
          tone: "range",
        }
      : null,
  });
}

function renderPreviewButton(): void {
  const btn = document.getElementById("riff-edit-preview-btn") as HTMLButtonElement | null;
  if (!btn) {
    return;
  }
  const hasTake = Boolean(editingTakeId);
  btn.disabled = !hasTake;
  btn.innerHTML = previewActive ? getStopSvg() : getPlaySvg();
  btn.classList.toggle("is-playing", previewActive);
  btn.title = previewActive ? tr("common.stopPreview") : tr("riffs.previewTrimmedRange");
  btn.setAttribute("aria-label", previewActive ? tr("common.stopPreview") : tr("riffs.previewTrimmedRange"));
}

function renderExportControls(): void {
  const diBtn = document.getElementById("riff-edit-export-di") as HTMLButtonElement | null;
  const renderedBtn = document.getElementById("riff-edit-export-rendered") as HTMLButtonElement | null;
  const hint = document.getElementById("riff-edit-export-preset-hint");
  const hasTake = Boolean(editingTakeId);

  if (diBtn) diBtn.disabled = !hasTake || exportBusy;
  if (renderedBtn) renderedBtn.disabled = !hasTake || exportBusy;
  if (hint) {
    const presetName = getActivePresetForRender()?.name?.trim() || tr("riffs.currentSignalChain");
    hint.textContent = tr("riffs.renderedUsesActivePreset", { presetName });
  }
}

function exportTake(mode: "di" | "rendered"): void {
  if (!editingTakeId || exportBusy) return;
  exportBusy = true;
  renderExportControls();
  const range = getTrimRange();
  const renderSampleRate = mode === "rendered" ? getSelectedRenderSampleRate() : 0;
  exportRiffTake({
    takeId: editingTakeId,
    mode,
    startRatio: range.start,
    endRatio: range.end,
    ...(renderSampleRate > 0 ? { renderSampleRate } : {}),
  });
  appendLog(`riff ${mode} export requested → ${editingTakeId}`);
}

/** The metronome on the riff's own time, with `more` of its settings. */
function sendRiffTime(more: { enabled?: boolean } = {}): void {
  const { tempoBpm, timeSigNum, timeSigDen } = readTimingInputs();
  setMetronome({ ...more, bpm: tempoBpm, timeSigNum, timeSigDen, ...(editingBeatPattern ? { beatPattern: editingBeatPattern } : {}) });
}

function stopEditPreviewAnimation(resetProgress = true): void {
  previewActive = false;
  if (previewAnimFrame !== null) {
    cancelAnimationFrame(previewAnimFrame);
    previewAnimFrame = null;
  }
  if (resetProgress) {
    previewProgress = 0;
  }
  renderPreviewButton();
}

function startEditPreviewAnimation(): void {
  const windowSec = getTrimWindowSec();
  if (windowSec <= 0) {
    stopEditPreviewAnimation();
    renderEditWaveform();
    return;
  }

  stopEditPreviewAnimation(false);
  previewActive = true;
  previewStartMs = performance.now();
  previewStartRatio = getTrimRange().start;
  previewProgress = 0;
  renderPreviewButton();

  const step = (now: number) => {
    if (!previewActive) {
      return;
    }
    const windowMs = getTrimWindowSec() * 1000;
    const elapsed = now - previewStartMs;
    if (isRepeatEnabled()) {
      previewProgress = windowMs > 0 ? (elapsed % windowMs) / windowMs : 0;
      renderEditWaveform();
      previewAnimFrame = requestAnimationFrame(step);
      return;
    }

    previewProgress = Math.max(0, Math.min(1, windowMs > 0 ? elapsed / windowMs : 1));
    renderEditWaveform();
    if (previewProgress >= 1) {
      stopEditPreviewAnimation();
      renderEditWaveform();
      return;
    }
    previewAnimFrame = requestAnimationFrame(step);
  };

  previewAnimFrame = requestAnimationFrame(step);
}

function applyEditTrimRange(range: RatioRange): void {
  trimStartRatio = range.startRatio;
  trimEndRatio = range.endRatio;
  trimDirty = true;
  updateTrimReadout();
  if (previewActive) {
    scheduleRegionSend();
  }
}

function setAdvancedExpanded(expanded: boolean): void {
  advancedOpen = expanded;
  const toggleBtn = document.getElementById("riff-edit-advanced-toggle") as HTMLButtonElement | null;
  const panel = document.getElementById("riff-edit-advanced-panel") as HTMLElement | null;
  if (toggleBtn) {
    toggleBtn.setAttribute("aria-expanded", expanded ? "true" : "false");
  }
  if (panel) {
    panel.hidden = !expanded;
  }

  if (expanded) {
    renderExportControls();
    updateTrimReadout();
    renderPreviewButton();
    if (editingTakeId && audioLoadedForTakeId !== editingTakeId && !audioLoading) {
      audioLoading = true;
      loadRiffTakeForEdit(editingTakeId);
      appendLog(`riff edit waveform load requested → ${editingTakeId}`);
    }
    renderEditWaveform();
  }
}

function resetEditorState(mode: ModalMode): void {
  modalMode = mode;
  editingRiffId = "";
  editingTakeId = "";
  editingBeatPattern = "";
  editingSavedPresetId = "";
  editingSavedPresetName = "";
  audioLoadedForTakeId = "";
  audioLoading = false;
  waveformPeaks = [];
  fullDurationSec = 0;
  trimStartRatio = 0;
  trimEndRatio = 1;
  trimDirty = false;
  exportBusy = false;
  metronomeSyncActive = false;
}

export function openRiffEditorModal(riff: RiffEntry, takeId?: string): void {
  bindRiffEditorModal();
  ensurePillInputs();
  const dom = getRiffEditorDom();
  if (!dom.modal) return;

  const take = (takeId ? riff.takes.find((entry) => entry.id === takeId) : undefined)
    ?? (riff.preferredTakeId ? riff.takes.find((entry) => entry.id === riff.preferredTakeId) : undefined)
    ?? riff.takes[0]
    ?? null;

  resetEditorState("edit");
  editingRiffId = riff.id;
  editingTakeId = take?.id ?? "";
  editingBeatPattern = take?.beatPattern ?? "";
  editingSavedPresetId = take?.presetId ?? "";
  editingSavedPresetName = take?.presetName ?? "";
  fullDurationSec = getEffectiveTakeDurationSec(take);
  trimStartRatio = typeof take?.trimStartRatio === "number" ? take.trimStartRatio : 0;
  trimEndRatio = typeof take?.trimEndRatio === "number" ? take.trimEndRatio : 1;
  stopEditPreviewAnimation();

  const allRiffs = uiState.riffLibrary?.riffs ?? [];
  if (dom.modalTitle) dom.modalTitle.textContent = tr("common.editRiff");
  if (dom.titleInput) dom.titleInput.value = riff.title ?? "";
  categoriesPill?.setSuggestions(collectRiffSuggestions(allRiffs, "categories"));
  categoriesPill?.setTags(Array.isArray(riff.categories) ? riff.categories : []);
  tagsPill?.setSuggestions(collectRiffSuggestions(allRiffs, "tags"));
  tagsPill?.setTags(Array.isArray(riff.tags) ? riff.tags : []);
  if (dom.notesInput) dom.notesInput.value = riff.notes ?? "";
  if (dom.favoriteInput) dom.favoriteInput.checked = Boolean(riff.favorite);

  if (dom.usedRow) dom.usedRow.hidden = false;
  if (dom.usedInput) dom.usedInput.checked = Boolean(riff.used);
  if (dom.usedSongInput) dom.usedSongInput.value = riff.usedSongTitle ?? "";
  syncUsedSongInput();

  if (dom.presetRow) dom.presetRow.hidden = !take;
  populateRiffPresetSelect(dom.presetSelect, uiState.presets ?? [], uiState.activePresetId, editingSavedPresetId, editingSavedPresetName);
  syncPresetUseActiveButton(uiState.activePresetId);

  if (dom.timingRow) dom.timingRow.hidden = !take;
  if (take) {
    populateTimingFields(take.tempoBpm, take.timeSigNum, take.timeSigDen, take.metronomeClickEnabled ?? true);
  }
  if (dom.advancedSection) dom.advancedSection.hidden = !take;
  setAdvancedExpanded(Boolean(take));

  showEditor();
}

export function openImportedRiffSaveModal(defaultTitle?: string, onDiscarded?: () => void): void {
  bindRiffEditorModal();
  ensurePillInputs();
  const dom = getRiffEditorDom();
  if (!dom.modal) return;

  const riffs = uiState.riffLibrary?.riffs ?? [];
  const mostRecent = riffs.length > 0 ? riffs[riffs.length - 1] : null;
  const capture = uiState.riffCapture;

  resetEditorState("saveImport");
  onImportDiscarded = onDiscarded ?? null;
  stopEditPreviewAnimation();

  if (dom.modalTitle) dom.modalTitle.textContent = tr("riffs.importRiffTitle");
  if (dom.titleInput) dom.titleInput.value = buildDefaultRiffTitle(riffs, defaultTitle);
  categoriesPill?.setSuggestions(collectRiffSuggestions(riffs, "categories"));
  categoriesPill?.setTags(mostRecent?.categories ?? []);
  tagsPill?.setSuggestions(collectRiffSuggestions(riffs, "tags"));
  tagsPill?.setTags(mostRecent?.tags ?? []);
  if (dom.notesInput) dom.notesInput.value = "";
  if (dom.favoriteInput) dom.favoriteInput.checked = false;
  if (dom.usedRow) dom.usedRow.hidden = true;
  if (dom.presetRow) dom.presetRow.hidden = false;
  populateRiffPresetSelect(dom.presetSelect, uiState.presets ?? [], uiState.activePresetId, uiState.activePresetId ?? "", getActivePresetForRender()?.name ?? "");
  syncPresetUseActiveButton(uiState.activePresetId);
  if (dom.timingRow) dom.timingRow.hidden = false;
  populateTimingFields(capture?.tempoBpm ?? 120, capture?.timeSigNum ?? 4, capture?.timeSigDen ?? 4, capture?.metronomeClickEnabled ?? true);
  if (dom.advancedSection) dom.advancedSection.hidden = true;
  setAdvancedExpanded(false);

  showEditor();
}

function formAsText(): string {
  const dom = getRiffEditorDom();
  return JSON.stringify([
    dom.titleInput?.value, dom.notesInput?.value, dom.favoriteInput?.checked, dom.usedInput?.checked, dom.usedSongInput?.value,
    dom.presetSelect?.value, categoriesPill?.getTags(), tagsPill?.getTags(), readTimingInputs(), editingBeatPattern,
  ]);
}

function syncConfirmButton(): void {
  const dom = getRiffEditorDom();
  if (dom.confirmBtn) dom.confirmBtn.disabled = !dom.titleInput?.value.trim();
}

function showEditor(): void {
  const dom = getRiffEditorDom();
  if (dom.modal) dom.modal.style.display = "flex";
  openedAs = formAsText();
  syncConfirmButton();
  dom.titleInput?.focus();
  dom.titleInput?.select();
}

/** Cancel, × and Escape: asks when something was changed. */
async function cancelRiffEditor(): Promise<void> {
  const dom = getRiffEditorDom();
  if (trimDirty || formAsText() !== openedAs) {
    const answer = await askToSave(tr("presets.saveTheChangesTo", { name: dom.titleInput?.value.trim() || tr("common.riff") }));
    if (answer === "save") {
      dom.titleInput?.focus();
      dom.confirmBtn?.click();
    }
    if (answer !== "discard") return;
  }
  if (modalMode === "saveImport") onImportDiscarded?.();
  closeRiffEditorModal();
}

export function closeRiffEditorModal(): void {
  const modal = byId<HTMLDivElement>("riff-save-modal");
  if (previewActive) {
    stopEditPreviewAnimation();
    stopPreviewPlayback();
  }
  if (regionSendTimer !== null) {
    clearTimeout(regionSendTimer);
    regionSendTimer = null;
  }
  resetEditorState("closed");
  setAdvancedExpanded(false);
  if (modal) modal.style.display = "none";
}

export function handleRiffEditAudioLoaded(payload: {
  takeId?: string;
  originalTakeId?: string;
  capturedSamples?: number;
  sampleRate?: number;
  waveformPeaks?: number[];
  trimStartRatio?: number;
  trimEndRatio?: number;
  fullDurationSec?: number;
}): void {
  const loadedTakeId = payload.originalTakeId || payload.takeId || "";
  if (modalMode !== "edit" || !editingTakeId || (loadedTakeId && loadedTakeId !== editingTakeId)) {
    return;
  }

  audioLoading = false;
  audioLoadedForTakeId = editingTakeId;
  waveformPeaks = Array.isArray(payload.waveformPeaks)
    ? payload.waveformPeaks.filter((value): value is number => typeof value === "number")
    : [];

  const durationFromSamples =
    typeof payload.capturedSamples === "number" && typeof payload.sampleRate === "number" && payload.sampleRate > 0
      ? payload.capturedSamples / payload.sampleRate
      : 0;
  if (typeof payload.fullDurationSec === "number" && payload.fullDurationSec > 0) {
    fullDurationSec = payload.fullDurationSec;
  } else if (durationFromSamples > 0) {
    fullDurationSec = durationFromSamples;
  }

  if (!trimDirty) {
    if (typeof payload.trimStartRatio === "number") {
      trimStartRatio = payload.trimStartRatio;
    }
    if (typeof payload.trimEndRatio === "number") {
      trimEndRatio = payload.trimEndRatio;
    }
  }

  updateTrimReadout();
  renderEditWaveform();
  renderPreviewButton();
  renderExportControls();
}

export function handleRiffEditPreviewPhase(phase: "start" | "stop", previewId: string): boolean {
  if (modalMode !== "edit" || !editingTakeId || previewId !== editingTakeId) {
    if (phase === "stop" && previewActive && !previewId) {
      stopEditPreviewAnimation();
      renderEditWaveform();
    }
    return false;
  }

  if (phase === "start") {
    if (advancedOpen) {
      startEditPreviewAnimation();
      return true;
    }
    return false;
  }

  stopEditPreviewAnimation();
  renderEditWaveform();
  return advancedOpen;
}

export function handleRiffExportFinished(): void {
  exportBusy = false;
  renderExportControls();
}

export function bindRiffEditorModal(): void {
  const modal = document.getElementById("riff-save-modal") as HTMLDivElement | null;
  if (!modal || modal.dataset.editorBound === "true") {
    return;
  }
  modal.dataset.editorBound = "true";
  ensurePillInputs();
  populateRenderSampleRates();

  const closeBtn = document.getElementById("riff-save-modal-close") as HTMLButtonElement | null;
  const cancelBtn = document.getElementById("riff-save-modal-cancel") as HTMLButtonElement | null;
  const confirmBtn = document.getElementById("riff-save-modal-confirm") as HTMLButtonElement | null;
  const usedInput = document.getElementById("riff-save-used") as HTMLInputElement | null;
  const tempoInput = document.getElementById("riff-save-tempo") as HTMLInputElement | null;
  const numInput = document.getElementById("riff-save-timesig-num") as HTMLInputElement | null;
  const denInput = document.getElementById("riff-save-timesig-den") as HTMLInputElement | null;
  const clickInput = document.getElementById("riff-save-click") as HTMLInputElement | null;
  const metronomeBtn = document.getElementById("riff-edit-metronome-btn") as HTMLButtonElement | null;
  const advancedToggle = document.getElementById("riff-edit-advanced-toggle") as HTMLButtonElement | null;
  const previewBtn = document.getElementById("riff-edit-preview-btn") as HTMLButtonElement | null;
  const repeatInput = document.getElementById("riff-edit-repeat") as HTMLInputElement | null;
  const resetBtn = document.getElementById("riff-edit-trim-reset") as HTMLButtonElement | null;
  const waveform = document.getElementById("riff-edit-waveform") as HTMLCanvasElement | null;

  closeBtn?.addEventListener("click", () => void cancelRiffEditor());
  cancelBtn?.addEventListener("click", () => void cancelRiffEditor());
  byId<HTMLInputElement>("riff-save-title")?.addEventListener("input", syncConfirmButton);
  // Backdrop click only dismisses when Advanced is collapsed so dragging trim markers past the
  // dialog edge never accidentally closes the editor.
  modal.addEventListener("mousedown", (event) => {
    if (event.target === modal && !advancedOpen) {
      void cancelRiffEditor();
    }
  });

  usedInput?.addEventListener("change", syncUsedSongInput);
  const presetSelect = byId<HTMLSelectElement>("riff-save-preset");
  const presetUseActiveBtn = byId<HTMLButtonElement>("riff-save-preset-use-active");
  presetSelect?.addEventListener("change", () => syncPresetUseActiveButton(uiState.activePresetId));
  presetUseActiveBtn?.addEventListener("click", () => {
    if (!uiState.activePresetId || !presetSelect) return;
    populateRiffPresetSelect(presetSelect, uiState.presets ?? [], uiState.activePresetId, uiState.activePresetId, getActivePresetForRender()?.name ?? "");
    syncPresetUseActiveButton(uiState.activePresetId);
  });

  const onTimingInputChange = () => {
    if (advancedOpen) {
      updateTrimReadout();
    }
    const { tempoBpm, timeSigNum, timeSigDen, clickEnabled } = readTimingInputs();
    if (previewActive) {
      sendPreviewRegionNow(true);
    } else if (clickEnabled) {
      setMetronome({ bpm: tempoBpm, timeSigNum, timeSigDen });
    }
  };
  for (const input of [tempoInput, numInput, denInput]) {
    input?.addEventListener("input", onTimingInputChange);
  }

  clickInput?.addEventListener("change", () => {
    sendRiffTime({ enabled: readTimingInputs().clickEnabled });
    if (previewActive) {
      sendPreviewRegionNow(true);
    }
  });

  metronomeBtn?.addEventListener("click", () => {
    sendRiffTime();
    metronomeSyncActive = true;
    openMetronomeModal(() => {
      syncTimingFromMetronome();
      metronomeSyncActive = false;
    });
  });

  window.addEventListener("metronomeStateChanged", () => {
    if (metronomeSyncActive && modalMode !== "closed") {
      syncTimingFromMetronome();
    }
  });

  advancedToggle?.addEventListener("click", () => setAdvancedExpanded(!advancedOpen));

  previewBtn?.addEventListener("click", () => {
    if (!editingTakeId) {
      return;
    }
    if (previewActive) {
      stopEditPreviewAnimation();
      renderEditWaveform();
      stopPreviewPlayback();
      return;
    }
    const range = getTrimRange();
    const { tempoBpm, timeSigNum, timeSigDen, clickEnabled } = readTimingInputs();
    const useRiffPreset = isUseRiffPresetOnPlaybackEnabled();
    const chosenPresetId = (byId<HTMLSelectElement>("riff-save-preset")?.value ?? "").trim();
    previewRiffTake(editingTakeId, clickEnabled, {
      startRatio: range.start,
      endRatio: range.end,
      repeat: isRepeatEnabled(),
      tempoBpm,
      timeSigNum,
      timeSigDen,
      metronomeClickEnabled: clickEnabled,
      ...(editingBeatPattern ? { beatPattern: editingBeatPattern } : {}),
      useRiffPreset,
      ...(useRiffPreset && chosenPresetId ? { presetId: chosenPresetId } : {}),
    });
    appendLog(`riff edit preview → ${editingTakeId}`);
  });

  repeatInput?.addEventListener("change", () => {
    if (previewActive) {
      sendPreviewRegionNow();
    }
  });

  resetBtn?.addEventListener("click", () => {
    applyEditTrimRange({ startRatio: 0, endRatio: 1 });
    renderEditWaveform();
  });

  byId<HTMLButtonElement>("riff-edit-export-di")?.addEventListener("click", () => exportTake("di"));
  byId<HTMLButtonElement>("riff-edit-export-rendered")?.addEventListener("click", () => exportTake("rendered"));

  if (waveform) {
    window.addEventListener("themeChanged", () => renderEditWaveform());
    bindRangeSelect({
      canvas: waveform,
      isEnabled: () => modalMode === "edit" && advancedOpen && waveformPeaks.length > 0 && fullDurationSec > 0,
      getRange: () => ({ startRatio: trimStartRatio, endRatio: trimEndRatio }),
      getMinSpanRatio: () => MIN_TRIM_SPAN_RATIO,
      getDurationSec: () => fullDurationSec,
      nudgeStepSec: TRIM_NUDGE_STEP_SEC,
      onResize: applyEditTrimRange,
      onCreate: applyEditTrimRange,
      onSelectedHandleChange: (handle) => {
        selectedHandle = handle;
      },
      render: renderEditWaveform,
    });
  }

  confirmBtn?.addEventListener("click", () => {
    const { titleInput, notesInput, favoriteInput, usedSongInput } = getRiffEditorDom();
    const title = titleInput?.value.trim() ?? "";
    if (!title) return;

    const categories = categoriesPill?.getTags() ?? [];
    const tags = tagsPill?.getTags() ?? [];
    const { tempoBpm, timeSigNum, timeSigDen, clickEnabled } = readTimingInputs();
    const presetChoice = resolveRiffPresetChoice(
      byId<HTMLSelectElement>("riff-save-preset"),
      uiState.presets ?? [],
      editingSavedPresetId,
      editingSavedPresetName,
    );

    if (modalMode === "edit" && editingRiffId) {
      const range = getTrimRange();
      updateRiff({
        riffId: editingRiffId,
        takeId: editingTakeId || undefined,
        title,
        categories,
        tags,
        notes: notesInput?.value ?? "",
        favorite: Boolean(favoriteInput?.checked),
        used: Boolean(usedInput?.checked),
        usedSongTitle: usedInput?.checked ? (usedSongInput?.value.trim() ?? "") : "",
        ...(editingTakeId
          ? {
              tempoBpm,
              timeSigNum,
              timeSigDen,
              metronomeClickEnabled: clickEnabled,
              ...(editingBeatPattern ? { beatPattern: editingBeatPattern } : {}),
              presetId: presetChoice.presetId,
              ...(presetChoice.presetName ? { presetName: presetChoice.presetName } : {}),
              ...(trimDirty ? { trimStartRatio: range.start, trimEndRatio: range.end } : {}),
            }
          : {}),
      });
      closeRiffEditorModal();
      appendLog(`riff update requested → ${title}`);
      return;
    }

    if (!uiState.riffCapture?.hasAudio) {
      showNotification(tr("riffs.noCapturedTakeAvailableYet"));
      return;
    }

    const capture = uiState.riffCapture;
    const durationSec = capture.sampleRate > 0 ? capture.capturedSamples / capture.sampleRate : 0;
    const barSec = (60 / tempoBpm) * (4 / timeSigDen) * timeSigNum;
    const bars = durationSec > 0 && barSec > 0 ? Math.max(1, Math.round(durationSec / barSec)) : capture.bars;

    saveRiffTake({
      title,
      categories,
      tags,
      notes: notesInput?.value ?? "",
      favorite: Boolean(favoriteInput?.checked),
      tempoBpm,
      timeSigNum,
      timeSigDen,
      bars,
      metronomeClickEnabled: clickEnabled,
      patternType: "click",
      presetId: presetChoice.presetId,
      ...(presetChoice.presetName ? { presetName: presetChoice.presetName } : {}),
    });
    closeRiffEditorModal();
    appendLog(`riff save requested → ${title}`);
  });
}
