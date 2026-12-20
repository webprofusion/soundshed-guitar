/**
 * What can be done to the rows of the Models & IRs page: listen, add to the library, favourite,
 * edit, show, copy, delete, remove from the index, and the bulk bar's actions. Each takes the
 * rows it acts on; the page only ever hands it rows that are listed.
 */

import { BLEND_EDITOR_OPEN_EVENT, findBlendForToneGroup, type BlendEditorOpenDetail } from "../../blendUtils.js";
import { postMessage } from "../../bridge.js";
import { showNotification } from "../../notifications.js";
import { showBulkCategoryModal, showSelectionTagsModal } from "../../resourceBrowser/bulkTagModal.js";
import { buildFolderTransferPayload, sendLocalIndexEdit } from "../../resourceBrowser/folderSuperpowers.js";
import { folderFileTone3000Metadata } from "../../resourceBrowser/folderTone3000.js";
import { getAllLibraryTagSuggestions } from "../../resourceBrowser/libraryTagActions.js";
import { describeRows } from "../../resourceBrowser/rowActions.js";
import { folderFavoriteKey, isRowAvailable, isRowInLibrary, rowLibraryId, type ResourceRow } from "../../resourceBrowser/resourceRow.js";

import { countTags } from "../../resourceBrowser/tagBar.js";
import { suggestTagsForMany } from "../../resourceBrowser/tagSuggestions.js";
import type { ResourceItemDragPayload } from "../../signalPath/resourceItemDragEvents.js";
import { uiState } from "../../state.js";
import type { BlendDefinition } from "../../types.js";
import { favouriteIds, setFavourites } from "./data.js";
import { tr } from "../../i18n.js";

export { copyPath, deleteRows, describeRows, removeRowFromIndex, revealPath } from "../../resourceBrowser/rowActions.js";

/** The category a file is added to the library under: its own, else "cab" for an IR, else none. */
function addCategory(row: ResourceRow): string {
  return row.category || (row.resourceType === "ir" ? "cab" : "");
}

/** What ▶ and a drag hand to the chain for a row, or null when its file is not there. */
export function rowPayload(row: ResourceRow): ResourceItemDragPayload | null {
  if (!isRowAvailable(row)) return null;
  if (row.origin === "library") {
    return { kind: "library", resourceType: row.resourceType, resourceId: row.libraryId, name: row.name };
  }
  return row.file ? buildFolderTransferPayload(row.file, row.name, addCategory(row), folderFileTone3000Metadata(row.filePath)) : null;
}

// ── Add to library ─────────────────────────────────────────────────────────────

/** Files being added whose library entry is to be starred once the engine has made it. */
const pendingFavourites = new Set<string>();
const pathKey = (path: string): string => path.replace(/\\/g, "/").toLowerCase();
let importListenerBound = false;
let addRequestSeq = 0;

function bindImportListener(): void {
  if (importListenerBound) return;
  importListenerBound = true;
  document.addEventListener("resource-browser:resource-imported", (event) => {
    const detail = (event as CustomEvent<{ id?: string; filePath?: string }>).detail;
    const id = (detail?.id ?? "").trim();
    const key = pathKey(detail?.filePath ?? "");
    if (id && key && pendingFavourites.delete(key)) setFavourites([id], true);
  });
}

function sendAdd(row: ResourceRow): void {
  const file = row.file;
  if (!file) return;
  postMessage({
    type: "saveLocalLibraryResource",
    requestId: `models-add-${++addRequestSeq}`,
    resourceType: row.resourceType,
    name: row.name,
    category: addCategory(row),
    tags: row.tags,
    description: "",
    filePath: row.filePath,
    metadata: {
      ...(folderFileTone3000Metadata(row.filePath) ?? {}),
      ...(file.externalMetadata ?? {}),
      sourceFileName: file.name,
      origin: "folder-browser",
    },
  });
  // The listing is not asked for again: the row shows its new state straight away.
  file.alreadyInLibrary = true;
}

/** Adds the files among `rows` that are not in the library yet. Answers how many were sent. */
export function addRowsToLibrary(rows: ResourceRow[], options: { favourite?: boolean; quiet?: boolean } = {}): number {
  bindImportListener();
  const wanted = rows.filter((row) => row.origin === "file" && !isRowInLibrary(row) && isRowAvailable(row));
  for (const row of wanted) {
    if (options.favourite) pendingFavourites.add(pathKey(row.filePath));
    sendAdd(row);
  }
  if (wanted.length && !options.quiet) {
    showNotification(tr("library.addedToYourLibrary"), wanted.length === 1 ? wanted[0].name : tr("library.fileCount", { count: wanted.length }));
  }
  return wanted.length;
}

// ── Favourites ─────────────────────────────────────────────────────────────────

/** The star: stars a library entry or an indexed folder file directly; only an unindexed file is added first. */
export function toggleRowFavourite(row: ResourceRow): void {
  const favs = favouriteIds();
  const id = rowLibraryId(row);
  const resContentHash = (row.resource?.metadata?.contentHash ?? "").trim();
  const idxKey = folderFavoriteKey(row) || (resContentHash ? `idx:${resContentHash}` : "");
  const libFav = Boolean(id) && favs.has(id);
  const idxFav = Boolean(idxKey) && favs.has(idxKey);
  if (libFav || idxFav) {
    setFavourites([libFav ? id : "", idxFav ? idxKey : ""].filter(Boolean), false);
    return;
  }
  if (id) {
    setFavourites([id], true);
    return;
  }
  if (idxKey) {
    setFavourites([idxKey], true);
    return;
  }
  if (row.origin === "file" && !isRowInLibrary(row) && addRowsToLibrary([row], { favourite: true, quiet: true })) {
    showNotification(tr("library.addedToYourLibraryAnd"), row.name);
  }
}

/** The bulk bar's star: favourites library entries and indexed folder files directly; only unindexed files are added. */
export function favouriteRows(rows: ResourceRow[]): void {
  const ids: string[] = [];
  const unindexed: ResourceRow[] = [];
  for (const row of rows) {
    const key = rowLibraryId(row) || folderFavoriteKey(row);
    if (key) ids.push(key);
    else unindexed.push(row);
  }
  if (ids.length) setFavourites(ids, true);
  const added = unindexed.length ? addRowsToLibrary(unindexed, { favourite: true, quiet: true }) : 0;
  showNotification(
    added ? tr("library.addedToYourLibraryAnd") : tr("library.addedToFavourites"),
    rows.length === 1 ? rows[0].name : describeRows(rows),
  );
}

// ── Edit ───────────────────────────────────────────────────────────────────────

/** Opens the editor for a row: the library entry's, or the index's own name, category and tags for a file. */
export function editRow(row: ResourceRow, onSaved: () => void): void {
  void import("../../resourceBrowser.js").then(({ resourceBrowserModal }) => {
    const id = rowLibraryId(row);
    if (id) {
      resourceBrowserModal.openEditResource(id, row.resourceType);
      return;
    }
    const file = row.file;
    if (!file) return;
    resourceBrowserModal.openEditResourceValues({
      resourceId: "",
      resourceType: row.resourceType,
      name: row.name,
      category: row.category,
      tags: row.tags,
      folderPath: row.filePath,
      onSaveFolder: (values) => {
        sendLocalIndexEdit(file, values);
        onSaved();
      },
    });
  });
}

// ── Bulk: tags, category, blend ────────────────────────────────────────────────

/** The one "Tags…" dialog: what the rows carry, as pills to take off, and a box to add to all. */
export async function editRowsTags(rows: ResourceRow[], knownTags: string[]): Promise<boolean> {
  if (!rows.length) return false;
  const known = getAllLibraryTagSuggestions(knownTags);
  const result = await showSelectionTagsModal({
    subject: rows.length === 1 ? rows[0].name : describeRows(rows),
    total: rows.length,
    current: countTags(rows.map((row) => row.tags)),
    suggestions: known,
    suggested: suggestTagsForMany(
      rows.map((row) => ({ name: row.name, folder: row.filePath.split(/[\\/]/).slice(-2, -1)[0] ?? "", tags: row.tags })),
      known,
    ),
  });
  if (!result) return false;

  const change = { ...(result.add.length ? { addTags: result.add } : {}), ...(result.remove.length ? { removeTags: result.remove } : {}) };
  const entries = rows.filter((row) => rowLibraryId(row));
  const files = rows.filter((row) => !rowLibraryId(row) && row.origin === "file");
  if (entries.length) {
    postMessage({
      type: "batchUpdateLibraryResources",
      updates: entries.map((row) => ({ resourceType: row.resourceType, resourceId: rowLibraryId(row), ...change })),
    });
  }
  if (files.length) {
    postMessage({
      type: "batchUpdateLocalIndexEntries",
      updates: files.map((row) => ({ entryId: row.indexEntryId, filePath: row.filePath, resourceType: row.resourceType, ...change })),
    });
    // The listing held here follows, so the rows are right before the engine's next listing.
    const gone = new Set(result.remove.map((tag) => tag.toLowerCase()));
    for (const row of files) {
      if (!row.file) continue;
      const kept = row.tags.filter((tag) => !gone.has(tag.toLowerCase()));
      const have = new Set(kept.map((tag) => tag.toLowerCase()));
      row.file.tags = [...kept, ...result.add.filter((tag) => !have.has(tag.toLowerCase()))];
    }
  }
  const parts = [
    result.add.length ? tr("library.added", { tag: result.add.map((tag) => `"${tag}"`).join(", ") }) : "",
    result.remove.length ? `${tr("library.removed")} ${result.remove.map((tag) => `"${tag}"`).join(", ")}` : "",
  ].filter(Boolean);
  showNotification(tr("library.tagsUpdated"), tr("library.on2", { parts: parts.join("; "), count: rows.length === 1 ? rows[0].name : describeRows(rows) }));
  return true;
}

export async function setRowsCategory(rows: ResourceRow[], categories: string[]): Promise<boolean> {
  const entries = rows.filter((row) => row.origin === "library" && !row.builtIn);
  if (!entries.length) return false;
  const hasIr = entries.some((row) => row.resourceType === "ir");
  const hasModel = entries.some((row) => row.resourceType === "nam");
  const category = await showBulkCategoryModal({
    title: tr("common.setCategory"),
    description: tr("library.setTheCategoryOf", { entries: describeRows(entries) }),
    categories,
    irOnly: hasIr && !hasModel,
    hasMixedIrAndNam: hasIr && hasModel,
  });
  if (!category) return false;
  postMessage({
    type: "batchUpdateLibraryResources",
    updates: entries.map((row) => ({ resourceType: row.resourceType, resourceId: row.libraryId, category })),
  });
  showNotification(tr("library.categorySet"), tr("library.movedTo", { entries: describeRows(entries), category }));
  return true;
}

export function openBlendForResources(title: string, packKey: string, modelIds: string[]): void {
  if (modelIds.length < 2) return;
  const existing = packKey ? findBlendForToneGroup(uiState.blendLibrary ?? [], packKey, modelIds) : undefined;
  const blend: BlendDefinition = existing ?? {
    id: typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(16).slice(2)}`,
    name: title,
    category: "amp",
    models: modelIds,
    modelMappings: [],
    blendMode: "interpolate",
  };
  document.dispatchEvent(new CustomEvent<BlendEditorOpenDetail>(BLEND_EDITOR_OPEN_EVENT, { detail: { blend } }));
}

/** The models among `rows` that a blend can be made of: those in the library. */
export function blendableIds(rows: ResourceRow[]): string[] {
  return rows.filter((row) => row.resourceType === "nam").map(rowLibraryId).filter(Boolean);
}
