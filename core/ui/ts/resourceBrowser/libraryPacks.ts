/**
 * The Library tab's pack grouping: models that came together (a Tone3000 tone, or the factory
 * archive) are drawn as one collapsible group, so a 37-model
 * pack is one row until it is opened. On by default; the toolbar's pack button turns it off,
 * and the choice is kept as an app setting.
 *
 * A group of one is drawn as a plain row. The group holding the loaded model starts open, as
 * does every group while a search or the Favourites filter narrows the list.
 */

import { getAppSetting, updateAppSetting } from "../appSettingsStore.js";
import { classNames, htmlTag, htmlText } from "../htmlBuild.js";
import type { LibraryResource } from "../types.js";
import { groupCountLabel, renderGroupHeader, sharedCreator } from "./groupHeader.js";
import { getResourceCreator } from "./helpers.js";
import { isThumbnailCandidate, libraryThumbnailAttr, libraryThumbnailSlot } from "./libraryThumbnails.js";
import { renderPackBlendButton, type PackBlend } from "./packBlend.js";
import { LIBRARY_GROUP_PACKS_SETTING } from "./settings.js";
import { tr, trHtml } from "../i18n.js";

export interface LibraryPack {
  key: string;
  title: string;
  /** The pack carries no title, so `title` is a stand-in until its models name it. */
  untitled?: boolean;
}

const PACK_NAME_SEPARATOR = /[\s\-_|:,([]/;

/**
 * A title for a pack that carries none (the native PackTitleFromNames): what its models' names
 * start with in common, cut back to a whole word ("JCM800 Clean", "JCM800 Crunch" → "JCM800").
 * With less than three characters in common, the first name and how many more there are.
 */
export function packTitleFromNames(names: string[]): string {
  if (!names.length) {
    return "";
  }
  const first = names[0];
  let common = first.length;
  for (const name of names) {
    let i = 0;
    while (i < common && i < name.length && name[i].toLowerCase() === first[i].toLowerCase()) {
      i += 1;
    }
    common = i;
  }
  const wholeWord = names.every((name) => name.length === common || PACK_NAME_SEPARATOR.test(name[common]));
  if (!wholeWord) {
    while (common > 0 && !PACK_NAME_SEPARATOR.test(first[common - 1])) {
      common -= 1;
    }
  }
  while (common > 0 && PACK_NAME_SEPARATOR.test(first[common - 1])) {
    common -= 1;
  }
  if (common >= 3) {
    return first.slice(0, common);
  }
  // Nothing shared: a name like "Boost Pack - SD1 - 57" leads with what it belongs to.
  const head = first.split(/ [-|] /)[0].trim();
  if (head.length >= 3 && head.length < first.length) {
    return head;
  }
  return names.length > 1 ? tr("common.more", { value: first, count: names.length - 1 }) : first;
}

/**
 * The pack a resource came from: its Tone3000 tone or its factory archive. A file the user
 * brought in has none, whatever folder it is in: one folder often holds every capture they
 * own, which would fold the whole local library behind one header.
 */
export function libraryPackOf(resource: LibraryResource): LibraryPack | null {
  const metadata = resource.metadata ?? {};
  const toneId = (metadata.toneId || metadata.groupId || "").trim();
  if (toneId) {
    // With no title of its own, a pack is named from its models once they are grouped.
    const title = (metadata.toneTitle || metadata.groupName || "").trim();
    return title ? { key: `tone:${toneId}`, title } : { key: `tone:${toneId}`, title: tr("library.untitledPack"), untitled: true };
  }
  const archive = (metadata.factoryArchiveKey || "").trim();
  if (archive) {
    return { key: `archive:${archive}`, title: archive.replace(/[-_]+/g, " ") };
  }
  return null;
}

/** A model's name with its pack's title taken off the front, where the name repeats it. */
export function nameWithinPack(name: string, pack: LibraryPack): string {
  const lower = name.toLowerCase();
  const prefix = pack.title.toLowerCase();
  if (!prefix || !lower.startsWith(prefix)) {
    return name;
  }
  const rest = name.slice(pack.title.length).replace(/^[\s\-–_|:·,]+/u, "").trim();
  return rest || name;
}

export interface LibraryEntry {
  /** Absent for a model drawn on its own row. */
  pack: LibraryPack | null;
  items: LibraryResource[];
}

/**
 * Groups resources by pack, keeping each group's members in the order given. Entries holding
 * a favourite come first, then by title (the pack's, or the model's for a lone row).
 */
export function groupLibraryByPack(
  resources: LibraryResource[],
  isFavorite: (resourceId: string) => boolean,
  preserveOrder = false,
): LibraryEntry[] {
  const byKey = new Map<string, LibraryEntry>();
  const entries: LibraryEntry[] = [];
  resources.forEach((resource) => {
    const pack = libraryPackOf(resource);
    const existing = pack ? byKey.get(pack.key) : undefined;
    if (existing) {
      existing.items.push(resource);
      return;
    }
    const entry: LibraryEntry = { pack, items: [resource] };
    entries.push(entry);
    if (pack) {
      byKey.set(pack.key, entry);
    }
  });

  // A pack of one is just a model.
  entries.forEach((entry) => {
    if (entry.items.length < 2) {
      entry.pack = null;
    } else if (entry.pack?.untitled) {
      entry.pack = { key: entry.pack.key, title: packTitleFromNames(entry.items.map((item) => item.name || item.id)) };
    }
  });

  if (preserveOrder) {
    return entries;
  }

  const label = (entry: LibraryEntry): string => entry.pack?.title ?? (entry.items[0].name || entry.items[0].id);
  return entries.sort((a, b) => {
    const aFav = a.items.some((item) => isFavorite(item.id));
    const bFav = b.items.some((item) => isFavorite(item.id));
    if (aFav !== bFav) {
      return aFav ? -1 : 1;
    }
    return label(a).localeCompare(label(b));
  });
}

export type PackSection = "models" | "details";

/** The tabs of an open group. Create blend stands at their far end while the models are listed. */
export function renderPackSectionTabs(packKey: string, active: PackSection, modelsLabel: string, blend?: PackBlend): string {
  const tab = (section: PackSection, label: string): string => htmlTag("button", {
    class: classNames("resource-browser-tone-section-tab", "resource-browser-pack-section-tab", active === section && "is-active"),
    type: "button",
    role: "tab",
    "aria-selected": String(active === section),
    "data-pack-key": packKey,
    "data-pack-section": section,
  }, htmlText(label));
  return `<div class="resource-browser-tone-section-tabs resource-browser-pack-tabs">`
    + `<div class="resource-browser-pack-tabs-list" role="tablist" aria-label="${trHtml("library.packSections")}">`
    + `${tab("models", modelsLabel)}${tab("details", tr("common.details"))}</div>`
    + `${active === "models" ? renderPackBlendButton(blend) : ""}</div>`;
}

export function isPackGroupingEnabled(): boolean {
  return getAppSetting(LIBRARY_GROUP_PACKS_SETTING) !== false;
}

/**
 * What the Library tab keeps between draws: whether grouping is on, and the groups the user
 * opened or closed. It finds its toolbar button and binds its clicks on first use.
 */
export class LibraryPackGrouping {
  /** A group the user opened (true) or closed (false); otherwise the default rule applies. */
  private readonly toggled = new Map<string, boolean>();
  /** Which tab ("models" or "details") is active inside an open pack group. */
  private readonly sectionByPack = new Map<string, PackSection>();
  private bound = false;

  constructor(
    private readonly redraw: () => void,
    private readonly toggleButtonId = "resource-browser-library-group",
  ) {}

  private bind(list: HTMLElement): void {
    if (this.bound) {
      return;
    }
    this.bound = true;
    document.getElementById(this.toggleButtonId)?.addEventListener("click", () => {
      updateAppSetting(LIBRARY_GROUP_PACKS_SETTING, !isPackGroupingEnabled());
      this.redraw();
    });
    list.addEventListener("click", (event) => {
      const target = event.target as HTMLElement | null;
      const tabBtn = target?.closest<HTMLButtonElement>(".resource-browser-pack-section-tab");
      if (tabBtn) {
        const key = tabBtn.dataset.packKey;
        const section = tabBtn.dataset.packSection;
        if (key && (section === "models" || section === "details")) {
          this.sectionByPack.set(key, section);
          this.redraw();
        }
        return;
      }
      const header = target?.closest<HTMLElement>(".resource-browser-pack-header");
      const key = header?.dataset.packKey;
      if (header && key && !target?.closest("input, button.tones-pack-select-btn")) {
        const nextOpen = header.getAttribute("aria-expanded") !== "true";
        this.toggled.set(key, nextOpen);
        if (!nextOpen) {
          this.sectionByPack.delete(key);
        }
        this.redraw();
      }
    });
  }

  /** Expands `key` and switches it to its Models section (e.g. after matching a model into a pack). */
  revealPack(key: string): void {
    this.toggled.set(key, true);
    this.sectionByPack.set(key, "models");
  }

  private syncButton(enabled: boolean): void {
    const button = document.getElementById(this.toggleButtonId);
    button?.classList.toggle("is-active", enabled);
    button?.setAttribute("aria-pressed", String(enabled));
  }

  /** The resources in the order the list draws them, which next/prev then follows. */
  order(resources: LibraryResource[], isFavorite: (resourceId: string) => boolean): LibraryResource[] {
    return isPackGroupingEnabled()
      ? groupLibraryByPack(resources, isFavorite).flatMap((entry) => entry.items)
      : resources;
  }

  /**
   * The list's markup. `renderRow` draws one model; it is given a shorter title for a model
   * inside its pack's group, where the pack's name is already in the header.
   */
  render(
    list: HTMLElement,
    resources: LibraryResource[],
    options: {
      selectedId: string;
      openAll: boolean;
      isFavorite: (resourceId: string) => boolean;
      resourceType?: string;
      getResourceType?: (resource: LibraryResource) => string;
      preserveOrder?: boolean;
      maxEntries?: number;
      renderPackPrefix?: (pack: LibraryPack, items: LibraryResource[]) => string;
      /** What Create blend makes a blend of; undefined where it is not offered. */
      blendOf?: (pack: LibraryPack, items: LibraryResource[]) => PackBlend | undefined;
    },
    renderRow: (resource: LibraryResource, titleInPack?: string) => string,
    renderDetails?: (pack: LibraryPack, items: LibraryResource[]) => string,
  ): string {
    this.bind(list);
    const enabled = isPackGroupingEnabled();
    this.syncButton(enabled);
    if (!enabled) {
      const slice = options.maxEntries ? resources.slice(0, options.maxEntries) : resources;
      return slice.map((resource) => renderRow(resource)).join("");
    }

    const grouped = groupLibraryByPack(resources, options.isFavorite, Boolean(options.preserveOrder));
    const visibleEntries = options.maxEntries ? grouped.slice(0, options.maxEntries) : grouped;

    return visibleEntries
      .map((entry) => {
        const pack = entry.pack;
        if (!pack) {
          return renderRow(entry.items[0]);
        }
        const holdsSelected = entry.items.some((item) => item.id === options.selectedId);
        const open = this.toggled.get(pack.key) ?? (holdsSelected || options.openAll);
        const activeSection = renderDetails ? (this.sectionByPack.get(pack.key) ?? "models") : "models";
        const entryType = options.getResourceType
          ? options.getResourceType(entry.items[0])
          : (options.resourceType ?? "");
        // A Tone3000 tone's group shows the tone's picture, as its models do (libraryThumbnails.ts).
        const pictured = entryType ? entry.items.find((item) => isThumbnailCandidate(item)) : undefined;
        const thumbAttr = pictured ? libraryThumbnailAttr(entryType, pictured) : "";
        // Drawn as the Tone3000 tab draws a tone: picture, title over "by … · N models", and the
        // chevron on the right, so the pictures line up with the rows outside any group.
        const header = renderGroupHeader({
          key: pack.key,
          title: pack.title,
          meta: [
            (() => {
              const creator = sharedCreator(entry.items.map((item) => getResourceCreator(item)));
              return creator ? tr("common.by", { author: creator }) : "";
            })(),
            groupCountLabel(entry.items.length, entryType),
          ],
          open,
          thumbAttr,
          thumbSlot: libraryThumbnailSlot(entryType, pictured),
        });
        const prefixHtml = options.renderPackPrefix ? options.renderPackPrefix(pack, entry.items) : "";
        const headerWrapped = prefixHtml
          ? `<div class="resource-browser-pack-header-wrap">${prefixHtml}${header}</div>`
          : header;
        let body = "";
        if (open) {
          const panelContent = activeSection === "details" && renderDetails
            ? renderDetails(pack, entry.items)
            : `<div class="resource-browser-pack-items">${entry.items.map((item) => renderRow(item, nameWithinPack(item.name?.trim() || item.id, pack))).join("")}</div>`;
          body = renderDetails
            ? `<div class="resource-browser-tone-sections">${renderPackSectionTabs(pack.key, activeSection, tr("common.models"), options.blendOf?.(pack, entry.items))}<div class="resource-browser-tone-section-panel" role="tabpanel">${panelContent}</div></div>`
            : panelContent;
        }
        return `
          <div class="resource-browser-pack${open ? " is-open" : ""}${holdsSelected ? " holds-selected" : ""}">
            ${headerWrapped}
            ${body}
          </div>`;
      })
      .join("");
  }
}
