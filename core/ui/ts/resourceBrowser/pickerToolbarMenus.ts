/**
 * Toolbar and rail popovers/menus for the consolidated Effect Resource Picker:
 * Source menu, Category (Kind) menu, Tags popover, Sort menu, Filters popover,
 * Tools menu, and saved-folder context menu.
 */

import { updateAppSetting } from "../appSettingsStore.js";
import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { openPopupMenu, type PopupMenuItem } from "../popupMenu.js";
import { uiState } from "../state.js";
import {
  kindMenuItems, parseSourceKey, SORT_LABELS, sortsFor, toggleTag, type KindOption, type ModelsFilter,
  type ModelsSort, type ModelsSource,
} from "../tonesPanel/models/model.js";
import { openFiltersPopover, openTagsPopover } from "../tonesPanel/models/popovers.js";
import { ADD_FILE_MENU_ID, ADD_FOLDER_MENU_ID, railMenuItems } from "../tonesPanel/models/view.js";
import { readSavedLibraryFilters, writeSavedLibraryFilters } from "../tonesPanel/savedFilters.js";
import type { ResourceType } from "./types.js";
import { getFolderRoots, removeFolderRoot } from "./folderRoots.js";
import { FOLDER_LOOKUP_BATCH, isFolderLookupRunning, lookUpFolderFiles, needsFolderLookup } from "./folderTone3000.js";
import { isPackGroupingEnabled } from "./libraryPacks.js";
import { openResourceLibraryTagManager } from "./libraryTagActions.js";
import { localIndexStatus } from "./localIndexStore.js";
import { pickerRailModel, pickerTagCounts } from "./pickerLibraryModel.js";
import { confirmRemoveFolder, revealPath } from "./rowActions.js";
import { LIBRARY_GROUP_PACKS_SETTING } from "./settings.js";
import type { FolderListingFile, ResourceBrowserOptions } from "./types.js";
import { tr } from "../i18n.js";

export interface PickerMenusHost {
  getOptions(): ResourceBrowserOptions | null;
  getSource(): ModelsSource;
  setSource(source: ModelsSource): void;
  getFilter(): ModelsFilter;
  effectiveFilter(): ModelsFilter;
  setFilter(patch: Partial<ModelsFilter>): void;
  clearFilters(): void;
  getKindOptions(): KindOption[];
  getListedFolderFiles(): FolderListingFile[];
  offlineFolders: Set<string>;
  addFolder(): void;
  browseForFile(): void;
  draw(resetScroll?: boolean): void;
}

export async function deletePickerSavedFilter(name: string, host: PickerMenusHost): Promise<void> {
  if (!(await showConfirm(tr("library.deleteTheSavedFilter", { name }), tr("library.deleteSavedFilter"), { ok: tr("common.delete"), danger: true }))) return;
  writeSavedLibraryFilters(readSavedLibraryFilters().filter((saved) => saved.name !== name));
  const source = host.getSource();
  if (source.group === "library" && source.id === "saved" && source.name === name) {
    host.setSource({ group: "library", id: "all" });
  } else {
    host.draw(false);
  }
}

export async function openPickerFolderMenu(
  rootId: string,
  anchor: HTMLElement | null,
  point: { x: number; y: number } | undefined,
  host: PickerMenusHost,
): Promise<void> {
  const folder = getFolderRoots().find((r) => r.id === rootId);
  if (!folder) return;
  const status = localIndexStatus();
  const choice = await openPopupMenu({
    label: tr("library.actionsFor", { name: folder.label }),
    anchor,
    point,
    items: [
      status.maintenanceAvailable === false
        ? { id: "", label: tr("library.foldersAreScannedByThe"), note: true }
        : { id: "rescan", label: status.running ? tr("common.scanning") : tr("common.rescan"), disabled: Boolean(status.running) },
      { id: "reveal", label: tr("library.showInFileManager") },
      { id: "remove", label: tr("library.removeFromList"), separator: true, danger: true },
    ],
  });
  if (choice === "rescan") {
    postMessage({ type: "reindexLocalFolders", roots: getFolderRoots().map((r) => ({ id: r.id, path: r.path })) });
  } else if (choice === "reveal") {
    revealPath(folder.path);
  } else if (choice === "remove") {
    if (!(await confirmRemoveFolder(folder.label))) return;
    removeFolderRoot(rootId);
    host.offlineFolders.delete(rootId);
    const source = host.getSource();
    if (source.group === "folders" && source.id === "root" && source.rootId === rootId) {
      host.setSource({ group: "folders", id: "all" });
    } else {
      host.draw(false);
    }
  }
}

export async function openPickerSourceMenu(anchor: HTMLElement, host: PickerMenusHost): Promise<void> {
  const options = host.getOptions();
  if (!options) return;
  const choice = await openPopupMenu({
    label: tr("library.whereToLook"),
    anchor,
    items: railMenuItems(pickerRailModel(options.resourceType, host.getSource(), host.offlineFolders, Boolean(options.nodeId))),
  });
  if (choice === ADD_FILE_MENU_ID) { host.browseForFile(); return; }
  if (choice === ADD_FOLDER_MENU_ID) { host.addFolder(); return; }
  const source = parseSourceKey(choice);
  if (source) host.setSource(source);
}

export async function openPickerKindMenu(anchor: HTMLElement, host: PickerMenusHost): Promise<void> {
  const options = host.getKindOptions();
  const choice = await openPopupMenu({ label: tr("common.category"), anchor, items: kindMenuItems(options, host.getFilter()) });
  const picked = choice === null ? undefined : options[Number(choice)];
  if (picked) host.setFilter({ category: picked.category });
}

export function openPickerTagsMenu(anchor: HTMLElement, host: PickerMenusHost): void {
  const options = host.getOptions();
  if (!options) return;
  openTagsPopover(anchor, {
    tags: () => {
      const filterTags = host.getFilter().tags;
      const active = new Set(filterTags.map((t) => t.toLowerCase()));
      const known = pickerTagCounts(options.resourceType).map((entry) => ({ ...entry, active: active.has(entry.tag.toLowerCase()) }));
      const listed = new Set(known.map((entry) => entry.tag.toLowerCase()));
      const stray = filterTags.filter((tag) => !listed.has(tag.toLowerCase())).map((tag) => ({ tag, count: 0, active: true }));
      return [...stray, ...known];
    },
    toggle: (tag) => host.setFilter({ tags: toggleTag(host.getFilter().tags, tag) }),
    manage: () => openPickerTagManager(host),
  });
}

export async function openPickerSortMenu(anchor: HTMLElement, host: PickerMenusHost): Promise<void> {
  const sorts = sortsFor(host.getSource().group);
  const choice = await openPopupMenu({
    label: tr("common.sort"),
    anchor,
    items: sorts.map((sort) => ({ id: sort, label: SORT_LABELS[sort], radio: true, checked: host.getFilter().sort === sort })),
  });
  if (choice && sorts.includes(choice as ModelsSort)) host.setFilter({ sort: choice as ModelsSort });
}

export function openPickerFiltersMenu(anchor: HTMLElement, host: PickerMenusHost): void {
  openFiltersPopover(anchor, {
    filter: () => host.effectiveFilter(),
    group: () => host.getSource().group,
    groupPacks: isPackGroupingEnabled,
    showSave: false,
    canSave: () => false,
    change: (patch) => host.setFilter(patch),
    setGroupPacks: (on) => { updateAppSetting(LIBRARY_GROUP_PACKS_SETTING, on); host.draw(false); },
    save: () => {},
    reset: () => host.clearFilters(),
  });
}

export async function openPickerToolsMenu(anchor: HTMLElement, host: PickerMenusHost): Promise<void> {
  const options = host.getOptions();
  if (!options) return;
  const status = localIndexStatus();
  const items: PopupMenuItem[] = [];
  if (status.maintenanceAvailable === false) {
    items.push({ id: "", label: tr("library.foldersAreScannedByThe"), note: true });
  } else {
    items.push({ id: "rescan", label: status.running ? tr("common.scanning") : tr("library.rescanFolders"), disabled: Boolean(status.running) });
  }
  const pendingIdentify = (host.getSource().group === "folders" || host.getSource().group === "all") && isFeatureEnabled(Features.OnlineTones)
    ? host.getListedFolderFiles().filter((file) => needsFolderLookup(file))
    : [];
  if (pendingIdentify.length > 0) {
    const batch = Math.min(pendingIdentify.length, FOLDER_LOOKUP_BATCH);
    const label = pendingIdentify.length > batch
      ? tr("library.identifyOnTone3000NextOf", { batch, count: pendingIdentify.length })
      : tr("library.identifyOnTone30002", { count: pendingIdentify.length });
    items.push({ id: "identify", label, disabled: isFolderLookupRunning() });
  }
  items.push({ id: "manage-tags", label: tr("common.manageTags"), separator: items.length > 0 });
  const choice = await openPopupMenu({ label: tr("common.tools"), anchor, alignEnd: true, items });
  if (choice === "rescan") {
    postMessage({ type: "reindexLocalFolders", roots: getFolderRoots().map((r) => ({ id: r.id, path: r.path })) });
  } else if (choice === "identify") {
    void lookUpFolderFiles(pendingIdentify, () => host.draw(false));
  } else if (choice === "manage-tags") {
    openPickerTagManager(host);
  }
}

export function openPickerTagManager(host: PickerMenusHost): void {
  const options = host.getOptions();
  if (!options) return;
  const active = new Set(host.getFilter().tags);
  openResourceLibraryTagManager({
    getScopedResources: () => uiState.resourceLibrary[options.resourceType] ?? [],
    getTagCounts: () => pickerTagCounts(options.resourceType),
    activeTags: active,
    onFiltersChanged: () => host.setFilter({ tags: Array.from(active) }),
  });
}
/** What the button that takes the selection says. */
export function useResourceLabel(type: ResourceType | undefined): string {
  return type === "ir" ? tr("common.useThisIr") : tr("common.useThisModel");
}
