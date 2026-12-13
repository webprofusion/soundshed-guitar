/**
 * The ⋯ tools menu of the Models & IRs toolbar: what is done to the library or the index as a
 * whole rather than to a row. Each destructive entry says how much it will remove and confirms.
 */

import { postMessage } from "../../bridge.js";
import { showConfirm } from "../../dialogs.js";
import { Features, isFeatureEnabled } from "../../featureFlags.js";
import { showNotification } from "../../notifications.js";
import type { PopupMenuItem } from "../../popupMenu.js";
import { FOLDER_LOOKUP_BATCH, isFolderLookupRunning, lookUpFolderFiles, needsFolderLookup } from "../../resourceBrowser/folderTone3000.js";
import { formatBytes } from "../../resourceBrowser/helpers.js";
import type { ResourceRow } from "../../resourceBrowser/resourceRow.js";
import type { FolderListingFile, LocalIndexStatusPayload } from "../../resourceBrowser/types.js";
import { getAppDataCleanupSummary } from "../../settings/libraryCleanup.js";
import type { ModelsSourceGroup } from "./model.js";

export type ToolId = "import" | "rescan" | "identify" | "remove-not-found" | "remove-unused" | "manage-tags";

const count = (value: number): string => value.toLocaleString("en-GB");

/** The files among `rows` that Tone3000 has not been asked about yet. */
export function filesToIdentify(rows: ResourceRow[]): FolderListingFile[] {
  if (!isFeatureEnabled(Features.Tone3000)) return [];
  const files: FolderListingFile[] = [];
  for (const row of rows) {
    if (row.origin === "file" && row.file && row.status === "ok" && needsFolderLookup(row.file)) files.push(row.file);
  }
  return files;
}

export function toolsMenuItems(options: {
  group: ModelsSourceGroup;
  status: LocalIndexStatusPayload;
  /** The rows listed now: what "Identify on Tone3000" works through. */
  rows: ResourceRow[];
}): PopupMenuItem[] {
  const items: PopupMenuItem[] = [];
  if (options.group === "library" || options.group === "all") {
    items.push({ id: "import", label: "Import files…" });
  }

  const status = options.status;
  if (status.maintenanceAvailable === false) {
    items.push({ id: "", label: "Folders are scanned by the standalone app", note: true, separator: items.length > 0 });
  } else {
    const running = Boolean(status.running);
    items.push({ id: "rescan", label: running ? "Scanning…" : "Rescan folders", disabled: running, separator: items.length > 0 });
    const notFound = status.stats?.missingLocations ?? 0;
    if (notFound > 0) {
      items.push({ id: "remove-not-found", label: `Remove not-found entries (${count(notFound)})…`, disabled: running });
    }
  }

  const identify = filesToIdentify(options.rows).length;
  if (identify > 0) {
    items.push({
      id: "identify",
      label: identify > FOLDER_LOOKUP_BATCH
        ? `Identify on Tone3000 (next ${FOLDER_LOOKUP_BATCH} of ${count(identify)})`
        : `Identify on Tone3000 (${identify})`,
      disabled: isFolderLookupRunning(),
      title: "Looks each listed file up on Tone3000 by its content, whatever it is called",
    });
  }

  const summary = getAppDataCleanupSummary("all");
  if (isFeatureEnabled(Features.ResourceCleanup) && isFeatureEnabled(Features.ResourceLibrary) && summary.unusedCount > 0) {
    const size = summary.unusedBytes > 0 ? `, ${formatBytes(summary.unusedBytes)}` : "";
    items.push({ id: "remove-unused", label: `Remove unused (${count(summary.unusedCount)}${size})…`, separator: true });
  }
  items.push({ id: "manage-tags", label: "Manage tags…", separator: true });
  if (summary.totalBytes > 0) {
    items.push({
      id: "",
      label: `Stored by the app: ${formatBytes(summary.totalBytes)}`,
      note: true,
      separator: true,
      title: "Space taken by the models and IRs the app keeps its own copy of",
    });
  }
  return items;
}

export function rescanFolders(): void {
  postMessage({ type: "reindexLocalFolders" });
}

export async function removeNotFoundEntries(status: LocalIndexStatusPayload): Promise<void> {
  const notFound = status.stats?.missingLocations ?? 0;
  if (notFound <= 0) return;
  const confirmed = await showConfirm(
    `Remove ${count(notFound)} not-found ${notFound === 1 ? "entry" : "entries"} from the index? Their tags and Tone3000 matches are forgotten. No file is touched.`,
    "Remove not-found entries",
    { ok: "Remove" },
  );
  if (confirmed) postMessage({ type: "removeMissingLocalIndexEntries" });
}

/** Removes what the app stores and nothing uses. The engine answers with what it removed. */
export async function removeUnused(): Promise<void> {
  const summary = getAppDataCleanupSummary("all");
  if (!summary.deletable.length) {
    showNotification("Nothing to remove.");
    return;
  }
  const size = summary.unusedBytes > 0 ? ` (${formatBytes(summary.unusedBytes)})` : "";
  const confirmed = await showConfirm(
    `Remove ${count(summary.deletable.length)} unused ${summary.deletable.length === 1 ? "model or IR" : "models and IRs"} stored by the app${size}?`
      + "\n\nAnything a preset or a blend uses, the built-in ones and files in your own folders are never removed.",
    "Remove unused",
    { ok: "Remove" },
  );
  if (!confirmed) return;
  postMessage({
    type: "cleanupResourceLibrary",
    scope: "all",
    removeFiles: true,
    resources: summary.deletable.map((item) => ({ type: item.type, id: item.id })),
  });
}

/** Looks the next few of `files` up on Tone3000; `lookUpFolderFiles` reports the outcome. */
export async function identifyFiles(files: FolderListingFile[], onProgress: () => void): Promise<void> {
  if (!files.length || isFolderLookupRunning()) return;
  await lookUpFolderFiles(files, () => onProgress());
  onProgress();
}
