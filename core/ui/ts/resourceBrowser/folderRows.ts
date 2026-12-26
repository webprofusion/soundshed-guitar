/**
 * One file in the slot dialog's Folder tab (drawn by the shared row builder), what the library
 * knows about it, and the tag-filter bar above the list.
 *
 * These are free functions taking everything they draw from, rather than
 * methods on the tab: the virtualised list rebuilds a row on every scroll, and
 * a builder that cannot reach tab state is one that cannot quietly depend on
 * when it is called.
 */

import { uiState } from "../state.js";
import { getActiveChainResources } from "../settings/resourceUsage.js";
import { findResourceById } from "../utils.js";
import { getResourceTags, splitTagValues } from "./helpers.js";
import { groupNamePrefix } from "./folderGroups.js";
import { nameWithinPack } from "./libraryPacks.js";
import { renderFileDetailsPanel } from "./libraryDetails.js";
import { kindLabel, renderResourceRow, rowFromFolderFile, type ResourceRowContext } from "./resourceRow.js";
import { renderCompactTagBar, type TagCountEntry } from "./tagBar.js";
import type { FolderFileGroup, FolderListingFile, ResourceType } from "./types.js";
import type { LibraryResource } from "../types.js";

/** What a row needs to know about the tab around it. */
export interface FolderRowState {
  /** The type the modal was opened for; only a matching file gets a select button. */
  wantedResourceType: ResourceType | null;
  /** A matched file's tone can be opened from here. */
  canOpenTone?: boolean;
  /** True when the rows come from the index, across subfolders. */
  isIndexedSearch?: boolean;
  /** Current base folder path (for showing compact relative paths on recursive results). */
  basePath?: string;
  previewPath: string | null;
  selectedPath: string;
  expandedPath: string | null;
  /** Normalized path of the subfolder we just navigated back out of, if any. */
  lastVisitedDirPath?: string | null;
  isResourceFavorite(resourceId: string): boolean;
  /**
   * The Tone3000 side of the details panel, when the Tone3000 feature is on: whether the file can
   * be looked up by its content hash, and what a lookup this session found for it.
   */
  tone3000?: {
    canLookUp(file: FolderListingFile): boolean;
    metadataFor(path: string): Record<string, string> | undefined;
  };
}

/** Whether this file is already in the resource library, and under which id. */
export function folderFileLibraryMatch(file: FolderListingFile): { inLibrary: boolean; id: string } {
  const resources = uiState.resourceLibrary[file.resourceType] ?? [];
  const target = file.path.replace(/\\/g, "/").toLowerCase();
  const match = resources.find((res) => (res.filePath ?? "").replace(/\\/g, "/").toLowerCase() === target);
  if (match) return { inLibrary: true, id: match.id };
  if (file.alreadyInLibrary) return { inLibrary: true, id: file.libraryId ?? "" };
  return { inLibrary: false, id: "" };
}

/**
 * The tags to show on a file: the library's, once it has been imported, and
 * otherwise whatever the file's own metadata carries.
 */
export function getFolderFileTags(file: FolderListingFile): string[] {
  const match = folderFileLibraryMatch(file);
  if (match.inLibrary && match.id) {
    const resources = uiState.resourceLibrary[file.resourceType] ?? [];
    const resource = findResourceById(resources, match.id);
    if (resource) {
      return getResourceTags(resource);
    }
  }

  const metadata = file.metadata ?? {};
  const tagSources = [metadata.tags, metadata.tag, metadata.toneTags, metadata.categories]
    .filter((value): value is string => typeof value === "string");
  const tags = new Set<string>();
  (file.tags ?? []).forEach((tag) => {
    if (tag) tags.add(tag);
  });
  tagSources.forEach((raw) => {
    splitTagValues(raw).forEach((tag) => tags.add(tag));
  });
  return Array.from(tags);
}

export function renderFolderTagFilters(
  bar: HTMLElement | null,
  availableTagCounts: TagCountEntry[],
  activeTags: Set<string>,
  showManageButton = true,
): void {
  renderCompactTagBar(bar, {
    tagCounts: availableTagCounts,
    activeTags,
    maxInline: 12,
    showManageButton,
  });
}

/**
 * The Tone3000 details to show for a file: what a lookup found this session, or else its library
 * entry's, when that came from Tone3000 or was matched there.
 */
export function folderFileTone3000Details(file: FolderListingFile, state: FolderRowState): Record<string, string> | undefined {
  const found = state.tone3000?.metadataFor(file.path);
  if (found) {
    return found;
  }
  if (file.externalMetadata?.toneId) {
    return file.externalMetadata;
  }
  const match = folderFileLibraryMatch(file);
  const entry = match.id ? findResourceById(uiState.resourceLibrary[file.resourceType] ?? [], match.id) : undefined;
  return entry?.metadata?.toneId ? entry.metadata : undefined;
}

export function renderFolderFileDetails(file: FolderListingFile, state?: FolderRowState): string {
  const tone3000 = state?.tone3000 ? folderFileTone3000Details(file, state) : undefined;
  return renderFileDetailsPanel(file, {
    tags: getFolderFileTags(file),
    tone3000,
    canIdentify: Boolean(state?.tone3000?.canLookUp(file)),
    canOpenTone: Boolean(state?.canOpenTone),
    kind: kindLabel(file.resourceType),
  });
}

/** The library entry for a file that is in the library. */
export function folderFileLibraryEntry(file: FolderListingFile): LibraryResource | undefined {
  const match = folderFileLibraryMatch(file);
  return match.id ? findResourceById(uiState.resourceLibrary[file.resourceType] ?? [], match.id) : undefined;
}

/** What a folder file's row is told about the app around it, for the shared row builder. */
export function folderRowContext(state: FolderRowState): ResourceRowContext {
  return {
    isFavourite: (resourceId) => state.isResourceFavorite(resourceId),
    activeChain: getActiveChainResources(),
    libraryEntryOf: folderFileLibraryEntry,
    libraryMatchOf: folderFileLibraryMatch,
    tagsOf: getFolderFileTags,
    pictureOf: (file) => (state.tone3000 ? folderFileTone3000Details(file, state)?.imageUrl : undefined),
    basePath: state.basePath,
    showFolder: Boolean(state.isIndexedSearch),
  };
}

/**
 * One file's row in the slot dialog: the shared row (resourceRow.ts) in pick mode, where ▶
 * previews the file in the slot. With `group` it is drawn under its tone's header (folderGroups.ts).
 */
export function renderFolderFileRow(file: FolderListingFile, state: FolderRowState, group?: FolderFileGroup): string {
  const row = rowFromFolderFile(file, folderRowContext(state));
  const expanded = state.expandedPath === file.path;
  return renderResourceRow(row, {
    mode: "pick",
    selected: state.selectedPath === file.path,
    previewing: state.previewPath === file.path,
    expanded,
    detailsHtml: expanded ? renderFolderFileDetails(file, state) : "",
    groupMember: Boolean(group),
    title: group && nameWithinPack(row.name, { key: group.key, title: groupNamePrefix(group, folderFileLibraryEntry) }),
    wantedType: state.wantedResourceType,
    // The type only says something when it is not what the dialog was opened for.
    hideKind: state.wantedResourceType === file.resourceType,
  });
}
