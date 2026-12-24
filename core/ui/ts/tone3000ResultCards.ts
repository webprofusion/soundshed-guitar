/**
 * Pure pieces of the Tone3000 browser (tone3000Browser.ts): its categories, one result card's markup, the
 * search request's query parameters, and the platform filter applied to a category's results.
 */

import type { Tone3000Gear, Tone3000Platform, Tone3000SimilarModel, Tone3000Tone } from "./tone3000ApiTypes.js";
import { formatSimilarityPercent } from "./tone3000AudioSearch.js";
import type { Tone3000ResultsRequest } from "./tone3000BrowserCache.js";
import { formatTone3000CompactCount, getTone3000Initials } from "./tone3000DiscoverModel.js";
import { isTone3000ToneFavoritePending, isTone3000ToneFavorited } from "./tone3000Favorites.js";
import { getTone3000ImportStatus } from "./tone3000LibraryStatus.js";
import { isTone3000SignedIn } from "./tone3000.js";
import { getTone3000ImageUrl } from "./tone3000Shared.js";
import { escapeHtml } from "./utils.js";
import { favouriteIcon } from "./uiIcon.js";
import { tr, trHtml } from "./i18n.js";

/** A browse category: its gear filter for the API and the platform its results must have. */
export interface Tone3000CategoryConfig {
  id: string;
  label: string;
  gear?: Tone3000Gear;
  platform?: Tone3000Platform;
}

export const TONE3000_CATEGORIES: Tone3000CategoryConfig[] = [
  { id: "pedal", label: tr("common.pedalsFx"), gear: "pedal", platform: "nam" },
  { id: "preamp", label: tr("common.preamps"), gear: "outboard", platform: "nam" },
  { id: "amp", label: tr("common.amps"), gear: "amp", platform: "nam" },
  { id: "full-rig", label: tr("common.fullRigs"), gear: "full-rig", platform: "nam" },
  { id: "cab", label: tr("common.cabIrs"), gear: "cab", platform: "ir" },
  { id: "space", label: tr("common.roomReverbIrs"), gear: "space", platform: "ir" },
];

/** One result card. `matched` is the capture an audio search matched in this tone, if any. */
export function renderTone3000ResultCard(tone: Tone3000Tone, matched: Tone3000SimilarModel | undefined): string {
  const toneId = String(tone.id);
  const modelCount = tone.models_count ?? 0;
  const equipmentImageUrl = getTone3000ImageUrl(tone);
  const importStatus = getTone3000ImportStatus(tone);
  const statusLabel =
    importStatus.status === "imported"
      ? tr("common.imported2")
      : importStatus.status === "partial"
        ? tr("tone3000.partial")
        : "";
  const statusBadge = statusLabel ? `<span class="tone3000-status">${escapeHtml(statusLabel)}</span>` : "";
  const similarityBadge = matched
    ? `<span class="tone3000-similarity-badge">${escapeHtml(formatSimilarityPercent(matched.similarity))}</span>`
    : "";
  const matchedModelLine = matched
    ? `<div class="tone3000-matched-model">${trHtml("tone3000.matchedCapture")} <strong>${escapeHtml(matched.model.name || String(matched.model.id))}</strong></div>`
    : "";
  const buttonLabel = matched
    ? tr("tone3000.importMatch")
    : importStatus.status === "none" ? tr("common.import2") : tr("common.reImport");
  const safeTitle = escapeHtml(tone.title?.trim() || tr("common.untitledTone"));
  const safeGear = escapeHtml(tone.gear ?? "tone");
  const safePlatform = escapeHtml((tone.platform ?? "unknown").toUpperCase());
  const creatorRaw = (tone.user?.username ?? "community").replace(/^@+/, "");
  const safeCreator = escapeHtml(creatorRaw || "community");
  const imageMarkup = equipmentImageUrl
    ? `
      <div class="tone3000-item-hero tone3000-item-hero--image">
        <img src="${escapeHtml(equipmentImageUrl)}" alt="${escapeHtml(tone.gear ?? tr("tone3000.equipment"))}" loading="lazy" />
      </div>
    `
    : `
      <div class="tone3000-item-hero tone3000-item-hero--placeholder">
        <span class="tone3000-item-hero-initials">${escapeHtml(getTone3000Initials(tone.title ?? "Tone"))}</span>
      </div>
    `;

  const signedIn = isTone3000SignedIn();
  const favorited = signedIn && isTone3000ToneFavorited(toneId);
  const favPending = signedIn && isTone3000ToneFavoritePending(toneId);
  const favTitle = favorited ? tr("tone3000.removeFromTone3000Favourites") : tr("tone3000.addToTone3000Favourites");
  const favButton = signedIn
    ? `<button class="tone3000-favorite-btn${favorited ? " is-active" : ""}"`
      + ` data-tone-id="${escapeHtml(toneId)}" type="button"`
      + ` title="${escapeHtml(favTitle)}" aria-label="${escapeHtml(favTitle)}"`
      + ` aria-pressed="${favorited ? "true" : "false"}"${favPending ? " disabled" : ""}>`
      + `${favouriteIcon(favorited)}</button>`
    : "";

  return `
    <div class="results-item tone3000-item" data-resource-drag-item="true" data-tone-id="${escapeHtml(toneId)}">
      ${imageMarkup}
      <div class="results-item-main tone3000-item-main">
        <div class="tone3000-item-header">
          <div class="results-item-title tone3000-item-title">${safeTitle}</div>
          ${similarityBadge}
          ${statusBadge}
        </div>
        ${matchedModelLine}
        <div class="results-item-meta tone3000-item-meta">
          <span class="tone3000-meta-chip">${safeGear}</span>
          <span class="tone3000-meta-chip">${safePlatform}</span>
          <span class="tone3000-meta-chip">@${safeCreator}</span>
        </div>
        <div class="tone3000-item-stats">
          <span><strong>${formatTone3000CompactCount(modelCount)}</strong> ${trHtml("tone3000.models")}</span>
          <span><strong>${formatTone3000CompactCount(tone.downloads_count ?? 0)}</strong> ${trHtml("tone3000.downloads")}</span>
        </div>
      </div>
      <div class="results-item-actions tone3000-item-actions">
        ${favButton}
        <button class="tone3000-details-btn" data-tone-id="${escapeHtml(toneId)}" type="button">${trHtml("common.details")}</button>
        <button class="tone3000-import-btn" data-tone-id="${escapeHtml(toneId)}" type="button">${buttonLabel}</button>
      </div>
    </div>
  `;
}

/** The query of a search or favourites request (sort names mapped to the API's own). */
export function buildTone3000SearchParams(
  request: Tone3000ResultsRequest,
  pageSize: number,
  favorites: boolean,
  gear: Tone3000Gear | undefined,
): URLSearchParams {
  const params = new URLSearchParams({
    page: String(request.page),
    page_size: pageSize.toString(),
  });
  if (!favorites) {
    if (request.query) {
      params.set("query", request.query);
    }
    if (request.creator) {
      // Every one of the creator's tones, whatever the category.
      params.set("creators", request.creator);
    } else if (gear) {
      params.set("gear", gear);
    }
    const sortValue = request.sort;
    if (sortValue === "popular") {
      params.set("sort", "downloads-all-time");
    } else if (sortValue === "recent") {
      params.set("sort", "newest");
    } else if (sortValue === "trending") {
      params.set("sort", "trending");
    } else if (sortValue === "name") {
      params.set("sort", "best-match");
    }
  }
  return params;
}

/** A category's platform filter: a tone that names no platform is kept. */
export function filterTone3000TonesByPlatform(tones: Tone3000Tone[], platform: Tone3000Platform | undefined): Tone3000Tone[] {
  if (!platform) {
    return tones;
  }
  return tones.filter((tone) => {
    const tonePlatform = (tone.platform ?? "").toLowerCase();
    const platforms = (tone as { platforms?: string[] }).platforms;
    if (!tonePlatform && !Array.isArray(platforms)) {
      return true;
    }
    if (tonePlatform === platform) {
      return true;
    }
    return Array.isArray(platforms)
      ? platforms.some((value) => value.toLowerCase() === platform)
      : false;
  });
}
