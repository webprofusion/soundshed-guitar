/**
 * Opens the Preset Details modal for a Tone Sharing community preset.
 *
 * Shows whatever metadata the card already has immediately, then fetches the full
 * `/items/:id` record and the preset itself (cached in-memory per itemId) so the
 * modal renders the real signal chain with our standard signal-path renderer. The
 * models and IRs an archive carries are not fetched: drawing the chain needs only
 * their names, which the preset has.
 */

import { selectScene } from "../bridge.js";
import { isDemoAudioPlaying, stopDemoAudio } from "../demoAudio.js";
import { showNotification } from "../notifications.js";
import {
  getActiveDetailsRequestVersion,
  getActiveDetailsSceneId,
  openPresetDetailsView,
  type PresetDetailsBadge,
  type PresetDetailsCreator,
  type PresetDetailsLoadedGraph,
  type PresetDetailsMetaItem,
} from "../presets/detailsModal.js";
import { uiState } from "../state.js";
import type { Preset } from "../types.js";
import { apiFetch, toneSharingFetch } from "./api.js";
import { downloadAsset } from "./assets.js";
import { setUploadStatus } from "./dom.js";
import {
  formatCompactMetric,
  getToneSharingDisplayTags,
  resolveCreatorAvatarUrl,
  resolveCreatorProfileHandle,
  resolveToneSharingDownloadCount,
} from "./format.js";
import { buildInstalledToneSharingLookup } from "./presetLinks.js";
import { clearPreviewPreset, previewPreset } from "./preview.js";
import { copyToneSharingShareLink } from "./shareLinks.js";
import { browseCollections, previewState, toneSharingState } from "./state.js";
import type { ToneSharingItem } from "./types.js";
import { tr } from "../i18n.js";

type ArchiveResourceEntry = {
  id?: string;
  name?: string;
  fileName?: string;
  type?: string;
  source?: { name?: string };
};

type ArchiveBlendEntry = {
  id?: string;
  name?: string;
};

type ArchiveRoot = {
  preset?: Preset;
  presets?: Preset[];
  resources?: ArchiveResourceEntry[];
  blends?: ArchiveBlendEntry[];
  remoteResources?: Array<{ id?: string; name?: string; title?: string }>;
};

const parsedArchiveCache = new Map<string, PresetDetailsLoadedGraph>();

function findCachedItem(itemId: string): ToneSharingItem | null {
  return browseCollections.items.find((entry) => entry.id === itemId)
    ?? toneSharingState.myItems.find((entry) => entry.id === itemId)
    ?? null;
}

function parseArchiveRoot(root: ArchiveRoot): PresetDetailsLoadedGraph {
  const preset = root.preset ?? (Array.isArray(root.presets) ? root.presets[0] : undefined);
  if (!preset) {
    throw new Error(tr("toneSharing.presetArchiveDidNotContain"));
  }

  const resourceNameById = new Map<string, string>();
  const bundledResourceIds = new Set<string>();
  if (Array.isArray(root.resources)) {
    root.resources.forEach((entry) => {
      if (!entry?.id) {
        return;
      }
      bundledResourceIds.add(entry.id);
      const label = entry.name?.trim() || entry.source?.name?.trim() || entry.fileName?.trim() || "";
      if (label) {
        resourceNameById.set(entry.id, label);
      }
    });
  }

  const remoteResourceNames = new Map<string, string>();
  if (Array.isArray(root.remoteResources)) {
    root.remoteResources.forEach((entry) => {
      if (!entry?.id) {
        return;
      }
      const label = entry.name?.trim() || entry.title?.trim() || "";
      if (label) {
        remoteResourceNames.set(entry.id, label);
        if (!resourceNameById.has(entry.id)) {
          resourceNameById.set(entry.id, label);
        }
      }
    });
  }

  const blendNameById = new Map<string, string>();
  if (Array.isArray(root.blends)) {
    root.blends.forEach((entry) => {
      if (entry?.id && entry.name?.trim()) {
        blendNameById.set(entry.id, entry.name.trim());
      }
    });
  }

  return {
    preset,
    bundledResourceIds,
    remoteResourceNames,
    resolveResourceName: (_type, id) => resourceNameById.get(id),
    resolveBlendName: (id) => blendNameById.get(id),
  };
}

async function fetchAndParseCommunityArchive(itemId: string): Promise<PresetDetailsLoadedGraph> {
  const cached = parsedArchiveCache.get(itemId);
  if (cached) {
    return cached;
  }

  const path = `/items/${encodeURIComponent(itemId)}`;
  let response = await toneSharingFetch(`${path}/preset`);
  if (!response.ok) {
    // A service that cannot give the preset alone: the whole archive.
    response = await toneSharingFetch(`${path}/download`);
  }
  if (!response.ok) {
    throw new Error(tr("toneSharing.failedToFetchPreset", { status: response.status }));
  }

  const buffer = await response.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  let root: ArchiveRoot;

  if (bytes.length >= 4 && bytes[0] === 0x50 && bytes[1] === 0x4b) {
    const zipLib = window.JSZip;
    if (!zipLib) {
      throw new Error(tr("presets.archiveLibraryNotAvailable"));
    }
    const zip = await zipLib.loadAsync(buffer);
    const entry = zip.file("preset.json") ?? zip.file("presets.json");
    if (!entry) {
      throw new Error(tr("toneSharing.archiveDoesNotContainPreset"));
    }
    root = JSON.parse(await entry.async("text")) as ArchiveRoot;
  } else {
    const parsed = JSON.parse(new TextDecoder().decode(bytes)) as Record<string, unknown>;
    root = (parsed.preset || parsed.presets ? parsed : { preset: parsed }) as ArchiveRoot;
  }

  const loaded = parseArchiveRoot(root);
  parsedArchiveCache.set(itemId, loaded);
  return loaded;
}

function buildCommunityBadges(item: Partial<ToneSharingItem>, isInstalled: boolean): PresetDetailsBadge[] {
  const badges: PresetDetailsBadge[] = [{ label: tr("common.communityPreset") }];
  if (item.featured) {
    badges.push({ label: tr("common.featured"), variant: "featured" });
  }
  if (isInstalled) {
    badges.push({ label: tr("common.installed"), variant: "installed" });
  }
  const typeLabel = item.type?.trim();
  if (typeLabel && typeLabel.toLowerCase() !== "preset") {
    badges.push({ label: typeLabel, variant: "category" });
  }
  const status = item.moderationStatus?.trim().toLowerCase();
  if (status && status !== "published" && status !== "approved") {
    badges.push({ label: status });
  }
  return badges;
}

function buildCommunityCreator(item: Partial<ToneSharingItem>): PresetDetailsCreator | null {
  const record = item as Record<string, unknown>;
  const displayName = typeof item.creatorDisplayName === "string" ? item.creatorDisplayName.trim() : "";
  const handle = resolveCreatorProfileHandle(record);
  const avatarUrl = resolveCreatorAvatarUrl(record);
  const bio = typeof item.creatorBio === "string" ? item.creatorBio.trim() : "";
  if (!displayName && !handle && !avatarUrl && !bio) {
    return null;
  }
  return { displayName, handle, avatarUrl, bio };
}

function buildCommunityMeta(item: Partial<ToneSharingItem>): PresetDetailsMetaItem[] {
  const meta: PresetDetailsMetaItem[] = [];
  const downloads = resolveToneSharingDownloadCount(item as Record<string, unknown>);
  if (typeof downloads === "number") {
    meta.push({ label: tr("common.downloads2"), value: formatCompactMetric(downloads) });
  }
  if (typeof item.averageRating === "number" && Number.isFinite(item.averageRating)) {
    const votes = typeof item.ratingCount === "number" ? ` (${formatCompactMetric(item.ratingCount)})` : "";
    meta.push({ label: tr("common.rating"), value: `${item.averageRating.toFixed(1)} / 5${votes}` });
  }
  if (typeof item.favoriteCount === "number" && item.favoriteCount > 0) {
    meta.push({ label: tr("common.favourites"), value: formatCompactMetric(item.favoriteCount) });
  }
  return meta;
}

function syncDetailsPreviewButton(button: HTMLButtonElement | null, active: boolean): void {
  if (!button) {
    return;
  }
  button.classList.toggle("is-active", active);
  button.setAttribute("aria-pressed", active ? "true" : "false");
  button.textContent = active ? tr("common.previewingStop") : tr("common.preview");
  button.title = active
    ? tr("toneSharing.currentlyPreviewingClickToStop")
    : tr("toneSharing.temporarilyLoadThisPresetWithout");
}

function openWithItemData(
  itemId: string,
  item: Partial<ToneSharingItem>,
  loadPreset: () => Promise<PresetDetailsLoadedGraph>,
  preservedSceneId?: string | null,
): void {
  const installed = buildInstalledToneSharingLookup().itemIds.has(itemId);
  const isPreviewing = previewState.itemId === itemId;
  const title = item.title?.trim() || tr("common.communityPreset");

  openPresetDetailsView({
    accentKey: itemId,
    title,
    badges: buildCommunityBadges(item, installed),
    description: item.description,
    tags: getToneSharingDisplayTags(item.tags),
    creator: buildCommunityCreator(item),
    moderationNote: item.moderationNote?.notes ?? null,
    metaItems: buildCommunityMeta(item),
    showMissingBadges: false,
    loadPreset,
    initialSceneId: preservedSceneId ?? (isPreviewing ? uiState.activePresetSceneId : null),
    onSceneSelected: (sceneId) => {
      if (previewState.itemId === itemId) {
        selectScene(sceneId);
      }
    },
    ensurePresetActiveForAudition: async (sceneId) => {
      let startedPreview = false;
      if (previewState.itemId !== itemId) {
        const applied = await previewPreset(itemId, title);
        if (!applied) {
          return false;
        }
        startedPreview = true;
        const previewBtn = document.querySelector<HTMLButtonElement>('#preset-details-footer-actions [data-details-action="preview"]');
        syncDetailsPreviewButton(previewBtn, true);
        setUploadStatus(tr("toneSharing.presetPreviewAppliedNotInstalled"));
      }
      if (sceneId && (startedPreview || sceneId !== uiState.activePresetSceneId)) {
        selectScene(sceneId);
      }
      return true;
    },
    headerActions: [
      {
        id: "share",
        label: tr("common.share"),
        title: tr("toneSharing.copyShareLink"),
        onClick: async () => {
          try {
            const link = await copyToneSharingShareLink({ kind: "item", id: itemId });
            setUploadStatus(tr("toneSharing.shareLinkCopiedToClipboard"));
            showNotification(tr("toneSharing.shareLinkCopied"), link);
          } catch (error) {
            setUploadStatus(tr("toneSharing.shareFailed", { message: (error as Error).message }));
          }
        },
      },
    ],
    actions: [
      {
        id: "preview",
        label: isPreviewing ? tr("common.previewingStop") : tr("common.preview"),
        title: isPreviewing
          ? tr("toneSharing.currentlyPreviewingClickToStop")
          : tr("toneSharing.temporarilyLoadThisPresetWithout"),
        active: isPreviewing,
        onClick: async (button) => {
          if (previewState.itemId === itemId) {
            button.disabled = true;
            try {
              if (isDemoAudioPlaying()) {
                stopDemoAudio();
              }
              await clearPreviewPreset();
              syncDetailsPreviewButton(button, false);
              setUploadStatus(tr("toneSharing.presetPreviewStopped"));
            } finally {
              button.disabled = false;
            }
            return;
          }

          button.disabled = true;
          button.textContent = tr("common.previewing2");
          try {
            const applied = await previewPreset(itemId, title);
            if (!applied) {
              syncDetailsPreviewButton(button, previewState.itemId === itemId);
              return;
            }
            const selectedSceneId = getActiveDetailsSceneId();
            if (selectedSceneId) {
              selectScene(selectedSceneId);
            }
            syncDetailsPreviewButton(button, true);
            setUploadStatus(tr("toneSharing.presetPreviewAppliedNotInstalled"));
          } catch (error) {
            syncDetailsPreviewButton(button, false);
            setUploadStatus(tr("toneSharing.previewFailed", { message: (error as Error).message }));
          } finally {
            button.disabled = false;
          }
        },
      },
      {
        id: "download",
        label: installed ? tr("common.installed") : tr("common.download"),
        primary: true,
        disabled: installed,
        onClick: async (button) => {
          button.disabled = true;
          button.textContent = tr("common.downloading");
          try {
            await downloadAsset("item", itemId);
            button.textContent = tr("common.installed");
          } catch (error) {
            button.disabled = false;
            button.textContent = tr("common.download");
            setUploadStatus(tr("common.downloadFailed2", { status: (error as Error).message }));
          }
        },
      },
    ],
  });
}

let activeCommunityViewVersion = 0;

/**
 * Opens the Preset Details modal for a community preset.
 */
export async function viewCommunityPreset(
  itemId: string,
  initialItem?: Partial<ToneSharingItem>,
): Promise<void> {
  const version = ++activeCommunityViewVersion;
  const seed: Partial<ToneSharingItem> = {
    ...(findCachedItem(itemId) ?? {}),
    ...(initialItem ?? {}),
    id: itemId,
  };

  // Start fetching the full item metadata and archive in parallel.
  const archivePromise = fetchAndParseCommunityArchive(itemId);
  const metaPromise = apiFetch<{ item: ToneSharingItem }>(`/items/${encodeURIComponent(itemId)}`)
    .then((result) => result.item)
    .catch(() => null);

  openWithItemData(itemId, seed, () => archivePromise);
  const detailsVersion = getActiveDetailsRequestVersion();

  // If the full API record adds richer info (e.g. creator bio or full stats),
  // refresh the open modal without fetching the preset again.
  const freshItem = await metaPromise;
  const modal = document.getElementById("preset-details-modal");
  if (
    freshItem
    && version === activeCommunityViewVersion
    && getActiveDetailsRequestVersion() === detailsVersion
    && modal
    && modal.style.display === "flex"
  ) {
    openWithItemData(itemId, freshItem, () => archivePromise, getActiveDetailsSceneId());
  }
}

export function clearCommunityArchiveDetailCache(): void {
  parsedArchiveCache.clear();
}
