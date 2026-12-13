/**
 * The markup around the Models & IRs list: the rail (and the menu it folds into), the chips row,
 * the path row's problem chips, the docked bulk bar and the empty states. Each is drawn from a
 * plain description, so the page decides and this only writes.
 */

import { htmlAttrs, htmlTag, htmlText } from "../../htmlBuild.js";
import type { PopupMenuItem } from "../../popupMenu.js";
import { sameSource, sourceKey, type FilterChip, type ModelsSource } from "./model.js";

const count = (value: number): string => value.toLocaleString("en-GB");

export interface RailFolder {
  id: string;
  label: string;
  path: string;
  /** Its drive or folder could not be reached. */
  offline: boolean;
}

export interface RailModel {
  /** The library group shows only with the Resource Library feature on. */
  library: boolean;
  /** Combined deduplicated count across Library and Indexed Folders (null when unknown). */
  allCount?: number | null;
  libraryCount: number;
  favouriteCount: number;
  savedFilters: string[];
  /** Files in the index, or null when it has not said yet. */
  indexCount: number | null;
  folders: RailFolder[];
  active: ModelsSource;
}

function railButton(source: ModelsSource, active: ModelsSource, label: string, tail: string, title = ""): string {
  const on = sameSource(source, active);
  return htmlTag("button", {
    class: "models-rail-btn",
    type: "button",
    "data-source": sourceKey(source),
    "aria-pressed": String(on),
    title: title || undefined,
  }, `<span class="models-rail-name">${htmlText(label)}</span>${tail}`);
}

function railRow(source: ModelsSource, active: ModelsSource, inner: string): string {
  return `<div class="models-rail-row${sameSource(source, active) ? " is-active" : ""}">${inner}</div>`;
}

const railCount = (value: number | null): string => (value === null ? "" : `<span class="models-rail-count">${count(value)}</span>`);

export function renderRail(model: RailModel): string {
  const parts: string[] = [];
  if (model.library) {
    const combined: ModelsSource = { group: "all", id: "all" };
    const all: ModelsSource = { group: "library", id: "all" };
    const favourites: ModelsSource = { group: "library", id: "favourites" };
    parts.push(railRow(combined, model.active, railButton(combined, model.active, "All", railCount(model.allCount ?? null), "Everything in your library and indexed folders")));
    parts.push(`<div class="models-rail-heading">Library</div>`);
    parts.push(railRow(all, model.active, railButton(all, model.active, "All library", railCount(model.libraryCount))));
    parts.push(railRow(favourites, model.active, railButton(favourites, model.active, "Favourites", railCount(model.favouriteCount))));
    for (const name of model.savedFilters) {
      const source: ModelsSource = { group: "library", id: "saved", name };
      const remove = htmlTag("button", {
        class: "models-rail-side",
        type: "button",
        "data-delete-filter": name,
        title: "Delete this saved filter",
        "aria-label": `Delete the saved filter ${name}`,
      }, "✕");
      parts.push(railRow(source, model.active, railButton(source, model.active, name, "", "Saved filter") + remove));
    }
  }
  const everywhere: ModelsSource = { group: "folders", id: "all" };
  parts.push(`<div class="models-rail-heading">Folders</div>`);
  parts.push(railRow(everywhere, model.active, railButton(everywhere, model.active, "All folders", railCount(model.indexCount))));
  for (const folder of model.folders) {
    const source: ModelsSource = { group: "folders", id: "root", rootId: folder.id };
    const mark = folder.offline ? `<span class="models-rail-mark" title="Drive not connected" aria-label="Drive not connected">⚠</span>` : "";
    const menu = htmlTag("button", {
      class: "models-rail-side",
      type: "button",
      "data-folder-menu": folder.id,
      title: "Folder actions",
      "aria-label": `Actions for the folder ${folder.label}`,
      "aria-haspopup": "menu",
      "aria-expanded": "false",
    }, "⋯");
    parts.push(railRow(source, model.active, railButton(source, model.active, folder.label, mark, folder.path) + menu));
  }
  parts.push(`<div class="models-rail-row"><button class="models-rail-btn models-rail-add" type="button" data-add-folder>＋ Add folder…</button></div>`);
  return parts.join("");
}

/** What the folded rail's button says: the current source. */
export function sourceLabel(model: RailModel): string {
  const source = model.active;
  if (source.group === "all") return "All";
  if (source.group === "library") {
    return source.id === "saved" ? source.name : source.id === "favourites" ? "Favourites" : "Library";
  }
  if (source.id === "all") return "All folders";
  return model.folders.find((folder) => folder.id === source.rootId)?.label ?? "Folder";
}

export const ADD_FOLDER_MENU_ID = "add-folder";

/** The rail as a menu, for the compact layout: top-level All, then Library and Folders. */
export function railMenuItems(model: RailModel): PopupMenuItem[] {
  const items: PopupMenuItem[] = [];
  const entry = (source: ModelsSource, label: string, hint?: string): PopupMenuItem => ({
    id: sourceKey(source),
    label,
    hint,
    radio: true,
    checked: sameSource(source, model.active),
  });
  if (model.library) {
    items.push(entry({ group: "all", id: "all" }, "All", model.allCount == null ? undefined : count(model.allCount)));
    items.push({ id: "", label: "Library", note: true, separator: true });
    items.push(entry({ group: "library", id: "all" }, "All library", count(model.libraryCount)));
    items.push(entry({ group: "library", id: "favourites" }, "Favourites", count(model.favouriteCount)));
    for (const name of model.savedFilters) items.push(entry({ group: "library", id: "saved", name }, name));
  }
  items.push({ id: "", label: "Folders", note: true, separator: items.length > 0 });
  items.push(entry({ group: "folders", id: "all" }, "All folders", model.indexCount === null ? undefined : count(model.indexCount)));
  for (const folder of model.folders) {
    items.push(entry({ group: "folders", id: "root", rootId: folder.id }, folder.label, folder.offline ? "Drive not connected" : undefined));
  }
  items.push({ id: ADD_FOLDER_MENU_ID, label: "Add folder…", separator: true });
  return items;
}

export function renderChips(chips: FilterChip[]): string {
  if (!chips.length) return "";
  const parts = chips.map((chip) => {
    const remove = htmlTag("button", {
      class: "models-chip-remove",
      type: "button",
      "data-chip": chip.id,
      title: "Remove this filter",
      "aria-label": `Remove the filter ${chip.label}`,
    }, "✕");
    return `<span class="models-chip"><span class="models-chip-label">${htmlText(chip.label)}</span>${remove}</span>`;
  });
  parts.push(`<button class="models-link-btn" type="button" data-chip="all">Clear all</button>`);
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
    notFound > 0 ? chip("not-found", `${count(notFound)} not found`, "Show the entries whose file is not where it was") : "",
    offline > 0 ? chip("offline", "Drive not connected", "Show the entries on a drive or folder that is not connected") : "",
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
  const button = (action: string, label: string, title = "", className = "btn btn-secondary"): string =>
    htmlTag("button", { class: className, type: "button", "data-bulk": action, title: title || undefined }, htmlText(label));
  const identify = model.toIdentify > model.identifyBatch
    ? `Identify on Tone3000 (${model.identifyBatch} of ${count(model.toIdentify)})`
    : `Identify on Tone3000 (${model.toIdentify})`;
  return [
    `<span class="models-bulk-count">${count(model.selected)} selected</span>`,
    model.selected < model.listed ? button("all", `Select all ${count(model.listed)}`, "", "models-link-btn") : "",
    `<span class="models-bulk-spacer"></span>`,
    button("tags", "Tags…", "Add or remove tags on the selection"),
    model.categorisable ? button("category", "Set category…") : "",
    button("favourite", "★ Favourite", model.toAdd ? "Files that are not in your library are added to it" : ""),
    model.toAdd ? button("add", `Add to library (${count(model.toAdd)})`) : "",
    model.toIdentify ? button("identify", identify, "Looks each file up on Tone3000 by its content") : "",
    model.blendable >= 2 ? button("blend", "Create blend") : "",
    model.deletable ? button("delete", "Delete…") : "",
    button("clear", "Clear"),
  ].join("");
}

export type EmptyState = "loading" | "library-empty" | "no-match" | "folder-empty" | "no-folders" | "index-empty" | "error";

export function renderEmpty(state: EmptyState, message = ""): string {
  const action = (id: string, label: string): string => `<button${htmlAttrs({ class: "btn btn-secondary", type: "button", "data-empty-action": id })}>${htmlText(label)}</button>`;
  const body = ((): string => {
    switch (state) {
      case "loading":
        return `<p>Loading…</p>`;
      case "library-empty":
        return `<p>Nothing in your library yet. Add a folder on the left, or import files from the ⋯ menu.</p>`;
      case "no-match":
        return `<p>Nothing matches.</p>${action("clear", "Clear filters")}`;
      case "folder-empty":
        return `<p>This folder has no models or IRs in it.</p>`;
      case "no-folders":
        return `<p>No folders yet. Add one to see the models and IRs in it, without copying them.</p>${action("add-folder", "Add folder…")}`;
      case "index-empty":
        return `<p>Nothing has been found in your folders yet. Rescan folders from the ⋯ menu.</p>`;
      default:
        return `<p>${htmlText(message || "This folder could not be read.")}</p>`;
    }
  })();
  return `<div class="models-empty" role="status">${body}</div>`;
}
