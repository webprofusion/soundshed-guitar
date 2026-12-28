/**
 * PluginControllerUiBackend.cpp — Wires shared thin-UI backend services
 * (UiBackendService and UiBackendBlendLayoutService) into PluginController.
 */

#include "PluginController.h"

#include "BundledApiKeys.h"
#include "controller/PracticeToolService.h"
#include "controller/RemoteDiscoveryBackendService.h"
#include "controller/ToneSharingBackendService.h"
#include "controller/UiBackendBlendLayout.h"
#include "controller/UiBackendService.h"

#include <filesystem>
#include <fstream>

namespace guitarfx
{
void PluginController::PostToMainThread(std::function<void()> fn)
{
    std::weak_ptr<const bool> alive = mAliveForPostedTasks;
    mHost.RunOnMainThread([this, alive = std::move(alive), fn = std::move(fn)]() {
        if (alive.expired() || !fn)
        {
            return;
        }

        // Outside MessageDispatcher's catch: what a task lets out would end the process, and in a
        // plugin that is the DAW.
        try
        {
            fn();
        }
        catch (const std::exception& e)
        {
            AppendSessionLog(std::string{"A posted task failed: "} + e.what());
        }
    });
}

void PluginController::InitUiBackendServices()
{
    auto sendToUI = [this](const std::string& msg) { SendMessageToUI(msg); };
    auto readSetting = [this](const std::string& key) -> std::optional<nlohmann::json> {
        if (!mAppSettings.is_object())
        {
            return std::nullopt;
        }

        const auto it = mAppSettings.find(key);
        return it == mAppSettings.end() ? std::nullopt : std::optional<nlohmann::json>(*it);
    };
    auto writeSetting = [this](const std::string& key, const nlohmann::json& value) {
        if (!mAppSettings.is_object())
        {
            mAppSettings = nlohmann::json::object();
        }

        if (value.is_null())
        {
            mAppSettings.erase(key);
        }
        else
        {
            mAppSettings[key] = value;
        }

        SaveAppSettings();
        SendMessageToUI(nlohmann::json{{"type", "sharedSyncState"}, {"appSettings", mAppSettings}}.dump());
    };

    mUiBackend = std::make_unique<UiBackendService>(UiBackendService::Callbacks{
        sendToUI,
        [this](const std::string& title, const std::string& detail) { ReportErrorToUI(title, detail); },
        readSetting,
        writeSetting,
        [this]() { return mActivePreset; },
        [this]() { return mActivePresetId; },
        [this](const std::string& presetId) { return LoadPresetById(presetId); },
        [this](const Preset& preset, const std::string& folderId) -> bool {
            if (!SaveUserPreset(preset))
            {
                return false;
            }

            if (!folderId.empty() && folderId != "__all__" && folderId != "__unassigned__")
            {
                HandleMovePresetToFolderRequest(nlohmann::json{{"presetId", preset.id}, {"folderId", folderId}});
            }

            return true;
        },
        [this]() {
            SendPresetListToUI();
            HandleGetPresetFoldersRequest();
        },
        [this]() -> ResourceLibrary& { return mResourceLibrary; },
        [this]() -> storage::LocalResourceIndex& { return LocalIndex(); },
        [this](const std::string& resourceId) -> bool {
            for (const char* t : {"nam", "ir", "wasm"})
            {
                if (const auto res = mResourceLibrary.LookupResource(t, resourceId))
                {
                    return FindFirstResourceUse(res->type, res->id, StoredUseSource::Fresh).has_value();
                }
            }

            return false;
        },
        [this](const std::string& resourceId) -> bool {
            for (const char* t : {"nam", "ir", "wasm"})
            {
                if (const auto res = mResourceLibrary.LookupResource(t, resourceId))
                {
                    RemoveUserLibraryResource(res->type, res->id);
                    mResourceLibrary.RemoveResource(res->type, res->id);
                    return true;
                }
            }

            return false;
        },
        [this]() { SendResourceLibraryToUI(false); },
        [this]() -> AutomationSlotTable& { return mAutomationSlots; },
        [this](const nlohmann::json& payload) { HandleSetAutomationSlotRequest(payload); },
        [this](const nlohmann::json& payload) { HandleRemoveAutomationSlotRequest(payload); },
        [this](const nlohmann::json& payload) { HandleArmMidiLearnRequest(payload); },
        [this]() -> PracticeToolService* { return mPracticeTool.get(); },
    });
    mUiBackend->RegisterMessageHandlers(mMessageHandlers);

    mUiBackendBlendLayout = std::make_unique<UiBackendBlendLayoutService>(UiBackendBlendLayoutService::Callbacks{
        sendToUI,
        readSetting,
        writeSetting,
        [this]() -> ResourceLibrary& { return mResourceLibrary; },
        [this]() {
            std::vector<Preset> all;
            ForEachStoredPreset([&](const Preset& p) { all.push_back(p); });
            return all;
        },
        [this]() { return mActivePreset; },
        [this]() { return mBlendLibrary; },
        [this](const std::string& layoutId) -> std::optional<nlohmann::json> {
            const auto layoutPath =
                mFileSystem.ResolveSettingsDirectory() / "layouts" / "content" / layoutId / "layout.json";

            if (!std::filesystem::exists(layoutPath))
            {
                return std::nullopt;
            }

            try
            {
                std::ifstream in(layoutPath);

                if (!in)
                {
                    return std::nullopt;
                }

                nlohmann::json doc;
                in >> doc;

                if (doc.is_object() && doc.contains("layout") && doc["layout"].is_object())
                {
                    return doc["layout"];
                }

                if (doc.is_object())
                {
                    return doc;
                }
            }
            catch (...)
            {
            }

            return std::nullopt;
        },
        [this](const nlohmann::json& payload) { HandleSaveEffectLayoutRequest(payload); },
    });
    mUiBackendBlendLayout->RegisterMessageHandlers(mMessageHandlers);

    auto runOnMain = [this](std::function<void()> fn) { PostToMainThread(std::move(fn)); };

    auto httpTransport = mHost.MakeHttpTransport();

    mToneSharingBackend = std::make_unique<ToneSharingBackendService>(
        ToneSharingBackendService::Callbacks{
            runOnMain,
            sendToUI,
            readSetting,
            writeSetting,
        },
        httpTransport);
    mToneSharingBackend->RegisterMessageHandlers(mMessageHandlers);

    mRemoteDiscoveryBackend = std::make_unique<RemoteDiscoveryBackendService>(
        RemoteDiscoveryBackendService::Callbacks{
            runOnMain,
            sendToUI,
            readSetting,
            writeSetting,
            []() -> std::string { return controller_detail::kBundledJamYouTubeApiKey; },
            []() -> std::string { return controller_detail::kBundledTone3000PublishableKey; },
        },
        httpTransport);
    mRemoteDiscoveryBackend->RegisterMessageHandlers(mMessageHandlers);
}
} // namespace guitarfx
