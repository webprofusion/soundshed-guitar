/**
 * Finding library resources no preset references any more, and removing them.
 */

import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import { libraryCleanupButton, libraryCleanupRow, libraryCleanupSelect } from "./dom.js";
import { getLibraryItems, inferResourceOrigin } from "./libraryData.js";
import { buildUsedResourceSet } from "./resourceUsage.js";

const cleanupTargets: Array<{
  row: HTMLElement | null;
  select: HTMLSelectElement | null;
  button: HTMLButtonElement | null;
}> = [];

export function initLibraryCleanup(
  buttonEl: HTMLButtonElement | null = libraryCleanupButton,
  selectEl: HTMLSelectElement | null = libraryCleanupSelect,
  rowEl: HTMLElement | null = libraryCleanupRow,
): void {
  if (!buttonEl) {
    return;
  }

  if (buttonEl.dataset.bound === "true") {
    return;
  }

  buttonEl.dataset.bound = "true";
  cleanupTargets.push({ row: rowEl, select: selectEl, button: buttonEl });
  buttonEl.addEventListener("click", () => void cleanupUnusedResources(selectEl));
}

export function updateResourceCleanupVisibility(enabled: boolean): void {
  const targets = cleanupTargets.length
    ? cleanupTargets
    : [{ row: libraryCleanupRow, select: libraryCleanupSelect, button: libraryCleanupButton }];
  for (const target of targets) {
    if (target.row) {
      target.row.toggleAttribute("hidden", !enabled);
    }
    if (target.select) {
      target.select.disabled = !enabled;
    }
    if (target.button) {
      target.button.disabled = !enabled;
    }
  }
}

export async function cleanupUnusedResources(selectEl: HTMLSelectElement | null = libraryCleanupSelect): Promise<void> {
  if (!isFeatureEnabled(Features.ResourceCleanup)) {
    showNotification("Cleanup unavailable", "Enable Resource Cleanup Tools in Settings > User Interface > Features to use Resource Library cleanup.");
    return;
  }

  const scope = selectEl?.value ?? "all";
  const allItems = getLibraryItems();
  const usedResources = buildUsedResourceSet();

  const unused = allItems.filter((item) => !usedResources.has(`${item.type}:${item.id}`));
  const scoped = scope === "all"
    ? unused
    : unused.filter((item) => item.type === scope);
  const deletable = scoped.filter((item) => inferResourceOrigin(item.filePath, item.metadata) === "Imported");
  const skippedBuiltIn = scoped.length - deletable.length;

  if (!deletable.length) {
    showNotification("Cleanup", skippedBuiltIn ? "No unused imported resources found." : "No unused resources found.");
    return;
  }

  const scopeLabel = scope === "all" ? "all unused resources" : `unused ${scope.toUpperCase()} resources`;
  const message = `Remove ${deletable.length} ${scopeLabel}?`
    + (skippedBuiltIn ? ` ${skippedBuiltIn} built-in resources will be kept.` : "");

  const confirmed = await showConfirm(message, "Cleanup");
  if (!confirmed) {
    return;
  }

  postMessage({
    type: "cleanupResourceLibrary",
    scope,
    removeFiles: true,
    resources: deletable.map((item) => ({ type: item.type, id: item.id })),
  });
}
