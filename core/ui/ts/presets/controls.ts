/**
 * The preset toolbar wiring: prev/next, undo/redo, random, and the folder and
 * setlist buttons in the library popover.
 */

import { isDialogOpen, showConfirm } from "../dialogs.js";
import { topOpenModal } from "../modalEscape.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { showNotification } from "../notifications.js";
import { exportSelectedPresetCollectionArchive } from "../presets/archive.js";
import { presetFavoriteToggle, presetSearchElement } from "../presets/dom.js";
import { toggleFavoritePreset } from "../presets/favorites.js";
import { PRESET_FOLDER_ALL_ID } from "./sorting.js";
import { isVirtualPresetFolderId } from "../presets/folders.js";
import { uiState } from "../state.js";
import { nextPresetBtn, presetExportFolderButton, presetExtraActionsBtn, presetExtraActionsMenu, presetFolderAddButton, presetFolderDeleteButton, presetFolderNameInput, presetFolderRenameButton, presetHistoryBackItem, presetHistoryForwardItem, presetLibraryCloseButton, presetLibraryPopover, presetRedoBtn, presetSelector, presetSourceFilter, presetUndoBtn, prevPresetBtn, randomPresetBtn } from "./dom.js";
import { initializePresetDrag } from "./drag.js";
import { initializePresetFolderMenu } from "./folderContextMenu.js";
import { createFolder, deleteFolderById, getCurrentRealPresetFolder, renameFolder, syncPresetFolderToolbarState } from "./folderControls.js";
import { stepPresetHistory } from "./history.js";
import { filterPresets, normalizePresetSourceFilter, setPresetSourceFilter, updatePresetDropdownSelection } from "./filter.js";
import { applyPresetFromLibrary } from "./load.js";
import { closePresetExtraActionsMenu, closePresetLibraryPopover, syncPresetLibraryFeatureVisibility, togglePresetLibraryPopover } from "./popover.js";
import { initializePresetToolbarFit } from "./toolbarFit.js";
import { initPresetFolderPicker } from "./folderPicker.js";
import { initPresetLibraryTabs } from "./libraryTabs.js";
import { tr } from "../i18n.js";

export function getActivePresetIndex(): number {
  if (!uiState.activePresetId) return -1;
  return uiState.filteredPresets.findIndex((p) => p.id === uiState.activePresetId);
}

export async function selectPreviousPreset(): Promise<void> {
  if (!uiState.filteredPresets.length) return;

  let index = getActivePresetIndex();
  if (index <= 0) {
    index = uiState.filteredPresets.length - 1;
  } else {
    index--;
  }

  const preset = uiState.filteredPresets[index];
  if (preset) {
    await applyPresetFromLibrary(preset.id);
    updatePresetDropdownSelection();
  }
}

export async function selectNextPreset(): Promise<void> {
  if (!uiState.filteredPresets.length) return;

  let index = getActivePresetIndex();
  if (index < 0 || index >= uiState.filteredPresets.length - 1) {
    index = 0;
  } else {
    index++;
  }

  const preset = uiState.filteredPresets[index];
  if (preset) {
    await applyPresetFromLibrary(preset.id);
    updatePresetDropdownSelection();
  }
}

export function initializePresetControls(): void {
  initPresetLibraryTabs(() => isFeatureEnabled(Features.MultiRig));
  initPresetFolderPicker();
  syncPresetLibraryFeatureVisibility();

  if (presetSelector) {
    presetSelector.addEventListener("click", (event) => {
      event.stopPropagation();
      togglePresetLibraryPopover();
    });
  }

  if (presetFavoriteToggle) {
    presetFavoriteToggle.addEventListener("click", (event) => {
      event.stopPropagation();
      const presetId = uiState.activePresetId;
      if (!presetId) {
        showNotification(tr("common.noPreset"), tr("presets.selectAPresetToFavourite"));
        return;
      }
      toggleFavoritePreset(presetId);
    });
  }

  if (presetLibraryPopover) {
    presetLibraryPopover.addEventListener("click", (event) => {
      event.stopPropagation();
    });
  }

  if (presetLibraryCloseButton) {
    presetLibraryCloseButton.addEventListener("click", (event) => {
      event.stopPropagation();
      closePresetLibraryPopover();
    });
  }

  document.addEventListener("click", (event) => {
    const targetNode = event.target as Node | null;
    const targetElement = event.target instanceof Element ? event.target : null;
    if (!targetNode) {
      return;
    }

    const insidePresetSelector = Boolean(presetSelector?.contains(targetNode));
    const insidePresetPopover = Boolean(presetLibraryPopover?.contains(targetNode));
    const insideExtraActions = Boolean(
      presetExtraActionsBtn?.contains(targetNode) || presetExtraActionsMenu?.contains(targetNode),
    );
    const insideDialog = Boolean(targetElement?.closest("#dialog-modal, [data-control-bar-popover]"));

    if (insidePresetSelector || insidePresetPopover || insideExtraActions || insideDialog) {
      return;
    }

    closePresetLibraryPopover();
    closePresetExtraActionsMenu();
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.defaultPrevented && !isDialogOpen() && !topOpenModal()) {
      closePresetLibraryPopover();
      closePresetExtraActionsMenu();
    }
  });

  if (prevPresetBtn) {
    prevPresetBtn.addEventListener("click", async () => {
      await selectPreviousPreset();
    });
  }

  if (nextPresetBtn) {
    nextPresetBtn.addEventListener("click", async () => {
      await selectNextPreset();
    });
  }

  presetUndoBtn?.addEventListener("click", () => {
    void stepPresetHistory(-1, applyPresetFromLibrary);
  });

  presetRedoBtn?.addEventListener("click", () => {
    void stepPresetHistory(1, applyPresetFromLibrary);
  });

  // The menu's copies of the two buttons (shown at compact density, where the buttons are not).
  for (const [item, offset] of [[presetHistoryBackItem, -1], [presetHistoryForwardItem, 1]] as const) {
    item?.addEventListener("click", () => {
      closePresetExtraActionsMenu();
      void stepPresetHistory(offset, applyPresetFromLibrary);
    });
  }

  // At compact density the toolbar's last buttons move into the "..." menu when the name needs the room.
  initializePresetToolbarFit(closePresetExtraActionsMenu);

  if (randomPresetBtn) {
    randomPresetBtn.addEventListener("click", async () => {
      if (!uiState.presets.length) {
        showNotification(tr("presets.noPresets"), tr("presets.presetLibraryIsEmpty"));
        return;
      }
      const list = uiState.filteredPresets.length ? uiState.filteredPresets : uiState.presets;
      let candidates = list;
      if (uiState.activePresetId && list.length > 1) {
        candidates = list.filter((preset) => preset.id !== uiState.activePresetId);
      }
      const randomIndex = Math.floor(Math.random() * candidates.length);
      const preset = candidates[randomIndex];
      if (preset) {
        await applyPresetFromLibrary(preset.id);
      }
    });
  }

  if (presetSearchElement) {
    presetSearchElement.addEventListener("input", (event) => {
      filterPresets((event.target as HTMLInputElement).value ?? "");
    });
  }

  if (presetSourceFilter) {
    presetSourceFilter.addEventListener("click", (event) => {
      const button = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-source-filter]");
      const next = button?.dataset.sourceFilter;
      if (!next) {
        return;
      }
      setPresetSourceFilter(normalizePresetSourceFilter(next));
    });
  }

  // Presets dragged onto folders and setlist pads.
  initializePresetDrag();
  // Right-click on a folder → Create Pack….
  initializePresetFolderMenu();

  if (presetFolderAddButton) {
    presetFolderAddButton.addEventListener("click", () => {
      const name = presetFolderNameInput?.value ?? "";
      if (!name.trim()) {
        showNotification(tr("presets.folderNameRequired"), tr("presets.enterAFolderNameTo"));
        return;
      }
      const activeFolderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
      const parentId = isVirtualPresetFolderId(activeFolderId) ? PRESET_FOLDER_ALL_ID : activeFolderId;
      const created = createFolder(name, parentId);
      if (created && presetFolderNameInput) {
        presetFolderNameInput.value = "";
      }
    });
  }

  if (presetFolderRenameButton) {
    presetFolderRenameButton.addEventListener("click", async () => {
      const activeFolder = getCurrentRealPresetFolder();
      if (!activeFolder) {
        showNotification(tr("presets.selectAFolder"), tr("presets.chooseARealFolderTo"));
        return;
      }

      const trimmed = (presetFolderNameInput?.value ?? "").trim();
      if (!trimmed) {
        showNotification(tr("presets.folderNameRequired"), tr("presets.enterAFolderNameToRename"));
        return;
      }

      const confirmed = await showConfirm(tr("presets.renameFolderTo", { name: activeFolder.name, trimmed }), tr("common.renameFolder"));
      if (!confirmed) {
        return;
      }

      const renamed = renameFolder(activeFolder.id, trimmed);
      if (renamed && presetFolderNameInput) {
        presetFolderNameInput.value = "";
      }
    });
  }

  if (presetFolderDeleteButton) {
    presetFolderDeleteButton.addEventListener("click", async () => {
      const activeFolder = getCurrentRealPresetFolder();
      if (!activeFolder) {
        showNotification(tr("presets.selectAFolder"), tr("presets.chooseARealFolderToDelete"));
        return;
      }

      const confirmed = await showConfirm(tr("presets.deleteFolderAndAllSubfolders", { name: activeFolder.name }), tr("common.deleteFolder"));
      if (!confirmed) {
        return;
      }

      deleteFolderById(activeFolder.id);
    });
  }

  if (presetExportFolderButton) {
    presetExportFolderButton.addEventListener("click", () => exportSelectedPresetCollectionArchive());
  }

  syncPresetFolderToolbarState();
}
