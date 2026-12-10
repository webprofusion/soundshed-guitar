/**
 * Markup for one file in the Folder tab, and the tag-filter bar above the list.
 *
 * These are free functions taking everything they draw from, rather than
 * methods on the tab: the virtualised list rebuilds a row on every scroll, and
 * a builder that cannot reach tab state is one that cannot quietly depend on
 * when it is called.
 */

import { uiState } from "../state.js";
import { getActiveChainResources } from "../settings/resourceUsage.js";
import { escapeHtml, findResourceById } from "../utils.js";
import { getPlaySvg } from "../iconAssets.js";
import { DOUBLE_CLICK_SELECTS_ATTR, formatBytes, formatGearDescription, formatMetadataLabel, getResourceTags, normalizeNamArchitectureBadge, renderResourceMetaParts, splitTagValues } from "./helpers.js";
import { libraryThumbnailAttr, libraryThumbnailSlot } from "./libraryThumbnails.js";
import { renderCompactTagBar, type TagCountEntry } from "./tagBar.js";
import { renderTone3000Card } from "./tone3000Card.js";
import type { FolderListingFile, ResourceType } from "./types.js";
import type { LibraryResource } from "../types.js";

/** What a row needs to know about the tab around it. */
export interface FolderRowState {
  /** The type the modal was opened for; only a matching file gets a select button. */
  wantedResourceType: ResourceType | null;
  /** True when rendered in standalone Tones → Local Folders (never tied to a modal slot). */
  isStandalone?: boolean;
  /** True when listing recursive/health results from LocalResourceIndex across subfolders. */
  isIndexedSearch?: boolean;
  /** Current base folder path (for showing compact relative paths on recursive results). */
  basePath?: string;
  /** Selected paths when multi-select bulk mode is enabled (Tones → Local Folders). */
  selectedPaths?: Set<string>;
  previewPath: string | null;
  selectedPath: string;
  expandedPath: string | null;
  /** Normalized path of the subfolder we just navigated back out of, if any. */
  lastVisitedDirPath?: string | null;
  isResourceFavorite(resourceId: string): boolean;
  /**
   * The Tone3000 side of the details panel, when the Tone3000 feature is on: whether the file can
   * be looked up by its content hash, and what a lookup this session found for it.
   */
  tone3000?: {
    canLookUp(file: FolderListingFile): boolean;
    metadataFor(path: string): Record<string, string> | undefined;
  };
}

/** Whether this file is already in the resource library, and under which id. */
export function folderFileLibraryMatch(file: FolderListingFile): { inLibrary: boolean; id: string } {
  const resources = uiState.resourceLibrary[file.resourceType] ?? [];
  const target = file.path.replace(/\\/g, "/").toLowerCase();
  const match = resources.find((res) => (res.filePath ?? "").replace(/\\/g, "/").toLowerCase() === target);
  if (match) return { inLibrary: true, id: match.id };
  if (file.alreadyInLibrary) return { inLibrary: true, id: file.libraryId ?? "" };
  return { inLibrary: false, id: "" };
}

/**
 * The tags to show on a file: the library's, once it has been imported, and
 * otherwise whatever the file's own metadata carries.
 */
export function getFolderFileTags(file: FolderListingFile): string[] {
  const match = folderFileLibraryMatch(file);
  if (match.inLibrary && match.id) {
    const resources = uiState.resourceLibrary[file.resourceType] ?? [];
    const resource = findResourceById(resources, match.id);
    if (resource) {
      return getResourceTags(resource);
    }
  }

  const metadata = file.metadata ?? {};
  const tagSources = [metadata.tags, metadata.tag, metadata.toneTags, metadata.categories]
    .filter((value): value is string => typeof value === "string");
  const tags = new Set<string>();
  (file.tags ?? []).forEach((tag) => {
    if (tag) tags.add(tag);
  });
  tagSources.forEach((raw) => {
    splitTagValues(raw).forEach((tag) => tags.add(tag));
  });
  return Array.from(tags);
}

export function renderFolderTagFilters(
  bar: HTMLElement | null,
  availableTagCounts: TagCountEntry[],
  activeTags: Set<string>,
  showManageButton = true,
): void {
  renderCompactTagBar(bar, {
    tagCounts: availableTagCounts,
    activeTags,
    maxInline: 12,
    showManageButton,
  });
}

/**
 * The Tone3000 details to show for a file: what a lookup found this session, or else its library
 * entry's, when that came from Tone3000 or was matched there.
 */
export function folderFileTone3000Details(file: FolderListingFile, state: FolderRowState): Record<string, string> | undefined {
  const found = state.tone3000?.metadataFor(file.path);
  if (found) {
    return found;
  }
  if (file.externalMetadata?.toneId) {
    return file.externalMetadata;
  }
  const match = folderFileLibraryMatch(file);
  const entry = match.id ? findResourceById(uiState.resourceLibrary[file.resourceType] ?? [], match.id) : undefined;
  return entry?.metadata?.toneId ? entry.metadata : undefined;
}

export function renderFolderFileDetails(file: FolderListingFile, state?: FolderRowState): string {
  const metadata = file.metadata ?? {};
  const rows: string[] = [];
  const tone3000 = state?.tone3000 ? folderFileTone3000Details(file, state) : undefined;
  const lookup = state?.tone3000?.canLookUp(file) && !tone3000
    ? `<button class="resource-browser-details-tone3000-lookup-btn" type="button" data-path="${escapeHtml(file.path)}"
               title="Match a Tone3000 model with the same ${file.resourceType === "ir" ? "samples" : "weights"}, whatever this file is called, and show its tone's details">
         Match on Tone3000
       </button>`
    : "";
  const openToneAction = tone3000?.toneId && state?.isStandalone
    ? `<button class="resource-browser-details-tone3000-btn" type="button" data-path="${escapeHtml(file.path)}" title="Open this tone in the Tone 3000 tab">Open "${escapeHtml(tone3000.toneTitle || tone3000.groupName || `Tone #${tone3000.toneId}`)}" in Tone3000</button>`
    : "";
  rows.push(`<tr><td class="resource-browser-details-label">File Path</td><td class="resource-browser-details-value"><span class="resource-browser-details-path-group"><button class="resource-browser-action-icon-btn resource-browser-local-path-copy-btn" type="button" data-path="${escapeHtml(file.path)}" title="Copy file path" aria-label="Copy file path"><svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg></button><button class="resource-browser-action-icon-btn resource-browser-reveal-path-btn" type="button" data-path="${escapeHtml(file.path)}" title="Show in Explorer / Finder" aria-label="Show in folder"><svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg></button><span class="resource-browser-details-mono">${escapeHtml(file.path)}</span></span></td></tr>`);
  if (typeof file.sizeBytes === "number" && file.sizeBytes > 0) {
    rows.push(`<tr><td class="resource-browser-details-label">Size</td><td class="resource-browser-details-value">${escapeHtml(formatBytes(file.sizeBytes))}</td></tr>`);
  }
  if (file.otherLocations && file.otherLocations.length > 0) {
    const locsHtml = file.otherLocations
      .map((loc) => `<div class="resource-browser-details-path-group"><button class="resource-browser-action-icon-btn resource-browser-reveal-path-btn" type="button" data-path="${escapeHtml(loc)}" title="Show copy in Explorer / Finder">📁</button><span class="resource-browser-details-mono">${escapeHtml(loc)}</span></div>`)
      .join("");
    rows.push(`<tr><td class="resource-browser-details-label">Other Copies</td><td class="resource-browser-details-value">${locsHtml}</td></tr>`);
  }
  const tags = getFolderFileTags(file);
  if (tags.length > 0) {
    rows.push(`<tr><td class="resource-browser-details-label">Tags</td><td class="resource-browser-details-value">${tags.map((t) => `<button type="button" class="resource-browser-tag-pill resource-browser-tag-pill--clickable" data-filter-tag="${escapeHtml(t)}">${escapeHtml(t)}</button>`).join(" ")}</td></tr>`);
  }
  for (const [key, value] of Object.entries(metadata)) {
    if (!value) continue;
    const label = formatMetadataLabel(key);
    rows.push(`<tr><td class="resource-browser-details-label">${escapeHtml(label)}</td><td class="resource-browser-details-value">${escapeHtml(value)}</td></tr>`);
  }
  return `
      <div class="resource-browser-item-details-panel">
        ${renderTone3000Card(tone3000)}
        ${openToneAction}
        ${lookup}
        <table class="resource-browser-details-table"><tbody>${rows.join("")}</tbody></table>
      </div>
    `;
}

/** The library entry for a file that is in the library. */
export function folderFileLibraryEntry(file: FolderListingFile): LibraryResource | undefined {
  const match = folderFileLibraryMatch(file);
  return match.id ? findResourceById(uiState.resourceLibrary[file.resourceType] ?? [], match.id) : undefined;
}

/** One file's row; `groupMember` draws it under its tone's header (folderGroups.ts). */
export function renderFolderFileRow(file: FolderListingFile, state: FolderRowState, groupMember = false): string {
  const metadata = file.metadata ?? {};
  const match = folderFileLibraryMatch(file);
  // The type only says something when it is not what the browser was opened for:
  // those files are listed, but cannot be selected.
  const typeLabel = state.wantedResourceType === file.resourceType ? "" : file.resourceType === "ir" ? "IR / Cab" : "NAM";
  const isNam = file.resourceType === "nam";
  const extra: string[] = [];
  if (!isNam && metadata.channels) extra.push(`${metadata.channels} ch`);
  if (!isNam && metadata.durationSec) extra.push(`${metadata.durationSec} s`);
  if (metadata.sampleRate) extra.push(`${metadata.sampleRate} Hz`);
  const architecture = isNam
    ? normalizeNamArchitectureBadge(metadata.architectureVersion || metadata.architecture_version || metadata.architecture || "")
    : "";
  let metaParts = renderResourceMetaParts({
    category: typeLabel,
    architecture,
    gear: isNam ? formatGearDescription(metadata.gearMake, metadata.gearModel) : "",
    toneType: isNam ? metadata.toneType : "",
    extra,
    tags: getFolderFileTags(file),
  });
  if (file.metadataPending && !metaParts) {
    metaParts = `<span class="resource-browser-meta-pending" title="Reading metadata…">…</span>`;
  }

  const activeChain = getActiveChainResources();
  const isActiveInChain = activeChain.paths.has(file.path.replace(/\\/g, "/").toLowerCase())
    || (Boolean(match.id) && activeChain.keys.has(`${file.resourceType}:${match.id}`));

  const indexStatus = file.indexStatus ?? "present";
  const isUnavailable = indexStatus === "missing" || indexStatus === "offline";
  const statusBadges: string[] = [];
  if (isActiveInChain) {
    statusBadges.push(`<span class="resource-browser-badge resource-browser-badge--live" title="Currently loaded in the active signal chain">ACTIVE</span>`);
  }
  if (indexStatus === "offline") {
    statusBadges.push(`<span class="resource-browser-badge resource-browser-badge--warn" title="Drive or folder is currently offline">Offline</span>`);
  } else if (indexStatus === "missing") {
    const movedTitle = file.movedOrHasOtherCopy
      ? "File disappeared here, but an identical copy exists elsewhere in your index"
      : "File is missing on disk; metadata is kept until manually removed";
    statusBadges.push(`<span class="resource-browser-badge resource-browser-badge--warn" title="${movedTitle}">${file.movedOrHasOtherCopy ? "Moved" : "Missing"}</span>`);
  }
  if ((file.duplicateCount ?? 0) > 1) {
    statusBadges.push(`<span class="resource-browser-badge" title="${file.duplicateCount} identical copies indexed across Local Folders">Dup ×${file.duplicateCount}</span>`);
  }
  if (match.inLibrary) {
    const libTitle = file.libraryCrossRef
      ? "Matched in Resource Library by content hash (click to view in Resource Library)"
      : "In Resource Library (click to view in Resource Library)";
    statusBadges.push(state.isStandalone
      ? `<button type="button" class="resource-browser-badge resource-browser-badge--accent resource-browser-badge--clickable" data-jump-library-name="${escapeHtml(file.displayName || file.name)}" title="${libTitle}">In Library</button>`
      : `<span class="resource-browser-badge resource-browser-badge--accent" title="${libTitle}">In Library</span>`);
  }
  const badgeHtml = statusBadges.length ? `<span class="resource-browser-item-badges">${statusBadges.join("")}</span>` : "";

  const isFav = Boolean(match.id) && state.isResourceFavorite(match.id);
  const favBtn = isUnavailable
    ? ""
    : `<button class="resource-browser-action-icon-btn resource-browser-item-fav-toggle${isFav ? " is-active" : ""}" type="button" data-path="${escapeHtml(file.path)}" data-resource-type="${escapeHtml(file.resourceType)}" title="${isFav ? "Remove from favourites" : "Add to favourites"}" aria-pressed="${isFav ? "true" : "false"}" aria-label="Toggle favourite">${isFav ? "★" : "☆"}</button>`;

  const typeMatches = !state.isStandalone && state.wantedResourceType === file.resourceType;
  const isPreviewing = state.previewPath === file.path;
  const isSelected = state.selectedPath === file.path;
  const selectPreviewBtn = state.isStandalone
    ? (!isUnavailable
      ? `<button class="resource-browser-action-icon-btn resource-browser-folder-quick-load" type="button" data-path="${escapeHtml(file.path)}" title="Load into selected or first compatible signal chain node" aria-label="Load into signal chain">${getPlaySvg()}</button>`
      : `<span class="resource-browser-item-action-spacer" aria-hidden="true"></span>`)
    : (typeMatches && !isUnavailable
      ? `<button class="resource-browser-action-icon-btn resource-browser-folder-select-preview${isSelected ? " is-active" : ""}" type="button" ${DOUBLE_CLICK_SELECTS_ATTR} data-path="${escapeHtml(file.path)}" title="Select in effect (does not close modal)" aria-label="Select in effect" aria-pressed="${isSelected ? "true" : "false"}">${getPlaySvg()}</button>`
      : `<span class="resource-browser-item-action-spacer" aria-hidden="true"></span>`);

  const checkboxHtml = state.selectedPaths
    ? `<input type="checkbox" class="tones-library-row-check tones-folder-row-check" data-path="${escapeHtml(file.path)}" aria-label="Select ${escapeHtml(file.displayName || file.name)}"${state.selectedPaths.has(file.path) ? " checked" : ""} />`
    : "";

  const displayTitle = file.displayName && file.displayName.trim() ? file.displayName.trim() : file.name;
  let relFolderHtml = "";
  if (state.isIndexedSearch) {
    const slash = Math.max(file.path.lastIndexOf("/"), file.path.lastIndexOf("\\"));
    const parent = slash > 0 ? file.path.slice(0, slash) : "";
    if (parent) {
      let shortParent = parent;
      if (state.basePath) {
        const nb = state.basePath.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
        const np = parent.replace(/\\/g, "/");
        if (np.toLowerCase().startsWith(`${nb}/`)) shortParent = np.slice(nb.length + 1);
      }
      relFolderHtml = ` <span class="resource-browser-folder-relpath" title="${escapeHtml(parent)}">· ${escapeHtml(shortParent)} <button type="button" class="resource-browser-folder-jump-btn" data-jump-folder="${escapeHtml(parent)}" title="Open this file's folder">Open folder</button></span>`;
    }
  }

  // A file in the library shows its entry's tone picture, as the Library tab does; one that is not
  // shows the picture of the Tone3000 tone a lookup matched it to (or its own metadata names).
  const libraryEntry = match.id ? findResourceById(uiState.resourceLibrary[file.resourceType] ?? [], match.id) : undefined;
  const tone3000Picture = (state.tone3000 ? folderFileTone3000Details(file, state)?.imageUrl : undefined) ?? metadata.imageUrl;
  const isExpanded = state.expandedPath === file.path;
  const detailsBtn = `<button class="resource-browser-action-icon-btn resource-browser-item-details-btn" type="button" data-path="${escapeHtml(file.path)}" title="${isExpanded ? "Hide details" : "Show details"}" aria-expanded="${isExpanded ? "true" : "false"}" aria-label="File details">ℹ</button>`;
  const editBtn = isUnavailable
    ? (file.indexEntryId
      ? `<button class="resource-browser-action-icon-btn resource-browser-item-remove-index-btn" type="button" data-entry-id="${escapeHtml(file.indexEntryId)}" title="Remove missing entry from local index" aria-label="Remove from index">✕</button>`
      : "")
    : `<button class="resource-browser-action-icon-btn resource-browser-item-edit-btn" type="button" data-path="${escapeHtml(file.path)}" data-resource-type="${escapeHtml(file.resourceType)}" title="Edit name, category and tags" aria-label="Edit resource"><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 1 1 3 3L7 19l-4 1 1-4Z"/></svg></button>`;

  return `
      <div class="resource-browser-folder-entry${groupMember ? " is-group-member" : ""}${isExpanded ? " is-details-expanded" : ""}${isPreviewing ? " is-previewing" : ""}${isUnavailable ? " is-unavailable" : ""}${isActiveInChain ? " is-active-in-chain" : ""}" data-kind="file" data-path="${escapeHtml(file.path)}"${isUnavailable ? ` data-unavailable="true"` : ""}>
        <div class="results-item resource-browser-item resource-browser-folder-file-row"${libraryThumbnailAttr(file.resourceType, libraryEntry)}>${checkboxHtml}${libraryThumbnailSlot(file.resourceType, libraryEntry, tone3000Picture)}
          <div class="results-item-main resource-browser-item-info">
            <div class="results-item-title resource-browser-item-title">${escapeHtml(displayTitle)}${badgeHtml}${relFolderHtml}</div>
            <div class="results-item-meta resource-browser-item-meta">${metaParts}</div>
          </div>
          <div class="resource-browser-item-actions">
            ${selectPreviewBtn}
            ${favBtn}
            ${editBtn}
            ${detailsBtn}
          </div>
        </div>
        ${isExpanded ? renderFolderFileDetails(file, state) : ""}
      </div>
    `;
}
