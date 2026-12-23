/**
 * PluginControllerCompositeEffects.cpp - Composites: a signal chain saved as one effect.
 *
 * A composite is edited as a preset, so opening one replaces the active preset until the edit is
 * saved or cancelled. Saving one rebuilds the slots that use it, and a graph that would come to
 * contain itself is refused.
 */

#include "PluginController.h"

#include "controller/internal/ControllerUtils.h"
#include "dsp/EffectRegistry.h"
#include "i18n/Strings.h"
#include "presets/PresetStorage.h"
#include "util/PathEncoding.h"

#include <atomic>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <string>
#include <string_view>
#include <unordered_set>
#include <utility>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
bool IsSafeCompositeId(const std::string& id)
{
    if (id.empty() || id.size() > 128 || id.front() == '.' || id.back() == '.' || id.find("..") != std::string::npos)
    {
        return false;
    }

    for (unsigned char ch : id)
    {
        const bool ok = (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || (ch >= '0' && ch <= '9') || ch == '-' ||
                        ch == '_' || ch == '.';

        if (!ok)
        {
            return false;
        }
    }

    return true;
}

std::string GenerateCompositeId()
{
    const auto ms =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();
    static std::atomic<std::uint64_t> counter{0};
    return "composite-" + std::to_string(ms) + "-" + std::to_string(++counter);
}

bool GraphReferencesCompositeRecursive(const CompositeEffectLibrary& library, const SignalGraph& graph,
                                       const std::string& targetId, std::unordered_set<std::string>& visited)
{
    static constexpr std::string_view kPrefix = "composite:";

    for (const auto& node : graph.nodes)
    {
        if (node.type.rfind(kPrefix, 0) != 0)
        {
            continue;
        }

        const std::string childId = node.type.substr(kPrefix.size());

        if (childId == targetId)
        {
            return true;
        }

        if (!visited.insert(childId).second)
        {
            continue;
        }

        if (const auto* childDef = library.GetDefinition(childId))
        {
            if (GraphReferencesCompositeRecursive(library, childDef->innerGraph, targetId, visited))
            {
                return true;
            }
        }
    }

    return false;
}

Preset BuildPresetFromComposite(const CompositeEffectDefinition& def)
{
    Preset preset;
    preset.id = def.id;
    preset.name = def.name.empty() ? "Untitled Composite" : def.name;
    preset.author = def.author;
    preset.category = def.category.empty() ? "channel" : def.category;
    preset.description = def.description;
    preset.tags = def.tags;
    preset.createdAt = def.createdAt;
    preset.modifiedAt = def.modifiedAt;
    preset.graph = def.innerGraph;

    CompositeSpec spec;
    spec.effectCategory = def.category.empty() ? "channel" : def.category;
    spec.exposedParams = def.exposedParams;
    spec.exposedResources = def.exposedResources;
    preset.composite = std::move(spec);
    return preset;
}

CompositeEffectDefinition BuildCompositeFromPreset(const Preset& preset)
{
    CompositeEffectDefinition def;
    def.id = preset.id;
    def.name = preset.name.empty() ? "Untitled Composite" : preset.name;
    def.author = preset.author;
    def.description = preset.description;
    def.tags = preset.tags;
    def.createdAt = preset.createdAt;
    def.modifiedAt = preset.modifiedAt;
    def.version = 1;

    // A composite has a single inner signal chain: if a preset has scenes, use the first scene's graph.
    def.innerGraph = !preset.scenes.empty() ? preset.scenes.front().graph : preset.graph;

    if (preset.composite.has_value())
    {
        def.category = preset.composite->effectCategory.empty() ? "channel" : preset.composite->effectCategory;
        def.exposedParams = preset.composite->exposedParams;
        def.exposedResources = preset.composite->exposedResources;
    }
    else
    {
        def.category = "channel";
    }

    return def;
}
} // namespace

bool PluginController::CompositeGraphCreatesCycle(const std::string& compositeId, const SignalGraph& graph) const
{
    if (compositeId.empty())
    {
        return false;
    }

    std::unordered_set<std::string> visited;
    return GraphReferencesCompositeRecursive(mCompositeLibrary, graph, compositeId, visited);
}

void PluginController::RebuildSlotsUsingComposite(const std::string& compositeId)
{
    if (compositeId.empty())
    {
        return;
    }

    const auto graphUses = [this, &compositeId](const SignalGraph& graph) {
        std::unordered_set<std::string> visited;
        return GraphReferencesCompositeRecursive(mCompositeLibrary, graph, compositeId, visited);
    };

    const auto slots = SnapshotActivePresetConfigs();

    for (const auto& slot : slots)
    {
        if (mActivePreset && slot.id == mActivePresetId)
        {
            if (!graphUses(mActivePreset->graph))
            {
                continue;
            }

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

        auto slotPreset = PresetStorage::DeserializeFromJson(cached->second);

        if (!slotPreset || !graphUses(slotPreset->graph))
        {
            continue;
        }

        CaptureMixerSlotHostedPluginState(*slotPreset, slot.id);
        ReplaceActiveMixerPresetInPlace(*slotPreset, slot.id, slot.name);
    }
}

void PluginController::HandleSaveCompositeDefinitionRequest(const nlohmann::json& payload)
{
    const nlohmann::json defJson = payload.value("definition", nlohmann::json::object());

    if (!defJson.is_object() || defJson.empty())
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.missingDefinitionPayload"));
        return;
    }

    CompositeEffectDefinition def;
    try
    {
        def = DeserializeCompositeEffectDefinition(defJson);
    }
    catch (const std::exception& e)
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.invalidDefinition", {{"error", e.what()}}));
        return;
    }

    if (!def.IsValid())
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.definitionIsInvalidMissingId"));
        return;
    }

    if (!IsSafeCompositeId(def.id))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.compositeIdContainsUnsupportedCharacters"));
        return;
    }

    if (CompositeGraphCreatesCycle(def.id, def.innerGraph))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.aCompositeEffectCannotContain"));
        return;
    }

    const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites" / "user";

    if (!mCompositeLibrary.SaveDefinition(def, userDir))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.couldNotWriteDefinitionFile"));
        return;
    }

    mCompositeLibrary.AddDefinition(def);
    TouchSharedSyncState({"compositeEffects"});
    RebuildSlotsUsingComposite(def.id);

    nlohmann::json response;
    response["type"] = "compositeDefinitionAdded";
    response["definition"] = SerializeCompositeEffectDefinition(def);
    SendMessageToUI(response.dump());
    SendEffectCatalogToUI();
    BroadcastState();
}

void PluginController::HandleDeleteCompositeDefinitionRequest(const nlohmann::json& payload)
{
    const std::string id = payload.value("id", "");

    if (id.empty() || !IsSafeCompositeId(id))
    {
        ReportErrorToUI(Tr("engine.compositeDeleteFailed"), Tr("engine.missingOrInvalidDefinitionId"));
        return;
    }

    const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites" / "user";
    mCompositeLibrary.DeleteDefinition(id, userDir);
    TouchSharedSyncState({"compositeEffects"});

    nlohmann::json response;
    response["type"] = "compositeDefinitionRemoved";
    response["id"] = id;
    SendMessageToUI(response.dump());
    SendEffectCatalogToUI();
    BroadcastState();
}

void PluginController::RememberPresetBeforeCompositeEdit()
{
    if (mActivePreset && !mActivePreset->composite.has_value())
    {
        mPresetBeforeCompositeEdit = *mActivePreset;
        mPresetIdBeforeCompositeEdit = mActivePresetId;
        mSceneIdBeforeCompositeEdit = mActiveSceneId;
    }
}

void PluginController::HandleCancelCompositeEditRequest()
{
    if (!mActivePreset || !mActivePreset->composite.has_value())
    {
        return;
    }

    if (mPresetBeforeCompositeEdit)
    {
        Preset restored = std::move(*mPresetBeforeCompositeEdit);
        mPresetBeforeCompositeEdit.reset();
        mActivePresetId = std::exchange(mPresetIdBeforeCompositeEdit, {});
        mActiveSceneId = std::exchange(mSceneIdBeforeCompositeEdit, {});

        if (mActivePresetId.empty())
        {
            mActivePresetId = restored.id;
        }

        ApplyPreset(restored);
        CaptureActivePresetBaseline();
        AppendSessionLog("Cancelled composite edit; restored preset: " + restored.name);
        BroadcastState();
        return;
    }

    ActivateNewPreset(false);
    CaptureActivePresetBaseline();
    AppendSessionLog("Cancelled composite edit; loaded default preset");
    BroadcastState();
}

void PluginController::HandleOpenCompositeForEditRequest(const nlohmann::json& payload)
{
    const std::string compositeId = payload.value("compositeId", "");

    if (compositeId.empty())
    {
        ReportErrorToUI(Tr("engine.openCompositeFailed"), Tr("engine.missingCompositeid"));
        return;
    }

    const auto* def = mCompositeLibrary.GetDefinition(compositeId);

    if (!def)
    {
        ReportErrorToUI(Tr("engine.openCompositeFailed"),
                        Tr("engine.compositeNotFound", {{"compositeId", compositeId}}));
        return;
    }

    RememberPresetBeforeCompositeEdit();
    Preset preset = BuildPresetFromComposite(*def);
    mActiveSceneId.clear();
    mActivePresetId = preset.id;
    ApplyPreset(preset);
    CaptureActivePresetBaseline();
    AppendSessionLog("Opened composite for editing: " + def->id + " (" + def->name + ")");
    BroadcastState();
}

void PluginController::HandleNewCompositeRequest(const nlohmann::json& payload)
{
    CompositeEffectDefinition def;
    def.id = GenerateCompositeId();
    def.name = payload.value("name", "New Composite Effect");
    def.category = payload.value("category", "channel");
    def.version = 1;
    def.createdAt = BuildUtcIsoTimestamp();
    def.modifiedAt = def.createdAt;

    GraphNode inNode;
    inNode.id = "__input__";
    inNode.type = kNodeTypeInput;
    inNode.label = "Input";
    inNode.category = "utility";
    GraphNode outNode;
    outNode.id = "__output__";
    outNode.type = kNodeTypeOutput;
    outNode.label = "Output";
    outNode.category = "utility";
    GraphEdge edge;
    edge.from = "__input__";
    edge.to = "__output__";
    def.innerGraph.nodes = {std::move(inNode), std::move(outNode)};
    def.innerGraph.edges = {std::move(edge)};

    RememberPresetBeforeCompositeEdit();
    Preset preset = BuildPresetFromComposite(def);
    mActiveSceneId.clear();
    mActivePresetId = preset.id;
    ApplyPreset(preset);
    CaptureActivePresetBaseline();
    AppendSessionLog("Created new composite draft: " + def.id);
    BroadcastState();
}

void PluginController::HandleCloneCompositeRequest(const nlohmann::json& payload)
{
    const std::string compositeId = payload.value("compositeId", "");
    const auto* src = mCompositeLibrary.GetDefinition(compositeId);

    if (!src)
    {
        ReportErrorToUI(Tr("engine.cloneCompositeFailed"),
                        Tr("engine.compositeNotFound", {{"compositeId", compositeId}}));
        return;
    }

    CompositeEffectDefinition copy = *src;
    copy.id = GenerateCompositeId();
    copy.name = (src->name.empty() ? compositeId : src->name) + " (Copy)";
    copy.createdAt = BuildUtcIsoTimestamp();
    copy.modifiedAt = copy.createdAt;

    RememberPresetBeforeCompositeEdit();
    Preset preset = BuildPresetFromComposite(copy);
    mActiveSceneId.clear();
    mActivePresetId = preset.id;
    ApplyPreset(preset);
    CaptureActivePresetBaseline();
    AppendSessionLog("Cloned composite for editing: " + copy.id);
    BroadcastState();
}

void PluginController::HandleUpdateActiveCompositeSpecRequest(const nlohmann::json& payload)
{
    if (!mActivePreset)
    {
        return;
    }

    if (!mActivePreset->composite.has_value())
    {
        mActivePreset->composite = CompositeSpec{};
    }

    auto& spec = *mActivePreset->composite;

    if (const auto it = payload.find("effectCategory"); it != payload.end() && it->is_string())
    {
        spec.effectCategory = it->get<std::string>();
        mActivePreset->category = spec.effectCategory;
    }

    if (const auto it = payload.find("name"); it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        mActivePreset->name = it->get<std::string>();
    }

    if (const auto it = payload.find("description"); it != payload.end() && it->is_string())
    {
        mActivePreset->description = it->get<std::string>();
    }

    if (const auto it = payload.find("author"); it != payload.end() && it->is_string())
    {
        mActivePreset->author = it->get<std::string>();
    }

    if (const auto it = payload.find("tags"); it != payload.end() && it->is_array())
    {
        mActivePreset->tags.clear();

        for (const auto& tag : *it)
        {
            if (tag.is_string() && !tag.get<std::string>().empty())
            {
                mActivePreset->tags.push_back(tag.get<std::string>());
            }
        }
    }

    if (const auto it = payload.find("exposedParams"); it != payload.end() && it->is_array())
    {
        spec.exposedParams.clear();

        for (const auto& epJson : *it)
        {
            if (epJson.is_object())
            {
                spec.exposedParams.push_back(DeserializeExposedParameter(epJson));
            }
        }
    }

    if (const auto it = payload.find("exposedResources"); it != payload.end() && it->is_array())
    {
        spec.exposedResources.clear();

        for (const auto& erJson : *it)
        {
            if (erJson.is_object())
            {
                spec.exposedResources.push_back(DeserializeExposedResource(erJson));
            }
        }
    }

    MirrorActivePresetJson();
    BroadcastState(StateScope::PresetOnly);
}

void PluginController::HandleSaveActiveAsCompositeRequest(const nlohmann::json& payload)
{
    EnsureBasicGraph();

    if (!mActivePreset)
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.noActiveSignalChainTo"));
        return;
    }

    CaptureLiveHostedPluginStateIntoActivePreset();
    SyncActivePresetSceneGraph();

    const bool wasComposite = mActivePreset->composite.has_value();
    const bool saveAsNew = payload.value("saveAsNew", false) || !wasComposite;
    CompositeEffectDefinition def = BuildCompositeFromPreset(*mActivePreset);

    if (saveAsNew)
    {
        def.id = GenerateCompositeId();
        def.createdAt = BuildUtcIsoTimestamp();
    }

    if (const auto it = payload.find("id"); it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        def.id = it->get<std::string>();
    }

    if (const auto it = payload.find("name"); it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        def.name = it->get<std::string>();
    }

    if (const auto it = payload.find("effectCategory");
        it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        def.category = it->get<std::string>();
    }
    else if (const auto it2 = payload.find("category");
             it2 != payload.end() && it2->is_string() && !it2->get<std::string>().empty())
    {
        def.category = it2->get<std::string>();
    }

    if (const auto it = payload.find("description"); it != payload.end() && it->is_string())
    {
        def.description = it->get<std::string>();
    }

    if (const auto it = payload.find("author"); it != payload.end() && it->is_string())
    {
        def.author = it->get<std::string>();
    }

    if (const auto it = payload.find("tags"); it != payload.end() && it->is_array())
    {
        def.tags.clear();

        for (const auto& tag : *it)
        {
            if (tag.is_string() && !tag.get<std::string>().empty())
            {
                def.tags.push_back(tag.get<std::string>());
            }
        }
    }

    if (const auto it = payload.find("exposedParams"); it != payload.end() && it->is_array())
    {
        def.exposedParams.clear();

        for (const auto& epJson : *it)
        {
            if (epJson.is_object())
            {
                def.exposedParams.push_back(DeserializeExposedParameter(epJson));
            }
        }
    }

    if (const auto it = payload.find("exposedResources"); it != payload.end() && it->is_array())
    {
        def.exposedResources.clear();

        for (const auto& erJson : *it)
        {
            if (erJson.is_object())
            {
                def.exposedResources.push_back(DeserializeExposedResource(erJson));
            }
        }
    }

    if (!IsSafeCompositeId(def.id))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.compositeIdContainsUnsupportedCharacters"));
        return;
    }

    if (!def.IsValid())
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.definitionIsInvalidMissingId"));
        return;
    }

    if (CompositeGraphCreatesCycle(def.id, def.innerGraph))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.aCompositeEffectCannotContain"));
        return;
    }

    def.modifiedAt = BuildUtcIsoTimestamp();

    if (def.createdAt.empty())
    {
        def.createdAt = def.modifiedAt;
    }

    const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites" / "user";

    if (!mCompositeLibrary.SaveDefinition(def, userDir))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.couldNotWriteDefinitionFile"));
        return;
    }

    mCompositeLibrary.AddDefinition(def);
    TouchSharedSyncState({"compositeEffects"});

    RememberPresetBeforeCompositeEdit();

    // Update the active preset to represent the saved composite (single graph, clean baseline).
    Preset savedPreset = BuildPresetFromComposite(def);
    mActiveSceneId.clear();
    mActivePresetId = savedPreset.id;
    ApplyPreset(savedPreset);
    CaptureActivePresetBaseline();

    // Rebuild any other mixer slots currently playing this composite.
    RebuildSlotsUsingComposite(def.id);

    nlohmann::json response;
    response["type"] = "compositeDefinitionAdded";
    response["definition"] = SerializeCompositeEffectDefinition(def);
    SendMessageToUI(response.dump());
    SendEffectCatalogToUI();
    BroadcastState();
    AppendSessionLog("Saved active preset as composite: " + def.id + " (" + def.name + ")");
}

void PluginController::LoadCompositeLibrary()
{
    try
    {
        const auto bundledRoot = mHost.GetBundledAssetsPath();
        const auto factoryDir = bundledRoot / "ui" / "assets" / "composites";

        if (std::filesystem::exists(factoryDir))
        {
            mCompositeLibrary.LoadFromDirectory(factoryDir);
            AppendSessionLog("Loaded factory composite definitions from " + util::PathToUtf8(factoryDir) + ": " +
                             std::to_string(mCompositeLibrary.GetAllDefinitions().size()));
        }
        else
        {
            // Backward-compatible fallback for older layouts.
            const auto legacyFactoryDir = mResourceRoot / "composites";

            if (std::filesystem::exists(legacyFactoryDir))
            {
                mCompositeLibrary.LoadFromDirectory(legacyFactoryDir);
                AppendSessionLog("Loaded legacy factory composite definitions from " +
                                 util::PathToUtf8(legacyFactoryDir) + ": " +
                                 std::to_string(mCompositeLibrary.GetAllDefinitions().size()));
            }
        }

        const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites";

        if (std::filesystem::exists(userDir))
        {
            mCompositeLibrary.LoadFromDirectory(userDir);
            AppendSessionLog("Composite library total definitions: " +
                             std::to_string(mCompositeLibrary.GetAllDefinitions().size()));
        }
    }
    catch (const std::exception& e)
    {
        AppendSessionLog(std::string{"Failed to load composite library: "} + e.what());
    }
}
} // namespace guitarfx
