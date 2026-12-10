/**
 * Rendering the resource library: the filter bar, and the flat and
 * grouped-by-tone views behind it.
 *
 * Shared between Settings → Library → Resource Library and Tones → Resource Library.
 */

import { postMessage } from "../bridge.js";
import { createDeferredView } from "../deferredView.js";
import { showConfirm, showPrompt } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { renderIcon } from "../iconAssets.js";
import { showNotification } from "../notifications.js";
import { escapeHtml } from "../utils.js";
import { bindBlendCreateButtons, bindBlendDeleteButtons, bindBlendGroupDragHandlers } from "./blendGroups.js";
import {
  libraryActiveTagFilters,
  libraryCategorySelect,
  libraryCreatorSelect,
  libraryResults,
  librarySearchInput,
  librarySourceSelect,
  librarySummary,
  libraryTagFilterBar,
  libraryTypeSelect,
  libraryViewSelect,
} from "./dom.js";
import { bindLibraryActions } from "./libraryActions.js";
import {
  buildMetadataBadges,
  getLibraryItemCreator,
  getLibraryItemFacets,
  getLibraryItemTags,
  getLibraryItems,
  groupLibraryItemsByTone,
  inferResourceOrigin,
  isBuiltInTag,
  normalizeLibraryFilterValue,
  replaceTagInList,
  truncateTagLabel,
} from "./libraryData.js";
import type { LibraryItem } from "./libraryData.js";
import { buildUsedResourceSet } from "./resourceUsage.js";

export interface ResourceLibraryElements {
  searchInput: HTMLInputElement | null;
  typeSelect: HTMLSelectElement | null;
  sourceSelect: HTMLSelectElement | null;
  viewSelect: HTMLSelectElement | null;
  categorySelect: HTMLSelectElement | null;
  creatorSelect: HTMLSelectElement | null;
  tagFilterBar: HTMLElement | null;
  results: HTMLElement | null;
  summary: HTMLElement | null;
  activeTagFilters: Set<string>;
  isShown: () => boolean;
}

export interface ResourceLibraryController {
  init(): void;
  render(): void;
  refresh(): void;
}

const registeredControllers = new Set<ResourceLibraryController>();
const externalRefreshListeners = new Set<() => void>();

export function registerLibraryRefreshListener(listener: () => void): void {
  externalRefreshListeners.add(listener);
}

export function createResourceLibraryController(elements: ResourceLibraryElements): ResourceLibraryController {
  let initialized = false;
  let creatorFilterState = "all";
  let lastFilteredItems: LibraryItem[] = [];

  const deferred = createDeferredView(elements.isShown, () => render());

  function sendItemTagUpdate(item: LibraryItem, nextTags: string[]): void {
    const metadata: Record<string, string> = { ...(item.metadata ?? {}) };
    if (typeof metadata.tags === "string") {
      if (nextTags.length > 0) {
        metadata.tags = nextTags.join(", ");
      } else {
        delete metadata.tags;
      }
    }
    postMessage({
      type: "updateLibraryResource",
      resourceType: item.type,
      resourceId: item.id,
      name: item.name || item.id,
      category: item.category,
      description: item.description,
      tags: nextTags,
      metadata,
    });
  }

  async function replaceActiveTagInCurrentResults(): Promise<void> {
    const activeList = Array.from(elements.activeTagFilters);
    if (!activeList.length) {
      return;
    }
    const oldTag = activeList[0];
    const editableMatches = lastFilteredItems.filter(
      (item) => inferResourceOrigin(item.filePath, item.metadata) !== "Built-in",
    );
    if (!editableMatches.length) {
      showNotification("Replace tag", "No editable resources in the current results can be updated.");
      return;
    }

    const input = await showPrompt(
      `Replace tag "${oldTag}" across ${editableMatches.length} matching resource${editableMatches.length === 1 ? "" : "s"} with:`,
      oldTag,
      { title: "Replace Tag" },
    );
    if (input === null) {
      return;
    }
    const replacement = input.trim();
    if (!replacement) {
      showNotification("Replace tag", "Enter a replacement tag name.");
      return;
    }
    if (normalizeLibraryFilterValue(replacement) === normalizeLibraryFilterValue(oldTag) && replacement === oldTag) {
      return;
    }

    let updated = 0;
    for (const item of editableMatches) {
      const currentTags = getLibraryItemTags(item);
      const result = replaceTagInList(currentTags, oldTag, replacement);
      if (result.changed) {
        sendItemTagUpdate(item, result.tags);
        updated += 1;
      }
    }

    elements.activeTagFilters.delete(oldTag);
    elements.activeTagFilters.add(replacement);
    render();
    showNotification("Tag replaced", `Replaced "${oldTag}" with "${replacement}" on ${updated} resource${updated === 1 ? "" : "s"}.`);
  }

  async function renameActiveTagLibraryWide(): Promise<void> {
    const activeList = Array.from(elements.activeTagFilters);
    if (!activeList.length) {
      return;
    }
    const oldTag = activeList[0];
    const allItems = getLibraryItems();
    if (isBuiltInTag(allItems, oldTag)) {
      showNotification("Rename unavailable", `Built-in tag "${oldTag}" cannot be renamed.`);
      return;
    }
    const targetNorm = normalizeLibraryFilterValue(oldTag);
    const editableMatches = allItems.filter(
      (item) =>
        inferResourceOrigin(item.filePath, item.metadata) !== "Built-in"
        && getLibraryItemTags(item).some((t) => normalizeLibraryFilterValue(t) === targetNorm),
    );
    if (!editableMatches.length) {
      showNotification("Rename tag", `No editable resources use tag "${oldTag}".`);
      return;
    }

    const input = await showPrompt(
      `Rename tag "${oldTag}" across all ${editableMatches.length} resource${editableMatches.length === 1 ? "" : "s"} in your library to:`,
      oldTag,
      { title: "Rename Tag" },
    );
    if (input === null) {
      return;
    }
    const nextName = input.trim();
    if (!nextName || nextName === oldTag) {
      return;
    }

    let updated = 0;
    for (const item of editableMatches) {
      const result = replaceTagInList(getLibraryItemTags(item), oldTag, nextName);
      if (result.changed) {
        sendItemTagUpdate(item, result.tags);
        updated += 1;
      }
    }

    elements.activeTagFilters.delete(oldTag);
    elements.activeTagFilters.add(nextName);
    render();
    showNotification("Tag renamed", `Renamed "${oldTag}" to "${nextName}" on ${updated} resource${updated === 1 ? "" : "s"}.`);
  }

  async function deleteActiveTagWithNoResults(): Promise<void> {
    const activeList = Array.from(elements.activeTagFilters);
    if (!activeList.length) {
      return;
    }
    const targetTag = activeList[0];
    const targetNorm = normalizeLibraryFilterValue(targetTag);
    const allItems = getLibraryItems();
    const matchingAll = allItems.filter((item) =>
      getLibraryItemTags(item).some((t) => normalizeLibraryFilterValue(t) === targetNorm),
    );
    const editableAll = matchingAll.filter(
      (item) => inferResourceOrigin(item.filePath, item.metadata) !== "Built-in",
    );

    if (editableAll.length > 0) {
      const confirmed = await showConfirm(
        `Remove tag "${targetTag}" from ${editableAll.length} resource${editableAll.length === 1 ? "" : "s"} in your library?`,
        "Delete Tag",
      );
      if (!confirmed) {
        return;
      }
      for (const item of editableAll) {
        const result = replaceTagInList(getLibraryItemTags(item), targetTag, null);
        if (result.changed) {
          sendItemTagUpdate(item, result.tags);
        }
      }
    }

    elements.activeTagFilters.delete(targetTag);
    render();
    showNotification(
      "Tag deleted",
      editableAll.length > 0
        ? `Removed "${targetTag}" from ${editableAll.length} resource${editableAll.length === 1 ? "" : "s"}.`
        : `Removed unused tag "${targetTag}".`,
    );
  }

  function updateCategories(items: LibraryItem[]): void {
    const select = elements.categorySelect;
    if (!select) {
      return;
    }

    const categories = Array.from(
      new Set(items.map((item) => item.category).filter((value) => value && value.trim().length > 0)),
    ).sort((a, b) => a.localeCompare(b));

    const previousSelection = select.value;
    const options = ["<option value=\"all\">All Categories</option>"]
      .concat(categories.map((category) => `<option value="${escapeHtml(category)}">${escapeHtml(category)}</option>`))
      .join("");

    select.innerHTML = options;
    if (previousSelection !== "all" && categories.includes(previousSelection)) {
      select.value = previousSelection;
    } else {
      select.value = "all";
    }
  }

  function renderCreatorOptions(items: LibraryItem[]): void {
    const { creators } = getLibraryItemFacets(items);

    if (elements.creatorSelect) {
      const current = creatorFilterState || "all";
      elements.creatorSelect.innerHTML = [
        `<option value="all">All Creators</option>`,
        ...creators.map((creator) => `<option value="${escapeHtml(creator)}">${escapeHtml(creator)}</option>`),
      ].join("");
      elements.creatorSelect.value = creators.includes(current) ? current : "all";
      creatorFilterState = elements.creatorSelect.value;
    }
  }

  function renderTagBar(items: LibraryItem[], allItems: LibraryItem[], filteredCount: number): void {
    if (!elements.tagFilterBar) {
      return;
    }
    const { tags } = getLibraryItemFacets(items);
    const activeTags = elements.activeTagFilters;
    const mergedTags = Array.from(new Set([...tags, ...Array.from(activeTags)])).sort((a, b) => a.localeCompare(b));
    if (!mergedTags.length) {
      elements.tagFilterBar.innerHTML = `<span class="results-empty">No tags available for these resources.</span>`;
      return;
    }

    const activeFirst = Array.from(activeTags)[0] ?? "";
    const canRename = Boolean(
      activeFirst
      && !isBuiltInTag(allItems, activeFirst)
      && allItems.some(
        (item) =>
          inferResourceOrigin(item.filePath, item.metadata) !== "Built-in"
          && getLibraryItemTags(item).some((t) => normalizeLibraryFilterValue(t) === normalizeLibraryFilterValue(activeFirst)),
      ),
    );
    const renameAction = canRename
      ? `<button class="preset-tag-filter-chip" type="button" data-tag="__rename__" title="Rename this tag across the entire library">Rename tag…</button>`
      : "";
    const activeAction = activeTags.size > 0
      ? (filteredCount > 0
        ? `<button class="preset-tag-filter-chip" type="button" data-tag="__replace__" title="Replace selected tag across the current results">Replace tag…</button>`
        : `<button class="preset-tag-filter-chip danger" type="button" data-tag="__delete__" title="Delete tag with no results">Delete tag</button>`)
      : "";
    elements.tagFilterBar.innerHTML = [
      `<button class="preset-tag-filter-chip${activeTags.size === 0 ? " active" : ""}" type="button" data-tag="">All Tags</button>`,
      ...mergedTags.map((tag) => `<button class="preset-tag-filter-chip${activeTags.has(tag) ? " active" : ""}" type="button" data-tag="${escapeHtml(tag)}" title="${escapeHtml(tag)}">${escapeHtml(truncateTagLabel(tag))}</button>`),
      renameAction,
      activeAction,
      activeTags.size > 0 ? `<button class="preset-tag-filter-chip" type="button" data-tag="__clear__">Clear</button>` : "",
    ].join("");
  }

  function emptyResultsMarkup(label: string): string {
    const activeList = Array.from(elements.activeTagFilters);
    if (!activeList.length) {
      return `<div class="equipment-library-empty">${escapeHtml(label)}</div>`;
    }
    const tag = activeList[0];
    return [
      `<div class="equipment-library-empty">`,
      `  <span>${escapeHtml(label)}</span>`,
      `  <button type="button" class="equipment-library-delete-empty-tag" data-tag="${escapeHtml(tag)}">Delete tag "${escapeHtml(truncateTagLabel(tag))}"</button>`,
      `</div>`,
    ].join("\n");
  }

  function renderList(filtered: LibraryItem[], totalCount: number): void {
    if (!elements.results) {
      return;
    }

    if (elements.summary) {
      elements.summary.textContent = `Showing ${filtered.length} of ${totalCount} resources`;
    }

    if (!filtered.length) {
      elements.results.innerHTML = emptyResultsMarkup("No resources match the current filters.");
      return;
    }

    const usedResources = buildUsedResourceSet();
    elements.results.innerHTML = filtered
      .map((item) => renderLibraryItemRow(item, usedResources))
      .join("");
  }

  function renderGrouped(filtered: LibraryItem[], totalCount: number): void {
    if (!elements.results) {
      return;
    }

    const grouped = groupLibraryItemsByTone(filtered);
    const usedResources = buildUsedResourceSet();
    if (elements.summary) {
      elements.summary.textContent = `Showing ${grouped.length} of ${totalCount} resources (grouped)`;
    }

    if (!grouped.length) {
      elements.results.innerHTML = emptyResultsMarkup("No grouped resources match the current filters.");
      return;
    }

    elements.results.innerHTML = grouped
      .map((group) => {
        const typeLabel = group.types.size === 1
          ? Array.from(group.types)[0]
          : "Mixed";
        const categoryLabel = group.categories.size === 1
          ? Array.from(group.categories)[0]
          : "Multiple";
        const originLabel = group.origins.size === 1
          ? Array.from(group.origins)[0]
          : "Mixed";
        const modelCountLabel = `${group.count} models`;
        const usedCount = group.items.filter((item) => usedResources.has(`${item.type}:${item.id}`)).length;
        const usedBadge = usedCount > 0
          ? `<span class="equipment-library-used" title="${usedCount} used by presets or blends">${renderIcon("link", "equipment-library-used-icon")}</span>`
          : "";
        return `
          <div class="results-item equipment-library-item equipment-library-group" data-group-id="${escapeHtml(group.groupId)}">
            <div class="results-item-main equipment-library-item-main">
              <div class="results-item-title equipment-library-item-title">${escapeHtml(group.title)}${usedBadge}</div>
              <div class="results-item-meta equipment-library-item-meta">
                <span>${escapeHtml(typeLabel)}</span>
                <span>${escapeHtml(categoryLabel)}</span>
                <span>${escapeHtml(originLabel)}</span>
                <span>${escapeHtml(group.groupId)}</span>
                <span>${escapeHtml(modelCountLabel)}</span>
                ${group.items[0]?.metadata?.authorUsername ? `<span>by: ${escapeHtml(group.items[0].metadata.authorUsername)}</span>` : ""}
                ${(group.items[0]?.metadata?.sourceUrl ?? "").startsWith("https://www.tone3000.com/") ? `<a href="${escapeHtml(group.items[0].metadata!.sourceUrl!)}" target="_blank" rel="noopener noreferrer">↗ tone3000</a>` : ""}
              </div>
            </div>
            <div class="results-item-actions equipment-library-item-actions">
              ${isFeatureEnabled(Features.BlendTools) ? `<button class="equipment-library-create-blend" data-group-id="${escapeHtml(group.groupId)}">Create Blend</button>` : ""}
              <button class="equipment-library-delete-group icon-btn danger" data-group-id="${escapeHtml(group.groupId)}" title="Delete Group"><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg></button>
            </div>
          </div>
        `;
      })
      .join("");

    bindBlendCreateButtons(grouped, elements.results);
    bindBlendDeleteButtons(grouped, elements.results);
    bindBlendGroupDragHandlers(grouped, elements.results);
  }

  function render(): void {
    if (!elements.results) {
      return;
    }

    const allItems = getLibraryItems();
    const query = (elements.searchInput?.value ?? "").trim().toLowerCase();
    const typeFilter = elements.typeSelect?.value ?? "all";
    const sourceFilter = elements.sourceSelect?.value ?? "all";
    const viewMode = elements.viewSelect?.value ?? "list";

    const typeFilteredItems = typeFilter === "all"
      ? allItems
      : allItems.filter((item) => item.type === typeFilter);

    updateCategories(typeFilteredItems);
    const categoryFilter = elements.categorySelect?.value ?? "all";
    renderCreatorOptions(typeFilteredItems);
    const creatorFilter = elements.creatorSelect?.value ?? creatorFilterState ?? "all";

    let filtered = typeFilteredItems;
    if (categoryFilter !== "all") {
      filtered = filtered.filter((item) => item.category === categoryFilter);
    }

    if (sourceFilter !== "all") {
      filtered = filtered.filter((item) => {
        const origin = inferResourceOrigin(item.filePath, item.metadata).toLowerCase();
        return origin === sourceFilter;
      });
    }

    if (creatorFilter !== "all") {
      const normalizedCreator = normalizeLibraryFilterValue(creatorFilter);
      filtered = filtered.filter((item) => normalizeLibraryFilterValue(getLibraryItemCreator(item)) === normalizedCreator);
    }

    if (elements.activeTagFilters.size > 0) {
      filtered = filtered.filter((item) => {
        const resourceTags = getLibraryItemTags(item).map(normalizeLibraryFilterValue);
        return Array.from(elements.activeTagFilters).every((tag) => resourceTags.includes(normalizeLibraryFilterValue(tag)));
      });
    }

    if (query) {
      filtered = filtered.filter((item) => {
        const haystack = [
          item.name,
          item.id,
          item.category,
          item.description,
          item.filePath,
          getLibraryItemCreator(item),
          ...getLibraryItemTags(item),
        ].join(" ").toLowerCase();
        return haystack.includes(query);
      });
    }

    lastFilteredItems = filtered;
    renderTagBar(typeFilteredItems, allItems, filtered.length);

    if (viewMode === "grouped") {
      renderGrouped(filtered, allItems.length);
      return;
    }

    renderList(filtered, allItems.length);
  }

  function init(): void {
    if (initialized) {
      return;
    }
    initialized = true;

    elements.searchInput?.addEventListener("input", () => render());
    elements.typeSelect?.addEventListener("change", () => render());
    elements.sourceSelect?.addEventListener("change", () => render());
    elements.viewSelect?.addEventListener("change", () => render());
    elements.categorySelect?.addEventListener("change", () => render());
    elements.creatorSelect?.addEventListener("change", () => {
      creatorFilterState = elements.creatorSelect?.value ?? "all";
      render();
    });
    elements.tagFilterBar?.addEventListener("click", (event) => {
      const target = event.target as HTMLElement | null;
      const chip = target?.closest(".preset-tag-filter-chip") as HTMLButtonElement | null;
      if (!chip) {
        return;
      }
      const tag = chip.dataset.tag ?? "";
      if (tag === "__rename__") {
        void renameActiveTagLibraryWide();
        return;
      }
      if (tag === "__replace__") {
        void replaceActiveTagInCurrentResults();
        return;
      }
      if (tag === "__delete__") {
        void deleteActiveTagWithNoResults();
        return;
      }
      if (!tag || tag === "__clear__") {
        elements.activeTagFilters.clear();
        render();
        return;
      }
      if (elements.activeTagFilters.has(tag)) {
        elements.activeTagFilters.delete(tag);
      } else {
        elements.activeTagFilters.add(tag);
      }
      render();
    });
    elements.results?.addEventListener("click", (event) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest(".equipment-library-delete-empty-tag")) {
        void deleteActiveTagWithNoResults();
      }
    });
    bindLibraryActions(elements.results);
  }

  const controller: ResourceLibraryController = {
    init,
    render,
    refresh: () => deferred.request(),
  };
  registeredControllers.add(controller);
  return controller;
}

/** Settings → Library → Resource Library is on screen. */
function isSettingsLibraryViewShown(): boolean {
  return Boolean(
    libraryResults
    && document.getElementById("panel-settings")?.classList.contains("active")
    && document.getElementById("equipment-tab-library")?.classList.contains("active")
    && document.getElementById("library-tab-resources")?.classList.contains("active"),
  );
}

const settingsLibraryController = createResourceLibraryController({
  searchInput: librarySearchInput,
  typeSelect: libraryTypeSelect,
  sourceSelect: librarySourceSelect,
  viewSelect: libraryViewSelect,
  categorySelect: libraryCategorySelect,
  creatorSelect: libraryCreatorSelect,
  tagFilterBar: libraryTagFilterBar,
  results: libraryResults,
  summary: librarySummary,
  activeTagFilters: libraryActiveTagFilters,
  isShown: isSettingsLibraryViewShown,
});

export function initLibraryFilters(): void {
  settingsLibraryController.init();
}

export function refreshLibraryView(): void {
  registeredControllers.forEach((controller) => controller.refresh());
  externalRefreshListeners.forEach((listener) => listener());
}

export function renderLibraryView(): void {
  settingsLibraryController.render();
}

export function renderLibraryItemRow(item: LibraryItem, usedResources: Set<string>): string {
  const typeLabel = item.type === "ir" ? "Cab IR" : item.type === "nam" ? "Amp Model" : item.type.toUpperCase();
  const categoryLabel = item.category ? item.category : "Uncategorized";
  const originLabel = inferResourceOrigin(item.filePath, item.metadata);
  const metadataBadges = buildMetadataBadges(item.metadata);
  const creator = getLibraryItemCreator(item);
  const creatorBadge = creator ? `<span>by: ${escapeHtml(creator)}</span>` : "";
  const tags = getLibraryItemTags(item);
  const tagsBadge = tags.length
    ? `<span class="equipment-library-item-tags">${tags.map((tag) => `<span class="equipment-library-item-tag" title="${escapeHtml(tag)}">${escapeHtml(truncateTagLabel(tag))}</span>`).join("")}</span>`
    : "";
  const missingBadge = item.fileMissing ? "<span class=\"equipment-library-missing\">Missing File</span>" : "";
  const browseLabel = originLabel === "Local"
    ? (item.fileMissing ? "Set Path" : "Change Path")
    : (item.fileMissing ? "Browse File" : "Replace File");
  const safeType = escapeHtml(item.type);
  const safeId = escapeHtml(item.id);
  const safeName = escapeHtml(item.name || item.id);
  const browseAction = `<button class="equipment-library-browse" data-resource-type="${safeType}" data-resource-id="${safeId}">${browseLabel}</button>`;
  const editAction = originLabel !== "Built-in"
    ? `<button class="equipment-library-edit" data-resource-type="${safeType}" data-resource-id="${safeId}">Edit</button>`
    : "";
  const deleteAction = originLabel !== "Built-in"
    ? `<button class="equipment-library-delete icon-btn danger" data-resource-type="${safeType}" data-resource-id="${safeId}" title="Delete resource" aria-label="Delete resource"><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg></button>`
    : "";
  const copyPathAction = originLabel === "Local" && Boolean(item.filePath.trim())
    ? `<button class="equipment-library-copy-path" data-resource-type="${safeType}" data-resource-id="${safeId}" title="Copy local file path" aria-label="Copy local file path"><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg></button>`
    : "";
  const usedKey = `${item.type}:${item.id}`;
  const usedBadge = usedResources.has(usedKey)
    ? `<span class="equipment-library-used" title="Used by preset">${renderIcon("link", "equipment-library-used-icon")}</span>`
    : "";
  const dragAttrs = (item.type === "nam" || item.type === "ir")
    ? ` data-resource-drag-item="true" data-resource-type="${safeType}" data-resource-id="${safeId}" data-resource-name="${safeName}"`
    : "";
  return [
    `<div class="results-item equipment-library-item"${dragAttrs}>`,
    `  <div class="results-item-main equipment-library-item-main">`,
    `    <div class="results-item-title equipment-library-item-title">${safeName}${usedBadge}</div>`,
    `    <div class="results-item-meta equipment-library-item-meta">`,
    `      <span>${escapeHtml(typeLabel)}</span>`,
    `      <span>${escapeHtml(categoryLabel)}</span>`,
    `      <span>${escapeHtml(originLabel)}</span>`,
    `      ${creatorBadge}`,
    `      ${missingBadge}`,
    `      <span>${safeId}</span>`,
    `      ${metadataBadges}`,
    `      ${tagsBadge}`,
    `    </div>`,
    `    <div class="results-item-path equipment-library-item-path" title="${escapeHtml(item.filePath)}">${escapeHtml(item.filePath || "(no file path)")}</div>`,
    `  </div>`,
    `  <div class="results-item-actions equipment-library-item-actions">`,
    `    ${editAction}`,
    `    ${copyPathAction}`,
    `    ${browseAction}`,
    `    ${deleteAction}`,
    `  </div>`,
    `</div>`,
  ].join("\n");
}
