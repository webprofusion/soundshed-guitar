/**
 * The Tone3000 tab's tone list (tone3000Tab.ts) as markup, its search request, and which of
 * its Search / Audio / Favourites controls show: functions of a snapshot of the tab's state, so
 * the tab only gathers that state and draws.
 */

import type { Tone3000Architecture, Tone3000Model, Tone3000SimilarModel, Tone3000Tone } from "../tone3000ApiTypes.js";
import { audioMatchesEmptyText, formatSimilarityPercent, offersTone3000AudioMode } from "../tone3000AudioSearch.js";
import { isTone3000ToneFavoritePending, isTone3000ToneFavorited } from "../tone3000Favorites.js";
import { isTone3000SignedIn } from "../tone3000.js";
import { getTone3000ImageUrl } from "../tone3000Shared.js";
import { escapeHtml } from "../utils.js";
import { TONE3000_IR_GEAR_OPTIONS } from "./slot.js";
import type { Tone3000BulkImporter } from "./tone3000BulkImport.js";
import { renderToneDetails, renderToneMetaParts, renderToneModelRow } from "./tone3000Rows.js";
import type { PreviewLoadingState, PreviewState, ResourceBrowserOptions } from "./types.js";
import { favouriteIcon, uiIcon } from "../uiIcon.js";
import { tr, trHtml } from "../i18n.js";

/** What the list is drawn from: the tab's results, what is expanded, and the preview. */
export interface Tone3000ToneListView {
  tones: Tone3000Tone[];
  audioMode: boolean;
  favoritesOnly: boolean;
  expandedToneId: string | null;
  expandedToneSection: "models" | "details";
  similarMatchesByToneId: Map<string, Tone3000SimilarModel>;
  toneModelsCache: Map<string, Tone3000Model[]>;
  toneModelErrors: Map<string, string>;
  fullPackLoadedToneIds: Set<string>;
  options: ResourceBrowserOptions | null;
  previewState: PreviewState | null;
  previewLoading: PreviewLoadingState | null;
  bulkImport: Tone3000BulkImporter;
}

/** The whole list, or the line that says why it is empty. */
export function renderTone3000ToneList(view: Tone3000ToneListView): string {
  if (!view.tones.length) {
    const emptyLabel = view.audioMode
      ? audioMatchesEmptyText(tr("tone3000.chooseAnAudioFileAbove"))
      : view.favoritesOnly
        ? tr("tone3000.noFavouriteTonesFoundFavourite")
        : tr("tone3000.noTonesFoundTryA");
    return `<div class="resource-browser-empty">${escapeHtml(emptyLabel)}</div>`;
  }

  return view.tones
    .map((tone) => {
      const toneId = String(tone.id);
      const isExpanded = view.expandedToneId === toneId;
      const similarMatch = view.audioMode ? view.similarMatchesByToneId.get(toneId) : undefined;
      const imageUrl = getTone3000ImageUrl(tone);
      const cachedModels = view.toneModelsCache.get(toneId);
      const modelCount = (view.fullPackLoadedToneIds.has(toneId) ? cachedModels?.length : undefined) ?? tone.models_count;
      const resourceType = view.options?.resourceType ?? "nam";

      const imageMarkup = imageUrl
        ? `<img class="resource-browser-tone-image" src="${escapeHtml(imageUrl)}" alt="" loading="lazy" />`
        : `<div class="resource-browser-tone-image-placeholder"></div>`;

      const expandedClass = isExpanded ? "resource-browser-tone is-expanded" : "resource-browser-tone";
      const expandedContentHtml = isExpanded ? renderToneExpandedContent(view, tone) : "";
      const matchedRowHtml = !isExpanded && similarMatch ? renderSimilarMatchedModel(view, similarMatch) : "";
      const displayTitle = tone.title || tone.name || tr("common.untitledTone");
      const metaParts = renderToneMetaParts(tone, modelCount, view.favoritesOnly || view.audioMode);
      const toggleLabel = isExpanded ? trHtml("common.hideModels") : similarMatch ? trHtml("tone3000.showAllModelsInPack") : trHtml("common.showModels");
      const signedIn = isTone3000SignedIn();
      const favorited = signedIn && isTone3000ToneFavorited(tone.id);
      const favPending = signedIn && isTone3000ToneFavoritePending(tone.id);
      const favTitle = favorited ? tr("tone3000.removeFromTone3000Favourites") : tr("tone3000.addToTone3000Favourites");
      const favButton = signedIn
        ? `<button class="resource-browser-action-icon-btn resource-browser-tone-fav-toggle${favorited ? " is-active" : ""}"`
          + ` type="button" data-tone-id="${escapeHtml(toneId)}"`
          + ` title="${escapeHtml(favTitle)}" aria-label="${escapeHtml(favTitle)}"`
          + ` aria-pressed="${favorited ? "true" : "false"}"${favPending ? " disabled" : ""}>`
          + `${favouriteIcon(favorited)}</button>`
        : "";
      const similarityBadge = similarMatch
        ? `<span class="resource-browser-tone-similarity">${escapeHtml(formatSimilarityPercent(similarMatch.similarity))}</span>`
        : "";

      return `
        <div class="${expandedClass}${similarMatch ? " is-similar-match" : ""}" data-tone-id="${escapeHtml(toneId)}">
          <div class="resource-browser-tone-header">
            ${imageMarkup}
            <div class="resource-browser-tone-info">
              <div class="resource-browser-tone-title">${escapeHtml(displayTitle)}${similarityBadge}</div>
              <div class="resource-browser-tone-meta">${metaParts}${view.bulkImport.renderToneBadge(tone, cachedModels, resourceType)}</div>
            </div>
            ${favButton}
            <button class="resource-browser-tone-expand" type="button" data-tone-id="${escapeHtml(toneId)}" title="${toggleLabel}" aria-label="${toggleLabel}" aria-expanded="${isExpanded ? "true" : "false"}">
              ${uiIcon("ui-caret", { size: 14 })}
            </button>
          </div>
          ${matchedRowHtml}
          ${expandedContentHtml}
        </div>
      `;
    })
    .join("");
}

function renderSimilarMatchedModel(view: Tone3000ToneListView, match: Tone3000SimilarModel): string {
  const previewState = view.previewState;
  const previewLoading = view.previewLoading;
  const canPreview = Boolean(view.options?.nodeId);
  const resourceType = view.options?.resourceType ?? "nam";
  const toneId = String(match.tone.id);
  const modelId = String(match.model.id);

  return `
    <div class="resource-browser-tone-models resource-browser-tone-models--matched">
      ${renderToneModelRow(match.tone, match.model, {
        isPreviewing: previewState?.toneId === toneId && previewState.modelId === modelId,
        isLoadingPreview: previewLoading?.toneId === toneId && previewLoading.modelId === modelId,
        isImported: view.bulkImport.isModelImported(resourceType, match.model),
        canPreview,
        canFindSimilar: resourceType === "nam" && match.model.architecture_version === "2",
      })}
    </div>
  `;
}

function renderToneExpandedContent(view: Tone3000ToneListView, tone: Tone3000Tone): string {
  const modelsActive = view.expandedToneSection === "models";
  return `
    <div class="resource-browser-tone-sections" data-tone-id="${escapeHtml(String(tone.id))}">
      <div class="resource-browser-tone-section-tabs" role="tablist" aria-label="${trHtml("tone3000.toneSections")}">
        <button
          class="resource-browser-tone-section-tab ${modelsActive ? "is-active" : ""}"
          type="button"
          role="tab"
          aria-selected="${modelsActive ? "true" : "false"}"
          data-tone-id="${escapeHtml(String(tone.id))}"
          data-tone-section="models"
        >${trHtml("common.models")}</button>
        <button
          class="resource-browser-tone-section-tab ${!modelsActive ? "is-active" : ""}"
          type="button"
          role="tab"
          aria-selected="${!modelsActive ? "true" : "false"}"
          data-tone-id="${escapeHtml(String(tone.id))}"
          data-tone-section="details"
        >${trHtml("common.details")}</button>
      </div>
      <div class="resource-browser-tone-section-panel" role="tabpanel">
        ${modelsActive ? renderToneModels(view, tone) : renderToneDetails(tone)}
      </div>
    </div>
  `;
}

function renderToneModels(view: Tone3000ToneListView, tone: Tone3000Tone): string {
  const models = view.toneModelsCache.get(String(tone.id));

  if (!models) {
    const error = view.toneModelErrors.get(String(tone.id));
    return error
      ? `<div class="resource-browser-tone-models"><div class="resource-browser-empty">${trHtml("tone3000.couldNotLoadModels", { error: escapeHtml(error) })}</div></div>`
      : `<div class="resource-browser-tone-models"><div class="resource-browser-empty">${trHtml("common.loadingModels")}</div></div>`;
  }

  if (!models.length) {
    return `<div class="resource-browser-tone-models"><div class="resource-browser-empty">${trHtml("tone3000.noModelsAvailable")}</div></div>`;
  }

  const previewState = view.previewState;
  const previewingModelId = previewState?.toneId === String(tone.id) ? previewState.modelId : null;
  const previewLoading = view.previewLoading;
  const loadingModelId = previewLoading?.toneId === String(tone.id) ? previewLoading.modelId : null;
  // A preview plays through the node, so a browser opened without one can only select.
  const canPreview = Boolean(view.options?.nodeId);
  const resourceType = view.options?.resourceType ?? "nam";

  return `
    <div class="resource-browser-tone-models">
      ${view.bulkImport.renderToolbar(tone, models, resourceType)}
      ${models.map((model) => renderToneModelRow(tone, model, {
        isPreviewing: String(model.id) === previewingModelId,
        isLoadingPreview: String(model.id) === loadingModelId,
        isImported: view.bulkImport.isModelImported(resourceType, model),
        canPreview,
        canFindSimilar: resourceType === "nam" && model.architecture_version === "2",
      })).join("")}
    </div>
  `;
}

/** The API gear a category searches. IRs search the select's own gear: cab IRs, rooms ("space"), or every IR. */
export function tone3000TabGear(isIr: boolean, categoryValue: string): string {
  if (isIr) {
    return TONE3000_IR_GEAR_OPTIONS.some((entry) => entry.value === categoryValue) ? categoryValue : "ir";
  }
  if (categoryValue === "pedal") {
    return "pedal";
  }
  if (categoryValue === "preamp") {
    return "outboard";
  }
  if (categoryValue === "full-rig") {
    return "full-rig";
  }
  return "amp";
}

/** The query of a search or favourites request; favourites take only the page. */
export function buildTone3000TabSearchParams(
  page: number,
  favorites: boolean,
  search: { query: string; gear: string; sort: string; architecture: Tone3000Architecture | null },
): URLSearchParams {
  const params = new URLSearchParams({
    page: String(page),
    page_size: "20",
  });
  if (!favorites) {
    if (search.query) {
      params.set("query", search.query);
    }
    params.set("gear", search.gear);
    if (search.sort === "popular") {
      params.set("sort", "downloads-all-time");
    } else if (search.sort === "recent") {
      params.set("sort", "newest");
    } else if (search.sort === "trending") {
      params.set("sort", "trending");
    }
    if (search.architecture) {
      params.set("architecture", search.architecture);
    }
  }
  return params;
}

/** The Search / Audio / Favourites mode controls and what each mode shows. */
export interface Tone3000ModeControls {
  audioTab: HTMLButtonElement | null;
  favoritesTab: HTMLButtonElement | null;
  searchTab: HTMLButtonElement | null;
  searchControls: HTMLElement | null;
  audioPanel: HTMLElement | null;
  pagination: HTMLElement | null;
}

export function applyTone3000ModeUi(
  controls: Tone3000ModeControls,
  state: { isIr: boolean; audioActive: boolean; favActive: boolean; favoritesEnabled: boolean },
): void {
  const { isIr, audioActive, favActive, favoritesEnabled } = state;
  const browseActive = !audioActive && !favActive;

  if (controls.audioTab) {
    controls.audioTab.hidden = isIr || !offersTone3000AudioMode(audioActive);
    controls.audioTab.classList.toggle("active", audioActive);
    controls.audioTab.setAttribute("aria-pressed", audioActive ? "true" : "false");
  }

  if (controls.favoritesTab) {
    controls.favoritesTab.classList.toggle("active", favActive);
    controls.favoritesTab.setAttribute("aria-pressed", favActive ? "true" : "false");
    controls.favoritesTab.title = favoritesEnabled
      ? tr("tone3000.showYourTone3000Favourites")
      : tr("common.signInWithTone3000To");
  }

  if (controls.searchTab) {
    controls.searchTab.classList.toggle("active", browseActive);
    controls.searchTab.setAttribute("aria-pressed", browseActive ? "true" : "false");
  }

  if (controls.searchControls) {
    controls.searchControls.style.display = browseActive ? "" : "none";
  }

  if (controls.audioPanel) {
    controls.audioPanel.hidden = !audioActive;
  }

  if (controls.pagination) {
    controls.pagination.toggleAttribute("hidden", audioActive || (favActive && !favoritesEnabled));
  }
}
