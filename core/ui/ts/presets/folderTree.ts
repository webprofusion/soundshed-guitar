/**
 * The folder tree beside a preset list: Recents, Favourites, All Presets and the player's folders,
 * each with a count and a "⋯" for what can be done to it, and New folder at the foot.
 */

import { showConfirm, showPrompt } from "../dialogs.js";
import { htmlAttrs, htmlText } from "../htmlBuild.js";
import { tr } from "../i18n.js";
import { openPopupMenu, type PopupMenuItem } from "../popupMenu.js";
import { uiState } from "../state.js";
import { initializeTouchLongPress } from "../touchLongPress.js";
import type { PresetFolder } from "../types.js";
import { registerPresetDropZone } from "./drag.js";
import { getPresetsForFolderId } from "./folderArchive.js";
import { createPackFromFolder } from "./folderContextMenu.js";
import { createFolder, deleteFolderById, movePresetFolder, movePresetToFolder, renameFolder, setActivePresetFolder } from "./folderControls.js";
import { beginPresetFolderDrag } from "./folderDrag.js";
import { findFolderById, isVirtualPresetFolderId, sortPresetFoldersAlphabetically } from "./folders.js";
import { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } from "./sorting.js";

const FOLDER = ".preset-folder-item[data-folder-id]";

function renderFolder(id: string, name: string, count: number, active: boolean, parentId = "", depth = 0): string {
  const own = !isVirtualPresetFolderId(id);
  return `
    <div${htmlAttrs({ class: `preset-folder-item${active ? " active" : ""}`, "data-folder-id": id, "data-parent-id": own ? parentId : undefined, "data-depth": own ? String(depth) : undefined })}>
      <button${htmlAttrs({ class: "preset-folder-open", type: "button", "aria-pressed": String(active) })}>
        <span class="folder-name">${htmlText(name)}</span>
        <span class="folder-count">${count}</span>
      </button>
      ${own ? `<button${htmlAttrs({ class: "preset-folder-more", type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": tr("library.actionsForTheFolder", { label: name }) })}>⋯</button>` : ""}
    </div>`;
}

/** `count` answers how many presets a folder lists, its subfolders' included. */
export function renderPresetFolderTree(tree: HTMLElement, activeId: string, count: (folderId: string) => number): void {
  const rows = [
    renderFolder(PRESET_FOLDER_RECENTS_ID, tr("common.recents"), count(PRESET_FOLDER_RECENTS_ID), activeId === PRESET_FOLDER_RECENTS_ID),
    renderFolder(PRESET_FOLDER_FAVORITES_ID, tr("common.favourites"), count(PRESET_FOLDER_FAVORITES_ID), activeId === PRESET_FOLDER_FAVORITES_ID),
    renderFolder(PRESET_FOLDER_ALL_ID, tr("common.allPresets"), count(PRESET_FOLDER_ALL_ID), activeId === PRESET_FOLDER_ALL_ID),
  ];
  const addFolders = (folders: PresetFolder[], parentId: string, depth: number): void => {
    sortPresetFoldersAlphabetically(folders).forEach((folder) => {
      rows.push(renderFolder(folder.id, folder.name, count(folder.id), activeId === folder.id, parentId, depth));
      addFolders(folder.children ?? [], folder.id, depth + 1);
    });
  };
  addFolders(uiState.presetFolders ?? [], PRESET_FOLDER_ALL_ID, 0);

  const focused = document.activeElement instanceof HTMLElement && tree.contains(document.activeElement) ? document.activeElement : null;
  const focusedId = focused?.closest<HTMLElement>(FOLDER)?.dataset.folderId;
  const focusedClass = focused?.classList.contains("preset-folder-more") ? ".preset-folder-more" : ".preset-folder-open";
  tree.innerHTML = `${rows.join("")}
    <button type="button" class="preset-folder-new">＋ ${htmlText(tr("presets.newFolder"))}</button>`;
  // Nested folders step in. Set here, as a style attribute in the markup is one more thing to escape.
  tree.querySelectorAll<HTMLElement>("[data-depth]").forEach((row) => row.style.setProperty("--folder-depth", row.dataset.depth ?? "0"));
  if (focusedId) {
    const redrawn = Array.from(tree.querySelectorAll<HTMLElement>(FOLDER)).find((row) => row.dataset.folderId === focusedId);
    redrawn?.querySelector<HTMLElement>(focusedClass)?.focus({ preventScroll: true });
  }
}

async function askForFolderName(title: string, okLabel: string, name = ""): Promise<string | null> {
  return showPrompt(tr("common.name"), name, { title, okLabel, required: true });
}

async function askForNewFolder(parentId?: string): Promise<void> {
  const name = await askForFolderName(tr("presets.newFolder"), tr("presets.create"));
  if (name !== null) createFolder(name, parentId);
}

/** The "⋯" menu, also on a right click or a long press on the folder. */
export async function openPresetFolderMenu(folderId: string, where: { anchor?: HTMLElement | null; point?: { x: number; y: number } }): Promise<void> {
  const folder = findFolderById(uiState.presetFolders ?? [], folderId);
  if (!folder) return;
  const count = getPresetsForFolderId(folderId).length;
  const items: PopupMenuItem[] = [
    { id: "new", label: tr("presets.newFolderInside") },
    { id: "rename", label: tr("common.renameFolder") },
    { id: "pack", label: tr("common.createPack3"), hint: tr("mixer.presets", { count }), disabled: count === 0 },
    { id: "delete", label: tr("common.deleteFolder"), separator: true, danger: true },
  ];
  const chosen = await openPopupMenu({ items, label: tr("library.folder3", { name: folder.name }), alignEnd: true, ...where });
  if (chosen === "new") {
    await askForNewFolder(folderId);
  } else if (chosen === "rename") {
    const name = await askForFolderName(tr("common.renameFolder"), tr("common.rename"), folder.name);
    if (name !== null && name.trim() !== folder.name) renameFolder(folderId, name);
  } else if (chosen === "pack") {
    await createPackFromFolder(folderId);
  } else if (chosen === "delete") {
    if (await showConfirm(tr("presets.deleteAndTheFoldersIn", { name: folder.name }), tr("common.deleteFolder"), { ok: tr("common.delete"), danger: true })) deleteFolderById(folderId);
  }
}

/** Bound once, to the tree itself: its rows are redrawn with the list. */
export function bindPresetFolderTree(tree: HTMLElement | null, onOpen: () => void = () => undefined): void {
  if (!tree) return;
  initializeTouchLongPress();
  const folderAt = (event: Event): HTMLElement | null =>
    event.target instanceof Element ? event.target.closest<HTMLElement>(FOLDER) : null;

  tree.addEventListener("click", (event) => {
    if (!(event.target instanceof Element)) return;
    if (event.target.closest(".preset-folder-new")) {
      void askForNewFolder();
      return;
    }
    const folderId = folderAt(event)?.dataset.folderId;
    if (!folderId) return;
    const more = event.target.closest<HTMLElement>(".preset-folder-more");
    if (more) {
      void openPresetFolderMenu(folderId, { anchor: more });
      return;
    }
    setActivePresetFolder(folderId);
    onOpen();
  });

  tree.addEventListener("contextmenu", (event) => {
    const folderId = folderAt(event)?.dataset.folderId ?? "";
    if (!folderId || isVirtualPresetFolderId(folderId)) return;
    event.preventDefault();
    void openPresetFolderMenu(folderId, { point: { x: event.clientX, y: event.clientY } });
  });

  // Folders move by pointer (folderDrag.ts), and presets land on them by pointer too (drag.ts).
  // A file from the system is left for the page's own importer.
  tree.addEventListener("pointerdown", (event) => {
    const item = folderAt(event);
    if (item && !(event.target as Element).closest(".preset-folder-more")) {
      beginPresetFolderDrag(event, item, tree, movePresetFolder);
    }
  });

  registerPresetDropZone(tree, FOLDER, (presetId, folder) => {
    if (folder.folderId) movePresetToFolder(presetId, folder.folderId);
  });
}
