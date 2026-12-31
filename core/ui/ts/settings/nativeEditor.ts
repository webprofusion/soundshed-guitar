/**
 * The theme flyout's "App UI" choice: this UI, or the native UI, Nano, which is the default.
 *
 * Only where the host can build either editor (environment.nativeEditor: the desktop app and
 * plugins on Windows and macOS, where the native UI, Rune, can run). Never on iOS, iPadOS or
 * Android, which ship the native UI's own apps. Nor on Linux, which uses the native UI and loads
 * this page only where that cannot run. The setting is the
 * engine's (guitarfx::kNativeEditorSettingKey): the standalone app swaps its editor as soon as it
 * changes, and a plugin's next window follows it. With nothing chosen the host opens the native UI
 * where it can run, so this page is up without a choice only where it cannot, or in the UI
 * comparison. The native UI's theme flyout has the same choice, the way back here.
 */

import { updateAppSetting } from "../appSettingsStore.js";
import { uiState } from "../state.js";
import { getSettingValue } from "./values.js";
import { AppSetting } from "../generated/appConfig.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { tr } from "../i18n.js";

export const NATIVE_EDITOR_SETTING = AppSetting.uiNativeEditor;
/** Debug: the desktop app shows every UI it has in tabs, all open at once (UiCompareEditor). */
export const COMPARE_EDITORS_SETTING = AppSetting.uiCompareEditors;

const STANDALONE_HINT = tr("settings.nativeNanoDrawsTheApp");
const PLUGIN_HINT = tr("settings.nativeNanoDrawsThePlugin");

const sectionEl = (): HTMLElement | null => document.getElementById("app-ui");

function choices(): HTMLButtonElement[] {
  const section = sectionEl();
  return section ? Array.from(section.querySelectorAll<HTMLButtonElement>(".app-ui-choice")) : [];
}

export function initNativeEditorToggle(): void {
  const section = sectionEl();
  if (!section || section.dataset.bound === "true") return;
  section.dataset.bound = "true";
  section.addEventListener("click", (event) => {
    const choice = (event.target as Element | null)?.closest<HTMLButtonElement>(".app-ui-choice");
    if (!choice) return;
    const native = choice.dataset.nativeEditor === "true";
    // With nothing stored either answer is a choice: Standard too, since it is not the default.
    if (native !== getSettingValue(NATIVE_EDITOR_SETTING)) {
      updateAppSetting(NATIVE_EDITOR_SETTING, native);
    }
    // Marked at once; the stored setting coming back marks it again.
    markChoice(native);
  });
  section.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    const all = choices();
    const current = all.indexOf(document.activeElement as HTMLButtonElement);
    if (current < 0) return;
    event.preventDefault();
    all[(current + (event.key === "ArrowRight" ? 1 : all.length - 1)) % all.length].focus();
  });

  const compareToggle = document.getElementById("compare-editors-toggle") as HTMLInputElement | null;
  if (compareToggle && compareToggle.dataset.bound !== "true") {
    compareToggle.dataset.bound = "true";
    compareToggle.addEventListener("change", () => {
      updateAppSetting(COMPARE_EDITORS_SETTING, compareToggle.checked);
    });
  }

  refreshNativeEditorToggle();
}

function markChoice(native: boolean): void {
  for (const choice of choices()) {
    const selected = (choice.dataset.nativeEditor === "true") === native;
    choice.setAttribute("aria-checked", String(selected));
    choice.tabIndex = selected ? 0 : -1;
  }
}

/** Shows the choice where the host supports it; settings and environment arrive after the flyout binds. */
export function refreshNativeEditorToggle(): void {
  const supported = Boolean(uiState.environment?.nativeEditor);
  sectionEl()?.toggleAttribute("hidden", !supported);

  const hint = document.getElementById("app-ui-hint");
  if (hint) {
    hint.textContent = uiState.environment?.standalone ? STANDALONE_HINT : PLUGIN_HINT;
  }

  markChoice(getSettingValue(NATIVE_EDITOR_SETTING) === true);

  // For whoever is debugging the UIs, so with the other debug tool, and wherever it is already on.
  const comparing = getSettingValue(COMPARE_EDITORS_SETTING) === true;
  const offerComparison =
    Boolean(uiState.environment?.compareEditors) && (comparing || isFeatureEnabled(Features.DebugStateCapture));
  document.getElementById("compare-editors-section")?.toggleAttribute("hidden", !offerComparison);
  const compareToggle = document.getElementById("compare-editors-toggle") as HTMLInputElement | null;
  if (compareToggle) {
    compareToggle.checked = comparing;
  }
}
