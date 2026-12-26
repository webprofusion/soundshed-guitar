/**
 * Settings > Performance > Looper: the memory a loop may use, and the offset that lines takes up with
 * the interface. Shown only where there is a looper. The engine keeps both; looper.ts sends the changes.
 */

import { SHARED_LOOPER_LIMITS } from "../generated/uiShared.js";
import { tr } from "../i18n.js";
import { getLooperStatus } from "./state.js";

export function looperSettingsSection(): HTMLElement | null {
  return document.getElementById("looper-settings");
}

export function syncLooperSettingsSection(shown: boolean): void {
  const section = looperSettingsSection();
  const status = getLooperStatus();
  if (!section) return;
  section.hidden = !shown || !status;
  if (section.hidden || !status) return;

  const limits = SHARED_LOOPER_LIMITS;
  const memory = section.querySelector<HTMLSelectElement>("[data-looper-option='memoryBudgetMb']");
  if (memory) {
    if (memory.options.length === 0) {
      memory.append(...limits.memoryBudgetOptions.map((mb) => new Option(tr("common.mb", { bytes: mb }), String(mb))));
    }
    memory.value = String(status.settings.memoryBudgetMb);
  }
  const offset = section.querySelector<HTMLInputElement>("[data-looper-option='alignOffsetMs']");
  if (offset && document.activeElement !== offset) {
    offset.min = String(limits.alignOffsetMin);
    offset.max = String(limits.alignOffsetMax);
    offset.value = String(status.settings.alignOffsetMs);
  }
  const used = section.querySelector<HTMLElement>("[data-looper-memory]");
  if (used) used.textContent = tr("looper.mbInUse", { memoryMb: status.memoryMb.toFixed(0), memoryBudgetMb: status.settings.memoryBudgetMb });
}
