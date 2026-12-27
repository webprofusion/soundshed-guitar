/**
 * Tones → Your Presets: the preset library full size, with the setlist builder down the right
 * (setlistBuilder.ts). The list, its folders and its filters are the library's own
 * (presets/listView.ts), so what is chosen here is chosen there too. A row can be dragged onto a
 * folder, or onto a pad of the setlist builder.
 */

import { createDeferredView } from "../deferredView.js";
import { FEATURE_FLAGS_CHANGED_EVENT } from "../featureFlags.js";
import { tr } from "../i18n.js";
import { bindPresetListView, renderPresetListView, type PresetListView } from "../presets/listView.js";
import { applyPresetFromLibrary } from "../presets/load.js";
import { onPresetUIRendered } from "../presets/refresh.js";
import { uiState } from "../state.js";
import { initSetlistBuilder, refreshSetlistBuilder } from "./setlistBuilder.js";

function byId<T extends HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

function isLocalPresetsShown(): boolean {
  return Boolean(
    byId("panel-sharing")?.classList.contains("active")
    && byId("tones-tab-local")?.classList.contains("active"),
  );
}

let listView: PresetListView | null = null;

const localPresetsView = createDeferredView(isLocalPresetsShown, () => {
  if (!listView) return;
  const inFolder = renderPresetListView(listView);
  const summary = byId("tones-local-summary");
  if (summary) {
    summary.textContent = describePresetCount(uiState.filteredPresets.length, inFolder);
  }
});

/** "12 presets", or "3 of 12 presets" when a search or a tag has narrowed them. */
export function describePresetCount(shown: number, inFolder: number): string {
  return shown === inFolder ? tr("mixer.presets", { count: inFolder }) : tr("tones.presetsShown", { shown, count: inFolder });
}

/** Binds the tab's controls the first time it is shown, and draws it. */
export function initLocalPresetsBrowser(): void {
  if (!listView) {
    listView = {
      search: byId("tones-local-search"),
      source: byId("tones-local-source-filter"),
      newFolder: byId("tones-local-new-folder-btn"),
      tags: byId("tones-local-tags-btn"),
      tagChips: byId("tones-local-tag-chips"),
      sort: byId("tones-local-sort"),
      folders: byId("tones-local-folders"),
      list: byId("tones-local-list"),
    };
    // The load redraws the library, which redraws this (onPresetUIRendered).
    bindPresetListView(listView, { load: applyPresetFromLibrary });

    onPresetUIRendered(() => {
      localPresetsView.request();
      if (isLocalPresetsShown()) {
        refreshSetlistBuilder();
      }
    });
    // Online Tones decides whether an empty folder offers to browse for presets.
    document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => localPresetsView.request());
  }

  localPresetsView.request();
  initSetlistBuilder();
}
