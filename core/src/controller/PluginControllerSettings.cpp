/**
 * PluginControllerSettings.cpp - Loading, applying and persisting app settings.
 *
 * ApplySettingsToRuntime is the one definition of "apply the settings", shared
 * by startup, host-state restore and shared-settings reload. Keeping three
 * hand-maintained lists in step is what previously let restored values be
 * merged but never applied.
 */

#include "PluginController.h"

#include "BundledApiKeys.h" // generated at configure time
#include "config/AppConfig.generated.h"
#include "config/OldFeatureSwitches.h"
#include "controller/AutoRecordService.h"
#include "controller/LooperService.h"
#include "controller/MetronomeService.h"

#include "controller/internal/ControllerUtils.h"
#include "controller/internal/InputModeSettings.h"
#include "controller/internal/MetronomeSupport.h"
#include "controller/internal/NamResourceMetadata.h"
#include "controller/internal/PresetArchiveSupport.h"
#include "controller/internal/SettingsKeys.h"
#include "dsp/EffectGuids.h"
#include "dsp/LevelTargets.h"
#include "dsp/NamModelCache.h"
#include "dsp/effects/NAMSlimmableSettings.h"
#if defined(GUITARFX_ENABLE_WASM_EFFECTS)
    #include "dsp/effects/WasmEffect.h"
#endif
#include "presets/PresetStorage.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <fstream>
#include <optional>
#include <string_view>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
bool PluginController::ApplyDspLevelTargetSettingsFromAppSettings()
{
    bool settingsChanged = false;

    const auto readNumericSetting = [this, &settingsChanged](const char* key, double defaultValue) -> double {
        const auto it = mAppSettings.find(key);

        if (it == mAppSettings.end())
        {
            return defaultValue;
        }

        if (it->is_number())
        {
            return it->get<double>();
        }

        if (!it->is_null())
        {
            settingsChanged = true;
        }

        return defaultValue;
    };

    const double nominalLevelDbfs = SanitizeNominalOperatingLevelDbfs(
        readNumericSetting(kNominalOperatingLevelSettingKey, kDefaultNominalOperatingLevelDbfs));
    const double protectionCeilingDbfs = SanitizeOutputProtectionCeilingDbfs(
        readNumericSetting(kOutputProtectionCeilingSettingKey, kDefaultOutputProtectionCeilingDbfs));

    SetNominalOperatingLevelDbfs(nominalLevelDbfs);
    SetOutputProtectionCeilingDbfs(protectionCeilingDbfs);

    const auto updateStoredSetting = [this, &settingsChanged](const char* key, double value) {
        const auto it = mAppSettings.find(key);

        if (it == mAppSettings.end() || !it->is_number() || it->get<double>() != value)
        {
            mAppSettings[key] = value;
            settingsChanged = true;
        }
    };

    updateStoredSetting(kNominalOperatingLevelSettingKey, nominalLevelDbfs);
    updateStoredSetting(kOutputProtectionCeilingSettingKey, protectionCeilingDbfs);

    // The limiter that aims at the ceiling just applied. Off unless the stored value says
    // otherwise, and a missing or malformed entry is written back the same way the numeric
    // targets above are.
    const auto limiterIt = mAppSettings.find(kOutputLimiterEnabledSettingKey);
    const bool limiterEnabled = limiterIt != mAppSettings.end() && limiterIt->is_boolean() && limiterIt->get<bool>();

    mPresetMixer.SetLimiterEnabled(limiterEnabled);

    if (limiterIt == mAppSettings.end() || !limiterIt->is_boolean())
    {
        mAppSettings[kOutputLimiterEnabledSettingKey] = limiterEnabled;
        settingsChanged = true;
    }

    return settingsChanged;
}

bool PluginController::ApplyPresetSwitchSettingsFromAppSettings()
{
    const auto it = mAppSettings.find(kPresetSwitchTailBarsSettingKey);
    const bool stored = it != mAppSettings.end() && it->is_number();
    const int bars = stored ? static_cast<int>(std::lround(it->get<double>())) : kPresetSwitchTailBarsDefault;
    const int sanitized = std::clamp(bars, kPresetSwitchTailBarsMin, kPresetSwitchTailBarsMax);

    if (!stored || sanitized != bars)
    {
        // Write the default back rather than leaving the key absent: the settings UI reads
        // an absent numeric entry as zero, which here means "off" — the opposite of the
        // default the engine is running.
        mAppSettings[kPresetSwitchTailBarsSettingKey] = sanitized;
        return true;
    }

    return false;
}

void PluginController::UpdatePresetSwapTailBudget()
{
    const auto it = mAppSettings.find(kPresetSwitchTailBarsSettingKey);
    const int bars =
        std::clamp(it != mAppSettings.end() && it->is_number() ? static_cast<int>(std::lround(it->get<double>()))
                                                               : kPresetSwitchTailBarsDefault,
                   kPresetSwitchTailBarsMin, kPresetSwitchTailBarsMax);

    mPresetMixer.SetPresetSwapTailSeconds(static_cast<double>(bars) * mMetronome->BarSeconds());
}

void PluginController::ApplyInputModeSettingsFromAppSettings()
{
    // Only applies in standalone mode; in plugin mode the DAW owns the input config.
    if (!mHost.IsStandalone())
    {
        return;
    }

    // Key names must match the UI constants in controls.ts (see InputModeSettings.h).
    const StoredInputMode stored = ReadStoredInputMode(mAppSettings);

    std::lock_guard<std::mutex> lock(mDSPMutex);
    mPresetMixer.SetMonoMode(stored.monoMode);
    mPresetMixer.SetInputChannel(stored.inputChannel);
    mPresetMixer.SetDualMono(stored.dualMono);
}

void PluginController::PersistInputModeToAppSettings()
{
    if (!mHost.IsStandalone())
    {
        return;
    }

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        mAppSettings[kInputMonoModeSettingKey] = mPresetMixer.IsMonoMode();
        mAppSettings[kInputChannelSettingKey] = mPresetMixer.GetInputChannel();
        mAppSettings[kInputDualMonoSettingKey] = mPresetMixer.IsDualMono();
    }

    SaveAppSettings();
}

void PluginController::ApplyGlobalFxSettingsFromAppSettings()
{
    if (!mHost.IsStandalone())
    {
        return;
    }

    const auto it = mAppSettings.find(kGlobalFxSettingsKey);

    if (it == mAppSettings.end() || !it->is_object())
    {
        return;
    }

    try
    {
        auto config = it->get<GlobalSignalChainConfig>();
        // The blob does not carry the limiter, and committing the swap re-applies every
        // scalar from the config — so carry the live value across rather than reading the
        // stored default back over the app setting applied just above. The same goes for the
        // input mode ApplyInputModeSettingsFromAppSettings has just applied: read back as the
        // blob's defaults, a mono input on its second channel became stereo on the first.
        config.limiterEnabled = mPresetMixer.IsLimiterEnabled();
        config.monoMode = mPresetMixer.IsMonoMode();
        config.inputChannel = mPresetMixer.GetInputChannel();
        config.dualMono = mPresetMixer.IsDualMono();

        // Build off the lock, install under it — rebuilding the global executors while the
        // audio thread is blocked on mDSPMutex is an audible dropout.
        mPresetMixer.PrepareGlobalChainSwap(config);

        {
            std::lock_guard<std::mutex> lock(mDSPMutex);
            mPresetMixer.CommitGlobalChainSwap();
        }
        UpdateHostLatency();
    }
    catch (const std::exception& e)
    {
        AppendSessionLog(std::string{"Failed to apply global FX settings: "} + e.what());
    }
}

void PluginController::PersistGlobalFxSettingsToAppSettings()
{
    NotifyHostStateChanged();

    if (!mHost.IsStandalone())
    {
        return;
    }

    mAppSettings[kGlobalFxSettingsKey] = SerializeGlobalFxSettings(mPresetMixer.GetGlobalChainConfig());
    SaveAppSettings();
}

bool PluginController::IsNamQualitySettingKey(const std::string& key)
{
    return key == kNamSlimmableSizeSettingKey || key == kNamOversamplingSettingKey ||
           key == kNamAntiAliasPhaseSettingKey;
}

bool PluginController::IsUiLayoutSettingKey(const std::string& key)
{
    // Zoom, window size and the signal-path split all live inside the uiSettings blob;
    // uiZoom/uiBounds are its legacy flattened aliases.
    return key == "uiSettings" || key == "uiZoom" || key == "uiBounds";
}

bool PluginController::IsInstanceOwnedSettingKey(const std::string& key) const
{
    // Hosted as a plugin, layout belongs to the editor window the DAW sized and placed,
    // so it rides in host state with the project rather than following the standalone
    // app around. The shared store still seeds a brand-new instance, exactly as it does
    // for NAM quality — after that this instance owns it.
    return (IsNamQualitySettingKey(key) || IsUiLayoutSettingKey(key)) && !mHost.IsStandalone();
}

bool PluginController::IsAccountSettingKey(const std::string& key)
{
    // Every credential, by the same test that keeps them out of debug snapshots: a DAW
    // project is a file people send each other. The connection mode and OAuth metadata go
    // with the Tone3000 tokens so a DAW project never overwrites or leaks them, and the
    // profile goes with the Tone Sharing sign-in: it holds the user's email.
    //
    // The service addresses are here because the sign-in is sent to them. Taken from a
    // project, one would send the user's session to whatever server its author named.
    return IsSensitiveDebugKey(key) || key == kTone3000UseSoundshedApiSettingKey ||
           key == kTone3000OAuthExpiresAtSettingKey || key == kTone3000OAuthUsernameSettingKey ||
           key == kTone3000OAuthClientIdSettingKey || key == settings::kTone3000ProxyApiBaseUrl ||
           key == settings::kToneSharingApiBaseUrl || key == settings::kToneSharingUser ||
           key == settings::kToneSharingPublishConsent;
}

bool PluginController::IsUserCollectionSettingKey(const std::string& key)
{
    static constexpr std::array<std::string_view, 15> kKeys{
        settings::kJamFavorites,
        settings::kJamSearchCache,
        settings::kPerformancePadsAssignments,
        settings::kPluginsHostFavorites,
        settings::kPracticeToolLoops,
        settings::kPracticeToolProjects,
        settings::kPracticeToolTabs,
        settings::kPresetsRecents,
        settings::kResourcesFavorites,
        settings::kResourcesFolderBrowserDefaultLocationByContext,
        settings::kResourcesFolderBrowserRoots,
        settings::kResourcesSavedFilters,
        settings::kScaleGuideProgressions,
        settings::kToneSharingInstalledPacks,
        settings::kUiEffectLayoutPreferences,
    };
    return std::find(kKeys.begin(), kKeys.end(), key) != kKeys.end();
}

bool PluginController::IsMachineSettingKey(const std::string& key)
{
    static constexpr std::array<std::string_view, 20> kKeys{
        // This installation.
        settings::kAppInstanceId,
        settings::kAppUpdateCheckEnabled,
        // Folders and files on this PC, or what was last open here.
        "lastIRPath",
        "lastModelPath",
        "lastPresetId",
        settings::kPracticeToolLastProjectId,
        settings::kResourcesFolderBrowserActiveIndexing,
        settings::kResourcesFolderBrowserActiveRootId,
        settings::kResourcesFolderBrowserLastLocationByContext,
        settings::kRiffLibraryAutoRecordEnabled,
        settings::kRiffLibraryAutoRecordSeconds,
        settings::kRiffLibraryPath,
        settings::kUiVisualizerBackgroundFade,
        settings::kUiVisualizerBackgroundImage,
        // How this PC runs the DSP. The NAM engine is one for the whole process, so a project
        // would switch it for every other instance too.
        settings::kAudioNamFusedEngine,
        settings::kAudioProcessingMultiCorePlugin,
        settings::kAudioProcessingMultiCoreStandalone,
        // Which UI the user chose, from those this platform has.
        settings::kUiCompareEditors,
        settings::kUiNativeEditor,
        settings::kUiNativeEditorBetaNoticeShown,
    };
    return std::find(kKeys.begin(), kKeys.end(), key) != kKeys.end();
}

bool PluginController::IsKeptOutOfHostState(const std::string& key)
{
    return IsAccountSettingKey(key) || IsUserCollectionSettingKey(key) || IsMachineSettingKey(key);
}

bool PluginController::ApplyNamQualitySettings()
{
    // NAM quality (slimmable size, oversampling, anti-alias phase) is per plugin
    // instance, not process-wide: a DAW loads every instance into one process, so
    // shared state would force a single quality tier on the whole project. The values
    // are pushed down as node-type config defaults so nodes built later — including
    // nodes nested inside composites — inherit this instance's tier.
    //
    // In plugin mode these keys are instance-owned: app.json only seeds a brand-new
    // instance, and this never writes back to it. Standalone keeps app.json ownership.
    bool settingsChanged = false;

    const auto readSetting = [&](const char* settingKey, auto sanitize, auto fallback) {
        const auto it = mAppSettings.find(settingKey);
        const auto sanitized = (it != mAppSettings.end() && it->is_number()) ? sanitize(it->get<double>()) : fallback;

        if (it == mAppSettings.end() || !it->is_number() || it->get<double>() != sanitized)
        {
            mAppSettings[settingKey] = sanitized;
            settingsChanged = true;
        }

        return sanitized;
    };

    mNamQuality.slimmableSize = readSetting(
        kNamSlimmableSizeSettingKey, [](double raw) { return SanitizeNamSlimmableSize(raw); },
        kNamSlimmableSizeDefault);
    mNamQuality.oversamplingIndex = readSetting(
        kNamOversamplingSettingKey, [](double raw) { return SanitizeNamOversamplingIndex(raw); },
        kNamOversamplingIndexDefault);
    mNamQuality.antiAliasPhaseIndex = readSetting(
        kNamAntiAliasPhaseSettingKey, [](double raw) { return SanitizeNamAntiAliasPhaseIndex(raw); },
        kNamAntiAliasPhaseIndexDefault);

    PushNamQualityToDsp();

    // Oversampling and the AA filter both change the resampler's reported latency.
    UpdateHostLatency();

    // Only the standalone app owns these on disk. A plugin instance persists them in its
    // host state (SerializeState) instead; SaveAppSettings() filters the keys out there,
    // so reporting the change up is safe in both modes.
    if (!mHost.IsStandalone())
    {
        // Tell the host its saved state is stale so the project keeps this tier.
        NotifyHostStateChanged();
    }

    return settingsChanged;
}

void PluginController::ApplyNamEngineSettingFromAppSettings()
{
    const auto it = mAppSettings.find(kNamFusedEngineSettingKey);
    const bool wanted = it != mAppSettings.end() && it->is_boolean() ? it->get<bool>() : kNamFusedEngineDefault;
    nammodelcache::SetFusedEngineSettingEnabled(wanted);

    // What models built now get, after the test override and GUITARFX_NAM_ENGINE have had their say.
    const bool fused = nammodelcache::IsFusedEngineEnabled();

    if (fused == mNamEngineFused)
    {
        return;
    }

    mNamEngineFused = fused;

    // A built model keeps its engine, so rebuild: the new effects build their models from the
    // cache on the new engine.
    RebuildRunningSlotsAndGlobalChain();
}

void PluginController::ApplyCustomEffectsSettingFromAppSettings()
{
#if defined(GUITARFX_ENABLE_WASM_EFFECTS)
    const auto readBool = [&](const char* key) -> std::optional<bool> {
        const auto it = mAppSettings.find(key);
        return it != mAppSettings.end() && it->is_boolean() ? std::optional<bool>(it->get<bool>()) : std::nullopt;
    };

    // The UI's rule for a legacyAdvanced feature (featureFlags.ts isFeatureEnabled).
    const bool enabled =
        readBool(kCustomEffectsFeatureSettingKey).value_or(readBool(kLegacyAdvancedOptionsSettingKey).value_or(false));
    WasmEffect::SetHostingEnabled(enabled);

    if (enabled == mCustomEffectsHosting)
    {
        return;
    }

    mCustomEffectsHosting = enabled;

    // Custom Effects built while the gate was the other way either refused their module or loaded
    // one that is now off; a rebuild loads or drops them to match.
    RebuildRunningSlotsAndGlobalChain();
#endif
}

void PluginController::RebuildRunningSlotsAndGlobalChain()
{
    // Rebuild every running slot as a chain edit does. Every slot, not only those holding the
    // affected effect, because a composite can hold one out of sight of the preset graph. Callers
    // are settings that change rarely, and a rebuild crossfades.
    for (const auto& slot : SnapshotActivePresetConfigs())
    {
        if (mActivePreset && slot.id == mActivePresetId)
        {
            CaptureLiveHostedPluginStateIntoActivePreset();
            ApplyActivePresetInItsSlot();
            mPendingStateBroadcast = true;
            continue;
        }

        const auto cached = mMixerPresetJsonCache.find(slot.id);

        if (cached == mMixerPresetJsonCache.end())
        {
            continue;
        }

        if (auto slotPreset = PresetStorage::DeserializeFromJson(cached->second))
        {
            CaptureMixerSlotHostedPluginState(*slotPreset, slot.id);
            ReplaceActiveMixerPresetInPlace(*slotPreset, slot.id, slot.name);
        }
    }

    // The global chain's config is unchanged, so it has to be told to rebuild. Built off the lock,
    // installed under it, as ApplyGlobalFxSettingsFromAppSettings does.
    mPresetMixer.MarkGlobalChainForRebuild();
    mPresetMixer.PrepareGlobalChainSwap(mPresetMixer.GetGlobalChainConfig());

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        mPresetMixer.CommitGlobalChainSwap();
    }

    UpdateHostLatency();
}

void PluginController::SetOfflineRendering(bool offline)
{
    // Only the mode is recorded. 1.6.0 also raised NAM to full size and 2x oversampling for
    // the bounce, re-preparing every NAM node under the DSP lock: 16-140 ms per instance, on
    // whatever thread the host switched from (VST3's process() among them). Every block the
    // host asked for meanwhile came back silent, which a bounce writes into the file, so
    // renders lost up to a second at the start.
    const bool wasOffline = mOfflineRendering.exchange(offline, std::memory_order_relaxed);

#if defined(GUITARFX_ENABLE_WASM_EFFECTS)

    // Custom Effects relax their real-time limits while any instance renders offline; told on a
    // change only, since VST3 calls this every block.
    if (wasOffline != offline)
    {
        WasmEffect::NoteOfflineRendering(offline);
    }

#else
    (void)wasOffline;
#endif
}

void PluginController::PushNamQualityToDsp()
{
    const std::string slimmableValue = std::to_string(mNamQuality.slimmableSize);
    const std::string oversamplingValue = std::to_string(mNamQuality.oversamplingIndex);
    const std::string antiAliasPhaseValue = std::to_string(mNamQuality.antiAliasPhaseIndex);

    std::lock_guard<std::mutex> lock(mDSPMutex);

    for (const char* nodeType :
         {EffectGuids::kAmpNam, EffectGuids::kAmpNamOptimized, EffectGuids::kAmpNamBlend, EffectGuids::kFxNam})
    {
        mPresetMixer.SetNodeTypeConfigDefault(nodeType, kNamSlimmableNodeConfigKey, slimmableValue);
        mPresetMixer.SetNodeTypeConfigDefault(nodeType, kNamOversamplingNodeConfigKey, oversamplingValue);
        mPresetMixer.SetNodeTypeConfigDefault(nodeType, kNamAntiAliasPhaseNodeConfigKey, antiAliasPhaseValue);
    }
}

/// Re-assert this instance's NAM quality over whatever a shared-settings reload wrote
/// into mAppSettings. Plugin instances own these keys; the shared app.json does not.
void PluginController::RestoreInstanceOwnedSettings()
{
    if (mHost.IsStandalone())
    {
        return;
    }

    // The live values survive LoadAppSettings() — it only replaces mAppSettings — so this
    // reads them straight back out of the members rather than needing the caller to snapshot
    // anything. It is the counterpart to the Apply* helpers, which would otherwise pull the
    // shared store's values over this instance's.
    mAppSettings[kNamSlimmableSizeSettingKey] = mNamQuality.slimmableSize;
    mAppSettings[kNamOversamplingSettingKey] = mNamQuality.oversamplingIndex;
    mAppSettings[kNamAntiAliasPhaseSettingKey] = mNamQuality.antiAliasPhaseIndex;
    PushNamQualityToDsp();
    UpdateHostLatency();

    mAppSettings["uiSettings"] = mUiSettings;
}

bool PluginController::ApplySettingsToRuntime(SettingsApplyMode mode)
{
    // The single place that decides what "apply the settings" means. Startup, a host-state
    // restore and a shared-settings reload all go through here: when they each kept their
    // own hand-maintained list, they drifted, and a setting missing from one of them was
    // merged but never pushed to the DSP.
    //
    // The standalone-only helpers self-guard, so a hosted instance runs the same list and
    // simply no-ops through them. The one real axis is whether this instance's own values
    // are re-derived from the store or re-asserted over it.
    const bool preserveInstanceOwned = mode == SettingsApplyMode::kPreserveInstanceOwned && !mHost.IsStandalone();

    bool settingsChanged = false;

    mMetronome->ApplySettingsFromAppSettings();

    if (mLooper)
    {
        mLooper->ApplySettingsFromAppSettings();
    }

    if (mAutoRecord)
    {
        mAutoRecord->ApplySettingsFromAppSettings();
    }

    settingsChanged |= ApplyDspLevelTargetSettingsFromAppSettings();
    settingsChanged |= ApplyPresetSwitchSettingsFromAppSettings();
    ApplyMultiCoreSettingFromAppSettings();
    ApplyActiveIndexingSettingFromAppSettings();
    ApplyNamEngineSettingFromAppSettings();
    ApplyCustomEffectsSettingFromAppSettings();
    ApplyMonoOutputUnityFromAppSettings();
    ApplyInputModeSettingsFromAppSettings();
    ApplyGlobalFxSettingsFromAppSettings();

    if (preserveInstanceOwned)
    {
        RestoreInstanceOwnedSettings();
    }
    else
    {
        settingsChanged |= ApplyNamQualitySettings();
    }

    ApplyNamInterfaceCalibrationFromAppSettings();
    settingsChanged |= ApplyUserInputCalibrationSettingsFromAppSettings();

    if (!preserveInstanceOwned)
    {
        ApplyUiSettingsFromAppSettings();
    }

    return settingsChanged;
}

void PluginController::ApplyNamInterfaceCalibrationFromAppSettings()
{
    // Respect the global auto-input-calibration toggle (default: enabled).
    bool autoCalibrationEnabled = true;
    const auto enableIt = mAppSettings.find(kNamAutoInputCalibrationSettingKey);

    if (enableIt != mAppSettings.end() && enableIt->is_boolean())
    {
        autoCalibrationEnabled = enableIt->get<bool>();
    }

    const auto it = mAppSettings.find(kNamInterfaceCalibrationLevelDbuSettingKey);
    std::optional<double> calLevel;

    if (autoCalibrationEnabled)
    {
        if (it != mAppSettings.end() && it->is_number())
        {
            const double raw = it->get<double>();

            if (raw >= kNamInterfaceCalibrationLevelDbuMin && raw <= kNamInterfaceCalibrationLevelDbuMax)
            {
                calLevel = raw;
            }
            else
            {
                calLevel = kNamInterfaceCalibrationLevelDbuDefault;
            }
        }
        else
        {
            // Setting absent — use the default, mirroring the UI's fallback behaviour.
            // This ensures calibration is active from the first run even before the user
            // has visited Settings and explicitly saved the value.
            calLevel = kNamInterfaceCalibrationLevelDbuDefault;
        }
    }

    mNamInterfaceCalibrationLevelDbu = calLevel;

    // Every running mixer slot, not only the one being edited: each was built with the level
    // in force at the time.
    std::vector<std::pair<std::string, Preset>> slots;

    for (const auto& slot : SnapshotActivePresetConfigs())
    {
        if (mActivePreset && slot.id == mActivePresetId)
        {
            slots.emplace_back(slot.id, *mActivePreset);
        }
        else if (const auto cached = mMixerPresetJsonCache.find(slot.id); cached != mMixerPresetJsonCache.end())
        {
            if (auto preset = PresetStorage::DeserializeFromJson(cached->second))
            {
                slots.emplace_back(slot.id, std::move(*preset));
            }
        }
    }

    std::lock_guard<std::mutex> lock(mDSPMutex);

    for (const auto& [slotId, preset] : slots)
    {
        InjectNamInterfaceCalibrationIntoSlot(slotId, preset);
    }
}

bool PluginController::ApplyUserInputCalibrationSettingsFromAppSettings()
{
    bool settingsChanged = false;

    if (mAppSettings.erase(kLegacyInterfaceCalibrationEnabledSettingKey) > 0)
    {
        settingsChanged = true;
    }

    if (mAppSettings.erase(kLegacyInterfaceCalibrationReferenceDbuSettingKey) > 0)
    {
        settingsChanged = true;
    }

    std::string activeProfileId;
    const auto activeIt = mAppSettings.find(kUserInputCalibrationActiveProfileIdSettingKey);

    if (activeIt != mAppSettings.end())
    {
        if (activeIt->is_string())
        {
            activeProfileId = activeIt->get<std::string>();
        }
        else if (!activeIt->is_null())
        {
            mAppSettings[kUserInputCalibrationActiveProfileIdSettingKey] = nullptr;
            settingsChanged = true;
        }
    }

    double gainDb = 0.0;
    bool foundActiveProfile = activeProfileId.empty();
    const auto profilesIt = mAppSettings.find(kUserInputCalibrationProfilesSettingKey);

    if (profilesIt != mAppSettings.end())
    {
        if (profilesIt->is_array())
        {
            for (const auto& profile : *profilesIt)
            {
                if (!profile.is_object())
                {
                    continue;
                }

                const auto idIt = profile.find("id");

                if (idIt == profile.end() || !idIt->is_string() || idIt->get<std::string>() != activeProfileId)
                {
                    continue;
                }

                foundActiveProfile = true;

                const auto gainIt = profile.find("gainDb");

                if (gainIt != profile.end() && gainIt->is_number())
                {
                    gainDb = gainIt->get<double>();
                }
                else
                {
                    const auto capturedIt = profile.find("capturedPeakDbfs");
                    const auto targetIt = profile.find("targetPeakDbfs");

                    if (capturedIt != profile.end() && capturedIt->is_number() && targetIt != profile.end() &&
                        targetIt->is_number())
                    {
                        gainDb = targetIt->get<double>() - capturedIt->get<double>();
                    }
                }

                break;
            }
        }
        else if (!profilesIt->is_null())
        {
            mAppSettings[kUserInputCalibrationProfilesSettingKey] = nlohmann::json::array();
            settingsChanged = true;
        }
    }

    if (!foundActiveProfile)
    {
        mAppSettings[kUserInputCalibrationActiveProfileIdSettingKey] = nullptr;
        gainDb = 0.0;
        settingsChanged = true;
    }

    if (mUserInputCalibrationTrainingActive)
    {
        gainDb = 0.0;
    }

    mPresetMixer.SetUserInputCalibrationGainDb(gainDb);

    // Every change reaches the UIs this way: a command, a setSetting, another instance's sync.
    if (mUIReady)
    {
        SendInputLevellingState();
    }

    return settingsChanged;
}

void PluginController::ApplyUiSettingsFromAppSettings()
{
    mUiSettings = nlohmann::json::object();

    const auto it = mAppSettings.find("uiSettings");

    if (it != mAppSettings.end() && it->is_object())
    {
        mUiSettings = *it;
        return;
    }

    // Fall back to the legacy flattened aliases for stores written before uiSettings existed.
    nlohmann::json legacy = nlohmann::json::object();

    if (const auto zoomIt = mAppSettings.find("uiZoom"); zoomIt != mAppSettings.end())
    {
        legacy["zoom"] = *zoomIt;
    }

    if (const auto boundsIt = mAppSettings.find("uiBounds"); boundsIt != mAppSettings.end())
    {
        legacy["bounds"] = *boundsIt;
    }

    if (!legacy.empty())
    {
        mUiSettings = std::move(legacy);
    }
}

void PluginController::SaveAppSettings() const
{
    if (!mAppSettings.is_object())
    {
        return;
    }

    // Restoring host state must not write to the shared store — see HostStateRestoreScope
    // in DeserializeState().
    //
    // No path reachable from a restore still persists: the Apply* helpers now only report
    // that sanitising changed something, and the handlers that do save are standalone-only.
    // This stays as the invariant rather than the mechanism, because that "no path still
    // persists" claim is an audit over four separate guards, and an audit going stale is
    // exactly how a stale project came to republish its settings in the first place.
    if (mRestoringHostState)
    {
        return;
    }

    // Write only what *this* instance changed, against the snapshot it last
    // loaded or saved.
    //
    // Rewriting every key (which is what a ReplaceAll here would do) puts back
    // the exact clobber the per-key schema exists to avoid: mAppSettings is one
    // instance's view of the settings, so pushing all of it would overwrite a
    // key another instance changed since we loaded, with our stale copy. The
    // 2s shared-sync poll would eventually pull the loser's value back, but the
    // user sees their setting revert in the meantime.
    //
    // Diffing against the baseline also tells deletion apart from absence: a key
    // that is gone from mAppSettings but present in the baseline was removed
    // here and must be removed from the store; a key in neither was never ours
    // and is left alone.
    //
    // Instance-owned keys are skipped in both directions. They live in mAppSettings
    // because the rest of the controller reads its settings from there, but this
    // instance has no authority over them in the shared store: suppressing the save
    // at the call site is not enough, because the very next save of an unrelated key
    // would diff them as changed and push them out anyway.
    if (!mAppSettingsBaseline.is_object())
    {
        mAppSettingsBaseline = nlohmann::json::object();
    }

    const nlohmann::json& baseline = mAppSettingsBaseline;

    std::vector<std::pair<std::string, const nlohmann::json*>> upserts;
    std::vector<std::string> removals;

    for (const auto& [key, value] : mAppSettings.items())
    {
        if (key.empty() || IsInstanceOwnedSettingKey(key))
        {
            continue;
        }

        const auto previous = baseline.find(key);

        if (previous == baseline.end() || *previous != value)
        {
            upserts.emplace_back(key, &value);
        }
    }

    for (const auto& [key, value] : baseline.items())
    {
        if (!key.empty() && !IsInstanceOwnedSettingKey(key) && !mAppSettings.contains(key))
        {
            removals.push_back(key);
        }
    }

    if (upserts.empty() && removals.empty())
    {
        return;
    }

    storage::JsonStore& store = Store();
    const bool wrote = store.Transact([&]() {
        for (const auto& [key, value] : upserts)
        {
            if (!store.PutRaw(storage::ItemType::kSetting, key, value->dump()))
            {
                return false;
            }
        }

        for (const auto& key : removals)
        {
            if (!store.Remove(storage::ItemType::kSetting, key))
            {
                return false;
            }
        }

        return true;
    });

    if (!wrote)
    {
        AppendSessionLog("SaveAppSettings failed");
        return;
    }

    // The store now holds these as this instance wrote them, so a later reload does not
    // mistake them for another instance's change.
    for (const auto& [key, value] : upserts)
    {
        mStoreAppSettingsSnapshot[key] = *value;
    }

    for (const auto& key : removals)
    {
        mStoreAppSettingsSnapshot.erase(key);
    }

    AdoptAppSettingsAsBaseline();
    TouchSharedSyncState({"appSettings"});
}

void PluginController::AdoptAppSettingsAsBaseline() const
{
    // Declare the current live view to be "already published", so nothing in it is
    // pending a write. Instance-owned keys keep whatever the store last reported
    // instead, because this instance never writes them and must not start claiming
    // its own value is what the store holds.
    if (!mAppSettings.is_object())
    {
        return;
    }

    nlohmann::json next = nlohmann::json::object();

    for (const auto& [key, value] : mAppSettings.items())
    {
        if (!key.empty() && !IsInstanceOwnedSettingKey(key))
        {
            next[key] = value;
        }
    }

    if (mAppSettingsBaseline.is_object())
    {
        for (const auto& [key, value] : mAppSettingsBaseline.items())
        {
            if (!key.empty() && IsInstanceOwnedSettingKey(key))
            {
                next[key] = value;
            }
        }
    }

    mAppSettingsBaseline = std::move(next);
}

bool PluginController::CleanupLegacyAppSettingsOnLoad()
{
    if (!mAppSettings.is_object())
    {
        return false;
    }

    bool settingsChanged = features::ReplaceOldSwitches(mAppSettings);
    const auto eraseKeyIfPresent = [&](const char* key) {
        if (mAppSettings.erase(key) > 0)
        {
            settingsChanged = true;
        }
    };

    for (const char* key : settings::kRetired)
    {
        eraseKeyIfPresent(key);
    }

    // Tone3000 retired POST /api/v1/auth/session (personal API key auth). Drop the legacy key
    // and ensure public browsing routes through the Soundshed proxy.
    eraseKeyIfPresent(settings::kTone3000ApiKey);

    if (const auto it = mAppSettings.find(kTone3000UseSoundshedApiSettingKey);
        it != mAppSettings.end() && it->is_boolean() && !it->get<bool>())
    {
        mAppSettings[kTone3000UseSoundshedApiSettingKey] = true;
        settingsChanged = true;
    }

    // Legacy global chain app setting was superseded by globalFx.settings.
    if (mAppSettings.contains(kGlobalFxSettingsKey))
    {
        eraseKeyIfPresent("globalSignalChain");
    }

    // Prune legacy metronome aliases after canonical keys are present.
    if (mAppSettings.contains(kMetronomeBpmSettingKey))
    {
        eraseKeyIfPresent(kMetronomeLegacyBpmKey);
    }

    if (mAppSettings.contains(kMetronomeVolumeDbSettingKey))
    {
        eraseKeyIfPresent(kMetronomeLegacyVolumeDbKey);
    }

    if (mAppSettings.contains(kMetronomePanSettingKey))
    {
        eraseKeyIfPresent(kMetronomeLegacyPanKey);
    }

    if (mAppSettings.contains(kMetronomeClickTypeSettingKey))
    {
        eraseKeyIfPresent(kMetronomeLegacyClickTypeKey);
    }

    return settingsChanged;
}

void PluginController::ApplyBundledAppSettingDefaults()
{
    if (!mAppSettings.is_object())
    {
        mAppSettings = nlohmann::json::object();
    }

    if (std::strlen(kBundledJamYouTubeApiKey) > 0)
    {
        mAppSettings[kJamYouTubeApiKeySettingKey] = std::string{kBundledJamYouTubeApiKey};
    }

    if (std::strlen(kBundledTone3000PublishableKey) > 0)
    {
        mAppSettings[kTone3000OAuthClientIdSettingKey] = std::string{kBundledTone3000PublishableKey};
    }
}

void PluginController::LoadAppSettings()
{
    mAppSettings = nlohmann::json::object();

    for (const auto& item : Store().List(storage::ItemType::kSetting))
    {
        if (auto parsed = item.Parse())
        {
            mAppSettings[item.id] = std::move(*parsed);
        }
    }

    // The baseline is what the store held, before the bundled defaults are
    // layered on. A default that matches what is already stored must not be
    // rewritten, and a default for a key nobody has ever set should be written
    // once — both fall out of diffing against the store's own contents.
    mAppSettingsBaseline = mAppSettings;
    mStoreAppSettingsSnapshot = mAppSettings;

    ApplyBundledAppSettingDefaults();

    if (CleanupLegacyAppSettingsOnLoad())
    {
        SaveAppSettings();
    }
}

bool PluginController::MergeAppSettingsChangedInStore()
{
    // What a plugin instance holds is not a copy of the store: it runs on the settings its DAW
    // project restored, which are never published. Replacing everything with the store's copy
    // put those back to the machine's on every shared change, even one to an unrelated domain,
    // and would now do it just for opening an editor (see CatchUpWithSharedStore). So only what
    // the store changed since this instance last saw it is taken, and that, being another
    // instance's newer edit, wins over this instance's value whether it came from the project
    // or not. Account settings need nothing of their own: the project never carries them.
    if (!mAppSettings.is_object())
    {
        mAppSettings = nlohmann::json::object();
    }

    if (!mAppSettingsBaseline.is_object())
    {
        mAppSettingsBaseline = nlohmann::json::object();
    }

    if (!mStoreAppSettingsSnapshot.is_object())
    {
        mStoreAppSettingsSnapshot = nlohmann::json::object();
    }

    const nlohmann::json before = mAppSettings;
    nlohmann::json stored = nlohmann::json::object();

    for (const auto& item : Store().List(storage::ItemType::kSetting))
    {
        if (auto parsed = item.Parse())
        {
            stored[item.id] = std::move(*parsed);
        }
    }

    std::vector<std::string> keys;

    for (const auto& [key, value] : stored.items())
    {
        keys.push_back(key);
    }

    for (const auto& [key, value] : mStoreAppSettingsSnapshot.items())
    {
        if (!stored.contains(key))
        {
            keys.push_back(key);
        }
    }

    for (const auto& key : keys)
    {
        // This instance's own (NAM quality, layout); ApplySettingsToRuntime re-asserts them.
        if (key.empty() || IsInstanceOwnedSettingKey(key))
        {
            continue;
        }

        const auto now = stored.find(key);
        const auto seen = mStoreAppSettingsSnapshot.find(key);
        const bool inStore = now != stored.end();
        const bool wasInStore = seen != mStoreAppSettingsSnapshot.end();

        if (inStore == wasInStore && (!inStore || *now == *seen))
        {
            continue;
        }

        // Published already, by whoever changed it, so nothing for this instance to write back.
        if (inStore)
        {
            mAppSettings[key] = *now;
            mAppSettingsBaseline[key] = *now;
        }
        else
        {
            mAppSettings.erase(key);
            mAppSettingsBaseline.erase(key);
        }
    }

    mStoreAppSettingsSnapshot = std::move(stored);

    // As LoadAppSettings() does: a key another instance (or an older build) wrote is held to
    // the same rules as one read at startup.
    ApplyBundledAppSettingDefaults();

    if (CleanupLegacyAppSettingsOnLoad())
    {
        SaveAppSettings();
    }

    return mAppSettings != before;
}

void PluginController::LoadLastSessionState()
{
    // Restore last-used preset from settings if available
    std::string lastPresetId;

    if (mAppSettings.contains("lastPresetId") && mAppSettings["lastPresetId"].is_string())
    {
        lastPresetId = mAppSettings["lastPresetId"].get<std::string>();
    }

    if (!lastPresetId.empty())
    {
        if (lastPresetId.rfind("preset-archive-session__", 0) == 0)
        {
            lastPresetId.clear();
        }
    }

    if (!lastPresetId.empty() && !IsFactoryPresetArchiveLoadingEnabled() &&
        mTrackedFactoryArchivePresetIds.contains(lastPresetId))
    {
        AppendSessionLog("Skipping last factory archive preset restore because archive loading is disabled");
        lastPresetId.clear();
    }

    if (!lastPresetId.empty())
    {
        AppendSessionLog("Restoring last preset: " + lastPresetId);
        try
        {
            const auto aliasIt = mFactoryArchivePresetAliases.find(lastPresetId);
            const std::string resolvedPresetId =
                aliasIt != mFactoryArchivePresetAliases.end() ? aliasIt->second : lastPresetId;

            // Try user presets first, then factory
            std::optional<Preset> presetOpt = LoadUserPreset(resolvedPresetId);

            if (!presetOpt)
            {
                auto factoryPath = ResolveFactoryPresetDirectory(mHost, mResourceRoot) / (resolvedPresetId + ".json");
                presetOpt = PresetStorage::LoadFromFile(factoryPath);
            }

            if (!presetOpt)
            {
                auto archiveIt = mFactoryArchivePresets.find(resolvedPresetId);

                if (archiveIt != mFactoryArchivePresets.end())
                {
                    presetOpt = archiveIt->second;
                }
            }

            if (presetOpt)
            {
                mActivePresetId = resolvedPresetId;
                mActivePreset = *presetOpt;
                mActivePresetJson = PresetStorage::SerializeToJson(*presetOpt);
                ApplyPreset(*presetOpt);
                AppendSessionLog("Restored preset: " + presetOpt->name);
            }
            else
            {
                AppendSessionLog("Last preset not found on disk: " + lastPresetId);
            }
        }
        catch (const std::exception& e)
        {
            AppendSessionLog(std::string{"Failed to restore last preset: "} + e.what());
        }
    }

    // Never start on an empty chain: a last preset that is gone, unreadable or unavailable
    // falls back the same way as having none.
    if (!mActivePreset)
    {
        LoadFallbackPreset();
    }

    mPendingStateBroadcast = true;
    AppendSessionLog("Last session state restored");
}
} // namespace guitarfx
