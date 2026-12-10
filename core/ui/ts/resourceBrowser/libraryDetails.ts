/**
 * The Library tab's details panel (the row's ℹ): a resource's id, file, tags and metadata,
 * and, for a model that came from Tone3000, a way back to its tone on the Tone3000 tab, where
 * the rest of the pack can be auditioned and imported. A model from anywhere else can be looked
 * up on Tone3000 by its content hash (tone3000ContentHash.ts). A model with a Tone3000 tone, by
 * import or by that lookup, opens with the tone's card: picture, title, creator, ids and links.
 */

import type { LibraryResource } from "../types.js";
import { showNotification } from "../notifications.js";
import { showPrompt } from "../dialogs.js";
import { copyTextToClipboard, escapeHtml, findResourceById } from "../utils.js";
import { formatBytes, getResourceCreator, getResourceTags } from "./helpers.js";
import { hasTone3000Card, renderTone3000Card, TONE3000_CARD_KEYS } from "./tone3000Card.js";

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

export interface LibraryDetailsOptions {
  /** The title of the Tone3000 tone the resource came from, when the Tone3000 tab can open it. */
  tone3000Title?: string;
  /** Offer to look the resource up on Tone3000 by its content hash. */
  tone3000Lookup?: boolean;
}

export function renderLibraryItemDetailsPanel(res: LibraryResource, options: LibraryDetailsOptions = {}): string {
  const metadata = res.metadata ?? {};
  const description = (res.description ?? "").trim();
  const rows: string[] = [];

  rows.push(`
    <tr>
      <td class="resource-browser-details-label">ID</td>
      <td class="resource-browser-details-value resource-browser-details-mono">${escapeHtml(res.id)}</td>
    </tr>
  `);

  const filePath = (res.filePath ?? "").trim();
  if (filePath) {
    const isLocalFile = res.inAppData === false;
    const changePathBtn = isLocalFile
      ? `<button class="btn btn-secondary resource-browser-change-path-btn" type="button" data-resource-id="${escapeHtml(res.id)}" data-resource-path="${escapeHtml(filePath)}" title="${res.fileMissing ? "Locate missing local file" : "Point this entry to a different file on disk"}">${res.fileMissing ? "Locate File…" : "Change Path…"}</button>`
      : "";
    rows.push(`
      <tr>
        <td class="resource-browser-details-label">File Path</td>
        <td class="resource-browser-details-value">
          <span class="resource-browser-details-path-group">
            <button class="resource-browser-action-icon-btn resource-browser-local-path-copy-btn" type="button" data-resource-id="${escapeHtml(res.id)}" title="Copy local file path" aria-label="Copy local file path"><svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg></button>
            <button class="resource-browser-action-icon-btn resource-browser-reveal-path-btn" type="button" data-path="${escapeHtml(filePath)}" title="Show in Explorer / Finder" aria-label="Show in folder"><svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg></button>
            <span class="resource-browser-details-mono">${escapeHtml(filePath)}</span>
            ${changePathBtn}
          </span>
        </td>
      </tr>
    `);
  }

  if (typeof res.fileSizeBytes === "number" && res.fileSizeBytes > 0) {
    const storageNote = res.inAppData ? " (App Data)" : " (Local Disk)";
    rows.push(`
      <tr>
        <td class="resource-browser-details-label">File Size</td>
        <td class="resource-browser-details-value">${escapeHtml(formatBytes(res.fileSizeBytes))}${escapeHtml(storageNote)}</td>
      </tr>
    `);
  }

  if (res.inUse && Array.isArray(res.usedBy) && res.usedBy.length > 0) {
    const extra = (res.usedByCount ?? res.usedBy.length) - res.usedBy.length;
    const pills = res.usedBy.map((name) => `<span class="resource-browser-tag-pill">${escapeHtml(name)}</span>`).join(" ");
    const more = extra > 0 ? ` <span class="resource-browser-details-more">+${extra} more</span>` : "";
    rows.push(`
      <tr>
        <td class="resource-browser-details-label">Used By</td>
        <td class="resource-browser-details-value">${pills}${more}</td>
      </tr>
    `);
  }

  const tags = getResourceTags(res);
  if (tags.length > 0) {
    rows.push(`
      <tr>
        <td class="resource-browser-details-label">Tags</td>
        <td class="resource-browser-details-value">${tags.map((tag) => `<button type="button" class="resource-browser-tag-pill resource-browser-tag-pill--clickable" data-filter-tag="${escapeHtml(tag)}" title="Filter by &quot;${escapeHtml(tag)}&quot;">${escapeHtml(tag)}</button>`).join(" ")}</td>
      </tr>
    `);
  }

  const showCard = hasTone3000Card(metadata);
  for (const [key, value] of Object.entries(metadata)) {
    if (!value || (showCard && TONE3000_CARD_KEYS.has(key))) continue;
    const label = METADATA_LABELS[key] ?? key.replace(/_/g, " ").replace(/([A-Z])/g, " $1").trim();
    let displayValue: string;
    if (key === "sourceUrl" && value.startsWith("http")) {
      displayValue = `<a class="resource-browser-details-link" href="${escapeHtml(value)}" target="_blank" rel="noopener noreferrer">${escapeHtml(value)}</a>`;
    } else if (key === "contentHash") {
      displayValue = `<span class="resource-browser-details-mono" title="${escapeHtml(value)}">${escapeHtml(value.slice(0, value.indexOf(":") + 13))}…</span>`;
    } else if (key === "tone3000MatchedBy" && value === "contentHash") {
      displayValue = "Found by content hash";
    } else {
      displayValue = escapeHtml(value);
    }
    rows.push(`
      <tr>
        <td class="resource-browser-details-label">${escapeHtml(label)}</td>
        <td class="resource-browser-details-value">${displayValue}</td>
      </tr>
    `);
  }

  const tone3000Action = options.tone3000Title
    ? `<button class="resource-browser-details-tone3000-btn" type="button" data-resource-id="${escapeHtml(res.id)}"
               title="Open this model's tone on the Tone3000 tab, with the rest of its models">
         Open "${escapeHtml(options.tone3000Title)}" in Tone3000
       </button>`
    : "";

  const tone3000Lookup = options.tone3000Lookup
    ? `<button class="resource-browser-details-tone3000-lookup-btn" type="button" data-resource-id="${escapeHtml(res.id)}"
               title="Match a Tone3000 model with the same ${res.metadata?.contentHash?.startsWith("ir-") ? "samples" : "weights"}, whatever this file is called, and take its tone's details">
         Match on Tone3000
       </button>`
    : "";

  return `
    <div class="resource-browser-item-details-panel">
      ${showCard ? renderTone3000Card(metadata) : ""}
      ${tone3000Action}
      ${tone3000Lookup}
      ${description ? `<p class="resource-browser-details-description">${escapeHtml(description)}</p>` : ""}
      <table class="resource-browser-details-table">
        <tbody>
          ${rows.join("")}
        </tbody>
      </table>
    </div>
  `;
}

export interface LibraryPackDetailsOptions {
  /** The title of the Tone3000 tone the pack came from, when the Tone3000 tab can open it. */
  tone3000Title?: string;
  /** The library resource id used to open the pack in Tone3000. */
  representativeId?: string;
  resourceType?: string;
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
  const noun = options.resourceType === "ir" ? "IRs" : "models";
  const allTags = Array.from(new Set(items.flatMap((item) => getResourceTags(item))));

  const infoRows: Array<[string, string]> = [];
  if (gear) {
    infoRows.push(["Gear", gear]);
  }
  if (platform) {
    infoRows.push(["Platform", platform]);
  }
  infoRows.push(["In Library", `${items.length} ${noun}`]);
  if (creator) {
    infoRows.push(["Author", creator]);
  }

  const tone3000Action = options.tone3000Title && options.representativeId
    ? `<button class="resource-browser-details-tone3000-btn" type="button" data-resource-id="${escapeHtml(options.representativeId)}"
               title="Open this pack's tone on the Tone3000 tab, with the rest of its models">
         Open "${escapeHtml(options.tone3000Title)}" in Tone3000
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
