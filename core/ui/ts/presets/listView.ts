/**
 * A list of the library's presets with what narrows it: the search box, the source filter, the tags,
 * the sort and the folder tree. The library under the preset name and Tones > Your Presets are both
 * one of these, over the same folder, search, tags, source and sort, so they always show the same.
 *
 * Changing any of them asks for the library's redraw (presets/refresh.ts), and each view draws
 * itself when that comes, if it is on screen.
 */

import { Features, isFeatureEnabled } from "../featureFlags.js";
import { drawGrowingList } from "../growingList.js";
import { trHtml } from "../i18n.js";
import { switchMainPanel } from "../navigation.js";
import { renderTagChips } from "../presetTags.js";
import { uiState } from "../state.js";
import {
  activeTagFilters, createPresetFolderCounter, filterPresets, getPresetSearch, getPresetsInFolder, getPresetSort, getPresetSourceFilter,
  normalizePresetSourceFilter, setPresetSearch, setPresetSort, setPresetSourceFilter,
} from "./filter.js";
import { bindPresetFolderTree, renderPresetFolderTree } from "./folderTree.js";
import { bindPresetRows, renderPresetRows, type PresetRowActions } from "./presetRows.js";
import { normalizePresetSort, PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } from "./sorting.js";
import { offeredPresetTags } from "./tagFilter.js";

export interface PresetListView {
  search: HTMLInputElement | null;
  source: HTMLElement | null;
  tags: HTMLElement | null;
  sort: HTMLSelectElement | null;
  folders: HTMLElement | null;
  list: HTMLElement | null;
}

const TAG_CHIP = "preset-tag-filter-chip";

function renderSource(bar: HTMLElement): void {
  const active = getPresetSourceFilter();
  bar.querySelectorAll<HTMLButtonElement>("[data-source-filter]").forEach((button) => {
    const selected = button.dataset.sourceFilter === active;
    button.classList.toggle("active", selected);
    button.setAttribute("aria-pressed", String(selected));
  });
}

/** A button for each tag that finds something in the folder, the chosen ones marked. */
function renderTags(bar: HTMLElement, offered: string[]): void {
  const focused = bar.contains(document.activeElement) ? (document.activeElement as HTMLElement).dataset.tag : undefined;
  renderTagChips(bar, offered, TAG_CHIP);
  bar.querySelectorAll<HTMLButtonElement>(`.${TAG_CHIP}`).forEach((chip) => {
    const active = activeTagFilters.has(chip.dataset.tag ?? "");
    chip.classList.toggle("active", active);
    chip.setAttribute("aria-pressed", String(active));
    if (focused !== undefined && chip.dataset.tag === focused) {
      chip.focus({ preventScroll: true });
    }
  });
}

function renderEmpty(folderId: string, inFolder: number): string {
  if (inFolder > 0) {
    return `<p class="preset-library-empty">${trHtml("common.noPresetsMatchThisSearch")}</p>`;
  }
  if (folderId !== PRESET_FOLDER_ALL_ID) {
    const text = folderId === PRESET_FOLDER_FAVORITES_ID
      ? trHtml("common.noFavouritesYetUseThe")
      : folderId === PRESET_FOLDER_RECENTS_ID ? trHtml("common.presetsYouLoadWillShow") : trHtml("common.thisFolderIsEmpty");
    return `<p class="preset-library-empty">${text}</p>`;
  }
  const browse = isFeatureEnabled(Features.OnlineTones)
    ? `<button type="button" class="btn btn-secondary" data-browse-community>${trHtml("common.browseCommunityPresets")}</button>`
    : "";
  return `<div class="preset-library-empty"><p>${trHtml("common.noPresetsOnThisMachine")}</p>${browse}</div>`;
}

/** Draws the filtered presets and the state of what filters them. Returns how many the folder holds. */
export function renderPresetListView(view: PresetListView): number {
  const folderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
  const inFolder = getPresetsInFolder();

  if (view.search && view.search.value !== getPresetSearch()) view.search.value = getPresetSearch();
  if (view.source) renderSource(view.source);
  if (view.sort) view.sort.value = getPresetSort();
  if (view.tags) renderTags(view.tags, offeredPresetTags(inFolder, activeTagFilters));
  if (view.folders) renderPresetFolderTree(view.folders, folderId, createPresetFolderCounter());
  if (view.list) {
    const presets = uiState.filteredPresets;
    const key = JSON.stringify([folderId, getPresetSearch(), getPresetSort(), getPresetSourceFilter(), ...activeTagFilters]);
    drawGrowingList(view.list, key, presets.length, (from, to) => renderPresetRows(presets.slice(from, to)));
    if (!presets.length) view.list.innerHTML = renderEmpty(folderId, inFolder.length);
  }
  return inFolder.length;
}

/** Bound once. Everything is delegated, as the contents are redrawn with every change. */
export function bindPresetListView(view: PresetListView, actions: PresetRowActions): void {
  view.search?.addEventListener("input", () => setPresetSearch(view.search?.value ?? ""));

  view.source?.addEventListener("click", (event) => {
    const next = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-source-filter]")?.dataset.sourceFilter;
    if (next) setPresetSourceFilter(normalizePresetSourceFilter(next));
  });

  view.sort?.addEventListener("change", () => setPresetSort(normalizePresetSort(view.sort?.value)));

  view.tags?.addEventListener("click", (event) => {
    const tag = (event.target as HTMLElement | null)?.closest<HTMLElement>(`.${TAG_CHIP}`)?.dataset.tag;
    if (!tag) return;
    if (!activeTagFilters.delete(tag)) activeTagFilters.add(tag);
    filterPresets(getPresetSearch());
  });

  bindPresetFolderTree(view.folders);
  bindPresetRows(view.list, actions);
  view.list?.addEventListener("click", (event) => {
    if (event.target instanceof Element && event.target.closest("[data-browse-community]")) {
      actions.leave?.();
      switchMainPanel("tones-community");
    }
  });
}
