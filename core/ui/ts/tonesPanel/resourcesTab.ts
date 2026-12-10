/**
 * Tones → Resource Library tab: an expanded full-page view of the effect
 * Resource Selector's Library tab (reusing LibraryPackGrouping,
 * renderLibraryItemDetailsPanel, renderResourceMetaParts, thumbnails,
 * Tone3000 content-hash lookup, and the shared Edit popover) plus large-scale
 * management tools (All/NAM/IR type filter, source filter, unused cleanup,
 * tag rename/replace/delete, OS file drop import, and drag-to-chain).
 */

import { BLEND_EDITOR_OPEN_EVENT, findBlendForToneGroup, type BlendEditorOpenDetail } from "../blendUtils.js";
import { postMessage } from "../bridge.js";
import { createDeferredView } from "../deferredView.js";
import { showConfirm, showPrompt } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { getPlaySvg } from "../iconAssets.js";
import { showNotification } from "../notifications.js";
import { deduplicateResourcesByHashAndPath } from "../resourceDedup.js";
import {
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
import { LibraryPackGrouping } from "../resourceBrowser/libraryPacks.js";
import { libraryThumbnailAttr, libraryThumbnailSlot } from "../resourceBrowser/libraryThumbnails.js";
import { RESOURCE_FAVORITES_SETTING } from "../resourceBrowser/settings.js";
import type { ResourceType } from "../resourceBrowser/types.js";
import { importDroppedLibraryFiles, inferDroppedLocalResourceType } from "../settings/libraryActions.js";
import { initLibraryCleanup, updateResourceCleanupVisibility } from "../settings/libraryCleanup.js";
import {
  getLibraryItems,
  getLibraryItemTags,
  inferResourceOrigin,
  isBuiltInTag,
  normalizeLibraryFilterValue,
  replaceTagInList,
  truncateTagLabel,
  type LibraryItem,
} from "../settings/libraryData.js";
import { registerLibraryRefreshListener } from "../settings/libraryView.js";
import { buildUsedResourceSet } from "../settings/resourceUsage.js";
import { dispatchResourceItemDragStart, dispatchResourceItemQuickLoad } from "../signalPath/resourceItemDragEvents.js";
import { uiState } from "../state.js";
import { canLookUpOnTone3000, lookUpOnTone3000 } from "../tone3000ContentHash.js";
import { tone3000ToneFromResource } from "../tone3000Shared.js";
import type { BlendDefinition, LibraryResource } from "../types.js";
import { copyTextToClipboard, escapeHtml } from "../utils.js";

type TypedResource = LibraryResource & { _resourceType: ResourceType };
const WINDOW_STEP = 120;

let initialized = false;
let searchInput: HTMLInputElement | null = null;
let typeSelect: HTMLSelectElement | null = null;
let categorySelect: HTMLSelectElement | null = null;
let archSelect: HTMLSelectElement | null = null;
let creatorSelect: HTMLSelectElement | null = null;
let sourceSelect: HTMLSelectElement | null = null;
let usageSelect: HTMLSelectElement | null = null;
let sortSelect: HTMLSelectElement | null = null;
let favAllBtn: HTMLButtonElement | null = null;
let favOnlyBtn: HTMLButtonElement | null = null;
let tagFilterBar: HTMLElement | null = null;
let bulkBar: HTMLElement | null = null;
let bulkCountEl: HTMLElement | null = null;
let summaryEl: HTMLElement | null = null;
let resultsEl: HTMLElement | null = null;

let favoritesOnly = false;
let creatorFilterState = "all";
let expandedItemId: string | null = null;
const activeTagFilters = new Set<string>();
const selectedKeys = new Set<string>();
let renderedLimit = WINDOW_STEP;
let lastFiltered: TypedResource[] = [];
const packItemsByKey = new Map<string, { title: string; items: TypedResource[] }>();

const packGrouping = new LibraryPackGrouping(() => render(), "tones-library-group");

function isTonesResourcesShown(): boolean {
  return Boolean(
    document.getElementById("panel-sharing")?.classList.contains("active")
    && document.getElementById("tones-tab-resources")?.classList.contains("active"),
  );
}

const deferredView = createDeferredView(isTonesResourcesShown, () => render());

function getFavoriteIds(): Set<string> {
  const raw = uiState.appSettings?.[RESOURCE_FAVORITES_SETTING];
  if (Array.isArray(raw)) {
    return new Set(raw.filter((v): v is string => typeof v === "string"));
  }
  return new Set();
}

function isResourceFavorite(id: string): boolean {
  return getFavoriteIds().has(id);
}

function setResourceFavorite(id: string, fav: boolean): void {
  const next = getFavoriteIds();
  if (fav) {
    next.add(id);
  } else {
    next.delete(id);
  }
  const list = Array.from(next);
  uiState.appSettings = { ...uiState.appSettings, [RESOURCE_FAVORITES_SETTING]: list };
  postMessage({
    type: "updateAppSettings",
    settings: { [RESOURCE_FAVORITES_SETTING]: list },
  });
}

function getAllTypedResources(): TypedResource[] {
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

function getArchitecture(res: LibraryResource): string {
  const md = res.metadata ?? {};
  return normalizeArchitectureBadge(md.architectureVersion || md.architecture_version || md.architecture || "");
}

function isBuiltInResource(res: LibraryResource): boolean {
  const origin = inferResourceOrigin(res.filePath ?? "", res.metadata);
  return origin === "Built-in";
}

function sendResourceTagUpdate(res: TypedResource, nextTags: string[]): void {
  const metadata: Record<string, string> = { ...(res.metadata ?? {}) };
  if (typeof metadata.tags === "string") {
    if (nextTags.length > 0) {
      metadata.tags = nextTags.join(", ");
    } else {
      delete metadata.tags;
    }
  }
  postMessage({
    type: "updateLibraryResource",
    resourceType: res._resourceType,
    resourceId: res.id,
    name: (res.name ?? "").trim() || res.id,
    category: (res.category ?? "").trim() || "Uncategorized",
    description: res.description ?? "",
    tags: nextTags,
    metadata,
  });
}

async function replaceActiveTag(): Promise<void> {
  const oldTag = Array.from(activeTagFilters)[0];
  if (!oldTag) return;
  const editable = lastFiltered.filter((res) => !isBuiltInResource(res));
  if (!editable.length) {
    showNotification("Replace tag", "No editable resources in the current results can be updated.");
    return;
  }
  const input = await showPrompt(
    `Replace tag "${oldTag}" across ${editable.length} matching resource${editable.length === 1 ? "" : "s"} with:`,
    oldTag,
    { title: "Replace Tag" },
  );
  if (input === null) return;
  const replacement = input.trim();
  if (!replacement) {
    showNotification("Replace tag", "Enter a replacement tag name.");
    return;
  }
  let updated = 0;
  for (const res of editable) {
    const result = replaceTagInList(getResourceTags(res), oldTag, replacement);
    if (result.changed) {
      sendResourceTagUpdate(res, result.tags);
      updated += 1;
    }
  }
  activeTagFilters.delete(oldTag);
  activeTagFilters.add(replacement);
  render();
  showNotification("Tag replaced", `Replaced "${oldTag}" with "${replacement}" on ${updated} resource${updated === 1 ? "" : "s"}.`);
}

async function renameActiveTag(): Promise<void> {
  const oldTag = Array.from(activeTagFilters)[0];
  if (!oldTag) return;
  const allLibItems = getLibraryItems();
  if (isBuiltInTag(allLibItems, oldTag)) {
    showNotification("Rename unavailable", `Built-in tag "${oldTag}" cannot be renamed.`);
    return;
  }
  const targetNorm = normalizeLibraryFilterValue(oldTag);
  const allTyped = getAllTypedResources();
  const editable = allTyped.filter(
    (res) => !isBuiltInResource(res) && getResourceTags(res).some((t) => normalizeLibraryFilterValue(t) === targetNorm),
  );
  if (!editable.length) return;
  const input = await showPrompt(
    `Rename tag "${oldTag}" across all ${editable.length} resource${editable.length === 1 ? "" : "s"} in your library to:`,
    oldTag,
    { title: "Rename Tag" },
  );
  if (input === null) return;
  const nextName = input.trim();
  if (!nextName || nextName === oldTag) return;
  let updated = 0;
  for (const res of editable) {
    const result = replaceTagInList(getResourceTags(res), oldTag, nextName);
    if (result.changed) {
      sendResourceTagUpdate(res, result.tags);
      updated += 1;
    }
  }
  activeTagFilters.delete(oldTag);
  activeTagFilters.add(nextName);
  render();
  showNotification("Tag renamed", `Renamed "${oldTag}" to "${nextName}" on ${updated} resource${updated === 1 ? "" : "s"}.`);
}

async function deleteActiveTagWithNoResults(): Promise<void> {
  const targetTag = Array.from(activeTagFilters)[0];
  if (!targetTag) return;
  const targetNorm = normalizeLibraryFilterValue(targetTag);
  const allTyped = getAllTypedResources();
  const editable = allTyped.filter(
    (res) => !isBuiltInResource(res) && getResourceTags(res).some((t) => normalizeLibraryFilterValue(t) === targetNorm),
  );
  if (editable.length > 0) {
    const confirmed = await showConfirm(
      `Remove tag "${targetTag}" from ${editable.length} resource${editable.length === 1 ? "" : "s"} in your library?`,
      "Delete Tag",
    );
    if (!confirmed) return;
    for (const res of editable) {
      const result = replaceTagInList(getResourceTags(res), targetTag, null);
      if (result.changed) {
        sendResourceTagUpdate(res, result.tags);
      }
    }
  }
  activeTagFilters.delete(targetTag);
  render();
  showNotification(
    "Tag deleted",
    editable.length > 0
      ? `Removed "${targetTag}" from ${editable.length} resource${editable.length === 1 ? "" : "s"}.`
      : `Removed unused tag "${targetTag}".`,
  );
}

function updateFilterOptions(typeFiltered: TypedResource[]): void {
  if (categorySelect) {
    const categories = Array.from(
      new Set(typeFiltered.map((res) => (res.category ?? "").trim() || "Uncategorized")),
    ).sort((a, b) => a.localeCompare(b));
    const prev = categorySelect.value;
    categorySelect.innerHTML = [
      `<option value="all">All Categories</option>`,
      ...categories.map((cat) => `<option value="${escapeHtml(cat)}">${escapeHtml(cat)}</option>`),
    ].join("");
    categorySelect.value = prev !== "all" && categories.includes(prev) ? prev : "all";
  }

  if (creatorSelect) {
    const creators = Array.from(
      new Set(typeFiltered.map((res) => getResourceCreator(res)).filter(Boolean)),
    ).sort((a, b) => a.localeCompare(b));
    const current = creatorFilterState || "all";
    creatorSelect.innerHTML = [
      `<option value="all">All Creators</option>`,
      ...creators.map((c) => `<option value="${escapeHtml(c)}">${escapeHtml(c)}</option>`),
    ].join("");
    creatorSelect.value = creators.includes(current) ? current : "all";
    creatorFilterState = creatorSelect.value;
  }

  if (archSelect) {
    const showArch = (typeSelect?.value ?? "all") !== "ir";
    archSelect.hidden = !showArch;
    if (!showArch) {
      archSelect.value = "all";
    }
  }
}

function renderTagBar(typeFiltered: TypedResource[], allLibItems: LibraryItem[], filteredCount: number): void {
  if (!tagFilterBar) return;
  const tagSet = new Set<string>();
  for (const res of typeFiltered) {
    for (const tag of getResourceTags(res)) {
      tagSet.add(tag);
    }
  }
  for (const active of activeTagFilters) {
    tagSet.add(active);
  }
  const mergedTags = Array.from(tagSet).sort((a, b) => a.localeCompare(b));
  if (!mergedTags.length) {
    tagFilterBar.innerHTML = `<span class="results-empty">No tags available for these resources.</span>`;
    return;
  }

  const activeFirst = Array.from(activeTagFilters)[0] ?? "";
  const activeFirstShort = activeFirst ? truncateTagLabel(activeFirst) : "";
  const canRename = Boolean(
    activeFirst
    && !isBuiltInTag(allLibItems, activeFirst)
    && allLibItems.some(
      (item) =>
        inferResourceOrigin(item.filePath, item.metadata) !== "Built-in"
        && getLibraryItemTags(item).some((t) => normalizeLibraryFilterValue(t) === normalizeLibraryFilterValue(activeFirst)),
    ),
  );
  const renameBtn = canRename
    ? `<button class="preset-tag-filter-chip" type="button" data-tag="__rename__" title="Rename &quot;${escapeHtml(activeFirst)}&quot; across the entire library">Rename &quot;${escapeHtml(activeFirstShort)}&quot;…</button>`
    : "";
  const activeAction = activeTagFilters.size > 0
    ? (filteredCount > 0
      ? `<button class="preset-tag-filter-chip" type="button" data-tag="__replace__" title="Replace &quot;${escapeHtml(activeFirst)}&quot; across the current results">Replace &quot;${escapeHtml(activeFirstShort)}&quot;…</button>`
      : `<button class="preset-tag-filter-chip danger" type="button" data-tag="__delete__" title="Delete &quot;${escapeHtml(activeFirst)}&quot; (no results)">Delete &quot;${escapeHtml(activeFirstShort)}&quot;</button>`)
    : "";

  tagFilterBar.innerHTML = [
    `<button class="preset-tag-filter-chip${activeTagFilters.size === 0 ? " active" : ""}" type="button" data-tag="">All Tags</button>`,
    ...mergedTags.map((tag) => `<button class="preset-tag-filter-chip${activeTagFilters.has(tag) ? " active" : ""}" type="button" data-tag="${escapeHtml(tag)}" title="${escapeHtml(tag)}">${escapeHtml(truncateTagLabel(tag))}</button>`),
    renameBtn,
    activeAction,
    activeTagFilters.size > 0 ? `<button class="preset-tag-filter-chip" type="button" data-tag="__clear__">Clear</button>` : "",
  ].join("");
}

function render(): void {
  if (!resultsEl) return;

  const allTyped = getAllTypedResources();
  const typeFilter = typeSelect?.value ?? "all";
  const typeFiltered = typeFilter === "all"
    ? allTyped
    : allTyped.filter((res) => res._resourceType === typeFilter);

  updateFilterOptions(typeFiltered);

  const query = (searchInput?.value ?? "").trim().toLowerCase();
  const category = categorySelect?.value ?? "all";
  const architecture = archSelect?.value ?? "all";
  const creator = creatorSelect?.value ?? creatorFilterState ?? "all";
  const sourceFilter = sourceSelect?.value ?? "all";
  const usageFilter = usageSelect?.value ?? "all";
  const usedResources = buildUsedResourceSet();
  const activeTags = Array.from(activeTagFilters);

  let filtered = typeFiltered;
  if (category !== "all") {
    filtered = filtered.filter((res) => ((res.category ?? "").trim() || "Uncategorized") === category);
  }
  if (architecture !== "all") {
    filtered = filtered.filter((res) => res._resourceType === "nam" && getArchitecture(res) === architecture);
  }
  if (creator !== "all") {
    const normCreator = normalizeFilterValue(creator);
    filtered = filtered.filter((res) => normalizeFilterValue(getResourceCreator(res)) === normCreator);
  }
  if (sourceFilter !== "all") {
    filtered = filtered.filter((res) => inferResourceOrigin(res.filePath ?? "", res.metadata).toLowerCase() === sourceFilter);
  }
  if (usageFilter === "used") {
    filtered = filtered.filter((res) => usedResources.has(`${res._resourceType}:${res.id}`));
  } else if (usageFilter === "unused") {
    filtered = filtered.filter((res) => !usedResources.has(`${res._resourceType}:${res.id}`));
  } else if (usageFilter === "missing") {
    filtered = filtered.filter((res) => Boolean(res.fileMissing));
  }
  if (activeTags.length > 0) {
    filtered = filtered.filter((res) => {
      const resourceTags = getResourceTags(res).map(normalizeFilterValue);
      return activeTags.every((tag) => resourceTags.includes(normalizeFilterValue(tag)));
    });
  }
  if (favoritesOnly) {
    filtered = filtered.filter((res) => isResourceFavorite(res.id));
  }
  if (query) {
    filtered = filtered.filter((res) => {
      const haystack = [
        res.name,
        res.id,
        res.category,
        res.description,
        res.filePath,
        getResourceCreator(res),
        ...getResourceTags(res),
      ].join(" ").toLowerCase();
      return haystack.includes(query);
    });
  }

  const sortMode = sortSelect?.value ?? "name";
  filtered.sort((a, b) => {
    if (sortMode === "recent") {
      const ta = String(a.metadata?.importedAt ?? a.metadata?.createdAt ?? "");
      const tb = String(b.metadata?.importedAt ?? b.metadata?.createdAt ?? "");
      if (ta !== tb) return tb.localeCompare(ta);
    } else if (sortMode === "creator") {
      const ca = getResourceCreator(a).toLowerCase();
      const cb = getResourceCreator(b).toLowerCase();
      if ((ca.length > 0) !== (cb.length > 0)) return ca.length > 0 ? -1 : 1;
      if (ca !== cb) return ca.localeCompare(cb);
    } else if (sortMode === "used") {
      const ua = usedResources.has(`${a._resourceType}:${a.id}`);
      const ub = usedResources.has(`${b._resourceType}:${b.id}`);
      if (ua !== ub) return ua ? -1 : 1;
    } else {
      const aFav = isResourceFavorite(a.id);
      const bFav = isResourceFavorite(b.id);
      if (aFav !== bFav) return aFav ? -1 : 1;
    }
    const byName = (a.name || a.id).localeCompare(b.name || b.id);
    if (byName !== 0) return byName;
    return (a.filePath ?? "").localeCompare(b.filePath ?? "");
  });

  lastFiltered = filtered;
  const visibleKeys = new Set(allTyped.map((r) => `${r._resourceType}:${r.id}`));
  for (const key of Array.from(selectedKeys)) {
    if (!visibleKeys.has(key)) selectedKeys.delete(key);
  }
  updateBulkBar();
  renderTagBar(typeFiltered, getLibraryItems(), filtered.length);

  if (summaryEl) {
    summaryEl.textContent = `Showing ${filtered.length} of ${allTyped.length} resources`;
  }

  if (!filtered.length) {
    const activeFirst = activeTags[0];
    resultsEl.innerHTML = activeFirst
      ? `<div class="results-empty resource-browser-empty"><span>No resources match the current filters.</span><button type="button" class="equipment-library-delete-empty-tag" data-tag="${escapeHtml(activeFirst)}">Delete tag "${escapeHtml(truncateTagLabel(activeFirst))}"</button></div>`
      : `<div class="results-empty resource-browser-empty">No resources match the current filters.</div>`;
    return;
  }

  const packOptions = {
    selectedId: "",
    openAll: Boolean(query) || favoritesOnly,
    isFavorite: isResourceFavorite,
    resourceType: (typeFilter === "ir" ? "ir" : "nam") as ResourceType,
  };

  packItemsByKey.clear();
  const windowed = filtered.slice(0, renderedLimit);
  const remaining = Math.max(0, filtered.length - windowed.length);

  const listHtml = packGrouping.render(
    resultsEl,
    windowed,
    packOptions,
    (rawRes, titleInPack) => {
      const res = rawRes as TypedResource;
      const resourceType = res._resourceType;
      const title = titleInPack ?? (res.name?.trim() || res.id);
      const categoryLabel = (res.category ?? "").trim() || "Uncategorized";
      const metadata = res.metadata ?? {};
      const arch = resourceType === "nam" ? getArchitecture(res) : "";
      const originLabel = inferResourceOrigin(res.filePath ?? "", metadata);
      const metaParts = renderResourceMetaParts({
        category: category === "all" ? categoryLabel : "",
        creator: getResourceCreator(res),
        architecture: arch,
        gear: formatGearDescription(metadata.gearMake, metadata.gearModel),
        toneType: metadata.toneType,
        extra: [
          typeFilter === "all" ? (resourceType === "ir" ? "IR" : "NAM") : "",
          originLabel,
          res.fileMissing ? "Missing File" : "",
        ].filter(Boolean),
        tags: getResourceTags(res),
      });

      const isFav = isResourceFavorite(res.id);
      const safeId = escapeHtml(res.id);
      const safeType = escapeHtml(resourceType);
      const safeName = escapeHtml(res.name?.trim() || res.id);
      const builtIn = isBuiltInResource(res);
      const rowKey = `${resourceType}:${res.id}`;
      const isChecked = selectedKeys.has(rowKey);
      const isInUse = usedResources.has(rowKey);
      const isDetailsExpanded = expandedItemId === rowKey;
      const inPack = titleInPack !== undefined;
      const thumbAttr = inPack ? "" : libraryThumbnailAttr(resourceType, res);
      const thumbSlot = inPack ? "" : libraryThumbnailSlot(resourceType, res);

      const checkboxHtml = builtIn
        ? ""
        : `<input type="checkbox" class="tones-library-row-check" data-key="${escapeHtml(rowKey)}" aria-label="Select ${safeName}"${isChecked ? " checked" : ""} />`;
      const loadAction = `<button class="resource-browser-action-icon-btn tones-library-quick-load" type="button" data-resource-id="${safeId}" data-resource-type="${safeType}" data-resource-name="${safeName}" title="Load into first compatible signal chain node" aria-label="Load into signal chain">${getPlaySvg()}</button>`;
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

      const inUseBadge = isInUse
        ? `<span class="resource-browser-tag-pill" title="Used by a preset or blend">IN USE</span>`
        : "";

      return [
        `<div class="resource-browser-library-entry${isDetailsExpanded ? " is-details-expanded" : ""}" data-source="library">`,
        `  <div class="results-item resource-browser-item resource-browser-item-row" data-resource-drag-item="true" data-resource-id="${safeId}" data-resource-type="${safeType}" data-resource-name="${safeName}"${thumbAttr}>${checkboxHtml}${thumbSlot}`,
        `    <div class="results-item-main resource-browser-item-info">`,
        `      <div class="results-item-title resource-browser-item-title">${escapeHtml(title)}${inUseBadge ? ` ${inUseBadge}` : ""}</div>`,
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
    },
    (pack, items) => {
      const typedItems = items as TypedResource[];
      packItemsByKey.set(pack.key, { title: pack.title, items: typedItems });
      const firstType = typedItems[0]?._resourceType ?? "nam";
      const toneItem = isFeatureEnabled(Features.Tone3000) ? items.find((item) => tone3000ToneFromResource(item)) : undefined;
      const baseHtml = renderLibraryPackDetailsPanel(items, {
        tone3000Title: toneItem ? tone3000ToneFromResource(toneItem)?.title : undefined,
        representativeId: toneItem?.id,
        resourceType: firstType,
      });
      const namCount = typedItems.filter((r) => r._resourceType === "nam").length;
      const deletableCount = typedItems.filter(
        (r) => !isBuiltInResource(r) && !usedResources.has(`${r._resourceType}:${r.id}`),
      ).length;
      const packBtns: string[] = [];
      if (namCount >= 2 && isFeatureEnabled(Features.BlendTools)) {
        packBtns.push(`<button class="btn btn-secondary tones-pack-blend-btn" type="button" data-pack-key="${escapeHtml(pack.key)}">Create Blend</button>`);
      }
      if (deletableCount > 0) {
        packBtns.push(`<button class="btn btn-secondary danger tones-pack-delete-btn" type="button" data-pack-key="${escapeHtml(pack.key)}">Delete Unused (${deletableCount})</button>`);
      }
      const actionsHtml = packBtns.length ? `<div class="tones-pack-actions">${packBtns.join("")}</div>` : "";
      return baseHtml + actionsHtml;
    },
  );

  const showMoreHtml = remaining > 0
    ? `<div class="tones-library-show-more-wrap"><button type="button" class="btn btn-secondary tones-library-show-more">Show more (${remaining} remaining)</button></div>`
    : "";
  resultsEl.innerHTML = listHtml + showMoreHtml;
}

function updateBulkBar(): void {
  if (!bulkBar || !bulkCountEl) return;
  const count = selectedKeys.size;
  bulkBar.hidden = count === 0;
  bulkCountEl.textContent = `${count} selected`;
}

function getSelectedResources(): TypedResource[] {
  const all = getAllTypedResources();
  return all.filter((r) => selectedKeys.has(`${r._resourceType}:${r.id}`) && !isBuiltInResource(r));
}

async function bulkAddTag(): Promise<void> {
  const targets = getSelectedResources();
  if (!targets.length) return;
  const raw = await showPrompt(`Add tag to ${targets.length} selected resource${targets.length === 1 ? "" : "s"}:`, "", { title: "Bulk Add Tag" });
  const tag = (raw ?? "").trim();
  if (!tag) return;
  const norm = normalizeLibraryFilterValue(tag);
  for (const res of targets) {
    const existing = getResourceTags(res);
    if (!existing.some((t) => normalizeLibraryFilterValue(t) === norm)) {
      sendResourceTagUpdate(res, [...existing, tag]);
    }
  }
  showNotification("Tag added", `Added "${tag}" to ${targets.length} resource${targets.length === 1 ? "" : "s"}.`);
}

async function bulkSetCategory(): Promise<void> {
  const targets = getSelectedResources();
  if (!targets.length) return;
  const raw = await showPrompt(`Set category for ${targets.length} selected resource${targets.length === 1 ? "" : "s"}:`, "", { title: "Bulk Set Category" });
  const nextCategory = (raw ?? "").trim();
  if (!nextCategory) return;
  for (const res of targets) {
    postMessage({
      type: "updateLibraryResource",
      resourceType: res._resourceType,
      resourceId: res.id,
      category: nextCategory,
    });
  }
  showNotification("Category updated", `Moved ${targets.length} resource${targets.length === 1 ? "" : "s"} to "${nextCategory}".`);
}

async function bulkDeleteSelected(): Promise<void> {
  const targets = getSelectedResources();
  if (!targets.length) return;
  const used = buildUsedResourceSet();
  const deletable = targets.filter((r) => !used.has(`${r._resourceType}:${r.id}`));
  const skippedUsed = targets.length - deletable.length;
  if (!deletable.length) {
    showNotification("Delete selected", "All selected resources are currently in use by presets or blends.");
    return;
  }
  const note = skippedUsed > 0 ? ` (${skippedUsed} in-use item${skippedUsed === 1 ? "" : "s"} will be kept.)` : "";
  const ok = await showConfirm(`Delete ${deletable.length} selected resource${deletable.length === 1 ? "" : "s"}?${note}`, "Delete Selected Resources");
  if (!ok) return;
  for (const res of deletable) {
    postMessage({
      type: "deleteLibraryResource",
      resourceType: res._resourceType,
      resourceId: res.id,
    });
    selectedKeys.delete(`${res._resourceType}:${res.id}`);
  }
  updateBulkBar();
}

function handleResultsClick(event: Event): void {
  const target = event.target as HTMLElement | null;
  if (!target) return;

  if (target.closest(".equipment-library-delete-empty-tag")) {
    void deleteActiveTagWithNoResults();
    return;
  }

  if (target.closest(".tones-library-show-more")) {
    renderedLimit += WINDOW_STEP;
    render();
    return;
  }

  const checkEl = target.closest(".tones-library-row-check") as HTMLInputElement | null;
  if (checkEl) {
    const key = checkEl.dataset.key ?? "";
    if (key) {
      if (checkEl.checked) {
        selectedKeys.add(key);
      } else {
        selectedKeys.delete(key);
      }
      updateBulkBar();
    }
    return;
  }

  const quickLoadBtn = target.closest(".tones-library-quick-load") as HTMLButtonElement | null;
  if (quickLoadBtn) {
    const id = quickLoadBtn.dataset.resourceId ?? "";
    const type = quickLoadBtn.dataset.resourceType;
    const name = quickLoadBtn.dataset.resourceName ?? id;
    if (id && (type === "nam" || type === "ir")) {
      dispatchResourceItemQuickLoad({ kind: "library", resourceType: type, resourceId: id, name });
    }
    return;
  }

  const packBlendBtn = target.closest(".tones-pack-blend-btn") as HTMLButtonElement | null;
  if (packBlendBtn) {
    const packKey = packBlendBtn.dataset.packKey ?? "";
    const pack = packItemsByKey.get(packKey);
    if (pack) {
      const modelIds = pack.items.filter((r) => r._resourceType === "nam").map((r) => r.id);
      if (modelIds.length >= 2) {
        const existing = findBlendForToneGroup(uiState.blendLibrary ?? [], packKey, modelIds);
        const blend: BlendDefinition = existing ?? {
          id: typeof crypto !== "undefined" && "randomUUID" in crypto
            ? crypto.randomUUID()
            : `${Date.now()}-${Math.random().toString(16).slice(2)}`,
          name: pack.title,
          category: "amp",
          models: modelIds,
          modelMappings: [],
          blendMode: "interpolate",
        };
        document.dispatchEvent(new CustomEvent<BlendEditorOpenDetail>(BLEND_EDITOR_OPEN_EVENT, { detail: { blend } }));
      }
    }
    return;
  }

  const packDeleteBtn = target.closest(".tones-pack-delete-btn") as HTMLButtonElement | null;
  if (packDeleteBtn) {
    const packKey = packDeleteBtn.dataset.packKey ?? "";
    const pack = packItemsByKey.get(packKey);
    if (pack) {
      const used = buildUsedResourceSet();
      const deletable = pack.items.filter((r) => !isBuiltInResource(r) && !used.has(`${r._resourceType}:${r.id}`));
      if (!deletable.length) return;
      void showConfirm(`Delete ${deletable.length} unused resource${deletable.length === 1 ? "" : "s"} from "${pack.title}"?`, "Delete Pack Resources").then((ok) => {
        if (!ok) return;
        for (const r of deletable) {
          postMessage({ type: "deleteLibraryResource", resourceType: r._resourceType, resourceId: r.id });
        }
      });
    }
    return;
  }

  const favBtn = target.closest(".resource-browser-item-fav-toggle") as HTMLButtonElement | null;
  if (favBtn) {
    const id = favBtn.dataset.resourceId ?? "";
    if (id) {
      setResourceFavorite(id, !isResourceFavorite(id));
      render();
    }
    return;
  }

  const editBtn = target.closest(".resource-browser-item-edit-btn") as HTMLButtonElement | null;
  if (editBtn) {
    const id = editBtn.dataset.resourceId ?? "";
    const type = (editBtn.dataset.resourceType ?? "nam") as ResourceType;
    if (id) {
      void import("../resourceBrowser.js").then(({ resourceBrowserModal }) => {
        resourceBrowserModal.openEditResource(id, type);
      });
    }
    return;
  }

  const detailsBtn = target.closest(".resource-browser-item-details-btn") as HTMLButtonElement | null;
  if (detailsBtn) {
    const id = detailsBtn.dataset.resourceId ?? "";
    const type = detailsBtn.dataset.resourceType ?? "nam";
    if (id) {
      const key = `${type}:${id}`;
      expandedItemId = expandedItemId === key ? null : key;
      render();
    }
    return;
  }

  const copyBtn = target.closest(".resource-browser-local-path-copy-btn") as HTMLButtonElement | null;
  if (copyBtn) {
    const id = copyBtn.dataset.resourceId ?? "";
    const match = lastFiltered.find((res) => res.id === id);
    if (match?.filePath) {
      void copyTextToClipboard(match.filePath).then(() => {
        showNotification("Path copied", match.filePath ?? "");
      });
    }
    return;
  }

  const lookupBtn = target.closest(".resource-browser-details-tone3000-lookup-btn") as HTMLButtonElement | null;
  if (lookupBtn) {
    const entry = lookupBtn.closest(".resource-browser-library-entry");
    const row = entry?.querySelector<HTMLElement>(".resource-browser-item-row");
    const type = (row?.dataset.resourceType ?? "nam") as ResourceType;
    void lookUpOnTone3000(lookupBtn, type, (matched) => {
      if (matched) {
        packGrouping.revealPack(`tone:${matched.toneId}`);
      }
      render();
    });
    return;
  }

  const openToneBtn = target.closest(".resource-browser-details-tone3000-btn") as HTMLButtonElement | null;
  if (openToneBtn) {
    const id = openToneBtn.dataset.resourceId ?? "";
    const match = lastFiltered.find((res) => res.id === id);
    const tone = match ? tone3000ToneFromResource(match) : null;
    if (tone) {
      void Promise.all([
        import("../tonesPanelLink.js"),
        import("../tone3000TonePage.js"),
      ]).then(([{ requestTonesTab }, { openTone3000TonePage }]) => {
        requestTonesTab("tone3000");
        openTone3000TonePage(tone);
      });
    }
    return;
  }

  const deleteBtn = target.closest(".resource-browser-item-delete-btn") as HTMLButtonElement | null;
  if (deleteBtn && !deleteBtn.disabled) {
    const id = deleteBtn.dataset.resourceId ?? "";
    const type = (deleteBtn.dataset.resourceType ?? "nam") as ResourceType;
    const match = lastFiltered.find((res) => res.id === id && res._resourceType === type);
    if (!match) return;
    void showConfirm(`Delete "${match.name || match.id}" from your resource library?`, "Delete Resource").then((ok) => {
      if (!ok) return;
      postMessage({
        type: "deleteLibraryResource",
        resourceType: type,
        resourceId: id,
      });
    });
  }
}

export function initTonesResourcesTab(): void {
  if (!initialized) {
    resultsEl = document.getElementById("tones-library-results");
    if (!resultsEl) return;
    initialized = true;

    searchInput = document.getElementById("tones-library-search") as HTMLInputElement | null;
    typeSelect = document.getElementById("tones-library-type") as HTMLSelectElement | null;
    categorySelect = document.getElementById("tones-library-category") as HTMLSelectElement | null;
    archSelect = document.getElementById("tones-library-architecture") as HTMLSelectElement | null;
    creatorSelect = document.getElementById("tones-library-creator") as HTMLSelectElement | null;
    sourceSelect = document.getElementById("tones-library-source") as HTMLSelectElement | null;
    usageSelect = document.getElementById("tones-library-usage") as HTMLSelectElement | null;
    sortSelect = document.getElementById("tones-library-sort") as HTMLSelectElement | null;
    favAllBtn = document.getElementById("tones-library-favorites-all") as HTMLButtonElement | null;
    favOnlyBtn = document.getElementById("tones-library-favorites-only") as HTMLButtonElement | null;
    tagFilterBar = document.getElementById("tones-library-tag-filters");
    bulkBar = document.getElementById("tones-library-bulk-bar");
    bulkCountEl = document.getElementById("tones-library-bulk-count");
    summaryEl = document.getElementById("tones-library-summary");

    const resetAndRender = (): void => {
      renderedLimit = WINDOW_STEP;
      render();
    };

    let searchTimer: number | null = null;
    searchInput?.addEventListener("input", () => {
      if (searchTimer !== null) {
        window.clearTimeout(searchTimer);
      }
      searchTimer = window.setTimeout(() => {
        searchTimer = null;
        resetAndRender();
      }, 120);
    });
    typeSelect?.addEventListener("change", resetAndRender);
    categorySelect?.addEventListener("change", resetAndRender);
    archSelect?.addEventListener("change", resetAndRender);
    sourceSelect?.addEventListener("change", resetAndRender);
    usageSelect?.addEventListener("change", resetAndRender);
    sortSelect?.addEventListener("change", resetAndRender);
    creatorSelect?.addEventListener("change", () => {
      creatorFilterState = creatorSelect?.value ?? "all";
      resetAndRender();
    });

    document.getElementById("tones-library-bulk-tag")?.addEventListener("click", () => void bulkAddTag());
    document.getElementById("tones-library-bulk-category")?.addEventListener("click", () => void bulkSetCategory());
    document.getElementById("tones-library-bulk-delete")?.addEventListener("click", () => void bulkDeleteSelected());
    document.getElementById("tones-library-bulk-clear")?.addEventListener("click", () => {
      selectedKeys.clear();
      updateBulkBar();
      render();
    });

    resultsEl.addEventListener("scroll", () => {
      if (!resultsEl || renderedLimit >= lastFiltered.length) return;
      if (resultsEl.scrollTop + resultsEl.clientHeight >= resultsEl.scrollHeight - 240) {
        renderedLimit += WINDOW_STEP;
        render();
      }
    });

    const syncFavButtons = (): void => {
      favAllBtn?.classList.toggle("active", !favoritesOnly);
      favAllBtn?.setAttribute("aria-pressed", favoritesOnly ? "false" : "true");
      favOnlyBtn?.classList.toggle("active", favoritesOnly);
      favOnlyBtn?.setAttribute("aria-pressed", favoritesOnly ? "true" : "false");
    };
    favAllBtn?.addEventListener("click", () => {
      favoritesOnly = false;
      syncFavButtons();
      render();
    });
    favOnlyBtn?.addEventListener("click", () => {
      favoritesOnly = true;
      syncFavButtons();
      render();
    });

    tagFilterBar?.addEventListener("click", (event) => {
      const chip = (event.target as HTMLElement | null)?.closest(".preset-tag-filter-chip") as HTMLButtonElement | null;
      if (!chip) return;
      const tag = chip.dataset.tag ?? "";
      if (tag === "__rename__") {
        void renameActiveTag();
        return;
      }
      if (tag === "__replace__") {
        void replaceActiveTag();
        return;
      }
      if (tag === "__delete__") {
        void deleteActiveTagWithNoResults();
        return;
      }
      if (!tag || tag === "__clear__") {
        activeTagFilters.clear();
        render();
        return;
      }
      if (activeTagFilters.has(tag)) {
        activeTagFilters.delete(tag);
      } else {
        activeTagFilters.add(tag);
      }
      render();
    });

    resultsEl.addEventListener("click", handleResultsClick);

    // Drag individual resource rows onto compatible signal chain nodes.
    resultsEl.addEventListener("pointerdown", (event: PointerEvent) => {
      if (event.button !== 0) return;
      const target = event.target as Element | null;
      if (!target || target.closest("button, a, input, select")) return;
      const row = target.closest<HTMLElement>(".resource-browser-item-row[data-resource-drag-item]");
      if (!row) return;
      const resourceType = row.dataset.resourceType;
      const resourceId = row.dataset.resourceId ?? "";
      const name = row.dataset.resourceName ?? resourceId;
      if ((resourceType !== "nam" && resourceType !== "ir") || !resourceId) return;
      dispatchResourceItemDragStart({
        source: row,
        pointerEvent: event,
        payload: { kind: "library", resourceType, resourceId, name },
      });
    });

    // OS file drop to import .nam / .wav / .ir files directly into the library.
    const extractFiles = (event: DragEvent): File[] =>
      Array.from(event.dataTransfer?.files ?? []).filter((f) => inferDroppedLocalResourceType(f.name) !== null);
    resultsEl.addEventListener("dragover", (event) => {
      if (!extractFiles(event).length) return;
      event.preventDefault();
      resultsEl?.classList.add("riff-drop-active");
      if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
    });
    resultsEl.addEventListener("dragleave", (event) => {
      if (event.target === resultsEl) resultsEl?.classList.remove("riff-drop-active");
    });
    resultsEl.addEventListener("drop", (event) => {
      const files = extractFiles(event);
      resultsEl?.classList.remove("riff-drop-active");
      if (!files.length) return;
      event.preventDefault();
      void importDroppedLibraryFiles(files);
    });

    const cleanupBtn = document.getElementById("tones-library-cleanup-btn") as HTMLButtonElement | null;
    const cleanupSelect = document.getElementById("tones-library-cleanup-scope") as HTMLSelectElement | null;
    const cleanupRow = document.getElementById("tones-library-cleanup-row");
    initLibraryCleanup(cleanupBtn, cleanupSelect, cleanupRow);
    updateResourceCleanupVisibility(isFeatureEnabled(Features.ResourceCleanup));

    registerLibraryRefreshListener(() => deferredView.request());
  }

  render();
}
