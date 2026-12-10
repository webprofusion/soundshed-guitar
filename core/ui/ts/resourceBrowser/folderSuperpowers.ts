/**
 * Content-aware superpowers shared by Tones → Local Folders and the Effect Resource
 * Picker's Folder tab: clickable breadcrumbs, rich search across metadata/tags/Tone3000,
 * sorting, Local Index Tag Manager, and bulk tag/import/blend actions.
 */

import { postMessage } from "../bridge.js";
import { showNotification } from "../notifications.js";
import type { ResourceItemDragPayload, ResourceStepSource } from "../signalPath/resourceItemDragEvents.js";
import { uiState } from "../state.js";
import { escapeHtml } from "../utils.js";
import { showBulkTagModal } from "./bulkTagModal.js";
import { folderFileLibraryMatch, folderFileTone3000Details, getFolderFileTags, type FolderRowState } from "./folderRows.js";
import { getAllLibraryTagSuggestions } from "./libraryTagActions.js";
import { countTags, normalizeTagKey, type TagCountEntry } from "./tagBar.js";
import { openTagManagerModal } from "./tagManagerModal.js";
import { suggestTagsForMany } from "./tagSuggestions.js";
import type { FolderListingFile } from "./types.js";

export type FolderSortMode = "name" | "modified" | "size" | "library";
export type FolderSearchScope = "folder" | "subfolders" | "all";
export type FolderStatusFilter = "all" | "in-library" | "not-in-library" | "favorites" | "matched" | "duplicates" | "missing" | "offline";

/** Renders clickable path segments from `rootPath` down to `currentPath`. */
export function renderClickableBreadcrumbs(
  container: HTMLElement | null,
  currentPath: string,
  rootPath: string,
  rootLabel?: string,
  scope: FolderSearchScope = "folder",
): void {
  if (!container) return;
  const cleanCurrent = currentPath.trim();
  // A search of every folder is not in the folder last opened, so its path would mislead.
  if (scope === "all") {
    container.classList.add("resource-browser-folder-breadcrumbs");
    const back = cleanCurrent
      ? `<span class="resource-browser-crumb-sep" aria-hidden="true">·</span><button type="button" class="resource-browser-crumb-btn" data-crumb-path="${escapeHtml(cleanCurrent)}" title="${escapeHtml(cleanCurrent)}">Back to ${escapeHtml(cleanCurrent.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || cleanCurrent)}</button>`
      : "";
    container.innerHTML = `<span class="resource-browser-crumb-btn is-current">All folders</span>${back}`;
    return;
  }
  if (!cleanCurrent) {
    container.textContent = "";
    return;
  }

  const sep = cleanCurrent.includes("\\") ? "\\" : "/";
  const norm = (p: string): string => p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  const normCur = norm(cleanCurrent);
  const normRoot = rootPath ? norm(rootPath) : "";

  const segments: Array<{ label: string; path: string }> = [];
  if (normRoot && (normCur === normRoot || normCur.startsWith(`${normRoot}/`))) {
    const cleanRoot = rootPath.replace(/[\\/]+$/, "");
    segments.push({ label: rootLabel || cleanRoot.split(/[\\/]/).pop() || cleanRoot, path: cleanRoot });
    const rest = cleanCurrent.replace(/\\/g, "/").slice(normRoot.length).replace(/^\/+/, "");
    if (rest) {
      let acc = cleanRoot;
      for (const part of rest.split("/").filter(Boolean)) {
        acc = `${acc}${sep}${part}`;
        segments.push({ label: part, path: acc });
      }
    }
  } else {
    segments.push({ label: cleanCurrent, path: cleanCurrent });
  }

  container.classList.add("resource-browser-folder-breadcrumbs");
  container.innerHTML = segments
    .map((seg, idx) => {
      const isLast = idx === segments.length - 1;
      const btn = isLast
        ? `<span class="resource-browser-crumb-btn is-current" title="${escapeHtml(seg.path)}">${escapeHtml(seg.label)}</span>`
        : `<button type="button" class="resource-browser-crumb-btn" data-crumb-path="${escapeHtml(seg.path)}" title="${escapeHtml(seg.path)}">${escapeHtml(seg.label)}</button>`;
      return idx === 0 ? btn : `<span class="resource-browser-crumb-sep" aria-hidden="true">›</span>${btn}`;
    })
    .join("") + (scope === "subfolders" ? `<span class="resource-browser-crumb-note">and its subfolders</span>` : "");
}

/** Content-aware match against filename, display name, category, tags, gear, creator, and Tone3000 title. */
export function matchesFolderSearch(file: FolderListingFile, queryLower: string, rowState: FolderRowState): boolean {
  if (!queryLower) return true;
  const md = file.metadata ?? {};
  const t3k = folderFileTone3000Details(file, rowState) ?? {};
  const haystack = [
    file.name,
    file.displayName,
    file.category,
    file.path,
    md.namName,
    md.gearMake,
    md.gearModel,
    md.toneType,
    md.creatorName,
    md.authorUsername,
    t3k.toneTitle,
    t3k.creatorName,
    t3k.authorUsername,
    t3k.gear,
    ...getFolderFileTags(file),
  ].filter(Boolean).join(" ").toLowerCase();
  return haystack.includes(queryLower);
}

export function sortFolderFiles(files: FolderListingFile[], sortMode: FolderSortMode): FolderListingFile[] {
  const copy = [...files];
  if (sortMode === "modified") {
    copy.sort((a, b) => {
      const diff = (b.mtimeNs ?? 0) - (a.mtimeNs ?? 0);
      return diff !== 0 ? diff : a.name.localeCompare(b.name);
    });
  } else if (sortMode === "size") {
    copy.sort((a, b) => {
      const diff = (b.sizeBytes ?? 0) - (a.sizeBytes ?? 0);
      return diff !== 0 ? diff : a.name.localeCompare(b.name);
    });
  } else if (sortMode === "library") {
    copy.sort((a, b) => {
      const am = folderFileLibraryMatch(a).inLibrary ? 1 : 0;
      const bm = folderFileLibraryMatch(b).inLibrary ? 1 : 0;
      if (am !== bm) return bm - am;
      return a.name.localeCompare(b.name);
    });
  } else {
    copy.sort((a, b) => (a.displayName || a.name).localeCompare(b.displayName || b.name));
  }
  return copy;
}

export function matchesFolderStatus(
  file: FolderListingFile,
  status: FolderStatusFilter,
  rowState: FolderRowState,
): boolean {
  if (status === "all") return true;
  const match = folderFileLibraryMatch(file);
  if (status === "in-library") return match.inLibrary;
  if (status === "not-in-library") return !match.inLibrary;
  if (status === "favorites") return Boolean(match.id) && rowState.isResourceFavorite(match.id);
  if (status === "matched") return Boolean(folderFileTone3000Details(file, rowState)?.toneId);
  if (status === "duplicates") return (file.duplicateCount ?? 0) > 1;
  if (status === "missing") return file.indexStatus === "missing";
  if (status === "offline") return file.indexStatus === "offline";
  return true;
}

/** Parent folder path for jumping to a file's containing directory from recursive results. */
export function parentDirOf(filePath: string): string {
  const idx = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
  return idx > 0 ? filePath.slice(0, idx) : "";
}

/** Relative directory label under `basePath` (for recursive search results). */
export function relativeFolderLabel(filePath: string, basePath?: string): string {
  const dir = parentDirOf(filePath);
  if (!dir) return "";
  if (basePath) {
    const normBase = basePath.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
    const normDir = dir.replace(/\\/g, "/");
    if (normDir.toLowerCase() === normBase) return ".";
    if (normDir.toLowerCase().startsWith(`${normBase}/`)) {
      return normDir.slice(normBase.length + 1);
    }
  }
  return dir;
}

export function openLocalFolderTagManager(options: {
  getTagCounts: () => TagCountEntry[];
  activeTags: Set<string>;
  onFiltersChanged: () => void;
  onTagsMutated: () => void;
}): void {
  const { getTagCounts, activeTags, onFiltersChanged, onTagsMutated } = options;
  openTagManagerModal({
    title: "Manage Local Folder Tags",
    subtitle: "Tags are persisted by content hash in your Local Index and stay synced with Resource Library.",
    getTagCounts,
    getActiveTags: () => activeTags,
    onToggleFilter: (tag) => {
      const norm = normalizeTagKey(tag);
      const existing = Array.from(activeTags).find((t) => normalizeTagKey(t) === norm);
      if (existing) activeTags.delete(existing);
      else activeTags.add(tag);
      onFiltersChanged();
    },
    onClearFilters: () => {
      activeTags.clear();
      onFiltersChanged();
    },
    onRenameTag: (oldTag, newTag) => {
      postMessage({
        type: "batchUpdateLocalIndexEntries",
        renameTag: { from: oldTag, to: newTag },
        syncResourceLibrary: true,
      });
      const norm = normalizeTagKey(oldTag);
      for (const t of Array.from(activeTags)) {
        if (normalizeTagKey(t) === norm) {
          activeTags.delete(t);
          activeTags.add(newTag);
        }
      }
      onTagsMutated();
      showNotification("Tag updated", `Renamed "${oldTag}" → "${newTag}" across indexed local files.`);
    },
    onDeleteTag: (tag) => {
      postMessage({
        type: "batchUpdateLocalIndexEntries",
        deleteTag: tag,
        syncResourceLibrary: true,
      });
      const norm = normalizeTagKey(tag);
      for (const t of Array.from(activeTags)) {
        if (normalizeTagKey(t) === norm) {
          activeTags.delete(t);
        }
      }
      onTagsMutated();
      showNotification("Tag deleted", `Removed "${tag}" from indexed local files.`);
    },
  });
}

export async function runFolderBulkAddTags(
  files: FolderListingFile[],
  extraTagSuggestions: string[],
  onDone: () => void,
): Promise<void> {
  if (!files.length) return;
  const tags = await showBulkTagModal({
    title: "Add Tags to Local Files",
    description: `Tag ${files.length} selected local file${files.length === 1 ? "" : "s"} in your Local Index (survives moves/renames).`,
    confirmLabel: "Add Tags",
    placeholder: "Type or pick tags…",
    suggestions: getAllLibraryTagSuggestions(extraTagSuggestions),
    suggested: suggestTagsForMany(
      files.map((f) => ({
        name: f.displayName?.trim() || f.name,
        folder: f.path.split(/[\\/]/).slice(-2, -1)[0] ?? "",
        tags: getFolderFileTags(f),
      })),
      getAllLibraryTagSuggestions(extraTagSuggestions),
    ),
  });
  if (!tags || !tags.length) return;

  postMessage({
    type: "batchUpdateLocalIndexEntries",
    updates: files.map((f) => ({
      entryId: f.indexEntryId ?? "",
      filePath: f.path,
      resourceType: f.resourceType,
      addTags: tags,
    })),
  });
  showNotification("Tags added", `Added ${tags.map((t) => `"${t}"`).join(", ")} to ${files.length} file${files.length === 1 ? "" : "s"}.`);
  onDone();
}

export async function runFolderBulkRemoveTags(
  files: FolderListingFile[],
  onDone: () => void,
): Promise<void> {
  if (!files.length) return;
  const present = countTags(files.map((f) => getFolderFileTags(f))).map((e) => e.tag);
  if (!present.length) {
    showNotification("Remove tags", "None of the selected files have tags.");
    return;
  }
  const tags = await showBulkTagModal({
    title: "Remove Tags from Local Files",
    description: `Choose tags to remove from ${files.length} selected local file${files.length === 1 ? "" : "s"}.`,
    confirmLabel: "Remove Tags",
    placeholder: "Pick tags to remove…",
    suggestions: present,
    restrictToSuggestions: true,
  });
  if (!tags || !tags.length) return;

  postMessage({
    type: "batchUpdateLocalIndexEntries",
    updates: files.map((f) => ({
      entryId: f.indexEntryId ?? "",
      filePath: f.path,
      resourceType: f.resourceType,
      removeTags: tags,
    })),
  });
  showNotification("Tags removed", `Removed ${tags.map((t) => `"${t}"`).join(", ")} from ${files.length} file${files.length === 1 ? "" : "s"}.`);
  onDone();
}

export function runFolderBulkImport(
  files: FolderListingFile[],
  buildPayload: (file: FolderListingFile) => Record<string, unknown>,
  onDone: () => void,
): void {
  const toImport = files.filter((f) => !folderFileLibraryMatch(f).inLibrary && f.indexStatus !== "missing" && f.indexStatus !== "offline");
  if (!toImport.length) {
    showNotification("Import to Library", "All selected files are already in your Resource Library.");
    return;
  }
  for (const f of toImport) {
    postMessage(buildPayload(f));
  }
  showNotification("Imported to Library", `Added ${toImport.length} local file reference${toImport.length === 1 ? "" : "s"} to Resource Library.`);
  onDone();
}

/** Collects library resource IDs for selected NAM files (importing any not yet in library is left explicit). */
export function collectSelectedFolderNamLibraryIds(files: FolderListingFile[]): { ids: string[]; unimportedCount: number } {
  const ids: string[] = [];
  let unimportedCount = 0;
  for (const f of files) {
    if (f.resourceType !== "nam") continue;
    const match = folderFileLibraryMatch(f);
    if (match.inLibrary && match.id && uiState.resourceLibrary.nam?.some((r) => r.id === match.id)) {
      ids.push(match.id);
    } else {
      unimportedCount += 1;
    }
  }
  return { ids, unimportedCount };
}

export function folderFileTitle(file: FolderListingFile | undefined, path: string): string {
  const fileName = file?.name ?? path.split(/[\\/]/).pop() ?? path;
  const baseName = fileName.replace(/\.[^.]+$/, "");
  return ((file?.displayName || file?.metadata?.namName || baseName) ?? baseName).trim() || baseName;
}

export function buildFolderTransferPayload(
  file: FolderListingFile,
  displayName: string,
  defaultCategory: string,
  t3kMetadata?: Record<string, string>,
): {
  kind: "folder";
  resourceType: "nam" | "ir";
  filePath: string;
  name: string;
  libraryResourceId?: string;
  category: string;
  tags: string[];
  metadata: Record<string, unknown>;
} {
  const match = folderFileLibraryMatch(file);
  const t3k = t3kMetadata ?? file.externalMetadata;
  return {
    kind: "folder",
    resourceType: file.resourceType,
    filePath: file.path,
    name: displayName,
    libraryResourceId: match.inLibrary ? match.id : undefined,
    category: defaultCategory,
    tags: getFolderFileTags(file),
    metadata: {
      provider: t3k ? "tone3000" : "local",
      ...(t3k ?? {}),
      ...(file.metadata ?? {}),
    },
  };
}

export function sendLocalIndexEdit(
  file: FolderListingFile,
  values: { name: string; category: string; tags: string[] },
): void {
  postMessage({
    type: "updateLocalIndexEntry",
    entryId: file.indexEntryId ?? "",
    filePath: file.path,
    resourceType: file.resourceType,
    name: values.name.trim(),
    category: values.category.trim(),
    tags: values.tags,
  });
  file.displayName = values.name.trim();
  file.category = values.category.trim();
  file.tags = [...values.tags];
  showNotification("Local file updated", values.name.trim() || file.name);
}

/** Lets the audition bar step through a folder's files, in the order the list shows them. */
export function folderStepSource(
  listedFiles: () => FolderListingFile[],
  payloadFor: (path: string) => ResourceItemDragPayload | null,
): ResourceStepSource {
  const candidates = (current: ResourceItemDragPayload): FolderListingFile[] =>
    listedFiles().filter((f) => f.resourceType === current.resourceType && f.indexStatus !== "missing" && f.indexStatus !== "offline");
  const indexIn = (list: FolderListingFile[], current: ResourceItemDragPayload): number =>
    current.kind === "folder" ? list.findIndex((f) => f.path === current.filePath) : -1;
  return {
    step(current, direction) {
      const list = candidates(current);
      const next = list[indexIn(list, current) + direction];
      return next ? payloadFor(next.path) : null;
    },
    position(current) {
      const list = candidates(current);
      const index = indexIn(list, current);
      return index < 0 ? null : { index, total: list.length };
    },
  };
}
