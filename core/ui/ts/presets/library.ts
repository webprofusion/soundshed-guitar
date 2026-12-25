/**
 * The preset list as the user sees it: the library rows, the details pane and
 * the tag filter bar. The filtered set and the chooser label are in filter.ts.
 */

import { createDeferredView } from "../deferredView.js";
import { bindDemoAudioControls } from "../demoAudio.js";
import { switchMainPanel } from "../navigation.js";
import { renderTagChips } from "../presetTags.js";
import { getPresetRating, setPresetRating } from "../presets/favorites.js";
import { getPresetFolderPath, sortPresetFoldersAlphabetically } from "../presets/folders.js";
import { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID, sortPresetsAlphabetically } from "../presets/sorting.js";
import { renderSignalPathBar } from "../signalPath.js";
import { uiState } from "../state.js";
import type { Preset } from "../types.js";
import { renderPresetDetails, renderPresetList } from "../views.js";
import { activeTagFilters, filterPresets, getFilteredPresets, getPresetSourceFilter, refilterPresets } from "./filter.js";
import { movePresetFolder, setActivePresetFolder, syncPresetFolderToolbarState } from "./folderControls.js";
import { presetLibraryPopover, presetSourceFilter } from "./dom.js";
import { syncPresetFolderPickerLabel } from "./folderPicker.js";
import { applyPresetFromLibrary, bindLoadButtons, requestSignalPathTest } from "./load.js";
import { openLocalPresetDetails } from "./localDetails.js";
import { closePresetLibraryPopover, takePresetChooserOverride } from "./popover.js";
import { notifyPresetUIRendered, setPresetUIRenderer } from "./refresh.js";
import { offeredPresetTags } from "./tagFilter.js";
import { updatePresetFolderExportButtons } from "./toolbar.js";

/**
 * The library rows and folder tree live in the preset popover, so they are built only
 * while it is open, and when it opens (popover.ts calls flushShownViews).
 */
const presetRowsView = createDeferredView(
  () => Boolean(presetLibraryPopover?.classList.contains("open")),
  renderPresetRows,
);

export function renderPresetUI(preset: Preset | null): void {
  // Settings can arrive after the preset list, and saves can reset the filtered view.
  refilterPresets();
  syncPresetFolderToolbarState();
  presetRowsView.request();

  renderPresetDetails(preset, {
    onPresetSelected: async (presetId) => {
      await applyPresetFromLibrary(presetId);
    },
    onApplyPreset: async (presetId) => {
      await applyPresetFromLibrary(presetId);
    },
    onRequestSignalTest: requestSignalPathTest,
    onBindLoadButtons: bindLoadButtons,
  });
  bindDemoAudioControls();
  renderSignalPathBar();
  updatePresetFolderExportButtons();
  notifyPresetUIRendered();
}

const NO_TAGS: ReadonlySet<string> = new Set<string>();

function syncPresetSourceFilterButtons(): void {
  if (!presetSourceFilter) {
    return;
  }
  const active = getPresetSourceFilter();
  presetSourceFilter.querySelectorAll<HTMLButtonElement>("[data-source-filter]").forEach((button) => {
    const selected = button.dataset.sourceFilter === active;
    button.classList.toggle("active", selected);
    button.setAttribute("aria-pressed", String(selected));
  });
}

function renderPresetRows(): void {
  syncPresetSourceFilterButtons();
  renderPresetTagFilterBar();
  const visiblePresets = uiState.activePresetFolderId === PRESET_FOLDER_RECENTS_ID
    ? uiState.filteredPresets
    : sortPresetsAlphabetically(uiState.filteredPresets);
  const countInFolder = (folderId: string): number => getFilteredPresets("", { folderId, tags: NO_TAGS }).length;

  renderPresetList(visiblePresets, uiState.activePresetId, async (presetId) => {
    const override = takePresetChooserOverride();
    if (override) {
      await override(presetId);
      closePresetLibraryPopover();
      return;
    }
    await applyPresetFromLibrary(presetId);
  }, {
    folders: sortPresetFoldersAlphabetically(uiState.presetFolders ?? []),
    activeFolderId: uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID,
    onSelectFolder: setActivePresetFolder,
    onMoveFolder: movePresetFolder,
    getRating: getPresetRating,
    onRate: setPresetRating,
    getFolderPath: getPresetFolderPath,
    allCount: countInFolder(PRESET_FOLDER_ALL_ID),
    getFolderCount: countInFolder,
    recentsCount: countInFolder(PRESET_FOLDER_RECENTS_ID),
    recentsActive: uiState.activePresetFolderId === PRESET_FOLDER_RECENTS_ID,
    onSelectRecents: () => setActivePresetFolder(PRESET_FOLDER_RECENTS_ID),
    favoritesCount: countInFolder(PRESET_FOLDER_FAVORITES_ID),
    favoritesActive: uiState.activePresetFolderId === PRESET_FOLDER_FAVORITES_ID,
    onSelectFavorites: () => setActivePresetFolder(PRESET_FOLDER_FAVORITES_ID),
    hasAnyPresets: uiState.presets.length > 0,
    onOpenToneSharing: () => {
      closePresetLibraryPopover();
      switchMainPanel("tones-community");
    },
    onOpenDetails: (presetId) => {
      closePresetLibraryPopover();
      openLocalPresetDetails(presetId);
    },
  });
  syncPresetFolderPickerLabel();
}

/** Draws a button for each tag that finds something in the folder, the chosen ones marked. */
function renderPresetTagFilterBar(): void {
  const bar = document.getElementById("preset-tag-filter-bar");
  if (!bar) return;
  const focused = bar.contains(document.activeElement) ? (document.activeElement as HTMLElement).dataset.tag : undefined;
  renderTagChips(bar, offeredPresetTags(getFilteredPresets("", { tags: NO_TAGS }), activeTagFilters), "preset-tag-filter-chip");
  bar.querySelectorAll<HTMLButtonElement>(".preset-tag-filter-chip").forEach((chip) => {
    const active = activeTagFilters.has(chip.dataset.tag ?? "");
    chip.classList.toggle("active", active);
    chip.setAttribute("aria-pressed", String(active));
    if (focused !== undefined && chip.dataset.tag === focused) {
      chip.focus({ preventScroll: true });
    }
  });
}

export function initializePresetTagFilterBar(): void {
  // Delegated, as the chips are redrawn with every list.
  document.getElementById("preset-tag-filter-bar")?.addEventListener("click", (event) => {
    const tag = (event.target as HTMLElement | null)?.closest<HTMLElement>(".preset-tag-filter-chip")?.dataset.tag;
    if (!tag) return;
    if (!activeTagFilters.delete(tag)) {
      activeTagFilters.add(tag);
    }
    const searchInput = document.getElementById("preset-search") as HTMLInputElement | null;
    filterPresets(searchInput?.value ?? "");
  });
}

// Supply the real redraw to the modules that can only request one — see
// presets/refresh.ts for why the indirection exists.
setPresetUIRenderer(renderPresetUI);
