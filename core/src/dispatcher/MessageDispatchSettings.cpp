#include "MessageDispatcher.h"
#include "PluginController.h"
#include "config/AppConfig.generated.h"
#include "controller/AutoRecordService.h"
#include "controller/LocalFolderIndexer.h"
#include "controller/TelemetryPublisher.h"

namespace guitarfx
{
bool MessageDispatcher::DispatchSettings(PluginController& c, const nlohmann::json& msg, const std::string& type)
{
    // Input levelling (PluginControllerInputLevelling.cpp). The older training switch is the
    // same as start/stop.
    if (type == "setUserInputCalibrationTrainingActive")
    {
        c.SetInputLevellingTraining(msg.value("active", false));
        return true;
    }

    if (type == "startInputLevellingTraining" || type == "stopInputLevellingTraining")
    {
        c.SetInputLevellingTraining(type == "startInputLevellingTraining");
        return true;
    }

    if (type == "resetInputLevellingTraining")
    {
        c.HandleResetInputLevellingTraining();
        return true;
    }

    if (type == "getInputLevelling")
    {
        c.SendInputLevellingState();
        c.SendInputLevellingTraining();
        return true;
    }

    if (type == "selectInputLevellingProfile")
    {
        c.HandleSelectInputLevellingProfile(msg);
        return true;
    }

    if (type == "saveInputLevellingProfile")
    {
        c.HandleSaveInputLevellingProfile(msg);
        return true;
    }

    if (type == "renameInputLevellingProfile")
    {
        c.HandleRenameInputLevellingProfile(msg);
        return true;
    }

    if (type == "deleteInputLevellingProfile")
    {
        c.HandleDeleteInputLevellingProfile(msg);
        return true;
    }

    if (type == "setSetting")
    {
        const std::string key = msg.value("key", "");

        if (key.empty() || !msg.contains("value"))
        {
            return true;
        }

        // A null value means "unset"; anything else is the new value. Both then re-derive
        // whatever the key feeds, so the two cases only differ in this one line.
        if (msg["value"].is_null())
        {
            c.mAppSettings.erase(key);
        }
        else
        {
            c.mAppSettings[key] = msg["value"];
        }

        if (key == settings::kAudioUserInputCalibrationProfiles ||
            key == settings::kAudioUserInputCalibrationActiveProfileId ||
            key == settings::kAudioInterfaceCalibrationEnabled ||
            key == settings::kAudioInterfaceCalibrationReferenceDbu)
        {
            c.ApplyUserInputCalibrationSettingsFromAppSettings();
        }

        if (key == settings::kAudioDspNominalOperatingLevelDbfs ||
            key == settings::kAudioDspOutputProtectionCeilingDbfs || key == settings::kAudioDspOutputLimiterEnabled)
        {
            c.ApplyDspLevelTargetSettingsFromAppSettings();
            c.mPendingStateBroadcast = true;
        }

        if (key == settings::kAudioPresetSwitchTailBars)
        {
            // Sanitises and restores the default on an "unset"; the value itself reaches
            // the mixer at the next preset switch, resolved against the tempo then.
            c.ApplyPresetSwitchSettingsFromAppSettings();
        }

        if (key == settings::kResourcesFolderBrowserRoots)
        {
            c.ScheduleLocalFolderIndexFromSettings();
        }

        if (key == settings::kResourcesFolderBrowserRoots || key == settings::kResourcesFolderBrowserActiveIndexing)
        {
            // The timed passes follow the switch, and the folder list as it now is.
            c.ApplyActiveIndexingSettingFromAppSettings();
        }

        if (key == settings::kAudioProcessingMultiCoreStandalone || key == settings::kAudioProcessingMultiCorePlugin)
        {
            c.ApplyMultiCoreSettingFromAppSettings();
        }

        if (key == settings::kFeaturesRiffLibraryEnabled || key == settings::kRiffLibraryAutoRecordEnabled ||
            key == settings::kRiffLibraryAutoRecordSeconds)
        {
            c.mAutoRecord->ApplySettingsFromAppSettings();
        }

        if (key == settings::kAudioNamFusedEngine)
        {
            c.ApplyNamEngineSettingFromAppSettings();
        }

        if (key == settings::kFeaturesCustomEffectsEnabled || key == settings::kUiAdvancedOptionsEnabled)
        {
            c.ApplyCustomEffectsSettingFromAppSettings();
        }

        if (key == settings::kAudioDspMonoOutputUnity)
        {
            // The standalone takes it now; a plugin instance keeps the value it has, and the
            // state broadcast tells the UI which that is.
            c.ApplyMonoOutputUnityFromAppSettings();
            c.mPendingStateBroadcast = true;
        }

        if (PluginController::IsNamQualitySettingKey(key))
        {
            c.ApplyNamQualitySettings();
        }

        if (key == settings::kAudioNamInterfaceCalibrationLevelDbu || key == settings::kAudioNamAutoInputCalibration)
        {
            c.ApplyNamInterfaceCalibrationFromAppSettings();
        }

        // No instance-owned check here: SaveAppSettings() filters those keys itself, so
        // the ownership rule has exactly one definition rather than one per call site.
        c.SaveAppSettings();
        return true;
    }

    // The engine owns the UI settings and the UI view, and every UI shares the same keys. A UI
    // sends a merge patch of what the player changed, so it never undoes another UI's change.
    if (type == "uiSettingsChanged")
    {
        if (msg.contains("patch") && msg["patch"].is_object())
        {
            if (!c.mUiSettings.is_object())
            {
                c.mUiSettings = nlohmann::json::object();
            }

            c.mUiSettings.merge_patch(msg["patch"]);
            c.mAppSettings["uiSettings"] = c.mUiSettings;
            c.SaveAppSettings();
            c.NotifyHostStateChanged();
        }

        return true;
    }

    if (type == "uiViewStateChanged")
    {
        if (msg.contains("patch") && msg["patch"].is_object())
        {
            if (!c.mUiViewState.is_object())
            {
                c.mUiViewState = nlohmann::json::object();
            }

            c.mUiViewState.merge_patch(msg["patch"]);
            c.NotifyHostStateChanged();
        }

        return true;
    }

    if (type == "uiVisibility")
    {
        // Gates the periodic telemetry feeds (signal diagnostics, DSP performance). Absent
        // or non-boolean means "assume visible" — never silently stop feeding a live UI.
        const bool visible = msg.contains("visible") && msg["visible"].is_boolean() ? msg["visible"].get<bool>() : true;
        c.mTelemetry->SetUiVisible(visible);
        // Suppressing the feeds is only half of it: with nobody reading them, the metering
        // and per-node timing that fill them are pure cost on the audio thread. Switch the
        // DSP off at the source too, so a hidden editor is genuinely free.
        c.mPresetMixer.SetSignalDiagnosticsEnabled(visible);

        // Active indexing finds changes for the lists on screen; with no screen it waits.
        if (c.mLocalFolderIndexer)
        {
            c.mLocalFolderIndexer->SetActiveRefreshPaused(!visible);
        }

        return true;
    }

    return false;
}
} // namespace guitarfx
