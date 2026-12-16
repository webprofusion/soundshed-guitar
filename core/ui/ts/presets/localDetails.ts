/**
 * Opens the Preset Details modal for a local preset from the user's library.
 *
 * Kept separate from detailsModal.ts so the generic modal stays free of
 * preset-library / tone-sharing dependencies and has no import cycles.
 */

import { selectScene } from "../bridge.js";
import { uiState } from "../state.js";
import type { Preset } from "../types.js";
import {
  closePresetDetailsModal,
  getActiveDetailsSceneId,
  openPresetDetailsView,
  type PresetDetailsBadge,
  type PresetDetailsCreator,
  type PresetDetailsMetaItem,
} from "./detailsModal.js";
import { getPresetRating, isPresetFavorite, toggleFavoritePreset } from "./favorites.js";
import { requestPresetFromBackend } from "./fetch.js";
import { getPresetFolderPath } from "./folders.js";
import { applyPresetFromLibrary } from "./load.js";
import { tr } from "../i18n.js";

function isFactoryPreset(preset: Preset): boolean {
  return Boolean((preset as { isFactory?: boolean; source?: string }).isFactory
    || (preset as { source?: string }).source === "factory");
}

/**
 * Opens the Preset Details modal for a local preset from the user's library.
 */
export function openLocalPresetDetails(presetId: string): void {
  const cached = uiState.presetCache.get(presetId) ?? null;
  const listed = uiState.presets.find((entry) => entry.id === presetId) ?? null;
  const preset = cached ?? listed;
  if (!preset) {
    return;
  }

  const isActive = preset.id === uiState.activePresetId;
  const folderPath = getPresetFolderPath(preset.id);
  const rating = getPresetRating(preset.id);
  const favorite = isPresetFavorite(preset.id);
  const factory = isFactoryPreset(preset);
  const origin = preset.toneSharingOrigin;

  const badges: PresetDetailsBadge[] = [
    { label: factory ? tr("presets.factoryPreset") : tr("presets.localPreset") },
  ];
  if (preset.category?.trim()) {
    badges.push({ label: preset.category.trim(), variant: "category" });
  }
  if (preset.composite) {
    badges.push({ label: tr("common.composite3") });
  }

  const metaItems: PresetDetailsMetaItem[] = [];
  if (folderPath) {
    metaItems.push({ label: tr("common.folder"), value: folderPath });
  }
  if (rating !== null) {
    metaItems.push({ label: tr("common.rating"), value: `${"★".repeat(rating)}${"☆".repeat(5 - rating)} (${rating}/5)` });
  }
  if (favorite) {
    metaItems.push({ label: tr("common.favourite"), value: tr("presets.yes") });
  }
  if (origin?.source === "toneSharingApi") {
    metaItems.push({ label: tr("common.source"), value: tr("common.toneSharing") });
  }

  const creator: PresetDetailsCreator | null = origin?.creatorHandle
    ? { handle: origin.creatorHandle }
    : null;

  const hasGraph = Boolean(preset.graph?.nodes?.length || preset.scenes?.length);

  openPresetDetailsView({
    accentKey: preset.id,
    title: preset.name?.trim() || tr("common.untitledPreset"),
    badges,
    description: preset.description,
    tags: preset.tags ?? [],
    creator,
    metaItems,
    preset: hasGraph ? preset : null,
    loadPreset: hasGraph
      ? undefined
      : async () => {
          const full = await requestPresetFromBackend(preset.id);
          return { preset: full };
        },
    showMissingBadges: true,
    presetIdForLayouts: preset.id,
    initialSceneId: isActive ? uiState.activePresetSceneId : null,
    onSceneSelected: (sceneId) => {
      if (uiState.activePresetId === preset.id) {
        selectScene(sceneId);
      }
    },
    ensurePresetActiveForAudition: async (sceneId) => {
      let justLoaded = false;
      if (uiState.activePresetId !== preset.id) {
        await applyPresetFromLibrary(preset.id);
        justLoaded = true;
        const loadBtn = document.querySelector<HTMLButtonElement>('#preset-details-footer-actions [data-details-action="load"]');
        if (loadBtn) {
          loadBtn.textContent = tr("common.loaded");
          loadBtn.disabled = true;
        }
      }
      if (sceneId && (justLoaded || sceneId !== uiState.activePresetSceneId)) {
        selectScene(sceneId);
      }
    },
    actions: [
      {
        id: "favorite",
        label: favorite ? "♥ Favourited" : "♡ Favourite",
        onClick: (button) => {
          toggleFavoritePreset(preset.id);
          const nextFav = isPresetFavorite(preset.id);
          button.textContent = nextFav ? "♥ Favourited" : "♡ Favourite";
        },
      },
      {
        id: "load",
        label: isActive ? tr("common.loaded") : tr("common.loadPreset"),
        primary: true,
        disabled: isActive,
        onClick: async (button) => {
          const selectedSceneId = getActiveDetailsSceneId();
          button.disabled = true;
          button.textContent = tr("common.loading");
          await applyPresetFromLibrary(preset.id);
          if (selectedSceneId) {
            selectScene(selectedSceneId);
          }
          closePresetDetailsModal();
        },
      },
    ],
  });
}
