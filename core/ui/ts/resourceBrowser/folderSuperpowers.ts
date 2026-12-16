/**
 * What the folder views share (the slot dialog's Folder tab and the Models & IRs page):
 * clickable breadcrumbs, search across a file's metadata, tags and Tone3000 details, sorting,
 * the tag manager for files in folders, and the payloads a file is handed on with.
 */

import { postMessage } from "../bridge.js";
import { showNotification } from "../notifications.js";
import { escapeHtml } from "../utils.js";
import { folderFileLibraryMatch, folderFileTone3000Details, getFolderFileTags, type FolderRowState } from "./folderRows.js";
import { normalizeTagKey, type TagCountEntry } from "./tagBar.js";
import { openTagManagerModal } from "./tagManagerModal.js";
import type { FolderListingFile } from "./types.js";
import { tr, trHtml } from "../i18n.js";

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
      ? `<span class="resource-browser-crumb-sep" aria-hidden="true">·</span><button type="button" class="resource-browser-crumb-btn" data-crumb-path="${escapeHtml(cleanCurrent)}" title="${escapeHtml(cleanCurrent)}">${trHtml("common.backTo", { cleanCurrent: escapeHtml(cleanCurrent.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || cleanCurrent) })}</button>`
      : "";
    container.innerHTML = `<span class="resource-browser-crumb-btn is-current">${trHtml("common.allFolders")}</span>${back}`;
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
    .join("") + (scope === "subfolders" ? `<span class="resource-browser-crumb-note">${trHtml("library.andItsSubfolders")}</span>` : "");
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
    title: tr("library.manageTags"),
    subtitle: tr("library.tagsOnTheFilesIn"),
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
      showNotification(tr("library.tagRenamed"), tr("library.isNowOnTheFiles", { oldTag, newTag }));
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
      showNotification(tr("library.tagDeleted"), tr("library.wasRemovedFromTheFiles", { tag }));
    },
  });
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
  showNotification(tr("common.saved"), values.name.trim() || file.name);
}

export const FOLDER_INDEX_PAGE_SIZE = 200;

/**
 * The Folder tab's `queryLocalIndex` request for one page. The engine filters, sorts and counts;
 * a copies view asks for every location of one file, wherever it is.
 */
export function folderIndexQuery(options: {
  scope: FolderSearchScope;
  status: FolderStatusFilter;
  sort: FolderSortMode;
  folderPath: string;
  query: string;
  resourceType: string;
  tags: string[];
  copiesOfHash: string;
  offset: number;
  requestId: string;
}): Record<string, unknown> {
  const page = { offset: options.offset, limit: FOLDER_INDEX_PAGE_SIZE, requestId: options.requestId };
  if (options.copiesOfHash) {
    return { type: "queryLocalIndex", scope: "all", folderPath: "", query: "", resourceType: options.resourceType, contentHash: options.copiesOfHash, ...page };
  }
  const { scope, status, sort } = options;
  return {
    type: "queryLocalIndex",
    scope: scope === "folder" ? "subfolders" : scope,
    folderPath: scope === "all" ? "" : options.folderPath,
    query: options.query.trim(),
    resourceType: options.resourceType,
    status: status === "missing" || status === "offline" ? status : "",
    duplicatesOnly: status === "duplicates",
    library: status === "in-library" ? "in" : status === "not-in-library" ? "notIn" : "",
    favorites: status === "favorites",
    tags: options.tags,
    sort: sort === "modified" || sort === "size" ? sort : "name",
    sortDescending: sort === "modified" || sort === "size",
    ...page,
  };
}

/** The tag counts an index reply carries, as the tag bar wants them. */
export function indexReplyTagCounts(raw: unknown): Array<{ tag: string; count: number }> {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter((pair): pair is [string, number] => Array.isArray(pair) && typeof pair[0] === "string")
    .map(([tag, count]) => ({ tag, count: Number(count) || 0 }));
}
