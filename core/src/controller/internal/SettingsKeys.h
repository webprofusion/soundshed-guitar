#pragma once

/**
 * SettingsKeys.h — Canonical names for entries in the app settings document.
 *
 * A settings key is a contract with a file already on the user's disk: the
 * writer and every reader must spell it identically, and a renamed key
 * silently loses the stored value. Declaring them once here is what keeps a
 * key from being typed twice and diverging.
 *
 * Keys owned by a single feature live with that feature instead — see
 * MetronomeSupport.h, RiffSupport.h and PresetArchiveSupport.h.
 */

namespace guitarfx::controller_detail
{
// ── Jam panel ───────────────────────────────────────────────────────
// Its bundled value is in the generated BundledApiKeys.h.
inline constexpr const char* kJamYouTubeApiKeySettingKey = "jam.youtubeApiKey";

// ── Tone3000 ────────────────────────────────────────────────────────
// Public Tone3000 requests route through the Soundshed proxy. User-scoped features (Favorites,
// profile) use OAuth 2.0 + PKCE tokens stored as account settings (see IsAccountSettingKey).
inline constexpr const char* kTone3000UseSoundshedApiSettingKey = "tone3000.useSoundshedToneSearchApi";
inline constexpr const char* kTone3000OAuthAccessTokenSettingKey = "tone3000.oauthAccessToken";
inline constexpr const char* kTone3000OAuthRefreshTokenSettingKey = "tone3000.oauthRefreshToken";
inline constexpr const char* kTone3000OAuthExpiresAtSettingKey = "tone3000.oauthExpiresAt";
inline constexpr const char* kTone3000OAuthUsernameSettingKey = "tone3000.oauthUsername";
// Bundled from GUITARFX_TONE3000_PUBLISHABLE_KEY (BundledApiKeys.h); may also be overridden in
// settings during local development.
inline constexpr const char* kTone3000OAuthClientIdSettingKey = "tone3000.oauthClientId";

// ── DSP levels ──────────────────────────────────────────────────────
inline constexpr const char* kNominalOperatingLevelSettingKey = "audio.dsp.nominalOperatingLevelDbfs";
inline constexpr const char* kOutputProtectionCeilingSettingKey = "audio.dsp.outputProtectionCeilingDbfs";
// The output limiter's on/off. It aims at the ceiling above, which is why it lives here
// rather than in the global FX blob — that blob is the pre/post chains, and the limiter is
// an output-stage scalar. Default off, as it has been since the mixer switch existed.
inline constexpr const char* kOutputLimiterEnabledSettingKey = "audio.dsp.outputLimiterEnabled";
// Make up the centre pan's 3 dB on a mono output (MultiPresetMixer::SetMonoOutputUnity). The
// standalone follows it; in a plugin it only seeds a new instance, which then keeps its own
// value in the project, so turning it on never changes the level of a project already saved.
// Default off.
inline constexpr const char* kMonoOutputUnitySettingKey = "audio.dsp.monoOutputUnity";
inline constexpr const char* kGlobalFxSettingsKey = "globalFx.settings";

// ── Preset switching ────────────────────────────────────────────────
// How much of the outgoing preset's delay/reverb is allowed to ring on over a preset or
// scene switch, in bars of the current tempo and meter. Bars rather than seconds because
// what a player wants is for the tail to die out over the phrase, not over a fixed stretch
// of clock time. 0 turns the spill off and restores the plain declick crossfade.
inline constexpr const char* kPresetSwitchTailBarsSettingKey = "audio.presetSwitch.tailBars";
inline constexpr int kPresetSwitchTailBarsDefault = 2;
inline constexpr int kPresetSwitchTailBarsMin = 0;
inline constexpr int kPresetSwitchTailBarsMax = 4;

// ── Multi-core processing ───────────────────────────────────────────
// Whether this instance spreads its DSP over helper threads (the mixer's preset workers, a
// graph's parallel levels and the stereo lanes of NAM and IR nodes). Two keys because the store
// is shared and the defaults differ: on for the standalone, off in a plugin, where the DAW
// already spreads its tracks over its own audio threads and our helpers compete with them.
// Every plugin instance reads the plugin key. Absent means the default.
inline constexpr const char* kMultiCoreStandaloneSettingKey = "audio.processing.multiCore.standalone";
inline constexpr const char* kMultiCorePluginSettingKey = "audio.processing.multiCore.plugin";
inline constexpr bool kMultiCoreStandaloneDefault = true;
inline constexpr bool kMultiCorePluginDefault = false;

// ── Library indexing ────────────────────────────────────────────────
// "Active indexing": whether the standalone keeps looking over the saved model and IR folders
// while it runs (LocalFolderIndexer::SetActiveRefresh), or only scans them at startup, when the
// folder list changes and when asked. A plugin never scans, whatever this says. Absent means off.
inline constexpr const char* kLocalFolderRootsSettingKey = "resources.folderBrowser.roots";
inline constexpr const char* kActiveIndexingSettingKey = "resources.folderBrowser.activeIndexing";
inline constexpr bool kActiveIndexingDefault = false;

// ── NAM engine ──────────────────────────────────────────────────────
// "Fast NAM Engine": whether NAM models run on the fused WaveNet pass where their shape allows
// (dsp/nam/FusedWaveNet.h), or always on the NAM core. One key for the standalone and plugins:
// the engine is process-wide (nammodelcache::SetFusedEngineSettingEnabled), so every instance in a
// DAW shares it anyway. GUITARFX_NAM_ENGINE=core outranks it. Absent means on.
inline constexpr const char* kNamFusedEngineSettingKey = "audio.nam.fusedEngine";
inline constexpr bool kNamFusedEngineDefault = true;

// ── Custom Effects ──────────────────────────────────────────────────
// Whether WASM Custom Effects may load at all (WasmEffect::SetHostingEnabled). A module is code,
// so this is the engine's gate, not just the UI's: off, no module is compiled or run whatever a
// preset or project asks for. The feature flag's key, with the UI's fallback to the legacy
// "advanced options" switch (featureFlags.ts); both absent means off. Neither is taken from a
// DAW project, which could otherwise switch code on for whoever opens it.
inline constexpr const char* kCustomEffectsFeatureSettingKey = "features.customEffects.enabled";
inline constexpr const char* kLegacyAdvancedOptionsSettingKey = "ui.advancedOptionsEnabled";

// ── NAM quality ─────────────────────────────────────────────────────
// Each setting has a matching per-node config key: the app-wide setting is
// pushed down onto every NAM node, and a node may then carry its own value.
inline constexpr const char* kNamSlimmableSizeSettingKey = "audio.nam.slimmableSize";
inline constexpr const char* kNamSlimmableNodeConfigKey = "slimmableSize";
inline constexpr const char* kNamOversamplingSettingKey = "audio.nam.oversampling";
inline constexpr const char* kNamOversamplingNodeConfigKey = "oversampling";
inline constexpr const char* kNamAntiAliasPhaseSettingKey = "audio.nam.antiAliasPhase";
inline constexpr const char* kNamAntiAliasPhaseNodeConfigKey = "antiAliasPhase";

// ── MIDI controller ─────────────────────────────────────────────────
// Whether the active preset's name is sent to the MIDI controller's display as SysEx
// (see ControllerDisplayFeed). Absent means on.
inline constexpr const char* kControllerDisplayPresetNameSettingKey = "midi.controllerDisplay.presetName";
// Whether a bank or setlist slot picked in the app is sent to the MIDI output as Bank Select and
// Program Change (see SetlistMidiOut). Absent means off. The channel is 1..16, absent 1; the
// bank select mode is "msbLsb" (absent), "msb", "lsb" or "none".
inline constexpr const char* kSetlistMidiOutEnabledSettingKey = "midi.setlistOut.enabled";
inline constexpr const char* kSetlistMidiOutChannelSettingKey = "midi.setlistOut.channel";
inline constexpr const char* kSetlistMidiOutBankSelectSettingKey = "midi.setlistOut.bankSelect";

// ── Input calibration ───────────────────────────────────────────────
inline constexpr const char* kNamInterfaceCalibrationLevelDbuSettingKey = "audio.nam.interfaceCalibrationLevelDbu";
inline constexpr double kNamInterfaceCalibrationLevelDbuDefault = 12.0;
inline constexpr double kNamInterfaceCalibrationLevelDbuMin = 0.0;
inline constexpr double kNamInterfaceCalibrationLevelDbuMax = 24.0;
inline constexpr const char* kNamAutoInputCalibrationSettingKey = "audio.nam.autoInputCalibration";
inline constexpr const char* kUserInputCalibrationProfilesSettingKey = "audio.userInputCalibration.profiles";
inline constexpr const char* kUserInputCalibrationActiveProfileIdSettingKey =
    "audio.userInputCalibration.activeProfileId";

// Superseded by the profile keys above; still read when migrating a settings file.
inline constexpr const char* kLegacyInterfaceCalibrationEnabledSettingKey = "audio.interfaceCalibration.enabled";
inline constexpr const char* kLegacyInterfaceCalibrationReferenceDbuSettingKey =
    "audio.interfaceCalibration.referenceDbu";
} // namespace guitarfx::controller_detail
