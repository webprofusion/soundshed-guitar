/**
 * Row interaction handlers and context menus for the consolidated Effect Resource Picker
 * (library and folder rows: click to preview in place, double click to confirm, details,
 * favourites, drag-start, and ⋯ / right-click menus).
 */

import { postMessage } from "../bridge.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import { openPopupMenu } from "../popupMenu.js";
import { dispatchResourceItemDragStart } from "../signalPath/resourceItemDragEvents.js";
import { uiState } from "../state.js";
import { lookUpOnTone3000 } from "../tone3000ContentHash.js";
import { tone3000ToneFromResource } from "../tone3000Shared.js";
import type { Tone3000Tone } from "../tone3000ApiTypes.js";
import { toggleTag, type ModelsFilter, type ModelsSourceGroup } from "../tonesPanel/models/model.js";
import type { LibraryResource } from "../types.js";
import { findResourceById } from "../utils.js";
import type { EditPopoverOptions } from "./editPopover.js";
import { normalizeFolderPath } from "./folderRoots.js";
import {
  folderFileLibraryMatch, folderFileTone3000Details, folderRowContext, getFolderFileTags, type FolderRowState,
} from "./folderRows.js";
import { buildFolderTransferPayload, sendLocalIndexEdit } from "./folderSuperpowers.js";
import { lookUpFolderFileOnTone3000 } from "./folderTone3000.js";
import { isDoubleClickExempt, isSecondClickOfDouble } from "./helpers.js";
import { copyLibraryResourcePath } from "./libraryDetails.js";
import { blendSourceNode, openBlendForResources, pressedPackBlend } from "./packBlend.js";
import type { PickerFolderState } from "./pickerFolderState.js";
import { folderFavoriteKey, resourceRowMenu, rowFromFolderFile, rowFromLibraryResource, type ResourceRowContext } from "./resourceRow.js";
import { copyPath, deleteRows, removeRowFromIndex, revealPath } from "./rowActions.js";
import type { FolderListingFile, ResourceBrowserOptions, ResourceType } from "./types.js";
import { tr } from "../i18n.js";

export interface PickerListActionsHost {
  getOptions(): ResourceBrowserOptions | null;
  getSourceGroup(): ModelsSourceGroup;
  getFilter(): ModelsFilter;
  setFilter(patch: Partial<ModelsFilter>): void;
  clearFilters(): void;
  addFolder(): void;
  openFolderPath(path: string, rootId?: string, restoreScroll?: boolean): void;
  activeFolderRootId(): string | undefined;
  folders: PickerFolderState;
  getSelectedResourceId(): string;
  setSelectedResourceId(id: string): void;
  previewLibraryResource(id: string): void;
  previewFolderFile(path: string): void;
  cancelTone3000Preview(): void;
  confirmSelection(): void;
  closeModal(): void;
  isResourceFavorite(id: string): boolean;
  setResourceFavorite(id: string, fav: boolean): void;
  openEditPopover(id: string, type: ResourceType): void;
  openEditPopoverForValues(options: EditPopoverOptions): void;
  resolveDefaultImportCategory(fallback: string): string;
  openTone3000Source(tone: Tone3000Tone, arch?: string, resource?: LibraryResource): void;
  updateSelectButtonState(): void;
  revealPack(key: string): void;
  toggleGroup(key: string, open: boolean): void;
  isExpanded(kind: "library" | "file", key: string): boolean;
  toggleExpandedLibraryItem(id: string): void;
  setExpandedLibraryItem(id: string | null): void;
  toggleExpandedFolderPath(path: string): void;
  libraryRowContext(): ResourceRowContext;
  buildFolderRowState(): FolderRowState;
  applyLibrarySelectionHighlight(): void;
  scrollSelectedLibraryItemIntoView(): void;
  draw(resetScroll?: boolean): void;
  reload(): void;
}

export async function handlePickerListClick(event: Event, host: PickerListActionsHost): Promise<void> {
  const target = event.target as HTMLElement | null;
  if (!target) return;
  const emptyAction = target.closest<HTMLElement>("[data-empty-action]")?.dataset.emptyAction;
  if (emptyAction === "clear") { host.clearFilters(); return; }
  if (emptyAction === "add-folder") { host.addFolder(); return; }

  const group = host.getSourceGroup();
  if (group === "library") {
    await handleLibraryClick(event, target, host);
  } else if (group === "folders") {
    await handleFolderClick(event, target, host);
  } else if (target.closest('[data-kind="file"], [data-kind="dir"], [data-kind="group"]')) {
    await handleFolderClick(event, target, host);
  } else {
    await handleLibraryClick(event, target, host);
  }
}

async function handleLibraryClick(event: Event, target: HTMLElement, host: PickerListActionsHost): Promise<void> {
  const options = host.getOptions();
  if (!options) return;

  const lookupBtn = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-lookup-btn");
  if (lookupBtn) {
    void lookUpOnTone3000(lookupBtn, options.resourceType, (matched) => {
      if (matched) {
        host.revealPack(`tone:${matched.toneId}`);
        host.setSelectedResourceId(matched.resourceId);
        host.setExpandedLibraryItem(matched.resourceId);
        host.draw(false);
        host.scrollSelectedLibraryItemIntoView();
        return;
      }
      host.draw(false);
    });
    return;
  }

  const toneBtn = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-btn");
  if (toneBtn) {
    const res = findResourceById(uiState.resourceLibrary[options.resourceType] ?? [], toneBtn.dataset.resourceId ?? "");
    const tone = tone3000ToneFromResource(res);
    if (tone && isFeatureEnabled(Features.OnlineTones)) {
      host.openTone3000Source(tone, res?.metadata?.architectureVersion, res);
    }
    return;
  }

  const packBlend = pressedPackBlend(target);
  if (packBlend) {
    // Read before closing, which forgets what the picker was opened for.
    const sourceNode = blendSourceNode(options.nodeId);
    host.closeModal();
    openBlendForResources(packBlend.title, packBlend.packKey, packBlend.modelIds, sourceNode);
    return;
  }

  const rowAction = target.closest<HTMLElement>("[data-row-action]");
  const rowId = rowAction?.closest<HTMLElement>(".resource-browser-item-row")?.dataset.resourceId ?? "";
  if (rowAction && rowAction.dataset.rowAction !== "listen") {
    if (!rowId) return;
    const action = rowAction.dataset.rowAction;
    if (action === "favourite") {
      const res = findResourceById(uiState.resourceLibrary[options.resourceType] ?? [], rowId);
      const contentHash = (res?.metadata?.contentHash ?? "").trim();
      const idxKey = contentHash ? `idx:${contentHash}` : "";
      const wasFav = host.isResourceFavorite(rowId) || Boolean(idxKey && host.isResourceFavorite(idxKey));
      if (wasFav) {
        if (host.isResourceFavorite(rowId)) host.setResourceFavorite(rowId, false);
        if (idxKey && host.isResourceFavorite(idxKey)) host.setResourceFavorite(idxKey, false);
      } else {
        host.setResourceFavorite(rowId, true);
      }
      host.draw(false);
    } else if (action === "menu") {
      void openLibraryRowMenu(rowId, rowAction, undefined, host);
    }
    return;
  }

  const creatorBtn = target.closest<HTMLElement>("[data-filter-creator]");
  if (creatorBtn) {
    const creator = creatorBtn.dataset.filterCreator ?? "";
    host.setFilter(host.getSourceGroup() === "library" ? { creator } : { query: creator });
    return;
  }
  const tagBtn = target.closest<HTMLElement>("[data-filter-tag]");
  if (tagBtn?.dataset.filterTag) {
    host.setFilter({ tags: toggleTag(host.getFilter().tags, tagBtn.dataset.filterTag) });
    return;
  }
  const jumpBtn = target.closest<HTMLElement>("[data-jump-folder]");
  if (jumpBtn?.dataset.jumpFolder) { host.openFolderPath(jumpBtn.dataset.jumpFolder); return; }
  const revealBtn = target.closest<HTMLButtonElement>(".resource-browser-reveal-path-btn");
  if (revealBtn?.dataset.path) { revealPath(revealBtn.dataset.path); return; }
  const changePathBtn = target.closest<HTMLButtonElement>(".resource-browser-change-path-btn");
  if (changePathBtn?.dataset.resourceId) {
    postMessage({ type: "browseLibraryResourcePath", resourceType: options.resourceType, resourceId: changePathBtn.dataset.resourceId });
    return;
  }
  const copyBtn = target.closest<HTMLButtonElement>(".resource-browser-local-path-copy-btn, .resource-browser-item-copy-path");
  if (copyBtn?.dataset.resourceId) {
    void copyLibraryResourcePath(uiState.resourceLibrary[options.resourceType] ?? [], copyBtn.dataset.resourceId);
    return;
  }

  const item = target.closest<HTMLElement>(".resource-browser-item");
  if (!item || isSecondClickOfDouble(event)) return;
  const resourceId = item.dataset.resourceId ?? "";
  if (!resourceId || item.closest(".is-unavailable") || target.closest(".resource-browser-item-details-panel")) return;
  host.cancelTone3000Preview();
  host.folders.selectedFolderPath = "";
  host.setSelectedResourceId(resourceId);
  host.applyLibrarySelectionHighlight();
  host.updateSelectButtonState();
  host.previewLibraryResource(resourceId);
}

async function handleFolderClick(event: Event, target: HTMLElement, host: PickerListActionsHost): Promise<void> {
  const options = host.getOptions();
  if (!options) return;

  const dirEntry = target.closest<HTMLElement>('[data-kind="dir"]');
  if (dirEntry?.dataset.path) {
    const here = host.folders.folderListing?.path || host.folders.folderCurrentPath;
    if (here) host.folders.lastVisitedChildByParent.set(normalizeFolderPath(here), normalizeFolderPath(dirEntry.dataset.path));
    host.openFolderPath(dirEntry.dataset.path, host.activeFolderRootId(), false);
    return;
  }

  const groupHeader = target.closest<HTMLElement>('[data-kind="group"]');
  if (groupHeader?.dataset.groupKey) {
    host.toggleGroup(groupHeader.dataset.groupKey, !groupHeader.classList.contains("is-open"));
    host.draw(false);
    return;
  }

  const fileEntry = target.closest<HTMLElement>('[data-kind="file"]');
  const path = fileEntry?.dataset.path ?? "";
  const file = path ? host.folders.findFileByPath(path) : undefined;
  if (!fileEntry || !path || !file) return;

  const lookupBtn = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-lookup-btn");
  if (lookupBtn) { void lookUpFolderFileOnTone3000(lookupBtn, file, () => host.draw(false)); return; }
  const tagBtn = target.closest<HTMLElement>("[data-filter-tag]");
  if (tagBtn?.dataset.filterTag) {
    host.setFilter({ tags: toggleTag(host.getFilter().tags, tagBtn.dataset.filterTag) });
    return;
  }
  const jumpBtn = target.closest<HTMLElement>("[data-jump-folder]");
  if (jumpBtn?.dataset.jumpFolder) { host.openFolderPath(jumpBtn.dataset.jumpFolder); return; }
  const revealBtn = target.closest<HTMLButtonElement>(".resource-browser-reveal-path-btn");
  if (revealBtn?.dataset.path) { revealPath(revealBtn.dataset.path); return; }
  const copyBtn = target.closest<HTMLButtonElement>(".resource-browser-local-path-copy-btn");
  if (copyBtn) { void copyPath(path); return; }

  const rowAction = target.closest<HTMLElement>("[data-row-action]");
  if (rowAction && rowAction.dataset.rowAction !== "listen") {
    const action = rowAction.dataset.rowAction;
    if (action === "add") {
      postMessage(host.folders.buildFolderImportPayload(path, file.resourceType));
      file.alreadyInLibrary = true;
      showNotification(tr("library.addedToLibrary"), host.folders.folderFileDisplayName(path));
      host.draw(false);
    } else if (action === "favourite") {
      toggleFolderFavourite(path, file.resourceType, host);
    } else if (action === "menu") {
      void openFolderRowMenu(file, rowAction, undefined, host);
    }
    return;
  }

  if (isSecondClickOfDouble(event) || file.resourceType !== options.resourceType
    || fileEntry.dataset.unavailable === "true" || target.closest(".resource-browser-item-details-panel")) {
    return;
  }
  host.previewFolderFile(path);
}

function toggleFolderFavourite(path: string, resourceType: ResourceType, host: PickerListActionsHost): void {
  const file = host.folders.findFileByPath(path);
  const match = file ? folderFileLibraryMatch(file) : { inLibrary: false, id: "" };
  const idxKey = file ? folderFavoriteKey(file) : "";
  const libFav = Boolean(match.inLibrary && match.id) && host.isResourceFavorite(match.id);
  const idxFav = Boolean(idxKey) && host.isResourceFavorite(idxKey);
  const fav = libFav || idxFav;
  if (fav) {
    if (libFav) host.setResourceFavorite(match.id, false);
    if (idxFav) host.setResourceFavorite(idxKey, false);
    showNotification(tr("library.removedFromFavourites"), host.folders.folderFileDisplayName(path));
  } else if (match.inLibrary && match.id) {
    host.setResourceFavorite(match.id, true);
    showNotification(tr("library.addedToFavourites"), host.folders.folderFileDisplayName(path));
  } else if (idxKey) {
    host.setResourceFavorite(idxKey, true);
    showNotification(tr("library.addedToFavourites"), host.folders.folderFileDisplayName(path));
  } else {
    host.folders.pendingFolderFavoritePaths.add(path.replace(/\\/g, "/").toLowerCase());
    postMessage(host.folders.buildFolderImportPayload(path, resourceType));
    showNotification(tr("library.addedToYourLibraryAnd"), host.folders.folderFileDisplayName(path));
    if (file) file.alreadyInLibrary = true;
  }
  if (host.getFilter().favouritesOnly && host.getSourceGroup() !== "library") host.reload();
  else host.draw(false);
}

export function handlePickerListDoubleClick(event: Event, host: PickerListActionsHost): void {
  const target = event.target as HTMLElement | null;
  const options = host.getOptions();
  if (!target || !options || isDoubleClickExempt(target) || target.closest(".is-unavailable")) return;

  const group = host.getSourceGroup();
  const isFileRow = Boolean(target.closest('[data-kind="file"]'));
  if (group === "library" || (group === "all" && !isFileRow)) {
    const item = target.closest<HTMLElement>(".resource-browser-item");
    const resourceId = item?.dataset.resourceId ?? host.getSelectedResourceId();
    if (!resourceId) return;
    host.folders.selectedFolderPath = "";
    host.setSelectedResourceId(resourceId);
    host.confirmSelection();
    return;
  }

  if (target.closest('[data-kind="dir"], [data-kind="group"]')) return;
  const path = target.closest<HTMLElement>('[data-kind="file"]')?.dataset.path ?? host.folders.selectedFolderPath;
  if (!path) return;
  const file = host.folders.findFileByPath(path);
  if (!file || file.resourceType !== options.resourceType) return;
  host.setSelectedResourceId("");
  host.folders.selectedFolderPath = path;
  host.folders.confirmFolderSelection(path);
}

export function handlePickerListContextMenu(event: MouseEvent, host: PickerListActionsHost): void {
  const target = event.target as Element | null;
  if (!target) return;
  const group = host.getSourceGroup();
  const libRow = target.closest<HTMLElement>(".resource-browser-item-row[data-resource-id]");
  if (group === "library" || (group === "all" && libRow)) {
    const id = libRow?.dataset.resourceId ?? "";
    if (!id) return;
    event.preventDefault();
    void openLibraryRowMenu(id, null, { x: event.clientX, y: event.clientY }, host);
    return;
  }
  const path = target.closest<HTMLElement>('[data-kind="file"][data-path]')?.dataset.path ?? "";
  const file = path ? host.folders.findFileByPath(path) : undefined;
  if (!file) return;
  event.preventDefault();
  void openFolderRowMenu(file, null, { x: event.clientX, y: event.clientY }, host);
}

export function handlePickerListPointerDown(event: PointerEvent, host: PickerListActionsHost): void {
  const group = host.getSourceGroup();
  if ((group !== "folders" && group !== "all") || event.button !== 0) return;
  const target = event.target as Element | null;
  if (!target || target.closest("button, a, input, select")) return;
  const fileEntry = target.closest<HTMLElement>('[data-kind="file"]');
  const path = fileEntry?.dataset.path ?? "";
  const file = path ? host.folders.findFileByPath(path) : undefined;
  if (!fileEntry || !file || fileEntry.dataset.unavailable === "true") return;
  const payload = buildFolderTransferPayload(
    file,
    host.folders.folderFileDisplayName(file.path),
    host.resolveDefaultImportCategory(file.category ?? ""),
    folderFileTone3000Details(file, host.buildFolderRowState()),
  );
  dispatchResourceItemDragStart({ source: fileEntry, pointerEvent: event, payload });
}

async function openLibraryRowMenu(
  resourceId: string,
  anchor: HTMLElement | null,
  point: { x: number; y: number } | undefined,
  host: PickerListActionsHost,
): Promise<void> {
  const type = host.getOptions()?.resourceType;
  const res = type ? findResourceById(uiState.resourceLibrary[type] ?? [], resourceId) : undefined;
  if (!type || !res) return;
  const row = rowFromLibraryResource(res, type, host.libraryRowContext());
  const items = resourceRowMenu(row, host.isExpanded("library", resourceId));
  const choice = await openPopupMenu({ label: tr("library.actionsFor", { name: row.name }), anchor, point, alignEnd: true, items });
  if (choice === "details") {
    host.toggleExpandedLibraryItem(resourceId);
    host.draw(false);
  } else if (choice === "edit") host.openEditPopover(resourceId, type);
  else if (choice === "reveal") revealPath(row.filePath);
  else if (choice === "copyPath") await copyPath(row.filePath);
  else if (choice === "delete") await deleteRows([row], () => host.closeModal());
}

async function openFolderRowMenu(
  file: FolderListingFile,
  anchor: HTMLElement | null,
  point: { x: number; y: number } | undefined,
  host: PickerListActionsHost,
): Promise<void> {
  const row = rowFromFolderFile(file, folderRowContext(host.buildFolderRowState()));
  const items = resourceRowMenu(row, host.isExpanded("file", file.path));
  const choice = await openPopupMenu({ label: tr("library.actionsFor", { name: row.name }), anchor, point, alignEnd: true, items });
  if (choice === "details") {
    host.toggleExpandedFolderPath(file.path);
    host.draw(false);
  } else if (choice === "edit") {
    const match = folderFileLibraryMatch(file);
    if (match.inLibrary && match.id) {
      host.openEditPopover(match.id, file.resourceType);
    } else {
      host.openEditPopoverForValues({
        resourceId: "",
        resourceType: file.resourceType,
        folderPath: file.path,
        name: host.folders.folderFileDisplayName(file.path),
        category: file.category ?? "",
        tags: getFolderFileTags(file),
        onSaveFolder: (values) => {
          sendLocalIndexEdit(file, values);
          host.draw(false);
        },
      });
    }
  } else if (choice === "add") {
    postMessage(host.folders.buildFolderImportPayload(file.path, file.resourceType));
    file.alreadyInLibrary = true;
    showNotification(tr("library.addedToLibrary"), host.folders.folderFileDisplayName(file.path));
    host.draw(false);
  } else if (choice === "reveal") {
    revealPath(file.path);
  } else if (choice === "copyPath") {
    await copyPath(file.path);
  } else if (choice === "removeFromIndex") {
    if (await removeRowFromIndex(row)) host.reload();
  }
}
