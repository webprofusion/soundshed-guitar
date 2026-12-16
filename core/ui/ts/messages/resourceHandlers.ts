/**
 * Resource library traffic: imports, removals, folder browsing, usage counts,
 * and the exports that write a resource back out.
 */

import { handleResourceDataMessage } from "../archiveUtils.js";
import { postMessage } from "../bridge.js";
import { appendLog } from "../logging.js";
import { showNotification } from "../notifications.js";
import { renderActivePreset } from "../presets.js";
import { refreshSettingsView } from "../settings.js";
import { cleanupResultText } from "../tonesPanel/models/model.js";
import { handleHostedPluginResourceLoadCompleted, handleHostedPluginResourceLoadFailed, handleNodeResourceBrowseCancelled } from "../signalPath.js";
import { removeResourceFromUiState, upsertImportedResourceInUiState } from "./normalize.js";
import type { IncomingPayload } from "./types.js";
import { tr } from "../i18n.js";

/**
 * What a delete, a bulk delete or a cleanup did, in the engine's own counts. The engine does not
 * send the library after one, so it is asked for: the list and what the app stores both changed.
 */
export function onResourceCleanupResult(payload: IncomingPayload): void {
  showNotification(cleanupResultText(payload as { removed?: unknown; skipped?: unknown; skippedUsed?: unknown }));
  postMessage({ type: "requestResourceLibrary" });
  refreshSettingsView();
}

export function onModelLoaded(payload: IncomingPayload): void {
  appendLog(`model loaded ← ${(payload as { path?: string }).path ?? "unknown"}`);
  renderActivePreset();
  showNotification(tr("library.modelLoaded"), (payload as { path?: string }).path ?? "");
}

export function onIrLoaded(payload: IncomingPayload): void {
  console.log("[JS] IR loaded event received, path:", (payload as { path?: string }).path);
  appendLog(`IR loaded ← ${(payload as { path?: string }).path ?? "unknown"}`);
  renderActivePreset();
  showNotification(tr("library.irLoaded"), (payload as { path?: string }).path ?? "");
}

export function onResourceImported(payload: IncomingPayload): void {
  const info = payload as { id?: string; name?: string; resourceType?: string; filePath?: string; requestId?: string };
  upsertImportedResourceInUiState(info);
  appendLog(`resource imported ← ${info.name ?? "unknown"}`);
  if (!info.requestId) {
    showNotification(tr("library.resourceImported"), info.name ?? info.filePath ?? "");
  }
  document.dispatchEvent(new CustomEvent("resource-browser:resource-imported", {
    detail: {
      id: info.id ?? "",
      name: info.name ?? "",
      resourceType: info.resourceType ?? "",
      filePath: info.filePath ?? "",
      requestId: info.requestId ?? "",
    },
  }));
}

export function onResourceImportFailed(payload: IncomingPayload): void {
  const info = payload as { message?: string; detail?: string; requestId?: string };
  appendLog(`resource import failed ← ${info.message ?? "unknown"}`);
  if (!info.requestId) {
    showNotification(info.message ?? tr("common.importFailed"), info.detail ?? "");
  }
  document.dispatchEvent(new CustomEvent("resource-browser:resource-import-failed", {
    detail: { requestId: info.requestId ?? "", message: info.detail ?? info.message ?? tr("common.importFailed") },
  }));
}

export function onResourceRemoved(payload: IncomingPayload): void {
  const info = payload as { id?: string; resourceType?: string };
  removeResourceFromUiState(info);
  appendLog(`resource removed ← ${info.id ?? "unknown"}`);
  // The entry is already gone from the list held here; what the app stores is the engine's to count.
  postMessage({ type: "requestResourceLibrary" });
  document.dispatchEvent(new CustomEvent("resource-browser:resource-removed", {
    detail: {
      id: info.id ?? "",
      resourceType: info.resourceType ?? "",
    },
  }));
}

export function onResourceDeleteFailed(payload: IncomingPayload): void {
  const info = payload as { message?: string; detail?: string; presetName?: string };
  appendLog(`resource delete failed ← ${info.message ?? "unknown"}`);
  showNotification(info.message ?? tr("library.resourceDeleteFailed"), info.detail ?? info.presetName ?? "");
}

export function onResourceUsageInfo(payload: IncomingPayload): void {
  document.dispatchEvent(new CustomEvent("resource-browser:usage-info", { detail: payload }));
}

export function onResourceFolderPicked(payload: IncomingPayload): void {
  document.dispatchEvent(new CustomEvent("resource-browser:folder-picked", { detail: payload }));
}

export function onResourceFolderListing(payload: IncomingPayload): void {
  document.dispatchEvent(new CustomEvent("resource-browser:folder-listing", { detail: payload }));
}

export function onLocalIndexResults(payload: IncomingPayload): void {
  document.dispatchEvent(new CustomEvent("resource-browser:local-index-results", { detail: payload }));
}

export function onResourceFolderMetadata(payload: IncomingPayload): void {
  document.dispatchEvent(new CustomEvent("resource-browser:folder-metadata", { detail: payload }));
}

export function onResourceFolderListingFailed(payload: IncomingPayload): void {
  const info = payload as { path?: string; message?: string };
  appendLog(`folder listing failed ← ${info.message ?? "unknown"}`);
  document.dispatchEvent(new CustomEvent("resource-browser:folder-listing-failed", { detail: payload }));
}

export function onHostedPluginResourceLoadFailed(payload: IncomingPayload): void {
  handleHostedPluginResourceLoadFailed(payload as {
    nodeId?: string;
    resourceType?: string;
    resourceId?: string;
    filePath?: string;
    resourceIndex?: number;
    message?: string;
    errorCode?: string;
  });
}

export function onHostedPluginResourceLoadCompleted(payload: IncomingPayload): void {
  handleHostedPluginResourceLoadCompleted(payload as {
    nodeId?: string;
    resourceType?: string;
  });
}

export function onNodeResourceBrowseCancelled(payload: IncomingPayload): void {
  handleNodeResourceBrowseCancelled(payload as {
    nodeId?: string;
    resourceType?: string;
  });
}

/**
 * The engine could not delete an installed pack's archive. The pack is already gone from
 * the installed list, so this only says its files were left behind.
 */
export function onToneSharingPackDeleteFailed(payload: IncomingPayload): void {
  const message = (payload as { message?: string }).message ?? "";
  appendLog(`tone sharing pack delete failed ← ${message}`);
  showNotification(tr("library.packFilesNotDeleted"), message);
}

export function onResourceData(payload: IncomingPayload): void {
  handleResourceDataMessage(payload as { requestId: string; data?: string; fileName?: string; message?: string });
}

export function onResourceDataFailed(payload: IncomingPayload): void {
  handleResourceDataMessage(payload as { requestId: string; data?: string; fileName?: string; message?: string });
}

export function onBlendExportSaved(payload: IncomingPayload): void {
  const info = payload as { path?: string };
  showNotification(tr("library.blendExported"), info.path ?? "");
}

export function onBlendExportFailed(payload: IncomingPayload): void {
  const info = payload as { message?: string; canceled?: boolean };
  if (info.canceled) return;
  showNotification(tr("library.blendExportFailed"), info.message ?? "");
}

export function onLibraryExportSaved(payload: IncomingPayload): void {
  const info = payload as { path?: string; warnings?: unknown };
  showNotification(tr("library.libraryExported"), info.path ?? "");
  // What exportLibraryArchive could not carry: a model or IR it could not read.
  for (const warning of Array.isArray(info.warnings) ? info.warnings : []) {
    if (typeof warning === "string" && warning.length > 0) {
      showNotification(tr("common.exportWarning"), warning);
    }
  }
}

export function onLibraryExportFailed(payload: IncomingPayload): void {
  const info = payload as { message?: string; canceled?: boolean };
  if (info.canceled) return;
  showNotification(tr("library.libraryExportFailed"), info.message ?? "");
}
