/**
 * The preset inspector: the raw JSON and the validation report behind the
 * active preset, and the repair actions offered alongside them.
 */

import { stripLegacyGlobals } from "../presets/sanitize.js";
import { clonePreset, uiState } from "../state.js";
import type { Preset } from "../types.js";
import { cleanupPresetForUi, stripGlobalSignalChainForSave, validatePresetForUi } from "./validate.js";
import { tr } from "../i18n.js";

export function getPresetForModal(): Preset | null {
  const activePreset = uiState.presetCache.get(uiState.activePresetId ?? "") ?? null;
  return activePreset ? clonePreset(activePreset) : null;
}

export function updatePresetModalJson(preset: Preset | null): void {
  const pre = document.getElementById("preset-json-view") as HTMLPreElement | null;
  if (!pre) {
    return;
  }
  const withGlobalChain = preset
    ? (() => {
        const cleaned = stripGlobalSignalChainForSave(stripLegacyGlobals(preset));
        const chain = (preset as Preset & { globalSignalChain?: unknown }).globalSignalChain;
        return chain ? { ...cleaned, globalSignalChain: chain } : cleaned;
      })()
    : null;
  pre.textContent = withGlobalChain ? JSON.stringify(withGlobalChain, null, 2) : "";
}

export function updatePresetModalReport(lines: string[]): void {
  const report = document.getElementById("preset-json-report") as HTMLPreElement | null;
  if (!report) {
    return;
  }
  report.textContent = lines.length ? lines.join("\n") : tr("presets.noIssuesFound");
}

export function initPresetModalAdvancedActions(modal: HTMLElement): void {
  if (modal.dataset.advancedBound === "true") {
    return;
  }
  modal.dataset.advancedBound = "true";

  const validateBtn = document.getElementById("preset-json-validate") as HTMLButtonElement | null;
  const cleanupBtn = document.getElementById("preset-json-cleanup") as HTMLButtonElement | null;

  validateBtn?.addEventListener("click", () => {
    const preset = getPresetForModal();
    const issues = validatePresetForUi(preset);
    updatePresetModalReport(issues);
  });

  cleanupBtn?.addEventListener("click", () => {
    const preset = getPresetForModal();
    if (!preset) {
      updatePresetModalReport([tr("presets.noPresetLoaded")]);
      return;
    }
    const result = cleanupPresetForUi(preset);
    modal.dataset.cleanedPreset = JSON.stringify(result.cleaned);
    updatePresetModalJson(result.cleaned);
    const reportLines: string[] = [];
    if (result.removedKeys.length) {
      reportLines.push(tr("presets.removedFields", { sort: result.removedKeys.sort().join(", ") }));
    }
    if (result.normalizedAliases > 0) {
      reportLines.push(tr("presets.normalizedResourceRefAliases", { normalizedAliases: result.normalizedAliases }));
    }
    if (result.removedGlobalEq) {
      reportLines.push(tr("presets.removedDefaultGlobalEqNode"));
    }
    updatePresetModalReport(reportLines.length ? reportLines : [tr("presets.noUnusedFieldsRemoved")]);
  });
}
