/**
 * Row and pack detail rendering helpers for Tones → Resource Library.
 */

import { Features, isFeatureEnabled } from "../featureFlags.js";
import { getPlaySvg } from "../iconAssets.js";
import { deduplicateResourcesByHashAndPath } from "../resourceDedup.js";
import {
  formatBytes,
  formatGearDescription,
  getResourceCreator,
  getResourceTags,
  normalizeArchitectureBadge,
  normalizeFilterValue,
  renderResourceMetaParts,
} from "../resourceBrowser/helpers.js";
import {
  renderLibraryItemDetailsPanel,
  renderLibraryPackDetailsPanel,
} from "../resourceBrowser/libraryDetails.js";
import { libraryThumbnailAttr, libraryThumbnailSlot } from "../resourceBrowser/libraryThumbnails.js";
import { inferResourceOrigin } from "../settings/libraryData.js";
import { uiState } from "../state.js";
import { canLookUpOnTone3000 } from "../tone3000ContentHash.js";
import { tone3000ToneFromResource } from "../tone3000Shared.js";
import type { LibraryResource } from "../types.js";
import { escapeHtml } from "../utils.js";
import type { TypedResource } from "./resourcesTabActions.js";

export function getAllTypedLibraryResources(): TypedResource[] {
  const out: TypedResource[] = [];
  for (const resourceType of ["nam", "ir"] as const) {
    const raw = uiState.resourceLibrary[resourceType] ?? [];
    const deduped = deduplicateResourcesByHashAndPath(raw).deduped;
    for (const res of deduped) {
      out.push(Object.assign({}, res, { _resourceType: resourceType }));
    }
  }
  return out;
}

export function populateLibraryFilterSelects(
  typeFiltered: TypedResource[],
  categorySelect: HTMLSelectElement | null,
  creatorSelect: HTMLSelectElement | null,
  archSelect: HTMLSelectElement | null,
  typeFilterValue: string,
  prevCreator: string,
): string {
  const categories = Array.from(
    new Set(typeFiltered.map((res) => (res.category ?? "").trim() || "Uncategorized")),
  ).sort((a, b) => a.localeCompare(b));
  if (categorySelect) {
    const prev = categorySelect.value;
    categorySelect.innerHTML = [
      `<option value="all">All Categories</option>`,
      ...categories.map((cat) => `<option value="${escapeHtml(cat)}">${escapeHtml(cat)}</option>`),
    ].join("");
    categorySelect.value = prev !== "all" && categories.includes(prev) ? prev : "all";
  }

  let nextCreator = prevCreator || "all";
  if (creatorSelect) {
    const creators = Array.from(
      new Set(typeFiltered.map((res) => getResourceCreator(res)).filter(Boolean)),
    ).sort((a, b) => a.localeCompare(b));
    creatorSelect.innerHTML = [
      `<option value="all">All Creators</option>`,
      ...creators.map((c) => `<option value="${escapeHtml(c)}">${escapeHtml(c)}</option>`),
    ].join("");
    creatorSelect.value = creators.includes(nextCreator) ? nextCreator : "all";
    nextCreator = creatorSelect.value;
  }

  if (archSelect) {
    const showArch = typeFilterValue !== "ir";
    archSelect.hidden = !showArch;
    if (!showArch) archSelect.value = "all";
  }
  return nextCreator;
}

export interface LibraryRowRenderContext {
  categoryFilter: string;
  typeFilter: string;
  selectedKeys: Set<string>;
  usedResources: Set<string>;
  activeChain: { keys: Set<string>; paths: Set<string> };
  expandedItemId: string | null;
  isFavorite: (id: string) => boolean;
  isBuiltIn: (res: LibraryResource) => boolean;
}

function getArchitecture(res: LibraryResource): string {
  const md = res.metadata ?? {};
  return normalizeArchitectureBadge(md.architectureVersion || md.architecture_version || md.architecture || "");
}

export function renderLibraryResourceRow(
  res: TypedResource,
  titleInPack: string | undefined,
  ctx: LibraryRowRenderContext,
): string {
  const resourceType = res._resourceType;
  const title = titleInPack ?? (res.name?.trim() || res.id);
  const categoryLabel = (res.category ?? "").trim() || "Uncategorized";
  const metadata = res.metadata ?? {};
  const arch = resourceType === "nam" ? getArchitecture(res) : "";
  const originLabel = inferResourceOrigin(res.filePath ?? "", metadata, res.inAppData);
  const sizeStr = res.fileSizeBytes && res.fileSizeBytes > 0 ? formatBytes(res.fileSizeBytes) : "";
  const metaParts = renderResourceMetaParts({
    category: ctx.categoryFilter === "all" ? categoryLabel : "",
    creator: getResourceCreator(res),
    architecture: arch,
    gear: formatGearDescription(metadata.gearMake, metadata.gearModel),
    toneType: metadata.toneType,
    extra: [
      ctx.typeFilter === "all" ? (resourceType === "ir" ? "IR" : "NAM") : "",
      originLabel,
      sizeStr,
      res.fileMissing ? "Missing File" : "",
    ].filter(Boolean),
    tags: getResourceTags(res),
  });

  const isFav = ctx.isFavorite(res.id);
  const safeId = escapeHtml(res.id);
  const safeType = escapeHtml(resourceType);
  const safeName = escapeHtml(res.name?.trim() || res.id);
  const builtIn = ctx.isBuiltIn(res);
  const rowKey = `${resourceType}:${res.id}`;
  const isChecked = ctx.selectedKeys.has(rowKey);
  const isInUse = ctx.usedResources.has(rowKey);
  const isActiveInChain = ctx.activeChain.keys.has(rowKey)
    || (Boolean(res.filePath) && ctx.activeChain.paths.has(res.filePath.replace(/\\/g, "/").toLowerCase()));
  const isDetailsExpanded = ctx.expandedItemId === rowKey;
  const inPack = titleInPack !== undefined;
  const thumbAttr = inPack ? "" : libraryThumbnailAttr(resourceType, res);
  const thumbSlot = inPack ? "" : libraryThumbnailSlot(resourceType, res);

  const checkboxHtml = builtIn
    ? ""
    : `<input type="checkbox" class="tones-library-row-check" data-key="${escapeHtml(rowKey)}" aria-label="Select ${safeName}"${isChecked ? " checked" : ""} />`;
  const loadAction = `<button class="resource-browser-action-icon-btn tones-library-quick-load" type="button" data-resource-id="${safeId}" data-resource-type="${safeType}" data-resource-name="${safeName}" title="Load into selected or first compatible signal chain node" aria-label="Load into signal chain">${getPlaySvg()}</button>`;
  const favoriteAction = `<button class="resource-browser-action-icon-btn resource-browser-item-fav-toggle${isFav ? " is-active" : ""}" type="button" data-resource-id="${safeId}" data-resource-type="${safeType}" title="${isFav ? "Remove from favourites" : "Add to favourites"}" aria-label="Toggle favourite">${isFav ? "★" : "☆"}</button>`;
  const editAction = builtIn
    ? `<span class="resource-browser-item-action-spacer" aria-hidden="true"></span>`
    : `<button class="resource-browser-action-icon-btn resource-browser-item-edit-btn" type="button" data-resource-id="${safeId}" data-resource-type="${safeType}" title="Edit name, category and tags" aria-label="Edit name, category and tags"><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 1 1 3 3L7 19l-4 1 1-4Z"/></svg></button>`;
  const deleteAction = builtIn
    ? `<span class="resource-browser-item-action-spacer" aria-hidden="true"></span>`
    : `<button class="resource-browser-action-icon-btn resource-browser-item-delete-btn"${isInUse ? " disabled" : ""} type="button" data-resource-id="${safeId}" data-resource-type="${safeType}" title="${isInUse ? "In use by a preset or blend" : "Delete from resource library"}" aria-label="Delete from resource library"><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/></svg></button>`;

  const detailsHtml = isDetailsExpanded
    ? renderLibraryItemDetailsPanel(res, {
        tone3000Title: isFeatureEnabled(Features.Tone3000) ? tone3000ToneFromResource(res)?.title : undefined,
        tone3000Lookup: isFeatureEnabled(Features.Tone3000) && canLookUpOnTone3000(res),
      })
    : "";

  const badges: string[] = [];
  if (isActiveInChain) {
    badges.push(`<span class="resource-browser-badge resource-browser-badge--live" title="Currently loaded in the active signal chain">ACTIVE</span>`);
  }
  if (isInUse) {
    const usedTip = res.usedBy?.length ? `Used by ${res.usedBy.join(", ")}` : "Used by a preset or blend";
    badges.push(`<span class="resource-browser-badge resource-browser-badge--accent" title="${escapeHtml(usedTip)}">IN USE</span>`);
  }
  const badgeHtml = badges.length ? ` <span class="resource-browser-item-badges">${badges.join("")}</span>` : "";

  return [
    `<div class="resource-browser-library-entry${isDetailsExpanded ? " is-details-expanded" : ""}" data-source="library">`,
    `  <div class="results-item resource-browser-item resource-browser-item-row${isActiveInChain ? " is-active-in-chain" : ""}" data-resource-drag-item="true" data-resource-id="${safeId}" data-resource-type="${safeType}" data-resource-name="${safeName}"${thumbAttr}>${checkboxHtml}${thumbSlot}`,
    `    <div class="results-item-main resource-browser-item-info">`,
    `      <div class="results-item-title resource-browser-item-title">${escapeHtml(title)}${badgeHtml}</div>`,
    `      <div class="results-item-meta resource-browser-item-meta">${metaParts}</div>`,
    `    </div>`,
    `    <div class="resource-browser-item-actions">`,
    `      ${loadAction}`,
    `      ${favoriteAction}`,
    `      ${editAction}`,
    `      <button class="resource-browser-action-icon-btn resource-browser-item-details-btn" type="button" data-resource-id="${safeId}" data-resource-type="${safeType}" title="${isDetailsExpanded ? "Hide details" : "Show details"}" aria-expanded="${isDetailsExpanded ? "true" : "false"}" aria-label="Resource details">ℹ</button>`,
    `      ${deleteAction}`,
    `    </div>`,
    `  </div>`,
    `  ${detailsHtml}`,
    `</div>`,
  ].join("\n");
}

export interface LibraryFilterSpec {
  query: string;
  architecture: string;
  creator: string;
  sourceFilter: string;
  usageFilter: string;
  sortMode: string;
  favoritesOnly: boolean;
  activeTags: string[];
  usedResources: Set<string>;
  isFavorite: (id: string) => boolean;
}

export function filterAndSortLibraryResources(
  categoryScoped: TypedResource[],
  spec: LibraryFilterSpec,
): TypedResource[] {
  let filtered = categoryScoped;
  if (spec.architecture !== "all") {
    filtered = filtered.filter((res) => res._resourceType === "nam" && getArchitecture(res) === spec.architecture);
  }
  if (spec.creator !== "all") {
    const normCreator = normalizeFilterValue(spec.creator);
    filtered = filtered.filter((res) => normalizeFilterValue(getResourceCreator(res)) === normCreator);
  }
  if (spec.sourceFilter !== "all") {
    filtered = filtered.filter(
      (res) => inferResourceOrigin(res.filePath ?? "", res.metadata, res.inAppData).toLowerCase() === spec.sourceFilter,
    );
  }
  if (spec.usageFilter === "used") {
    filtered = filtered.filter((res) => spec.usedResources.has(`${res._resourceType}:${res.id}`));
  } else if (spec.usageFilter === "unused") {
    filtered = filtered.filter((res) => !spec.usedResources.has(`${res._resourceType}:${res.id}`));
  } else if (spec.usageFilter === "missing") {
    filtered = filtered.filter((res) => Boolean(res.fileMissing));
  }
  if (spec.activeTags.length > 0) {
    filtered = filtered.filter((res) => {
      const resourceTags = getResourceTags(res).map(normalizeFilterValue);
      return spec.activeTags.every((tag) => resourceTags.includes(normalizeFilterValue(tag)));
    });
  }
  if (spec.favoritesOnly) {
    filtered = filtered.filter((res) => spec.isFavorite(res.id));
  }
  if (spec.query) {
    filtered = filtered.filter((res) => {
      const md = res.metadata ?? {};
      const haystack = [
        res.name,
        res.id,
        res.category,
        res.description,
        res.filePath,
        md.gearMake,
        md.gearModel,
        md.toneTitle,
        getResourceCreator(res),
        ...getResourceTags(res),
      ].join(" ").toLowerCase();
      return haystack.includes(spec.query);
    });
  }

  return [...filtered].sort((a, b) => {
    if (spec.sortMode === "recent") {
      const ta = String(a.metadata?.importedAt ?? a.metadata?.createdAt ?? "");
      const tb = String(b.metadata?.importedAt ?? b.metadata?.createdAt ?? "");
      if (ta !== tb) return tb.localeCompare(ta);
    } else if (spec.sortMode === "creator") {
      const ca = getResourceCreator(a).toLowerCase();
      const cb = getResourceCreator(b).toLowerCase();
      if ((ca.length > 0) !== (cb.length > 0)) return ca.length > 0 ? -1 : 1;
      if (ca !== cb) return ca.localeCompare(cb);
    } else if (spec.sortMode === "used") {
      const ua = spec.usedResources.has(`${a._resourceType}:${a.id}`);
      const ub = spec.usedResources.has(`${b._resourceType}:${b.id}`);
      if (ua !== ub) return ua ? -1 : 1;
    } else if (spec.sortMode === "size") {
      const sa = a.fileSizeBytes ?? 0;
      const sb = b.fileSizeBytes ?? 0;
      if (sa !== sb) return sb - sa;
    } else {
      const aFav = spec.isFavorite(a.id);
      const bFav = spec.isFavorite(b.id);
      if (aFav !== bFav) return aFav ? -1 : 1;
    }
    const byName = (a.name || a.id).localeCompare(b.name || b.id);
    if (byName !== 0) return byName;
    return (a.filePath ?? "").localeCompare(b.filePath ?? "");
  });
}

export function renderLibraryPackFooterDetails(
  packKey: string,
  typedItems: TypedResource[],
  usedResources: Set<string>,
  isBuiltIn: (res: LibraryResource) => boolean,
): string {
  const firstType = typedItems[0]?._resourceType ?? "nam";
  const toneItem = isFeatureEnabled(Features.Tone3000) ? typedItems.find((item) => tone3000ToneFromResource(item)) : undefined;
  const baseHtml = renderLibraryPackDetailsPanel(typedItems, {
    tone3000Title: toneItem ? tone3000ToneFromResource(toneItem)?.title : undefined,
    representativeId: toneItem?.id,
    resourceType: firstType,
  });
  const namCount = typedItems.filter((r) => r._resourceType === "nam").length;
  const deletableCount = typedItems.filter(
    (r) => !isBuiltIn(r) && !usedResources.has(`${r._resourceType}:${r.id}`),
  ).length;
  const packBtns: string[] = [];
  if (namCount >= 2 && isFeatureEnabled(Features.BlendTools)) {
    packBtns.push(`<button class="btn btn-secondary tones-pack-blend-btn" type="button" data-pack-key="${escapeHtml(packKey)}">Create Blend</button>`);
  }
  if (deletableCount > 0) {
    packBtns.push(`<button class="btn btn-secondary danger tones-pack-delete-btn" type="button" data-pack-key="${escapeHtml(packKey)}">Delete Unused (${deletableCount})</button>`);
  }
  const actionsHtml = packBtns.length ? `<div class="tones-pack-actions">${packBtns.join("")}</div>` : "";
  return baseHtml + actionsHtml;
}
