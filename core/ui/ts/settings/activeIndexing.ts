/**
 * The "Active indexing" toggle in Settings → General → Library Indexing.
 *
 * Off, the standalone app scans the saved model and IR folders at startup, when the folder list
 * changes and on Rescan. On, it also looks them over every few seconds while it runs, so a file
 * added, changed or removed on disk shows up without a rescan. A plugin never scans, so there the
 * toggle only sets what the standalone app does.
 */

import { updateAppSetting } from "../appSettingsStore.js";
import { ACTIVE_INDEXING_SETTING } from "./keys.js";
import { getSettingValue } from "./values.js";

function toggle(): HTMLInputElement | null {
  return document.getElementById("library-active-indexing-toggle") as HTMLInputElement | null;
}

export function initActiveIndexingToggle(): void {
  const input = toggle();
  if (!input || input.dataset.bound === "true") return;
  input.dataset.bound = "true";
  input.addEventListener("change", () => {
    updateAppSetting(ACTIVE_INDEXING_SETTING, Boolean(input.checked));
  });
}

/** Shows the stored setting, which arrives after binding. Off unless it was turned on. */
export function refreshActiveIndexingToggle(): void {
  const input = toggle();
  if (input) {
    input.checked = getSettingValue(ACTIVE_INDEXING_SETTING) === true;
  }
}
