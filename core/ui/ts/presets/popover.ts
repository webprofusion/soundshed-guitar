/**
 * The preset library popover and the overflow menu in the toolbar.
 *
 * Opening the popover to pick a preset for something else (a mixer slot, a
 * scene) installs an override, so the same UI can return a choice instead of
 * loading it.
 */

import { getCompositePresetList } from "../bridge.js";
import { flushShownViews } from "../deferredView.js";
import { FEATURE_FLAGS_CHANGED_EVENT, Features, isFeatureEnabled } from "../featureFlags.js";
import { growListTo } from "../growingList.js";
import { presetSearchElement } from "../presets/dom.js";
import { setFavoriteToggleState } from "../presets/favorites.js";
import { findFolderForPreset } from "../presets/folders.js";
import { clonePreset, uiState } from "../state.js";
import { setActivePresetId } from "../presetLibraryStore.js";
import { presetChooserLabel, presetControlBar, presetExtraActionsBtn, presetExtraActionsMenu, presetFolderTreeElement, presetLibraryMultiRigTab, presetLibraryPopover, presetListElement } from "./dom.js";
import { setActivePresetFolder } from "./folderControls.js";
import { setPresetFolderPickerOpen } from "./folderPicker.js";
import { filterPresets, getFilteredPresets, getPresetSearch, updatePresetDropdownSelection } from "./filter.js";
import { syncPresetLibraryTabsVisibility } from "./libraryTabs.js";
import { requestPresetUIRender } from "./refresh.js";
import { getUiZoom } from "../pointerDrag.js";
import { PRESET_FOLDER_ALL_ID } from "./sorting.js";
import { updatePresetActionButtons } from "./toolbar.js";
import { tr } from "../i18n.js";

export function syncPresetHeaderPopoverLayer(): void {
  const hasOpenPopover = Boolean(
    presetLibraryPopover?.classList.contains("open") || presetExtraActionsMenu?.classList.contains("open"),
  );
  presetControlBar?.classList.toggle("has-open-popover", hasOpenPopover);
}

let presetChooserOverride: ((presetId: string) => void | Promise<void>) | null = null;

let presetChooserCloseOverride: (() => void) | null = null;

/**
 * Switches to whichever folder holds the active preset (if the currently
 * filtered list doesn't already show it) and scrolls both the folder row and
 * the preset row into view, so reopening the chooser lands on the preset
 * that's actually loaded instead of wherever the list was last left scrolled.
 */
function revealActivePresetInChooser(): void {
  const activePresetId = uiState.activePresetId;
  if (!activePresetId) {
    return;
  }

  const alreadyVisible = uiState.filteredPresets.some((preset) => preset.id === activePresetId);
  if (!alreadyVisible) {
    const folderId = findFolderForPreset(uiState.presetFolders ?? [], activePresetId)?.id ?? PRESET_FOLDER_ALL_ID;
    // A filter may hide it there too: then its folder says nothing, and may be empty.
    if (getFilteredPresets(getPresetSearch(), folderId).some((preset) => preset.id === activePresetId)) {
      setActivePresetFolder(folderId);
    } else if (uiState.filteredPresets.length === 0) {
      setActivePresetFolder(PRESET_FOLDER_ALL_ID);
    }
  }

  requestAnimationFrame(() => {
    if (presetListElement) {
      growListTo(presetListElement, uiState.filteredPresets.findIndex((preset) => preset.id === activePresetId));
    }
    presetListElement
      ?.querySelector(`[data-id="${CSS.escape(activePresetId)}"]`)
      ?.scrollIntoView({ block: "nearest" });
    const activeFolderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
    presetFolderTreeElement
      ?.querySelector(`[data-folder-id="${CSS.escape(activeFolderId)}"]`)
      ?.scrollIntoView({ block: "nearest" });
  });
}

export function openPresetLibraryPopover(): void {
  if (!presetLibraryPopover) {
    return;
  }
  closePresetExtraActionsMenu();
  syncPresetLibraryFeatureVisibility();
  // Refresh the Multi-Rig list on every open (not just once at app boot,
  // when app settings — and therefore the MultiRig feature flag — may not
  // have finished loading yet) so the tab reliably shows up for anyone with
  // saved Multi-Rig presets, and stays in sync with other sessions/windows.
  if (isFeatureEnabled(Features.MultiRig)) {
    getCompositePresetList();
  }
  const controlBar = presetLibraryPopover.closest<HTMLElement>(".control-bar");
  controlBar?.classList.remove("is-collapsed");
  const collapseButton = document.getElementById("control-bar-collapse-btn");
  collapseButton?.setAttribute("aria-expanded", "true");
  collapseButton?.setAttribute("aria-label", tr("common.collapseControls"));
  if (collapseButton instanceof HTMLElement) {
    collapseButton.title = tr("common.collapseControls");
  }
  presetLibraryPopover.classList.add("open");
  presetLibraryPopover.setAttribute("aria-hidden", "false");
  presetChooserLabel?.setAttribute("aria-expanded", "true");
  // The rows are not kept up to date while the popover is closed.
  flushShownViews();
  syncPresetHeaderPopoverLayer();
  revealActivePresetInChooser();
}

export function closePresetLibraryPopover(): void {
  if (!presetLibraryPopover) {
    return;
  }
  const onClose = presetChooserCloseOverride;
  setPresetFolderPickerOpen(false);
  presetLibraryPopover.classList.remove("open");
  presetLibraryPopover.setAttribute("aria-hidden", "true");
  presetChooserLabel?.setAttribute("aria-expanded", "false");
  presetChooserOverride = null;
  presetChooserCloseOverride = null;
  onClose?.();
  syncPresetHeaderPopoverLayer();
}

/**
 * Hands back the pending "pick a preset for something else" callback and
 * clears it, so the caller that acts on a row consumes the override rather
 * than leaving it armed for the next click.
 */
export function takePresetChooserOverride(): ((presetId: string) => void | Promise<void>) | null {
  const override = presetChooserOverride;
  presetChooserOverride = null;
  return override;
}

export function openPresetChooserForSelection(
  onSelect: (presetId: string) => void | Promise<void>,
  onClose?: () => void,
): void {
  presetChooserOverride = onSelect;
  presetChooserCloseOverride = onClose ?? null;
  openPresetLibraryPopover();
  presetSearchElement?.focus({ preventScroll: true });
}

export function togglePresetLibraryPopover(): void {
  if (!presetLibraryPopover) {
    return;
  }
  if (presetLibraryPopover.classList.contains("open")) {
    closePresetLibraryPopover();
  } else {
    openPresetLibraryPopover();
  }
}

export function openPresetExtraActionsMenu(): void {
  if (!presetExtraActionsBtn || !presetExtraActionsMenu) {
    return;
  }
  closePresetLibraryPopover();
  const zoom = getUiZoom();
  const room = (window.innerHeight - presetExtraActionsBtn.getBoundingClientRect().bottom) / zoom - 14;
  presetExtraActionsMenu.style.maxHeight = `${Math.max(120, Math.round(room))}px`;
  presetExtraActionsMenu.classList.add("open");
  presetExtraActionsMenu.setAttribute("aria-hidden", "false");
  presetExtraActionsBtn.setAttribute("aria-expanded", "true");
  syncPresetHeaderPopoverLayer();
}

export function closePresetExtraActionsMenu(): void {
  if (!presetExtraActionsBtn || !presetExtraActionsMenu) {
    return;
  }
  // A choice made from the keyboard leaves the focus where the menu hung, not on a hidden item.
  if (presetExtraActionsMenu.contains(document.activeElement)) {
    presetExtraActionsBtn.focus({ preventScroll: true });
  }
  presetExtraActionsMenu.classList.remove("open");
  presetExtraActionsMenu.setAttribute("aria-hidden", "true");
  presetExtraActionsBtn.setAttribute("aria-expanded", "false");
  syncPresetHeaderPopoverLayer();
}

export function togglePresetExtraActionsMenu(): void {
  if (!presetExtraActionsMenu) {
    return;
  }
  if (presetExtraActionsMenu.classList.contains("open")) {
    closePresetExtraActionsMenu();
  } else {
    openPresetExtraActionsMenu();
  }
}

export function syncPresetLibraryFeatureVisibility(): void {
  // The Multi-Rig tab is part of the library whenever the feature is on. Its
  // empty state explains how to build a first mix, so it is worth showing even
  // before anything has been saved — hiding it until then left the feature
  // undiscoverable.
  const showMultiRigTab = isFeatureEnabled(Features.MultiRig);

  presetLibraryPopover?.classList.toggle("preset-library-popover-simple", !showMultiRigTab);

  if (presetLibraryMultiRigTab) {
    presetLibraryMultiRigTab.hidden = !showMultiRigTab;
    presetLibraryMultiRigTab.setAttribute("aria-hidden", String(!showMultiRigTab));
    presetLibraryMultiRigTab.tabIndex = showMultiRigTab ? 0 : -1;
  }

  // Whenever the tab itself isn't shown, this forces the view back to the
  // Presets panel — which stops a since-removed/never-fetched Multi-Rig tab
  // from leaving the preset list stuck hidden behind it.
  syncPresetLibraryTabsVisibility(showMultiRigTab);
}

document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => {
  syncPresetLibraryFeatureVisibility();
  filterPresets(presetSearchElement?.value ?? ""); // the factory packs' switch decides what is listed
});

document.addEventListener("mixerPresetTabSelected", (event) => {
  const customEvent = event as CustomEvent<{ presetId?: string }>;
  const presetId = customEvent.detail?.presetId ?? "";
  if (!presetId) {
    return;
  }

  const preset = uiState.presetCache.get(presetId) ?? uiState.presets.find((candidate) => candidate.id === presetId) ?? null;
  if (!preset) {
    return;
  }

  setActivePresetId(presetId);
  setFavoriteToggleState(presetId);
  updatePresetDropdownSelection();
  requestPresetUIRender(clonePreset(preset));
  updatePresetActionButtons();
});
