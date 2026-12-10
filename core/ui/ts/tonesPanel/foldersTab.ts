/**
 * Tones → Local Folders tab: full-page content-aware local folder browser powered by
 * FolderTab + SQLite LocalResourceIndex. Adds bulk tagging/import/blend, clickable index
 * health views (Duplicates, Missing, Offline + Remove Missing), direct local tagging
 * without forced library import, pending-favourite resolution, and quick jumps to
 * Resource Library / Tone 3000.
 */

import { updateAppSetting } from "../appSettingsStore.js";
import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import type { IncomingPayload } from "../messages/types.js";
import { showNotification } from "../notifications.js";
import { FolderTab } from "../resourceBrowser/folderTab.js";
import {
  collectSelectedFolderNamLibraryIds,
  runFolderBulkAddTags,
  runFolderBulkImport,
  runFolderBulkRemoveTags,
  type FolderStatusFilter,
} from "../resourceBrowser/folderSuperpowers.js";
import { DEFAULT_RESOURCE_CONTEXT_KEY, RESOURCE_FAVORITES_SETTING } from "../resourceBrowser/settings.js";
import type { FolderListingFile, LocalIndexStatusPayload, ResourceType } from "../resourceBrowser/types.js";
import { refreshLibraryView } from "../settings/libraryView.js";
import { uiState } from "../state.js";
import { requestTonesTab } from "../tonesPanelLink.js";
import { openBlendForResources } from "./resourcesTabActions.js";

let folderTab: FolderTab | null = null;
let initialized = false;
let typeFilterSelect: HTMLSelectElement | null = null;
let selectAllCheck: HTMLInputElement | null = null;
let bulkBar: HTMLElement | null = null;
let bulkCountEl: HTMLElement | null = null;
let bulkBlendBtn: HTMLButtonElement | null = null;
let indexChipsEl: HTMLElement | null = null;
let removeMissingBtn: HTMLButtonElement | null = null;
let lastIndexStatus: LocalIndexStatusPayload | null = null;
let currentListedFiles: FolderListingFile[] = [];
let lastCheckedPath: string | null = null;
const selectedPaths = new Set<string>();

function renderLocalIndexStatus(): void {
  const statusEl = document.getElementById("tones-folder-index-status");
  const reindexBtn = document.getElementById("tones-folder-reindex") as HTMLButtonElement | null;
  if (!statusEl && !reindexBtn && !indexChipsEl && !removeMissingBtn) {
    return;
  }
  const s = lastIndexStatus;
  if (!s) {
    if (statusEl) statusEl.textContent = "";
    if (indexChipsEl) indexChipsEl.innerHTML = "";
    if (reindexBtn) reindexBtn.hidden = true;
    if (removeMissingBtn) removeMissingBtn.hidden = true;
    return;
  }
  const running = Boolean(s.running);
  const maintenance = Boolean(s.maintenanceAvailable);
  const stats = s.stats ?? {};
  const total = stats.totalEntries ?? 0;
  const dups = stats.duplicateEntries ?? 0;
  const offline = stats.offlineLocations ?? 0;
  const missing = stats.missingLocations ?? 0;
  const activeStatus = folderTab?.getActiveStatusFilter() ?? "all";

  if (indexChipsEl) {
    const chips: string[] = [];
    if (total > 0) {
      chips.push(`<span class="tones-index-chip" title="Total unique files indexed across saved Local Folders">${total} indexed</span>`);
    }
    if (dups > 0) {
      chips.push(`<button type="button" class="tones-index-chip tones-index-chip--btn${activeStatus === "duplicates" ? " is-active" : ""}" data-health-filter="duplicates" title="Show files with identical copies in multiple folders">${dups} duplicate${dups === 1 ? "" : "s"}</button>`);
    }
    if (missing > 0) {
      chips.push(`<button type="button" class="tones-index-chip tones-index-chip--btn tones-index-chip--warn${activeStatus === "missing" ? " is-active" : ""}" data-health-filter="missing" title="Show indexed files missing from disk">${missing} missing</button>`);
    }
    if (offline > 0) {
      chips.push(`<button type="button" class="tones-index-chip tones-index-chip--btn tones-index-chip--warn${activeStatus === "offline" ? " is-active" : ""}" data-health-filter="offline" title="Show indexed files on offline drives">${offline} offline</button>`);
    }
    indexChipsEl.innerHTML = chips.join("");
  }

  if (statusEl) {
    if (running) {
      statusEl.textContent = `Indexing… ${s.scanned ?? 0} scanned`;
    } else if (!maintenance) {
      statusEl.textContent = total > 0 ? "maintained by Standalone" : "Index maintained by Standalone";
    } else {
      statusEl.textContent = "";
    }
  }
  if (removeMissingBtn) {
    removeMissingBtn.hidden = !(maintenance && !running && missing > 0);
    removeMissingBtn.textContent = missing > 0 ? `Remove Missing (${missing})` : "Remove Missing";
  }
  if (reindexBtn) {
    reindexBtn.hidden = !maintenance;
    reindexBtn.disabled = running;
    reindexBtn.textContent = running ? "Indexing…" : "Reindex";
  }
}

export function onLocalIndexStatus(payload: IncomingPayload): void {
  const prevRunning = Boolean(lastIndexStatus?.running);
  lastIndexStatus = payload as LocalIndexStatusPayload;
  renderLocalIndexStatus();
  if (typeof payload.removedMissing === "number" && payload.removedMissing > 0) {
    showNotification("Missing entries removed", `Pruned ${payload.removedMissing} missing location${payload.removedMissing === 1 ? "" : "s"} from Local Index.`);
    if (isTonesFoldersShown()) {
      folderTab?.refreshCurrentView();
    }
    return;
  }
  if (prevRunning && !lastIndexStatus.running && isTonesFoldersShown()) {
    if (folderTab?.folderListing?.path) {
      postMessage({ type: "listResourceFolder", path: folderTab.folderListing.path });
    } else {
      folderTab?.refreshCurrentView();
    }
  }
}

function isTonesFoldersShown(): boolean {
  return Boolean(
    document.getElementById("panel-sharing")?.classList.contains("active")
    && document.getElementById("tones-tab-folders")?.classList.contains("active"),
  );
}

function getFavoriteIds(): Set<string> {
  const raw = uiState.appSettings?.[RESOURCE_FAVORITES_SETTING];
  if (Array.isArray(raw)) {
    return new Set(raw.filter((v): v is string => typeof v === "string"));
  }
  return new Set();
}

function setFavorite(resourceId: string, isFavorite: boolean): void {
  const next = getFavoriteIds();
  if (isFavorite) next.add(resourceId);
  else next.delete(resourceId);
  updateAppSetting(RESOURCE_FAVORITES_SETTING, Array.from(next));
}

function getSelectedTypeFilter(): ResourceType | null {
  const val = typeFilterSelect?.value ?? "all";
  return val === "nam" || val === "ir" ? val : null;
}

function getSelectedFiles(): FolderListingFile[] {
  return currentListedFiles.filter((f) => selectedPaths.has(f.path));
}

function updateBulkBar(): void {
  const visiblePaths = new Set(currentListedFiles.map((f) => f.path));
  for (const p of Array.from(selectedPaths)) {
    if (!visiblePaths.has(p)) selectedPaths.delete(p);
  }
  const count = selectedPaths.size;
  if (bulkBar) bulkBar.hidden = count === 0;
  if (bulkCountEl) bulkCountEl.textContent = `${count} selected`;
  if (selectAllCheck) {
    selectAllCheck.checked = currentListedFiles.length > 0 && count === currentListedFiles.length;
    selectAllCheck.indeterminate = count > 0 && count < currentListedFiles.length;
  }
  if (bulkBlendBtn) {
    const selectedNams = getSelectedFiles().filter((f) => f.resourceType === "nam");
    bulkBlendBtn.hidden = !(isFeatureEnabled(Features.BlendTools) && selectedNams.length >= 2);
  }
}

function handleToggleSelection(path: string, checked: boolean, shiftKey: boolean): void {
  if (shiftKey && lastCheckedPath) {
    const paths = currentListedFiles.map((f) => f.path);
    const a = paths.indexOf(lastCheckedPath);
    const b = paths.indexOf(path);
    if (a >= 0 && b >= 0) {
      const [start, end] = a < b ? [a, b] : [b, a];
      for (let i = start; i <= end; i += 1) {
        if (checked) selectedPaths.add(paths[i]);
        else selectedPaths.delete(paths[i]);
      }
      lastCheckedPath = path;
      updateBulkBar();
      folderTab?.renderFolderList();
      return;
    }
  }
  if (checked) selectedPaths.add(path);
  else selectedPaths.delete(path);
  lastCheckedPath = path;
  updateBulkBar();
}

function handleResourceImported(event: Event): void {
  if (!folderTab) return;
  const detail = (event as CustomEvent<{ id?: string; filePath?: string }>).detail;
  const importedNorm = (detail?.filePath ?? "").replace(/\\/g, "/").toLowerCase();
  const importedId = (detail?.id ?? "").trim();
  if (!importedId || !importedNorm) return;

  if (folderTab.pendingFolderFavoritePaths.has(importedNorm)) {
    folderTab.pendingFolderFavoritePaths.delete(importedNorm);
    setFavorite(importedId, true);
  }
  const file = folderTab.folderListing?.files.find(
    (entry) => entry.path.replace(/\\/g, "/").toLowerCase() === importedNorm,
  );
  if (file) {
    file.alreadyInLibrary = true;
    file.libraryId = importedId;
  }
  if (isTonesFoldersShown()) {
    folderTab.renderFolderList();
  }
}

export function initTonesFoldersTab(): void {
  if (!initialized) {
    const listEl = document.getElementById("tones-folder-list");
    if (!listEl) return;
    initialized = true;

    typeFilterSelect = document.getElementById("tones-folder-type") as HTMLSelectElement | null;
    selectAllCheck = document.getElementById("tones-folder-select-all") as HTMLInputElement | null;
    bulkBar = document.getElementById("tones-folder-bulk-bar");
    bulkCountEl = document.getElementById("tones-folder-bulk-count");
    bulkBlendBtn = document.getElementById("tones-folder-bulk-blend") as HTMLButtonElement | null;
    indexChipsEl = document.getElementById("tones-folder-index-chips");
    removeMissingBtn = document.getElementById("tones-folder-remove-missing") as HTMLButtonElement | null;

    folderTab = new FolderTab({
      idPrefix: "tones-folder-",
      isActive: isTonesFoldersShown,
      isStandalone: true,
      getOptions: () => null,
      getTypeFilter: getSelectedTypeFilter,
      getSelectedPaths: () => selectedPaths,
      onToggleSelection: handleToggleSelection,
      onListedFilesChanged: (files) => {
        currentListedFiles = files;
        updateBulkBar();
      },
      onStatusFilterChanged: () => renderLocalIndexStatus(),
      onJumpToLibrary: (query) => {
        requestTonesTab("resources");
        const searchEl = document.getElementById("tones-library-search") as HTMLInputElement | null;
        if (searchEl) {
          searchEl.value = query;
          searchEl.dispatchEvent(new Event("input", { bubbles: true }));
          searchEl.focus();
        }
      },
      onOpenTone3000: (tone) => {
        void import("../tone3000TonePage.js").then(({ openTone3000TonePage }) => {
          requestTonesTab("tone3000");
          openTone3000TonePage({
            id: Number(tone.toneId) || 0,
            title: tone.title || `Tone #${tone.toneId}`,
            url: tone.url || `https://www.tone3000.com/tones/${encodeURIComponent(tone.toneId)}`,
          });
        });
      },
      setLibraryPreviewActive: () => {},
      closeModal: () => {},
      isResourceFavorite: (resourceId) => getFavoriteIds().has(resourceId),
      setResourceFavorite: (resourceId, isFav) => {
        setFavorite(resourceId, isFav);
        folderTab?.renderFolderList();
      },
      renderLibraryList: () => refreshLibraryView(),
      openEditPopover: (resourceId, resourceType) => {
        void import("../resourceBrowser.js").then(({ resourceBrowserModal }) => {
          resourceBrowserModal.openEditResource(resourceId, resourceType);
        });
      },
      openEditPopoverForValues: (opts) => {
        void import("../resourceBrowser.js").then(({ resourceBrowserModal }) => {
          resourceBrowserModal.openEditResourceValues(opts);
        });
      },
      resolveDefaultImportCategory: (fallbackCategory) => fallbackCategory,
      updateSelectButtonState: () => {},
      rememberNavigationView: () => {},
    });

    folderTab.initialize();

    typeFilterSelect?.addEventListener("change", () => folderTab?.refreshCurrentView());
    selectAllCheck?.addEventListener("change", () => {
      if (selectAllCheck?.checked) {
        currentListedFiles.forEach((f) => selectedPaths.add(f.path));
      } else {
        selectedPaths.clear();
      }
      updateBulkBar();
      folderTab?.renderFolderList();
    });

    document.getElementById("tones-folder-bulk-add-tags")?.addEventListener("click", () => {
      const files = getSelectedFiles();
      void runFolderBulkAddTags(files, [], () => folderTab?.refreshCurrentView());
    });
    document.getElementById("tones-folder-bulk-remove-tags")?.addEventListener("click", () => {
      const files = getSelectedFiles();
      void runFolderBulkRemoveTags(files, () => folderTab?.refreshCurrentView());
    });
    document.getElementById("tones-folder-bulk-import")?.addEventListener("click", () => {
      if (!folderTab) return;
      const tab = folderTab;
      runFolderBulkImport(
        getSelectedFiles(),
        (file) => tab.buildFolderImportPayload(file.path, file.resourceType),
        () => {
          selectedPaths.clear();
          updateBulkBar();
          tab.renderFolderList();
        },
      );
    });
    bulkBlendBtn?.addEventListener("click", () => {
      const files = getSelectedFiles();
      const { ids, unimportedCount } = collectSelectedFolderNamLibraryIds(files);
      if (ids.length < 2) {
        showNotification(
          "Import NAMs first",
          unimportedCount > 0
            ? "Blends require models in your Resource Library. Click 'Import to Library' first, then Create Blend."
            : "Select at least 2 NAM models to create a blend.",
        );
        return;
      }
      openBlendForResources(`Selected (${ids.length})`, `folder-selection-${Date.now()}`, ids);
    });
    document.getElementById("tones-folder-bulk-clear")?.addEventListener("click", () => {
      selectedPaths.clear();
      updateBulkBar();
      folderTab?.renderFolderList();
    });

    indexChipsEl?.addEventListener("click", (event) => {
      const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-health-filter]");
      const status = btn?.dataset.healthFilter as FolderStatusFilter | undefined;
      if (status && folderTab) {
        folderTab.setHealthFilter(status);
      }
    });

    removeMissingBtn?.addEventListener("click", () => {
      const missing = lastIndexStatus?.stats?.missingLocations ?? 0;
      void showConfirm(
        `Remove ${missing} missing file ${missing === 1 ? "entry" : "entries"} from your Local Index?\n\nNo files on disk will be touched.`,
        "Remove Missing Entries",
      ).then((ok) => {
        if (ok) postMessage({ type: "removeMissingLocalIndexEntries" });
      });
    });

    document.getElementById("tones-folder-reindex")?.addEventListener("click", () => {
      postMessage({ type: "reindexLocalFolders" });
    });

    document.addEventListener("resource-browser:resource-imported", handleResourceImported);
  }

  if (folderTab) {
    folderTab.folderContextKey = DEFAULT_RESOURCE_CONTEXT_KEY;
    folderTab.initFolderTab();
  }
  postMessage({ type: "getLocalIndexStatus" });
  renderLocalIndexStatus();
}
