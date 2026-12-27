/**
 * The preset library under the preset name: its list, and the redraw that everything which changes
 * a preset asks for (presets/refresh.ts). The filtered set and the chooser label are in filter.ts;
 * how a list looks and works is in listView.ts, shared with Tones > Your Presets.
 */

import { createDeferredView } from "../deferredView.js";
import { bindDemoAudioControls } from "../demoAudio.js";
import { renderSignalPathBar } from "../signalPath.js";
import type { Preset } from "../types.js";
import { renderPresetDetails } from "../views.js";
import { refilterPresets } from "./filter.js";
import { presetFolderTreeElement, presetLibraryPopover, presetListElement, presetNewFolderButton, presetSearchElement, presetSortSelect, presetSourceFilter, presetTagChips, presetTagsButton } from "./dom.js";
import { syncPresetFolderPickerLabel } from "./folderPicker.js";
import { bindPresetListView, renderPresetListView, type PresetListView } from "./listView.js";
import { applyPresetFromLibrary, bindLoadButtons, requestSignalPathTest } from "./load.js";
import { closePresetLibraryPopover, takePresetChooserOverride } from "./popover.js";
import { notifyPresetUIRendered, setPresetUIRenderer } from "./refresh.js";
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

const listView: PresetListView = {
  search: presetSearchElement,
  source: presetSourceFilter,
  newFolder: presetNewFolderButton,
  tags: presetTagsButton,
  tagChips: presetTagChips,
  sort: presetSortSelect,
  folders: presetFolderTreeElement,
  list: presetListElement,
};

function renderPresetRows(): void {
  renderPresetListView(listView);
  syncPresetFolderPickerLabel();
}

/** The library's list and what filters it. Bound once; what they show is drawn by renderPresetRows. */
export function initializePresetLibraryList(): void {
  bindPresetListView(listView, {
    load: async (presetId) => {
      const override = takePresetChooserOverride();
      if (override) {
        await override(presetId);
        closePresetLibraryPopover();
        return;
      }
      await applyPresetFromLibrary(presetId);
    },
    leave: closePresetLibraryPopover,
  });
}

// Supply the real redraw to the modules that can only request one — see
// presets/refresh.ts for why the indirection exists.
setPresetUIRenderer(renderPresetUI);
