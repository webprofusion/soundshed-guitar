/**
 * Pure model helpers for the consolidated Effect Resource Picker's Library + Folders view.
 * Shares the Models & IRs grammar (model.ts, data.ts, view.ts) scoped to one slot's resourceType.
 */

import { getAppSetting } from "../appSettingsStore.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { deduplicateResourcesByHashAndPath, resolveResourceIdAlias } from "../resourceDedup.js";
import { uiState } from "../state.js";
import {
  buildKindOptionsFromCounts, kindName, sameCategory, type KindOption, type ModelsSource,
} from "../tonesPanel/models/model.js";
import type { RailModel } from "../tonesPanel/models/view.js";
import { readSavedLibraryFilters } from "../tonesPanel/savedFilters.js";
import { findResourceById } from "../utils.js";
import { getFolderRoots } from "./folderRoots.js";
import { resolveLibraryCategoryFromHint } from "./helpers.js";
import { aggregatedFacets, localIndexStatus } from "./localIndexStore.js";
import { RESOURCE_FAVORITES_SETTING } from "./settings.js";
import { slotLibraryCategoryHint } from "./slot.js";
import type { ResourceBrowserOptions, ResourceType } from "./types.js";
import { tr } from "../i18n.js";

/** Aggregated Kind/Category options for one resourceType across Library + Folders. */
export function pickerKindOptions(resourceType: ResourceType): KindOption[] {
  return buildKindOptionsFromCounts(aggregatedFacets().categories, true, resourceType);
}

/** Aggregated Tags for one resourceType across Library + Folders. */
export function pickerTagCounts(resourceType: ResourceType): Array<{ tag: string; count: number }> {
  const facets = aggregatedFacets();
  return resourceType === "ir" ? facets.irTagCounts : facets.namTagCounts;
}

/** What the Kind/Category button says in a single-type picker. */
export function pickerCategoryLabel(category: string): string {
  return !category || category === "all" ? tr("library.allCategories") : kindName(category);
}

/** Saved filters from Models & IRs that apply to this slot's resourceType. */
export function pickerSavedFilterNames(resourceType: ResourceType): string[] {
  return readSavedLibraryFilters()
    .filter((saved) => saved.type === "all" || saved.type === resourceType)
    .map((saved) => saved.name);
}

/** Deduplicated total across Library + Indexed Folders for one resourceType. */
export function pickerAllCount(resourceType: ResourceType): number {
  let total = 0;
  for (const entry of aggregatedFacets().categories) {
    if (entry.resourceType === resourceType && entry.count > 0) total += entry.count;
  }
  return total;
}

/** Rail description scoped to one slot's resourceType (All + Library + Folders). */
export function pickerRailModel(
  resourceType: ResourceType,
  active: ModelsSource,
  offlineFolders: ReadonlySet<string>,
  canAddFile = false,
): RailModel {
  const libraryOn = isFeatureEnabled(Features.ResourceLibrary);
  const rawFavs = getAppSetting(RESOURCE_FAVORITES_SETTING);
  const favourites = new Set(Array.isArray(rawFavs) ? rawFavs.filter((v): v is string => typeof v === "string") : []);
  let libraryCount = 0;
  let favouriteCount = 0;
  if (libraryOn) {
    const deduped = deduplicateResourcesByHashAndPath(uiState.resourceLibrary[resourceType] ?? []).deduped;
    libraryCount = deduped.length;
    for (const resource of deduped) {
      const contentHash = (resource.metadata?.contentHash ?? "").trim();
      if (favourites.has(resource.id) || (contentHash && favourites.has(`idx:${contentHash}`))) favouriteCount += 1;
    }
  }
  const totalEntries = localIndexStatus().stats?.totalEntries;
  const indexCount = typeof totalEntries === "number" ? totalEntries : null;
  return {
    library: libraryOn,
    canAddFile: libraryOn && canAddFile,
    allCount: libraryOn ? pickerAllCount(resourceType) : null,
    libraryCount,
    favouriteCount,
    savedFilters: pickerSavedFilterNames(resourceType),
    indexCount,
    folders: getFolderRoots().map((root) => ({
      id: root.id,
      label: root.label,
      path: root.path,
      offline: offlineFolders.has(root.id),
    })),
    active,
  };
}

/**
 * Resolves the initial category filter when opening a slot picker:
 * - Pre-selects the slot's category hint (e.g. Pedals for Neural FX, Reverbs for IR Reverb)
 *   if that category exists in the aggregated set, otherwise opens on `"all"`.
 * - If the slot already has a selected resource in a different category, switches to that
 *   resource's category (or `"all"` if absent) so the loaded item stays visible.
 */
export function resolveInitialSlotCategory(
  options: ResourceBrowserOptions,
  selectedResourceId: string,
  kindOptions: KindOption[],
): string {
  const availableCategories = kindOptions.map((o) => o.category).filter((c) => c && c !== "all");
  const categoryHint = slotLibraryCategoryHint(options);
  let resolved = "all";
  if (categoryHint) {
    const match = resolveLibraryCategoryFromHint(categoryHint, availableCategories);
    resolved = match ?? "all";
  }

  if (selectedResourceId) {
    const resources = uiState.resourceLibrary[options.resourceType] ?? [];
    const dedup = deduplicateResourcesByHashAndPath(resources, { preferredResourceIds: [selectedResourceId] });
    const canonicalId = resolveResourceIdAlias(selectedResourceId, dedup.aliasById);
    const chosen = findResourceById(dedup.deduped, canonicalId) ?? findResourceById(resources, selectedResourceId);
    const chosenCat = (chosen?.category ?? "").trim();
    if (chosenCat && resolved !== "all" && !sameCategory(resolved, chosenCat)) {
      const matchOption = availableCategories.find((cat) => sameCategory(cat, chosenCat));
      resolved = matchOption ?? "all";
    }
  }
  return resolved;
}
