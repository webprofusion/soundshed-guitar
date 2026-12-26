/**
 * The fields of the New Riff dialog: the tempo and click a take is recorded with (its time signature
 * and beat are the metronome's), and what a recorded take is saved as.
 */

import { setMetronome } from "./bridge.js";
import { tr } from "./i18n.js";
import { openMetronomeModal } from "./metronome.js";
import { createTagPillInput, type TagPillController } from "./resourceBrowser/tagPillInput.js";
import { buildDefaultRiffTitle, byId, collectRiffSuggestions, populateRiffPresetSelect, resolveRiffPresetChoice } from "./riffEditorSupport.js";
import { uiState } from "./state.js";

let categoriesPill: TagPillController | null = null;
let tagsPill: TagPillController | null = null;

export function isCaptureClickEnabled(): boolean {
  return byId<HTMLInputElement>("riff-capture-enable-click")?.checked ?? uiState.riffCapture?.metronomeClickEnabled ?? true;
}

/** The tempo typed, with the metronome's time signature and beat. */
export function readCaptureTiming(): { tempoBpm: number; timeSigNum: number; timeSigDen: number; beatPattern?: string } {
  const typed = Number(byId<HTMLInputElement>("riff-capture-tempo")?.value ?? 120);
  const metronome = uiState.metronome;
  return {
    tempoBpm: Math.max(30, Math.min(300, Number.isFinite(typed) && typed > 0 ? typed : 120)),
    timeSigNum: metronome?.timeSigNum || 4,
    timeSigDen: metronome?.timeSigDen || 4,
    ...(metronome?.beatPattern ? { beatPattern: metronome.beatPattern } : {}),
  };
}

export function readCaptureCountIn(): number {
  return Math.max(0, Number(byId<HTMLInputElement>("riff-capture-countin")?.value ?? 1));
}

export function takeMetronomeTempo(): boolean {
  const bpm = uiState.metronome?.bpm;
  const input = byId<HTMLInputElement>("riff-capture-tempo");
  if (!bpm || bpm <= 0) return false;
  if (input) input.value = String(Math.round(bpm));
  return true;
}

/** Save needs a take and a title. */
export function syncCaptureSaveButton(): void {
  const save = byId<HTMLButtonElement>("riff-capture-modal-save-take");
  if (save) save.disabled = !uiState.riffCapture?.hasAudio || !byId<HTMLInputElement>("riff-capture-save-title")?.value.trim();
}

export function resetCaptureSaveFields(): void {
  for (const id of ["riff-capture-save-title", "riff-capture-save-notes"]) {
    const input = byId<HTMLInputElement>(id);
    if (input) input.value = "";
  }
  categoriesPill?.setTags([]);
  tagsPill?.setTags([]);
  const favorite = byId<HTMLInputElement>("riff-capture-save-favorite");
  if (favorite) favorite.checked = false;
}

/** Shows what the take is saved as once there is one, named and with the preset playing. */
export function renderCaptureSaveFields(hasAudio: boolean): void {
  const section = byId<HTMLElement>("riff-capture-save-section");
  if (section) {
    const wasShown = section.style.display === "block";
    section.style.display = hasAudio ? "block" : "none";
    const title = byId<HTMLInputElement>("riff-capture-save-title");
    if (!hasAudio) {
      resetCaptureSaveFields();
    } else if (title && !wasShown) {
      const riffs = uiState.riffLibrary?.riffs ?? [];
      title.value = buildDefaultRiffTitle(riffs);
      title.select();
      categoriesPill?.setSuggestions(collectRiffSuggestions(riffs, "categories"));
      tagsPill?.setSuggestions(collectRiffSuggestions(riffs, "tags"));
      populateRiffPresetSelect(byId<HTMLSelectElement>("riff-capture-save-preset"), uiState.presets ?? [], uiState.activePresetId, uiState.activePresetId ?? "");
    }
  }
  syncCaptureSaveButton();
}

export function readCaptureSaveFields() {
  const preset = resolveRiffPresetChoice(byId<HTMLSelectElement>("riff-capture-save-preset"), uiState.presets ?? []);
  return {
    title: byId<HTMLInputElement>("riff-capture-save-title")?.value.trim() ?? "",
    categories: categoriesPill?.getTags() ?? [],
    tags: tagsPill?.getTags() ?? [],
    notes: byId<HTMLInputElement>("riff-capture-save-notes")?.value ?? "",
    favorite: Boolean(byId<HTMLInputElement>("riff-capture-save-favorite")?.checked),
    presetId: preset.presetId,
    ...(preset.presetName ? { presetName: preset.presetName } : {}),
  };
}

export function bindCaptureForm(): void {
  const metronomeButton = byId<HTMLButtonElement>("riff-capture-metronome-btn");
  const title = byId<HTMLInputElement>("riff-capture-save-title");
  if (title && title.dataset.bound !== "true") {
    title.dataset.bound = "true";
    title.addEventListener("input", syncCaptureSaveButton);
    const categories = byId<HTMLElement>("riff-capture-save-categories");
    const tags = byId<HTMLElement>("riff-capture-save-tags");
    if (categories) categoriesPill = createTagPillInput({ container: categories, placeholder: tr("riffs.addCategory") });
    if (tags) tagsPill = createTagPillInput({ container: tags, placeholder: tr("common.addTag") });
  }
  if (metronomeButton && metronomeButton.dataset.bound !== "true") {
    metronomeButton.dataset.bound = "true";
    metronomeButton.addEventListener("click", () => {
      setMetronome({ bpm: readCaptureTiming().tempoBpm });
      openMetronomeModal(() => void takeMetronomeTempo());
    });
  }
}
