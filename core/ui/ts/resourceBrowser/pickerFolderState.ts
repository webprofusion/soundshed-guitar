/**
 * Folders-mode state and engine communication for the consolidated Effect Resource Picker:
 * directory listings, paged local-index queries, per-role default folders, scroll restoration
 * on Up, folder file import/selection, and Tone3000 folder lookup.
 */

import { postMessage } from "../bridge.js";
import { showNotification } from "../notifications.js";
import {
  applyIndexReply, buildIndexQuery, emptyIndexListing, type IndexListing, type ModelsFilter,
} from "../tonesPanel/models/model.js";
import {
  getActiveRoot, normalizeFolderPath, rememberFolderLocation,
} from "./folderRoots.js";
import { folderFileLibraryMatch, getFolderFileTags } from "./folderRows.js";
import { folderFileTitle } from "./folderSuperpowers.js";
import { folderFileTone3000Metadata } from "./folderTone3000.js";
import { DEFAULT_RESOURCE_CONTEXT_KEY } from "./settings.js";
import type {
  FolderListing, FolderListingFile, LocalIndexResultsPayload, ResourceBrowserOptions,
  ResourceImportedDetail, ResourceNavigationState, ResourceType,
} from "./types.js";
import { tr } from "../i18n.js";

export interface PickerFolderCallbacks {
  getOptions(): ResourceBrowserOptions | null;
  isModalOpen(): boolean;
  isFolderSourceActive(): boolean;
  setLibraryPreviewActive(active: boolean): void;
  setResourceFavorite(resourceId: string, isFavorite: boolean): void;
  resolveDefaultImportCategory(fallbackCategory: string): string;
  updateSelectButtonState(): void;
  closeModal(): void;
  onDataChanged(resetScroll?: boolean, targetScrollTop?: number): void;
  onDirectoryFailed(path: string, message: string): void;
  getScrollTop(): number;
}

export class PickerFolderState {
  folderContextKey = DEFAULT_RESOURCE_CONTEXT_KEY;
  folderCurrentPath = "";
  folderListing: FolderListing | null = null;
  folderError = "";
  folderLoading = false;

  indexListing: IndexListing | null = null;
  private indexQuery: { filter: ModelsFilter; folderPath: string; excludeInLibrary: boolean } | null = null;
  private indexSeq = 0;

  selectedFolderPath = "";
  folderPreviewActive = false;
  folderPreviewPath: string | null = null;
  pendingFolderSelectPath: string | null = null;
  pendingFolderFavoritePaths = new Set<string>();
  folderNavigationStates = new Map<string, ResourceNavigationState>();

  readonly folderScrollPositions = new Map<string, number>();
  readonly lastVisitedChildByParent = new Map<string, string>();
  pendingRestoreScroll = false;

  private bound = false;

  constructor(private readonly host: PickerFolderCallbacks) {}

  initialize(): void {
    if (this.bound) return;
    this.bound = true;

    document.addEventListener("resource-browser:folder-listing", (event) => {
      if (!this.host.isModalOpen() || !this.host.isFolderSourceActive()) return;
      const detail = (event as CustomEvent<FolderListing>).detail;
      if (!detail || typeof detail.path !== "string") return;
      this.folderLoading = false;
      this.folderError = "";
      this.folderListing = {
        path: detail.path,
        parent: detail.parent ?? "",
        name: detail.name ?? detail.path,
        dirs: Array.isArray(detail.dirs) ? detail.dirs : [],
        files: Array.isArray(detail.files) ? detail.files : [],
        truncated: Boolean(detail.truncated),
      };
      this.folderCurrentPath = detail.path;
      rememberFolderLocation(this.folderContextKey, detail.path);
      const restore = this.pendingRestoreScroll;
      this.pendingRestoreScroll = false;
      const savedScroll = restore ? (this.folderScrollPositions.get(normalizeFolderPath(detail.path)) ?? 0) : 0;
      this.host.onDataChanged(true, savedScroll);
    });

    document.addEventListener("resource-browser:folder-listing-failed", (event) => {
      if (!this.host.isModalOpen() || !this.folderLoading) return;
      const detail = (event as CustomEvent<{ path?: string; message?: string }>).detail;
      if (typeof detail?.path === "string" && detail.path && this.folderCurrentPath
        && normalizeFolderPath(detail.path) !== normalizeFolderPath(this.folderCurrentPath)) {
        return;
      }
      this.folderLoading = false;
      this.folderListing = null;
      this.folderError = detail?.message?.trim() || tr("library.thisFolderCouldNotBe");
      this.host.onDirectoryFailed(this.folderCurrentPath, this.folderError);
    });

    document.addEventListener("resource-browser:folder-metadata", (event) => {
      if (!this.host.isModalOpen() || !this.folderListing) return;
      const detail = (event as CustomEvent<{ path?: string; items?: Array<{ path?: string; metadata?: Record<string, string> }> }>).detail;
      if (!detail || !Array.isArray(detail.items) || !detail.items.length) return;
      if (typeof detail.path === "string" && normalizeFolderPath(detail.path) !== normalizeFolderPath(this.folderListing.path)) {
        return;
      }
      const byPath = new Map(this.folderListing.files.map((file) => [normalizeFolderPath(file.path), file]));
      let changed = false;
      for (const item of detail.items) {
        const file = typeof item?.path === "string" ? byPath.get(normalizeFolderPath(item.path)) : undefined;
        if (!file) continue;
        file.metadata = item.metadata && typeof item.metadata === "object" ? item.metadata : {};
        file.metadataPending = false;
        changed = true;
      }
      if (changed) this.host.onDataChanged(false);
    });

    document.addEventListener("resource-browser:local-index-results", (event) => {
      const detail = (event as CustomEvent<LocalIndexResultsPayload>).detail;
      if (!detail || !this.indexListing || (detail.requestId ?? "") !== this.indexListing.requestId) return;
      this.indexListing = applyIndexReply(this.indexListing, detail);
      if (this.host.isModalOpen()) this.host.onDataChanged(false);
    });
  }

  resetForOpen(contextKey: string): void {
    this.folderPreviewActive = false;
    this.folderPreviewPath = null;
    this.selectedFolderPath = "";
    this.pendingFolderSelectPath = null;
    this.pendingFolderFavoritePaths.clear();
    if (contextKey !== this.folderContextKey) {
      this.folderContextKey = contextKey;
      this.folderCurrentPath = "";
      this.folderListing = null;
      this.folderError = "";
      this.folderLoading = false;
      this.indexListing = null;
      this.indexQuery = null;
    }
  }

  clearOnClose(): void {
    this.folderPreviewActive = false;
    this.folderPreviewPath = null;
    this.selectedFolderPath = "";
    this.pendingFolderSelectPath = null;
  }

  saveCurrentScrollPosition(): void {
    if (this.folderListing?.path) {
      this.folderScrollPositions.set(normalizeFolderPath(this.folderListing.path), this.host.getScrollTop());
    }
  }

  requestDirectory(path: string, restoreScroll = false): void {
    if (!path) return;
    this.folderLoading = true;
    this.folderError = "";
    this.folderCurrentPath = path;
    this.pendingRestoreScroll = restoreScroll;
    if (!this.folderListing || normalizeFolderPath(this.folderListing.path) !== normalizeFolderPath(path)) {
      this.folderListing = null;
    }
    this.indexListing = null;
    this.indexQuery = null;
    postMessage({ type: "listResourceFolder", path });
  }

  requestIndex(filter: ModelsFilter, folderPath: string, excludeInLibrary = false): void {
    this.indexSeq += 1;
    const requestId = `picker-idx-${this.indexSeq}`;
    this.indexQuery = { filter: { ...filter, tags: [...filter.tags] }, folderPath, excludeInLibrary };
    this.indexListing = {
      ...emptyIndexListing(requestId),
      files: this.indexListing?.files ?? [],
      total: this.indexListing?.total ?? 0,
      tagCounts: this.indexListing?.tagCounts ?? [],
    };
    this.folderLoading = false;
    postMessage(buildIndexQuery({ filter, folderPath, offset: 0, requestId, excludeInLibrary }));
  }

  requestNextIndexPage(): boolean {
    if (!this.indexListing || !this.indexQuery || this.indexListing.loading || !this.indexListing.hasMore) {
      return false;
    }
    this.indexListing = { ...this.indexListing, loading: true };
    postMessage(buildIndexQuery({
      ...this.indexQuery,
      offset: this.indexListing.files.length,
      requestId: this.indexListing.requestId,
    }));
    return true;
  }

  clearListings(): void {
    this.folderLoading = false;
    this.indexListing = null;
    this.indexQuery = null;
  }

  findFileByPath(path: string): FolderListingFile | undefined {
    const norm = normalizeFolderPath(path);
    const inIndex = this.indexListing?.files.find((f) => normalizeFolderPath(f.path) === norm);
    if (inIndex) return inIndex;
    return this.folderListing?.files.find((f) => normalizeFolderPath(f.path) === norm);
  }

  folderFileDisplayName(path: string): string {
    return folderFileTitle(this.findFileByPath(path), path);
  }

  private slotCategory(resourceType: ResourceType): string {
    const options = this.host.getOptions();
    const gear = options?.tone3000CategoryFilter;
    return resourceType === "ir" || (gear && gear !== "full-rig") ? this.host.resolveDefaultImportCategory("") : "";
  }

  buildFolderImportPayload(
    path: string,
    resourceType: ResourceType,
    overrides?: { name?: string; category?: string; tags?: string[] },
  ): Record<string, unknown> {
    const file = this.findFileByPath(path);
    const fileName = file?.name ?? path.split(/[\\/]/).pop() ?? path;
    const category = this.slotCategory(resourceType) || file?.category || "";
    const tags = overrides?.tags ?? getFolderFileTags(file ?? { name: fileName, path, resourceType });
    return {
      type: "saveLocalLibraryResource",
      resourceType,
      name: (overrides?.name ?? this.folderFileDisplayName(path)).trim(),
      category: (overrides?.category ?? category).trim(),
      tags,
      description: "",
      filePath: path,
      metadata: {
        ...folderFileTone3000Metadata(path),
        ...(file?.externalMetadata ?? {}),
        sourceFolder: getActiveRoot()?.path ?? this.folderListing?.path ?? "",
        sourceFileName: fileName,
        origin: "folder-browser",
      },
    };
  }

  confirmFolderSelection(path: string): void {
    const options = this.host.getOptions();
    if (!options) return;
    const file = this.findFileByPath(path);
    const match = file ? folderFileLibraryMatch(file) : { inLibrary: false, id: "" };
    this.folderPreviewActive = false;
    this.folderPreviewPath = null;
    this.host.setLibraryPreviewActive(false);
    if (match.inLibrary && match.id) {
      this.finalizeFolderSelection(match.id, this.folderFileDisplayName(path));
      return;
    }
    this.pendingFolderSelectPath = path;
    postMessage(this.buildFolderImportPayload(path, options.resourceType));
    showNotification(tr("library.importing"), tr("library.selecting", { path: this.folderFileDisplayName(path) }));
  }

  finalizeFolderSelection(resourceId: string, displayName: string): void {
    const options = this.host.getOptions();
    if (!options) return;
    this.pendingFolderSelectPath = null;
    this.folderPreviewActive = false;
    this.folderPreviewPath = null;
    this.host.setLibraryPreviewActive(false);
    options.onSelect(resourceId);
    showNotification(tr("library.selected"), displayName);
    this.host.closeModal();
  }

  /** Updates folder file state when a resource import lands; returns true if a pending selection finalized. */
  handleResourceImported(detail: ResourceImportedDetail): boolean {
    const importedNorm = (detail?.filePath ?? "").replace(/\\/g, "/").toLowerCase();
    const importedId = (detail?.id ?? "").trim();
    const markInList = (files?: FolderListingFile[]): void => {
      if (!importedId || !importedNorm || !files) return;
      const file = files.find((entry) => entry.path.replace(/\\/g, "/").toLowerCase() === importedNorm);
      if (file) {
        file.alreadyInLibrary = true;
        file.libraryId = importedId;
      }
    };
    markInList(this.folderListing?.files);
    markInList(this.indexListing?.files);

    if (importedId && importedNorm && this.pendingFolderFavoritePaths.has(importedNorm)) {
      this.host.setResourceFavorite(importedId, true);
      this.pendingFolderFavoritePaths.delete(importedNorm);
    }

    if (this.pendingFolderSelectPath) {
      const pendingNorm = this.pendingFolderSelectPath.replace(/\\/g, "/").toLowerCase();
      if (importedId && importedNorm === pendingNorm) {
        this.finalizeFolderSelection(importedId, this.folderFileDisplayName(this.pendingFolderSelectPath));
        return true;
      }
      const pendingFile = this.findFileByPath(this.pendingFolderSelectPath);
      if (pendingFile) {
        const resolved = folderFileLibraryMatch(pendingFile);
        if (resolved.inLibrary && resolved.id) {
          this.finalizeFolderSelection(resolved.id, this.folderFileDisplayName(this.pendingFolderSelectPath));
          return true;
        }
      }
    }
    return false;
  }
}
