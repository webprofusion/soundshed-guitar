/**
 * Shared Tag Manager & tag-suggestion helpers for Resource Library views
 * (both Tones → Resource Library and the Effect Resource Picker modal).
 */

import { postMessage } from "../bridge.js";
import { showNotification } from "../notifications.js";
import { getLibraryItems, isBuiltInTag } from "../settings/libraryData.js";
import { uiState } from "../state.js";
import type { LibraryResource } from "../types.js";
import { getResourceTags } from "./helpers.js";
import { countTags, normalizeTagKey } from "./tagBar.js";
import { openTagManagerModal } from "./tagManagerModal.js";

/** All distinct tags across NAM and IR library entries, ordered by frequency. */
export function getAllLibraryTagSuggestions(extraTags: string[] = []): string[] {
  const lists: string[][] = [];
  for (const type of ["nam", "ir"] as const) {
    for (const res of uiState.resourceLibrary[type] ?? []) {
      lists.push(getResourceTags(res));
    }
  }
  if (extraTags.length) {
    lists.push(extraTags);
  }
  return countTags(lists).map((e) => e.tag);
}

/** Opens the shared Tag Manager modal wired to the Resource Library via atomic batch updates. */
export function openResourceLibraryTagManager(options: {
  getScopedResources: () => LibraryResource[];
  activeTags: Set<string>;
  onFiltersChanged: () => void;
}): void {
  const { getScopedResources, activeTags, onFiltersChanged } = options;

  openTagManagerModal({
    title: "Manage Resource Library Tags",
    subtitle: "Filter, rename, merge, or delete tags across your library. Changes stay synced with Local Folders.",
    getTagCounts: () => countTags(getScopedResources().map((r) => getResourceTags(r))),
    getActiveTags: () => activeTags,
    isBuiltInTag: (tag) => isBuiltInTag(getLibraryItems(), tag),
    onToggleFilter: (tag) => {
      const norm = normalizeTagKey(tag);
      const match = Array.from(activeTags).find((t) => normalizeTagKey(t) === norm);
      if (match) {
        activeTags.delete(match);
      } else {
        activeTags.add(tag);
      }
      onFiltersChanged();
    },
    onClearFilters: () => {
      activeTags.clear();
      onFiltersChanged();
    },
    onRenameTag: (oldTag, newTag) => {
      postMessage({
        type: "batchUpdateLibraryResources",
        renameTag: { from: oldTag, to: newTag },
        syncLocalIndex: true,
      });
      const norm = normalizeTagKey(oldTag);
      for (const t of Array.from(activeTags)) {
        if (normalizeTagKey(t) === norm) {
          activeTags.delete(t);
          activeTags.add(newTag);
        }
      }
      onFiltersChanged();
      showNotification("Tag updated", `Renamed "${oldTag}" → "${newTag}".`);
    },
    onDeleteTag: (tag) => {
      postMessage({
        type: "batchUpdateLibraryResources",
        deleteTag: tag,
        syncLocalIndex: true,
      });
      const norm = normalizeTagKey(tag);
      for (const t of Array.from(activeTags)) {
        if (normalizeTagKey(t) === norm) {
          activeTags.delete(t);
        }
      }
      onFiltersChanged();
      showNotification("Tag deleted", `Removed "${tag}" from all editable resources.`);
    },
  });
}
