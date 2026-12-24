/**
 * One row for a model or an IR, wherever it is listed: the Models & IRs page (a library entry,
 * a file in a folder, an index entry) and the slot's resource dialog.
 *
 * A row is first described (`ResourceRow`, from a library entry or a folder file) and then drawn
 * (`renderResourceRow`). The dialog draws the same rows in pick mode: no tick box, and ▶ previews
 * in the slot instead of auditioning in the chain. The same four actions close every row
 * (▶ listen, ♥ favourite, ℹ details, ⋯ menu), and `resourceRowMenu` is both the ⋯ menu and the
 * right-click menu. The native UI builds its rows the same way (ResourceRowModel).
 */

import { classNames, htmlAttrs, htmlTag, htmlText, type HtmlAttrs } from "../htmlBuild.js";
import { getPlaySvg } from "../iconAssets.js";
import type { PopupMenuItem } from "../popupMenu.js";
import type { LibraryResource } from "../types.js";
import {
  DOUBLE_CLICK_SELECTS_ATTR, formatGearDescription, getResourceCreator, getResourceTags,
  normalizeArchitectureBadge, normalizeNamArchitectureBadge,
} from "./helpers.js";
import { libraryThumbnailAttr, libraryThumbnailSlot } from "./libraryThumbnails.js";
import { isPlaceholderGear } from "./tagSuggestions.js";
import type { FolderListingFile, ResourceType } from "./types.js";
import { favouriteIcon } from "../uiIcon.js";
import { tr, trHtml } from "../i18n.js";

export type ResourceRowStatus = "ok" | "notFound" | "moved" | "offline";

export interface ResourceRow {
  /** What selection, the keyboard highlight and the virtual list know the row by. */
  key: string;
  origin: "library" | "file";
  resourceType: ResourceType;
  name: string;
  /** The library entry's id: the entry itself, or the one a file is filed under. "" when it has none. */
  libraryId: string;
  filePath: string;
  indexEntryId: string;
  contentHash: string;
  category: string;
  creator: string;
  /** "A1", "A2", "Custom" or "". */
  architecture: string;
  /** The gear captured, or "" when it was never filled in (a placeholder is not shown). */
  gear: string;
  toneType: string;
  /** A ResourceOrigin (settings/libraryData.ts); "" for a file. */
  source: string;
  sizeBytes: number;
  /** Plain facts shown as they are: an IR's channels and length, a sample rate. */
  extra: string[];
  tags: string[];
  /** How many entries or files hold these same bytes, this one included. */
  copies: number;
  status: ResourceRowStatus;
  inUse: boolean;
  inUseTitle: string;
  builtIn: boolean;
  favourite: boolean;
  /** A folder file whose own details are still being read. */
  metadataPending: boolean;
  /** A folder file not yet in the local index (rescan folders to index its details). */
  notIndexed?: boolean;
  /** Where an index entry's file is, shown after its name when the list spans folders. */
  folderLabel: string;
  folderPath: string;
  /** A picture known for a file that has no library entry (its Tone3000 match). */
  pictureUrl: string;
  resource?: LibraryResource;
  file?: FolderListingFile;
}

export function resourceRowKey(origin: "library" | "file", resourceType: string, idOrPath: string): string {
  return origin === "library" ? `lib:${resourceType}:${idOrPath}` : `file:${idOrPath}`;
}

/** The gear to show: nothing for a "…-make …-model" nobody filled in. */
export function gearLabel(make: string | undefined, model: string | undefined): string {
  const gear = formatGearDescription(make, model);
  return gear && !isPlaceholderGear(gear) ? gear : "";
}

/** The tone type to show: nothing for a placeholder an uploader left ("T3K-Null"). */
export function toneTypeLabel(toneType: string | undefined): string {
  const text = (toneType ?? "").replace(/_/g, " ").trim();
  return text && !isPlaceholderGear(text) ? text : "";
}

export function isBuiltInProvider(provider: string | undefined): boolean {
  const normalized = (provider ?? "").trim().toLowerCase();
  return normalized === "built-in" || normalized === "builtin" || normalized === "factory";
}

function normalizedPath(path: string): string {
  return path.replace(/\\/g, "/").toLowerCase();
}

/** What a row is told about the world around it; everything else comes from the entry itself. */
export interface ResourceRowContext {
  isFavourite(resourceId: string): boolean;
  /** `type:id` of every entry a preset or blend uses. */
  usedKeys?: Set<string>;
  /** What the chain holds now (getActiveChainResources). */
  activeChain?: { keys: Set<string>; paths: Set<string> };
  /** How many library entries share a content hash, by `type:hash`. */
  copiesByHash?: Map<string, number>;
  /** A library entry's ResourceOrigin. */
  sourceOf?(resource: LibraryResource): string;
  /** The library entry a folder file is filed under, when it has one. */
  libraryEntryOf?(file: FolderListingFile): LibraryResource | undefined;
  /** Whether the file is in the library, and under which id, when the entry itself is not loaded. */
  libraryMatchOf?(file: FolderListingFile): { inLibrary: boolean; id: string };
  tagsOf?(file: FolderListingFile): string[];
  /** A Tone3000 picture known for a file. */
  pictureOf?(file: FolderListingFile): string | undefined;
  /** The folder an index listing is rooted at, so a row can say where below it the file is. */
  basePath?: string;
  /** Rows of an index listing say which folder they are in. */
  showFolder?: boolean;
}

/** Counts library entries by content hash, for "N copies". */
export function countLibraryCopies(library: { nam?: LibraryResource[]; ir?: LibraryResource[] }): Map<string, number> {
  const counts = new Map<string, number>();
  // The library object holds more than models and IRs (plugins, its storage totals).
  for (const type of ["nam", "ir"] as const) {
    const list = library[type];
    for (const resource of Array.isArray(list) ? list : []) {
      const hash = (resource.hash ?? "").trim();
      if (!hash) continue;
      const key = `${type}:${hash}`;
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
  }
  return counts;
}

export function rowFromLibraryResource(resource: LibraryResource, resourceType: ResourceType, context: ResourceRowContext): ResourceRow {
  const metadata = resource.metadata ?? {};
  const key = `${resourceType}:${resource.id}`;
  const live = Boolean(context.activeChain?.keys.has(key));
  const used = Boolean(resource.inUse) || Boolean(context.usedKeys?.has(key));
  const usedByCount = resource.usedByCount ?? resource.usedBy?.length ?? 0;
  const hash = (resource.hash ?? "").trim();
  const contentHash = (metadata.contentHash ?? "").trim();
  return {
    key: resourceRowKey("library", resourceType, resource.id),
    origin: "library",
    resourceType,
    name: resource.name?.trim() || resource.id,
    libraryId: resource.id,
    filePath: resource.filePath ?? "",
    indexEntryId: "",
    contentHash: hash,
    category: (resource.category ?? "").trim(),
    creator: getResourceCreator(resource),
    architecture: resourceType === "nam"
      ? normalizeArchitectureBadge(metadata.architectureVersion || metadata.architecture_version || metadata.architecture || "")
      : "",
    gear: gearLabel(metadata.gearMake, metadata.gearModel),
    toneType: toneTypeLabel(metadata.toneType),
    source: context.sourceOf?.(resource) ?? "",
    sizeBytes: resource.fileSizeBytes ?? 0,
    extra: [],
    tags: getResourceTags(resource),
    copies: hash ? context.copiesByHash?.get(`${resourceType}:${hash}`) ?? 1 : 1,
    status: resource.fileMissing ? "notFound" : "ok",
    inUse: live || used,
    inUseTitle: live
      ? tr("library.loadedInTheChainNow")
      : usedByCount > 0 ? tr("library.usedByPresets", { count: usedByCount }) : tr("library.usedByAPresetOr"),
    builtIn: isBuiltInProvider(metadata.provider),
    favourite: context.isFavourite(resource.id) || Boolean(contentHash && context.isFavourite(`idx:${contentHash}`)),
    metadataPending: false,
    folderLabel: "",
    folderPath: "",
    pictureUrl: "",
    resource,
  };
}

function folderOf(path: string): string {
  const slash = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return slash > 0 ? path.slice(0, slash) : "";
}

/** `parent` as it sits under `basePath`, or whole when it is somewhere else. */
export function folderLabelWithin(parent: string, basePath: string | undefined): string {
  if (!parent) return "";
  const base = normalizedPath(basePath ?? "").replace(/\/+$/, "");
  const forward = parent.replace(/\\/g, "/");
  if (base && forward.toLowerCase() === base) return "";
  if (base && forward.toLowerCase().startsWith(`${base}/`)) return forward.slice(base.length + 1);
  return forward;
}

export function rowFromFolderFile(file: FolderListingFile, context: ResourceRowContext): ResourceRow {
  const metadata = file.metadata ?? {};
  const entry = context.libraryEntryOf?.(file);
  const match = context.libraryMatchOf?.(file) ?? { inLibrary: Boolean(file.alreadyInLibrary), id: file.libraryId ?? "" };
  const libraryId = entry?.id ?? (match.inLibrary ? match.id || file.libraryId || "" : "");
  const inLibrary = Boolean(entry) || match.inLibrary;
  const isNam = file.resourceType === "nam";
  const extra: string[] = [];
  if (!isNam && metadata.channels) extra.push(`${metadata.channels} ch`);
  if (!isNam && metadata.durationSec) extra.push(`${metadata.durationSec} s`);
  if (metadata.sampleRate) extra.push(tr("common.hz", { value: metadata.sampleRate }));
  const indexStatus = file.indexStatus ?? "present";
  const status: ResourceRowStatus = indexStatus === "offline"
    ? "offline"
    : indexStatus === "missing" ? (file.movedOrHasOtherCopy ? "moved" : "notFound") : "ok";
  const live = Boolean(context.activeChain?.paths.has(normalizedPath(file.path)))
    || (Boolean(libraryId) && Boolean(context.activeChain?.keys.has(`${file.resourceType}:${libraryId}`)));
  const used = Boolean(libraryId) && (Boolean(entry?.inUse) || Boolean(context.usedKeys?.has(`${file.resourceType}:${libraryId}`)));
  const parent = folderOf(file.path);
  const favKey = folderFavoriteKey(file);
  return {
    key: resourceRowKey("file", file.resourceType, file.path),
    origin: "file",
    resourceType: file.resourceType,
    name: entry?.name?.trim() || file.displayName?.trim() || file.name,
    // An entry the file is known to be in, even when its id did not come with the listing.
    libraryId: libraryId || (inLibrary ? "?" : ""),
    filePath: file.path,
    indexEntryId: file.indexEntryId ?? "",
    contentHash: file.contentHash ?? "",
    category: (entry?.category ?? file.category ?? "").trim(),
    creator: getResourceCreator({ metadata: { ...(file.externalMetadata ?? {}), ...metadata } }),
    architecture: isNam
      ? normalizeNamArchitectureBadge(metadata.architectureVersion || metadata.architecture_version || metadata.architecture || "")
      : "",
    gear: isNam ? gearLabel(metadata.gearMake, metadata.gearModel) : "",
    toneType: isNam ? toneTypeLabel(metadata.toneType) : "",
    source: "",
    sizeBytes: file.sizeBytes ?? 0,
    extra,
    tags: context.tagsOf?.(file) ?? file.tags ?? [],
    copies: Math.max(1, file.duplicateCount ?? 1),
    status,
    inUse: live || used,
    inUseTitle: live ? tr("library.loadedInTheChainNow") : tr("library.usedByAPresetOr"),
    builtIn: false,
    favourite: (Boolean(libraryId) && libraryId !== "?" && context.isFavourite(libraryId)) || Boolean(favKey && context.isFavourite(favKey)),
    metadataPending: Boolean(file.metadataPending),
    notIndexed: status === "ok" && !file.indexEntryId && !file.contentHash && !file.indexStatus,
    folderLabel: context.showFolder ? folderLabelWithin(parent, context.basePath) : "",
    folderPath: context.showFolder ? parent : "",
    pictureUrl: context.pictureOf?.(file) ?? metadata.imageUrl ?? "",
    resource: entry,
    file,
  };
}

/** Whether a file row is filed in the library (with or without a known id). */
export function isRowInLibrary(row: ResourceRow): boolean {
  return row.origin === "library" || Boolean(row.libraryId);
}

/** The library id to act on, or "" when the row has none that is known. */
export function rowLibraryId(row: ResourceRow): string {
  return row.libraryId === "?" ? "" : row.libraryId;
}

/** Stable favourite key for an indexed folder file (`idx:<contentHash>`), or "" if not indexed yet. */
export function folderFavoriteKey(file: { indexEntryId?: string; contentHash?: string }): string {
  if (file.indexEntryId) return file.indexEntryId;
  return file.contentHash ? `idx:${file.contentHash}` : "";
}

export function isRowAvailable(row: ResourceRow): boolean {
  return row.status === "ok";
}

/** "Model" or "IR": the row label of the two types. */
export function kindLabel(resourceType: string): string {
  return resourceType === "ir" ? tr("common.ir") : tr("common.model");
}

const KIND_NAMES: Array<[pattern: RegExp, label: string]> = [
  [/^full[\s-]?rigs?$/, tr("library.fullRigs")],
  [/^pre[\s-]?amp(s|lifiers?)?$/, "Preamps"],
  [/^amp(s|lifiers?)?$/, "Amps"],
  [/^pedals?$/, "Pedals"],
  [/^cab(s|inets?)?( irs?)?$/, "Cabs"],
  [/^reverbs?( irs?)?$/, "Reverbs"],
];

/** What a category is shown as: the six kinds by their one name each, anything else as written. */
export function kindName(category: string): string {
  const text = category.trim();
  const normalized = text.toLowerCase().replace(/[_]+/g, " ");
  return KIND_NAMES.find(([pattern]) => pattern.test(normalized))?.[1] ?? text;
}

export const LISTEN_TITLE = tr("library.listenToItInThe");

export type ResourceRowMenuAction = "edit" | "add" | "reveal" | "copyPath" | "delete" | "removeFromIndex";

/**
 * The ⋯ menu, which is also the right-click menu. A built-in entry offers no Edit and no Delete;
 * "Remove from index…" is only for an entry whose file is not found, never one on a drive that
 * is not connected.
 */
export function resourceRowMenu(row: ResourceRow): PopupMenuItem[] {
  const items: PopupMenuItem[] = [];
  const available = isRowAvailable(row);
  if (!row.builtIn && (row.origin === "library" || available)) {
    items.push({ id: "edit", label: tr("library.edit2") });
  }
  if (row.origin === "file" && !isRowInLibrary(row) && available) {
    items.push({ id: "add", label: tr("library.addToLibrary") });
  }
  if (row.filePath) {
    items.push({ id: "reveal", label: tr("library.showInFolder"), disabled: !available });
    items.push({ id: "copyPath", label: tr("library.copyPath") });
  }
  if (row.origin === "library" && !row.builtIn) {
    items.push({
      id: "delete",
      label: tr("common.delete3"),
      separator: items.length > 0,
      danger: true,
      disabled: row.inUse,
      hint: row.inUse ? tr("common.inUse2") : undefined,
      title: row.inUse ? tr("library.inUseSoItCannot") : undefined,
    });
  } else if (row.origin === "file" && row.indexEntryId && (row.status === "notFound" || row.status === "moved")) {
    items.push({ id: "removeFromIndex", label: tr("library.removeFromIndex"), separator: items.length > 0, danger: true });
  }
  return items;
}

export interface ResourceRowRenderOptions {
  /** "page": tick box, ▶ auditions in the chain. "pick": the slot dialog; ▶ previews in the slot. */
  mode: "page" | "pick";
  /** The row's tick box is ticked (page). */
  checked?: boolean;
  /** The entry the slot holds now (pick). */
  selected?: boolean;
  /** The file being previewed in the slot (pick). */
  previewing?: boolean;
  /** The keyboard's row. */
  highlighted?: boolean;
  expanded?: boolean;
  /** The details panel, drawn under an expanded row. */
  detailsHtml?: string;
  /** Drawn under its pack's or its tone's header: no picture, and a name without the pack's. */
  groupMember?: boolean;
  title?: string;
  /** Pick mode: the type the slot takes; a row of the other type cannot be chosen. */
  wantedType?: ResourceType | null;
  /** Leave "Model"/"IR" out of the meta line (the dialog lists one type). */
  hideKind?: boolean;
  /** Leave the category out (the list is filtered to it). */
  hideCategory?: boolean;
}

const BUTTON_CLASS = "resource-browser-action-icon-btn";
const SPACER = `<span class="resource-browser-item-action-spacer" aria-hidden="true"></span>`;

function badge(label: string, variant: string, title: string): string {
  return htmlTag("span", { class: classNames("resource-browser-badge", variant && `resource-browser-badge--${variant}`), title }, htmlText(label));
}

function renderBadges(row: ResourceRow, clickableInUse: boolean): string {
  const badges: string[] = [];
  if (row.copies > 1) {
    badges.push(htmlTag("button", {
      type: "button",
      class: "resource-browser-badge resource-browser-badge--clickable",
      "data-row-action": "copies",
      title: tr("library.showTheCopiesOfThis", { copies: row.copies }),
    }, htmlText(tr("library.copyCount", { count: row.copies }))));
  }
  if (row.status === "notFound") badges.push(badge(tr("library.notFound"), "warn", tr("library.theFileIsNotWhere")));
  if (row.status === "moved") badges.push(badge(tr("library.moved"), "warn", tr("library.theFileIsGoneFrom")));
  if (row.status === "offline") badges.push(badge(tr("library.driveNotConnected"), "warn", tr("library.theDriveOrFolderThis")));
  if (row.notIndexed) {
    badges.push(badge(tr("library.notIndexed"), "", tr("library.notIndexedYetRescanFolders")));
  }
  if (row.inUse) {
    if (clickableInUse) {
      badges.push(htmlTag("button", {
        type: "button",
        class: "resource-browser-badge resource-browser-badge--accent resource-browser-badge--clickable",
        "data-row-action": "used-by",
        title: tr("library.clickToSeeWhereIt", { inUseTitle: row.inUseTitle }),
      }, htmlText(tr("common.inUse2"))));
    } else {
      badges.push(badge(tr("common.inUse2"), "accent", row.inUseTitle));
    }
  }
  return badges.length ? `<span class="resource-browser-item-badges">${badges.join("")}</span>` : "";
}

function metaSpan(text: string, className = "", title = ""): string {
  return text ? htmlTag("span", { class: className || undefined, title: title || undefined }, htmlText(text)) : "";
}

function titleContains(title: string, text: string): boolean {
  const needle = text.trim().toLowerCase();
  return Boolean(needle) && title.toLowerCase().includes(needle);
}

function leafFolderName(label: string): string {
  return label.split(/[\\/]/).filter(Boolean).pop() ?? label;
}

function renderMeta(row: ResourceRow, options: ResourceRowRenderOptions): string {
  const title = options.title ?? row.name;
  const kind = [options.hideKind ? "" : kindLabel(row.resourceType), options.hideCategory ? "" : kindName(row.category)].filter(Boolean).join(" · ");
  const gear = row.gear && !titleContains(title, row.gear) ? row.gear : "";
  const parts = [
    metaSpan(kind, "resource-row-kind"),
    row.creator
      ? htmlTag("button", {
        type: "button",
        class: "resource-browser-creator resource-row-creator",
        "data-filter-creator": row.creator,
        title: tr("library.showEverythingBy", { creator: row.creator }),
      }, htmlText(tr("common.by", { author: row.creator })))
      : "",
    metaSpan(row.architecture, "resource-browser-architecture-badge", tr("common.modelArchitecture")),
    metaSpan(gear, "resource-browser-gear-desc", gear),
    metaSpan(row.toneType, "resource-browser-tone-type"),
  ].filter(Boolean);
  if (row.tags.length) {
    const pills = row.tags.map((tag) => htmlTag("button", {
      type: "button",
      class: "resource-browser-tag-pill resource-browser-tag-pill--clickable",
      "data-filter-tag": tag,
      title: tr("common.filterBy", { tag }),
    }, htmlText(tag.length > 24 ? `${tag.slice(0, 23)}…` : tag))).join("");
    parts.push(`<span class="resource-browser-tag-list" title="${trHtml("common.tags")}">${pills}</span>`);
  }
  if (row.folderLabel) {
    parts.push(htmlTag("button", {
      type: "button",
      class: "resource-row-folder",
      "data-jump-folder": row.folderPath,
      title: tr("common.open2", { folderPath: row.folderPath }),
    }, htmlText(tr("library.in", { folderLabel: leafFolderName(row.folderLabel) }))));
  }
  if (!parts.length && row.metadataPending) {
    return `<span class="resource-browser-meta-pending" title="${trHtml("library.readingItsDetails")}">…</span>`;
  }
  return parts.join("");
}

function rowTarget(row: ResourceRow): HtmlAttrs {
  return row.origin === "library"
    ? { "data-resource-id": row.libraryId }
    : { "data-path": row.filePath, "data-resource-type": row.resourceType };
}

function renderActions(row: ResourceRow, options: ResourceRowRenderOptions): string {
  const available = isRowAvailable(row);
  const target = rowTarget(row);
  const inLibrary = isRowInLibrary(row);

  let add = "";
  if (row.origin === "file" && available) {
    add = inLibrary
      ? `<span class="resource-row-in-library" title="${trHtml("library.thisFileIsInYour")}">${trHtml("library.inLibrary")}</span>`
      : htmlTag("button", {
        class: `${BUTTON_CLASS} resource-row-add-btn`,
        type: "button",
        "data-row-action": "add",
        title: tr("library.addToLibrary"),
        "aria-label": tr("library.addToLibrary2", { name: row.name }),
      }, "＋");
  }

  let listen = SPACER;
  if (options.mode === "page") {
    if (available) {
      listen = htmlTag("button", {
        class: `${BUTTON_CLASS} resource-row-listen`,
        type: "button",
        "data-row-action": "listen",
        title: LISTEN_TITLE,
        "aria-label": tr("library.listenTo", { name: row.name }),
      }, getPlaySvg());
    }
  } else if (available && (!options.wantedType || options.wantedType === row.resourceType)) {
    const active = Boolean(options.selected);
    listen = htmlTag("button", {
      class: classNames(BUTTON_CLASS, row.origin === "library" ? "resource-browser-item-select" : "resource-browser-folder-select-preview", active && "is-active"),
      type: "button",
      [DOUBLE_CLICK_SELECTS_ATTR]: true,
      "data-row-action": "listen",
      ...target,
      title: tr("library.listenToItInThis"),
      "aria-label": tr("library.listenToInThisSlot", { name: row.name }),
      "aria-pressed": String(active),
    }, getPlaySvg());
  }

  const favourite = available || row.origin === "library"
    ? htmlTag("button", {
      class: classNames(BUTTON_CLASS, "resource-browser-item-fav-toggle", row.favourite && "is-active"),
      type: "button",
      "data-row-action": "favourite",
      ...target,
      title: row.favourite ? tr("common.removeFromFavourites") : inLibrary ? tr("common.addToFavourites") : tr("library.addToYourLibraryAnd"),
      "aria-label": tr("library.favourite", { name: row.name }),
      "aria-pressed": String(row.favourite),
    }, favouriteIcon(row.favourite))
    : SPACER;

  const details = htmlTag("button", {
    class: `${BUTTON_CLASS} resource-browser-item-details-btn`,
    type: "button",
    "data-row-action": "details",
    ...target,
    title: options.expanded ? tr("library.hideDetails") : tr("library.showDetails"),
    "aria-label": tr("common.detailsOf", { name: row.name }),
    "aria-expanded": String(Boolean(options.expanded)),
  }, "ℹ");

  const menu = htmlTag("button", {
    class: `${BUTTON_CLASS} resource-row-menu-btn`,
    type: "button",
    "data-row-action": "menu",
    title: tr("library.moreActions"),
    "aria-label": tr("library.moreActionsFor", { name: row.name }),
    "aria-haspopup": "menu",
    "aria-expanded": "false",
  }, "⋯");

  return `<div class="resource-browser-item-actions">${add}${listen}${favourite}${details}${menu}</div>`;
}

export function renderResourceRow(row: ResourceRow, options: ResourceRowRenderOptions): string {
  const available = isRowAvailable(row);
  const library = row.origin === "library";
  const entryClass = [
    library ? "resource-browser-library-entry" : "resource-browser-folder-entry",
    "resource-row-entry",
    options.groupMember ? "is-group-member" : "",
    options.expanded ? "is-details-expanded" : "",
    options.previewing ? "is-previewing" : "",
    available ? "" : "is-unavailable",
    row.inUse ? "is-active-in-chain" : "",
  ].filter(Boolean).join(" ");
  const rowClass = [
    "results-item resource-browser-item",
    library ? "resource-browser-item-row" : "resource-browser-folder-file-row",
    options.selected ? "is-selected" : "",
    options.checked ? "is-checked" : "",
    options.highlighted ? "is-kbd-focused" : "",
  ].filter(Boolean).join(" ");

  const check = options.mode === "page"
    ? `<input${htmlAttrs({
      type: "checkbox",
      class: "resource-row-check",
      "data-row-action": "check",
      "aria-label": tr("common.select", { name: row.name }),
      checked: Boolean(options.checked),
      disabled: !available && !library,
    })} />`
    : "";

  const thumbAttr = options.groupMember || !row.resource ? "" : libraryThumbnailAttr(row.resourceType, row.resource);
  const thumb = options.groupMember ? "" : libraryThumbnailSlot(row.resourceType, row.resource, row.pictureUrl);

  const rowAttrs = htmlAttrs({
    class: rowClass,
    ...(library
      ? { "data-resource-id": row.libraryId, "data-resource-type": row.resourceType, "data-resource-name": row.name }
      : {}),
    "data-resource-drag-item": options.mode === "page" && available,
  });
  const entryAttrs = htmlAttrs({
    class: entryClass,
    "data-row-key": row.key,
    ...(library ? { "data-source": "library" } : { "data-kind": "file", "data-path": row.filePath }),
    "data-unavailable": available ? undefined : "true",
  });

  return `<div${entryAttrs}>`
    + `<div${rowAttrs}${thumbAttr}>${check}${thumb}`
    + `<div class="results-item-main resource-browser-item-info">`
    + `<div class="results-item-title resource-browser-item-title"><span class="resource-row-name">${htmlText(options.title ?? row.name)}</span>${renderBadges(row, options.mode === "page")}</div>`
    + `<div class="results-item-meta resource-browser-item-meta">${renderMeta(row, options)}</div>`
    + `</div>${renderActions(row, options)}</div>`
    + `${options.expanded ? options.detailsHtml ?? "" : ""}</div>`;
}
