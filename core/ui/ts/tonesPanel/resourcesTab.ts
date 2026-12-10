/**
 * Tones → Resource Library tab: full-page library view sharing LibraryPackGrouping,
 * renderLibraryItemDetailsPanel, renderResourceMetaParts, thumbnails, compact tag bar,
 * Manage Tags modal, Tone3000 content-hash lookup, and the pill-enabled Edit popover,
 * plus bulk tagging/categorising/blending/deletion, App Data storage visibility,
 * keyboard auditioning, OS file drop / Import Files…, and drag-to-chain.
 */

import { updateAppSetting } from "../appSettingsStore.js";
import { postMessage } from "../bridge.js";
import { createDeferredView } from "../deferredView.js";
import { showConfirm } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import { getResourceTags } from "../resourceBrowser/helpers.js";
import { groupLibraryByPack, isPackGroupingEnabled, LibraryPackGrouping } from "../resourceBrowser/libraryPacks.js";
import { openResourceLibraryTagManager } from "../resourceBrowser/libraryTagActions.js";
import { RESOURCE_FAVORITES_SETTING } from "../resourceBrowser/settings.js";
import { countTags, normalizeTagKey, renderCompactTagBar } from "../resourceBrowser/tagBar.js";
import type { ResourceType } from "../resourceBrowser/types.js";
import { importDroppedLibraryFiles, inferDroppedLocalResourceType } from "../settings/libraryActions.js";
import { initLibraryCleanup, updateResourceCleanupVisibility } from "../settings/libraryCleanup.js";
import { inferResourceOrigin } from "../settings/libraryData.js";
import { registerLibraryRefreshListener } from "../settings/libraryView.js";
import { buildUsedResourceSet, getActiveChainResources } from "../settings/resourceUsage.js";
import { dispatchResourceItemDragStart } from "../signalPath/resourceItemDragEvents.js";
import { uiState } from "../state.js";
import { lookUpOnTone3000 } from "../tone3000ContentHash.js";
import { tone3000ToneFromResource } from "../tone3000Shared.js";
import type { LibraryResource } from "../types.js";
import { copyTextToClipboard, escapeHtml } from "../utils.js";
import {
  openBlendForResources,
  renderStorageIndicator,
  runBulkAddTags,
  runBulkDelete,
  quickLoadLibraryRow,
  runBulkRemoveTags,
  runBulkSetCategory,
  type TypedResource,
} from "./resourcesTabActions.js";
import {
  filterAndSortLibraryResources,
  getAllTypedLibraryResources,
  populateLibraryFilterSelects,
  renderLibraryPackFooterDetails,
  renderLibraryResourceRow,
} from "./resourcesTabRender.js";
import { EMPTY_LIBRARY_FILTER, bindSavedFilterBar, setSelectValue, type LibraryFilterState } from "./savedFilters.js";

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
let filtersToggleBtn: HTMLButtonElement | null = null;
let secondaryFiltersRow: HTMLElement | null = null;
let resetFiltersBtn: HTMLButtonElement | null = null;
let cleanupScopeSelect: HTMLSelectElement | null = null;
let cleanupBtn: HTMLButtonElement | null = null;
let storageEl: HTMLElement | null = null;
let selectAllCheck: HTMLInputElement | null = null;
let tagFilterBar: HTMLElement | null = null;
let bulkBar: HTMLElement | null = null;
let bulkCountEl: HTMLElement | null = null;
let bulkBlendBtn: HTMLButtonElement | null = null;
let summaryEl: HTMLElement | null = null;
let resultsEl: HTMLElement | null = null;

let favoritesOnly = false;
let secondaryFiltersOpen = false;
let creatorFilterState = "all";
let expandedItemId: string | null = null;
let focusedRowIndex = -1;
let lastCheckedKey: string | null = null;
const activeTagFilters = new Set<string>();
const selectedKeys = new Set<string>();
let renderedLimit = WINDOW_STEP;
let lastFiltered: TypedResource[] = [];
const packItemsByKey = new Map<string, { title: string; items: TypedResource[] }>();

let refreshSavedFilters = (): void => {};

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
  if (fav) next.add(id);
  else next.delete(id);
  updateAppSetting(RESOURCE_FAVORITES_SETTING, Array.from(next));
}

function setResourcesFavoriteBulk(ids: string[], fav: boolean): void {
  const next = getFavoriteIds();
  for (const id of ids) {
    if (fav) next.add(id);
    else next.delete(id);
  }
  updateAppSetting(RESOURCE_FAVORITES_SETTING, Array.from(next));
}

function isBuiltInResource(res: LibraryResource): boolean {
  return inferResourceOrigin(res.filePath ?? "", res.metadata, res.inAppData) === "Built-in";
}

function countActiveSecondaryFilters(): number {
  let count = 0;
  if ((categorySelect?.value ?? "all") !== "all") count += 1;
  if ((archSelect?.value ?? "all") !== "all") count += 1;
  if ((creatorSelect?.value ?? "all") !== "all") count += 1;
  if ((sourceSelect?.value ?? "all") !== "all") count += 1;
  if ((usageSelect?.value ?? "all") !== "all") count += 1;
  return count;
}

function hasAnyActiveFilter(): boolean {
  return Boolean(
    (searchInput?.value ?? "").trim()
    || (typeSelect?.value ?? "all") !== "all"
    || favoritesOnly
    || activeTagFilters.size > 0
    || countActiveSecondaryFilters() > 0,
  );
}

function syncFavButtons(): void {
  favAllBtn?.classList.toggle("active", !favoritesOnly);
  favAllBtn?.setAttribute("aria-pressed", favoritesOnly ? "false" : "true");
  favOnlyBtn?.classList.toggle("active", favoritesOnly);
  favOnlyBtn?.setAttribute("aria-pressed", favoritesOnly ? "true" : "false");
}

function readFilterState(): LibraryFilterState {
  return {
    query: (searchInput?.value ?? "").trim(), type: typeSelect?.value ?? "all", category: categorySelect?.value ?? "all",
    architecture: archSelect?.value ?? "all", creator: creatorSelect?.value ?? "all", source: sourceSelect?.value ?? "all",
    usage: usageSelect?.value ?? "all", sort: sortSelect?.value ?? "name", favoritesOnly, tags: Array.from(activeTagFilters),
  };
}

function applyFilterState(next: LibraryFilterState): void {
  if (searchInput) searchInput.value = next.query;
  setSelectValue(typeSelect, next.type);
  setSelectValue(categorySelect, next.category);
  setSelectValue(archSelect, next.architecture);
  setSelectValue(sourceSelect, next.source);
  setSelectValue(usageSelect, next.usage);
  setSelectValue(sortSelect, next.sort);
  creatorFilterState = next.creator;
  favoritesOnly = next.favoritesOnly;
  activeTagFilters.clear();
  next.tags.forEach((tag) => activeTagFilters.add(tag));
  syncFavButtons();
  renderedLimit = WINDOW_STEP;
  render();
}

function resetAllFilters(): void {
  applyFilterState({ ...EMPTY_LIBRARY_FILTER, sort: sortSelect?.value ?? "name" });
}

function toggleTagFilter(tag: string): void {
  const norm = normalizeTagKey(tag);
  const existing = Array.from(activeTagFilters).find((t) => normalizeTagKey(t) === norm);
  if (existing) activeTagFilters.delete(existing);
  else activeTagFilters.add(tag);
  renderedLimit = WINDOW_STEP;
  render();
}

function updateHeaderControls(): void {
  const secCount = countActiveSecondaryFilters();
  if (filtersToggleBtn) {
    filtersToggleBtn.textContent = secCount > 0 ? `Filters (${secCount})` : "Filters";
    filtersToggleBtn.classList.toggle("has-filters", secCount > 0);
    filtersToggleBtn.setAttribute("aria-expanded", secondaryFiltersOpen ? "true" : "false");
  }
  if (secondaryFiltersRow) {
    secondaryFiltersRow.hidden = !secondaryFiltersOpen;
  }
  if (resetFiltersBtn) {
    resetFiltersBtn.hidden = !hasAnyActiveFilter();
  }
  renderStorageIndicator(storageEl, cleanupBtn, cleanupScopeSelect?.value ?? "all");
  refreshSavedFilters();
}

function updateBulkBar(): void {
  if (!bulkBar || !bulkCountEl) return;
  const targets = getSelectedResources();
  const count = targets.length;
  bulkBar.hidden = count === 0;
  bulkCountEl.textContent = `${count} selected`;
  if (bulkBlendBtn) {
    const namCount = targets.filter((r) => r._resourceType === "nam").length;
    bulkBlendBtn.hidden = !(namCount >= 2 && isFeatureEnabled(Features.BlendTools));
  }
  if (selectAllCheck) {
    const selectable = lastFiltered.filter((r) => !isBuiltInResource(r));
    const allChecked = selectable.length > 0 && selectable.every((r) => selectedKeys.has(`${r._resourceType}:${r.id}`));
    const someChecked = selectable.some((r) => selectedKeys.has(`${r._resourceType}:${r.id}`));
    selectAllCheck.checked = allChecked;
    selectAllCheck.indeterminate = !allChecked && someChecked;
    selectAllCheck.disabled = selectable.length === 0;
  }
}

function getSelectedResources(): TypedResource[] {
  const all = getAllTypedLibraryResources();
  return all.filter((r) => selectedKeys.has(`${r._resourceType}:${r.id}`) && !isBuiltInResource(r));
}

function render(): void {
  if (!resultsEl) return;

  const allTyped = getAllTypedLibraryResources();
  const typeFilter = typeSelect?.value ?? "all";
  const typeFiltered = typeFilter === "all"
    ? allTyped
    : allTyped.filter((res) => res._resourceType === typeFilter);

  creatorFilterState = populateLibraryFilterSelects(
    typeFiltered,
    categorySelect,
    creatorSelect,
    archSelect,
    typeFilter,
    creatorFilterState,
  );
  updateHeaderControls();

  const query = (searchInput?.value ?? "").trim().toLowerCase();
  const category = categorySelect?.value ?? "all";
  const architecture = archSelect?.value ?? "all";
  const creator = creatorSelect?.value ?? creatorFilterState ?? "all";
  const sourceFilter = sourceSelect?.value ?? "all";
  const usageFilter = usageSelect?.value ?? "all";
  const usedResources = buildUsedResourceSet();
  const activeChain = getActiveChainResources();
  const activeTags = Array.from(activeTagFilters);

  // Scope tag bar to active type + category (prevents cab pack tags showing when filtering reverb IRs).
  const categoryScoped = category === "all"
    ? typeFiltered
    : typeFiltered.filter((res) => ((res.category ?? "").trim() || "Uncategorized") === category);

  const sortMode = sortSelect?.value ?? "name";
  const filtered = filterAndSortLibraryResources(categoryScoped, {
    query,
    architecture,
    creator,
    sourceFilter,
    usageFilter,
    sortMode,
    favoritesOnly,
    activeTags,
    usedResources,
    isFavorite: isResourceFavorite,
  });

  lastFiltered = filtered;
  const visibleKeys = new Set(allTyped.map((r) => `${r._resourceType}:${r.id}`));
  for (const key of Array.from(selectedKeys)) {
    if (!visibleKeys.has(key)) selectedKeys.delete(key);
  }
  updateBulkBar();

  renderCompactTagBar(tagFilterBar, {
    tagCounts: countTags(categoryScoped.map((res) => getResourceTags(res))),
    activeTags: activeTagFilters,
    maxInline: 14,
    showManageButton: true,
    emptyMessage: "",
  });

  if (summaryEl) {
    summaryEl.textContent = `Showing ${filtered.length} of ${allTyped.length} resources`;
  }

  if (!filtered.length) {
    resultsEl.innerHTML = `<div class="results-empty resource-browser-empty">No resources match the current filters.${hasAnyActiveFilter() ? ` <button type="button" class="btn btn-secondary tones-empty-reset-btn">Reset filters</button>` : ""}</div>`;
    return;
  }

  const preserveOrder = sortMode !== "name";
  const groupingOn = isPackGroupingEnabled();
  const totalTopLevel = groupingOn
    ? groupLibraryByPack(filtered, isResourceFavorite, preserveOrder).length
    : filtered.length;
  const remaining = Math.max(0, totalTopLevel - renderedLimit);

  packItemsByKey.clear();

  const listHtml = packGrouping.render(
    resultsEl,
    filtered,
    {
      selectedId: "",
      openAll: Boolean(query) || favoritesOnly,
      isFavorite: isResourceFavorite,
      getResourceType: (raw) => (raw as TypedResource)._resourceType,
      preserveOrder,
      maxEntries: renderedLimit,
      renderPackPrefix: (pack, items) => {
        const typed = items as TypedResource[];
        packItemsByKey.set(pack.key, { title: pack.title, items: typed });
        const editable = typed.filter((r) => !isBuiltInResource(r));
        if (!editable.length) return "";
        const allSel = editable.every((r) => selectedKeys.has(`${r._resourceType}:${r.id}`));
        return `<input type="checkbox" class="tones-pack-check" data-pack-key="${escapeHtml(pack.key)}" title="Select all editable items in &quot;${escapeHtml(pack.title)}&quot;" aria-label="Select pack ${escapeHtml(pack.title)}"${allSel ? " checked" : ""} />`;
      },
    },
    (rawRes, titleInPack) => renderLibraryResourceRow(rawRes as TypedResource, titleInPack, {
      categoryFilter: category,
      typeFilter,
      selectedKeys,
      usedResources,
      activeChain,
      expandedItemId,
      isFavorite: isResourceFavorite,
      isBuiltIn: isBuiltInResource,
    }),
    (pack, items) => {
      const typedItems = items as TypedResource[];
      packItemsByKey.set(pack.key, { title: pack.title, items: typedItems });
      return renderLibraryPackFooterDetails(pack.key, typedItems, usedResources, isBuiltInResource);
    },
  );

  const showMoreHtml = remaining > 0
    ? `<div class="tones-library-show-more-wrap"><button type="button" class="btn btn-secondary tones-library-show-more">Show more (${remaining} remaining)</button></div>`
    : "";
  resultsEl.innerHTML = listHtml + showMoreHtml;
}

function handleResultsClick(event: Event): void {
  const target = event.target as HTMLElement | null;
  if (!target) return;

  if (target.closest(".tones-empty-reset-btn")) {
    resetAllFilters();
    return;
  }

  if (target.closest(".tones-library-show-more")) {
    renderedLimit += WINDOW_STEP;
    render();
    return;
  }

  const tagPill = target.closest<HTMLElement>("[data-filter-tag]");
  if (tagPill) {
    const tag = tagPill.dataset.filterTag ?? "";
    if (tag) toggleTagFilter(tag);
    return;
  }

  const packCheck = target.closest<HTMLInputElement>(".tones-pack-check");
  if (packCheck) {
    const packKey = packCheck.dataset.packKey ?? "";
    const pack = packItemsByKey.get(packKey);
    if (pack) {
      for (const r of pack.items) {
        if (isBuiltInResource(r)) continue;
        const key = `${r._resourceType}:${r.id}`;
        if (packCheck.checked) selectedKeys.add(key);
        else selectedKeys.delete(key);
      }
      updateBulkBar();
      render();
    }
    return;
  }

  const checkEl = target.closest<HTMLInputElement>(".tones-library-row-check");
  if (checkEl) {
    const key = checkEl.dataset.key ?? "";
    if (key) {
      const mouseEvent = event as MouseEvent;
      if (mouseEvent.shiftKey && lastCheckedKey) {
        const keys = lastFiltered.filter((r) => !isBuiltInResource(r)).map((r) => `${r._resourceType}:${r.id}`);
        const a = keys.indexOf(lastCheckedKey);
        const b = keys.indexOf(key);
        if (a >= 0 && b >= 0) {
          const [start, end] = a < b ? [a, b] : [b, a];
          for (let i = start; i <= end; i += 1) {
            if (checkEl.checked) selectedKeys.add(keys[i]);
            else selectedKeys.delete(keys[i]);
          }
          lastCheckedKey = key;
          updateBulkBar();
          render();
          return;
        }
      }
      if (checkEl.checked) selectedKeys.add(key);
      else selectedKeys.delete(key);
      lastCheckedKey = key;
      updateBulkBar();
    }
    return;
  }

  const quickLoadBtn = target.closest<HTMLButtonElement>(".tones-library-quick-load");
  if (quickLoadBtn) {
    if (resultsEl) quickLoadLibraryRow(resultsEl, quickLoadBtn);
    return;
  }

  const packBlendBtn = target.closest<HTMLButtonElement>(".tones-pack-blend-btn");
  if (packBlendBtn) {
    const pack = packItemsByKey.get(packBlendBtn.dataset.packKey ?? "");
    if (pack) {
      const modelIds = pack.items.filter((r) => r._resourceType === "nam").map((r) => r.id);
      openBlendForResources(pack.title, packBlendBtn.dataset.packKey ?? "", modelIds);
    }
    return;
  }

  const packDeleteBtn = target.closest<HTMLButtonElement>(".tones-pack-delete-btn");
  if (packDeleteBtn) {
    const pack = packItemsByKey.get(packDeleteBtn.dataset.packKey ?? "");
    if (pack) {
      const used = buildUsedResourceSet();
      const deletable = pack.items.filter((r) => !isBuiltInResource(r) && !used.has(`${r._resourceType}:${r.id}`));
      if (!deletable.length) return;
      void showConfirm(`Delete ${deletable.length} unused resource${deletable.length === 1 ? "" : "s"} from "${pack.title}"?`, "Delete Pack Resources").then((ok) => {
        if (!ok) return;
        postMessage({
          type: "cleanupResourceLibrary",
          scope: "all",
          removeFiles: true,
          resources: deletable.map((r) => ({ type: r._resourceType, id: r.id })),
        });
      });
    }
    return;
  }

  const favBtn = target.closest<HTMLButtonElement>(".resource-browser-item-fav-toggle");
  if (favBtn) {
    const id = favBtn.dataset.resourceId ?? "";
    if (id) {
      setResourceFavorite(id, !isResourceFavorite(id));
      render();
    }
    return;
  }

  const editBtn = target.closest<HTMLButtonElement>(".resource-browser-item-edit-btn");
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

  const detailsBtn = target.closest<HTMLButtonElement>(".resource-browser-item-details-btn");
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

  const revealBtn = target.closest<HTMLButtonElement>(".resource-browser-reveal-path-btn");
  if (revealBtn) {
    const path = revealBtn.dataset.path ?? "";
    if (path) postMessage({ type: "revealFileInFolder", path });
    return;
  }

  const changePathBtn = target.closest<HTMLButtonElement>(".resource-browser-change-path-btn");
  if (changePathBtn) {
    const id = changePathBtn.dataset.resourceId ?? "";
    const match = lastFiltered.find((res) => res.id === id);
    if (match) {
      postMessage({ type: "browseLibraryResourcePath", resourceType: match._resourceType, resourceId: match.id });
    }
    return;
  }

  const copyBtn = target.closest<HTMLButtonElement>(".resource-browser-local-path-copy-btn");
  if (copyBtn) {
    const id = copyBtn.dataset.resourceId ?? "";
    const match = lastFiltered.find((res) => res.id === id);
    if (match?.filePath) {
      void copyTextToClipboard(match.filePath).then(() => showNotification("Path copied", match.filePath ?? ""));
    }
    return;
  }

  const lookupBtn = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-lookup-btn");
  if (lookupBtn) {
    const entry = lookupBtn.closest(".resource-browser-library-entry");
    const row = entry?.querySelector<HTMLElement>(".resource-browser-item-row");
    const type = (row?.dataset.resourceType ?? "nam") as ResourceType;
    void lookUpOnTone3000(lookupBtn, type, (matched) => {
      if (matched) packGrouping.revealPack(`tone:${matched.toneId}`);
      render();
    });
    return;
  }

  const openToneBtn = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-btn");
  if (openToneBtn) {
    const id = openToneBtn.dataset.resourceId ?? "";
    const match = lastFiltered.find((res) => res.id === id);
    const tone = match ? tone3000ToneFromResource(match) : null;
    if (tone) {
      void Promise.all([import("../tonesPanelLink.js"), import("../tone3000TonePage.js")]).then(
        ([{ requestTonesTab }, { openTone3000TonePage }]) => {
          requestTonesTab("tone3000");
          openTone3000TonePage(tone);
        },
      );
    }
    return;
  }

  const deleteBtn = target.closest<HTMLButtonElement>(".resource-browser-item-delete-btn");
  if (deleteBtn && !deleteBtn.disabled) {
    const id = deleteBtn.dataset.resourceId ?? "";
    const type = (deleteBtn.dataset.resourceType ?? "nam") as ResourceType;
    const match = lastFiltered.find((res) => res.id === id && res._resourceType === type);
    if (!match) return;
    void showConfirm(`Delete "${match.name || match.id}" from your resource library?`, "Delete Resource").then((ok) => {
      if (!ok) return;
      postMessage({ type: "deleteLibraryResource", resourceType: type, resourceId: id });
    });
  }
}

function handleResultsKeyDown(event: KeyboardEvent): void {
  if (!resultsEl) return;
  const rows = Array.from(resultsEl.querySelectorAll<HTMLElement>(".resource-browser-item-row[data-resource-id]"));
  if (!rows.length) return;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    focusedRowIndex = event.key === "ArrowDown"
      ? Math.min(rows.length - 1, focusedRowIndex + 1)
      : Math.max(0, focusedRowIndex <= 0 ? 0 : focusedRowIndex - 1);
    rows.forEach((r, idx) => r.classList.toggle("is-kbd-focused", idx === focusedRowIndex));
    rows[focusedRowIndex]?.scrollIntoView({ block: "nearest" });
  } else if (event.key === "Enter" && focusedRowIndex >= 0 && rows[focusedRowIndex]) {
    event.preventDefault();
    quickLoadLibraryRow(resultsEl, rows[focusedRowIndex]);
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
    filtersToggleBtn = document.getElementById("tones-library-filters-toggle") as HTMLButtonElement | null;
    secondaryFiltersRow = document.getElementById("tones-library-secondary-filters");
    resetFiltersBtn = document.getElementById("tones-library-reset-filters") as HTMLButtonElement | null;
    cleanupScopeSelect = document.getElementById("tones-library-cleanup-scope") as HTMLSelectElement | null;
    cleanupBtn = document.getElementById("tones-library-cleanup-btn") as HTMLButtonElement | null;
    storageEl = document.getElementById("tones-library-storage");
    selectAllCheck = document.getElementById("tones-library-select-all") as HTMLInputElement | null;
    tagFilterBar = document.getElementById("tones-library-tag-filters");
    bulkBar = document.getElementById("tones-library-bulk-bar");
    bulkCountEl = document.getElementById("tones-library-bulk-count");
    bulkBlendBtn = document.getElementById("tones-library-bulk-blend") as HTMLButtonElement | null;
    summaryEl = document.getElementById("tones-library-summary");

    const resetAndRender = (): void => {
      renderedLimit = WINDOW_STEP;
      focusedRowIndex = -1;
      render();
    };

    let searchTimer: number | null = null;
    searchInput?.addEventListener("input", () => {
      if (searchTimer !== null) window.clearTimeout(searchTimer);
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
    cleanupScopeSelect?.addEventListener("change", () => {
      renderStorageIndicator(storageEl, cleanupBtn, cleanupScopeSelect?.value ?? "all");
    });
    creatorSelect?.addEventListener("change", () => {
      creatorFilterState = creatorSelect?.value ?? "all";
      resetAndRender();
    });

    filtersToggleBtn?.addEventListener("click", () => {
      secondaryFiltersOpen = !secondaryFiltersOpen;
      updateHeaderControls();
    });
    resetFiltersBtn?.addEventListener("click", resetAllFilters);

    const importBtn = document.getElementById("tones-library-import-btn");
    const importInput = document.getElementById("tones-library-import-input") as HTMLInputElement | null;
    importBtn?.addEventListener("click", () => importInput?.click());
    importInput?.addEventListener("change", () => {
      const files = Array.from(importInput.files ?? []).filter((f) => inferDroppedLocalResourceType(f.name) !== null);
      importInput.value = "";
      if (files.length) void importDroppedLibraryFiles(files);
    });

    selectAllCheck?.addEventListener("change", () => {
      const selectable = lastFiltered.filter((r) => !isBuiltInResource(r));
      for (const r of selectable) {
        const key = `${r._resourceType}:${r.id}`;
        if (selectAllCheck?.checked) selectedKeys.add(key);
        else selectedKeys.delete(key);
      }
      updateBulkBar();
      render();
    });

    document.getElementById("tones-library-bulk-tag")?.addEventListener("click", () => void runBulkAddTags(getSelectedResources()));
    document.getElementById("tones-library-bulk-untag")?.addEventListener("click", () => void runBulkRemoveTags(getSelectedResources()));
    document.getElementById("tones-library-bulk-category")?.addEventListener("click", () => {
      const cats = Array.from(new Set(getAllTypedLibraryResources().map((r) => (r.category ?? "").trim()).filter(Boolean))).sort();
      void runBulkSetCategory(getSelectedResources(), cats);
    });
    document.getElementById("tones-library-bulk-fav")?.addEventListener("click", () => {
      const targets = getSelectedResources();
      if (!targets.length) return;
      const allFav = targets.every((r) => isResourceFavorite(r.id));
      setResourcesFavoriteBulk(targets.map((r) => r.id), !allFav);
      showNotification(allFav ? "Removed from favourites" : "Added to favourites", `${targets.length} resource${targets.length === 1 ? "" : "s"} updated.`);
      render();
    });
    bulkBlendBtn?.addEventListener("click", () => {
      const nams = getSelectedResources().filter((r) => r._resourceType === "nam");
      openBlendForResources("Custom Blend", "", nams.map((r) => r.id));
    });
    document.getElementById("tones-library-bulk-delete")?.addEventListener("click", () => {
      void runBulkDelete(getSelectedResources(), (deleted) => {
        deleted.forEach((k) => selectedKeys.delete(k));
        updateBulkBar();
      });
    });
    document.getElementById("tones-library-bulk-clear")?.addEventListener("click", () => {
      selectedKeys.clear();
      updateBulkBar();
      render();
    });

    resultsEl.addEventListener("scroll", () => {
      if (!resultsEl) return;
      const total = isPackGroupingEnabled()
        ? groupLibraryByPack(lastFiltered, isResourceFavorite, (sortSelect?.value ?? "name") !== "name").length
        : lastFiltered.length;
      if (renderedLimit >= total) return;
      if (resultsEl.scrollTop + resultsEl.clientHeight >= resultsEl.scrollHeight - 240) {
        renderedLimit += WINDOW_STEP;
        render();
      }
    });

    refreshSavedFilters = bindSavedFilterBar(document.getElementById("tones-library-saved-filters"), readFilterState, applyFilterState);
    favAllBtn?.addEventListener("click", () => {
      favoritesOnly = false;
      syncFavButtons();
      resetAndRender();
    });
    favOnlyBtn?.addEventListener("click", () => {
      favoritesOnly = true;
      syncFavButtons();
      resetAndRender();
    });

    tagFilterBar?.addEventListener("click", (event) => {
      const chip = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>(".preset-tag-filter-chip");
      if (!chip) return;
      const tag = chip.dataset.tag ?? "";
      if (tag === "__manage__") {
        openResourceLibraryTagManager({
          getScopedResources: () => {
            const typeFilter = typeSelect?.value ?? "all";
            const cat = categorySelect?.value ?? "all";
            return getAllTypedLibraryResources().filter((r) =>
              (typeFilter === "all" || r._resourceType === typeFilter)
              && (cat === "all" || ((r.category ?? "").trim() || "Uncategorized") === cat),
            );
          },
          activeTags: activeTagFilters,
          onFiltersChanged: resetAndRender,
        });
        return;
      }
      if (!tag || tag === "__clear__") {
        activeTagFilters.clear();
        resetAndRender();
        return;
      }
      toggleTagFilter(tag);
    });

    resultsEl.addEventListener("click", handleResultsClick);
    resultsEl.addEventListener("keydown", handleResultsKeyDown);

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

    const cleanupRow = document.getElementById("tones-library-cleanup-row");
    initLibraryCleanup(cleanupBtn, cleanupScopeSelect, cleanupRow);
    updateResourceCleanupVisibility(isFeatureEnabled(Features.ResourceCleanup));

    registerLibraryRefreshListener(() => deferredView.request());
  }

  render();
}
