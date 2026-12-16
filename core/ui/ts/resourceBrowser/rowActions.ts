/**
 * What a row's ⋯ menu does that is the same on the Models & IRs page and in the slot dialog:
 * show the file, copy its path, delete it from the library, remove it from the index, take a
 * folder off the list. The confirm texts live here so both say the same thing.
 */

import { postMessage } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { copyTextToClipboard } from "../utils.js";
import { formatBytes } from "./helpers.js";
import type { ResourceRow } from "./resourceRow.js";
import { tr } from "../i18n.js";

export const pluralCount = (count: number, one: string, many = `${one}s`): string => `${count.toLocaleString("en-GB")} ${count === 1 ? one : many}`;

/** "3 models", "2 IRs", "5 models and IRs". */
export function describeRows(rows: ResourceRow[]): string {
  const models = rows.filter((row) => row.resourceType === "nam").length;
  const irs = rows.length - models;
  if (!irs) return pluralCount(models, "model");
  if (!models) return pluralCount(irs, "IR");
  return tr("library.modelsAndIrs", { count: rows.length.toLocaleString("en-GB") });
}

export function revealPath(path: string): void {
  if (path) postMessage({ type: "revealFileInFolder", path });
}

export async function copyPath(path: string): Promise<void> {
  if (!path) return;
  try {
    await copyTextToClipboard(path);
    showNotification(tr("library.pathCopied"), path);
  } catch {
    showNotification(tr("library.couldNotCopyThePath"), path);
  }
}

/**
 * Deletes library entries after a confirm that says how many, and how many are kept because
 * they are in use. The engine answers with what it removed (`resourceCleanupResult`).
 */
export async function deleteRows(rows: ResourceRow[]): Promise<boolean> {
  const entries = rows.filter((row) => row.origin === "library" && !row.builtIn);
  const deletable = entries.filter((row) => !row.inUse);
  const kept = entries.length - deletable.length;
  if (!deletable.length) {
    if (entries.length) showNotification(tr("library.nothingDeleted"), kept === 1 ? tr("library.isInUse", { name: entries[0].name }) : tr("library.allAreInUse", { kept }));
    return false;
  }
  let stored = 0;
  for (const row of deletable) {
    if (row.resource?.inAppData) stored += row.sizeBytes;
  }
  const what = deletable.length === 1 ? `"${deletable[0].name}"` : describeRows(deletable);
  const lines = [tr("library.deleteFromYourLibrary", { what })];
  if (kept > 0) lines.push(tr("library.inUseWillBeKept", { kept: pluralCount(kept, "entry", "entries") }));
  lines.push(stored > 0
    ? tr("library.filesStoredByTheApp", { stored: formatBytes(stored) })
    : tr("library.filesInYourOwnFolders"));
  if (!(await showConfirm(lines.join("\n\n"), deletable.length === 1 ? tr("common.delete") : tr("common.delete2", { name: deletable.length }), { ok: tr("common.delete") }))) return false;
  postMessage({
    type: "cleanupResourceLibrary",
    scope: "all",
    removeFiles: true,
    resources: deletable.map((row) => ({ type: row.resourceType, id: row.libraryId })),
  });
  return true;
}

export async function removeRowFromIndex(row: ResourceRow): Promise<boolean> {
  if (!row.indexEntryId || row.status === "offline") return false;
  const confirmed = await showConfirm(
    tr("library.removeFromTheIndexIts", { name: row.name }),
    tr("library.removeFromIndex2"),
    { ok: tr("common.remove") },
  );
  if (!confirmed) return false;
  postMessage({ type: "removeLocalIndexEntry", entryId: row.indexEntryId });
  return true;
}

/** Asks before a folder is taken off the list: nothing on disk and nothing in the library goes. */
export function confirmRemoveFolder(label: string): Promise<boolean> {
  return showConfirm(
    tr("library.removeFromTheListIts", { label }),
    tr("library.removeFromList2"),
    { ok: tr("common.remove") },
  );
}
