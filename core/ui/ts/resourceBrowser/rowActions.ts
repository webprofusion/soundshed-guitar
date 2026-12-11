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

export const pluralCount = (count: number, one: string, many = `${one}s`): string => `${count.toLocaleString("en-GB")} ${count === 1 ? one : many}`;

/** "3 models", "2 IRs", "5 models and IRs". */
export function describeRows(rows: ResourceRow[]): string {
  const models = rows.filter((row) => row.resourceType === "nam").length;
  const irs = rows.length - models;
  if (!irs) return pluralCount(models, "model");
  if (!models) return pluralCount(irs, "IR");
  return `${rows.length.toLocaleString("en-GB")} models and IRs`;
}

export function revealPath(path: string): void {
  if (path) postMessage({ type: "revealFileInFolder", path });
}

export async function copyPath(path: string): Promise<void> {
  if (!path) return;
  try {
    await copyTextToClipboard(path);
    showNotification("Path copied", path);
  } catch {
    showNotification("Could not copy the path", path);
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
    if (entries.length) showNotification("Nothing deleted", kept === 1 ? `${entries[0].name} is in use.` : `All ${kept} are in use.`);
    return false;
  }
  let stored = 0;
  for (const row of deletable) {
    if (row.resource?.inAppData) stored += row.sizeBytes;
  }
  const what = deletable.length === 1 ? `"${deletable[0].name}"` : describeRows(deletable);
  const lines = [`Delete ${what} from your library?`];
  if (kept > 0) lines.push(`${pluralCount(kept, "entry", "entries")} in use will be kept.`);
  lines.push(stored > 0
    ? `Files stored by the app (${formatBytes(stored)}) are removed. Files in your own folders stay on disk.`
    : "Files in your own folders stay on disk.");
  if (!(await showConfirm(lines.join("\n\n"), deletable.length === 1 ? "Delete" : `Delete ${deletable.length}`, { ok: "Delete" }))) return false;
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
    `Remove ${row.name} from the index? Its tags and its Tone3000 match are forgotten. The file is not touched.`,
    "Remove from index",
    { ok: "Remove" },
  );
  if (!confirmed) return false;
  postMessage({ type: "removeLocalIndexEntry", entryId: row.indexEntryId });
  return true;
}

/** Asks before a folder is taken off the list: nothing on disk and nothing in the library goes. */
export function confirmRemoveFolder(label: string): Promise<boolean> {
  return showConfirm(
    `Remove "${label}" from the list?\n\nIts files stay on disk, and anything from it that is in your library stays there.`,
    "Remove from list",
    { ok: "Remove" },
  );
}
