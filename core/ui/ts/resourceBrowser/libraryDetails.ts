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
import { isPlaceholderGear } from "./tagSuggestions.js";
import { toneTypeLabel } from "./resourceRow.js";
import { hasTone3000Card, renderTone3000Card, TONE3000_CARD_KEYS } from "./tone3000Card.js";
import type { FolderListingFile } from "./types.js";

const METADATA_LABELS: Record<string, string> = {
  provider: "Provider",
  authorUsername: "Author",
  modeledBy: "Modeled By",
  sourceUrl: "Source",
  architectureVersion: "Architecture",
  architecture_version: "Architecture",
  architecture: "Architecture",
  namFileVersion: "NAM File Version",
  sampleRate: "Sample Rate (Hz)",
  namName: "Model Name",
  gearMake: "Gear Make",
  gearModel: "Gear Model",
  gear_type: "Gear Type",
  toneType: "Tone Type",
  inputLevelDbu: "Input Level (dBu)",
  outputLevelDbu: "Output Level (dBu)",
  modelDate: "Model Date",
  trainingFinalLoss: "Training Final Loss",
  archive: "Pack Archive",
  factoryArchiveKey: "Pack",
  factoryArchiveHash: "Pack Hash",
  originalId: "Source ID",
  sourceFileName: "Source File",
  contentHash: "Content Hash",
  tone3000MatchedBy: "Tone3000 Match",
};

/** What the curated rows already say; "All metadata" holds the rest. */
const CURATED_KEYS = new Set([
  "gearMake", "gearModel", "toneType", "architectureVersion", "architecture_version", "architecture",
  "sampleRate", "modelDate", "authorUsername", "creatorName", "modeledBy",
]);

const COPY_ICON = `<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>`;
const FOLDER_ICON = `<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`;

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
    return "Found by content hash";
  }
  return htmlText(value);
}

export type DetailsTab = "details" | "used-by";

function useKindLabel(kind: string): string {
  switch (kind) {
    case "preset": return "Preset";
    case "blend": return "Blend";
    case "composite": return "Composite";
    case "effectPreset": return "Effect preset";
    case "customEffect": return "Custom effect";
    case "globalChain": return "Global chain";
    default: return kind || "Preset";
  }
}

function renderUsageTab(items: ResourceUseItem[], activePresetId?: string): string {
  if (!items.length) {
    return `<p class="resource-browser-details-empty">Not used by any saved presets or effects.</p>`;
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
      ? `<button${htmlAttrs({ type: "button", class: "resource-browser-usage-name-btn", "data-use-action": rowAction, ...dataAttrs, title: canPlay ? `Load and listen to ${item.name}` : `Edit ${item.name}` })}>${htmlText(item.name)}</button>`
      : `<span class="resource-browser-usage-name">${htmlText(item.name)}</span>`;
    const activeBadge = isActive ? `<span class="resource-browser-badge resource-browser-badge--accent">Active</span>` : "";
    const actions: string[] = [];
    if (canPlay) {
      actions.push(`<button${htmlAttrs({ type: "button", class: "resource-browser-action-icon-btn resource-browser-usage-play-btn", "data-use-action": "play", ...dataAttrs, title: `Listen to ${item.name}`, "aria-label": `Listen to ${item.name}` })}>${getPlaySvg()}</button>`);
    }
    if (canEdit) {
      actions.push(`<button${htmlAttrs({ type: "button", class: "btn btn-secondary resource-browser-usage-edit-btn", "data-use-action": "edit", ...dataAttrs, title: item.kind === "preset" ? `Load and edit ${item.name}` : `Edit ${item.name}` })}>Edit</button>`);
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
      + `<button${htmlAttrs({ type: "button", role: "tab", class: `resource-browser-details-tab${activeTab === "details" ? " is-active" : ""}`, "aria-selected": String(activeTab === "details"), "data-details-tab": "details" })}>Details</button>`
      + `<button${htmlAttrs({ type: "button", role: "tab", class: `resource-browser-details-tab${activeTab === "used-by" ? " is-active" : ""}`, "aria-selected": String(activeTab === "used-by"), "data-details-tab": "used-by" })}>Used by (${usageCount})</button>`
      + `</div>`
    : "";

  if (activeTab === "used-by") {
    return `<div class="resource-browser-item-details-panel">${tabBar}${renderUsageTab(parts.usedByItems, parts.activePresetId)}</div>`;
  }

  const metadata = parts.metadata;
  const rows: string[] = [];
  if (parts.kind) rows.push(detailsRow("Kind", htmlText(parts.kind)));
  if (parts.path) {
    const copy = `<button${htmlAttrs({ class: "resource-browser-action-icon-btn resource-browser-local-path-copy-btn", type: "button", ...parts.target, "data-copy-path": parts.path, title: "Copy path", "aria-label": "Copy path" })}>${COPY_ICON}</button>`;
    const reveal = `<button${htmlAttrs({ class: "resource-browser-action-icon-btn resource-browser-reveal-path-btn", type: "button", "data-path": parts.path, title: "Show in folder", "aria-label": "Show in folder" })}>${FOLDER_ICON}</button>`;
    rows.push(detailsRow("Path", `<span class="resource-browser-details-path-group">${copy}${reveal}<span class="resource-browser-details-mono">${htmlText(parts.path)}</span>${parts.pathExtra ?? ""}</span>`));
  }
  if (parts.size) rows.push(detailsRow("Size", htmlText(parts.size)));
  if (showTabs) {
    const summary = `${usageCount} ${usageCount === 1 ? "item" : "items"}`;
    const btn = `<button${htmlAttrs({ type: "button", class: "models-link-btn resource-browser-usage-jump-btn", "data-details-tab": "used-by" })}>View ${htmlText(summary)} →</button>`;
    rows.push(detailsRow("Used by", btn));
  } else if (parts.usedBy.length) {
    const pills = parts.usedBy.map((name) => `<span class="resource-browser-tag-pill">${htmlText(name)}</span>`).join(" ");
    const more = parts.usedByMore > 0 ? ` <span class="resource-browser-details-more">+${parts.usedByMore} more</span>` : "";
    rows.push(detailsRow("Used by", `${pills}${more}`));
  }
  if (parts.otherLocations.length) {
    const places = parts.otherLocations.map((place) => {
      const reveal = `<button${htmlAttrs({ class: "resource-browser-action-icon-btn resource-browser-reveal-path-btn", type: "button", "data-path": place, title: "Show in folder", "aria-label": "Show in folder" })}>${FOLDER_ICON}</button>`;
      return `<div class="resource-browser-details-path-group">${reveal}<span class="resource-browser-details-mono">${htmlText(place)}</span></div>`;
    }).join("");
    rows.push(detailsRow("Other copies", places));
  }
  if (parts.tags.length) {
    const pills = parts.tags.map((tag) => `<button${htmlAttrs({ type: "button", class: "resource-browser-tag-pill resource-browser-tag-pill--clickable", "data-filter-tag": tag, title: `Filter by "${tag}"` })}>${htmlText(tag)}</button>`).join(" ");
    rows.push(detailsRow("Tags", pills));
  }
  if (parts.creator) rows.push(detailsRow("Creator", htmlText(parts.creator)));
  const gear = formatGearDescription(metadata.gearMake, metadata.gearModel);
  if (gear && !isPlaceholderGear(gear)) rows.push(detailsRow("Gear", htmlText(gear)));
  const toneType = toneTypeLabel(metadata.toneType);
  if (toneType) rows.push(detailsRow("Tone type", htmlText(toneType)));
  const architecture = parts.isIr ? "" : normalizeArchitectureBadge(metadata.architectureVersion || metadata.architecture_version || metadata.architecture || "");
  if (architecture) rows.push(detailsRow("Architecture", htmlText(architecture)));
  if (metadata.sampleRate) rows.push(detailsRow("Sample rate", htmlText(`${metadata.sampleRate} Hz`)));
  if (metadata.modelDate) rows.push(detailsRow("Date", htmlText(metadata.modelDate)));

  const showCard = hasTone3000Card(parts.cardMetadata);
  const rest: string[] = [];
  if (parts.id) rest.push(detailsRow("ID", `<span class="resource-browser-details-mono">${htmlText(parts.id)}</span>`));
  for (const [key, value] of Object.entries(metadata)) {
    if (!value || CURATED_KEYS.has(key) || (showCard && TONE3000_CARD_KEYS.has(key))) continue;
    const label = METADATA_LABELS[key] ?? key.replace(/_/g, " ").replace(/([A-Z])/g, " $1").trim();
    rest.push(detailsRow(label, metadataValue(key, String(value))));
  }
  const all = rest.length
    ? `<details${htmlAttrs({ class: "models-details-all", open: Boolean(parts.allOpen) })}><summary>All metadata</summary><table class="resource-browser-details-table"><tbody>${rest.join("")}</tbody></table></details>`
    : "";

  const actions: string[] = [];
  if (parts.canOpenTone3000) {
    actions.push(`<button${htmlAttrs({ class: "resource-browser-details-tone3000-btn", type: "button", ...parts.target, title: "Open this tone on the Tone 3000 tab, with the rest of its models" })}>Open on Tone3000</button>`);
  }
  if (parts.canIdentifyTone3000) {
    const label = parts.tone3000Matched ? "Look up on Tone3000" : "Identify on Tone3000";
    actions.push(`<button${htmlAttrs({ class: "resource-browser-details-tone3000-lookup-btn", type: "button", ...parts.target, title: `Find the Tone3000 model with the same ${parts.isIr ? "samples" : "weights"}, whatever this file is called, and take its tone's details` })}>${label}</button>`);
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
      title: res.fileMissing ? "Find the file this entry lost" : "Point this entry to a different file on disk",
    })}>${res.fileMissing ? "Locate file…" : "Change path…"}</button>`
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
 * open the full collection on the Tone3000 tab, the pack description, and shared metadata/tags.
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
  const noun = options.resourceType === "mixed" ? "items" : options.resourceType === "ir" ? "IRs" : "models";
  const allTags = Array.from(new Set(items.flatMap((item) => getResourceTags(item))));

  const infoRows: Array<[string, string]> = [];
  if (gear) {
    infoRows.push(["Gear", gear]);
  }
  if (platform) {
    infoRows.push(["Platform", platform]);
  }
  infoRows.push(["In your library", `${items.length} ${noun}`]);
  if (creator) {
    infoRows.push(["Author", creator]);
  }

  const tone3000Action = options.tone3000Title && options.representativeId
    ? `<button class="resource-browser-details-tone3000-btn" type="button" data-resource-id="${escapeHtml(options.representativeId)}"
               title="${escapeHtml(`Open "${options.tone3000Title}" on the Tone3000 tab, with the rest of its models`)}">
         Open on Tone3000
       </button>`
    : "";

  const metaHtml = infoRows.map(([label, value]) => `
    <span class="resource-browser-tone-metadata-badge">
      <span class="resource-browser-tone-metadata-label">${escapeHtml(label)}</span>
      <span class="resource-browser-tone-metadata-value">${escapeHtml(value)}</span>
    </span>
  `).join("");
  const tagsHtml = allTags.length
    ? allTags.map((tag) => `<span class="resource-browser-tone-details-tag">${escapeHtml(tag)}</span>`).join("")
    : `<span class="resource-browser-tone-details-tag is-empty">No tags</span>`;

  return `
    <div class="resource-browser-tone-details-panel resource-browser-pack-details-panel">
      ${showCard ? renderTone3000Card(metadata, { packLevel: true }) : ""}
      ${tone3000Action ? `<div>${tone3000Action}</div>` : ""}
      <div class="resource-browser-tone-metadata">${metaHtml}</div>
      <div class="resource-browser-tone-details-description">${escapeHtml(description || "No description provided.")}</div>
      <div class="resource-browser-tone-details-tags">${tagsHtml}</div>
    </div>
  `;
}

/** The details panel's and the row's "copy path": the file's path on this machine, or shown to copy by hand. */
export async function copyLibraryResourcePath(library: LibraryResource[], resourceId: string): Promise<void> {
  const resource = findResourceById(library, resourceId);
  if (!resource) {
    showNotification("Copy path failed", "Resource not found.");
    return;
  }

  const path = (resource.filePath ?? "").trim();
  if (!path) {
    showNotification("Copy path unavailable", "This resource does not have a local file path.");
    return;
  }

  try {
    await copyTextToClipboard(path);
    showNotification("Path copied", path);
  } catch {
    const promptResult = await showPrompt("Copy this path by hand:", path, { title: "Copy Path" });
    if (promptResult === null) {
      showNotification("Copy cancelled", "Local path was not copied.");
      return;
    }
    showNotification("Path ready", "Local resource path is shown for manual copy.");
  }
}
