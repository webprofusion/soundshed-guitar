/**
 * The markup around the Models & IRs list: the rail (and the menu it folds into), the chips row,
 * the path row's problem chips, the docked bulk bar and the empty states. Each is drawn from a
 * plain description, so the page decides and this only writes.
 */

import { htmlAttrs, htmlTag, htmlText } from "../../htmlBuild.js";
import type { PopupMenuItem } from "../../popupMenu.js";
import { collectionKey, sameSource, sourceKey, type FilterChip, type ModelsSource } from "./model.js";
import { favouriteIcon } from "../../uiIcon.js";
import { tr, trHtml } from "../../i18n.js";

const count = (value: number): string => value.toLocaleString("en-GB");

export interface RailFolder {
  id: string;
  label: string;
  path: string;
  /** Its drive or folder could not be reached. */
  offline: boolean;
}

/** Something the player has made here, listed by a page of its own beside the files. */
export interface RailCollection {
  id: string;
  label: string;
}

export interface RailModel {
  /** The library group shows only with the Resource Library feature on. */
  library: boolean;
  /** Whether the Library section offers "+ Add file…" to open and import a file from disk. */
  canAddFile?: boolean;
  /** Combined deduplicated count across Library and Indexed Folders (null when unknown). */
  allCount?: number | null;
  libraryCount: number;
  favouriteCount: number;
  savedFilters: string[];
  /** Files in the index, or null when it has not said yet. */
  indexCount: number | null;
  folders: RailFolder[];
  /** Only on the page: the picker chooses files. */
  collections?: RailCollection[];
  /** The source on show, or a collection's id. */
  active: ModelsSource | string;
}

const isOn = (source: ModelsSource, active: ModelsSource | string): boolean => typeof active !== "string" && sameSource(source, active);

function railButton(source: ModelsSource, active: ModelsSource | string, label: string, tail: string, title = ""): string {
  const on = isOn(source, active);
  return htmlTag("button", {
    class: "models-rail-btn",
    type: "button",
    "data-source": sourceKey(source),
    "aria-pressed": String(on),
    title: title || undefined,
  }, `<span class="models-rail-name">${htmlText(label)}</span>${tail}`);
}

function railRow(source: ModelsSource, active: ModelsSource | string, inner: string): string {
  return `<div class="models-rail-row${isOn(source, active) ? " is-active" : ""}">${inner}</div>`;
}

const railCount = (value: number | null): string => (value === null ? "" : `<span class="models-rail-count">${count(value)}</span>`);

export function renderRail(model: RailModel): string {
  const parts: string[] = [];
  if (model.library) {
    const combined: ModelsSource = { group: "all", id: "all" };
    const all: ModelsSource = { group: "library", id: "all" };
    const favourites: ModelsSource = { group: "library", id: "favourites" };
    parts.push(railRow(combined, model.active, railButton(combined, model.active, tr("common.all"), railCount(model.allCount ?? null), tr("library.everythingInYourLibraryAnd"))));
    parts.push(`<div class="models-rail-heading">${trHtml("common.library")}</div>`);
    parts.push(railRow(all, model.active, railButton(all, model.active, tr("common.allLibrary"), railCount(model.libraryCount))));
    parts.push(railRow(favourites, model.active, railButton(favourites, model.active, tr("common.favourites"), railCount(model.favouriteCount))));
    for (const name of model.savedFilters) {
      const source: ModelsSource = { group: "library", id: "saved", name };
      const remove = htmlTag("button", {
        class: "models-rail-side",
        type: "button",
        "data-delete-filter": name,
        title: tr("library.deleteThisSavedFilter"),
        "aria-label": tr("library.deleteTheSavedFilter2", { name }),
      }, "✕");
      parts.push(railRow(source, model.active, railButton(source, model.active, name, "", tr("library.savedFilter")) + remove));
    }
    if (model.canAddFile) {
      parts.push(`<div class="models-rail-row"><button class="models-rail-btn models-rail-add" type="button" data-add-file title="${trHtml("library.addAFileFromDisk")}">${trHtml("library.addFile")}</button></div>`);
    }
  }
  const everywhere: ModelsSource = { group: "folders", id: "all" };
  parts.push(`<div class="models-rail-heading">${trHtml("common.folders")}</div>`);
  parts.push(railRow(everywhere, model.active, railButton(everywhere, model.active, tr("common.allFolders"), railCount(model.indexCount))));
  for (const folder of model.folders) {
    const source: ModelsSource = { group: "folders", id: "root", rootId: folder.id };
    const mark = folder.offline ? `<span class="models-rail-mark" title="${trHtml("library.driveNotConnected")}" aria-label="${trHtml("library.driveNotConnected")}">⚠</span>` : "";
    const menu = htmlTag("button", {
      class: "models-rail-side",
      type: "button",
      "data-folder-menu": folder.id,
      title: tr("library.folderActions"),
      "aria-label": tr("library.actionsForTheFolder", { label: folder.label }),
      "aria-haspopup": "menu",
      "aria-expanded": "false",
    }, "⋯");
    parts.push(railRow(source, model.active, railButton(source, model.active, folder.label, mark, folder.path) + menu));
  }
  parts.push(`<div class="models-rail-row"><button class="models-rail-btn models-rail-add" type="button" data-add-folder>${trHtml("library.addFolder")}</button></div>`);
  const collections = model.collections ?? [];
  if (collections.length) parts.push(`<div class="models-rail-heading">${trHtml("settings.collections")}</div>`);
  for (const { id, label } of collections) {
    const on = id === model.active;
    const button = htmlTag("button", { class: "models-rail-btn", type: "button", "data-source": collectionKey(id), "aria-pressed": String(on) },
      `<span class="models-rail-name">${htmlText(label)}</span>`);
    parts.push(`<div class="models-rail-row${on ? " is-active" : ""}">${button}</div>`);
  }
  return parts.join("");
}

/** What the folded rail's button says: the current source. */
export function sourceLabel(model: RailModel): string {
  const source = model.active;
  if (typeof source === "string") return model.collections?.find((entry) => entry.id === source)?.label ?? "";
  if (source.group === "all") return tr("common.all");
  if (source.group === "library") {
    return source.id === "saved" ? source.name : source.id === "favourites" ? tr("common.favourites") : tr("common.library");
  }
  if (source.id === "all") return tr("common.allFolders");
  return model.folders.find((folder) => folder.id === source.rootId)?.label ?? tr("common.folder");
}

export const ADD_FILE_MENU_ID = "add-file";
export const ADD_FOLDER_MENU_ID = "add-folder";

/** The rail as a menu, for the compact layout: top-level All, then Library and Folders. */
export function railMenuItems(model: RailModel): PopupMenuItem[] {
  const items: PopupMenuItem[] = [];
  const entry = (source: ModelsSource, label: string, hint?: string): PopupMenuItem => ({
    id: sourceKey(source),
    label,
    hint,
    radio: true,
    checked: isOn(source, model.active),
  });
  if (model.library) {
    items.push(entry({ group: "all", id: "all" }, tr("common.all"), model.allCount == null ? undefined : count(model.allCount)));
    items.push({ id: "", label: tr("common.library"), note: true, separator: true });
    items.push(entry({ group: "library", id: "all" }, tr("common.allLibrary"), count(model.libraryCount)));
    items.push(entry({ group: "library", id: "favourites" }, tr("common.favourites"), count(model.favouriteCount)));
    for (const name of model.savedFilters) items.push(entry({ group: "library", id: "saved", name }, name));
    if (model.canAddFile) items.push({ id: ADD_FILE_MENU_ID, label: tr("common.addFile") });
  }
  items.push({ id: "", label: tr("common.folders"), note: true, separator: items.length > 0 });
  items.push(entry({ group: "folders", id: "all" }, tr("common.allFolders"), model.indexCount === null ? undefined : count(model.indexCount)));
  for (const folder of model.folders) {
    items.push(entry({ group: "folders", id: "root", rootId: folder.id }, folder.label, folder.offline ? tr("library.driveNotConnected") : undefined));
  }
  const collections = model.collections ?? [];
  if (collections.length) items.push({ id: "", label: tr("settings.collections"), note: true, separator: true });
  for (const { id, label } of collections) items.push({ id: collectionKey(id), label, radio: true, checked: id === model.active });
  items.push({ id: ADD_FOLDER_MENU_ID, label: tr("common.addFolder"), separator: true });
  return items;
}

export function renderChips(chips: FilterChip[]): string {
  if (!chips.length) return "";
  const parts = chips.map((chip) => {
    const remove = htmlTag("button", {
      class: "models-chip-remove",
      type: "button",
      "data-chip": chip.id,
      title: tr("library.removeThisFilter"),
      "aria-label": tr("library.removeTheFilter", { label: chip.label }),
    }, "✕");
    return `<span class="models-chip"><span class="models-chip-label">${htmlText(chip.label)}</span>${remove}</span>`;
  });
  parts.push(`<button class="models-link-btn" type="button" data-chip="all">${trHtml("common.clearAll")}</button>`);
  return parts.join("");
}

/** The path row's right end: chips that are there only when something is wrong. */
export function renderProblems(notFound: number, offline: number, active: "not-found" | "offline" | ""): string {
  const chip = (id: "not-found" | "offline", label: string, title: string): string => htmlTag("button", {
    class: "models-problem",
    type: "button",
    "data-problem": id,
    "aria-pressed": String(active === id),
    title,
  }, htmlText(`⚠ ${label}`));
  return [
    notFound > 0 ? chip("not-found", tr("library.notFound3", { count: count(notFound) }), tr("library.showTheEntriesWhoseFile")) : "",
    offline > 0 ? chip("offline", tr("library.driveNotConnected"), tr("library.showTheEntriesOnA")) : "",
  ].join("");
}

export interface BulkModel {
  selected: number;
  /** How many rows are listed, for "Select all M". */
  listed: number;
  /** Library entries among the selection that can be given a category. */
  categorisable: number;
  /** Files among the selection that are not in the library yet. */
  toAdd: number;
  /** Files Tone3000 has not been asked about, and how many one go looks up; 0 with the feature off. */
  toIdentify: number;
  identifyBatch: number;
  /** Models a blend can be made of (two or more shows the button). */
  blendable: number;
  /** Library entries that Delete would act on. */
  deletable: number;
}

export function renderBulkBar(model: BulkModel): string {
  const button = (action: string, label: string, title = "", className = "btn btn-secondary", icon = ""): string =>
    htmlTag("button", { class: className, type: "button", "data-bulk": action, title: title || undefined }, icon + htmlText(label));
  const identify = model.toIdentify > model.identifyBatch
    ? tr("library.identifyOnTone3000Of", { identifyBatch: model.identifyBatch, toIdentify: count(model.toIdentify) })
    : tr("library.identifyOnTone30002", { count: model.toIdentify });
  return [
    `<span class="models-bulk-count">${trHtml("library.selected3", { selected: count(model.selected) })}</span>`,
    model.selected < model.listed ? button("all", tr("library.selectAll", { listed: count(model.listed) }), "", "models-link-btn") : "",
    `<span class="models-bulk-spacer"></span>`,
    button("tags", tr("library.tags"), tr("library.addOrRemoveTagsOn")),
    model.categorisable ? button("category", tr("library.setCategory")) : "",
    button("favourite", tr("common.favourite"), model.toAdd ? tr("library.filesThatAreNotIn") : "", "btn btn-secondary models-bulk-fav", favouriteIcon(true, 12)),
    model.toAdd ? button("add", tr("library.addToLibrary3", { toAdd: count(model.toAdd) })) : "",
    model.toIdentify ? button("identify", identify, tr("library.looksEachFileUpOn")) : "",
    model.blendable >= 2 ? button("blend", tr("library.createBlend2")) : "",
    model.deletable ? button("delete", tr("common.delete3")) : "",
    button("clear", tr("common.clear")),
  ].join("");
}

export type EmptyState = "loading" | "library-empty" | "no-match" | "folder-empty" | "no-folders" | "index-empty" | "error";

export function renderEmpty(state: EmptyState, message = ""): string {
  const action = (id: string, label: string): string => `<button${htmlAttrs({ class: "btn btn-secondary", type: "button", "data-empty-action": id })}>${htmlText(label)}</button>`;
  const body = ((): string => {
    switch (state) {
      case "loading":
        return `<p>${trHtml("common.loading")}</p>`;
      case "library-empty":
        return `<p>${trHtml("library.nothingInYourLibraryYetAdd")}</p>`;
      case "no-match":
        return `<p>${trHtml("library.nothingMatches")}</p>${action("clear", tr("library.clearFilters2"))}`;
      case "folder-empty":
        return `<p>${trHtml("library.thisFolderHasNoModels")}</p>`;
      case "no-folders":
        return `<p>${trHtml("library.noFoldersYetAddOne")}</p>${action("add-folder", tr("common.addFolder"))}`;
      case "index-empty":
        return `<p>${trHtml("library.nothingHasBeenFoundIn")}</p>`;
      default:
        return `<p>${htmlText(message || tr("library.thisFolderCouldNotBe"))}</p>`;
    }
  })();
  return `<div class="models-empty" role="status">${body}</div>`;
}
