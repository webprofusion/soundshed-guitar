/**
 * Tones → Models & IRs: the library, the folders on this machine and their index on one page.
 *
 * The rail picks the source; one toolbar (search, Kind, ♥, Tags, Sort, Filters, ⋯) serves every
 * source; the list is windowed and, for the index, paged by the engine. This module holds the
 * page's state and decides what is listed; rows and what is done to them live beside it
 * (list.ts, rowEvents.ts, actions.ts, tools.ts) and the rules in model.ts.
 */

import { getAppSetting, updateAppSetting } from "../../appSettingsStore.js";
import { postMessage } from "../../bridge.js";
import { createDeferredView } from "../../deferredView.js";
import { showConfirm, showPrompt } from "../../dialogs.js";
import { Features, isFeatureEnabled } from "../../featureFlags.js";
import { showNotification } from "../../notifications.js";
import { closePopupMenu, openPopupMenu } from "../../popupMenu.js";
import {
  addFolderRoot, getActiveRootId, getFolderLastLocations, getFolderRoots, isPathWithinRoot, normalizeFolderPath,
  rememberFolderLocation, removeFolderRoot, setActiveRootId,
} from "../../resourceBrowser/folderRoots.js";
import { renderClickableBreadcrumbs } from "../../resourceBrowser/folderSuperpowers.js";
import { isPackGroupingEnabled } from "../../resourceBrowser/libraryPacks.js";
import { openResourceLibraryTagManager } from "../../resourceBrowser/libraryTagActions.js";
import { isRowAvailable } from "../../resourceBrowser/resourceRow.js";
import { confirmRemoveFolder } from "../../resourceBrowser/rowActions.js";
import { LIBRARY_GROUP_PACKS_SETTING } from "../../resourceBrowser/settings.js";
import type { FolderRoot } from "../../resourceBrowser/types.js";
import { VirtualList } from "../../resourceBrowser/virtualList.js";
import { importDroppedLibraryFiles } from "../../settings/libraryActions.js";
import { registerLibraryRefreshListener } from "../../settings/libraryView.js";
import { uiState } from "../../state.js";
import { readSavedLibraryFilters, withSavedLibraryFilter, writeSavedLibraryFilters } from "../savedFilters.js";
import { bulkModel } from "./bulk.js";
import {
  aggregatedFacets, aggregatedTotalCount, bindModelsData, buildAllRows, clearFolderListing, clearIndexListing,
  favouriteIds, fileRows, folderView, indexListing, libraryRows, localIndexStatus, readRowWorld,
  requestFolderListing, requestIndexListing, requestLocalIndexStatus, requestNextIndexPage, type ModelsDataChange,
} from "./data.js";
import { estimateEntryHeight, listedRows, packEntries, renderEntry, rowEntries, type ListEntry } from "./list.js";
import {
  buildKindOptionsFromCounts, countLabel, EMPTY_FILTER, filterChips, filterFolderFiles, filterForGroup, filterLibraryRows,
  fromSavedFilter, isFilterActive, kindLabelFor, kindMenuItems, parseSourceKey, popoverFilterCount, pruneSelection,
  resolveSource, sameSource, SORT_LABELS, sortRows, sortsFor, sourceKey, toggleTag, toSavedFilter, usesIndex, withoutChip,
  type ModelsFilter, type ModelsSort, type ModelsSource,
} from "./model.js";
import type { PageState } from "./pageState.js";
import { openFiltersPopover, openTagsPopover } from "./popovers.js";
import { bindRowEvents, detailsForRow } from "./rowEvents.js";
import { filesToIdentify, identifyFiles, removeNotFoundEntries, removeUnused, rescanFolders, toolsMenuItems } from "./tools.js";
import {
  ADD_FOLDER_MENU_ID, renderBulkBar, renderChips, renderEmpty, renderProblems, renderRail, railMenuItems, sourceLabel,
  type EmptyState, type RailModel,
} from "./view.js";
import { AppSetting } from "../../generated/appConfig.js";
import { tr } from "../../i18n.js";

/** The folder the page was left in, kept with the slot dialog's folder locations. */
const FOLDER_CONTEXT = "models-page";
const SEARCH_DELAY_MS = 160;

interface Elements {
  panel: HTMLElement;
  rail: HTMLElement;
  sourceBtn: HTMLButtonElement;
  sourceLabel: HTMLElement;
  search: HTMLInputElement;
  kindBtn: HTMLButtonElement;
  kindLabel: HTMLElement;
  favBtn: HTMLButtonElement;
  tagsBtn: HTMLButtonElement;
  tagsCount: HTMLElement;
  sortBtn: HTMLButtonElement;
  sortLabel: HTMLElement;
  filtersBtn: HTMLButtonElement;
  filtersCount: HTMLElement;
  toolsBtn: HTMLButtonElement;
  count: HTMLElement;
  chips: HTMLElement;
  path: HTMLElement;
  upBtn: HTMLButtonElement;
  crumbs: HTMLElement;
  problems: HTMLElement;
  list: HTMLElement;
  bulk: HTMLElement;
  importInput: HTMLInputElement;
}

const state: PageState = {
  source: { group: "library", id: "all" },
  filter: { ...EMPTY_FILTER, tags: [] },
  folderPath: "",
  selected: new Set(),
  anchorKey: null,
  highlightKey: null,
  expandedKey: null,
  expandedTab: "details",
  allMetadataKey: null,
  packSections: new Map(),
  entries: [],
  rows: [],
  mode: "library",
  tagCounts: [],
  kindOptions: [],
};

let els: Elements | null = null;
let started = false;
let searchTimer: ReturnType<typeof setTimeout> | null = null;
let browsingForFolder = false;
let indexDirty = false;
const packToggles = new Map<string, boolean>();
/** Saved folders whose listing failed this session: their drive is not connected. */
const offlineFolders = new Set<string>();

const virtualList = new VirtualList<ListEntry>({
  getScrollElement: () => els?.list ?? null,
  estimateHeight: (entry) => estimateEntryHeight(entry, state.expandedKey),
  renderEntry: (entry) => renderEntry(entry, {
    selected: state.selected,
    highlightKey: state.highlightKey,
    expandedKey: state.expandedKey,
    detailsFor: (row) => detailsForRow(row, state.allMetadataKey === row.key, state.expandedTab),
    hideCategory: state.filter.category !== "all",
  }),
});

function isShown(): boolean {
  return Boolean(
    document.getElementById("panel-sharing")?.classList.contains("active")
    && els?.panel.classList.contains("active"),
  );
}

const view = createDeferredView(isShown, () => draw());

function libraryOn(): boolean {
  return isFeatureEnabled(Features.ResourceLibrary);
}

function activeFolder(): FolderRoot | null {
  const source = state.source;
  return source.group === "folders" && source.id === "root" ? getFolderRoots().find((root) => root.id === source.rootId) ?? null : null;
}

/** The filter as the source applies it: "Favourites" is the favourites switch held on. */
function effectiveFilter(): ModelsFilter {
  return state.source.group === "library" && state.source.id === "favourites" ? { ...state.filter, favouritesOnly: true } : state.filter;
}

// ── What is listed ─────────────────────────────────────────────────────────────

interface Listing {
  entries: ListEntry[];
  shown: number;
  total: number;
  empty: EmptyState | null;
  message: string;
}

function syncAggregatedSelectors(): void {
  const facets = aggregatedFacets();
  state.kindOptions = buildKindOptionsFromCounts(facets.categories, true);
  state.tagCounts = facets.tagCounts;
}

function listLibrary(): Listing {
  const filter = effectiveFilter();
  const world = readRowWorld();
  const all = libraryRows(world);
  const visible = sortRows(filterLibraryRows(all, filter, world), filter.sort, world);
  state.mode = "library";
  syncAggregatedSelectors();
  const grouped = isPackGroupingEnabled() && !filter.copiesOf;
  return {
    entries: grouped ? packEntries(visible, (key) => packToggles.get(key), Boolean(filter.query.trim()), filter.sort === "name", (key) => state.packSections.get(key)) : rowEntries(visible),
    shown: visible.length,
    total: all.length,
    empty: visible.length ? null : all.length ? "no-match" : "library-empty",
    message: "",
  };
}

function listDirectory(): Listing {
  const folder = folderView();
  state.mode = "directory";
  syncAggregatedSelectors();
  const listing = folder.listing;
  if (!listing) {
    return { entries: [], shown: 0, total: 0, empty: folder.error ? "error" : "loading", message: folder.error };
  }
  const files = filterFolderFiles(listing.files, state.filter);
  const rows = fileRows(files, readRowWorld());
  const entries: ListEntry[] = [
    ...listing.dirs.map((dir): ListEntry => ({ key: `dir:${dir.path}`, kind: "dir", dir })),
    ...rowEntries(rows),
  ];
  if (listing.truncated) {
    entries.push({ key: "foot", kind: "foot", text: tr("library.thisFolderHoldsMoreThan") });
  }
  return {
    entries,
    shown: files.length,
    total: listing.files.length,
    empty: entries.length ? null : listing.files.length ? "no-match" : "folder-empty",
    message: "",
  };
}

function listIndex(): Listing {
  const listing = indexListing();
  const folder = activeFolder();
  state.mode = "index";
  syncAggregatedSelectors();
  const everything = localIndexStatus().stats?.totalEntries;
  if (!listing || (listing.loading && !listing.files.length)) {
    return { entries: [], shown: 0, total: 0, empty: "loading", message: "" };
  }
  const rows = fileRows(listing.files, readRowWorld({ basePath: folder ? state.folderPath || folder.path : "" }));
  const entries = rowEntries(rows);
  if (listing.hasMore) entries.push({ key: "foot", kind: "foot", text: tr("library.loadingMore") });
  const narrowed = isFilterActive(state.filter) || Boolean(folder);
  const empty: EmptyState | null = rows.length
    ? null
    : narrowed ? "no-match" : getFolderRoots().length ? "index-empty" : "no-folders";
  return {
    entries,
    shown: listing.total,
    total: !folder && typeof everything === "number" ? Math.max(everything, listing.total) : listing.total,
    empty,
    message: "",
  };
}

function listAll(): Listing {
  state.mode = "all";
  syncAggregatedSelectors();
  const filter = effectiveFilter();
  const built = buildAllRows(filter, usesIndex(state.source, filter));
  const entries = rowEntries(built.rows);
  if (built.hasMore || (built.loading && built.rows.length > 0)) entries.push({ key: "foot", kind: "foot", text: tr("library.loadingMore") });
  const empty: EmptyState | null = built.rows.length ? null : built.loading ? "loading" : built.narrowed ? "no-match" : "library-empty";
  return { entries, shown: built.shown, total: built.total, empty, message: "" };
}

function computeListing(): Listing {
  if (state.source.group === "all") return listAll();
  if (state.source.group === "library") return listLibrary();
  return usesIndex(state.source, state.filter) ? listIndex() : listDirectory();
}

// ── Drawing ────────────────────────────────────────────────────────────────────

function railModel(): RailModel {
  const favourites = favouriteIds();
  let libraryCount = 0;
  let favouriteCount = 0;
  if (libraryOn()) {
    for (const type of ["nam", "ir"]) {
      for (const resource of uiState.resourceLibrary[type] ?? []) {
        libraryCount += 1;
        const contentHash = (resource.metadata?.contentHash ?? "").trim();
        if (favourites.has(resource.id) || (contentHash && favourites.has(`idx:${contentHash}`))) favouriteCount += 1;
      }
    }
  }
  const total = localIndexStatus().stats?.totalEntries;
  return {
    library: libraryOn(),
    allCount: libraryOn() ? aggregatedTotalCount() : null,
    libraryCount,
    favouriteCount,
    savedFilters: readSavedLibraryFilters().map((saved) => saved.name),
    indexCount: typeof total === "number" ? total : null,
    folders: getFolderRoots().map((root) => ({ id: root.id, label: root.label, path: root.path, offline: offlineFolders.has(root.id) })),
    active: state.source,
  };
}

function drawToolbar(listing: Listing): void {
  if (!els) return;
  const filter = state.filter;
  const group = state.source.group;
  const rail = railModel();
  els.rail.innerHTML = renderRail(rail);
  els.sourceLabel.textContent = sourceLabel(rail);
  if (document.activeElement !== els.search && els.search.value !== filter.query) els.search.value = filter.query;
  els.kindLabel.textContent = kindLabelFor(filter);
  els.kindBtn.classList.toggle("is-set", filter.type !== "all" || filter.category !== "all");
  const favouritesSource = group === "library" && state.source.id === "favourites";
  els.favBtn.hidden = favouritesSource;
  els.favBtn.setAttribute("aria-pressed", String(filter.favouritesOnly));
  els.tagsCount.hidden = filter.tags.length === 0;
  els.tagsCount.textContent = String(filter.tags.length);
  els.tagsBtn.classList.toggle("is-set", filter.tags.length > 0);
  els.sortLabel.textContent = SORT_LABELS[filter.sort];
  const behind = popoverFilterCount(filter);
  els.filtersCount.hidden = behind === 0;
  els.filtersCount.textContent = String(behind);
  els.filtersBtn.classList.toggle("is-set", behind > 0);
  els.count.textContent = listing.empty === "loading" ? "" : countLabel(listing.shown, listing.total);

  const chips = renderChips(filterChips(filter));
  els.chips.hidden = !chips;
  els.chips.innerHTML = chips;

  const folder = activeFolder();
  const stats = localIndexStatus().stats ?? {};
  const problem = filter.status === "not-found" || filter.status === "offline" ? filter.status : "";
  const problems = (group === "folders" || group === "all") ? renderProblems(stats.missingLocations ?? 0, stats.offlineLocations ?? 0, problem) : "";
  els.path.hidden = !(folder || problems);
  els.upBtn.hidden = !folder;
  els.crumbs.hidden = !folder;
  if (folder) {
    const here = state.folderPath || folder.path;
    renderClickableBreadcrumbs(els.crumbs, here, folder.path, folder.label, state.mode === "index" ? "subfolders" : "folder");
    els.upBtn.disabled = normalizeFolderPath(here) === normalizeFolderPath(folder.path);
  }
  els.problems.innerHTML = problems;
}

function drawBulkBar(): void {
  if (!els) return;
  const chosen = state.rows.filter((row) => state.selected.has(row.key));
  const selectable = state.rows.filter((row) => row.origin === "library" || isRowAvailable(row)).length;
  els.bulk.hidden = chosen.length === 0;
  els.bulk.innerHTML = chosen.length ? renderBulkBar(bulkModel(chosen, selectable)) : "";
}

/** Recomputes what is listed and redraws everything; `scrollTop` 0 starts the list at its top. */
function draw(scrollTop?: number): void {
  if (!els) return;
  const listing = computeListing();
  state.entries = listing.entries;
  state.rows = listedRows(listing.entries);
  // Nothing that is no longer listed stays selected, so no bulk action can reach it.
  const kept = pruneSelection(state.selected, state.rows.map((row) => row.key));
  state.selected.clear();
  kept.forEach((key) => state.selected.add(key));
  const keys = new Set(listing.entries.map((entry) => entry.key));
  if (state.highlightKey && !keys.has(state.highlightKey)) state.highlightKey = null;
  if (state.expandedKey && !keys.has(state.expandedKey)) state.expandedKey = null;
  if (state.anchorKey && !keys.has(state.anchorKey)) state.anchorKey = null;

  drawToolbar(listing);
  virtualList.setEntries(listing.entries);
  if (listing.empty) {
    els.list.classList.remove("is-virtualized");
    els.list.innerHTML = renderEmpty(listing.empty, listing.message);
  } else {
    virtualList.renderWindow(scrollTop ?? els.list.scrollTop);
  }
  els.list.setAttribute("aria-busy", String(listing.empty === "loading"));
  drawBulkBar();
}

/** Redraws the rows in view and the bulk bar, without recomputing the listing. */
function redrawRows(): void {
  if (!els || !state.entries.length) return;
  virtualList.renderWindow();
  drawBulkBar();
}

// ── Loading a source ───────────────────────────────────────────────────────────

/** Asks the engine for what the source and the filter need, then draws. */
function load(resetScroll = true): void {
  indexDirty = false;
  if (searchTimer) { clearTimeout(searchTimer); searchTimer = null; }
  const source = state.source;
  const folder = activeFolder();
  if ((source.group === "folders" || source.group === "all") && usesIndex(source, state.filter)) {
    clearFolderListing();
    requestIndexListing(state.filter, folder ? state.folderPath || folder.path : "", source.group === "all");
  } else if (source.group === "folders" && folder) {
    clearIndexListing();
    requestFolderListing(state.folderPath || folder.path);
  } else {
    clearIndexListing();
    clearFolderListing();
  }
  if (resetScroll) virtualList.resetMeasurements();
  draw(resetScroll ? 0 : undefined);
}

function rememberSource(): void {
  const key = sourceKey(state.source);
  if (getAppSetting(AppSetting.resourcesModelsIrsSource) !== key) updateAppSetting(AppSetting.resourcesModelsIrsSource, key);
}

function setSource(next: ModelsSource): void {
  const previous = state.source;
  const resolved = resolveSource(next, {
    library: libraryOn(),
    savedFilterNames: readSavedLibraryFilters().map((saved) => saved.name),
    rootIds: getFolderRoots().map((root) => root.id),
  });
  state.source = resolved;
  if (resolved.group === "library" && resolved.id === "saved") {
    const saved = readSavedLibraryFilters().find((entry) => entry.name === resolved.name);
    if (saved) state.filter = fromSavedFilter(saved);
  } else if (previous.group === "library" && previous.id === "saved" && !sameSource(previous, resolved)) {
    // A saved filter is left behind with its source; the order the list was in is kept.
    state.filter = { ...EMPTY_FILTER, tags: [], sort: state.filter.sort };
  }
  state.filter = filterForGroup(state.filter, resolved.group);
  if (resolved.group === "folders" && resolved.id === "root") {
    const folder = getFolderRoots().find((root) => root.id === resolved.rootId);
    const last = getFolderLastLocations()[FOLDER_CONTEXT];
    state.folderPath = folder && last?.rootId === folder.id && isPathWithinRoot(last.path, folder.path) ? last.path : folder?.path ?? "";
    if (folder && getActiveRootId() !== folder.id) setActiveRootId(folder.id);
  } else {
    state.folderPath = "";
  }
  state.expandedKey = state.highlightKey = null;
  state.expandedTab = "details";
  rememberSource();
  load();
}

/** Opens a directory of the saved folder shown. Anything that only the index can answer is dropped. */
function openFolder(path: string, rootId?: string): void {
  const roots = getFolderRoots();
  const folder = (rootId ? roots.find((root) => root.id === rootId) : null)
    ?? roots.find((root) => isPathWithinRoot(path, root.path))
    ?? activeFolder();
  if (!folder) return;
  state.source = { group: "folders", id: "root", rootId: folder.id };
  state.filter = { ...filterForGroup(state.filter, "folders"), query: "", tags: [], status: "all", favouritesOnly: false, copiesOf: null };
  state.folderPath = path || folder.path;
  state.expandedKey = state.highlightKey = null;
  state.expandedTab = "details";
  rememberFolderLocation(FOLDER_CONTEXT, state.folderPath, folder.id);
  rememberSource();
  load();
}

function setFilter(patch: Partial<ModelsFilter>): void {
  state.filter = { ...state.filter, ...patch };
  load();
}

function clearFilters(): void {
  state.filter = { ...EMPTY_FILTER, tags: [], sort: state.filter.sort };
  if (els) els.search.value = "";
  load();
}

// ── Engine replies ─────────────────────────────────────────────────────────────

function onData(what: ModelsDataChange): void {
  if (!started) return;
  if (what === "listing") {
    const folder = activeFolder();
    const view = folderView();
    if (folder && view.error) {
      offlineFolders.add(folder.id);
      // A folder below a saved one that has gone: fall back to the saved folder itself, once.
      if (normalizeFolderPath(view.path) !== normalizeFolderPath(folder.path)) {
        state.folderPath = folder.path;
        requestFolderListing(folder.path);
      }
    } else if (folder && view.listing) {
      offlineFolders.delete(folder.id);
      rememberFolderLocation(FOLDER_CONTEXT, view.listing.path, folder.id);
    }
    if (isShown()) draw(0);
    return;
  }
  if (what === "index-changed") {
    if (isShown() && (state.source.group === "folders" || state.source.group === "all")) load(false);
    else { indexDirty = true; view.request(); }
    return;
  }
  if (what === "metadata" || what === "index") {
    if (isShown()) draw();
    return;
  }
  view.request();
}

function onFolderPicked(event: Event): void {
  if (!browsingForFolder) return;
  browsingForFolder = false;
  const detail = (event as CustomEvent<{ success?: boolean; path?: string; name?: string }>).detail;
  if (!detail?.success || !detail.path) return;
  const { root, added } = addFolderRoot(detail.path, detail.name ?? "");
  setSource({ group: "folders", id: "root", rootId: root.id });
  if (added) showNotification(tr("library.folderAdded"), tr("library.itsFilesAreListedWhere"));
}

function addFolder(): void {
  browsingForFolder = true;
  postMessage({ type: "browseResourceFolder" });
}

// ── Rail ───────────────────────────────────────────────────────────────────────

async function deleteSavedFilter(name: string): Promise<void> {
  if (!(await showConfirm(tr("library.deleteTheSavedFilter", { name }), tr("library.deleteSavedFilter"), { ok: tr("common.delete"), danger: true }))) return;
  writeSavedLibraryFilters(readSavedLibraryFilters().filter((saved) => saved.name !== name));
  if (state.source.group === "library" && state.source.id === "saved" && state.source.name === name) {
    setSource({ group: "library", id: "all" });
  } else {
    draw();
  }
}

async function openFolderMenu(rootId: string, anchor: HTMLElement | null, point?: { x: number; y: number }): Promise<void> {
  const folder = getFolderRoots().find((root) => root.id === rootId);
  if (!folder) return;
  const status = localIndexStatus();
  const choice = await openPopupMenu({
    label: tr("library.actionsFor", { name: folder.label }),
    anchor,
    point,
    items: [
      status.maintenanceAvailable === false
        ? { id: "", label: tr("library.foldersAreScannedByThe"), note: true }
        : { id: "rescan", label: status.running ? tr("common.scanning") : tr("common.rescan"), disabled: Boolean(status.running) },
      { id: "reveal", label: tr("library.showInFileManager") },
      { id: "remove", label: tr("library.removeFromList"), separator: true, danger: true },
    ],
  });
  if (choice === "rescan") {
    rescanFolders();
  } else if (choice === "reveal") {
    postMessage({ type: "revealFileInFolder", path: folder.path });
  } else if (choice === "remove") {
    if (!(await confirmRemoveFolder(folder.label))) return;
    removeFolderRoot(rootId);
    offlineFolders.delete(rootId);
    if (state.source.group === "folders" && state.source.id === "root" && state.source.rootId === rootId) {
      setSource({ group: "folders", id: "all" });
    } else {
      draw();
    }
  }
}

function onRailClick(event: Event): void {
  const target = event.target instanceof Element ? event.target : null;
  const remove = target?.closest<HTMLElement>("[data-delete-filter]");
  if (remove) {
    void deleteSavedFilter(remove.dataset.deleteFilter ?? "");
    return;
  }
  const menu = target?.closest<HTMLElement>("[data-folder-menu]");
  if (menu) {
    void openFolderMenu(menu.dataset.folderMenu ?? "", menu);
    return;
  }
  if (target?.closest("[data-add-folder]")) {
    addFolder();
    return;
  }
  const source = parseSourceKey(target?.closest<HTMLElement>("[data-source]")?.dataset.source);
  if (source) setSource(source);
}

// ── Toolbar ────────────────────────────────────────────────────────────────────

async function openSourceMenu(): Promise<void> {
  if (!els) return;
  const choice = await openPopupMenu({ label: tr("library.whereToLook"), anchor: els.sourceBtn, items: railMenuItems(railModel()) });
  if (choice === ADD_FOLDER_MENU_ID) {
    addFolder();
    return;
  }
  const source = parseSourceKey(choice);
  if (source) setSource(source);
}

async function openKindMenu(): Promise<void> {
  if (!els) return;
  const options = state.kindOptions;
  const items = kindMenuItems(options, state.filter).map((item, index) => (options[index].count < 0 ? { ...item, hint: undefined } : item));
  const choice = await openPopupMenu({ label: tr("common.kind"), anchor: els.kindBtn, items });
  const picked = choice === null ? undefined : options[Number(choice)];
  if (picked) setFilter({ type: picked.type, category: picked.category, ...(picked.type === "ir" ? { architecture: "all" } : {}) });
}

async function openSortMenu(): Promise<void> {
  if (!els) return;
  const sorts = sortsFor(state.source.group);
  const choice = await openPopupMenu({
    label: tr("common.sort"),
    anchor: els.sortBtn,
    items: sorts.map((sort) => ({ id: sort, label: SORT_LABELS[sort], radio: true, checked: state.filter.sort === sort })),
  });
  if (choice && sorts.includes(choice as ModelsSort)) setFilter({ sort: choice as ModelsSort });
}

function manageTags(): void {
  const active = new Set(state.filter.tags);
  openResourceLibraryTagManager({
    getScopedResources: () => [...(uiState.resourceLibrary.nam ?? []), ...(uiState.resourceLibrary.ir ?? [])],
    getTagCounts: () => aggregatedFacets().tagCounts,
    activeTags: active,
    onFiltersChanged: () => setFilter({ tags: Array.from(active) }),
  });
}

async function saveFilters(): Promise<void> {
  const name = (await showPrompt(tr("library.nameTheseFiltersTheyAppear"), "", { title: tr("library.saveTheseFilters"), okLabel: tr("common.save") }))?.trim();
  if (!name) return;
  const saved = withSavedLibraryFilter(readSavedLibraryFilters(), name, toSavedFilter(effectiveFilter()));
  writeSavedLibraryFilters(saved);
  state.source = { group: "library", id: "saved", name: saved.find((entry) => entry.name.toLowerCase() === name.toLowerCase())?.name ?? name };
  rememberSource();
  draw();
  showNotification(tr("library.filtersSaved"), name);
}

async function openToolsMenu(): Promise<void> {
  if (!els) return;
  const choice = await openPopupMenu({
    label: tr("common.tools"),
    anchor: els.toolsBtn,
    alignEnd: true,
    items: toolsMenuItems({ group: state.source.group, status: localIndexStatus(), rows: state.rows }),
  });
  if (choice === "import") els.importInput.click();
  else if (choice === "rescan") rescanFolders();
  else if (choice === "remove-not-found") void removeNotFoundEntries(localIndexStatus());
  else if (choice === "remove-unused") void removeUnused();
  else if (choice === "manage-tags") manageTags();
  else if (choice === "identify") void identifyFiles(filesToIdentify(state.rows), () => view.request());
}

function bindToolbar(elements: Elements): void {
  elements.search.addEventListener("input", () => {
    state.filter = { ...state.filter, query: elements.search.value };
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => load(), SEARCH_DELAY_MS);
  });
  elements.search.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      elements.list.focus();
    }
  });
  elements.sourceBtn.addEventListener("click", () => void openSourceMenu());
  elements.kindBtn.addEventListener("click", () => void openKindMenu());
  elements.favBtn.addEventListener("click", () => setFilter({ favouritesOnly: !state.filter.favouritesOnly }));
  elements.sortBtn.addEventListener("click", () => void openSortMenu());
  elements.toolsBtn.addEventListener("click", () => void openToolsMenu());
  elements.tagsBtn.addEventListener("click", () => openTagsPopover(elements.tagsBtn, {
    tags: () => {
      const active = new Set(state.filter.tags.map((tag) => tag.toLowerCase()));
      const known = state.tagCounts.map((entry) => ({ ...entry, active: active.has(entry.tag.toLowerCase()) }));
      const listed = new Set(known.map((entry) => entry.tag.toLowerCase()));
      // A tag that is on stays in the list even when nothing in view carries it any more.
      const stray = state.filter.tags.filter((tag) => !listed.has(tag.toLowerCase())).map((tag) => ({ tag, count: 0, active: true }));
      return [...stray, ...known];
    },
    toggle: (tag) => setFilter({ tags: toggleTag(state.filter.tags, tag) }),
    manage: manageTags,
  }));
  elements.filtersBtn.addEventListener("click", () => openFiltersPopover(elements.filtersBtn, {
    filter: () => state.filter,
    group: () => state.source.group,
    groupPacks: isPackGroupingEnabled,
    canSave: () => isFilterActive(effectiveFilter()),
    change: setFilter,
    setGroupPacks: (on) => {
      updateAppSetting(LIBRARY_GROUP_PACKS_SETTING, on);
      draw(0);
    },
    save: () => void saveFilters(),
    reset: clearFilters,
  }));
  elements.chips.addEventListener("click", (event) => {
    const chip = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-chip]")?.dataset.chip : undefined;
    if (chip === "all") clearFilters();
    else if (chip) setFilter(withoutChip(state.filter, chip));
  });
  elements.upBtn.addEventListener("click", () => {
    const folder = activeFolder();
    const here = state.folderPath || folder?.path || "";
    const raw = folderView().listing?.parent || here.replace(/[\\/]+$/, "").replace(/[\\/][^\\/]*$/, "");
    const parent = /^[a-z]:$/i.test(raw) ? `${raw}\\` : raw || (here.startsWith("/") ? "/" : "");
    if (folder && parent && isPathWithinRoot(parent, folder.path)) openFolder(parent, folder.id);
  });
  elements.crumbs.addEventListener("click", (event) => {
    const path = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-crumb-path]")?.dataset.crumbPath : "";
    if (path) openFolder(path, activeFolder()?.id);
  });
  elements.problems.addEventListener("click", (event) => {
    const problem = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-problem]")?.dataset.problem : undefined;
    if (problem !== "not-found" && problem !== "offline") return;
    const status = state.filter.status === problem ? "all" : problem;
    if ((state.source.group === "folders" && state.source.id === "all") || state.source.group === "all") setFilter({ status, copiesOf: null });
    else { state.filter = { ...state.filter, status, copiesOf: null }; setSource({ group: "folders", id: "all" }); }
  });
  elements.importInput.addEventListener("change", () => {
    const files = Array.from(elements.importInput.files ?? []);
    elements.importInput.value = "";
    if (files.length) void importDroppedLibraryFiles(files);
  });
}

// ── Start ──────────────────────────────────────────────────────────────────────

function findElements(): Elements | null {
  const panel = document.getElementById("tones-tab-models");
  const byId = <T extends HTMLElement>(id: string): T | null => document.getElementById(id) as T | null;
  const found = {
    panel,
    rail: byId("models-rail"),
    sourceBtn: byId<HTMLButtonElement>("models-source"),
    sourceLabel: byId("models-source-label"),
    search: byId<HTMLInputElement>("models-search"),
    kindBtn: byId<HTMLButtonElement>("models-kind"),
    kindLabel: byId("models-kind-label"),
    favBtn: byId<HTMLButtonElement>("models-fav"),
    tagsBtn: byId<HTMLButtonElement>("models-tags"),
    tagsCount: byId("models-tags-count"),
    sortBtn: byId<HTMLButtonElement>("models-sort"),
    sortLabel: byId("models-sort-label"),
    filtersBtn: byId<HTMLButtonElement>("models-filters"),
    filtersCount: byId("models-filters-count"),
    toolsBtn: byId<HTMLButtonElement>("models-tools"),
    count: byId("models-count"),
    chips: byId("models-chips"),
    path: byId("models-path"),
    upBtn: byId<HTMLButtonElement>("models-up"),
    crumbs: byId("models-crumbs"),
    problems: byId("models-problems"),
    list: byId("models-list"),
    bulk: byId("models-bulk"),
    importInput: byId<HTMLInputElement>("models-import-input"),
  };
  return Object.values(found).every(Boolean) ? found as Elements : null;
}

function start(): boolean {
  if (started) return true;
  els = findElements();
  if (!els) return false;
  started = true;
  const elements = els;
  bindToolbar(elements);
  elements.rail.addEventListener("click", onRailClick);
  elements.rail.addEventListener("contextmenu", (event) => {
    const source = parseSourceKey((event.target as Element | null)?.closest<HTMLElement>("[data-source]")?.dataset.source);
    if (source?.group !== "folders" || source.id !== "root") return;
    event.preventDefault();
    void openFolderMenu(source.rootId, null, { x: event.clientX, y: event.clientY });
  });
  bindRowEvents(elements.list, elements.bulk, {
    state,
    virtualList,
    draw,
    redrawRows,
    reload: () => load(false),
    setFilter,
    clearFilters,
    openFolder,
    addFolder,
    togglePack: (packKey, open) => { packToggles.set(packKey, open); if (!open) state.packSections.delete(packKey); draw(); },
    nextPage: () => { if (state.mode === "index" || state.mode === "all") requestNextIndexPage(); },
  });
  bindModelsData(onData);
  document.addEventListener("resource-browser:folder-picked", onFolderPicked);
  const onLibraryChanged = (): void => { if (isShown() && state.source.group === "all") load(false); else view.request(); };
  document.addEventListener("resource-browser:resource-imported", onLibraryChanged);
  registerLibraryRefreshListener(onLibraryChanged);
  return true;
}

/**
 * Called when the tab is shown. `legacySource` is set when a saved view or a link named one of
 * the two tabs this page replaced: it opens on the library, or on the folders.
 */
export function showModelsPage(legacySource: "library" | "folders" | null = null): void {
  const first = !started;
  if (!start()) return;
  requestLocalIndexStatus();
  postMessage({ type: "requestResourceLibrary" });
  if (legacySource) {
    const folder = getFolderRoots().find((root) => root.id === getActiveRootId()) ?? getFolderRoots()[0];
    setSource(legacySource === "library"
      ? { group: "library", id: "all" }
      : folder ? { group: "folders", id: "root", rootId: folder.id } : { group: "folders", id: "all" });
    return;
  }
  if (first) { setSource(parseSourceKey(getAppSetting(AppSetting.resourcesModelsIrsSource)) ?? { group: "library", id: "all" }); return; }
  // The feature flags, the saved folders or the saved filters may have changed while it was away.
  const resolved = resolveSource(state.source, {
    library: libraryOn(),
    savedFilterNames: readSavedLibraryFilters().map((saved) => saved.name),
    rootIds: getFolderRoots().map((root) => root.id),
  });
  if (!sameSource(resolved, state.source)) setSource(resolved);
  else if (indexDirty && (state.source.group === "folders" || state.source.group === "all")) load(false);
  else view.flush();
  closePopupMenu();
}
