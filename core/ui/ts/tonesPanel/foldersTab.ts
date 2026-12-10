/**
 * Tones → Local Folders tab: reuses FolderTab (resourceBrowser/folderTab.ts)
 * for full-page local folder browsing, Tone3000 hash lookup, starring/importing,
 * and dragging files straight onto compatible signal chain nodes.
 */

import { postMessage } from "../bridge.js";
import { showNotification } from "../notifications.js";
import type { IncomingPayload } from "../messages/types.js";
import { FolderTab } from "../resourceBrowser/folderTab.js";
import { RESOURCE_FAVORITES_SETTING, DEFAULT_RESOURCE_CONTEXT_KEY } from "../resourceBrowser/settings.js";
import type { LocalIndexStatusPayload, ResourceType } from "../resourceBrowser/types.js";
import { refreshLibraryView } from "../settings/libraryView.js";
import { uiState } from "../state.js";

let folderTab: FolderTab | null = null;
let initialized = false;
let typeFilterSelect: HTMLSelectElement | null = null;
let lastIndexStatus: LocalIndexStatusPayload | null = null;

function renderLocalIndexStatus(): void {
  const statusEl = document.getElementById("tones-folder-index-status");
  const reindexBtn = document.getElementById("tones-folder-reindex") as HTMLButtonElement | null;
  if (!statusEl && !reindexBtn) {
    return;
  }
  const s = lastIndexStatus;
  if (!s) {
    if (statusEl) statusEl.textContent = "";
    if (reindexBtn) reindexBtn.hidden = true;
    return;
  }
  const running = Boolean(s.running);
  const maintenance = Boolean(s.maintenanceAvailable);
  const stats = s.stats ?? {};
  const total = stats.totalEntries ?? 0;
  const dups = stats.duplicateEntries ?? 0;
  const offline = stats.offlineLocations ?? 0;
  const missing = stats.missingLocations ?? 0;

  if (statusEl) {
    if (running) {
      statusEl.textContent = `Indexing… ${s.scanned ?? 0} scanned`;
    } else if (total > 0) {
      const parts = [`${total} indexed`];
      if (dups > 0) parts.push(`${dups} duplicate${dups === 1 ? "" : "s"}`);
      if (offline > 0) parts.push(`${offline} offline`);
      if (missing > 0) parts.push(`${missing} missing`);
      if (!maintenance) parts.push("maintained by Standalone");
      statusEl.textContent = parts.join(" · ");
    } else if (!maintenance) {
      statusEl.textContent = "Index maintained by Standalone";
    } else {
      statusEl.textContent = "";
    }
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
  if (prevRunning && !lastIndexStatus.running && isTonesFoldersShown() && folderTab?.folderListing?.path) {
    postMessage({ type: "listResourceFolder", path: folderTab.folderListing.path });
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
  if (isFavorite) {
    next.add(resourceId);
  } else {
    next.delete(resourceId);
  }
  const list = Array.from(next);
  uiState.appSettings = { ...uiState.appSettings, [RESOURCE_FAVORITES_SETTING]: list };
  postMessage({
    type: "updateAppSettings",
    settings: { [RESOURCE_FAVORITES_SETTING]: list },
  });
}

function getSelectedTypeFilter(): ResourceType | null {
  const val = typeFilterSelect?.value ?? "all";
  if (val === "nam" || val === "ir") {
    return val;
  }
  return null;
}

export function initTonesFoldersTab(): void {
  if (!initialized) {
    const listEl = document.getElementById("tones-folder-list");
    if (!listEl) {
      return;
    }
    initialized = true;
    typeFilterSelect = document.getElementById("tones-folder-type") as HTMLSelectElement | null;

    folderTab = new FolderTab({
      idPrefix: "tones-folder-",
      isActive: isTonesFoldersShown,
      getOptions: () => null,
      getTypeFilter: getSelectedTypeFilter,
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
          resourceBrowserModal.openEditResourceValues({
            ...opts,
            onSaveFolder: (values) => {
              if (!opts.folderPath || !folderTab) {
                return;
              }
              const payload = folderTab.buildFolderImportPayload(opts.folderPath, opts.resourceType, {
                name: values.name || folderTab.folderFileDisplayName(opts.folderPath),
                category: values.category || (folderTab.folderListing?.name || "Folder"),
                tags: values.tags,
              });
              postMessage(payload);
              showNotification("Resource saved", values.name || folderTab.folderFileDisplayName(opts.folderPath));
            },
          });
        });
      },
      resolveDefaultImportCategory: (fallbackCategory) => fallbackCategory,
      updateSelectButtonState: () => {},
      rememberNavigationView: () => {},
    });

    folderTab.initialize();
    typeFilterSelect?.addEventListener("change", () => {
      folderTab?.renderFolderList(true);
    });
    document.getElementById("tones-folder-reindex")?.addEventListener("click", () => {
      postMessage({ type: "reindexLocalFolders" });
    });
  }

  if (folderTab) {
    folderTab.folderContextKey = DEFAULT_RESOURCE_CONTEXT_KEY;
    folderTab.initFolderTab();
  }
  postMessage({ type: "getLocalIndexStatus" });
  renderLocalIndexStatus();
}
