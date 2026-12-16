/**
 * Finding the models and IRs the app stores that no preset or blend uses any more, and how
 * much space they take. The Models & IRs page's tools menu removes them ("Remove unused…").
 */

import type { ResourceStorageStats } from "../types.js";
import { getLibraryItems, inferResourceOrigin, type LibraryItem } from "./libraryData.js";
import { buildUsedResourceSet } from "./resourceUsage.js";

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
  return origin === "tone3000" || origin === "imported";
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
