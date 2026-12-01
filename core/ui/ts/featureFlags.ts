import { uiState } from "./state.js";

export const FEATURE_FLAGS_CHANGED_EVENT = "featureFlagsChanged";

export const Features = {
  Tone3000: "tone3000",
  ResourceLibrary: "resourceLibrary",
  RiffLibrary: "riffLibrary",
  ToneSharing: "toneSharing",
  ToneBuilder: "toneBuilder",
  Jam: "jam",
  PracticeTool: "practiceTool",
  ExperimentalEffects: "experimentalEffects",
  PickupMatch: "pickupMatch",
  CustomEffects: "customEffects",
  MultiRig: "multiRig",
  CompositeEffects: "compositeEffects",
  BlendTools: "blendTools",
  EffectLayout: "effectLayouts",
  ResourceCleanup: "resourceCleanup",
  FactoryPresetPacks: "factoryPresetPacks",
  FactoryPresetArchives: "factoryPresetArchives",
  DebugStateCapture: "debugStateCapture",
  EffectsPerformancePads: "effectsPerformancePads",
  Looper: "looper",
  PracticeStems: "practiceStems",
} as const;

export type FeatureId = typeof Features[keyof typeof Features];

export interface FeatureDefinition {
  id: FeatureId;
  key: string;
  label: string;
  description: string;
  defaultEnabled: boolean;
  legacyAdvanced?: boolean;
}

export interface FeatureGroupDefinition {
  id: "core" | "power";
  title: string;
  description: string;
  featureIds: FeatureId[];
}

const LEGACY_ADVANCED_OPTIONS_SETTING = "ui.advancedOptionsEnabled";

export const FEATURE_DEFINITIONS: FeatureDefinition[] = [
  {
    id: Features.FactoryPresetPacks,
    key: "features.factoryPresetPacks.enabled",
    label: "Factory Preset Packs",
    description: "Shows factory presets in the preset chooser. Switch off to hide them without deleting packs or changing the preset currently playing.",
    defaultEnabled: true,
  },
  {
    id: Features.Tone3000,
    key: "features.tone3000.enabled",
    label: "Tone3000 Integration",
    description: "Shows Tone3000 browsing and account controls.",
    defaultEnabled: true,
  },
  {
    id: Features.ResourceLibrary,
    key: "features.resourceLibrary.enabled",
    label: "Resource Library",
    description: "Shows the local model and IR library management tools.",
    defaultEnabled: true,
  },
  {
    id: Features.RiffLibrary,
    key: "features.riffLibrary.enabled",
    label: "Riff Library",
    description: "Shows riff capture, import, and take management workflows.",
    defaultEnabled: true,
  },
  {
    id: Features.ToneSharing,
    key: "features.toneSharing.enabled",
    label: "Tone Sharing",
    description: "Shows the tone-sharing panel and publishing workflows.",
    defaultEnabled: true,
  },
  {
    id: Features.ToneBuilder,
    key: "features.toneBuilder.enabled",
    label: "AI Tone Builder",
    description: "Adds a Tone Builder button to Tone Sharing: it checks the community presets first, then researches a tone, picks NAM captures and IRs, and builds ready-to-play presets, which are published on Tone Sharing as Soundshed for everyone.",
    defaultEnabled: false,
  },
  {
    id: Features.Jam,
    key: "features.jam.enabled",
    label: "Jam Panel",
    description: "Shows backing-track search and the floating jam player.",
    defaultEnabled: true,
  },
  {
    id: Features.PracticeTool,
    key: "features.practiceTool.enabled",
    label: "Practice Tool",
    description: "Shows the Jam panel's local backing-track player with tempo/pitch control and named loop sections.",
    defaultEnabled: true,
  },
  {
    id: Features.ExperimentalEffects,
    key: "features.experimentalEffects.enabled",
    label: "Experimental Effects",
    description: "Shows experimental work-in-progress effects in the FX library. These effects may change or be removed over time.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.PickupMatch,
    key: "features.pickupMatch.enabled",
    label: "Pickup Match",
    description: "Experimental: makes your guitar's pickup sound like another, a single coil like a humbucker or the other way round, ahead of every preset. Adds a Pickup Match tab to the input meter's flyout (the chevron under the meter). While this is off, Pickup Match is off too.",
    defaultEnabled: false,
  },
  {
    id: Features.CustomEffects,
    key: "features.customEffects.enabled",
    label: "Custom Effects",
    description: "Enables the Custom Effect generator, saved custom-effect entries, and node-level designer actions.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.MultiRig,
    key: "features.multiRig.enabled",
    label: "Multi-Rig Mixer",
    description: "Run two or more presets at once, balance them in the signal path's Mix tab, and save the combination as a Multi-Rig preset. Adds the Add to Mixer action and the Multi-Rig tab in the preset library.",
    defaultEnabled: true,
  },
  {
    id: Features.CompositeEffects,
    key: "features.compositeEffects.enabled",
    label: "Composite Effects",
    description: "Shows composite effect authoring in the Library panel.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.BlendTools,
    key: "features.blendTools.enabled",
    label: "Blend Tools",
    description: "Enables tone-group blend creation and the blend manager.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.EffectLayout,
    key: "features.effectLayouts.enabled",
    label: "Effect Layout Editor",
    description: "Shows custom effect layout editing controls and the layout manager.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.ResourceCleanup,
    key: "features.resourceCleanup.enabled",
    label: "Resource Cleanup Tools",
    description: "Enables bulk cleanup of unused imported NAM and IR resources.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.FactoryPresetArchives,
    key: "features.factoryPresetArchives.enabled",
    label: "Factory Preset Archive Tools",
    description: "Enables factory preset archive authoring controls used during development.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.DebugStateCapture,
    key: "features.debugStateCapture.enabled",
    label: "Capture Debug State",
    description: "Shows a footer action that writes the current UI and backend debug snapshot for agent inspection.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
  {
    id: Features.EffectsPerformancePads,
    key: "features.effectsPerformancePads.enabled",
    label: "Effects Performance Pads",
    description: "Enables experimental Performance Pad assignments for toggling individual effects. These controls may change or be removed over time.",
    defaultEnabled: false,
    legacyAdvanced: true,
  },
];

FEATURE_DEFINITIONS.push({
  id: Features.Looper,
  key: "features.looper.enabled",
  label: "Looper",
  description: "Standalone: a phrase looper docked above the footer. Record a loop, layer overdubs on it, and mix, mute or remove each layer. Each layer keeps the tone it was played with. Adds a Loop button to the footer.",
  defaultEnabled: false,
});

FEATURE_DEFINITIONS.push({
  id: Features.PracticeStems,
  key: "features.practiceStems.enabled",
  label: "Practice Stems & Smart Metronome",
  description: "Experimental: split Practice Tool backing tracks into 6 mixable stems (Drums, Bass, Guitar, Piano, Vocals, Other) using a local neural model (~55 MB one-time download) and sync the app metronome and tempo-aware effects to the track's detected BPM and time signature.",
  defaultEnabled: false,
});

export const FEATURE_GROUPS: FeatureGroupDefinition[] = [
  {
    id: "core",
    title: "Core Features",
    description: "These are the default features enabled in the app which you can optionally switch off.",
    featureIds: [Features.FactoryPresetPacks, Features.Tone3000, Features.ResourceLibrary, Features.RiffLibrary, Features.ToneSharing, Features.Jam, Features.PracticeTool, Features.MultiRig],
  },
  {
    id: "power",
    title: "Power Features",
    description: "These features are optional and may be under development or designed for advanced users.",
    featureIds: [Features.ToneBuilder, Features.ExperimentalEffects, Features.PickupMatch, Features.CustomEffects, Features.CompositeEffects, Features.BlendTools, Features.EffectLayout, Features.ResourceCleanup, Features.FactoryPresetArchives, Features.DebugStateCapture, Features.EffectsPerformancePads, Features.Looper, Features.PracticeStems],
  },
];

const FEATURE_MAP = new Map<FeatureId, FeatureDefinition>(FEATURE_DEFINITIONS.map((feature) => [feature.id, feature]));
const ADVANCED_LIBRARY_FEATURE_IDS: FeatureId[] = [Features.CompositeEffects, Features.BlendTools, Features.EffectLayout];
const LIBRARY_TAB_FEATURES: FeatureId[] = [Features.Tone3000, Features.ResourceLibrary, ...ADVANCED_LIBRARY_FEATURE_IDS];
const JAM_PANEL_FEATURE_IDS: FeatureId[] = [Features.Jam, Features.RiffLibrary, Features.PracticeTool];

function getFeatureDefinition(featureId: FeatureId): FeatureDefinition {
  const definition = FEATURE_MAP.get(featureId);
  if (!definition) {
    throw new Error(`Unknown feature flag: ${featureId}`);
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
    const legacyValue = uiState.appSettings?.[LEGACY_ADVANCED_OPTIONS_SETTING];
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
