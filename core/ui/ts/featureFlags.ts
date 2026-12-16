import { AppSetting, FEATURE_GROUPS, Features } from "./generated/appConfig.js";
import type { FeatureDefinition, FeatureGroupDefinition, FeatureId } from "./generated/appConfig.js";
import { uiState } from "./state.js";
import { tr } from "./i18n.js";

export const FEATURE_FLAGS_CHANGED_EVENT = "featureFlagsChanged";

export { FEATURE_GROUPS, Features };
export type { FeatureDefinition, FeatureGroupDefinition, FeatureId };

export const FEATURE_DEFINITIONS: readonly FeatureDefinition[] = FEATURE_GROUPS.flatMap((group) => group.features);

const FEATURE_MAP = new Map<FeatureId, FeatureDefinition>(FEATURE_DEFINITIONS.map((feature) => [feature.id, feature]));
const ADVANCED_LIBRARY_FEATURE_IDS: FeatureId[] = [Features.CompositeEffects, Features.BlendTools, Features.EffectLayouts];
const LIBRARY_TAB_FEATURES: FeatureId[] = [Features.Tone3000, Features.ResourceLibrary, ...ADVANCED_LIBRARY_FEATURE_IDS];
const JAM_PANEL_FEATURE_IDS: FeatureId[] = [Features.Jam, Features.RiffLibrary, Features.PracticeTool];

function getFeatureDefinition(featureId: FeatureId): FeatureDefinition {
  const definition = FEATURE_MAP.get(featureId);
  if (!definition) {
    throw new Error(tr("app.unknownFeatureFlag", { featureId }));
  }
  return definition;
}

export function getFeatureSettingKey(featureId: FeatureId): string {
  return getFeatureDefinition(featureId).key;
}

export function isFeatureEnabled(featureId: FeatureId): boolean {
  const definition = getFeatureDefinition(featureId);
  const storedValue = uiState.appSettings?.[definition.key];
  if (typeof storedValue === "boolean") {
    return storedValue;
  }

  if (definition.legacyAdvanced) {
    const legacyValue = uiState.appSettings?.[AppSetting.uiAdvancedOptionsEnabled];
    if (typeof legacyValue === "boolean") {
      return legacyValue;
    }
  }

  return definition.defaultEnabled;
}

export function areAnyFeaturesEnabled(featureIds: readonly FeatureId[]): boolean {
  return featureIds.some((featureId) => isFeatureEnabled(featureId));
}

export function areAdvancedLibraryFeaturesEnabled(): boolean {
  return areAnyFeaturesEnabled(ADVANCED_LIBRARY_FEATURE_IDS);
}

export function isLibraryExperienceEnabled(): boolean {
  return areAnyFeaturesEnabled(LIBRARY_TAB_FEATURES);
}

export function isJamExperienceEnabled(): boolean {
  return areAnyFeaturesEnabled(JAM_PANEL_FEATURE_IDS);
}
