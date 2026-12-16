/**
 * The tag manager and the tag suggestions for library entries, shared by the Models & IRs page
 * and the slot's resource dialog.
 */

import { postMessage } from "../bridge.js";
import { showNotification } from "../notifications.js";
import { getLibraryItems, isBuiltInTag } from "../settings/libraryData.js";
import { uiState } from "../state.js";
import type { LibraryResource } from "../types.js";
import { getResourceTags } from "./helpers.js";
import { countTags, normalizeTagKey, type TagCountEntry } from "./tagBar.js";
import { openTagManagerModal } from "./tagManagerModal.js";
import { tr } from "../i18n.js";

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

/** Opens the tag manager for library and indexed folder entries; a rename or delete syncs both. */
export function openResourceLibraryTagManager(options: {
  getScopedResources: () => LibraryResource[];
  getTagCounts?: () => TagCountEntry[];
  activeTags: Set<string>;
  onFiltersChanged: () => void;
}): void {
  const { getScopedResources, getTagCounts, activeTags, onFiltersChanged } = options;

  openTagManagerModal({
    title: tr("library.manageTags"),
    subtitle: tr("library.tagsAcrossYourLibraryAnd"),
    getTagCounts: getTagCounts ?? (() => countTags(getScopedResources().map((r) => getResourceTags(r)))),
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
      showNotification(tr("library.tagRenamed"), tr("library.isNow", { oldTag, newTag }));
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
      showNotification(tr("library.tagDeleted"), tr("library.removedFromAllEditableResources", { tag }));
    },
  });
}
