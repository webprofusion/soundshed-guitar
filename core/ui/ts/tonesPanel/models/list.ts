/**
 * What the Models & IRs list is made of (a subfolder, a pack's header, a row, a closing line) and
 * how each is drawn. The rows themselves are the shared ones (resourceBrowser/resourceRow.ts).
 */

import { Features, isFeatureEnabled } from "../../featureFlags.js";
import { classNames, htmlAttrs, htmlTag, htmlText } from "../../htmlBuild.js";
import { renderIcon } from "../../iconAssets.js";
import { groupCountLabel, renderGroupHeader, sharedCreator } from "../../resourceBrowser/groupHeader.js";
import { hasLibraryPackDetails, renderLibraryPackDetailsPanel } from "../../resourceBrowser/libraryDetails.js";
import { canBlendModels } from "../../resourceBrowser/packBlend.js";
import { groupLibraryByPack, nameWithinPack } from "../../resourceBrowser/libraryPacks.js";
import { compareNames } from "../../resourceBrowser/nameOrder.js";
import { libraryThumbnailAttr, libraryThumbnailSlot } from "../../resourceBrowser/libraryThumbnails.js";
import { renderResourceRow, type ResourceRow } from "../../resourceBrowser/resourceRow.js";
import {
  FOLDER_VIRTUAL_ESTIMATED_DIR_HEIGHT, FOLDER_VIRTUAL_ESTIMATED_FILE_HEIGHT,
} from "../../resourceBrowser/settings.js";
import { tone3000ToneFromResource } from "../../tone3000Shared.js";
import type { FolderListingDir } from "../../resourceBrowser/types.js";
import type { LibraryResource } from "../../types.js";
import { tr, trHtml } from "../../i18n.js";

export type PackSection = "models" | "details";

export interface PackEntry {
  key: string;
  kind: "pack";
  packKey: string;
  title: string;
  rows: ResourceRow[];
  open: boolean;
}

export interface PackTabsEntry {
  key: string;
  kind: "pack-tabs";
  packKey: string;
  section: PackSection;
  modelsLabel: string;
}

export interface PackDetailsEntry {
  key: string;
  kind: "pack-details";
  packKey: string;
  title: string;
  rows: ResourceRow[];
}

export type ListEntry =
  | { key: string; kind: "row"; row: ResourceRow; groupMember?: boolean; title?: string }
  | { key: string; kind: "dir"; dir: FolderListingDir }
  | PackEntry
  | PackTabsEntry
  | PackDetailsEntry
  | { key: string; kind: "foot"; text: string };

/** One entry per row, in the order given. */
export function rowEntries(rows: ResourceRow[]): ListEntry[] {
  return rows.map((row) => ({ key: row.key, kind: "row", row }));
}

function packResourceKind(rows: ResourceRow[]): "nam" | "ir" | "mixed" {
  const first = rows[0]?.resourceType ?? "nam";
  return rows.some((row) => row.resourceType !== first) ? "mixed" : first;
}

function packModelIds(rows: ResourceRow[]): string[] {
  return rows.filter((row) => row.resourceType === "nam").map((row) => row.libraryId);
}

/** The members a pack's "Delete unused" would take. */
export function unusedPackRows(rows: ResourceRow[]): ResourceRow[] {
  return rows.filter((row) => !row.inUse && !row.builtIn);
}

function packToneInfo(rows: ResourceRow[]): { title?: string; representativeId?: string } {
  if (!isFeatureEnabled(Features.Tone3000)) return {};
  for (const row of rows) {
    const tone = tone3000ToneFromResource(row.resource);
    if (tone) return { title: tone.title, representativeId: row.libraryId };
  }
  return {};
}

/**
 * Library rows with the members of a pack gathered under its header, where the pack's first
 * member stood, or with `byTitle` (the list is A to Z) where its title falls among the names. A
 * pack is closed until it is opened, unless `openAll` (a search is showing why each row matched).
 */
export function packEntries(
  rows: ResourceRow[],
  isOpen: (packKey: string) => boolean | undefined,
  openAll: boolean,
  byTitle = false,
  sectionOf?: (packKey: string) => PackSection | undefined,
): ListEntry[] {
  const byId = new Map<string, ResourceRow>();
  const resources = [];
  for (const row of rows) {
    if (!row.resource) continue;
    byId.set(`${row.resourceType}:${row.resource.id}`, row);
    resources.push(row.resource);
  }
  const typeOf = new Map(rows.map((row) => [row.resource, row.resourceType] as const));
  const entries: ListEntry[] = [];
  const groups = groupLibraryByPack(resources, () => false, true);
  if (byTitle) {
    const title = (group: (typeof groups)[number]): string => group.pack?.title ?? (group.items[0].name || group.items[0].id);
    groups.sort((a, b) => compareNames(title(a), title(b)));
  }
  for (const group of groups) {
    const members = group.items
      .map((resource) => byId.get(`${typeOf.get(resource) ?? "nam"}:${resource.id}`))
      .filter((row): row is ResourceRow => Boolean(row));
    if (!group.pack) {
      entries.push(...rowEntries(members));
      continue;
    }
    const pack = group.pack;
    const open = isOpen(pack.key) ?? openAll;
    entries.push({ key: `pack:${pack.key}`, kind: "pack", packKey: pack.key, title: pack.title, rows: members, open });
    if (open) {
      const items = members.map((row) => row.resource).filter((item): item is LibraryResource => Boolean(item));
      const tone = packToneInfo(members);
      const showTabs = hasLibraryPackDetails(items, tone.title) || canBlendModels(packModelIds(members));
      const section: PackSection = showTabs ? (sectionOf?.(pack.key) ?? "models") : "models";
      if (showTabs) {
        const kind = packResourceKind(members);
        const modelsLabel = kind === "ir" ? tr("common.irs") : kind === "mixed" ? tr("library.modelsIrs") : tr("common.models");
        entries.push({ key: `pack-tabs:${pack.key}`, kind: "pack-tabs", packKey: pack.key, section, modelsLabel });
      }
      if (section === "details") {
        entries.push({ key: `pack-details:${pack.key}`, kind: "pack-details", packKey: pack.key, title: pack.title, rows: members });
      } else {
        for (const row of members) {
          entries.push({ key: row.key, kind: "row", row, groupMember: true, title: nameWithinPack(row.name, pack) });
        }
      }
    }
  }
  return entries;
}

/** The rows a list of entries shows, in order: what the keyboard, a range and "Select all" walk. */
export function listedRows(entries: ListEntry[]): ResourceRow[] {
  const rows: ResourceRow[] = [];
  for (const entry of entries) {
    if (entry.kind === "row") rows.push(entry.row);
  }
  return rows;
}

export function estimateEntryHeight(entry: ListEntry, expandedKey: string | null): number {
  if (entry.kind === "dir") return FOLDER_VIRTUAL_ESTIMATED_DIR_HEIGHT;
  if (entry.kind === "foot") return 32;
  if (entry.kind === "pack-tabs") return 36;
  if (entry.kind === "pack-details") return 220;
  return FOLDER_VIRTUAL_ESTIMATED_FILE_HEIGHT + (entry.kind === "row" && entry.key === expandedKey ? 160 : 0);
}

export interface EntryRenderState {
  selected: ReadonlySet<string>;
  highlightKey: string | null;
  expandedKey: string | null;
  /** The file or entry now sounding in the chain (the audition bar's). */
  detailsFor(row: ResourceRow): string;
  /** Leave the category out of the meta line: the list is filtered to one. */
  hideCategory: boolean;
}

function renderPack(entry: PackEntry, highlighted: boolean): string {
  const first = entry.rows[0];
  const resourceType = first?.resourceType ?? "nam";
  const kind = packResourceKind(entry.rows);
  const countText = kind === "mixed" ? tr("library.itemCount", { count: entry.rows.length }) : groupCountLabel(entry.rows.length, resourceType);
  const creator = sharedCreator(entry.rows.map((row) => row.creator));
  const header = renderGroupHeader({
    key: entry.packKey,
    title: entry.title,
    meta: [countText, creator ? tr("common.by", { author: creator }) : ""],
    open: entry.open,
    thumbAttr: first?.resource ? libraryThumbnailAttr(resourceType, first.resource) : "",
    thumbSlot: libraryThumbnailSlot(resourceType, first?.resource),
  });
  // Kept in its place with nothing to offer, so that the arrows of all packs line up.
  const empty = !unusedPackRows(entry.rows).length;
  const menu = htmlTag("button", {
    class: classNames("resource-browser-action-icon-btn", "resource-row-menu-btn", empty && "is-empty"),
    disabled: empty,
    type: "button",
    "data-pack-menu": entry.packKey,
    title: tr("library.moreActions"),
    "aria-label": tr("library.moreActionsFor", { name: entry.title }),
    "aria-haspopup": "menu",
    "aria-expanded": "false",
  }, "⋯");
  const attrs = htmlAttrs({
    class: classNames("models-pack-row", "resource-browser-pack-group", entry.open && "is-open", highlighted && "is-kbd-focused"),
    "data-entry-key": entry.key,
  });
  return `<div${attrs}>${header}${menu}</div>`;
}

function renderPackTabs(entry: PackTabsEntry): string {
  const tab = (section: PackSection, label: string): string => htmlTag("button", {
    class: classNames("resource-browser-tone-section-tab", "resource-browser-pack-section-tab", entry.section === section && "is-active"),
    type: "button",
    role: "tab",
    "aria-selected": String(entry.section === section),
    "data-pack-key": entry.packKey,
    "data-pack-section": section,
  }, htmlText(label));
  return `<div${htmlAttrs({ class: "models-pack-tabs-entry", "data-entry-key": entry.key })}>`
    + `<div class="resource-browser-tone-section-tabs" role="tablist" aria-label="${trHtml("library.packSections")}">`
    + `${tab("models", entry.modelsLabel)}${tab("details", tr("common.details"))}</div></div>`;
}

function renderPackDetails(entry: PackDetailsEntry): string {
  const items = entry.rows.map((row) => row.resource).filter((item): item is LibraryResource => Boolean(item));
  const tone = packToneInfo(entry.rows);
  const body = renderLibraryPackDetailsPanel(items, {
    tone3000Title: tone.title,
    representativeId: tone.representativeId,
    resourceType: packResourceKind(entry.rows),
    blend: { packKey: entry.packKey, title: entry.title, modelIds: packModelIds(entry.rows) },
  });
  return `<div${htmlAttrs({ class: "models-pack-details-entry", "data-entry-key": entry.key, "data-pack-details": entry.packKey })}>${body}</div>`;
}

export function renderEntry(entry: ListEntry, state: EntryRenderState): string {
  if (entry.kind === "row") {
    const expanded = state.expandedKey === entry.key;
    return renderResourceRow(entry.row, {
      mode: "page",
      checked: state.selected.has(entry.key),
      highlighted: state.highlightKey === entry.key,
      expanded,
      detailsHtml: expanded ? state.detailsFor(entry.row) : "",
      groupMember: entry.groupMember,
      title: entry.title,
      hideCategory: state.hideCategory,
    });
  }
  if (entry.kind === "pack") return renderPack(entry, state.highlightKey === entry.key);
  if (entry.kind === "pack-tabs") return renderPackTabs(entry);
  if (entry.kind === "pack-details") return renderPackDetails(entry);
  if (entry.kind === "foot") return `<div class="models-list-foot">${htmlText(entry.text)}</div>`;
  const rowClass = classNames("results-item", "resource-browser-item", "resource-browser-folder-dir-row", state.highlightKey === entry.key && "is-kbd-focused");
  return `<div${htmlAttrs({ class: "resource-browser-folder-entry", "data-kind": "dir", "data-path": entry.dir.path, "data-entry-key": entry.key })}>`
    + `<div${htmlAttrs({ class: rowClass })}><div class="results-item-main resource-browser-item-info">`
    + `<div class="results-item-title resource-browser-item-title">${renderIcon("ui-folder", "resource-browser-icon")}<span>${htmlText(entry.dir.name)}</span></div>`
    + `</div></div></div>`;
}
