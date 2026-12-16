/**
 * The slot dialog's Folder tab: its saved-folder drop-down and a slot's default folder. Which
 * folders are saved, and the defaults, are folderRoots.ts's; this only draws the controls.
 */

import { showNotification } from "../notifications.js";
import { escapeHtml } from "../utils.js";
import {
  clearFolderDefaultLocation, getActiveRoot, getFolderRoots, normalizeFolderPath, resolveFolderDefaultLocation,
  setFolderDefaultLocation,
} from "./folderRoots.js";
import { folderRoleLabel } from "./settings.js";
import { tr, trHtml } from "../i18n.js";

export function renderFolderRootOptions(select: HTMLSelectElement | null, removeBtn: HTMLButtonElement | null, contextKey: string): void {
  if (!select) return;
  const roots = getFolderRoots();
  const defaultLocation = resolveFolderDefaultLocation(contextKey);
  if (!roots.length) {
    select.innerHTML = `<option value="">${trHtml("library.noFolderSelected")}</option>`;
    select.value = "";
  } else {
    select.innerHTML = roots
      .map((root) => {
        const suffix = defaultLocation && defaultLocation.root.id === root.id ? " (Default)" : "";
        return `<option value="${escapeHtml(root.id)}">${escapeHtml((root.label || root.path) + suffix)}</option>`;
      })
      .join("");
    select.value = getActiveRoot()?.id ?? roots[0].id;
  }
  if (removeBtn) removeBtn.disabled = roots.length === 0;
}

function isDefaultFolder(contextKey: string, currentPath: string): boolean {
  const location = resolveFolderDefaultLocation(contextKey);
  return Boolean(location && currentPath && normalizeFolderPath(location.path) === normalizeFolderPath(currentPath));
}

/** Makes `currentPath` the default folder of this kind of slot, or clears it if it already is. */
export function toggleDefaultFolder(contextKey: string, currentPath: string): void {
  const activeRoot = getActiveRoot();
  if (!activeRoot || !currentPath) return;
  const roleLabel = folderRoleLabel(contextKey);
  if (isDefaultFolder(contextKey, currentPath)) {
    clearFolderDefaultLocation(contextKey);
    showNotification(tr("library.defaultFolderCleared"), tr("library.clearedDefaultFolderFor", { roleLabel }));
  } else {
    setFolderDefaultLocation(contextKey, activeRoot.id, currentPath);
    showNotification(tr("library.defaultFolderSet"), tr("library.isNowTheDefaultFor", { path: currentPath, roleLabel }));
  }
}

export function updateFolderDefaultControls(
  setBtn: HTMLButtonElement | null,
  goBtn: HTMLButtonElement | null,
  contextKey: string,
  currentPath: string,
): void {
  const roleLabel = folderRoleLabel(contextKey);
  const defaultLocation = resolveFolderDefaultLocation(contextKey);
  const isCurrentDefault = isDefaultFolder(contextKey, currentPath);
  if (setBtn) {
    setBtn.disabled = !getActiveRoot() || !currentPath;
    setBtn.classList.toggle("is-active", isCurrentDefault);
    setBtn.setAttribute("aria-pressed", isCurrentDefault ? "true" : "false");
    const label = isCurrentDefault ? tr("library.defaultFolderForClickTo", { roleLabel }) : tr("library.setAsDefaultFolderFor", { roleLabel });
    setBtn.title = label;
    setBtn.setAttribute("aria-label", label);
  }
  if (goBtn) {
    goBtn.hidden = !(defaultLocation && !isCurrentDefault);
    if (defaultLocation) {
      const label = tr("library.goToDefaultFolderFor", { roleLabel, path: defaultLocation.path });
      goBtn.title = label;
      goBtn.setAttribute("aria-label", label);
    }
  }
}
