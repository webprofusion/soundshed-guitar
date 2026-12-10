/**
 * Finding library resources stored under Soundshed's app data that no preset or
 * blend references any more, reporting space used, and removing them safely.
 */

import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import { formatBytes } from "../resourceBrowser/helpers.js";
import type { ResourceStorageStats } from "../types.js";
import { libraryCleanupButton, libraryCleanupRow, libraryCleanupSelect } from "./dom.js";
import { getLibraryItems, inferResourceOrigin, type LibraryItem } from "./libraryData.js";
import { buildUsedResourceSet } from "./resourceUsage.js";

const cleanupTargets: Array<{
  row: HTMLElement | null;
  select: HTMLSelectElement | null;
  button: HTMLButtonElement | null;
}> = [];

let lastEngineStorage: ResourceStorageStats | null = null;

export function setResourceStorageStats(stats: ResourceStorageStats | null): void {
  lastEngineStorage = stats;
}

export function getResourceStorageStats(): ResourceStorageStats | null {
  return lastEngineStorage;
}

/** True when a library entry is a NAM/IR copy managed under Soundshed's app data (never external local files or built-ins). */
export function isAppDataManagedResource(item: LibraryItem): boolean {
  if (item.type !== "nam" && item.type !== "ir") {
    return false;
  }
  if (typeof item.inAppData === "boolean") {
    return item.inAppData;
  }
  const origin = inferResourceOrigin(item.filePath, item.metadata);
  return origin === "Tone3000" || origin === "Imported";
}

export interface AppDataCleanupSummary {
  totalBytes: number;
  unusedBytes: number;
  unusedCount: number;
  deletable: LibraryItem[];
}

export function getAppDataCleanupSummary(scope = "all"): AppDataCleanupSummary {
  const allItems = getLibraryItems();
  const usedResources = buildUsedResourceSet();

  const inScope = (item: LibraryItem): boolean =>
    (item.type === "nam" || item.type === "ir") && (scope === "all" || item.type === scope);

  const managed = allItems.filter((item) => inScope(item) && isAppDataManagedResource(item));
  const deletable = managed.filter((item) => !usedResources.has(`${item.type}:${item.id}`));

  let totalBytes = 0;
  let unusedBytes = 0;
  for (const item of managed) {
    totalBytes += item.fileSizeBytes ?? 0;
  }
  for (const item of deletable) {
    unusedBytes += item.fileSizeBytes ?? 0;
  }

  if (totalBytes === 0 && lastEngineStorage) {
    totalBytes = scope === "nam"
      ? lastEngineStorage.appDataNamBytes
      : scope === "ir"
        ? lastEngineStorage.appDataIrBytes
        : lastEngineStorage.appDataTotalBytes;
  }
  if (unusedBytes === 0 && lastEngineStorage) {
    unusedBytes = scope === "nam"
      ? lastEngineStorage.appDataUnusedNamBytes
      : scope === "ir"
        ? lastEngineStorage.appDataUnusedIrBytes
        : lastEngineStorage.appDataUnusedBytes;
  }

  return {
    totalBytes,
    unusedBytes,
    unusedCount: deletable.length,
    deletable,
  };
}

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
  const summary = getAppDataCleanupSummary(scope);

  if (!summary.deletable.length) {
    showNotification("Cleanup", "No unused app-data NAM or IR resources found.");
    return;
  }

  const scopeLabel = scope === "all" ? "unused app-data resources" : `unused app-data ${scope.toUpperCase()} resources`;
  const spaceNote = summary.unusedBytes > 0 ? ` (${formatBytes(summary.unusedBytes)} freed)` : "";
  const message = `Remove ${summary.deletable.length} ${scopeLabel}${spaceNote}? `
    + "Includes Tone3000 downloads and imported NAM/IR files stored under app data. Resources used by presets or blends, built-ins, and external local folder files are never removed.";

  const confirmed = await showConfirm(message, "Cleanup Unused Resources");
  if (!confirmed) {
    return;
  }

  postMessage({
    type: "cleanupResourceLibrary",
    scope,
    removeFiles: true,
    resources: summary.deletable.map((item) => ({ type: item.type, id: item.id })),
  });
}
