#pragma once

#include "config/AppConfig.generated.h"

/**
 * SettingsKeys.h — Canonical names for entries in the app settings document.
 *
 * A settings key is a contract with a file already on the user's disk: the
 * writer and every reader must spell it identically, and a renamed key
 * silently loses the stored value. Their spellings, defaults and ranges are in
 * core/ui/data/app-settings.json, which the UIs share; this is the engine's
 * name for each, with what it means here.
 *
 * Keys owned by a single feature live with that feature instead — see
 * MetronomeSupport.h, RiffSupport.h and PresetArchiveSupport.h.
 */

namespace guitarfx::controller_detail
{
// ── Jam panel ───────────────────────────────────────────────────────
// Its bundled value is in the generated BundledApiKeys.h.
inline constexpr const char* kJamYouTubeApiKeySettingKey = settings::kJamYoutubeApiKey;

// ── Tone3000 ────────────────────────────────────────────────────────
// Public Tone3000 requests route through the Soundshed proxy. User-scoped features (Favorites,
// profile) use OAuth 2.0 + PKCE tokens stored as account settings (see IsAccountSettingKey).
inline constexpr const char* kTone3000UseSoundshedApiSettingKey = settings::kTone3000UseSoundshedToneSearchApi;
inline constexpr const char* kTone3000OAuthAccessTokenSettingKey = settings::kTone3000OauthAccessToken;
inline constexpr const char* kTone3000OAuthRefreshTokenSettingKey = settings::kTone3000OauthRefreshToken;
inline constexpr const char* kTone3000OAuthExpiresAtSettingKey = settings::kTone3000OauthExpiresAt;
inline constexpr const char* kTone3000OAuthUsernameSettingKey = settings::kTone3000OauthUsername;
// Bundled from GUITARFX_TONE3000_PUBLISHABLE_KEY (BundledApiKeys.h); may also be overridden in
// settings during local development.
inline constexpr const char* kTone3000OAuthClientIdSettingKey = settings::kTone3000OauthClientId;

// ── DSP levels ──────────────────────────────────────────────────────
inline constexpr const char* kNominalOperatingLevelSettingKey = settings::kAudioDspNominalOperatingLevelDbfs;
inline constexpr const char* kOutputProtectionCeilingSettingKey = settings::kAudioDspOutputProtectionCeilingDbfs;
// The output limiter's on/off. It aims at the ceiling above, which is why it lives here
// rather than in the global FX blob — that blob is the pre/post chains, and the limiter is
// an output-stage scalar. Default off, as it has been since the mixer switch existed.
inline constexpr const char* kOutputLimiterEnabledSettingKey = settings::kAudioDspOutputLimiterEnabled;
// Make up the centre pan's 3 dB on a mono output (MultiPresetMixer::SetMonoOutputUnity). The
// standalone follows it; in a plugin it only seeds a new instance, which then keeps its own
// value in the project, so turning it on never changes the level of a project already saved.
// Default off.
inline constexpr const char* kMonoOutputUnitySettingKey = settings::kAudioDspMonoOutputUnity;
inline constexpr const char* kGlobalFxSettingsKey = settings::kGlobalFxSettings;

// ── Preset switching ────────────────────────────────────────────────
// How much of the outgoing preset's delay/reverb is allowed to ring on over a preset or
// scene switch, in bars of the current tempo and meter. Bars rather than seconds because
// what a player wants is for the tail to die out over the phrase, not over a fixed stretch
// of clock time. 0 turns the spill off and restores the plain declick crossfade.
inline constexpr const char* kPresetSwitchTailBarsSettingKey = settings::kAudioPresetSwitchTailBars;
inline constexpr int kPresetSwitchTailBarsDefault = settings::kAudioPresetSwitchTailBarsDefault;
inline constexpr int kPresetSwitchTailBarsMin = settings::kAudioPresetSwitchTailBarsMin;
inline constexpr int kPresetSwitchTailBarsMax = settings::kAudioPresetSwitchTailBarsMax;

// ── Multi-core processing ───────────────────────────────────────────
// Whether this instance spreads its DSP over helper threads (the mixer's preset workers, a
// graph's parallel levels and the stereo lanes of NAM and IR nodes). Two keys because the store
// is shared and the defaults differ: on for the standalone, off in a plugin, where the DAW
// already spreads its tracks over its own audio threads and our helpers compete with them.
// Every plugin instance reads the plugin key. Absent means the default.
inline constexpr const char* kMultiCoreStandaloneSettingKey = settings::kAudioProcessingMultiCoreStandalone;
inline constexpr const char* kMultiCorePluginSettingKey = settings::kAudioProcessingMultiCorePlugin;
inline constexpr bool kMultiCoreStandaloneDefault = settings::kAudioProcessingMultiCoreStandaloneDefault;
inline constexpr bool kMultiCorePluginDefault = settings::kAudioProcessingMultiCorePluginDefault;

// ── Library indexing ────────────────────────────────────────────────
// "Active indexing": whether the standalone keeps looking over the saved model and IR folders
// while it runs (LocalFolderIndexer::SetActiveRefresh), or only scans them at startup, when the
// folder list changes and when asked. A plugin never scans, whatever this says. Absent means off.
inline constexpr const char* kLocalFolderRootsSettingKey = settings::kResourcesFolderBrowserRoots;
inline constexpr const char* kActiveIndexingSettingKey = settings::kResourcesFolderBrowserActiveIndexing;
inline constexpr bool kActiveIndexingDefault = settings::kResourcesFolderBrowserActiveIndexingDefault;

// ── NAM engine ──────────────────────────────────────────────────────
// "Fast NAM Engine": whether NAM models run on the fused WaveNet pass where their shape allows
// (dsp/nam/FusedWaveNet.h), or always on the NAM core. One key for the standalone and plugins:
// the engine is process-wide (nammodelcache::SetFusedEngineSettingEnabled), so every instance in a
// DAW shares it anyway. GUITARFX_NAM_ENGINE=core outranks it. Absent means on.
inline constexpr const char* kNamFusedEngineSettingKey = settings::kAudioNamFusedEngine;
inline constexpr bool kNamFusedEngineDefault = settings::kAudioNamFusedEngineDefault;

// ── Custom Effects ──────────────────────────────────────────────────
// Whether WASM Custom Effects may load at all (WasmEffect::SetHostingEnabled). A module is code,
// so this is the engine's gate, not just the UI's: off, no module is compiled or run whatever a
// preset or project asks for. The feature flag's key, with the UI's fallback to the legacy
// "advanced options" switch (featureFlags.ts); both absent means off. Neither is taken from a
// DAW project, which could otherwise switch code on for whoever opens it.
inline constexpr const char* kCustomEffectsFeatureSettingKey = settings::kFeaturesCustomEffectsEnabled;
inline constexpr const char* kLegacyAdvancedOptionsSettingKey = settings::kUiAdvancedOptionsEnabled;

// ── NAM quality ─────────────────────────────────────────────────────
// Each setting has a matching per-node config key: the app-wide setting is
// pushed down onto every NAM node, and a node may then carry its own value.
inline constexpr const char* kNamSlimmableSizeSettingKey = settings::kAudioNamSlimmableSize;
inline constexpr const char* kNamSlimmableNodeConfigKey = "slimmableSize";
inline constexpr const char* kNamOversamplingSettingKey = settings::kAudioNamOversampling;
inline constexpr const char* kNamOversamplingNodeConfigKey = "oversampling";
inline constexpr const char* kNamAntiAliasPhaseSettingKey = settings::kAudioNamAntiAliasPhase;
inline constexpr const char* kNamAntiAliasPhaseNodeConfigKey = "antiAliasPhase";

// ── MIDI controller ─────────────────────────────────────────────────
// Whether the active preset's name is sent to the MIDI controller's display as SysEx
// (see ControllerDisplayFeed). Absent means on.
inline constexpr const char* kControllerDisplayPresetNameSettingKey = settings::kMidiControllerDisplayPresetName;
// Whether a bank or setlist slot picked in the app is sent to the MIDI output as Bank Select and
// Program Change (see SetlistMidiOut). Absent means off. The channel is 1..16, absent 1; the
// bank select mode is "msbLsb" (absent), "msb", "lsb" or "none".
inline constexpr const char* kSetlistMidiOutEnabledSettingKey = settings::kMidiSetlistOutEnabled;
inline constexpr const char* kSetlistMidiOutChannelSettingKey = settings::kMidiSetlistOutChannel;
inline constexpr const char* kSetlistMidiOutBankSelectSettingKey = settings::kMidiSetlistOutBankSelect;

// ── Input calibration ───────────────────────────────────────────────
inline constexpr const char* kNamInterfaceCalibrationLevelDbuSettingKey =
    settings::kAudioNamInterfaceCalibrationLevelDbu;
inline constexpr double kNamInterfaceCalibrationLevelDbuDefault =
    settings::kAudioNamInterfaceCalibrationLevelDbuDefault;
inline constexpr double kNamInterfaceCalibrationLevelDbuMin = settings::kAudioNamInterfaceCalibrationLevelDbuMin;
inline constexpr double kNamInterfaceCalibrationLevelDbuMax = settings::kAudioNamInterfaceCalibrationLevelDbuMax;
inline constexpr const char* kNamAutoInputCalibrationSettingKey = settings::kAudioNamAutoInputCalibration;
inline constexpr const char* kUserInputCalibrationProfilesSettingKey = settings::kAudioUserInputCalibrationProfiles;
inline constexpr const char* kUserInputCalibrationActiveProfileIdSettingKey =
    settings::kAudioUserInputCalibrationActiveProfileId;

// Superseded by the profile keys above; still read when migrating a settings file.
inline constexpr const char* kLegacyInterfaceCalibrationEnabledSettingKey = settings::kAudioInterfaceCalibrationEnabled;
inline constexpr const char* kLegacyInterfaceCalibrationReferenceDbuSettingKey =
    settings::kAudioInterfaceCalibrationReferenceDbu;
} // namespace guitarfx::controller_detail
