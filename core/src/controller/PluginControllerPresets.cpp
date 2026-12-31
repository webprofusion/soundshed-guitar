/**
 * PluginControllerPresets.cpp - Loading, saving and applying presets, and the
 * user preset store behind them.
 *
 * ApplyPreset is the single path from a stored preset to a running graph;
 * everything that changes what is playing goes through it so runtime
 * callbacks, blend expansion and hosted-plugin state are handled once.
 */

#include "PluginController.h"

#include "controller/TunerService.h"

#include "GuitarFXConfig.h"

#include "controller/internal/PresetContentNames.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/HostedPluginSupport.h"
#include "controller/internal/InputModeSettings.h"
#include "controller/internal/NamResourceMetadata.h"
#include "controller/internal/PresetArchiveSupport.h"
#include "controller/internal/ResourceSources.h"
#include "presets/PresetStorage.h"
#include "util/PathEncoding.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <fstream>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
void PluginController::HandlePresetLoadRequest(const nlohmann::json& payload)
{
    // A UI scene switch arrives here as a load of the same preset with a different sceneId,
    // so the outgoing scene's live plugin state has to be banked before anything else runs.
    CaptureLiveHostedPluginStateIntoActivePreset();

    try
    {
        Preset preset;
        std::optional<Preset> presetOpt;

        // By id alone ({presetId, sceneId?}): the stored preset, read here rather than sent
        // back by the UI, so no UI can load a preset differently from how the engine reads it.
        const bool loadById = !payload.contains("preset") && payload.contains("presetId") &&
                              !payload.contains("graph") && !payload.contains("scenes");

        if (loadById)
        {
            presetOpt = LoadPresetById(payload.value("presetId", std::string{}));

            if (!presetOpt)
            {
                ReportErrorToUI(Tr("presets.presetNotFound"), payload.value("presetId", std::string{}));
                return;
            }
        }
        else if (payload.contains("preset"))
        {
            presetOpt = PresetStorage::DeserializeFromJson(payload["preset"].dump());
        }
        else
        {
            presetOpt = PresetStorage::DeserializeFromJson(payload.dump());
        }

        if (!presetOpt)
        {
            return;
        }

        preset = std::move(*presetOpt);

        const std::string requestedPresetId = payload.value("presetId", preset.id);
        const bool scrubbedHostedState = PresetHasScrubbedHostedPluginState(preset);
        AppendSessionLog("Hosted plugin load request presetId=" +
                         (requestedPresetId.empty() ? std::string{"<none>"} : requestedPresetId) +
                         ", scrubbed=" + std::string{scrubbedHostedState ? "true" : "false"} +
                         ", payload=" + SummarizeHostedPluginState(preset));

        if (!requestedPresetId.empty() && scrubbedHostedState)
        {
            if (const auto activeSlotId = ResolveActivePresetSlotId(requestedPresetId))
            {
                // The UI's copy of the preset being edited. Its graph can rightly differ from
                // ours (a scene switch, or a chain-history undo putting back an earlier graph),
                // so keep it, and fill in only the plugin state the UI never holds. Swapping in
                // the working copy instead turned every such undo into a silent no-op.
                CaptureRuntimePluginStates(preset, *activeSlotId, &mActivePreset->graph);
                AppendSessionLog("Hosted plugin load rehydrated presetId=" + requestedPresetId +
                                 " onto its payload from the working copy: " + SummarizeHostedPluginState(preset));
            }
            else if (auto storedPreset = TryLoadStoredPresetById(requestedPresetId))
            {
                AppendSessionLog("Hosted plugin load rehydrated presetId=" + requestedPresetId +
                                 " from authoritative source: " + SummarizeHostedPluginState(*storedPreset));
                preset = std::move(*storedPreset);
            }
            else
            {
                AppendSessionLog("Hosted plugin load could not rehydrate presetId=" + requestedPresetId);
            }
        }

        NormalizePresetScenes(preset);

        const std::string requestedSceneId = payload.value("sceneId", "");

        if (!SetPresetActiveScene(preset, requestedSceneId, &mActiveSceneId))
        {
            mActiveSceneId = GetDefaultPresetSceneId(preset);
        }

        ApplyBlendDefinitions(preset);

        AppendSessionLog(
            "Hosted plugin load applying presetId=" + (requestedPresetId.empty() ? preset.id : requestedPresetId) +
            ", final=" + SummarizeHostedPluginState(preset));

        mActivePresetId = requestedPresetId.empty() ? preset.id : requestedPresetId;

        // If this preset is already one of several active mixer slots (e.g. the user is
        // switching scenes on a preset that's part of a multi-preset mix), rebuild just
        // that slot in place. ApplyPreset()'s PreparePresetSwap()/CommitPresetSwap() swap
        // the *entire* mixer down to a single instance, which would silently drop every
        // other active mixer preset.
        const auto activeMixerIds = SnapshotActivePresetIds();
        const bool isActiveMixerSlot =
            activeMixerIds.size() > 1 &&
            std::find(activeMixerIds.begin(), activeMixerIds.end(), mActivePresetId) != activeMixerIds.end();

        if (isActiveMixerSlot && ReplaceActiveMixerPresetInPlace(preset, mActivePresetId, preset.name))
        {
            mActivePreset = preset;
            mActivePresetJson = PresetStorage::SerializeToJson(preset);
        }
        else
        {
            ApplyPreset(preset); // stages and commits the global chain swap as well
        }

        mPendingPresetStateBroadcast = true;

        // A load by id discards unsaved edits, even of the preset already playing; a preset body
        // for the one being edited (a scene or undo step from the web UI) keeps them.
        if (loadById)
        {
            ResetActivePresetBaseline();
        }

        UpdateActivePresetDirty();

        // Send explicit "presetLoaded" confirmation to the UI
        SendActivePresetLoaded();

        RememberActivePresetAsLast();
    }
    catch (const std::exception& e)
    {
        ReportErrorToUI(Tr("engine.failedToLoadPreset"), e.what());
    }
}

std::optional<std::string> PluginController::ResolveActivePresetSlotId(const std::string& presetId) const
{
    if (presetId.empty() || !mActivePreset)
    {
        return std::nullopt;
    }

    const auto aliasIt = mFactoryArchivePresetAliases.find(presetId);
    const std::string resolvedPresetId = aliasIt != mFactoryArchivePresetAliases.end() ? aliasIt->second : presetId;

    const bool matchesActivePreset =
        mActivePreset->id == resolvedPresetId ||
        (!mActivePresetId.empty() && (mActivePresetId == presetId || mActivePresetId == resolvedPresetId));

    if (!matchesActivePreset)
    {
        return std::nullopt;
    }

    return mActivePresetId.empty() ? resolvedPresetId : mActivePresetId;
}

std::optional<Preset> PluginController::TryLoadStoredPresetById(const std::string& presetId)
{
    // Never asked for the preset being edited: its working copy is newer than anything stored,
    // so HandlePresetLoadRequest rehydrates that payload in place (ResolveActivePresetSlotId).
    if (presetId.empty())
    {
        return std::nullopt;
    }

    const auto aliasIt = mFactoryArchivePresetAliases.find(presetId);
    const std::string resolvedPresetId = aliasIt != mFactoryArchivePresetAliases.end() ? aliasIt->second : presetId;

    if (!IsFactoryPresetArchiveLoadingEnabled() && mTrackedFactoryArchivePresetIds.contains(resolvedPresetId))
    {
        return std::nullopt;
    }

    if (auto presetOpt = LoadUserPreset(resolvedPresetId))
    {
        AppendSessionLog("Hosted plugin rehydrate source=user-store presetId=" + resolvedPresetId +
                         ", state=" + SummarizeHostedPluginState(*presetOpt));
        return presetOpt;
    }

    if (IsPresetArchiveSessionActive())
    {
        return std::nullopt;
    }

    const auto factoryPath = ResolveFactoryPresetDirectory(mHost, mResourceRoot) / (resolvedPresetId + ".json");

    if (std::filesystem::exists(factoryPath))
    {
        if (auto presetOpt = PresetStorage::LoadFromFile(factoryPath))
        {
            AppendSessionLog("Hosted plugin rehydrate source=factory-file presetId=" + resolvedPresetId + ", path=" +
                             util::PathToUtf8(factoryPath) + ", state=" + SummarizeHostedPluginState(*presetOpt));
            return presetOpt;
        }
    }

    const auto archiveIt = mFactoryArchivePresets.find(resolvedPresetId);

    if (archiveIt != mFactoryArchivePresets.end())
    {
        AppendSessionLog("Hosted plugin rehydrate source=factory-archive presetId=" + resolvedPresetId +
                         ", state=" + SummarizeHostedPluginState(archiveIt->second));
        return archiveIt->second;
    }

    return std::nullopt;
}

void PluginController::HandleSavePresetRequest(const nlohmann::json& payload)
{
    const std::string presetName = payload.value("name", "");
    const std::string presetCategory = payload.value("category", "User");
    const std::string presetDescription = payload.value("description", "");
    const std::string presetIdOverride = payload.value("presetId", "");
    const std::string saveMode = payload.value("saveMode", "");
    std::string sourcePresetId = payload.value("sourcePresetId", "");
    const bool requireNewPresetId = payload.value("requireNewPresetId", saveMode == "save-as");
    const bool includeGlobalSignalChain =
        payload.value("includeGlobalSignalChain", payload.contains("globalSignalChain"));

    std::optional<Preset> payloadPreset;

    if (payload.contains("preset") && payload["preset"].is_object())
    {
        payloadPreset = PresetStorage::DeserializeFromJson(payload["preset"].dump());

        // A body that cannot be read is not a request to save the preset playing instead.
        if (!payloadPreset)
        {
            ReportErrorToUI(Tr("engine.cannotSavePreset"), Tr("engine.thePresetCouldNotBe"));
            return;
        }
    }

    if (presetName.empty())
    {
        ReportErrorToUI(Tr("engine.cannotSavePreset"), Tr("presets.presetNameIsRequired"));
        return;
    }

    // An import (a preset archive, a pack, the Tone Builder) says so, and hands over the body
    // to store under its own id: it joins the library, and the preset playing is left as it
    // is. Saving it as the working copy would re-key the playing slot to the imported id and
    // make the imported body the working copy, so the editor showed the import while the slot
    // went on playing the old graph.
    const bool importToLibrary = saveMode == "import";

    if (importToLibrary && !payloadPreset)
    {
        ReportErrorToUI(Tr("engine.cannotSavePreset"), Tr("engine.anImportMustCarryThe"));
        return;
    }

    if (!payloadPreset)
    {
        EnsureBasicGraph();

        if (!mActivePreset)
        {
            ReportErrorToUI(Tr("engine.cannotSavePreset"), Tr("engine.noActivePresetToSave"));
            return;
        }

        // When editing a composite effect as the active preset, normal Save persists it back
        // to the composite library (unless the caller explicitly saves it as a regular preset).
        if (!importToLibrary && mActivePreset->composite.has_value() && !payload.value("asRegularPreset", false))
        {
            nlohmann::json compPayload = payload;
            compPayload["saveAsNew"] = requireNewPresetId;
            HandleSaveActiveAsCompositeRequest(compPayload);
            return;
        }
    }

    try
    {
        Preset newPreset = payloadPreset ? *payloadPreset : *mActivePreset;
        newPreset.composite.reset();
        NormalizePresetScenes(newPreset);
        EnsurePresetBoundaryGainNodes(newPreset);

        if (sourcePresetId.empty())
        {
            sourcePresetId = mActivePresetId;
        }

        std::string resolvedPresetId = presetIdOverride.empty() ? GenerateUserPresetId() : presetIdOverride;

        if (requireNewPresetId && !sourcePresetId.empty() && resolvedPresetId == sourcePresetId)
        {
            resolvedPresetId = GenerateUserPresetId();
        }

        newPreset.id = std::move(resolvedPresetId);
        newPreset.name = presetName;
        newPreset.category = presetCategory;
        newPreset.description = presetDescription;
        newPreset.version = 2;

        // Tags, when the save names them (a details dialog); otherwise the preset keeps its own.
        if (payload.contains("tags") && payload["tags"].is_array())
        {
            newPreset.tags.clear();

            for (const auto& tag : payload["tags"])
            {
                if (tag.is_string() && !tag.get<std::string>().empty())
                {
                    newPreset.tags.push_back(tag.get<std::string>());
                }
            }
        }

        // The input peak the preset was designed at, when the save sets it (the save dialog's
        // Apply Current); otherwise it keeps its own.
        if (const auto peak = payload.find("designedPeakInputDbfs"); peak != payload.end() && peak->is_number())
        {
            newPreset.designedPeakInputDbfs = peak->get<double>();
        }

        const auto currentChain = mPresetMixer.GetGlobalChainConfig();

        newPreset.global.inputTrim = currentChain.inputGain;
        newPreset.global.outputTrim = currentChain.outputGain;
        newPreset.global.transpose = GetGlobalTransposeFromChainConfig(currentChain);

        if (includeGlobalSignalChain)
        {
            if (payload.contains("globalSignalChain") && payload["globalSignalChain"].is_object())
            {
                newPreset.globalSignalChain = payload["globalSignalChain"].get<GlobalSignalChainConfig>();
            }
            else if (newPreset.globalSignalChain.has_value())
            {
                newPreset.globalSignalChain = newPreset.globalSignalChain.value();
            }
            else
            {
                newPreset.globalSignalChain = currentChain;
            }

            if (newPreset.globalSignalChain.has_value())
            {
                newPreset.globalSignalChain->inputGain = currentChain.inputGain;
                newPreset.globalSignalChain->outputGain = currentChain.outputGain;
            }
        }
        else
        {
            newPreset.globalSignalChain.reset();
        }

        if (importToLibrary)
        {
            if (!SaveUserPreset(newPreset))
            {
                ReportErrorToUI(Tr("engine.failedToSavePreset"), Tr("engine.couldNotWriteThePreset"));
                return;
            }

            TouchSharedSyncState({"presetLibrary"});
            InvalidateResourceUsageIndex();

            // Not presetSaved: the UI takes that for the active preset changing.
            nlohmann::json reply;
            reply["type"] = "presetImported";
            reply["preset"] = SerializePresetForUi(newPreset);
            reply["contents"] =
                PresetContentNames(mResourceLibrary, mBlendLibrary).Of(PresetStorage::ContentsOf(newPreset));
            SendMessageToUI(reply.dump());
            return;
        }

        const std::string requestedSceneId = payload.value("sceneId", mActiveSceneId);

        if (!SetPresetActiveScene(newPreset, requestedSceneId, &mActiveSceneId))
        {
            mActiveSceneId = GetDefaultPresetSceneId(newPreset);
        }

        AppendSessionLog("Hosted plugin preset save begin presetId=" + newPreset.id +
                         ", sourcePresetId=" + (sourcePresetId.empty() ? std::string{"<none>"} : sourcePresetId) +
                         ", beforeCapture=" + SummarizeHostedPluginState(newPreset));

        CaptureRuntimePluginStates(newPreset, sourcePresetId.empty() ? mActivePresetId : sourcePresetId);

        AppendSessionLog("Hosted plugin preset save captured presetId=" + newPreset.id +
                         ", afterCapture=" + SummarizeHostedPluginState(newPreset));

        if (!SaveUserPreset(newPreset))
        {
            ReportErrorToUI(Tr("engine.failedToSavePreset"), Tr("engine.couldNotWriteThePreset"));
            return;
        }

        AppendSessionLog("Hosted plugin preset save wrote presetId=" + newPreset.id +
                         ", state=" + SummarizeHostedPluginState(newPreset));

        // "Save as" mints a new preset id, but the running mixer slot is still keyed by the
        // old one and nothing re-applies the preset here. Left alone, the two drift apart:
        // runtime capture callbacks arrive tagged with the slot id and get dropped for not
        // matching mActivePresetId, while manual capture looks up the new id and finds no
        // instance at all. Re-key the slot instead of rebuilding it — a rebuild would tear
        // down every hosted plugin (and close its editor) as a side effect of saving.
        const std::string previousSlotId = mActivePresetId;

        if (!previousSlotId.empty() && previousSlotId != newPreset.id)
        {
            bool renamed = false;
            {
                std::lock_guard<std::mutex> lock(mDSPMutex);
                renamed = mPresetMixer.RenameActivePreset(previousSlotId, newPreset.id, newPreset.name);

                if (renamed)
                {
                    // The callbacks captured the old slot id by value, so they have to be
                    // re-bound or every capture would keep reporting the retired id.
                    AttachRuntimeConfigCallbacks(newPreset.id, newPreset);
                }
            }

            if (renamed)
            {
                // The slot's cache entry moves to the new id with it, and is filled in below.
                mMixerPresetJsonCache.erase(previousSlotId);
                mMixerPresetJsonCache.try_emplace(newPreset.id);
                AppendSessionLog("Mixer slot re-keyed after save from " + previousSlotId + " to " + newPreset.id);
            }
            else
            {
                AppendSessionLog("Mixer slot re-key skipped after save from " + previousSlotId + " to " + newPreset.id +
                                 " (slot not active or id already in use)");
            }
        }

        mActivePreset = newPreset;
        mActivePresetId = newPreset.id;
        MirrorActivePresetJson();
        mPendingStateBroadcast = true;

        if (!IsPresetArchiveSessionActive())
        {
            SaveAppSettings();
        }

        TouchSharedSyncState({"presetLibrary"});
        InvalidateResourceUsageIndex();
        ResetActivePresetBaseline();

        // File into the requested folder before broadcasting presetSaved so any listener that
        // immediately inspects presetFolders or reopens Edit sees the new preset in its folder.
        if (payload.contains("folderId") && payload["folderId"].is_string())
        {
            HandleMovePresetToFolderRequest({{"presetId", newPreset.id}, {"folderId", payload["folderId"]}});
        }

        nlohmann::json reply;
        reply["type"] = "presetSaved";
        reply["preset"] = SerializePresetForUi(newPreset);
        reply["contents"] =
            PresetContentNames(mResourceLibrary, mBlendLibrary).Of(PresetStorage::ContentsOf(newPreset));
        reply["sceneId"] = GetResolvedActiveSceneId();
        SendMessageToUI(reply.dump());
    }
    catch (const std::exception& e)
    {
        ReportErrorToUI(Tr("engine.failedToSavePreset"), e.what());
    }
}

void PluginController::HandleUpdatePresetDetailsRequest(const nlohmann::json& payload)
{
    const std::string presetId = payload.value("presetId", "");
    const std::string name = payload.value("name", "");

    if (name.empty())
    {
        ReportErrorToUI(Tr("engine.cannotSavePreset"), Tr("presets.presetNameIsRequired"));
        return;
    }

    auto stored = UserPresetExists(presetId) ? LoadUserPreset(presetId) : std::nullopt;

    if (!stored)
    {
        ReportErrorToUI(Tr("presets.presetNotFound"), presetId);
        return;
    }

    std::optional<std::vector<std::string>> tags;

    if (payload.contains("tags") && payload["tags"].is_array())
    {
        tags.emplace();

        for (const auto& tag : payload["tags"])
        {
            if (tag.is_string() && !tag.get<std::string>().empty())
            {
                tags->push_back(tag.get<std::string>());
            }
        }
    }

    const auto apply = [&](Preset& preset) {
        preset.name = name;
        preset.description = payload.value("description", preset.description);

        if (tags)
        {
            preset.tags = *tags;
        }
    };

    apply(*stored);

    if (!SaveUserPreset(*stored))
    {
        ReportErrorToUI(Tr("engine.failedToSavePreset"), Tr("engine.couldNotWriteThePreset"));
        return;
    }

    // The preset being edited takes the details as well, and so does what its changes are measured
    // against: a sound with unsaved changes still has them, and one without has none.
    if (mActivePreset && mActivePresetId == presetId)
    {
        apply(*mActivePreset);

        if (mActivePresetBaselinePreset)
        {
            apply(*mActivePresetBaselinePreset);
            mActivePresetBaselineStale = true;
        }

        {
            std::lock_guard<std::mutex> lock(mDSPMutex);
            mPresetMixer.RenameActivePreset(presetId, presetId, name);
        }

        MirrorActivePresetJson();
        mPendingStateBroadcast = true;
    }

    if (payload.contains("folderId") && payload["folderId"].is_string())
    {
        HandleMovePresetToFolderRequest({{"presetId", presetId}, {"folderId", payload["folderId"]}});
    }

    TouchSharedSyncState({"presetLibrary"});
    SendMessageToUI(nlohmann::json{
        {"type", "presetDetailsUpdated"},
        {"presetId", presetId},
        {"name", stored->name},
        {"description", stored->description},
        {"tags",
         stored->tags}}.dump());
    SendPresetListToUI();
}

void PluginController::HandleDeletePresetRequest(const nlohmann::json& payload)
{
    const std::string presetId = payload.value("presetId", "");

    if (presetId.empty())
    {
        return;
    }

    if (!UserPresetExists(presetId))
    {
        ReportErrorToUI(Tr("presets.presetNotFound"), presetId);
        return;
    }

    if (!DeleteUserPreset(presetId))
    {
        ReportErrorToUI(Tr("presets.failedToDeletePreset"), presetId);
        return;
    }

    InvalidateResourceUsageIndex();
    ForgetPresetAutomation(presetId);
    // Its folder no longer lists it (the UIs used to do this themselves).
    RemovePresetFromFolders(presetId);
    TouchSharedSyncState({"presetLibrary"});

    // Shared sync only reaches other instances; the UI that asked gets the new list too.
    SendPresetListToUI();
}

void PluginController::HandleGetPresetByIdRequest(const nlohmann::json& payload)
{
    const std::string presetId = payload.value("presetId", "");
    const std::string requestId = payload.value("requestId", "");

    if (presetId.empty())
    {
        return;
    }

    const auto aliasIt = mFactoryArchivePresetAliases.find(presetId);
    const std::string resolvedPresetId = aliasIt != mFactoryArchivePresetAliases.end() ? aliasIt->second : presetId;

    if (!IsFactoryPresetArchiveLoadingEnabled() && mTrackedFactoryArchivePresetIds.contains(resolvedPresetId))
    {
        nlohmann::json msg;
        msg["type"] = "error";
        msg["message"] = Tr("engine.presetUnavailable");
        msg["detail"] = Tr("engine.factoryPresetArchiveLoadingIs");

        if (!requestId.empty())
        {
            msg["requestId"] = requestId;
        }

        msg["presetId"] = presetId;
        SendMessageToUI(msg.dump());
        return;
    }

    const auto factoryPath = ResolveFactoryPresetDirectory(mHost, mResourceRoot) / (resolvedPresetId + ".json");

    std::optional<Preset> presetOpt = LoadUserPreset(resolvedPresetId);

    if (!presetOpt && std::filesystem::exists(factoryPath))
    {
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

    if (!presetOpt)
    {
        nlohmann::json msg;
        msg["type"] = "error";
        msg["message"] = Tr("presets.presetNotFound");
        msg["detail"] = presetId;

        if (!requestId.empty())
        {
            msg["requestId"] = requestId;
        }

        msg["presetId"] = presetId;
        SendMessageToUI(msg.dump());
        return;
    }

    nlohmann::json msg;
    msg["type"] = "presetData";
    msg["preset"] = SerializePresetForUi(*presetOpt);

    if (!requestId.empty())
    {
        msg["requestId"] = requestId;
    }

    msg["requestedPresetId"] = presetId;
    SendMessageToUI(msg.dump());
}

// ── Signal path editing handlers ───────────────────────────────────
// These handlers manipulate the signal graph nodes and edges.
// They will be ported from GuitarFXPlugin.cpp as the next step.

void PluginController::HandleGetPresetFoldersRequest()
{
    const auto payload = mPresetArchiveSession ? mPresetArchiveSession->folders
                                               : LoadUiStorageJson("preset-folders.json", nlohmann::json::object());
    nlohmann::json folders = payload.value("folders", nlohmann::json::array());
    std::string activeFolderId = payload.value("activeFolderId", "__all__");

    if (!IsPresetArchiveSessionActive() && !IsFactoryPresetArchiveLoadingEnabled() && folders.is_array())
    {
        nlohmann::json filtered = nlohmann::json::array();

        for (const auto& folder : folders)
        {
            if (!folder.is_object())
            {
                continue;
            }

            const std::string folderId = folder.value("id", "");

            if (IsFactoryArchiveFolderId(folderId))
            {
                continue;
            }

            filtered.push_back(folder);
        }

        if (IsFactoryArchiveFolderId(activeFolderId))
        {
            activeFolderId = "__all__";
        }

        folders = std::move(filtered);
    }

    nlohmann::json msg;
    msg["type"] = "presetFolders";
    msg["folders"] = std::move(folders);
    msg["activeFolderId"] = activeFolderId;
    SendMessageToUI(msg.dump());
}

void PluginController::HandleSetPresetFoldersRequest(const nlohmann::json& payload)
{
    nlohmann::json toStore = nlohmann::json::object();
    toStore["folders"] = payload.value("folders", nlohmann::json::array());
    toStore["activeFolderId"] = payload.value("activeFolderId", "__all__");

    // A session's folders are its own, and go with it.
    if (mPresetArchiveSession)
    {
        mPresetArchiveSession->folders = std::move(toStore);
        return;
    }

    SaveUiStorageJson("preset-folders.json", toStore);
}

void PluginController::HandleGetPresetFavoritesRequest()
{
    const auto payload = LoadUiStorageJson("preset-favorites.json", nlohmann::json::object());
    nlohmann::json msg;
    msg["type"] = "presetFavorites";
    msg["favorites"] = payload.value("favorites", nlohmann::json::array());
    SendMessageToUI(msg.dump());
}

void PluginController::HandleSetPresetFavoritesRequest(const nlohmann::json& payload)
{
    nlohmann::json toStore = nlohmann::json::object();
    toStore["favorites"] = payload.value("favorites", nlohmann::json::array());
    SaveUiStorageJson("preset-favorites.json", toStore);
}

void PluginController::HandleGetPresetRatingsRequest()
{
    const auto payload = LoadUiStorageJson("preset-ratings.json", nlohmann::json::object());
    nlohmann::json msg;
    msg["type"] = "presetRatings";
    msg["ratings"] = payload.value("ratings", nlohmann::json::object());
    SendMessageToUI(msg.dump());
}

void PluginController::HandleSetPresetRatingsRequest(const nlohmann::json& payload)
{
    nlohmann::json toStore = nlohmann::json::object();
    toStore["ratings"] = payload.value("ratings", nlohmann::json::object());
    SaveUiStorageJson("preset-ratings.json", toStore);
}

void PluginController::HandleGetSetlistsRequest()
{
    const auto payload = LoadUiStorageJson("setlists.json", nlohmann::json::object());
    nlohmann::json msg;
    msg["type"] = "setlists";
    msg["setlists"] = payload.value("setlists", nlohmann::json::array());
    msg["activeSetlistId"] = payload.value("activeSetlistId", "");
    // A UI that has just opened marks the pad the player was on.
    msg["cursorIndex"] = payload.value("cursorIndex", 0);
    SendMessageToUI(msg.dump());
}

void PluginController::HandleSetSetlistsRequest(const nlohmann::json& payload)
{
    nlohmann::json toStore = nlohmann::json::object();
    toStore["setlists"] = payload.value("setlists", nlohmann::json::array());
    toStore["activeSetlistId"] = payload.value("activeSetlistId", "");
    toStore["bankSize"] = payload.value("bankSize", 8);
    toStore["cursorIndex"] = payload.value("cursorIndex", 0);
    mSetlistBankSize = payload.value("bankSize", 8);
    mSetlistCursorIndex = payload.value("cursorIndex", 0);
    SaveUiStorageJson("setlists.json", toStore);
}

// ════════════════════════════════════════════════════════════════════
// Applying a preset to the running engine
// ════════════════════════════════════════════════════════════════════

std::string PluginController::PreparePresetForEngine(Preset& preset, const std::string& sceneId,
                                                     const GlobalSignalChainConfig& chainConfig)
{
    NormalizePresetScenes(preset);
    std::string resolvedSceneId = sceneId;

    if (!SetPresetActiveScene(preset, resolvedSceneId, &resolvedSceneId))
    {
        resolvedSceneId = GetDefaultPresetSceneId(preset);
    }

    for (auto& node : preset.graph.nodes)
    {
        RefreshWasmNodeDescriptor(node);
    }

    for (auto& node : preset.graph.nodes)
    {
        if (!IsNamEffectType(node.type))
        {
            continue;
        }

        // Strip legacy NAM level params; replaced by single useCalibration toggle.
        node.params.erase("autoLevelInput");
        node.params.erase("autoLevelOutput");
        node.params.erase("useNamInputMetadata");
        node.params.erase("clampAutoGain");
        node.params.erase("useAutoLevel");
        ClearNamCalibrationParams(node);

        if (!node.params.contains("useCalibration"))
        {
            node.params["useCalibration"] = 1.0;
        }
    }

    // Hydrate blend node resources (model refs + blendMode) from the blend library.
    // This must run before the executor is built so that CreateProcessors -> LoadResources
    // can resolve NAM model paths for MultiModelNAMAmpEffect. Without it, blend nodes added
    // or replaced via the signal path UI have empty resources, leaving the effect in
    // passthrough mode (no models loaded -> input/output gain and blend selection have no effect).
    ApplyBlendDefinitions(preset);

    TryRemapHostedPluginResources(preset);
    EnsurePresetBoundaryGainNodes(preset);

    // The preset records the global chain in force; it never sets it (see ApplyPreset).
    preset.global.inputTrim = chainConfig.inputGain;
    preset.global.outputTrim = chainConfig.outputGain;
    preset.globalSignalChain = chainConfig;
    return resolvedSceneId;
}

void PluginController::ApplyPreset(const Preset& preset)
{
    // Initialize() in a DAW: the working copy now, the engine later (see mDeferredStartupPreset).
    if (mDeferStartupBuild)
    {
        auto chainConfig = mPresetMixer.GetGlobalChainConfig();
        Preset normalizedPreset = preset;
        const std::string resolvedSceneId = PreparePresetForEngine(normalizedPreset, mActiveSceneId, chainConfig);
        std::string presetJson = PresetStorage::SerializeToJson(normalizedPreset);
        std::lock_guard<std::mutex> lock(mDSPMutex);
        mActiveSceneId = resolvedSceneId;
        mActivePreset = std::move(normalizedPreset);
        mActivePresetJson = std::move(presetJson);
        mDeferredStartupPreset = preset;
        return;
    }

    // Anything applied supersedes a start-up preset still waiting to be built.
    mDeferredStartupPreset.reset();

    // === Phase 1: Normalize and prepare preset data — no DSP lock needed. ===
    // All work here modifies local copies only; the audio thread is unaffected.
    //
    // Global settings (gate, transpose, EQ, doubler, limiter) must never come from presets.
    // They are per-instance state and come from app settings (standalone) or host state (plugin).
    // Preserve current global FX state when loading a preset—ignore any preset-level overrides.
    auto chainConfig = mPresetMixer.GetGlobalChainConfig();

    if (mHost.IsStandalone())
    {
        const StoredInputMode stored = ReadStoredInputMode(mAppSettings);
        chainConfig.monoMode = stored.monoMode;
        chainConfig.inputChannel = stored.inputChannel;
        chainConfig.dualMono = stored.dualMono;
    }

    Preset normalizedPreset = preset;
    const std::string resolvedSceneId = PreparePresetForEngine(normalizedPreset, mActiveSceneId, chainConfig);
    const std::string initialSlotId = normalizedPreset.id.empty() ? "p1" : normalizedPreset.id;
    std::string newPresetJson = PresetStorage::SerializeToJson(normalizedPreset); // moved in under the lock

    // === Phase 2: Build the new executors off the DSP lock. ===
    // This is the expensive step: effect processors are created, resources loaded
    // (e.g. NAM model weights read from disk), and Prepare() called on each node.
    // The audio thread continues processing the current preset uninterrupted.
    //
    // How long the outgoing preset may ring on is resolved here rather than once at
    // startup: it is a bar count, so it only becomes a number of seconds against the
    // tempo the player is on right now.
    UpdatePresetSwapTailBudget();
    mPresetMixer.PreparePresetSwap(normalizedPreset, initialSlotId, normalizedPreset.name);

    // Global chains are staged the same way. This is almost always a no-op: global FX are
    // per-instance state that never comes from a preset, so chainConfig normally matches the
    // running config exactly and no rebuild is staged at all.
    mPresetMixer.PrepareGlobalChainSwap(chainConfig);

    // === Phase 3: Atomic swap under the DSP lock (fast). ===
    // The lock is held only for lightweight state updates and the instance swap. The new
    // preset, its JSON and the slot cache (keyed by the real preset ID so the UI can map the
    // mixer tab to its presetCache entry) are built above and moved in, and what they replace
    // is moved out into these, to be freed after the lock is released: a preset carrying
    // hosted-plugin state can run to megabytes, and copying or freeing that under the lock
    // silences the audio thread.
    std::map<std::string, std::string> presetJsonCache{{initialSlotId, newPresetJson}};
    std::optional<Preset> replacedPreset;
    std::string replacedPresetJson;

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);

        mActiveSceneId = resolvedSceneId;

        // Install the global chains staged above. Construction already happened off the
        // lock; this is a pointer-level swap plus the scalar input/output settings.
        mPresetMixer.CommitGlobalChainSwap();

        replacedPreset = std::exchange(mActivePreset, std::move(normalizedPreset));
        replacedPresetJson = std::exchange(mActivePresetJson, std::move(newPresetJson));
        mMixerPresetJsonCache.swap(presetJsonCache);
        mPresetMixer.CommitPresetSwap(); // Fast: swap mPendingInstance into mInstances + schedule fade-in
        AttachRuntimeConfigCallbacks(initialSlotId, *mActivePreset);

        // Register tuner callback
        mPresetMixer.SetTunerCallback([this](const MultiPresetMixer::TunerResult& result) {
            mTuner->PostReading({
                result.noteName,
                result.octave,
                result.frequency,
                result.centOffset,
                result.confidence,
                result.detected,
                result.levelDb,
                result.hasChroma,
                result.chroma,
            });
        });

        // Apply global interface calibration level to all calibratable NAM
        // effect nodes (overrides preset params; calibrationInputLevel is not
        // stored in preset data).
        InjectNamInterfaceCalibrationIntoSlot(initialSlotId, *mActivePreset);
    }

    // A rebuild of the preset already running (a chain edit, a scene) carries its hosted
    // plugins over from the chain it replaced, rather than having made each one again.
    mPresetMixer.CompleteInstanceHandOvers();
    // The swap left this preset the only one in the mix.
    mUnfocusedRigBaselines.clear();
    NotifyHostStateChanged();
}

void PluginController::BuildDeferredStartupPreset()
{
    if (!mDeferredStartupPreset)
    {
        return;
    }

    const Preset preset = std::move(*mDeferredStartupPreset);
    mDeferredStartupPreset.reset();

    struct BuildingScope
    {
        bool& flag;

        explicit BuildingScope(bool& f) : flag(f)
        {
            flag = true;
        }

        ~BuildingScope()
        {
            flag = false;
        }
    };

    const BuildingScope building{mBuildingDeferredStartupPreset};
    ApplyPreset(preset);
    mPendingStateBroadcast = true;
}

std::optional<Preset> PluginController::LoadUserPreset(const std::string& presetId) const
{
    // A preset-archive session is a sandbox: its presets live in a throwaway
    // directory and completely shadow the real library for the duration, so they
    // are read from files and never enter the store.
    if (IsPresetArchiveSessionActive())
    {
        return PresetStorage::LoadFromFile(GetEffectiveUserPresetDirectory() / (presetId + ".json"));
    }

    return PresetStorage::LoadFromStore(Store(), presetId);
}

std::vector<Preset> PluginController::LoadAllUserPresets() const
{
    if (IsPresetArchiveSessionActive())
    {
        return PresetStorage::LoadAllFromDirectory(GetEffectiveUserPresetDirectory());
    }

    return PresetStorage::LoadAllFromStore(Store());
}

bool PluginController::SaveUserPreset(const Preset& preset)
{
    // Each model and IR is saved with what the library knows of it, so the preset can still
    // name, find or fetch it if the library entry goes.
    Preset stamped = preset;
    StampResourceSources(stamped, mResourceLibrary);

    if (IsPresetArchiveSessionActive())
    {
        const auto sessionDir = GetEffectiveUserPresetDirectory();
        [[maybe_unused]] const auto ensuredSessionDir = mFileSystem.EnsureDirectory(sessionDir);
        return PresetStorage::SaveToFile(stamped, sessionDir / (stamped.id + ".json"));
    }

    return PresetStorage::SaveToStore(Store(), stamped);
}

bool PluginController::DeleteUserPreset(const std::string& presetId)
{
    if (IsPresetArchiveSessionActive())
    {
        std::error_code ec;
        return std::filesystem::remove(GetEffectiveUserPresetDirectory() / (presetId + ".json"), ec) && !ec;
    }

    return PresetStorage::RemoveFromStore(Store(), presetId);
}

bool PluginController::UserPresetExists(const std::string& presetId) const
{
    if (IsPresetArchiveSessionActive())
    {
        std::error_code ec;
        return std::filesystem::exists(GetEffectiveUserPresetDirectory() / (presetId + ".json"), ec);
    }

    return PresetStorage::ExistsInStore(Store(), presetId);
}

std::optional<Preset> PluginController::LoadPresetById(const std::string& presetId) const
{
    if (presetId.empty())
    {
        return std::nullopt;
    }

    const auto aliasIt = mFactoryArchivePresetAliases.find(presetId);
    const std::string resolvedPresetId = aliasIt != mFactoryArchivePresetAliases.end() ? aliasIt->second : presetId;

    if (!IsFactoryPresetArchiveLoadingEnabled() && mTrackedFactoryArchivePresetIds.contains(resolvedPresetId))
    {
        return std::nullopt;
    }

    std::optional<Preset> presetOpt = LoadUserPreset(resolvedPresetId);

    if (IsPresetArchiveSessionActive())
    {
        return presetOpt;
    }

    if (!presetOpt)
    {
        const auto factoryPath = ResolveFactoryPresetDirectory(mHost, mResourceRoot) / (resolvedPresetId + ".json");
        presetOpt = PresetStorage::LoadFromFile(factoryPath);
    }

    if (!presetOpt)
    {
        const auto archiveIt = mFactoryArchivePresets.find(resolvedPresetId);

        if (archiveIt != mFactoryArchivePresets.end())
        {
            presetOpt = archiveIt->second;
        }
    }

    return presetOpt;
}

std::optional<std::string> PluginController::FindPresetIdByTitle(const std::string& presetTitle) const
{
    const std::string normalizedTitle = NormalizePresetTitle(presetTitle);

    if (normalizedTitle.empty())
    {
        return std::nullopt;
    }

    return FindPresetIdWhere(
        [&](const Preset& preset) { return NormalizePresetTitle(preset.name) == normalizedTitle; });
}

std::optional<std::string> PluginController::FindPresetIdWhere(const std::function<bool(const Preset&)>& matches) const
{
    const bool factoryArchiveLoadingEnabled = IsFactoryPresetArchiveLoadingEnabled();

    for (const auto& preset : LoadAllUserPresets())
    {
        if (!factoryArchiveLoadingEnabled && mTrackedFactoryArchivePresetIds.contains(preset.id))
        {
            continue;
        }

        if (matches(preset))
        {
            return preset.id;
        }
    }

    if (IsPresetArchiveSessionActive())
    {
        return std::nullopt;
    }

    const auto factoryPath = ResolveFactoryPresetDirectory(mHost, mResourceRoot);

    if (std::filesystem::exists(factoryPath))
    {
        for (const auto& entry : std::filesystem::directory_iterator(factoryPath))
        {
            if (entry.path().extension() != ".json")
            {
                continue;
            }

            const auto presetOpt = PresetStorage::LoadFromFile(entry.path());

            if (presetOpt && matches(*presetOpt))
            {
                return presetOpt->id;
            }
        }
    }

    if (factoryArchiveLoadingEnabled)
    {
        for (const auto& [presetId, preset] : mFactoryArchivePresets)
        {
            if (matches(preset))
            {
                return presetId;
            }
        }
    }

    return std::nullopt;
}

bool PluginController::TryLoadConfiguredDefaultPreset()
{
    const std::string configuredTitle = guitarfx::config::kDefaultStartupPresetTitle;

    if (NormalizePresetTitle(configuredTitle).empty())
    {
        return false;
    }

    const auto presetId = FindPresetIdByTitle(configuredTitle);

    if (!presetId)
    {
        AppendSessionLog("Configured default preset title not found: " + configuredTitle);
        return false;
    }

    return TryActivateStartupPreset(*presetId, "configured default preset");
}

bool PluginController::TryActivateStartupPreset(const std::string& presetId, const std::string& logLabel)
{
    const auto presetOpt = LoadPresetById(presetId);

    if (!presetOpt)
    {
        AppendSessionLog("The " + logLabel + " could not be loaded: " + presetId);
        return false;
    }

    mActivePresetId = presetId;
    mActivePreset = *presetOpt;
    mActivePresetJson = PresetStorage::SerializeToJson(*presetOpt);
    ApplyPreset(*presetOpt);
    AppendSessionLog("Loaded " + logLabel + ": " + presetOpt->name);
    return true;
}

void PluginController::LoadFallbackPreset()
{
    if (TryLoadConfiguredDefaultPreset())
    {
        return;
    }

    if (const auto firstId = FindPresetIdWhere([](const Preset&) { return true; });
        firstId && TryActivateStartupPreset(*firstId, "first available preset"))
    {
        return;
    }

    ActivateNewPreset();
    AppendSessionLog("No preset to restore; started a new preset");
}

void PluginController::RememberActivePresetAsLast()
{
    // "preview-" is the id the tone-sharing panel gives a preview (toneSharingPanel/preview.ts):
    // it is never saved, so remembering it would leave nothing to restore.
    if (!mHost.IsStandalone() || IsPresetArchiveSessionActive() || mActivePresetId.rfind("preview-", 0) == 0)
    {
        return;
    }

    mAppSettings["lastPresetId"] = mActivePresetId;
    SaveAppSettings();
}
} // namespace guitarfx
