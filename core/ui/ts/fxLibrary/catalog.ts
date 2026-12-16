/**
 * What the FX library offers: the registry's effects, blends, custom effects and composites,
 * each as an FxLibraryItem, and the categories they fall in. The docked library and the
 * chooser a + in the chain opens both list these (fxBrowser.ts renders them).
 */

import { EffectTypeRegistry, type EffectTypeInfo } from "../presetV2.js";
import { EffectGuids } from "../effectGuids.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { uiState } from "../state.js";
import { BLEND_CATEGORIES, CATEGORIES, CATEGORY_ORDER, DEFAULT_BLEND_CATEGORY } from "../generated/effectPresentation.js";
import { getCompositeEffectEntries, getCompositeLibrary } from "../compositeEffects.js";
import { getActivePresetForRender } from "../state.js";
import { getCustomEffectLibrary } from "../customEffects.js";
import { tr, trText } from "../i18n.js";

/** Which library entry: its effect type, and the blend or custom effect it carries. */
export type FxItemIdentity = { effectType: string; blendId?: string; customEffectId?: string };

// Category display metadata — id → { name, color }, in the FX library's order. It comes from
// core/ui/data/effect-presentation.json, which Soundshed Nano Q reads too; the actual
// category list is derived at render time from what the effect registry contains.
export const CATEGORY_METADATA: Record<string, { name: string; color: string }> = Object.fromEntries(
  CATEGORY_ORDER.map((id) => [id, { name: trText(CATEGORIES[id].name), color: CATEGORIES[id].color }]),
);

export type FxLibraryItem = EffectTypeInfo & {
  blendId?: string;
  blendCategory?: string;
  compositeId?: string;
  compositeCategory?: string;
  customEffectId?: string;
  moduleResourceType?: string;
  moduleResourceId?: string;
  defaultParams?: Record<string, number>;
  description?: string;
};

export type FxPointerDragPayload = {
  effectType: string;
  blendId?: string;
  blendName?: string;
  blendCategory?: string;
  customEffect?: {
    customEffectId: string;
    name: string;
    category: string;
    moduleResourceType: string;
    moduleResourceId: string;
    defaultParams: Record<string, number>;
  };
};

export function isSameFxItem(a: FxItemIdentity, b: FxItemIdentity): boolean {
  return EffectTypeRegistry.resolve(a.effectType) === EffectTypeRegistry.resolve(b.effectType)
    && (a.blendId ?? "") === (b.blendId ?? "")
    && (a.customEffectId ?? "") === (b.customEffectId ?? "");
}

export function fxItemIdentity(item: FxLibraryItem): FxItemIdentity {
  return { effectType: item.type, blendId: item.blendId, customEffectId: item.customEffectId };
}

export function fxPayloadIdentity(payload: FxPointerDragPayload): FxItemIdentity {
  return { effectType: payload.effectType, blendId: payload.blendId, customEffectId: payload.customEffect?.customEffectId };
}

export function getCatalogEffects(options?: { excludeTypes?: string[] }): EffectTypeInfo[] {
  const excludedTypes = new Set([EffectGuids.kMixer, ...(options?.excludeTypes ?? [])]);
  const experimentalEffectTypes = new Set<string>([EffectGuids.kTransposeStft, EffectGuids.kTransposeHybrid, EffectGuids.kEqPitchTracking]);
  return EffectTypeRegistry.getAll().filter((effect) => {
    const resolvedType = EffectTypeRegistry.resolve(effect.type);
    if (effect.catalogHidden) return false;
    if (effect.type.startsWith("composite:")) return false;
    if (resolvedType === EffectGuids.kAmpNamBlend) return false;
    if (resolvedType === EffectGuids.kWasmHost && !isFeatureEnabled(Features.CustomEffects)) return false;
    if (experimentalEffectTypes.has(resolvedType) && !isFeatureEnabled(Features.ExperimentalEffects)) return false;
    return !excludedTypes.has(resolvedType);
  });
}

export function getOrderedFxCategories(items: Array<{ category: string }>): string[] {
  const categoriesWithContent = [...new Set(items.map((item) => item.category).filter(Boolean))];
  const label = (id: string): string => CATEGORY_METADATA[id]?.name ?? id;
  return categoriesWithContent.sort(
    (a, b) => label(a).localeCompare(label(b), undefined, { numeric: true, sensitivity: "base" })
      || a.localeCompare(b),
  );
}

/** Every entry, in the order the library lists them: effects, blends, custom effects, composites. */
export function getFxLibraryItems(options?: { excludeTypes?: string[] }): FxLibraryItem[] {
  return [
    ...getCatalogEffects(options),
    ...getBlendFxItems(),
    ...getCustomEffectFxItems(),
    ...getCompositeFxItems(),
  ].filter((item) => !(options?.excludeTypes ?? []).includes(item.type));
}

type BlendFxItem = EffectTypeInfo & { blendId: string; blendCategory: string };

function getBlendFxItems(): BlendFxItem[] {
  const blends = uiState.blendLibrary ?? [];

  return blends.map((blend) => {
    const mappedCategory = BLEND_CATEGORIES[blend.category] ?? DEFAULT_BLEND_CATEGORY;
    return {
      type: EffectGuids.kAmpNamBlend,
      displayName: blend.name || tr("common.customBlend"),
      category: mappedCategory,
      requiresResource: true,
      resourceType: "nam",
      parameters: EffectTypeRegistry.get(EffectGuids.kAmpNamBlend)?.parameters ?? [],
      blendId: blend.id,
      blendCategory: blend.category,
    };
  });
}

type CustomEffectFxItem = EffectTypeInfo & {
  customEffectId: string;
  moduleResourceType: string;
  moduleResourceId: string;
  defaultParams?: Record<string, number>;
};

function getCustomEffectFxItems(): CustomEffectFxItem[] {
  if (!isFeatureEnabled(Features.CustomEffects)) {
    return [];
  }
  const wasmInfo = EffectTypeRegistry.get(EffectGuids.kWasmHost);
  return getCustomEffectLibrary().map((entry) => ({
    type: EffectGuids.kWasmHost,
    displayName: entry.name || tr("common.customEffect"),
    category: entry.category || "utility",
    description: entry.description ?? "",
    thumbnailDataUrl: entry.thumbnailDataUrl,
    requiresResource: false,
    parameters: wasmInfo?.parameters ?? [],
    customEffectId: entry.id,
    moduleResourceType: entry.moduleResourceType,
    moduleResourceId: entry.moduleResourceId,
    defaultParams: entry.defaultParams,
  }));
}

type CompositeFxItem = EffectTypeInfo & { compositeId: string; compositeCategory: string; description: string };

function compositeDependsOn(compositeId: string, targetId: string, visited = new Set<string>()): boolean {
  if (compositeId === targetId) return true;
  if (visited.has(compositeId)) return false;
  visited.add(compositeId);
  const def = getCompositeLibrary().find((d) => d.id === compositeId);
  if (!def) return false;
  for (const node of def.innerGraph.nodes) {
    if (node.type.startsWith("composite:")) {
      const childId = node.type.slice("composite:".length);
      if (compositeDependsOn(childId, targetId, visited)) return true;
    }
  }
  return false;
}

function getCompositeFxItems(): CompositeFxItem[] {
  const active = getActivePresetForRender();
  const editingId = active?.composite ? active.id : "";
  const seen = new Set<string>();
  const raw: Array<{ type: string; displayName: string; category: string; description: string }> = [];

  for (const entry of getCompositeEffectEntries()) {
    seen.add(entry.type);
    raw.push(entry);
  }
  for (const effect of EffectTypeRegistry.getAll()) {
    if (effect.type.startsWith("composite:") && !seen.has(effect.type) && !effect.catalogHidden) {
      seen.add(effect.type);
      raw.push({
        type: effect.type,
        displayName: effect.displayName,
        category: effect.category || "channel",
        description: "",
      });
    }
  }

  return raw
    .filter((entry) => {
      if (!editingId) return true;
      const candidateId = entry.type.replace("composite:", "");
      return !compositeDependsOn(candidateId, editingId);
    })
    .map((entry) => ({
      type: entry.type,
      displayName: entry.displayName,
      category: "composite",
      compositeCategory: entry.category || "channel",
      requiresResource: false,
      parameters: [],
      compositeId: entry.type.replace("composite:", ""),
      description: entry.description,
    }));
}
