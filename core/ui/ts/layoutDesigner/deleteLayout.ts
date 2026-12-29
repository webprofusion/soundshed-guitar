/** Deleting a saved layout, from the designer and from the list of layouts. */

import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { tr } from "../i18n.js";
import { getLayoutPreferenceRules, removeLayoutPreferencesForLayout } from "../layoutPreferences.js";
import type { LayoutLibraryEntry } from "../layoutTypes.js";
import { showNotification } from "../notifications.js";
import { uiState } from "../state.js";
import { LAYOUT_LIBRARY_CHANGED_EVENT } from "./events.js";

/** Asks, saying how many saved choices go with the layout, then deletes it. False if it was kept. */
export async function askToDeleteLayout(key: string, entry: LayoutLibraryEntry): Promise<boolean> {
  if (entry.isFactory) return false;
  const name = entry.layout.name || entry.layout.effectType;
  const count = getLayoutPreferenceRules().filter((rule) => rule.layoutId === entry.layoutId).length;
  const question = count ? tr("layouts.savedChoicesGoWithIt", { name, count }) : tr("common.deleteLayoutThisCannotBe", { name });
  if (!(await showConfirm(question, tr("common.deleteLayout"), { ok: tr("common.delete"), danger: true }))) return false;
  deleteLayout(key, entry);
  showNotification(tr("layouts.layoutDeleted", { layoutName: name }));
  return true;
}

/** Drops the layout and the saved choices that name it, which would point at nothing. */
export function deleteLayout(key: string, entry: LayoutLibraryEntry): void {
  const library = uiState.layoutLibrary;
  if (!library) return;

  postMessage({
    type: "deleteLayout",
    effectType: entry.layout.effectType,
    blendId: entry.layout.blendId ?? "",
    layoutId: entry.layoutId,
  });

  let left = (library.byEffectType[key] ?? []).filter((candidate) => candidate.layoutId !== entry.layoutId);
  if (library.defaults[key] === entry.layoutId) {
    const next = (left.find((candidate) => !candidate.isFactory) ?? left[0])?.layoutId;
    if (next) {
      library.defaults[key] = next;
      left = left.map((candidate) => ({ ...candidate, isDefault: candidate.layoutId === next }));
    } else {
      delete library.defaults[key];
    }
  }
  if (left.length) library.byEffectType[key] = left;
  else delete library.byEffectType[key];

  removeLayoutPreferencesForLayout(entry.layoutId);
  window.dispatchEvent(new CustomEvent(LAYOUT_LIBRARY_CHANGED_EVENT));
}
