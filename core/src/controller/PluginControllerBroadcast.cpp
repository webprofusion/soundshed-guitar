/**
 * PluginControllerBroadcast.cpp - Pushing engine state out to the UI.
 *
 * BroadcastState is the full snapshot; the Send*ToUI helpers are the targeted
 * updates. The rate-limited ones (diagnostics, performance, spatial position)
 * pair a Request* that marks work pending with a TrySendPending* that the idle
 * loop calls, so a fast-moving value cannot flood the IPC channel.
 */

#include "PluginController.h"

#include "controller/MetronomeService.h"

#include "dsp/effects/InputAnalyzerEffect.h"
#include "presets/CompositePresetStorage.h"

#include "controller/internal/ControllerUtils.h"
#include "controller/internal/HostedPluginSupport.h"
#include "controller/internal/PresetArchiveSupport.h"
#include "controller/internal/PresetContentNames.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "i18n/Strings.h"
#include "presets/PresetStorage.h"
#include "resources/ResourceLibrary.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdlib>
#include <unordered_map>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
/// The languages to choose from in Settings: the test language only in a Debug build, or where
/// SOUNDSHED_TEST_LANGUAGE is set.
nlohmann::json LanguagesToOffer()
{
#if defined(NDEBUG)
    const bool offerTest = std::getenv("SOUNDSHED_TEST_LANGUAGE") != nullptr;
#else
    const bool offerTest = true;
#endif
    auto languages = nlohmann::json::array();

    for (const auto& language : Languages())
    {
        if (!language.test || offerTest)
        {
            languages.push_back({{"code", language.code}, {"name", language.name}});
        }
    }

    return languages;
}
} // namespace

void PluginController::SendCompositePresetListToUI()
{
    const auto presets = CompositePresetStorage::ListAllFromStore(Store());
    nlohmann::json msg;
    msg["type"] = "compositePresetList";
    nlohmann::json arr = nlohmann::json::array();

    for (const auto& cp : presets)
    {
        arr.push_back(nlohmann::json(cp));
    }

    msg["compositePresets"] = std::move(arr);
    SendMessageToUI(msg.dump());
}

void PluginController::SendResourceLibraryToUI(bool onlyIfChanged, bool includeUsageAndDiskStats)
{
    if (!mUIReady)
    {
        return;
    }

    const auto revision = mResourceLibrary.GetRevision();

    if (onlyIfChanged && mResourceLibraryRevisionSent == revision)
    {
        return;
    }

    // Skip cross-preset usage scan and per-file disk stats on initial startup broadcast so `state`
    // reaches the UI immediately; `requestResourceLibrary` sends full usage and storage stats.
    nlohmann::json libraryInfo = nlohmann::json::object();
    auto allResources = mResourceLibrary.GetAllResources();
    libraryInfo["totalCount"] = allResources.size();

    struct UsageList
    {
        std::vector<std::string> names;
        std::vector<ResourceUse> items;
        int totalCount = 0;
    };

    std::unordered_map<std::string, UsageList> usageByKey;

    if (includeUsageAndDiskStats)
    {
        ForEachResourceUse(StoredUseSource::UsageIndex, [&](const std::string& key, const ResourceUse& use) {
            auto& slot = usageByKey[key];
            const bool seen = std::any_of(slot.items.begin(), slot.items.end(), [&](const ResourceUse& existing) {
                return existing.kind == use.kind && existing.id == use.id && existing.name == use.name;
            });

            if (!seen)
            {
                ++slot.totalCount;
                slot.items.push_back(use);
                const std::string label = (use.kind == "blend" ? "Blend: " : "") + use.name;

                if (slot.names.size() < 8 && std::find(slot.names.begin(), slot.names.end(), label) == slot.names.end())
                {
                    slot.names.push_back(label);
                }
            }
        });
    }

    std::error_code canonEc;
    const auto appDataContentRoot = std::filesystem::weakly_canonical(ResolveResourcesRoot() / "content", canonEc);
    const auto appDataContentNorm = [&]() {
        std::string s =
            util::PathToUtf8(canonEc ? (ResolveResourcesRoot() / "content").lexically_normal() : appDataContentRoot);
        std::replace(s.begin(), s.end(), '\\', '/');

        while (s.size() > 1 && s.back() == '/')
        {
            s.pop_back();
        }

        std::transform(s.begin(), s.end(), s.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        return s;
    }();
    const auto isUnderAppData = [&](const std::filesystem::path& p) -> bool {
        if (p.empty() || appDataContentNorm.empty())
        {
            return false;
        }

        std::string s = util::PathToUtf8(p.lexically_normal());
        std::replace(s.begin(), s.end(), '\\', '/');
        std::transform(s.begin(), s.end(), s.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        return s.size() > appDataContentNorm.size() && s.rfind(appDataContentNorm, 0) == 0 &&
               s[appDataContentNorm.size()] == '/';
    };

    std::uint64_t appDataTotalBytes = 0;
    std::uint64_t appDataNamBytes = 0;
    std::uint64_t appDataIrBytes = 0;
    std::uint64_t appDataUnusedBytes = 0;
    std::uint64_t appDataUnusedNamBytes = 0;
    std::uint64_t appDataUnusedIrBytes = 0;
    int appDataUnusedCount = 0;

    for (const auto& resource : allResources)
    {
        const std::string type = resource.type;

        if (!libraryInfo.contains(type) || !libraryInfo[type].is_array())
        {
            libraryInfo[type] = nlohmann::json::array();
        }

        nlohmann::json entry;
        entry["id"] = resource.id;
        entry["name"] = resource.name;
        entry["category"] = resource.category;
        entry["description"] = resource.description;
        entry["tags"] = resource.tags;
        entry["filePath"] = resource.filePath.empty() ? "" : util::PathToUtf8(resource.filePath);
        entry["hash"] = resource.hash;

        if (!resource.metadata.empty())
        {
            entry["metadata"] = resource.metadata;
        }

        const bool hasPath = !resource.filePath.empty();
        bool exists = hasPath;
        std::uint64_t fileSize = 0;
        const bool inAppData = hasPath && isUnderAppData(resource.filePath);

        if (includeUsageAndDiskStats)
        {
            std::error_code existsEc;
            exists = hasPath && std::filesystem::exists(resource.filePath, existsEc) && !existsEc;

            if (exists)
            {
                std::error_code sizeEc;
                const auto sz = std::filesystem::file_size(resource.filePath, sizeEc);

                if (!sizeEc)
                {
                    fileSize = static_cast<std::uint64_t>(sz);
                }
            }

            const auto usageIt = usageByKey.find(type + ":" + resource.id);
            const bool inUse = usageIt != usageByKey.end() && usageIt->second.totalCount > 0;
            entry["inUse"] = inUse;

            if (inUse)
            {
                entry["usedBy"] = usageIt->second.names;
                entry["usedByCount"] = usageIt->second.totalCount;
                nlohmann::json itemsJson = nlohmann::json::array();

                for (const auto& u : usageIt->second.items)
                {
                    nlohmann::json item = {{"kind", u.kind}, {"id", u.id}, {"name", u.name}};

                    if (!u.effectType.empty())
                    {
                        item["effectType"] = u.effectType;
                    }

                    itemsJson.push_back(std::move(item));
                }

                entry["usedByItems"] = std::move(itemsJson);
            }

            if (inAppData && (type == "nam" || type == "ir"))
            {
                appDataTotalBytes += fileSize;
                (type == "nam" ? appDataNamBytes : appDataIrBytes) += fileSize;

                if (!inUse)
                {
                    ++appDataUnusedCount;
                    appDataUnusedBytes += fileSize;
                    (type == "nam" ? appDataUnusedNamBytes : appDataUnusedIrBytes) += fileSize;
                }
            }
        }

        entry["fileMissing"] = !(hasPath && exists);
        entry["fileSizeBytes"] = fileSize;
        entry["inAppData"] = inAppData;
        libraryInfo[type].push_back(entry);
    }

    if (includeUsageAndDiskStats)
    {
        libraryInfo["storage"] = {
            {"appDataTotalBytes", appDataTotalBytes},
            {"appDataNamBytes", appDataNamBytes},
            {"appDataIrBytes", appDataIrBytes},
            {"appDataUnusedBytes", appDataUnusedBytes},
            {"appDataUnusedNamBytes", appDataUnusedNamBytes},
            {"appDataUnusedIrBytes", appDataUnusedIrBytes},
            {"appDataUnusedCount", appDataUnusedCount},
        };
    }

    nlohmann::json msg;
    msg["type"] = "resourceLibrary";
    msg["revision"] = revision;
    msg["resourceLibrary"] = std::move(libraryInfo);
    SendMessageToUI(msg.dump());
    mResourceLibraryRevisionSent = revision;
}

void PluginController::BroadcastState(StateScope scope)
{
    if (!mUIReady)
    {
        return;
    }

    const bool full = scope == StateScope::Full;

    nlohmann::json state;
    state["type"] = "state";

    // Current preset
    if (mActivePreset)
    {
        SyncActivePresetSceneGraph();
        // Refresh the dirty flag synchronously before broadcasting so edits that queue a
        // preset-only broadcast (e.g. toggling bypass) never echo a stale throttled false.
        mNextDirtyCheckSeconds = 0.0;
        UpdateActivePresetDirty();
        state["preset"] = SerializePresetForUi(*mActivePreset);
        state["activePresetId"] = mActivePresetId;
        state["activeSceneId"] = GetResolvedActiveSceneId();
        state["activePresetDirty"] = mActivePresetDirty;
    }

    state["outputMuted"] = mOutputMuted;

    // App settings — UI reads "appSettings". Applying them re-runs the demo-audio, recents,
    // tone-sharing and update-check passes and echoes an input-mode message back to us, so
    // this is deliberately not resent on a preset switch.
    if (full)
    {
        state["appSettings"] = mAppSettings;
    }

    // Always sent: the UI clears its archive-session state when this key is absent.
    state["presetArchiveSession"] = {{"active", IsPresetArchiveSessionActive()}};

    if (mPresetArchiveSession)
    {
        state["presetArchiveSession"]["archiveName"] = mPresetArchiveSession->archiveName;
        state["presetArchiveSession"]["archiveKey"] = mPresetArchiveSession->archiveKey;
        state["presetArchiveSession"]["presetCount"] = mPresetArchiveSession->presetCount;
    }

    // UI settings — UI reads "uiSettings"
    if (full)
    {
        state["uiSettings"] = mUiSettings;
    }

    // UI view state — UI reads "uiViewState"
    if (full)
    {
        state["uiViewState"] = mUiViewState;
    }

    // Global chain — UI reads "globalSignalChain". Always sent: the UI asks for it with a
    // round trip when the key is missing, which would cost more than including it.
    auto chainConfig = mPresetMixer.GetGlobalChainConfig();
    state["globalSignalChain"] = chainConfig;

    // The resource library is not part of the state: it goes as its own message, below, and
    // only when it changed since this page last received it.

    // Active preset IDs — UI reads "activePresetIds" as string array
    const auto slotConfigs = SnapshotActivePresetConfigs();
    nlohmann::json activePresetIds = nlohmann::json::array();

    for (const auto& cfg : slotConfigs)
    {
        activePresetIds.push_back(cfg.id);
    }

    state["activePresetIds"] = activePresetIds;

    // Mixer snapshot
    nlohmann::json mixer = nlohmann::json::object();
    mixer["masterGain"] = mPresetMixer.GetMasterGain();
    mixer["mixGainDb"] = mPresetMixer.GetMixGainDb();
    mixer["limiterEnabled"] = mPresetMixer.IsLimiterEnabled();
    // What this instance runs, which in a plugin can differ from the setting (new instances only).
    mixer["monoOutputUnity"] = mPresetMixer.IsMonoOutputUnity();
    mixer["activePresetIds"] = activePresetIds;
    nlohmann::json presetConfigs = nlohmann::json::object();

    for (const auto& cfg : slotConfigs)
    {
        presetConfigs[cfg.id] = {{"name", cfg.name},
                                 {"mix", cfg.mix},
                                 {"pan", cfg.pan},
                                 {"mute", cfg.mute},
                                 {"solo", cfg.solo},
                                 {"inputSource", PresetInputSourceToString(cfg.inputSource)},
                                 {"unsaved", IsRigDirty(cfg.id)}};
    }

    mixer["presets"] = std::move(presetConfigs);

    // Full preset graphs so the UI can display the signal chain for every mixer slot.
    nlohmann::json presetGraphs = nlohmann::json::object();

    for (const auto& cfg : slotConfigs)
    {
        const auto& id = cfg.id;
        auto it = mMixerPresetJsonCache.find(id);

        if (it != mMixerPresetJsonCache.end())
        {
            try
            {
                presetGraphs[id] = nlohmann::json::parse(it->second);
            }
            catch (...)
            {
            }
        }
    }

    mixer["presetGraphs"] = std::move(presetGraphs);
    state["mixer"] = std::move(mixer);

    // Everything below is app-wide state that a preset or scene switch cannot change.
    if (full)
    {
        // Metronome
        nlohmann::json metronome;
        metronome["bpm"] = GetEffectiveTempoBpm();
        metronome["editable"] = mHost.IsStandalone();
        metronome["source"] = mHost.IsStandalone() ? "app" : "host";
        mMetronome->AppendStateTo(metronome);
        state["metronome"] = std::move(metronome);

        // Environment
        state["environment"] = {
            {"standalone", mHost.IsStandalone()},
            {"audioDeviceSettings", mHost.SupportsAudioDeviceSettings()},
            {"midiDeviceSettings", mHost.SupportsMidiDeviceSettings()},
            {"nativeEditor", mHost.SupportsNativeEditor()},
            {"nativeEditorOnly", mHost.NativeEditorOnly()},
            {"compareEditors", mHost.SupportsEditorComparison()},
            {"language", CurrentLanguage()},
            {"languages", LanguagesToOffer()},
            {"version", GUITARFX_APP_VERSION},
#if defined(_WIN32)
            {"os", "Windows"},
#elif defined(__APPLE__)
            {"os", "macOS"},
#elif defined(__linux__)
            {"os", "Linux"},
#else
            {"os", "Unknown"},
#endif
#if defined(_M_ARM64EC)
            // Before x64: MSVC defines _M_X64 for ARM64EC too. The machine is arm64, and the
            // update check picks an installer by this.
            {"cpu", "arm64"},
#elif defined(__x86_64__) || defined(_M_X64)
            {"cpu", "x64"},
#elif defined(__i386__) || defined(_M_IX86)
            {"cpu", "x86"},
#elif defined(__aarch64__) || defined(_M_ARM64)
            {"cpu", "arm64"},
#else
            {"cpu", "Unknown"},
#endif
        };

        // The demo audio clips (ui/demo/clips.json), for every UI's clip picker.
        state["demoClips"] = LoadDemoClipManifest();

        // Blend library
        state["blendLibrary"] = mBlendLibrary;

        // Saved custom effects library
        {
            nlohmann::json customEffects = nlohmann::json::array();

            for (const auto& entry : mCustomEffectLibrary.GetAllEntries())
            {
                customEffects.push_back(SerializeCustomEffectLibraryEntry(entry));
            }

            state["customEffectLibrary"] = std::move(customEffects);
        }

        // Riff library
        {
            std::lock_guard<std::mutex> riffLock(mRiffLibraryMutex);
            state["riffLibrary"] = mRiffLibraryIndex;
        }

        // Automation slots
        state["automation"] = mAutomationSlots.GetSlotsJson();
    }

    // Whatever the scope: an edit that only asks for a preset broadcast can still have added to
    // the library (a node pointed at a new file). Sent first, so the chain the state draws can
    // name its resources. Omit cross-preset usage and disk stats until the usage index is warm
    // so startup broadcasts stay under ~20 ms.
    SendResourceLibraryToUI(true, mResourceUsageDiskIndexValid);
    SendMessageToUI(state.dump());

    // Also send supplementary data. Both are static libraries, not preset state.
    if (full)
    {
        SendCompositeLibraryToUI();
        SendEffectCatalogToUI();
    }

    // Notify the host of any latency change now that the graph is settled.
    UpdateHostLatency();
}

void PluginController::SendGlobalChainStateToUI()
{
    nlohmann::json msg;
    msg["type"] = "globalChain";
    msg["config"] = mPresetMixer.GetGlobalChainConfig();
    SendMessageToUI(msg.dump());
}

void PluginController::SendCompositeLibraryToUI()
{
    nlohmann::json msg;
    msg["type"] = "compositeLibrary";
    nlohmann::json defs = nlohmann::json::array();

    for (const auto& def : mCompositeLibrary.GetAllDefinitions())
    {
        defs.push_back(SerializeCompositeEffectDefinition(def));
    }

    msg["definitions"] = defs;
    SendMessageToUI(msg.dump());
}

void PluginController::SendCustomEffectLibraryToUI()
{
    nlohmann::json msg;
    msg["type"] = "customEffectLibrary";
    nlohmann::json entries = nlohmann::json::array();

    for (const auto& entry : mCustomEffectLibrary.GetAllEntries())
    {
        entries.push_back(SerializeCustomEffectLibraryEntry(entry));
    }

    msg["entries"] = std::move(entries);
    SendMessageToUI(msg.dump());
}

void PluginController::SendEffectCatalogToUI()
{
    auto& registry = EffectRegistry::Instance();
    auto types = registry.GetAllTypes();

    nlohmann::json msg;
    msg["type"] = "effectCatalog";
    nlohmann::json catalog = nlohmann::json::array();

    for (const auto& info : types)
    {
        nlohmann::json entry;
        entry["type"] = info.type;
        entry["name"] = info.displayName;
        entry["category"] = info.category;
        entry["requiresResource"] = info.requiresResource;

        if (!info.resourceType.empty())
        {
            entry["resourceType"] = info.resourceType;
        }

        if (!info.resourceFilterHint.empty())
        {
            entry["resourceFilterHint"] = info.resourceFilterHint;
        }

        nlohmann::json params = nlohmann::json::array();

        for (const auto& p : info.parameters)
        {
            params.push_back(SerializeEffectParameter(p));
        }

        entry["parameters"] = params;

        if (!info.presets.empty())
        {
            nlohmann::json presets = nlohmann::json::array();

            for (const auto& preset : info.presets)
            {
                presets.push_back({
                    {"id", preset.id},
                    {"name", preset.displayName},
                    {"source", preset.isFactory ? "factory" : "custom"},
                    {"parameters", preset.parameters},
                    {"parameterOrder", preset.parameterOrder},
                });
            }

            entry["presets"] = std::move(presets);
        }

        if (!info.exposedResources.empty())
        {
            nlohmann::json exposedResources = nlohmann::json::array();

            for (const auto& er : info.exposedResources)
            {
                nlohmann::json resource;
                resource["resourceId"] = er.resourceId;
                resource["displayName"] = er.displayName;
                resource["nodeId"] = er.nodeId;
                resource["resourceType"] = er.resourceType;
                resource["resourceIndex"] = er.resourceIndex;
                resource["allowBrowseFile"] = er.allowBrowseFile;

                if (!er.parameterId.empty())
                {
                    resource["parameterId"] = er.parameterId;
                }

                if (er.parameterValue.has_value())
                {
                    resource["parameterValue"] = *er.parameterValue;
                }

                exposedResources.push_back(resource);
            }

            entry["exposedResources"] = exposedResources;
        }
        else if (info.type.rfind("composite:", 0) == 0)
        {
            const std::string definitionId = info.type.substr(std::string("composite:").size());

            if (const auto* def = mCompositeLibrary.GetDefinition(definitionId))
            {
                nlohmann::json exposedResources = nlohmann::json::array();

                for (const auto& er : def->exposedResources)
                {
                    nlohmann::json resource;
                    resource["resourceId"] = er.resourceId;
                    resource["displayName"] = er.displayName;
                    resource["nodeId"] = er.nodeId;
                    resource["resourceType"] = er.resourceType;
                    resource["resourceIndex"] = er.resourceIndex;
                    resource["allowBrowseFile"] = er.allowBrowseFile;

                    if (!er.parameterId.empty())
                    {
                        resource["parameterId"] = er.parameterId;
                    }

                    if (er.parameterValue.has_value())
                    {
                        resource["parameterValue"] = *er.parameterValue;
                    }

                    exposedResources.push_back(resource);
                }

                entry["exposedResources"] = exposedResources;
            }
        }

        catalog.push_back(entry);
    }

    msg["catalog"] = catalog;
    SendMessageToUI(msg.dump());
}

void PluginController::SendPresetListToUI()
{
    // Scan preset directories and send list
    nlohmann::json msg;
    msg["type"] = "presetList";
    nlohmann::json presets = nlohmann::json::array();
    controller_detail::PresetContentNames contentNames(mResourceLibrary, mBlendLibrary);
    // What a preset browser shows, filters on and searches.
    const auto addPreset = [&](const auto& preset, const std::string& source, const PresetContents& contents) {
        presets.push_back({{"id", preset.id},
                           {"name", preset.name},
                           {"category", preset.category},
                           {"source", source},
                           {"tags", preset.tags},
                           {"description", preset.description},
                           {"contents", contentNames.Of(contents)}});
    };
    const bool factoryArchiveLoadingEnabled = IsFactoryPresetArchiveLoadingEnabled();
    const bool archiveSessionActive = IsPresetArchiveSessionActive();

    // Only factory presets are still scanned from disk; user presets come from
    // the store below (or, during an archive session, from the session sandbox
    // that LoadAllUserPresets() redirects to).
    auto factoryPath = ResolveFactoryPresetDirectory(mHost, mResourceRoot);

    auto scanDir = [&](const std::filesystem::path& dir, const std::string& source) {
        if (!std::filesystem::exists(dir))
        {
            return;
        }

        for (const auto& entry : std::filesystem::directory_iterator(dir))
        {
            if (entry.path().extension() == ".json")
            {
                try
                {
                    auto presetOpt = PresetStorage::LoadFromFile(entry.path());

                    if (!presetOpt)
                    {
                        continue;
                    }

                    auto& preset = *presetOpt;

                    if (!factoryArchiveLoadingEnabled && mTrackedFactoryArchivePresetIds.contains(preset.id))
                    {
                        continue;
                    }

                    addPreset(preset, mFactoryArchivePresetIds.contains(preset.id) ? "factory" : source,
                              PresetStorage::ContentsOf(preset));
                }
                catch (...)
                {
                }
            }
        }
    };

    if (!archiveSessionActive)
    {
        scanDir(factoryPath, "factory");
    }

    // User presets come from the store; only factory presets still ship as files. The list needs
    // a few fields of each, which the summary cache reads without building any graph, and reads
    // again only for presets written since the last list (see PresetSummaryCache). An archive
    // session lists its sandbox folder instead.
    std::vector<PresetListEntry> userPresets;

    if (archiveSessionActive)
    {
        for (const auto& preset : LoadAllUserPresets())
        {
            userPresets.push_back({preset.id, preset.name, preset.category, preset.description, preset.tags,
                                   PresetStorage::ContentsOf(preset)});
        }
    }
    else
    {
        userPresets = mPresetSummaryCache.Load(Store());
    }

    for (const auto& preset : userPresets)
    {
        if (!factoryArchiveLoadingEnabled && mTrackedFactoryArchivePresetIds.contains(preset.id))
        {
            continue;
        }

        addPreset(preset, mFactoryArchivePresetIds.contains(preset.id) ? "factory" : "user", preset.contents);
    }

    std::unordered_set<std::string> seenPresetIds;

    for (const auto& preset : presets)
    {
        if (preset.is_object())
        {
            seenPresetIds.insert(preset.value("id", ""));
        }
    }

    for (const auto& [presetId, preset] : mFactoryArchivePresets)
    {
        if (archiveSessionActive || !factoryArchiveLoadingEnabled)
        {
            continue;
        }

        if (seenPresetIds.contains(presetId))
        {
            continue;
        }

        addPreset(preset, "factory", PresetStorage::ContentsOf(preset));
    }

    if (archiveSessionActive)
    {
        for (auto& preset : presets)
        {
            preset["source"] = "session";
        }
    }

    msg["presets"] = presets;
    SendMessageToUI(msg.dump());
}
} // namespace guitarfx
