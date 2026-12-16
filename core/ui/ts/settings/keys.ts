/**
 * App-setting keys, and the bounds every numeric setting is clamped to.
 *
 * The bounds live next to the keys rather than next to the control that shows
 * them, because refreshing the panel and binding the control both have to agree
 * on them.
 */

export const API_KEY_SETTING = AppSetting.tone3000ApiKey;

export const TONE3000_USE_SOUNDSHED_API_SETTING = AppSetting.tone3000UseSoundshedToneSearchApi;

export const USER_INPUT_CALIBRATION_PROFILES_SETTING = AppSetting.audioUserInputCalibrationProfiles;

export const USER_INPUT_CALIBRATION_ACTIVE_PROFILE_SETTING = AppSetting.audioUserInputCalibrationActiveProfileId;

export const USER_INPUT_CALIBRATION_TARGET_PEAK_DBFS = -12.0;

export const USER_INPUT_CALIBRATION_NONE_VALUE = "__none__";

export const FACTORY_ARCHIVE_LOADING_SETTING = AppSetting.factoryPresetsArchiveLoadingEnabled;

/** Preset collection exports carry the user's effect presets: how factory ones are authored. */
export const FACTORY_ARCHIVE_EXPORT_EFFECT_PRESETS_SETTING = AppSetting.factoryPresetsExportIncludesEffectPresets;

export const DSP_NOMINAL_LEVEL_SETTING = AppSetting.audioDspNominalOperatingLevelDbfs;

export const DSP_PROTECTION_CEILING_SETTING = AppSetting.audioDspOutputProtectionCeilingDbfs;

export const DSP_OUTPUT_LIMITER_SETTING = AppSetting.audioDspOutputLimiterEnabled;

/** Make up the centre pan's 3 dB on a mono output; seeds new plugin instances only. */
export const DSP_MONO_OUTPUT_UNITY_SETTING = AppSetting.audioDspMonoOutputUnity;

export const PRESET_SWITCH_TAIL_SETTING = AppSetting.audioPresetSwitchTailBars;

/** Fast NAM Engine: the fused WaveNet pass where a model's shape allows; absent means on. */
export const NAM_FUSED_ENGINE_SETTING = AppSetting.audioNamFusedEngine;

export const NAM_SLIMMABLE_SIZE_SETTING = AppSetting.audioNamSlimmableSize;

export const NAM_OVERSAMPLING_SETTING = AppSetting.audioNamOversampling;

export const NAM_ANTI_ALIAS_PHASE_SETTING = AppSetting.audioNamAntiAliasPhase;

export const NAM_INTERFACE_CALIBRATION_LEVEL_SETTING = AppSetting.audioNamInterfaceCalibrationLevelDbu;

export const NAM_AUTO_INPUT_CALIBRATION_SETTING = AppSetting.audioNamAutoInputCalibration;

export const DSP_NOMINAL_LEVEL_DEFAULT = AppSettingDefault.audioDspNominalOperatingLevelDbfs;

export const DSP_NOMINAL_LEVEL_MIN = AppSettingRange.audioDspNominalOperatingLevelDbfs.min;

export const DSP_NOMINAL_LEVEL_MAX = AppSettingRange.audioDspNominalOperatingLevelDbfs.max;

export const DSP_PROTECTION_CEILING_DEFAULT = AppSettingDefault.audioDspOutputProtectionCeilingDbfs;

export const DSP_PROTECTION_CEILING_MIN = AppSettingRange.audioDspOutputProtectionCeilingDbfs.min;

export const DSP_PROTECTION_CEILING_MAX = AppSettingRange.audioDspOutputProtectionCeilingDbfs.max;

// Bars of delay/reverb tail carried over a preset switch; 0 is off. The option values are
// the bar count itself, and the engine clamps to the same range.
export const PRESET_SWITCH_TAIL_DEFAULT = AppSettingDefault.audioPresetSwitchTailBars;

export const PRESET_SWITCH_TAIL_MIN = AppSettingRange.audioPresetSwitchTailBars.min;

export const PRESET_SWITCH_TAIL_MAX = AppSettingRange.audioPresetSwitchTailBars.max;

export const NAM_SLIMMABLE_SIZE_DEFAULT = AppSettingDefault.audioNamSlimmableSize;

export const NAM_SLIMMABLE_SIZE_MIN = AppSettingRange.audioNamSlimmableSize.min;

export const NAM_SLIMMABLE_SIZE_MAX = AppSettingRange.audioNamSlimmableSize.max;

// Index into the Off/2x/4x/8x/16x/32x and Minimum Phase/Linear Short/Linear Long
// option lists; the DSP side clamps to the same ranges.
export const NAM_OVERSAMPLING_DEFAULT = AppSettingDefault.audioNamOversampling;

export const NAM_OVERSAMPLING_MIN = AppSettingRange.audioNamOversampling.min;

export const NAM_OVERSAMPLING_MAX = AppSettingRange.audioNamOversampling.max;

export const NAM_ANTI_ALIAS_PHASE_DEFAULT = AppSettingDefault.audioNamAntiAliasPhase;

export const NAM_ANTI_ALIAS_PHASE_MIN = AppSettingRange.audioNamAntiAliasPhase.min;

export const NAM_ANTI_ALIAS_PHASE_MAX = AppSettingRange.audioNamAntiAliasPhase.max;

export const NAM_INTERFACE_CALIBRATION_LEVEL_DEFAULT = AppSettingDefault.audioNamInterfaceCalibrationLevelDbu;

export const NAM_INTERFACE_CALIBRATION_LEVEL_MIN = AppSettingRange.audioNamInterfaceCalibrationLevelDbu.min;

export const NAM_INTERFACE_CALIBRATION_LEVEL_MAX = AppSettingRange.audioNamInterfaceCalibrationLevelDbu.max;

import { SHARED_ZOOM_LEVELS, SHARED_ZOOM_RANGE } from "../generated/uiShared.js";
import { AppSetting, AppSettingDefault, AppSettingRange } from "../generated/appConfig.js";

export const ZOOM_MIN = SHARED_ZOOM_RANGE.min;

export const ZOOM_MAX = SHARED_ZOOM_RANGE.max;

export const ZOOM_DEFAULT = SHARED_ZOOM_RANGE.default;

export const ZOOM_LEVEL_OPTIONS = [...SHARED_ZOOM_LEVELS];

export const UPDATE_CHECK_ENABLED_SETTING = AppSetting.appUpdateCheckEnabled;

/**
 * Active indexing: the standalone app keeps looking over the saved model and IR folders while it
 * runs. Off by default (the engine's kActiveIndexingSettingKey).
 */
export const ACTIVE_INDEXING_SETTING = AppSetting.resourcesFolderBrowserActiveIndexing;

/**
 * Shows the Channels (Follow/Mono) choice in effect panel headers. Off by default, as an advanced
 * control; it only hides the choice, and a node's channel mode still applies while it is off.
 */
export const CHANNEL_MODE_CONTROL_SETTING = AppSetting.audioSignalPathChannelModeControl;
