/**
 * Tones → Your Presets: the presets on this machine as a full-size grid of cards, with the
 * folders down the side.
 *
 * It is a second view of the preset library, not a second library: the same filter rules as
 * the preset popover (presets/filter.ts), the same favourites and ratings, and a card loads
 * its preset the way a popover row does. What it keeps for itself is where it is looking —
 * its folder, search, tag and sort — so browsing here does not move the popover.
 *
 * A card can be dragged, as a popover row can: onto a folder of the popover, or onto the setlist
 * builder down the right (setlistBuilder.ts).
 */

import { createDeferredView } from "../deferredView.js";
import { FEATURE_FLAGS_CHANGED_EVENT, Features, isFeatureEnabled } from "../featureFlags.js";
import { getPresetRating, isPresetFavorite, setPresetRating, toggleFavoritePreset } from "../presets/favorites.js";
import { getFilteredPresets, getPresetSourceFilter, normalizePresetSourceFilter, setPresetSourceFilter } from "../presets/filter.js";
import { findFolderById, getPresetFolderPath, isVirtualPresetFolderId, sortPresetFoldersAlphabetically } from "../presets/folders.js";
import { applyPresetFromLibrary } from "../presets/load.js";
import { openLocalPresetDetails } from "../presets/localDetails.js";
import { beginPresetDrag } from "../presets/drag.js";
import { onPresetUIRendered } from "../presets/refresh.js";
import { PRESET_FOLDER_ALL_ID, PRESET_FOLDER_FAVORITES_ID, PRESET_FOLDER_RECENTS_ID } from "../presets/sorting.js";
import { uiState } from "../state.js";
import type { Preset } from "../types.js";
import { escapeHtml, idAccentColor } from "../utils.js";
import { collectPresetTags, describePresetCount, flattenPresetFolders, isLocalPresetSort, sortLocalPresets } from "./localPresetsModel.js";
import type { LocalPresetSort } from "./localPresetsModel.js";
import { initSetlistBuilder, refreshSetlistBuilder } from "./setlistBuilder.js";
import { tr, trHtml } from "../i18n.js";

const NO_TAGS: ReadonlySet<string> = new Set<string>();

let folderId: string = PRESET_FOLDER_ALL_ID;
let query = "";
let tag = "";
let sort: LocalPresetSort = "name";

function byId<T extends HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

function isLocalPresetsShown(): boolean {
  return Boolean(
    byId("panel-sharing")?.classList.contains("active")
    && byId("tones-tab-local")?.classList.contains("active"),
  );
}

const localPresetsView = createDeferredView(isLocalPresetsShown, renderLocalPresets);

/** A folder deleted while this tab was looking at it falls back to All Presets. */
function resolveFolderId(): string {
  if (!isVirtualPresetFolderId(folderId) && !findFolderById(uiState.presetFolders ?? [], folderId)) {
    folderId = PRESET_FOLDER_ALL_ID;
  }
  return folderId;
}

function presetsInFolder(id: string): Preset[] {
  return getFilteredPresets("", { folderId: id, tags: NO_TAGS });
}

function renderFolders(activeFolderId: string): void {
  const nav = byId("tones-local-folders");
  if (!nav) {
    return;
  }

  const rows = [
    { id: PRESET_FOLDER_RECENTS_ID, name: tr("common.recents"), depth: 0 },
    { id: PRESET_FOLDER_FAVORITES_ID, name: tr("common.favourites"), depth: 0 },
    { id: PRESET_FOLDER_ALL_ID, name: tr("common.allPresets"), depth: 0 },
    ...flattenPresetFolders(sortPresetFoldersAlphabetically(uiState.presetFolders ?? [])),
  ];

  nav.innerHTML = rows
    .map((row) => {
      const active = row.id === activeFolderId;
      return `
        <button type="button" class="tone-sharing-nav-btn tab-btn tab-btn-vertical tones-local-folder${active ? " active" : ""}" data-folder-id="${escapeHtml(row.id)}" data-depth="${row.depth}" aria-pressed="${active ? "true" : "false"}">
          <span class="tones-local-folder-name">${escapeHtml(row.name)}</span>
          <span class="tones-local-folder-count">${presetsInFolder(row.id).length}</span>
        </button>
      `;
    })
    .join("");

  // Nested folders step in. Set here rather than in the markup: a style attribute is one more
  // thing to escape.
  nav.querySelectorAll<HTMLElement>(".tones-local-folder").forEach((button) => {
    const depth = Number(button.dataset.depth ?? 0);
    if (depth > 0) {
      button.style.paddingInlineStart = `${12 + depth * 14}px`;
    }
  });
}

function renderTagOptions(tags: string[]): void {
  const select = byId<HTMLSelectElement>("tones-local-tag");
  if (!select) {
    return;
  }
  // A tag no preset in this folder carries any more stops filtering.
  if (tag && !tags.includes(tag)) {
    tag = "";
  }
  select.innerHTML = [
    `<option value="">${trHtml("common.allTags")}</option>`,
    ...tags.map((entry) => `<option value="${escapeHtml(entry)}">${escapeHtml(entry)}</option>`),
  ].join("");
  select.value = tag;
  // Nothing to filter by when no preset here has a tag.
  select.hidden = tags.length === 0;
}

function renderCard(preset: Preset): string {
  const id = escapeHtml(preset.id);
  const name = preset.name?.trim() || tr("common.untitledPreset2");
  const isActive = preset.id === uiState.activePresetId;
  const isLoading = preset.id === uiState.presetLoadingId;
  const favorite = isPresetFavorite(preset.id);
  const rating = getPresetRating(preset.id);
  const folderPath = getPresetFolderPath(preset.id) ?? "";
  const description = preset.description?.trim() ?? "";
  const tags = preset.tags ?? [];

  const stars = Array.from({ length: 5 }, (_, index) => {
    const value = index + 1;
    const lit = rating !== null && value <= rating;
    return `<button class="preset-rating-star${lit ? " active" : ""}" type="button" data-rating="${value}" aria-label="${trHtml("presets.rateOf5", { value })}" aria-pressed="${lit ? "true" : "false"}">★</button>`;
  }).join("");

  const loadLabel = isLoading ? tr("common.loading") : isActive ? tr("common.loaded") : tr("common.load");

  return `
    <article class="tones-local-card${isActive ? " active" : ""}${isLoading ? " loading" : ""}" data-preset-id="${id}">
      <div class="tones-local-card-body">
        <div class="tones-local-card-header">
          <h3 class="tones-local-card-title">${escapeHtml(name)}</h3>
          <button class="tones-local-card-fav${favorite ? " active" : ""}" type="button" data-action="favorite" aria-pressed="${favorite ? "true" : "false"}" title="${favorite ? trHtml("common.removeFromFavourites") : trHtml("common.addToFavourites")}" aria-label="${favorite ? trHtml("common.removeFromFavourites") : trHtml("common.addToFavourites")}">${favorite ? "♥" : "♡"}</button>
        </div>
        ${description ? `<p class="tones-local-card-description">${escapeHtml(description)}</p>` : ""}
        ${folderPath ? `<div class="tones-local-card-folder" title="${escapeHtml(folderPath)}">${escapeHtml(folderPath)}</div>` : ""}
        ${tags.length ? `<div class="tones-local-card-tags">${tags.map((entry) => `<span class="preset-item-tag">${escapeHtml(entry)}</span>`).join("")}</div>` : ""}
      </div>
      <div class="tones-local-card-footer">
        <div class="preset-rating-stars" role="group" aria-label="${trHtml("common.rating")}">${stars}</div>
        <div class="tones-local-card-actions">
          <button class="tones-local-card-details" type="button" data-action="details" aria-label="${trHtml("common.viewPresetDetails")}">${trHtml("common.details")}</button>
          <button class="tones-local-card-load" type="button" data-action="load"${isLoading ? " disabled" : ""}>${loadLabel}</button>
        </div>
      </div>
    </article>
  `;
}

function renderEmpty(inFolder: number): string {
  if (inFolder > 0) {
    return `<div class="tones-local-empty">${trHtml("common.noPresetsMatchThisSearch")}</div>`;
  }
  if (folderId !== PRESET_FOLDER_ALL_ID) {
    const label = folderId === PRESET_FOLDER_FAVORITES_ID
      ? tr("common.noFavouritesYetUseThe")
      : folderId === PRESET_FOLDER_RECENTS_ID
        ? tr("common.presetsYouLoadWillShow")
        : tr("common.thisFolderIsEmpty");
    return `<div class="tones-local-empty">${label}</div>`;
  }
  // The tab strip (tabs.ts) answers data-tones-open-tab, so this module need not import it.
  const browse = isFeatureEnabled(Features.ToneSharing)
    ? `<button type="button" class="btn btn-secondary" data-tones-open-tab="community">${trHtml("common.browseCommunityPresets")}</button>`
    : "";
  return `<div class="tones-local-empty"><p>${trHtml("common.noPresetsOnThisMachine")}</p>${browse}</div>`;
}

function syncSourceFilterButtons(): void {
  const container = byId("tones-local-source-filter");
  if (!container) {
    return;
  }
  const active = getPresetSourceFilter();
  container.querySelectorAll<HTMLButtonElement>("[data-source-filter]").forEach((button) => {
    const selected = button.dataset.sourceFilter === active;
    button.classList.toggle("active", selected);
    button.setAttribute("aria-pressed", String(selected));
  });
}

function renderLocalPresets(): void {
  const grid = byId("tones-local-grid");
  if (!grid) {
    return;
  }

  syncSourceFilterButtons();
  const activeFolderId = resolveFolderId();
  renderFolders(activeFolderId);

  const inFolder = presetsInFolder(activeFolderId);
  renderTagOptions(collectPresetTags(inFolder));

  const filtered = getFilteredPresets(query, { folderId: activeFolderId, tags: tag ? new Set([tag]) : NO_TAGS });
  const presets = sortLocalPresets(filtered, sort, getPresetRating, activeFolderId === PRESET_FOLDER_RECENTS_ID);

  const summary = byId("tones-local-summary");
  if (summary) {
    summary.textContent = describePresetCount(presets.length, inFolder.length);
  }

  // Redrawing must not throw the reader back to the top of a long folder.
  const scrollTop = grid.scrollTop;
  grid.innerHTML = presets.length ? presets.map(renderCard).join("") : renderEmpty(inFolder.length);
  grid.querySelectorAll<HTMLElement>(".tones-local-card").forEach((card) => {
    card.style.setProperty("--tone-card-accent", idAccentColor(card.dataset.presetId ?? ""));
  });
  grid.scrollTop = scrollTop;
}

function handleGridClick(event: MouseEvent): void {
  const target = event.target as HTMLElement | null;
  const card = target?.closest<HTMLElement>(".tones-local-card");
  const presetId = card?.dataset.presetId;
  if (!target || !presetId) {
    return;
  }

  const star = target.closest<HTMLButtonElement>(".preset-rating-star");
  if (star) {
    const value = Number(star.dataset.rating ?? 0);
    // Clicking the current rating clears it, as in the preset popover.
    setPresetRating(presetId, getPresetRating(presetId) === value ? null : value);
    localPresetsView.request();
    return;
  }

  if (target.closest('[data-action="favorite"]')) {
    toggleFavoritePreset(presetId);
    localPresetsView.request();
    return;
  }

  if (target.closest('[data-action="details"]')) {
    openLocalPresetDetails(presetId);
    return;
  }

  // Anywhere else on the card loads it; the Load button is the same thing for the keyboard.
  // The load redraws the library, which redraws this (onPresetUIRendered).
  void applyPresetFromLibrary(presetId);
}

let bound = false;

/** Binds the tab's controls the first time it is shown, and draws it. */
export function initLocalPresetsBrowser(): void {
  if (!bound) {
    bound = true;

    byId("tones-local-folders")?.addEventListener("click", (event) => {
      const button = (event.target as HTMLElement | null)?.closest<HTMLElement>(".tones-local-folder");
      const next = button?.dataset.folderId;
      if (!next || next === folderId) {
        return;
      }
      folderId = next;
      const grid = byId("tones-local-grid");
      if (grid) {
        grid.scrollTop = 0;
      }
      localPresetsView.request();
    });

    byId<HTMLInputElement>("tones-local-search")?.addEventListener("input", (event) => {
      query = (event.target as HTMLInputElement).value;
      localPresetsView.request();
    });

    byId("tones-local-source-filter")?.addEventListener("click", (event) => {
      const button = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-source-filter]");
      const next = button?.dataset.sourceFilter;
      if (!next) {
        return;
      }
      setPresetSourceFilter(normalizePresetSourceFilter(next));
    });

    byId<HTMLSelectElement>("tones-local-tag")?.addEventListener("change", (event) => {
      tag = (event.target as HTMLSelectElement).value;
      localPresetsView.request();
    });

    byId<HTMLSelectElement>("tones-local-sort")?.addEventListener("change", (event) => {
      const value = (event.target as HTMLSelectElement).value;
      sort = isLocalPresetSort(value) ? value : "name";
      localPresetsView.request();
    });

    byId("tones-local-grid")?.addEventListener("click", handleGridClick);
    // Delegated, as the cards are redrawn with every search. The heart, the stars and Load are
    // buttons of their own.
    byId("tones-local-grid")?.addEventListener("pointerdown", (event) => {
      const pressed = event.target instanceof Element ? event.target : null;
      if (!pressed || pressed.closest("button, input, select, textarea")) {
        return;
      }
      const card = pressed.closest<HTMLElement>("article.tones-local-card");
      const presetId = card?.dataset.presetId ?? "";
      if (card && presetId) {
        beginPresetDrag(event, card, "article.tones-local-card", presetId);
      }
    });

    onPresetUIRendered(() => {
      localPresetsView.request();
      if (isLocalPresetsShown()) {
        refreshSetlistBuilder();
      }
    });
    // Factory Preset Packs decides whether the factory presets are listed at all.
    document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => localPresetsView.request());
  }

  localPresetsView.request();
  initSetlistBuilder();
}
