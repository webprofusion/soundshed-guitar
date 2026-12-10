/**
 * Bulk actions, storage indicator formatting, and Blend launching for
 * Tones → Resource Library. Split out of resourcesTab.ts to keep both modules
 * focused and comfortably under the file-size budget.
 */

import { BLEND_EDITOR_OPEN_EVENT, findBlendForToneGroup, type BlendEditorOpenDetail } from "../blendUtils.js";
import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { showBulkCategoryModal, showBulkTagModal } from "../resourceBrowser/bulkTagModal.js";
import { formatBytes, getResourceTags } from "../resourceBrowser/helpers.js";
import { getAllLibraryTagSuggestions } from "../resourceBrowser/libraryTagActions.js";
import { countTags } from "../resourceBrowser/tagBar.js";
import { suggestTagsForResources } from "../resourceBrowser/tagSuggestions.js";
import type { ResourceType } from "../resourceBrowser/types.js";
import { getAppDataCleanupSummary } from "../settings/libraryCleanup.js";
import { dispatchResourceItemQuickLoad, type ResourceItemDragPayload, type ResourceStepSource } from "../signalPath/resourceItemDragEvents.js";
import { buildUsedResourceSet } from "../settings/resourceUsage.js";
import { uiState } from "../state.js";
import type { BlendDefinition, LibraryResource } from "../types.js";
import { escapeHtml } from "../utils.js";

export type TypedResource = LibraryResource & { _resourceType: ResourceType };

export function openBlendForResources(title: string, packKey: string, modelIds: string[]): void {
  if (modelIds.length < 2) return;
  const existing = packKey ? findBlendForToneGroup(uiState.blendLibrary ?? [], packKey, modelIds) : undefined;
  const blend: BlendDefinition = existing ?? {
    id: typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(16).slice(2)}`,
    name: title,
    category: "amp",
    models: modelIds,
    modelMappings: [],
    blendMode: "interpolate",
  };
  document.dispatchEvent(new CustomEvent<BlendEditorOpenDetail>(BLEND_EDITOR_OPEN_EVENT, { detail: { blend } }));
}

export async function runBulkAddTags(targets: TypedResource[]): Promise<void> {
  if (!targets.length) return;
  const tags = await showBulkTagModal({
    title: "Add Tags to Selected",
    description: `Add one or more tags to ${targets.length} selected resource${targets.length === 1 ? "" : "s"}.`,
    confirmLabel: "Add Tags",
    placeholder: "Type or pick tags…",
    suggestions: getAllLibraryTagSuggestions(),
    suggested: suggestTagsForResources(targets),
  });
  if (!tags || !tags.length) return;

  postMessage({
    type: "batchUpdateLibraryResources",
    updates: targets.map((r) => ({
      resourceType: r._resourceType,
      resourceId: r.id,
      addTags: tags,
    })),
  });
  showNotification(
    "Tags added",
    `Added ${tags.map((t) => `"${t}"`).join(", ")} to ${targets.length} resource${targets.length === 1 ? "" : "s"}.`,
  );
}

export async function runBulkRemoveTags(targets: TypedResource[]): Promise<void> {
  if (!targets.length) return;
  const presentTags = countTags(targets.map((r) => getResourceTags(r))).map((e) => e.tag);
  if (!presentTags.length) {
    showNotification("Remove tags", "None of the selected resources have tags.");
    return;
  }
  const tags = await showBulkTagModal({
    title: "Remove Tags from Selected",
    description: `Choose tags to remove from ${targets.length} selected resource${targets.length === 1 ? "" : "s"}.`,
    confirmLabel: "Remove Tags",
    placeholder: "Pick tags to remove…",
    suggestions: presentTags,
    restrictToSuggestions: true,
  });
  if (!tags || !tags.length) return;

  postMessage({
    type: "batchUpdateLibraryResources",
    updates: targets.map((r) => ({
      resourceType: r._resourceType,
      resourceId: r.id,
      removeTags: tags,
    })),
  });
  showNotification(
    "Tags removed",
    `Removed ${tags.map((t) => `"${t}"`).join(", ")} from ${targets.length} resource${targets.length === 1 ? "" : "s"}.`,
  );
}

export async function runBulkSetCategory(targets: TypedResource[], existingCategories: string[]): Promise<void> {
  if (!targets.length) return;
  const hasIr = targets.some((r) => r._resourceType === "ir");
  const hasNam = targets.some((r) => r._resourceType === "nam");
  const category = await showBulkCategoryModal({
    title: "Set Category",
    description: `Set category for ${targets.length} selected resource${targets.length === 1 ? "" : "s"}.`,
    categories: existingCategories,
    irOnly: hasIr && !hasNam,
    hasMixedIrAndNam: hasIr && hasNam,
  });
  if (!category) return;

  postMessage({
    type: "batchUpdateLibraryResources",
    updates: targets.map((r) => ({
      resourceType: r._resourceType,
      resourceId: r.id,
      category,
    })),
  });
  showNotification("Category updated", `Moved ${targets.length} resource${targets.length === 1 ? "" : "s"} to "${category}".`);
}

export async function runBulkDelete(
  targets: TypedResource[],
  onDeletedKeys: (keys: string[]) => void,
): Promise<void> {
  if (!targets.length) return;
  const used = buildUsedResourceSet();
  const deletable = targets.filter((r) => !used.has(`${r._resourceType}:${r.id}`));
  const skippedUsed = targets.length - deletable.length;
  if (!deletable.length) {
    showNotification("Delete selected", "All selected resources are currently in use by presets or blends.");
    return;
  }
  let freedBytes = 0;
  for (const r of deletable) {
    if (r.inAppData) freedBytes += r.fileSizeBytes ?? 0;
  }
  const sizeNote = freedBytes > 0 ? ` (${formatBytes(freedBytes)} in App Data)` : "";
  const note = skippedUsed > 0 ? ` ${skippedUsed} in-use item${skippedUsed === 1 ? "" : "s"} will be kept.` : "";
  const ok = await showConfirm(
    `Delete ${deletable.length} selected resource${deletable.length === 1 ? "" : "s"}${sizeNote}?${note} External local files on disk are never deleted.`,
    "Delete Selected Resources",
  );
  if (!ok) return;

  postMessage({
    type: "cleanupResourceLibrary",
    scope: "all",
    removeFiles: true,
    resources: deletable.map((r) => ({ type: r._resourceType, id: r.id })),
  });
  onDeletedKeys(deletable.map((r) => `${r._resourceType}:${r.id}`));
}

export function renderStorageIndicator(
  storageEl: HTMLElement | null,
  cleanupBtn: HTMLButtonElement | null,
  scope: string,
): void {
  const summary = getAppDataCleanupSummary(scope);
  if (storageEl) {
    if (summary.totalBytes > 0 || summary.unusedCount > 0) {
      const usedLabel = `App Data: ${formatBytes(summary.totalBytes)}`;
      const unusedLabel = summary.unusedCount > 0
        ? ` · ${summary.unusedCount} unused (${formatBytes(summary.unusedBytes)})`
        : " · all in use";
      storageEl.innerHTML = `<span class="tones-storage-pill" title="Space used by NAM models and IRs stored under Soundshed's app data folder">${escapeHtml(usedLabel + unusedLabel)}</span>`;
    } else {
      storageEl.innerHTML = "";
    }
  }
  if (cleanupBtn) {
    cleanupBtn.textContent = summary.unusedCount > 0
      ? `Remove unused (${summary.unusedCount}${summary.unusedBytes > 0 ? ` · ${formatBytes(summary.unusedBytes)}` : ""})`
      : "Remove unused";
  }
}

const LIBRARY_ROW = ".resource-browser-item-row[data-resource-id]";

function libraryRowPayload(row: HTMLElement | undefined): ResourceItemDragPayload | null {
  const id = row?.dataset.resourceId ?? "";
  const type = row?.dataset.resourceType;
  if (!id || (type !== "nam" && type !== "ir")) return null;
  return { kind: "library", resourceType: type, resourceId: id, name: row?.dataset.resourceName ?? id };
}

/** Plays a library row, and lets the audition bar step through the rows drawn around it. */
export function quickLoadLibraryRow(listEl: HTMLElement, rowOrButton: HTMLElement): void {
  const payload = libraryRowPayload(rowOrButton);
  if (!payload) return;
  const rows = (current: ResourceItemDragPayload): HTMLElement[] =>
    Array.from(listEl.querySelectorAll<HTMLElement>(LIBRARY_ROW)).filter((r) => r.dataset.resourceType === current.resourceType);
  const indexIn = (list: HTMLElement[], current: ResourceItemDragPayload): number =>
    current.kind === "library" ? list.findIndex((r) => r.dataset.resourceId === current.resourceId) : -1;
  const steps: ResourceStepSource = {
    step(current, direction) {
      const list = rows(current);
      const next = list[indexIn(list, current) + direction];
      next?.scrollIntoView({ block: "nearest" });
      return libraryRowPayload(next);
    },
    position(current) {
      const list = rows(current);
      const index = indexIn(list, current);
      return index < 0 ? null : { index, total: list.length };
    },
  };
  dispatchResourceItemQuickLoad(payload, steps);
}
