/**
 * Markup for the Tone3000 tab's rows: a tone's one line of metadata, one of its
 * models, and its Details section.
 *
 * Free functions taking everything they draw from, like folderRows.ts: the tab
 * owns the state (what is expanded, what is previewing) and these only draw it.
 */

import { getPlaySvg, getStopSvg } from "../iconAssets.js";
import type { Tone3000Model, Tone3000Tone } from "../tone3000ApiTypes.js";
import { escapeHtml } from "../utils.js";
import { DOUBLE_CLICK_SELECTS_ATTR } from "./helpers.js";
import { tr, trHtml } from "../i18n.js";

/**
 * Who made the tone, how many models it has and how popular it is. A search is
 * already narrowed to one kind of gear, so the gear only shows for favourites.
 * Empty parts are left out so the stylesheet's separators never double up.
 */
export function renderToneMetaParts(tone: Tone3000Tone, modelCount: number | null | undefined, showGear: boolean): string {
  const username = tone.user?.username ?? "";
  return [
    showGear ? tone.gear ?? "" : "",
    username ? tr("common.by", { author: username }) : "",
    modelCount != null ? tr("library.modelCount", { count: modelCount }) : "",
    tone.downloads_count != null ? tr("common.downloads", { count: tone.downloads_count.toLocaleString() }) : "",
    tone.platform ?? "",
  ]
    .filter((part) => part.trim())
    .map((part) => `<span>${escapeHtml(part)}</span>`)
    .join("");
}

export interface ToneModelRowState {
  isPreviewing: boolean;
  isLoadingPreview: boolean;
  isImported: boolean;
  /** A preview plays through the node, so a browser opened without one can only select. */
  canPreview: boolean;
  /** Offer a "Find similar" Tone2Vec action (A2 NAM models only). */
  canFindSimilar?: boolean;
  /** Optional match badge label (e.g. "91% match") for Tone2Vec results. */
  similarityLabel?: string;
}

export function formatTone3000Architecture(version: string | null | undefined): string {
  const trimmed = version?.trim() ?? "";
  if (!trimmed) {
    return "";
  }
  if (trimmed.toLowerCase() === "custom") {
    return tr("common.custom");
  }
  return trimmed.startsWith("A") || trimmed.startsWith("a") ? trimmed.toUpperCase() : `A${trimmed}`;
}

export function renderToneModelRow(tone: Tone3000Tone, model: Tone3000Model, state: ToneModelRowState): string {
  const { isPreviewing, isLoadingPreview, isImported, canPreview, canFindSimilar, similarityLabel } = state;
  // A loading preview button stays enabled (aria-disabled only): a disabled one
  // swallows the second click of a double click, and with it the dblclick.
  const rowClass = isPreviewing
    ? "resource-browser-model is-previewing"
    : isLoadingPreview
      ? "resource-browser-model is-preview-loading"
      : "resource-browser-model";
  const previewIcon = isPreviewing
    ? getStopSvg()
    : isLoadingPreview
      ? `<span class="resource-browser-preview-spinner" aria-hidden="true"></span>`
      : getPlaySvg();
  const previewTitle = isPreviewing ? trHtml("common.stopPreview") : isLoadingPreview ? trHtml("tone3000.loadingPreview") : trHtml("tone3000.previewInTheEffect");
  const toneId = escapeHtml(String(tone.id));
  const modelId = escapeHtml(String(model.id));
  const modelUrl = escapeHtml(model.model_url);
  const archLabel = formatTone3000Architecture(model.architecture_version);
  const archBadge = archLabel ? `<span class="resource-browser-model-arch">${escapeHtml(archLabel)}</span>` : "";
  const simBadge = similarityLabel ? `<span class="resource-browser-model-similarity">${escapeHtml(similarityLabel)}</span>` : "";
  const importedBadge = isImported ? `<span class="resource-browser-model-imported" title="${trHtml("tone3000.alreadyInYourLibrary")}">${trHtml("common.inLibrary")}</span>` : "";
  const similarBtn = canFindSimilar
    ? `<button class="resource-browser-model-similar" type="button" data-tone-id="${toneId}" data-model-id="${modelId}" title="${trHtml("tone3000.findSimilarA2CapturesUsing")}">${trHtml("tone3000.similar")}</button>`
    : "";

  // Only some rows have Similar and In library, so they come before the architecture: what
  // follows it is the same width in every row, and the A1 and A2 badges line up.
  return `
    <div class="${rowClass}${isImported ? " is-imported" : ""}" data-model-id="${modelId}">
      <span class="resource-browser-model-name">${escapeHtml(model.name)}</span>
      ${simBadge}
      <div class="resource-browser-model-actions">
        ${similarBtn}
        ${importedBadge}
        ${archBadge}
        <button class="resource-browser-model-preview" type="button" ${DOUBLE_CLICK_SELECTS_ATTR}
                data-tone-id="${toneId}" data-model-id="${modelId}" data-model-url="${modelUrl}"
                title="${previewTitle}" aria-label="${previewTitle}"
                ${isLoadingPreview ? `aria-disabled="true"` : ""}
                ${canPreview ? "" : "hidden"}>
          ${previewIcon}
        </button>
        <button class="resource-browser-model-select" type="button" ${DOUBLE_CLICK_SELECTS_ATTR}
                data-tone-id="${toneId}" data-model-id="${modelId}" data-model-url="${modelUrl}"
                data-model-name="${escapeHtml(model.name)}"
                title="${trHtml("tone3000.importItAndUseIt")}">
          ${trHtml("common.select2")}
        </button>
      </div>
    </div>
  `;
}

export function renderToneDetails(tone: Tone3000Tone): string {
  const description = tone.description?.trim() || tr("common.noDescriptionProvided");
  const tags = Array.isArray(tone.tags)
    ? tone.tags.map((tag) => tag?.name?.trim()).filter((name): name is string => Boolean(name))
    : [];
  const infoRows = [
    [tr("common.gear"), tone.gear ?? tr("common.unknown")],
    [tr("library.platform"), tone.platform ?? tr("common.unknown")],
    [tr("common.models"), String(tone.models_count ?? 0)],
    [tr("common.downloads2"), (tone.downloads_count ?? 0).toLocaleString()],
    [tr("common.author"), tone.user?.username ?? tr("common.unknown")],
  ];

  return `
    <div class="resource-browser-tone-details-panel">
      <div class="resource-browser-tone-metadata">
        ${infoRows.map(([label, value]) => `
          <span class="resource-browser-tone-metadata-badge">
            <span class="resource-browser-tone-metadata-label">${escapeHtml(label)}</span>
            <span class="resource-browser-tone-metadata-value">${escapeHtml(value)}</span>
          </span>
        `).join("")}
      </div>
      <div class="resource-browser-tone-details-description">${escapeHtml(description)}</div>
      <div class="resource-browser-tone-details-tags">
        ${tags.length
          ? tags.map((tag) => `<span class="resource-browser-tone-details-tag">${escapeHtml(tag)}</span>`).join("")
          : `<span class="resource-browser-tone-details-tag is-empty">${trHtml("common.noTags")}</span>`}
      </div>
    </div>
  `;
}
