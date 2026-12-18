/**
 * Auditioning a community preset over the user's own rig without committing to
 * it: the preset that was loaded first is remembered so it can be put back.
 */

import { postMessage } from "../bridge.js";
import type { IncomingPayload } from "../messages/types.js";
import { showNotification } from "../notifications.js";
import type { ArchivePreview } from "../presets/archiveTypes.js";
import { showConfirm } from "../dialogs.js";
import { setPresetDirty, uiState } from "../state.js";
import { syncFeedPreviewButton } from "./actionButtons.js";
import { toneSharingFetch } from "./api.js";
import { element } from "./dom.js";
import { getToneSharingHostActions } from "./hostActions.js";
import { readDownload } from "./install.js";
import { previewState } from "./state.js";
import { tr } from "../i18n.js";

export function showPreviewIndicator(title: string): void {
  const selector = element<HTMLElement>("preset-selector");
  const indicator = element<HTMLElement>("tone-sharing-preview-indicator");
  const indicatorText = element<HTMLElement>("tone-sharing-preview-text");
  if (selector) selector.style.display = "none";
  if (indicator) indicator.style.display = "flex";
  if (indicatorText) indicatorText.textContent = tr("toneSharing.previewingPreset", { title });
}

export function hidePreviewIndicator(): void {
  const selector = element<HTMLElement>("preset-selector");
  const indicator = element<HTMLElement>("tone-sharing-preview-indicator");
  if (selector) selector.style.display = "";
  if (indicator) indicator.style.display = "none";
}

/**
 * Bumped by every preview and clear: a preview still loading when the next request comes
 * drops out at its next await, so it cannot apply itself over a clear or a later preview.
 */
let previewRequestId = 0;

/** The title of the preview before the current one, which plays on if the current one fails. */
let earlierPreviewTitle: string | null = null;

function clearDetailsModalPreviewButton(): void {
  const btn = document.querySelector<HTMLButtonElement>('#preset-details-footer-actions [data-details-action="preview"]');
  if (btn) {
    btn.classList.remove("is-active");
    btn.setAttribute("aria-pressed", "false");
    btn.textContent = tr("common.preview");
    btn.title = tr("toneSharing.temporarilyLoadThisPresetWithout");
  }
}

export async function clearPreviewPreset(): Promise<void> {
  previewRequestId += 1;
  const feedEl = element<HTMLElement>("tone-sharing-feed");
  if (previewState.itemId) {
    const card = feedEl?.querySelector(`.tone-sharing-card-item[data-id="${CSS.escape(previewState.itemId)}"]`) as HTMLElement | null;
    if (card) {
      syncFeedPreviewButton(card, false);
    }
  }
  clearDetailsModalPreviewButton();
  previewState.itemId = null;
  previewState.title = null;
  hidePreviewIndicator();
  if (previewState.priorPresetId) {
    const priorPreset = uiState.presetCache.get(previewState.priorPresetId);
    if (priorPreset) {
      postMessage({ type: "loadPreset", preset: priorPreset, presetId: priorPreset.id });
    } else {
      // Not cached (only presets opened this session are): the engine loads it by id.
      postMessage({ type: "loadPreset", presetId: previewState.priorPresetId });
    }
    previewState.priorPresetId = null;
  }
}

/**
 * Loads a Tone Sharing item into the engine to audition it, without saving it.
 *
 * The engine reads the download and plays it ("previewPresetArchive"), writing nothing: no preset,
 * blend or resource. Its own models and IRs play from the library where it holds the same bytes,
 * else from a temp folder of the preview's own. The Tone3000 models it names but does not carry
 * are fetched here first, when the library lacks them, by their Tone3000 tone and model ids: the
 * archive's own model URL is never followed, so it cannot choose where the Tone3000 token goes.
 * One that cannot be had leaves its slot empty for the preview.
 */
export async function previewPreset(itemId: string, itemTitle: string): Promise<boolean> {
  // The first preview replaces the preset being played, and stopping it reloads that preset's
  // saved copy, so unsaved edits would go either way: ask first, as loading from the library does.
  if (!previewState.itemId && uiState.presetDirty && uiState.activePresetId) {
    const discard = await showConfirm(tr("common.discardUnsavedChanges"), tr("common.unsavedChanges"));
    if (!discard) {
      return false;
    }
    setPresetDirty(false);
  }
  const requestId = ++previewRequestId;
  // Save original preset ID so we can restore it later (only on first preview)
  if (!previewState.itemId) {
    previewState.priorPresetId = uiState.activePresetId ?? null;
  }

  const response = await toneSharingFetch(`/items/${itemId}/download`);
  if (requestId !== previewRequestId) {
    return false;
  }
  if (!response.ok) {
    throw new Error(tr("toneSharing.previewDownloadFailed", { status: response.status }));
  }

  const archive = await readDownload({ title: itemTitle, data: await response.arrayBuffer(), itemId });
  if (requestId !== previewRequestId) {
    return false;
  }

  const preview: ArchivePreview = { resources: [], unavailable: [] };
  await getToneSharingHostActions().prepareArchiveRemoteResourcesForPreview(archive.remoteRefs, new Map(), preview);
  if (requestId !== previewRequestId) {
    return false;
  }

  postMessage({
    type: "previewPresetArchive",
    requestId: previewMessageId(requestId),
    itemId,
    presetId: `preview-${itemId}`,
    title: itemTitle,
    data: archive.base64,
    fetchedResources: preview.resources,
  });
  if (preview.unavailable.length > 0) {
    showNotification(
      tr("toneSharing.previewIsMissingModels"),
      tr("toneSharing.couldNotBeLoadedSo", { unavailable: preview.unavailable.join(", "), count: preview.unavailable.length }),
    );
  }

  // Update DOM to reflect new preview state without a full re-fetch
  const feedEl = element<HTMLElement>("tone-sharing-feed");
  if (previewState.itemId && previewState.itemId !== itemId) {
    const prevCard = feedEl?.querySelector(`.tone-sharing-card-item[data-id="${CSS.escape(previewState.itemId)}"]`) as HTMLElement | null;
    if (prevCard) {
      syncFeedPreviewButton(prevCard, false);
    }
  }

  if (previewState.itemId && previewState.itemId !== itemId) {
    // Kept for the indicator should this preview fail while the earlier one plays on.
    earlierPreviewTitle = previewState.title;
  }
  previewState.itemId = itemId;
  previewState.title = itemTitle;

  const newCard = feedEl?.querySelector(`.tone-sharing-card-item[data-id="${CSS.escape(itemId)}"]`) as HTMLElement | null;
  if (newCard) {
    syncFeedPreviewButton(newCard, true);
  }

  showPreviewIndicator(itemTitle);
  return true;
}

function previewMessageId(requestId: number): string {
  return `tone-preview-${requestId}`;
}

/** The engine played the preview ("presetArchivePreviewed"): its presetLoaded has shown it already. */
export function onPresetArchivePreviewed(_payload: IncomingPayload): void {
  // Nothing more to do: the indicator went up with the request, and the engine's presetLoaded
  // brought the preset in. The models it plays without were named when they could not be fetched.
}

/**
 * The engine could not read the download ("presetArchivePreviewFailed"; its error is shown as a
 * notification already). Nothing was loaded, so the engine still plays what it played before the
 * request: the user's own preset, or an earlier preview, whose indicator and way back are kept.
 */
export function onPresetArchivePreviewFailed(payload: IncomingPayload): void {
  if (payload.requestId !== previewMessageId(previewRequestId)) {
    return;
  }
  const feedEl = element<HTMLElement>("tone-sharing-feed");
  if (previewState.itemId) {
    const card = feedEl?.querySelector(`.tone-sharing-card-item[data-id="${CSS.escape(previewState.itemId)}"]`) as HTMLElement | null;
    if (card) {
      syncFeedPreviewButton(card, false);
    }
  }
  clearDetailsModalPreviewButton();
  const stillPreviewing = (uiState.activePresetId ?? "").startsWith(PREVIEW_PRESET_PREFIX);
  const playingItemId = stillPreviewing ? uiState.activePresetId!.slice(PREVIEW_PRESET_PREFIX.length) : "";
  if (stillPreviewing && playingItemId && previewState.priorPresetId !== null) {
    // An earlier preview is still playing: show it again, and keep the way back to the user's preset.
    previewState.itemId = playingItemId;
    const card = feedEl?.querySelector(`.tone-sharing-card-item[data-id="${CSS.escape(playingItemId)}"]`) as HTMLElement | null;
    if (card) {
      syncFeedPreviewButton(card, true);
    }
    previewState.title = earlierPreviewTitle ?? playingItemId;
    showPreviewIndicator(previewState.title);
    return;
  }
  previewState.itemId = null;
  previewState.title = null;
  previewState.priorPresetId = null;
  hidePreviewIndicator();
}

/** The id the engine plays a preview under: "preview-<item id>" (`PluginControllerTonePreview.cpp`). */
const PREVIEW_PRESET_PREFIX = "preview-";

/**
 * A preset that is not a preview has loaded (the library, a pad, MIDI, a setlist): the preview has
 * ended, so its indicator comes down, and its way back is forgotten so a later × cannot reload the
 * preset from before the preview over the one just chosen.
 */
export function onPresetLoadedDuringPreview(presetId: string): void {
  if (!previewState.itemId || presetId.startsWith(PREVIEW_PRESET_PREFIX)) {
    return;
  }
  previewRequestId += 1;
  const card = element<HTMLElement>("tone-sharing-feed")?.querySelector(
    `.tone-sharing-card-item[data-id="${CSS.escape(previewState.itemId)}"]`,
  ) as HTMLElement | null;
  if (card) {
    syncFeedPreviewButton(card, false);
  }
  clearDetailsModalPreviewButton();
  previewState.itemId = null;
  previewState.title = null;
  previewState.priorPresetId = null;
  hidePreviewIndicator();
}
