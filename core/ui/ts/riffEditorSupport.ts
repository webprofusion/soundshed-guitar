/**
 * Pure/DOM helpers shared by the Riff Editor modal (`riffEditorModal.ts`).
 */

import { getAppSetting, updateAppSetting } from "./appSettingsStore.js";
import { SHARED_RENDER_SAMPLE_RATES } from "./generated/uiShared.js";
import type { Preset, RiffEntry, RiffTake } from "./types.js";
import { AppSetting } from "./generated/appConfig.js";
import { tr, trText } from "./i18n.js";

export const RIFF_USE_PRESET_SETTING_KEY = AppSetting.riffLibraryUsePresetOnPlayback;
export const MIN_TRIM_SPAN_RATIO = 0.001;
export const TRIM_NUDGE_STEP_SEC = { fine: 0.01, coarse: 0.1 };
export const REGION_SEND_DEBOUNCE_MS = 80;

const DEFAULT_RIFF_CATEGORIES = ["Rhythm", "Lead", "Clean", "Metal", "Rock", "Blues", "Acoustic"];
const DEFAULT_RIFF_TAGS = ["intro", "verse", "chorus", "bridge", "solo", "breakdown", "drop d", "drop c", "palm-muted", "arpeggio"];

export function byId<T extends HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

export function getRiffEditorDom() {
  return {
    modal: byId<HTMLDivElement>("riff-save-modal"),
    modalTitle: byId<HTMLHeadingElement>("riff-save-modal-title"),
    confirmBtn: byId<HTMLButtonElement>("riff-save-modal-confirm"),
    titleInput: byId<HTMLInputElement>("riff-save-title"),
    notesInput: byId<HTMLInputElement>("riff-save-notes"),
    favoriteInput: byId<HTMLInputElement>("riff-save-favorite"),
    usedRow: byId<HTMLElement>("riff-edit-used-row"),
    usedInput: byId<HTMLInputElement>("riff-save-used"),
    usedSongInput: byId<HTMLInputElement>("riff-save-used-song"),
    presetRow: byId<HTMLElement>("riff-edit-preset-row"),
    presetSelect: byId<HTMLSelectElement>("riff-save-preset"),
    presetUseActiveBtn: byId<HTMLButtonElement>("riff-save-preset-use-active"),
    timingRow: byId<HTMLElement>("riff-edit-timing-row"),
    tempoInput: byId<HTMLInputElement>("riff-save-tempo"),
    numInput: byId<HTMLInputElement>("riff-save-timesig-num"),
    denInput: byId<HTMLInputElement>("riff-save-timesig-den"),
    clickInput: byId<HTMLInputElement>("riff-save-click"),
    advancedSection: byId<HTMLElement>("riff-edit-advanced-section"),
  };
}

export function buildDefaultRiffTitle(riffs: readonly RiffEntry[], defaultTitle?: string): string {
  const normalizedTitle = defaultTitle?.trim();
  return normalizedTitle || `riff-${riffs.length + 1}`;
}

export function collectRiffSuggestions(riffs: readonly RiffEntry[], field: "categories" | "tags"): string[] {
  const defaults = field === "categories" ? DEFAULT_RIFF_CATEGORIES : DEFAULT_RIFF_TAGS;
  const seen = new Set<string>();
  const out: string[] = [];
  const add = (value: string) => {
    const trimmed = value.trim();
    const key = trimmed.toLowerCase();
    if (trimmed && !seen.has(key)) {
      seen.add(key);
      out.push(trimmed);
    }
  };
  for (const riff of riffs) {
    for (const item of riff[field] ?? []) add(item);
  }
  for (const item of defaults) add(item);
  return out;
}

export function getEffectiveTakeDurationSec(take?: RiffTake | null): number {
  if (!take) return 0;
  if (typeof take.fullDurationSec === "number" && take.fullDurationSec > 0) {
    return take.fullDurationSec;
  }
  const start = typeof take.trimStartRatio === "number" ? take.trimStartRatio : 0;
  const end = typeof take.trimEndRatio === "number" ? take.trimEndRatio : 1;
  const span = Math.max(MIN_TRIM_SPAN_RATIO, end - start);
  return take.durationSec > 0 ? take.durationSec / span : 0;
}

export function readTimingInputs(): { tempoBpm: number; timeSigNum: number; timeSigDen: number; clickEnabled: boolean } {
  const tempoInput = byId<HTMLInputElement>("riff-save-tempo");
  const numInput = byId<HTMLInputElement>("riff-save-timesig-num");
  const denInput = byId<HTMLInputElement>("riff-save-timesig-den");
  const clickInput = byId<HTMLInputElement>("riff-save-click");
  const rawTempo = Number(tempoInput?.value ?? 120);
  const rawNum = Number(numInput?.value ?? 4);
  const rawDen = Number(denInput?.value ?? 4);
  return {
    tempoBpm: Math.max(30, Math.min(300, Number.isFinite(rawTempo) ? rawTempo : 120)),
    timeSigNum: Math.max(1, Math.min(16, Number.isFinite(rawNum) ? Math.round(rawNum) : 4)),
    timeSigDen: Math.max(1, Math.min(16, Number.isFinite(rawDen) ? Math.round(rawDen) : 4)),
    clickEnabled: clickInput ? clickInput.checked : true,
  };
}

export function computeBarsForDuration(durationSec: number, tempoBpm: number, timeSigNum: number, timeSigDen: number): number {
  if (durationSec <= 0) return 1;
  const barSec = (60 / tempoBpm) * (4 / timeSigDen) * timeSigNum;
  return barSec > 0 ? Math.max(1, Math.round(durationSec / barSec)) : 1;
}

export function populateRenderSampleRates(): void {
  byId<HTMLSelectElement>("riff-edit-export-rate")?.replaceChildren(
    ...SHARED_RENDER_SAMPLE_RATES.map(({ value, label }) => new Option(trText(label), String(value))),
  );
}

export function getSelectedRenderSampleRate(): number {
  const select = byId<HTMLSelectElement>("riff-edit-export-rate");
  const parsed = Number(select?.value ?? 0);
  return Number.isFinite(parsed) && parsed > 0 ? Math.round(parsed) : 0;
}

export function isUseRiffPresetOnPlaybackEnabled(): boolean {
  return getAppSetting(RIFF_USE_PRESET_SETTING_KEY) === true;
}

export function setUseRiffPresetOnPlayback(enabled: boolean): void {
  updateAppSetting(RIFF_USE_PRESET_SETTING_KEY, Boolean(enabled));
}

export function populateRiffPresetSelect(
  select: HTMLSelectElement | null,
  presets: readonly Preset[],
  activePresetId: string | null | undefined,
  selectedPresetId?: string | null,
  fallbackPresetName?: string | null,
): void {
  if (!select) return;
  const targetId = (selectedPresetId ?? "").trim();
  const sorted = [...presets]
    .filter((p) => Boolean(p.id))
    .sort((a, b) => (a.name || a.id).localeCompare(b.name || b.id, undefined, { sensitivity: "base" }));

  select.innerHTML = "";
  const noneOpt = document.createElement("option");
  noneOpt.value = "";
  noneOpt.textContent = tr("riffs.noneUseActivePreset");
  select.appendChild(noneOpt);

  const knownIds = new Set<string>();
  for (const preset of sorted) {
    if (knownIds.has(preset.id)) continue;
    knownIds.add(preset.id);
    const opt = document.createElement("option");
    opt.value = preset.id;
    const label = preset.name?.trim() || preset.id;
    opt.textContent = preset.id === activePresetId ? tr("riffs.active", { label }) : label;
    select.appendChild(opt);
  }

  if (targetId && !knownIds.has(targetId)) {
    const missingOpt = document.createElement("option");
    missingOpt.value = targetId;
    missingOpt.textContent = fallbackPresetName?.trim()
      ? tr("riffs.saved", { fallbackPresetName: fallbackPresetName.trim() })
      : tr("riffs.saved", { fallbackPresetName: targetId });
    select.appendChild(missingOpt);
  }

  select.value = targetId;
}

export function resolveRiffPresetChoice(
  select: HTMLSelectElement | null,
  presets: readonly Preset[],
  fallbackPresetId?: string,
  fallbackPresetName?: string,
): { presetId: string; presetName?: string } {
  const presetId = (select?.value ?? "").trim();
  if (!presetId) {
    return { presetId: "" };
  }
  const found = presets.find((p) => p.id === presetId);
  if (found?.name?.trim()) {
    return { presetId, presetName: found.name.trim() };
  }
  if (presetId === fallbackPresetId && fallbackPresetName?.trim()) {
    return { presetId, presetName: fallbackPresetName.trim() };
  }
  return { presetId };
}

export function populateTimingFields(tempoBpm: number, timeSigNum: number, timeSigDen: number, click: boolean): void {
  const dom = getRiffEditorDom();
  if (dom.tempoInput) dom.tempoInput.value = String(Math.round((tempoBpm || 120) * 10) / 10);
  if (dom.numInput) dom.numInput.value = String(timeSigNum || 4);
  if (dom.denInput) dom.denInput.value = String(timeSigDen || 4);
  if (dom.clickInput) dom.clickInput.checked = click;
}

export function syncUsedSongInput(): void {
  const usedInput = byId<HTMLInputElement>("riff-save-used");
  const songInput = byId<HTMLInputElement>("riff-save-used-song");
  if (songInput) songInput.disabled = !usedInput?.checked;
}

export function syncPresetUseActiveButton(activePresetId: string | null | undefined): void {
  const dom = getRiffEditorDom();
  if (!dom.presetUseActiveBtn) return;
  const activeId = activePresetId ?? "";
  dom.presetUseActiveBtn.disabled = !activeId || (dom.presetSelect?.value ?? "") === activeId;
}
