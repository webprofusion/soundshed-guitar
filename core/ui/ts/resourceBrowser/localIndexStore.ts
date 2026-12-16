/**
 * Shared local-index status and aggregated Kind/Tag facets store.
 * Kept as a leaf module (no imports from tonesPanel or resourceBrowser views) so both
 * Tones → Models & IRs and the Effect Resource Picker can read the same aggregated facets
 * without forming an import cycle.
 */

import { postMessage } from "../bridge.js";
import type { IncomingPayload } from "../messages/types.js";
import { showNotification } from "../notifications.js";
import { uiState } from "../state.js";
import { getResourceTags } from "./helpers.js";
import { countTags } from "./tagBar.js";
import type { LocalIndexCategoryCount, LocalIndexStatusPayload, ResourceType } from "./types.js";
import { tr } from "../i18n.js";

export interface AggregatedFacets {
  categories: LocalIndexCategoryCount[];
  tagCounts: Array<{ tag: string; count: number }>;
  namTagCounts: Array<{ tag: string; count: number }>;
  irTagCounts: Array<{ tag: string; count: number }>;
}

let indexStatus: LocalIndexStatusPayload = {};

export function localIndexStatus(): LocalIndexStatusPayload {
  return indexStatus;
}

export function requestLocalIndexStatus(): void {
  postMessage({ type: "getLocalIndexStatus" });
}

function parseTagPairs(pairs?: Array<[string, number]>): Array<{ tag: string; count: number }> {
  if (!Array.isArray(pairs)) return [];
  return pairs
    .filter((pair): pair is [string, number] => Array.isArray(pair) && typeof pair[0] === "string")
    .map(([tag, count]) => ({ tag, count: Number(count) || 0 }));
}

/**
 * Aggregated Kind and Tag counts across both Library and Local Folders, straight from the
 * engine's `localIndexStatus.facets` once available and falling back to the in-memory Library
 * beforehand so every source (Library or Folders) sees the exact same selectors.
 */
export function aggregatedFacets(): AggregatedFacets {
  const facets = indexStatus.facets;
  if (facets && Array.isArray(facets.categories)) {
    return {
      categories: facets.categories,
      tagCounts: parseTagPairs(facets.tagCounts),
      namTagCounts: parseTagPairs(facets.namTagCounts),
      irTagCounts: parseTagPairs(facets.irTagCounts),
    };
  }
  const categories: LocalIndexCategoryCount[] = [];
  const allTagLists: string[][] = [];
  const namTagLists: string[][] = [];
  const irTagLists: string[][] = [];
  for (const type of ["nam", "ir"] as ResourceType[]) {
    for (const resource of uiState.resourceLibrary[type] ?? []) {
      categories.push({ resourceType: type, category: (resource.category ?? "").trim(), count: 1 });
      const tags = getResourceTags(resource);
      allTagLists.push(tags);
      if (type === "ir") irTagLists.push(tags);
      else namTagLists.push(tags);
    }
  }
  return {
    categories,
    tagCounts: countTags(allTagLists),
    namTagCounts: countTags(namTagLists),
    irTagCounts: countTags(irTagLists),
  };
}

/** Updates stored status/facets from `localIndexStatus` and returns whether indexed entries changed. */
export function applyLocalIndexStatus(payload: IncomingPayload): { changed: boolean; status: LocalIndexStatusPayload } {
  const status = payload as LocalIndexStatusPayload;
  const prevStats = indexStatus.stats;
  const wasRunning = Boolean(indexStatus.running);
  indexStatus = {
    ...indexStatus,
    ...status,
    stats: status.stats ?? indexStatus.stats,
    facets: status.facets ?? indexStatus.facets,
  };
  const removed = typeof status.removedMissing === "number" ? status.removedMissing : 0;
  if (removed > 0) {
    showNotification(tr("library.removedNotFoundEntriesFrom", { removed: removed.toLocaleString("en-GB"), count: removed }));
  }
  const nextStats = indexStatus.stats;
  const statsChanged = Boolean(
    prevStats && nextStats && (
      prevStats.totalEntries !== nextStats.totalEntries
      || prevStats.presentLocations !== nextStats.presentLocations
      || prevStats.missingLocations !== nextStats.missingLocations
      || prevStats.offlineLocations !== nextStats.offlineLocations
    ),
  );
  const changed = removed > 0 || (wasRunning && !indexStatus.running) || (!indexStatus.running && statsChanged);
  document.dispatchEvent(new CustomEvent("resource-browser:local-index-status", { detail: { ...indexStatus, changed } }));
  return { changed, status: indexStatus };
}
