/**
 * The details panel under a row (the row's ℹ), for a library entry or a file in a folder.
 *
 * First the facts worth reading: what it is, where it is (with "Show in folder" and "Copy path"),
 * its size, which presets use it, its tags, then the capture's own facts (creator, gear, tone
 * type, architecture, sample rate, date). Everything else the file or the library holds about it
 * sits behind a closed "All metadata". Tone3000 actions offer "Open on Tone3000" when matched and
 * "Identify on Tone3000" / "Look up on Tone3000" (by content hash) whenever lookup is available.
 */

import { htmlAttrs, htmlText, type HtmlAttrs } from "../htmlBuild.js";
import { getPlaySvg } from "../iconAssets.js";
import type { LibraryResource, ResourceUseItem } from "../types.js";
import { showNotification } from "../notifications.js";
import { showPrompt } from "../dialogs.js";
import { copyTextToClipboard, escapeHtml, findResourceById } from "../utils.js";
import { formatBytes, formatGearDescription, getResourceCreator, getResourceTags, normalizeArchitectureBadge } from "./helpers.js";
import { renderPackBlendButton, type PackBlend } from "./packBlend.js";
import { isPlaceholderGear } from "./tagSuggestions.js";
import { toneTypeLabel } from "./resourceRow.js";
import { hasTone3000Card, renderTone3000Card, TONE3000_CARD_KEYS } from "./tone3000Card.js";
import type { FolderListingFile } from "./types.js";
import { uiIcon } from "../uiIcon.js";
import { tr, trHtml } from "../i18n.js";

const METADATA_LABELS: Record<string, string> = {
  provider: tr("library.provider"),
  authorUsername: tr("common.author"),
  modeledBy: tr("library.modeledBy"),
  sourceUrl: tr("common.source"),
  architectureVersion: tr("common.architecture"),
  architecture_version: tr("common.architecture"),
  architecture: tr("common.architecture"),
  namFileVersion: tr("library.namFileVersion"),
  sampleRate: tr("library.sampleRateHz"),
  namName: tr("library.modelName"),
  gearMake: tr("library.gearMake"),
  gearModel: tr("library.gearModel"),
  gear_type: tr("library.gearType"),
  toneType: tr("library.toneType"),
  inputLevelDbu: tr("library.inputLevelDbu"),
  outputLevelDbu: tr("library.outputLevelDbu"),
  modelDate: tr("library.modelDate"),
  trainingFinalLoss: tr("library.trainingFinalLoss"),
  archive: tr("library.packArchive"),
  factoryArchiveKey: tr("common.pack"),
  factoryArchiveHash: tr("library.packHash"),
  originalId: tr("library.sourceId"),
  sourceFileName: tr("library.sourceFile"),
  contentHash: tr("library.contentHash"),
  tone3000MatchedBy: tr("library.tone3000Match"),
};

/** What the curated rows already say; "All metadata" holds the rest. */
const CURATED_KEYS = new Set([
  "gearMake", "gearModel", "toneType", "architectureVersion", "architecture_version", "architecture",
  "sampleRate", "modelDate", "authorUsername", "creatorName", "modeledBy",
]);

const COPY_ICON = uiIcon("ui-copy", { size: 12 });
const FOLDER_ICON = uiIcon("ui-folder", { size: 12 });

function detailsRow(label: string, valueHtml: string): string {
  return `<tr><td class="resource-browser-details-label">${htmlText(label)}</td><td class="resource-browser-details-value">${valueHtml}</td></tr>`;
}

function metadataValue(key: string, value: string): string {
  if (key === "sourceUrl" && value.startsWith("http")) {
    return `<a${htmlAttrs({ class: "resource-browser-details-link", href: value, target: "_blank", rel: "noopener noreferrer" })}>${htmlText(value)}</a>`;
  }
  if (key === "contentHash") {
    return `<span${htmlAttrs({ class: "resource-browser-details-mono", title: value })}>${htmlText(value.slice(0, value.indexOf(":") + 13))}…</span>`;
  }
  if (key === "tone3000MatchedBy" && value === "contentHash") {
    return tr("library.foundByContentHash");
  }
  return htmlText(value);
}

export type DetailsTab = "details" | "used-by";

function useKindLabel(kind: string): string {
  switch (kind) {
    case "preset": return tr("common.preset");
    case "blend": return tr("common.blend");
    case "composite": return tr("common.composite3");
    case "effectPreset": return tr("library.effectPreset");
    case "customEffect": return tr("library.customEffect");
    case "globalChain": return tr("library.globalChain");
    default: return kind || tr("common.preset");
  }
}

function renderUsageTab(items: ResourceUseItem[], activePresetId?: string): string {
  if (!items.length) {
    return `<p class="resource-browser-details-empty">${trHtml("library.notUsedByAnySaved")}</p>`;
  }
  const rows = items.map((item) => {
    const isActive = item.kind === "preset" && Boolean(item.id) && item.id === activePresetId;
    const canPlay = item.kind === "preset" && Boolean(item.id);
    const canEdit = (item.kind === "preset" && Boolean(item.id))
      || (item.kind === "composite" && Boolean(item.id))
      || (item.kind === "blend" && Boolean(item.id))
      || item.kind === "globalChain";
    const rowAction = canPlay ? "play" : canEdit ? "edit" : "";
    const dataAttrs: HtmlAttrs = {
      "data-use-kind": item.kind,
      "data-use-id": item.id || undefined,
      "data-use-name": item.name,
      "data-use-effect-type": item.effectType || undefined,
    };
    const nameHtml = rowAction
      ? `<button${htmlAttrs({ type: "button", class: "resource-browser-usage-name-btn", "data-use-action": rowAction, ...dataAttrs, title: canPlay ? tr("library.loadAndListenTo", { name: item.name }) : tr("library.edit", { name: item.name }) })}>${htmlText(item.name)}</button>`
      : `<span class="resource-browser-usage-name">${htmlText(item.name)}</span>`;
    const activeBadge = isActive ? `<span class="resource-browser-badge resource-browser-badge--accent">${trHtml("common.active")}</span>` : "";
    const actions: string[] = [];
    if (canPlay) {
      actions.push(`<button${htmlAttrs({ type: "button", class: "resource-browser-action-icon-btn resource-browser-usage-play-btn", "data-use-action": "play", ...dataAttrs, title: tr("library.listenTo", { name: item.name }), "aria-label": tr("library.listenTo", { name: item.name }) })}>${getPlaySvg()}</button>`);
    }
    if (canEdit) {
      actions.push(`<button${htmlAttrs({ type: "button", class: "btn btn-secondary resource-browser-usage-edit-btn", "data-use-action": "edit", ...dataAttrs, title: item.kind === "preset" ? tr("library.loadAndEdit", { name: item.name }) : tr("library.edit", { name: item.name }) })}>${trHtml("common.edit")}</button>`);
    }
    return `<div class="resource-browser-usage-row">`
      + `<span class="resource-browser-usage-kind">${htmlText(useKindLabel(item.kind))}</span>`
      + `<span class="resource-browser-usage-main">${nameHtml}${activeBadge}</span>`
      + `${actions.length ? `<span class="resource-browser-usage-actions">${actions.join("")}</span>` : ""}`
      + `</div>`;
  }).join("");
  return `<div class="resource-browser-usage-list">${rows}</div>`;
}

interface DetailsParts {
  kind: string;
  path: string;
  /** What the path's two buttons and the Tone3000 action carry: the entry's id, or the file's path. */
  target: HtmlAttrs;
  pathExtra?: string;
  size: string;
  usedBy: string[];
  usedByItems: ResourceUseItem[];
  usedByMore: number;
  usageTabEnabled: boolean;
  activeTab: DetailsTab;
  activePresetId?: string;
  otherLocations: string[];
  tags: string[];
  creator: string;
  metadata: Record<string, string>;
  /** Shown first in "All metadata": the entry's id. */
  id?: string;
  description?: string;
  /** The Tone3000 tone's own details, drawn as its card. */
  cardMetadata?: Record<string, string>;
  /** Offer "Open on Tone3000" for a matched tone. */
  canOpenTone3000: boolean;
  /** Offer content-hash lookup on Tone3000. */
  canIdentifyTone3000: boolean;
  /** True when the entry/file already has Tone3000 tone details. */
  tone3000Matched: boolean;
  isIr: boolean;
  /** "All metadata" is open: a list that redraws as it scrolls has to be told. */
  allOpen?: boolean;
}

function renderDetails(parts: DetailsParts): string {
  const usageCount = Math.max(parts.usedByItems.length, parts.usedBy.length + parts.usedByMore);
  const showTabs = parts.usageTabEnabled && parts.usedByItems.length > 0;
  const activeTab: DetailsTab = showTabs && parts.activeTab === "used-by" ? "used-by" : "details";
  const tabBar = showTabs
    ? `<div class="resource-browser-details-tabs" role="tablist">`
      + `<button${htmlAttrs({ type: "button", role: "tab", class: `resource-browser-details-tab${activeTab === "details" ? " is-active" : ""}`, "aria-selected": String(activeTab === "details"), "data-details-tab": "details" })}>${trHtml("common.details")}</button>`
      + `<button${htmlAttrs({ type: "button", role: "tab", class: `resource-browser-details-tab${activeTab === "used-by" ? " is-active" : ""}`, "aria-selected": String(activeTab === "used-by"), "data-details-tab": "used-by" })}>${trHtml("library.usedBy", { usageCount })}</button>`
      + `</div>`
    : "";

  if (activeTab === "used-by") {
    return `<div class="resource-browser-item-details-panel">${tabBar}${renderUsageTab(parts.usedByItems, parts.activePresetId)}</div>`;
  }

  const metadata = parts.metadata;
  const rows: string[] = [];
  if (parts.kind) rows.push(detailsRow(tr("common.kind"), htmlText(parts.kind)));
  if (parts.path) {
    const copy = `<button${htmlAttrs({ class: "resource-browser-action-icon-btn resource-browser-local-path-copy-btn", type: "button", ...parts.target, "data-copy-path": parts.path, title: tr("library.copyPath"), "aria-label": tr("library.copyPath") })}>${COPY_ICON}</button>`;
    const reveal = `<button${htmlAttrs({ class: "resource-browser-action-icon-btn resource-browser-reveal-path-btn", type: "button", "data-path": parts.path, title: tr("library.showInFolder"), "aria-label": tr("library.showInFolder") })}>${FOLDER_ICON}</button>`;
    rows.push(detailsRow(tr("library.path"), `<span class="resource-browser-details-path-group">${copy}${reveal}<span class="resource-browser-details-mono">${htmlText(parts.path)}</span>${parts.pathExtra ?? ""}</span>`));
  }
  if (parts.size) rows.push(detailsRow(tr("common.size"), htmlText(parts.size)));
  if (showTabs) {
    const btn = `<button${htmlAttrs({ type: "button", class: "models-link-btn resource-browser-usage-jump-btn", "data-details-tab": "used-by" })}>${trHtml("library.viewItems", { count: usageCount })}</button>`;
    rows.push(detailsRow(tr("library.usedBy2"), btn));
  } else if (parts.usedBy.length) {
    const pills = parts.usedBy.map((name) => `<span class="resource-browser-tag-pill">${htmlText(name)}</span>`).join(" ");
    const more = parts.usedByMore > 0 ? ` <span class="resource-browser-details-more">${trHtml("library.more", { usedByMore: parts.usedByMore })}</span>` : "";
    rows.push(detailsRow(tr("library.usedBy2"), `${pills}${more}`));
  }
  if (parts.otherLocations.length) {
    const places = parts.otherLocations.map((place) => {
      const reveal = `<button${htmlAttrs({ class: "resource-browser-action-icon-btn resource-browser-reveal-path-btn", type: "button", "data-path": place, title: tr("library.showInFolder"), "aria-label": tr("library.showInFolder") })}>${FOLDER_ICON}</button>`;
      return `<div class="resource-browser-details-path-group">${reveal}<span class="resource-browser-details-mono">${htmlText(place)}</span></div>`;
    }).join("");
    rows.push(detailsRow(tr("library.otherCopies"), places));
  }
  if (parts.tags.length) {
    const pills = parts.tags.map((tag) => `<button${htmlAttrs({ type: "button", class: "resource-browser-tag-pill resource-browser-tag-pill--clickable", "data-filter-tag": tag, title: tr("common.filterBy", { tag }) })}>${htmlText(tag)}</button>`).join(" ");
    rows.push(detailsRow(tr("common.tags"), pills));
  }
  if (parts.creator) rows.push(detailsRow(tr("common.creator"), htmlText(parts.creator)));
  const gear = formatGearDescription(metadata.gearMake, metadata.gearModel);
  if (gear && !isPlaceholderGear(gear)) rows.push(detailsRow(tr("common.gear"), htmlText(gear)));
  const toneType = toneTypeLabel(metadata.toneType);
  if (toneType) rows.push(detailsRow(tr("library.toneType2"), htmlText(toneType)));
  const architecture = parts.isIr ? "" : normalizeArchitectureBadge(metadata.architectureVersion || metadata.architecture_version || metadata.architecture || "");
  if (architecture) rows.push(detailsRow(tr("common.architecture"), htmlText(architecture)));
  if (metadata.sampleRate) rows.push(detailsRow(tr("library.sampleRate"), htmlText(tr("common.hz", { value: metadata.sampleRate }))));
  if (metadata.modelDate) rows.push(detailsRow(tr("library.date"), htmlText(metadata.modelDate)));

  const showCard = hasTone3000Card(parts.cardMetadata);
  const rest: string[] = [];
  if (parts.id) rest.push(detailsRow(tr("library.id"), `<span class="resource-browser-details-mono">${htmlText(parts.id)}</span>`));
  for (const [key, value] of Object.entries(metadata)) {
    if (!value || CURATED_KEYS.has(key) || (showCard && TONE3000_CARD_KEYS.has(key))) continue;
    const label = METADATA_LABELS[key] ?? key.replace(/_/g, " ").replace(/([A-Z])/g, " $1").trim();
    rest.push(detailsRow(label, metadataValue(key, String(value))));
  }
  const all = rest.length
    ? `<details${htmlAttrs({ class: "models-details-all", open: Boolean(parts.allOpen) })}><summary>${trHtml("library.allMetadata")}</summary><table class="resource-browser-details-table"><tbody>${rest.join("")}</tbody></table></details>`
    : "";

  const actions: string[] = [];
  if (parts.canOpenTone3000) {
    actions.push(`<button${htmlAttrs({ class: "resource-browser-details-tone3000-btn", type: "button", ...parts.target, title: tr("library.openThisToneOnThe") })}>${trHtml("library.openOnTone3000")}</button>`);
  }
  if (parts.canIdentifyTone3000) {
    const label = parts.tone3000Matched ? tr("library.lookUpOnTone3000") : tr("library.identifyOnTone3000");
    actions.push(`<button${htmlAttrs({ class: "resource-browser-details-tone3000-lookup-btn", type: "button", ...parts.target, title: tr("library.findTheTone3000ModelWith", { isIr: parts.isIr ? "samples" : "weights" }) })}>${label}</button>`);
  }
  const action = actions.join("");

  return `<div class="resource-browser-item-details-panel">${tabBar}`
    + `${showCard ? renderTone3000Card(parts.cardMetadata, { inAppOpen: parts.canOpenTone3000 }) : ""}`
    + `${parts.description ? `<p class="resource-browser-details-description">${htmlText(parts.description)}</p>` : ""}`
    + `<table class="resource-browser-details-table"><tbody>${rows.join("")}</tbody></table>`
    + `${action ? `<div class="models-details-actions">${action}</div>` : ""}${all}</div>`;
}

export interface LibraryDetailsOptions {
  /** The title of the Tone3000 tone the resource came from, when the Tone3000 tab can open it. */
  tone3000Title?: string;
  /** Offer to look the resource up on Tone3000 by its content hash. */
  tone3000Lookup?: boolean;
  /** "Model · Amps": what the entry is. */
  kind?: string;
  /** The presets/effects that use it, when the caller knows better than the entry does. */
  usedBy?: { names: string[]; items?: ResourceUseItem[]; count: number };
  activeTab?: DetailsTab;
  activePresetId?: string;
  allOpen?: boolean;
}

export function renderLibraryItemDetailsPanel(res: LibraryResource, options: LibraryDetailsOptions = {}): string {
  const metadata = res.metadata ?? {};
  const filePath = (res.filePath ?? "").trim();
  const names = options.usedBy?.names ?? (res.inUse && Array.isArray(res.usedBy) ? res.usedBy : []);
  const items: ResourceUseItem[] = options.usedBy?.items
    ?? (res.inUse && Array.isArray(res.usedByItems) && res.usedByItems.length > 0
      ? res.usedByItems
      : names.map((label) => {
        const isBlend = label.startsWith("Blend: ");
        return { kind: isBlend ? "blend" : "preset", id: "", name: isBlend ? label.slice(7) : label };
      }));
  const count = options.usedBy?.count ?? res.usedByCount ?? Math.max(names.length, items.length);
  const changePath = filePath && res.inAppData === false
    ? `<button${htmlAttrs({
      class: "btn btn-secondary resource-browser-change-path-btn",
      type: "button",
      "data-resource-id": res.id,
      "data-resource-path": filePath,
      title: res.fileMissing ? tr("library.findTheFileThisEntry") : tr("library.pointThisEntryToA"),
    })}>${res.fileMissing ? trHtml("library.locateFile") : trHtml("library.changePath")}</button>`
    : "";
  return renderDetails({
    kind: options.kind ?? "",
    path: filePath,
    target: { "data-resource-id": res.id },
    pathExtra: changePath,
    size: typeof res.fileSizeBytes === "number" && res.fileSizeBytes > 0
      ? `${formatBytes(res.fileSizeBytes)}${res.inAppData ? " (stored by the app)" : ""}`
      : "",
    usedBy: names,
    usedByItems: items,
    usedByMore: Math.max(0, count - Math.max(names.length, items.length)),
    usageTabEnabled: options.activeTab !== undefined,
    activeTab: options.activeTab ?? "details",
    activePresetId: options.activePresetId,
    otherLocations: [],
    tags: getResourceTags(res),
    creator: getResourceCreator(res),
    metadata,
    id: res.id,
    description: (res.description ?? "").trim(),
    cardMetadata: metadata,
    canOpenTone3000: Boolean(options.tone3000Title),
    canIdentifyTone3000: Boolean(options.tone3000Lookup),
    tone3000Matched: Boolean(options.tone3000Title || metadata.toneId),
    isIr: Boolean(metadata.contentHash?.startsWith("ir-")),
    allOpen: options.allOpen,
  });
}

export interface FileDetailsOptions {
  tags: string[];
  /** The Tone3000 tone a lookup or the library matched the file to. */
  tone3000?: Record<string, string>;
  canIdentify?: boolean;
  /** Whether a matched file's tone can be opened from here (the page can; the slot dialog cannot). */
  canOpenTone?: boolean;
  kind?: string;
  usedBy?: { names: string[]; items?: ResourceUseItem[]; count: number };
  activeTab?: DetailsTab;
  activePresetId?: string;
  allOpen?: boolean;
}

export function renderFileDetailsPanel(file: FolderListingFile, options: FileDetailsOptions): string {
  const metadata = file.metadata ?? {};
  const matched = Boolean(options.tone3000?.toneId);
  const names = options.usedBy?.names ?? [];
  const items = options.usedBy?.items ?? [];
  const count = options.usedBy?.count ?? Math.max(names.length, items.length);
  return renderDetails({
    kind: options.kind ?? "",
    path: file.path,
    target: { "data-path": file.path },
    size: typeof file.sizeBytes === "number" && file.sizeBytes > 0 ? formatBytes(file.sizeBytes) : "",
    usedBy: names,
    usedByItems: items,
    usedByMore: Math.max(0, count - Math.max(names.length, items.length)),
    usageTabEnabled: options.activeTab !== undefined,
    activeTab: options.activeTab ?? "details",
    activePresetId: options.activePresetId,
    otherLocations: file.otherLocations ?? [],
    tags: options.tags,
    creator: getResourceCreator({ metadata: { ...(options.tone3000 ?? {}), ...metadata } }),
    metadata,
    cardMetadata: options.tone3000,
    canOpenTone3000: matched && Boolean(options.canOpenTone),
    canIdentifyTone3000: Boolean(options.canIdentify),
    tone3000Matched: matched,
    isIr: file.resourceType === "ir",
    allOpen: options.allOpen,
  });
}

export interface LibraryPackDetailsOptions {
  /** The title of the Tone3000 tone the pack came from, when the Tone3000 tab can open it. */
  tone3000Title?: string;
  /** The library entry whose tone is opened for the pack. */
  representativeId?: string;
  resourceType?: string;
  /** What Create blend makes a blend of; left out where it is not offered. */
  blend?: PackBlend;
}

/** Whether a pack carries overall details worth a Details tab (card, description, creator, gear, platform or tags). */
export function hasLibraryPackDetails(items: LibraryResource[], tone3000Title?: string): boolean {
  if (!items.length) return false;
  if (tone3000Title) return true;
  return items.some((item) => {
    const m = item.metadata ?? {};
    return hasTone3000Card(m)
      || Boolean((item.description ?? "").trim())
      || Boolean(getResourceCreator(item))
      || Boolean((m.gear || m.tone3000Category || m.platform || item.category || "").trim())
      || getResourceTags(item).length > 0;
  });
}

/**
 * The Details tab inside an expanded Library pack group: pack-level Tone3000 card, a link to
 * open the full collection on the Tone3000 tab, Create blend, the pack description, and shared
 * metadata/tags.
 */
export function renderLibraryPackDetailsPanel(
  items: LibraryResource[],
  options: LibraryPackDetailsOptions = {},
): string {
  const representative = items.find((item) => hasTone3000Card(item.metadata)) ?? items[0];
  if (!representative) {
    return "";
  }
  const metadata = representative.metadata ?? {};
  const showCard = hasTone3000Card(metadata);
  const description = items.map((item) => (item.description ?? "").trim()).find(Boolean) ?? "";
  const creator = items.map((item) => getResourceCreator(item)).find(Boolean) ?? "";
  const gear = (metadata.gear || metadata.tone3000Category || representative.category || "").trim();
  const platform = (metadata.platform || "").trim();
  const noun = options.resourceType === "mixed" ? "items" : options.resourceType === "ir" ? tr("common.irs") : "models";
  const allTags = Array.from(new Set(items.flatMap((item) => getResourceTags(item))));

  const infoRows: Array<[string, string]> = [];
  if (gear) {
    infoRows.push([tr("common.gear"), gear]);
  }
  if (platform) {
    infoRows.push([tr("library.platform"), platform]);
  }
  infoRows.push([tr("library.inYourLibrary"), `${items.length} ${noun}`]);
  if (creator) {
    infoRows.push([tr("common.author"), creator]);
  }

  const tone3000Action = options.tone3000Title && options.representativeId
    ? `<button class="resource-browser-details-tone3000-btn" type="button" data-resource-id="${escapeHtml(options.representativeId)}"
               title="${escapeHtml(tr("library.openOnTheTone3000Tab", { title: options.tone3000Title }))}">
         ${trHtml("library.openOnTone3000")}
       </button>`
    : "";

  const actions = tone3000Action + renderPackBlendButton(options.blend);

  const metaHtml = infoRows.map(([label, value]) => `
    <span class="resource-browser-tone-metadata-badge">
      <span class="resource-browser-tone-metadata-label">${escapeHtml(label)}</span>
      <span class="resource-browser-tone-metadata-value">${escapeHtml(value)}</span>
    </span>
  `).join("");
  const tagsHtml = allTags.length
    ? allTags.map((tag) => `<span class="resource-browser-tone-details-tag">${escapeHtml(tag)}</span>`).join("")
    : `<span class="resource-browser-tone-details-tag is-empty">${trHtml("common.noTags")}</span>`;

  return `
    <div class="resource-browser-tone-details-panel resource-browser-pack-details-panel">
      ${showCard ? renderTone3000Card(metadata, { packLevel: true }) : ""}
      ${actions ? `<div class="resource-browser-pack-details-actions">${actions}</div>` : ""}
      <div class="resource-browser-tone-metadata">${metaHtml}</div>
      <div class="resource-browser-tone-details-description">${escapeHtml(description || tr("common.noDescriptionProvided"))}</div>
      <div class="resource-browser-tone-details-tags">${tagsHtml}</div>
    </div>
  `;
}

/** The details panel's and the row's "copy path": the file's path on this machine, or shown to copy by hand. */
export async function copyLibraryResourcePath(library: LibraryResource[], resourceId: string): Promise<void> {
  const resource = findResourceById(library, resourceId);
  if (!resource) {
    showNotification(tr("library.copyPathFailed"), tr("library.resourceNotFound"));
    return;
  }

  const path = (resource.filePath ?? "").trim();
  if (!path) {
    showNotification(tr("library.copyPathUnavailable"), tr("library.thisResourceDoesNotHave"));
    return;
  }

  try {
    await copyTextToClipboard(path);
    showNotification(tr("library.pathCopied"), path);
  } catch {
    const promptResult = await showPrompt(tr("library.copyThisPathByHand"), path, { title: tr("library.copyPath2") });
    if (promptResult === null) {
      showNotification(tr("common.copyCancelled"), tr("library.localPathWasNotCopied"));
      return;
    }
    showNotification(tr("library.pathReady"), tr("library.localResourcePathIsShown"));
  }
}
