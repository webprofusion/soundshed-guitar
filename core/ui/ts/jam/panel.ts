/**
 * Jam panel rendering: the section chrome and the backing-track page.
 *
 * Rendering only — it reads jam state and writes the DOM, but never mutates
 * state or kicks off a search. Section switching and search live in ../jam.ts.
 */

import { renderScaleGuidePanel } from "../scaleGuide/panel.js";
import type { JamState, JamVideoSummary } from "../types.js";
import { escapeHtml } from "../utils.js";
import { renderRiffLibraryPanel } from "../riffLibrary.js";
import { renderPracticeToolPanel } from "../practiceTool.js";
import {
  ensureJamState,
  isBackingTracksFeatureEnabled,
  isFavorite,
  isPracticeToolFeatureEnabled,
  isRiffLibraryFeatureEnabled,
  isScalesFeatureEnabled,
  resolveJamSection,
} from "./state.js";
import { favouriteIcon, uiIcon } from "../uiIcon.js";
import { trHtml } from "../i18n.js";
import { SHARED_JAM_STARTER_SEARCHES } from "../generated/uiShared.js";

/** Before the first search: ready-made ones to press. Nothing is searched for until the player asks. */
function renderStart(): string {
  const words = SHARED_JAM_STARTER_SEARCHES
    .map((words) => `<button class="jam-start-word" type="button" data-jam-query="${escapeHtml(words)}">${escapeHtml(words)}</button>`)
    .join("");
  return `
    <div class="jam-empty-state jam-start">
      <div class="jam-start-title">${trHtml("jam.whatDoYouWantToPlay")}</div>
      <div>${trHtml("jam.typeAnArtistSongKeyOr")}</div>
      <div class="jam-start-words">${words}</div>
    </div>`;
}

/**
 * What is under the search field: the answer to a search while there is one, and otherwise the player's
 * favourites, or ready-made searches until there are any. A search that failed leaves the favourites there.
 */
function renderBackingTracks(jam: JamState): string {
  if (!isBackingTracksFeatureEnabled()) {
    return '<div class="jam-empty-state">' + trHtml("jam.backingTracksAreDisabledIn") + '</div>';
  }
  if (jam.loading) {
    return '<div class="jam-empty-state">' + trHtml("jam.searchingYoutubeForBackingTracks") + '</div>';
  }
  if (jam.results.length > 0) {
    return jam.results.map(renderResultCard).join("");
  }
  const error = jam.error
    ? `<div class="jam-empty-state jam-empty-state-error" role="alert">${escapeHtml(jam.error)}</div>`
    : "";
  if (jam.favorites.length > 0) {
    return `${error}<h3 class="tone-sharing-row-title jam-results-heading">${trHtml("common.favourites")}</h3>${jam.favorites.map(renderResultCard).join("")}`;
  }
  return error || renderStart();
}

function renderResultCard(video: JamVideoSummary): string {
  const favorite = isFavorite(video.videoId);
  const videoId = escapeHtml(video.videoId);
  const title = escapeHtml(video.title);
  const channel = escapeHtml(video.channelTitle);
  const thumbSrc = video.thumbnailUrl ? escapeHtml(video.thumbnailUrl) : "";
  return `
    <article class="jam-result-card" data-video-id="${videoId}">
      <button class="jam-result-art" type="button" data-jam-action="play" data-video-id="${videoId}" aria-label="${trHtml("common.play2", { title })}">
        ${thumbSrc
          ? `<img class="jam-result-thumb" src="${thumbSrc}" alt="" loading="lazy" />`
          : '<div class="jam-result-thumb-fallback"></div>'}
        <span class="jam-result-play-overlay" aria-hidden="true">
          ${uiIcon("ui-play", { size: 20 })}
        </span>
      </button>
      <div class="jam-result-content">
        <div class="jam-result-title">${title}</div>
        <div class="jam-result-meta">
          <span class="jam-meta-chip">${channel}</span>
        </div>
      </div>
      <div class="jam-result-actions">
        <button class="jam-favorite-toggle${favorite ? " is-active" : ""}" type="button" data-jam-action="favorite" data-video-id="${videoId}" aria-pressed="${favorite ? "true" : "false"}" aria-label="${favorite ? trHtml("common.removeFromFavourites") : trHtml("common.addToFavourites")}" title="${favorite ? trHtml("common.removeFromFavourites") : trHtml("common.addToFavourites")}">${favouriteIcon(favorite, 15)}</button>
      </div>
    </article>
  `;
}

export function renderJamPanel(): void {
  const jam = ensureJamState();
  const resolvedSection = resolveJamSection(jam.activeSection);
  const resultsHost = document.getElementById("jam-results");
  const searchInput = document.getElementById("jam-search-input") as HTMLInputElement | null;
  const scalesSectionButton = document.getElementById("jam-section-scales");
  const riffsSectionButton = document.getElementById("jam-section-riffs");
  const practiceToolSectionButton = document.getElementById("jam-section-practice-tool");
  const backingTracksSectionButton = document.getElementById("jam-section-backing-tracks");
  const backingTracksPanel = document.getElementById("jam-section-panel-backing-tracks");
  const scalesPanel = document.getElementById("jam-section-panel-scales");
  const riffsPanel = document.getElementById("jam-section-panel-riffs");
  const practiceToolPanel = document.getElementById("jam-section-panel-practice-tool");

  if (!resultsHost) {
    return;
  }

  jam.activeSection = resolvedSection;

  const backingTracksEnabled = isBackingTracksFeatureEnabled();
  const scalesEnabled = isScalesFeatureEnabled();
  const riffLibraryEnabled = isRiffLibraryFeatureEnabled();
  const practiceToolEnabled = isPracticeToolFeatureEnabled();

  if (searchInput && searchInput.value !== jam.query) {
    searchInput.value = jam.query;
  }

  scalesSectionButton?.toggleAttribute("hidden", !scalesEnabled);
  riffsSectionButton?.toggleAttribute("hidden", !riffLibraryEnabled);
  practiceToolSectionButton?.toggleAttribute("hidden", !practiceToolEnabled);
  backingTracksSectionButton?.toggleAttribute("hidden", !backingTracksEnabled);
  document.getElementById("jam-backing-tracks-hint")?.toggleAttribute("hidden", resolvedSection !== "backingTracks" || !backingTracksEnabled);

  scalesSectionButton?.classList.toggle("active", resolvedSection === "scales");
  riffsSectionButton?.classList.toggle("active", resolvedSection === "riffs");
  practiceToolSectionButton?.classList.toggle("active", resolvedSection === "practiceTool");
  backingTracksSectionButton?.classList.toggle("active", resolvedSection === "backingTracks");

  backingTracksPanel?.classList.toggle("active", resolvedSection === "backingTracks" && backingTracksEnabled);
  backingTracksPanel?.toggleAttribute("hidden", resolvedSection !== "backingTracks" || !backingTracksEnabled);
  scalesPanel?.classList.toggle("active", resolvedSection === "scales" && scalesEnabled);
  scalesPanel?.toggleAttribute("hidden", resolvedSection !== "scales" || !scalesEnabled);
  riffsPanel?.classList.toggle("active", resolvedSection === "riffs" && riffLibraryEnabled);
  riffsPanel?.toggleAttribute("hidden", resolvedSection !== "riffs" || !riffLibraryEnabled);
  practiceToolPanel?.classList.toggle("active", resolvedSection === "practiceTool" && practiceToolEnabled);
  practiceToolPanel?.toggleAttribute("hidden", resolvedSection !== "practiceTool" || !practiceToolEnabled);

  if (resolvedSection === "riffs") {
    renderRiffLibraryPanel();
    return;
  }

  if (resolvedSection === "practiceTool") {
    renderPracticeToolPanel();
    return;
  }

  if (resolvedSection === "scales") {
    renderScaleGuidePanel();
    return;
  }

  resultsHost.innerHTML = renderBackingTracks(jam);
}
