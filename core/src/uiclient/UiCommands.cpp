/**
 * UiCommands.cpp - The native UI's requests to the engine.
 */

#include "uiclient/UiCommands.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/VisualizerBackground.h"

#include "dsp/FiniteCheck.h"
#include "i18n/Strings.h"
#include "presets/PresetStorage.h"
#include "presets/PresetTypesJson.h"
#include "util/Base64.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <set>

namespace guitarfx::uiclient
{
namespace
{
/// A composite's slot is one of its type's exposed resources, which the engine finds by id to
/// learn what the slot's file sets inside it (resourceSelector.ts data-exposed-resource-id); the
/// slot's index names it.
void AttachExposedResource(const ClientState& state, nlohmann::json& payload, const std::string& nodeId,
                           int resourceIndex)
{
    const auto* node = state.activePreset ? state.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr || resourceIndex < 0 || node->type.rfind("composite:", 0) != 0)
    {
        return;
    }

    if (const auto* type = state.FindEffectType(node->type))
    {
        for (const auto& slot : type->exposedResources)
        {
            if (slot.resourceIndex == resourceIndex)
            {
                payload["exposedResourceId"] = slot.resourceId;
                return;
            }
        }
    }
}
} // namespace

// ── Presets and scenes ─────────────────────────────────────────────────────

void UiCommands::LoadPreset(const std::string& presetId, const std::string& sceneId)
{
    if (presetId.empty())
    {
        return;
    }

    // By id: the engine reads the preset from its own store, so this UI never sends a
    // preset body it might have read differently.
    nlohmann::json payload = {{"presetId", presetId}};

    if (!sceneId.empty())
    {
        payload["sceneId"] = sceneId;
    }

    mClient.Send("loadPreset", std::move(payload));
}

void UiCommands::StepPreset(int delta, const PresetQuery& shown)
{
    const auto& state = mClient.State();
    auto query = shown;

    if (query.folderId == kPresetFolderRecents)
    {
        query.folderId = kPresetFolderAll;
    }

    auto list = FilterPresets(state, query);

    if (list.empty())
    {
        // Through every preset, so the buttons always do something.
        list = FilterPresets(state, PresetQuery{.sort = shown.sort});
    }

    if (list.empty())
    {
        return;
    }

    const auto it = std::find_if(list.begin(), list.end(),
                                 [&state](const PresetSummary& p) { return p.id == state.activePresetId; });
    const auto size = static_cast<int>(list.size());
    int index = it == list.end() ? -1 : static_cast<int>(it - list.begin());

    if (delta < 0)
    {
        index = index <= 0 ? size - 1 : index - 1;
    }
    else
    {
        index = index < 0 || index >= size - 1 ? 0 : index + 1;
    }

    LoadPreset(list[static_cast<std::size_t>(index)].id);
}

void UiCommands::SelectScene(const std::string& sceneId)
{
    if (!sceneId.empty() && sceneId != mClient.State().activeSceneId)
    {
        mClient.Send("selectScene", {{"sceneId", sceneId}});
    }
}

void UiCommands::AddScene(const std::string& title)
{
    nlohmann::json payload = nlohmann::json::object();
    payload["fromSceneId"] = mClient.State().activeSceneId;

    if (!title.empty())
    {
        payload["title"] = title;
    }

    mClient.Send("addScene", std::move(payload));
}

void UiCommands::RenameScene(const std::string& sceneId, const std::string& title)
{
    mClient.Send("renameScene", {{"sceneId", sceneId}, {"title", title}});
}

void UiCommands::RemoveScene(const std::string& sceneId)
{
    mClient.Send("removeScene", {{"sceneId", sceneId}});
}

void UiCommands::MoveScene(const std::string& sceneId, int toIndex)
{
    mClient.Send("moveScene", {{"sceneId", sceneId}, {"toIndex", toIndex}});
}

void UiCommands::SavePreset()
{
    const auto& state = mClient.State();

    if (!state.activePreset)
    {
        return;
    }

    // No preset body: the engine saves its own working copy.
    mClient.Send("savePreset", {{"saveMode", "overwrite"},
                                {"presetId", state.activePresetId},
                                {"name", state.activePreset->name},
                                {"category", state.activePreset->category},
                                {"description", state.activePreset->description},
                                {"includeGlobalSignalChain", false}});
}

void UiCommands::SavePresetAs(const std::string& name, const std::string& category, const std::string& description)
{
    mClient.Send("savePreset", {{"saveMode", "save-as"},
                                {"name", name},
                                {"category", category.empty() ? std::string("User") : category},
                                {"description", description},
                                {"includeGlobalSignalChain", false}});
}

void UiCommands::SavePresetWithDetails(const PresetDetails& details, bool asNew)
{
    const auto& state = mClient.State();

    if (!state.activePreset || details.name.empty())
    {
        return;
    }

    nlohmann::json payload = {{"saveMode", asNew ? "save-as" : "overwrite"},
                              {"name", details.name},
                              {"category", details.category.empty() ? std::string("User") : details.category},
                              {"description", details.description},
                              {"tags", details.tags},
                              {"includeGlobalSignalChain", false}};

    if (!asNew)
    {
        payload["presetId"] = state.activePresetId;
    }

    if (details.folderId)
    {
        payload["folderId"] = *details.folderId;
    }

    if (details.designedPeakInputDbfs && guitarfx::IsFinite(*details.designedPeakInputDbfs))
    {
        payload["designedPeakInputDbfs"] = std::round(*details.designedPeakInputDbfs * 10.0) / 10.0;
    }

    if (details.preset && details.preset->is_object())
    {
        payload["preset"] = *details.preset;
    }

    mClient.Send("savePreset", std::move(payload));
}

void UiCommands::UpdatePresetDetails(const std::string& presetId, const PresetDetails& details)
{
    if (presetId.empty() || details.name.empty())
    {
        return;
    }

    nlohmann::json payload = {
        {"presetId", presetId}, {"name", details.name}, {"description", details.description}, {"tags", details.tags}};

    if (details.folderId)
    {
        payload["folderId"] = *details.folderId;
    }

    mClient.Send("updatePresetDetails", std::move(payload));
}

void UiCommands::RenamePreset(const std::string& name, const std::string& category, const std::string& description)
{
    const auto& state = mClient.State();

    if (!state.activePreset)
    {
        return;
    }

    mClient.Send("savePreset", {{"saveMode", "overwrite"},
                                {"presetId", state.activePresetId},
                                {"name", name},
                                {"category", category},
                                {"description", description},
                                {"includeGlobalSignalChain", false}});
}

void UiCommands::NewPreset(const std::string& configuration)
{
    mClient.Send("newPreset", {{"configuration", configuration}});
}

void UiCommands::DeletePreset(const std::string& presetId)
{
    mClient.Send("deletePreset", {{"presetId", presetId}});
}

void UiCommands::SetPresetRating(const std::string& presetId, int rating)
{
    mClient.Send("setPresetRating", {{"presetId", presetId}, {"rating", std::clamp(rating, 0, 5)}});

    if (onPresetRatingSet)
    {
        onPresetRatingSet(presetId, std::clamp(rating, 0, 5));
    }
}

void UiCommands::CreatePresetFolder(const std::string& name, const std::string& parentId)
{
    mClient.Send("createPresetFolder", {{"name", name}, {"parentId", parentId}});
}

void UiCommands::RenamePresetFolder(const std::string& folderId, const std::string& name)
{
    mClient.Send("renamePresetFolder", {{"folderId", folderId}, {"name", name}});
}

void UiCommands::MovePresetFolder(const std::string& folderId, const std::string& parentId)
{
    mClient.Send("movePresetFolder", {{"folderId", folderId}, {"parentId", parentId}});
}

void UiCommands::DeletePresetFolder(const std::string& folderId)
{
    mClient.Send("deletePresetFolder", {{"folderId", folderId}});
}

void UiCommands::MovePresetToFolder(const std::string& presetId, const std::string& folderId)
{
    mClient.Send("movePresetToFolder", {{"presetId", presetId}, {"folderId", folderId}});
}

void UiCommands::SelectPresetFolder(const std::string& folderId)
{
    auto& state = mClient.MutableState();
    state.activePresetFolderId = folderId.empty() ? "__all__" : folderId;
    mClient.Send("selectPresetFolder", {{"folderId", state.activePresetFolderId}});
}

void UiCommands::CreateSetlist(const std::string& name, int bank, const std::string& id)
{
    nlohmann::json payload{{"name", name}, {"bank", bank >= 0 ? nlohmann::json(bank) : nlohmann::json()}};

    if (!id.empty())
    {
        payload["id"] = id;
    }

    mClient.Send("createSetlist", std::move(payload));
}

void UiCommands::UpdateSetlist(const std::string& setlistId, const std::string& name, int bank)
{
    mClient.Send(
        "updateSetlist",
        {{"setlistId", setlistId}, {"name", name}, {"bank", bank >= 0 ? nlohmann::json(bank) : nlohmann::json()}});
}

void UiCommands::DeleteSetlist(const std::string& setlistId)
{
    mClient.Send("deleteSetlist", {{"setlistId", setlistId}});
}

void UiCommands::AddSetlistSlot(const std::string& setlistId, const std::string& presetId)
{
    mClient.Send("addSetlistSlot", {{"setlistId", setlistId}, {"presetId", presetId}});
}

void UiCommands::SetSetlistSlot(const std::string& setlistId, int index, const std::string& presetId)
{
    mClient.Send("setSetlistSlot", {{"setlistId", setlistId}, {"index", index}, {"presetId", presetId}});
}

void UiCommands::MoveSetlistSlot(const std::string& setlistId, int fromIndex, int toIndex)
{
    mClient.Send("moveSetlistSlot", {{"setlistId", setlistId}, {"fromIndex", fromIndex}, {"toIndex", toIndex}});
}

void UiCommands::RemoveSetlistSlot(const std::string& setlistId, int index)
{
    mClient.Send("removeSetlistSlot", {{"setlistId", setlistId}, {"index", index}});
}

void UiCommands::SetPresetFavorite(const std::string& presetId, bool favorite)
{
    mClient.Send("setPresetFavorite", {{"presetId", presetId}, {"favorite", favorite}});

    if (onPresetFavoriteSet)
    {
        onPresetFavoriteSet(presetId, favorite);
    }
}

// ── Multi-Rig ──────────────────────────────────────────────────────────

void UiCommands::FocusMixerPreset(const std::string& presetId)
{
    mClient.Send("focusMixerPreset", {{"presetId", presetId}});
}

void UiCommands::RemoveActivePreset(const std::string& presetId)
{
    mClient.Send("removeActivePreset", {{"presetId", presetId}});
}

void UiCommands::AddActivePreset(const std::string& presetId)
{
    mClient.Send("addActivePreset", {{"presetId", presetId}});
}

void UiCommands::SetPresetMix(const std::string& presetId, double mix)
{
    mClient.MutableState().mixer.slots[presetId].mix = mix;
    mClient.Send("setPresetMix", {{"presetId", presetId}, {"mix", mix}});
    mClient.Notify(Topic::Mixer);
}

void UiCommands::SetPresetPan(const std::string& presetId, double pan)
{
    mClient.MutableState().mixer.slots[presetId].pan = pan;
    mClient.Send("setPresetPan", {{"presetId", presetId}, {"pan", pan}});
    mClient.Notify(Topic::Mixer);
}

void UiCommands::SetPresetMute(const std::string& presetId, bool mute)
{
    mClient.MutableState().mixer.slots[presetId].mute = mute;
    mClient.Send("setPresetMute", {{"presetId", presetId}, {"mute", mute}});
    mClient.Notify(Topic::Mixer);
}

void UiCommands::SetPresetSolo(const std::string& presetId, bool solo)
{
    mClient.MutableState().mixer.slots[presetId].solo = solo;
    mClient.Send("setPresetSolo", {{"presetId", presetId}, {"solo", solo}});
    mClient.Notify(Topic::Mixer);
}

void UiCommands::SetPresetInputSource(const std::string& presetId, const std::string& inputSource)
{
    mClient.MutableState().mixer.slots[presetId].inputSource = inputSource;
    mClient.Send("setPresetInputSource", {{"presetId", presetId}, {"inputSource", inputSource}});
    mClient.Notify(Topic::Mixer);
}

void UiCommands::SetMixGain(double gainDb)
{
    mClient.MutableState().mixer.mixGainDb = gainDb;
    mClient.Send("setMixGain", {{"gainDb", gainDb}});
    mClient.Notify(Topic::Mixer);
}

void UiCommands::SaveCompositePreset(const std::string& name, const std::string& description,
                                     const std::vector<std::string>& tags, const std::string& id)
{
    nlohmann::json payload = {{"name", name}, {"description", description}, {"tags", tags}};

    if (!id.empty())
    {
        payload["id"] = id;
    }

    mClient.Send("saveCompositePreset", std::move(payload));
}

void UiCommands::LoadCompositePreset(const std::string& id)
{
    mClient.Send("loadCompositePreset", {{"id", id}});
}

void UiCommands::RemoveCompositePreset(const std::string& id)
{
    mClient.Send("removeCompositePreset", {{"id", id}});
}

void UiCommands::GetCompositePresetList()
{
    mClient.Send("getCompositePresetList");
}

void UiCommands::OpenCompositeForEdit(const std::string& compositeId)
{
    mClient.Send("openCompositeForEdit", {{"compositeId", compositeId}});
}

void UiCommands::NewComposite(const std::string& name, const std::string& category)
{
    nlohmann::json payload = nlohmann::json::object();

    if (!name.empty())
    {
        payload["name"] = name;
    }

    if (!category.empty())
    {
        payload["category"] = category;
    }

    mClient.Send("newComposite", std::move(payload));
}

void UiCommands::CloneComposite(const std::string& compositeId)
{
    mClient.Send("cloneComposite", {{"compositeId", compositeId}});
}

void UiCommands::SaveActiveAsComposite(const CompositeEffectDefinition& metadata, bool saveAsNew)
{
    nlohmann::json exposedParams = nlohmann::json::array();

    for (const auto& ep : metadata.exposedParams)
    {
        exposedParams.push_back(SerializeExposedParameter(ep));
    }

    nlohmann::json exposedResources = nlohmann::json::array();

    for (const auto& er : metadata.exposedResources)
    {
        exposedResources.push_back(SerializeExposedResource(er));
    }

    nlohmann::json payload = {
        {"saveAsNew", saveAsNew},
        {"name", metadata.name},
        {"effectCategory", metadata.category.empty() ? "channel" : metadata.category},
        {"description", metadata.description},
        {"author", metadata.author},
        {"tags", metadata.tags},
        {"exposedParams", std::move(exposedParams)},
        {"exposedResources", std::move(exposedResources)},
    };

    if (!metadata.id.empty() && !saveAsNew)
    {
        payload["id"] = metadata.id;
    }

    mClient.Send("saveActiveAsComposite", std::move(payload));
}

void UiCommands::UpdateActiveCompositeSpec(const CompositeSpec& spec, const std::string& name,
                                           const std::string& description, const std::string& author,
                                           const std::vector<std::string>* tags)
{
    nlohmann::json payload = SerializeCompositeSpec(spec);

    if (!name.empty())
    {
        payload["name"] = name;
    }

    if (!description.empty())
    {
        payload["description"] = description;
    }

    if (!author.empty())
    {
        payload["author"] = author;
    }

    if (tags != nullptr)
    {
        payload["tags"] = *tags;
    }

    mClient.Send("updateActiveCompositeSpec", std::move(payload));
}

void UiCommands::CancelCompositeEdit()
{
    mClient.Send("cancelCompositeEdit", nlohmann::json::object());
}

void UiCommands::SaveCompositeDefinition(const CompositeEffectDefinition& definition)
{
    mClient.Send("saveCompositeDefinition", {{"definition", SerializeCompositeEffectDefinition(definition)}});
}

// ── Setlists ───────────────────────────────────────────────────────────────

void UiCommands::SetSetlistCursor(int index)
{
    mClient.Send("setSetlistCursor", {{"cursorIndex", index}});
}

void UiCommands::SelectSetlist(const std::string& setlistId)
{
    mClient.Send("selectSetlist", {{"setlistId", setlistId}});
}

// ── Signal chain ───────────────────────────────────────────────────────────

void UiCommands::SetNodeBypassed(const std::string& nodeId, bool bypassed)
{
    mClient.Send("updateSignalPathNodeBypass", {{"nodeId", nodeId}, {"bypassed", bypassed}});
}

void UiCommands::SwitchStomp(const std::string& stomp, const std::vector<std::string>& nodeIds, bool enabled)
{
    mClient.Send(
        "switchStomp",
        {{"presetId", mClient.State().activePresetId}, {"stomp", stomp}, {"nodeIds", nodeIds}, {"enabled", enabled}});
}

void UiCommands::SetNodeConfig(const std::string& nodeId, const std::string& key, const std::string& value)
{
    auto& state = mClient.MutableState();

    if (state.activePreset)
    {
        if (auto* node = state.activePreset->graph.FindNode(nodeId))
        {
            node->config[key] = value;
        }
    }

    mClient.Send("updateSignalPathNodeConfig",
                 {{"nodeId", nodeId}, {"key", key}, {"value", value}, {"persist", true}, {"capture", false}});
}

void UiCommands::LoadActivePresetWithGraph(const SignalGraph& graph)
{
    const auto& state = mClient.State();

    if (!state.activePreset)
    {
        return;
    }

    Preset preset = *state.activePreset;
    preset.graph = graph;

    for (auto& scene : preset.scenes)
    {
        if (scene.id == state.activeSceneId)
        {
            scene.graph = graph;
        }
    }

    const auto body = nlohmann::json::parse(PresetStorage::SerializeToJson(preset), nullptr, false);

    if (body.is_discarded())
    {
        return;
    }

    nlohmann::json payload = {{"preset", body}};

    if (!state.activeSceneId.empty())
    {
        payload["sceneId"] = state.activeSceneId;
    }

    mClient.Send("loadPreset", payload);
}

void UiCommands::SetNodeParam(const std::string& nodeId, const std::string& key, double value)
{
    // Mirror the change at once, as the web UI's optimistic knob does; the engine does not
    // echo a param change it was asked for.
    auto& state = mClient.MutableState();

    if (state.activePreset)
    {
        if (auto* node = state.activePreset->graph.FindNode(nodeId))
        {
            node->params[key] = value;
        }
    }

    mClient.Send("updateSignalPathNodeParam", {{"nodeId", nodeId}, {"paramKey", key}, {"value", value}});
}

namespace
{
/// The node options as addSignalPathNode and replaceSignalPathNode read them; each only when set.
void AddNodeOptions(nlohmann::json& payload, const NodeOptions& options)
{
    if (!options.config.empty())
    {
        payload["config"] = options.config;
    }

    if (!options.label.empty())
    {
        payload["label"] = options.label;
    }

    if (!options.category.empty())
    {
        payload["category"] = options.category;
    }

    if (!options.params.empty())
    {
        payload["params"] = options.params;
    }

    if (!options.resources.empty())
    {
        auto resources = nlohmann::json::array();

        for (const auto& r : options.resources)
        {
            resources.push_back({{"resourceType", r.type}, {"resourceId", r.id}});
        }

        payload["resources"] = std::move(resources);
    }
}
} // namespace

void UiCommands::AddNode(const std::string& effectType, const std::string& afterNodeId, const NodeOptions& options)
{
    nlohmann::json payload{{"effectType", effectType}, {"insertAfter", afterNodeId}};
    AddNodeOptions(payload, options);
    mClient.Send("addSignalPathNode", payload);
}

void UiCommands::AddNodeOnEdge(const std::string& effectType, const GraphEdge& edge, const NodeOptions& options)
{
    nlohmann::json payload{
        {"effectType", effectType},
        {"edge", {{"from", edge.from}, {"to", edge.to}, {"fromPort", edge.fromPort}, {"toPort", edge.toPort}}}};
    AddNodeOptions(payload, options);
    mClient.Send("addSignalPathNode", payload);
}

void UiCommands::RemoveNode(const std::string& nodeId)
{
    mClient.Send("deleteSignalPathNode", {{"nodeId", nodeId}});
}

void UiCommands::MoveNode(const std::string& nodeId, const std::string& afterNodeId)
{
    if (nodeId != afterNodeId)
    {
        mClient.Send("reorderSignalPathNode", {{"nodeId", nodeId}, {"targetNodeId", afterNodeId}});
    }
}

void UiCommands::MoveNodeToEdge(const std::string& nodeId, const GraphEdge& edge)
{
    mClient.Send(
        "reorderSignalPathNode",
        {{"nodeId", nodeId},
         {"edge", {{"from", edge.from}, {"to", edge.to}, {"fromPort", edge.fromPort}, {"toPort", edge.toPort}}}});
}

void UiCommands::CollapseSplit(const std::string& splitterId)
{
    mClient.Send("collapseSignalPathSplit", {{"splitterId", splitterId}});
}

void UiCommands::SetSplitBranchCount(const std::string& splitterId, int count)
{
    mClient.Send("setSplitBranchCount", {{"splitterId", splitterId}, {"count", count}});
}

void UiCommands::ReplaceNode(const std::string& nodeId, const std::string& effectType, const NodeOptions& options)
{
    nlohmann::json payload{{"nodeId", nodeId}, {"newEffectType", effectType}};
    AddNodeOptions(payload, options);
    mClient.Send("replaceSignalPathNode", payload);
}

void UiCommands::SetNodeChannelMode(const std::string& nodeId, const std::string& channelMode)
{
    mClient.Send("setSignalPathNodeChannelMode", {{"nodeId", nodeId}, {"channelMode", channelMode}});
}

void UiCommands::DeleteEffectPreset(const std::string& effectType, const std::string& presetId)
{
    mClient.Send("deleteEffectPreset", {{"effectType", effectType}, {"presetId", presetId}});
}

void UiCommands::RenameNode(const std::string& nodeId, const std::string& title)
{
    mClient.Send("renameSignalPathNode", {{"nodeId", nodeId}, {"title", title}});
}

void UiCommands::SetNodeResource(const std::string& nodeId, const std::string& resourceType,
                                 const std::string& resourceId, int resourceIndex)
{
    // As the web UI's resource picker sends it: a library entry by id, with no file path (the
    // engine resolves it); an empty id and path clears the slot.
    nlohmann::json payload = {
        {"nodeId", nodeId}, {"resourceType", resourceType}, {"resourceId", resourceId}, {"filePath", ""}};

    if (resourceIndex >= 0)
    {
        payload["resourceIndex"] = resourceIndex;
    }

    AttachExposedResource(mClient.State(), payload, nodeId, resourceIndex);

    // A third-party plugin takes a while to load; the engine says when it has. What failed
    // before is no longer the question.
    if (resourceType == "plugin")
    {
        mClient.MutableState().pluginLoadFailures.erase(nodeId);

        if (!resourceId.empty())
        {
            mClient.MutableState().pluginLoadsPending.insert(nodeId);
        }
    }

    mClient.Send("updateNodeResource", std::move(payload));
}

void UiCommands::SetNodeResourceFile(const std::string& nodeId, const std::string& resourceType,
                                     const std::string& filePath, int resourceIndex)
{
    nlohmann::json payload = {
        {"nodeId", nodeId}, {"resourceType", resourceType}, {"resourceId", ""}, {"filePath", filePath}};

    if (resourceIndex >= 0)
    {
        payload["resourceIndex"] = resourceIndex;
    }

    AttachExposedResource(mClient.State(), payload, nodeId, resourceIndex);

    mClient.Send("updateNodeResource", std::move(payload));
}

std::string UiCommands::ImportRemoteResource(nlohmann::json payload)
{
    static int sequence = 0;
    auto requestId = payload.value("requestId", std::string());

    if (requestId.empty())
    {
        requestId = "nativeImport-" + std::to_string(++sequence);
        payload["requestId"] = requestId;
    }

    mClient.MutableState().resourceImports[requestId] = {
        ResourceImport::Status::Importing, payload.value("resourceType", ""), payload.value("resourceId", ""), {}};
    mClient.Send("importRemoteResource", std::move(payload));
    return requestId;
}

void UiCommands::ExportLibraryArchive(bool allResources)
{
    mClient.Send("exportLibraryArchive", {{"resources", allResources ? "all" : "used"}});
}

void UiCommands::SaveLocalLibraryResource(const std::string& resourceType, const std::string& filePath,
                                          const std::string& name, const nlohmann::json& metadata,
                                          const std::string& nodeId, int resourceIndex, const std::string& category,
                                          const std::vector<std::string>& tags)
{
    nlohmann::json payload = {{"resourceType", resourceType}, {"filePath", filePath}, {"name", name},
                              {"category", category},         {"tags", tags},         {"description", ""},
                              {"metadata", metadata}};

    if (!nodeId.empty())
    {
        payload["nodeId"] = nodeId;

        if (resourceIndex >= 0)
        {
            payload["resourceIndex"] = resourceIndex;
        }
    }

    mClient.Send("saveLocalLibraryResource", std::move(payload));
}

void UiCommands::ListResourceFolder(const std::string& path)
{
    mClient.Send("listResourceFolder", {{"path", path}});
}

void UiCommands::BrowseResourceFolder()
{
    mClient.Send("browseResourceFolder");
}

void UiCommands::GetLocalIndexStatus()
{
    mClient.Send("getLocalIndexStatus");
}

void UiCommands::ReindexLocalFolders()
{
    mClient.Send("reindexLocalFolders");
}

void UiCommands::SaveLocalIndexExternalMetadata(const std::string& contentHash, const nlohmann::json& metadata)
{
    mClient.Send("saveLocalIndexExternalMetadata", {{"contentHash", contentHash}, {"metadata", metadata}});
}

void UiCommands::RemoveLocalIndexEntry(const std::string& entryId)
{
    mClient.Send("removeLocalIndexEntry", {{"entryId", entryId}});
}

void UiCommands::QueryLocalIndex(const nlohmann::json& payload)
{
    mClient.Send("queryLocalIndex", payload);
}

void UiCommands::UpdateLocalIndexEntry(const nlohmann::json& payload)
{
    mClient.Send("updateLocalIndexEntry", payload);
}

void UiCommands::BatchUpdateLocalIndexEntries(const nlohmann::json& payload)
{
    mClient.Send("batchUpdateLocalIndexEntries", payload);
}

void UiCommands::RemoveMissingLocalIndexEntries()
{
    mClient.Send("removeMissingLocalIndexEntries", nlohmann::json::object());
}

void UiCommands::RevealFileInFolder(const std::string& path)
{
    mClient.Send("revealFileInFolder", {{"path", path}});
}

void UiCommands::BrowseNodeResource(const std::string& nodeId, const std::string& resourceType, int resourceIndex,
                                    const std::string& category)
{
    nlohmann::json payload = {{"nodeId", nodeId}, {"resourceType", resourceType}};

    if (resourceIndex >= 0)
    {
        payload["resourceIndex"] = resourceIndex;
    }

    if (!category.empty())
    {
        payload["category"] = category;
    }

    AttachExposedResource(mClient.State(), payload, nodeId, resourceIndex);

    if (resourceType == "plugin")
    {
        payload["openPluginEditorAfterLoad"] = true;
        mClient.MutableState().pluginLoadFailures.erase(nodeId);
        mClient.MutableState().pluginLoadsPending.insert(nodeId);
    }

    mClient.Send("browseNodeResource", std::move(payload));
}

void UiCommands::ApplyEffectPreset(const std::string& nodeId, const EffectPresetInfo& preset)
{
    // A saved preset, or one a factory archive ships, can carry a model, an IR, a blend, a plugin
    // and its state as well as parameters, and only the engine holds all of that, so it applies
    // those itself. Only the registry's own factory presets are parameters alone.
    if (preset.source != "factory")
    {
        const auto& state = mClient.State();
        const auto* node = state.activePreset ? state.activePreset->graph.FindNode(nodeId) : nullptr;

        if (node != nullptr)
        {
            mClient.Send("applyEffectPreset",
                         {{"nodeId", nodeId}, {"effectType", node->type}, {"presetId", preset.id}});
        }

        return;
    }

    // In the preset's own parameterOrder, then whatever it leaves out, as the web UI's
    // applyEffectPresetParams sends them: the order is the effect's to choose, not the map's.
    std::set<std::string> applied;

    for (const auto& key : preset.parameterOrder)
    {
        const auto value = preset.parameters.find(key);

        if (value != preset.parameters.end() && applied.insert(key).second)
        {
            SetNodeParam(nodeId, key, value->second);
        }
    }

    for (const auto& [key, value] : preset.parameters)
    {
        if (applied.count(key) == 0)
        {
            SetNodeParam(nodeId, key, value);
        }
    }
}

void UiCommands::SaveEffectPreset(const std::string& nodeId, const std::string& name)
{
    const auto& state = mClient.State();
    const auto* node = state.activePreset ? state.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr || name.empty())
    {
        return;
    }

    nlohmann::json parameters = nlohmann::json::object();

    for (const auto& [key, value] : node->params)
    {
        parameters[key] = value;
    }

    // The engine snapshots its own copy of the node (resources and config too); the
    // parameters are what it falls back on if it cannot find it.
    mClient.Send("saveEffectPreset",
                 {{"effectType", node->type}, {"nodeId", nodeId}, {"name", name}, {"parameters", parameters}});
}

void UiCommands::SaveEffectPreset(const std::string& effectType, const std::string& name,
                                  const std::map<std::string, double>& parameters)
{
    if (effectType.empty() || name.empty())
    {
        return;
    }

    nlohmann::json values = nlohmann::json::object();

    for (const auto& [key, value] : parameters)
    {
        values[key] = value;
    }

    mClient.Send("saveEffectPreset", {{"effectType", effectType}, {"name", name}, {"parameters", values}});
}

// ── Global chain and output ───────────────────────────────────────────────

namespace
{
/// Writes a global chain edit into the client's copy, where the engine keeps it
/// (PluginControllerGlobalChain.cpp): the engine applies setGlobalChainParam without echoing it,
/// as the web UI writes its own copy, so a UI that read the old value back would show it, and a
/// switch would send the same state again. Returns false for a path it does not know.
bool MirrorGlobalChainEdit(GlobalSignalChainConfig& chain, const std::string& path, const nlohmann::json& value)
{
    const auto number = [&value] { return value.is_boolean() ? (value.get<bool>() ? 1.0 : 0.0) : value.get<double>(); };
    const auto on = [&value] { return value.is_boolean() ? value.get<bool>() : value.get<double>() >= 0.5; };
    const auto node = [&chain](bool pre, const char* id) {
        return (pre ? chain.preChainGraph : chain.postChainGraph).FindNode(id);
    };
    // "<stage>.<key>": the stage's node in its graph, its key a parameter of that node or, for
    // "enabled", the node's switch.
    const auto stage = [&](const char* prefix, bool pre, const char* id) {
        const std::string head = std::string(prefix) + ".";

        if (path.rfind(head, 0) != 0)
        {
            return false;
        }

        auto* n = node(pre, id);

        if (n == nullptr)
        {
            return true;
        }

        const auto key = path.substr(head.size());

        if (key == "enabled")
        {
            n->enabled = on();
        }
        else
        {
            n->params[key] = number();
        }

        return true;
    };

    if (!value.is_number() && !value.is_boolean())
    {
        return false;
    }

    if (path == "input.gain")
    {
        chain.inputGain = number();
    }
    else if (path == "output.gain")
    {
        chain.outputGain = number();
    }
    else if (path == "limiter.enabled")
    {
        chain.limiterEnabled = on();
    }
    else if (path == "doubler.delay" || path == "doubler.mix" || path == "doubler.detune")
    {
        // The doubler's paths name its parameters differently from its node.
        if (auto* n = node(false, "global_doubler"))
        {
            n->params[path == "doubler.delay" ? "time" : path.substr(8)] = number();
        }
    }
    else
    {
        return stage("gate", true, "global_gate") || stage("transpose", true, "global_transpose") ||
               stage("pickup", true, "global_pickup") || stage("eq", false, "global_eq") ||
               stage("doubler", false, "global_doubler");
    }

    return true;
}
} // namespace

void UiCommands::SetGlobalChainParam(const std::string& path, double value)
{
    if (MirrorGlobalChainEdit(mClient.MutableState().globalChain, path, value))
    {
        mClient.Notify(Topic::GlobalChain);
    }

    mClient.Send("setGlobalChainParam", {{"path", path}, {"value", value}});
}

void UiCommands::SetGlobalChainToggle(const std::string& path, bool enabled)
{
    if (MirrorGlobalChainEdit(mClient.MutableState().globalChain, path, enabled))
    {
        mClient.Notify(Topic::GlobalChain);
    }

    mClient.Send("setGlobalChainParam", {{"path", path}, {"value", enabled}});
}

void UiCommands::SetOutputMuted(bool muted)
{
    mClient.Send("setOutputMuted", {{"muted", muted}});
}

void UiCommands::SetInputMode(bool monoMode, int inputChannel, bool dualMono)
{
    mClient.Send("setInputMode", {{"monoMode", monoMode}, {"inputChannel", inputChannel}, {"dualMono", dualMono}});
}

// ── Tuner, metronome, demo audio ─────────────────────────────────────────────

void UiCommands::SetTunerActive(bool active)
{
    mClient.Send("tuner", {{"action", active ? "start" : "stop"}});
}

void UiCommands::SetTunerLiveMode(bool liveMode)
{
    mClient.Send("tuner", {{"action", "setLiveMode"}, {"liveMode", liveMode}});
}

void UiCommands::SetTunerReference(double frequency)
{
    mClient.Send("tuner", {{"action", "setReference"}, {"referenceFrequency", frequency}});
}

void UiCommands::SetTunerListening(bool listening, bool chroma)
{
    mClient.Send("tuner", {{"action", "listen"}, {"enabled", listening}, {"chroma", chroma}});
}

void UiCommands::SetMetronomeEnabled(bool enabled)
{
    mClient.Send("setMetronome", {{"enabled", enabled}});
}

void UiCommands::SetMetronomeBpm(double bpm)
{
    mClient.Send("setMetronome", {{"bpm", std::clamp(bpm, 20.0, 300.0)}});
}

void UiCommands::SetMetronomeVolume(double volumeDb)
{
    mClient.Send("setMetronome", {{"volumeDb", volumeDb}});
}

void UiCommands::SetMetronomeClickType(const std::string& clickType)
{
    mClient.Send("setMetronome", {{"clickType", clickType}});
}

void UiCommands::SetMetronomeTimeSignature(int numerator, int denominator, const std::string& grouping)
{
    mClient.Send("setMetronome", {{"timeSigNum", numerator}, {"timeSigDen", denominator}, {"grouping", grouping}});
}

void UiCommands::SetMetronomePan(double pan)
{
    mClient.Send("setMetronome", {{"pan", std::clamp(pan, -1.0, 1.0)}});
}

void UiCommands::SetMetronomeBeatPattern(const std::string& pattern)
{
    mClient.Send("setMetronome", {{"beatPattern", pattern}});
}

void UiCommands::SetMetronomeSubdivision(const std::string& subdivision)
{
    mClient.Send("setMetronome", {{"subdivision", subdivision}});
}

void UiCommands::PlayScaleGuide(const nlohmann::json& request, double volume, int bar)
{
    nlohmann::json payload = {{"action", "play"}, {"request", request}, {"volume", volume}};

    if (bar >= 0)
    {
        payload["bar"] = bar;
    }

    mClient.Send("scaleGuide", payload);
}

void UiCommands::PlayScaleExample(const nlohmann::json& request, double volume)
{
    mClient.Send("scaleGuide", {{"action", "playScale"}, {"request", request}, {"volume", volume}});
}

void UiCommands::PlayScaleGuideChord(const nlohmann::json& request, const std::vector<int>& frets, double volume)
{
    mClient.Send("scaleGuide", {{"action", "playChord"}, {"request", request}, {"frets", frets}, {"volume", volume}});
}

void UiCommands::PlayScaleGuideNote(int midi, double volume)
{
    mClient.Send("scaleGuide", {{"action", "playNote"}, {"midi", midi}, {"volume", volume}});
}

void UiCommands::SetScaleGuideVolume(double volume)
{
    mClient.Send("scaleGuide", {{"action", "setVolume"}, {"volume", volume}});
}

void UiCommands::StopScaleGuide()
{
    mClient.Send("scaleGuide", {{"action", "stop"}});
}

void UiCommands::PreviewDemoClip(const std::string& clipId, bool repeat)
{
    mClient.Send("previewDemoAudio", {{"clipId", clipId}, {"repeat", repeat}});
}

void UiCommands::PreviewRiff(const std::string& takeId)
{
    mClient.Send("previewRiffTake", {{"takeId", takeId}, {"enableGuidance", false}});
}

void UiCommands::StopDemo()
{
    mClient.Send("stopDemoAudio");
}

void UiCommands::RenderDemoClip(const std::string& clipId, int sampleRate)
{
    mClient.Send("renderDemoAudio", {{"clipId", clipId}, {"renderSampleRate", sampleRate}});
}

void UiCommands::RenderRiffTake(const std::string& takeId, int sampleRate)
{
    mClient.Send("renderDemoAudio", {{"takeId", takeId}, {"renderSampleRate", sampleRate}});
}

// ── Settings and device ──────────────────────────────────────────────────────

void UiCommands::SetSetting(const std::string& key, const nlohmann::json& value)
{
    auto& state = mClient.MutableState();
    state.appSettings[key] = value;
    mClient.Send("setSetting", {{"key", key}, {"value", value}});

    // The engine does not echo a setting back to the UI that set it, so the views that read
    // it (the UI scale, the demo clip) hear of it here.
    mClient.Notify(Topic::Session);
    mClient.SyncLooperEnabled();
}

void UiCommands::SetTheme(const std::string& theme)
{
    auto& state = mClient.MutableState();
    state.theme = theme;
    state.appSettings["theme"] = theme;
    mClient.Send("setTheme", {{"theme", theme}});
    mClient.Notify(Topic::Session);
}

void UiCommands::PatchUiSettings(const nlohmann::json& patch)
{
    auto& state = mClient.MutableState();

    if (!state.uiSettings.is_object())
    {
        state.uiSettings = nlohmann::json::object();
    }

    state.uiSettings.merge_patch(patch);
    mClient.Send("uiSettingsChanged", {{"patch", patch}});
}

void UiCommands::SetResourceFavorite(const std::string& resourceId, bool favorite)
{
    mClient.Send("setResourceFavorite", {{"resourceId", resourceId}, {"favorite", favorite}});
}

void UiCommands::UpdateLibraryResource(const std::string& resourceType, const std::string& resourceId,
                                       const std::string& name, const std::string& category,
                                       const std::vector<std::string>& tags)
{
    mClient.Send("updateLibraryResource", {{"resourceType", resourceType},
                                           {"resourceId", resourceId},
                                           {"name", name},
                                           {"category", category},
                                           {"tags", tags}});
}

void UiCommands::BatchUpdateLibraryResources(const nlohmann::json& payload)
{
    mClient.Send("batchUpdateLibraryResources", payload);
}

void UiCommands::DeleteLibraryResource(const std::string& resourceType, const std::string& resourceId)
{
    mClient.Send("deleteLibraryResource", {{"resourceType", resourceType}, {"resourceId", resourceId}});
}

void UiCommands::ForgetLibraryResource(const std::string& resourceType, const std::string& resourceId)
{
    mClient.Send("cleanupResourceLibrary",
                 {{"scope", resourceType},
                  {"removeFiles", false},
                  {"resources", nlohmann::json::array({{{"type", resourceType}, {"id", resourceId}}})}});
}

void UiCommands::CleanupResourceLibrary(const std::string& scope,
                                        const std::vector<std::pair<std::string, std::string>>& resources,
                                        bool removeFiles)
{
    auto list = nlohmann::json::array();

    for (const auto& [type, id] : resources)
    {
        list.push_back({{"type", type}, {"id", id}});
    }

    mClient.Send("cleanupResourceLibrary", {{"scope", scope}, {"removeFiles", removeFiles}, {"resources", list}});
}

void UiCommands::BrowseLibraryResourcePath(const std::string& resourceType, const std::string& resourceId)
{
    mClient.Send("browseLibraryResourcePath", {{"resourceType", resourceType}, {"resourceId", resourceId}});
}

void UiCommands::QueryResourceUsage(const std::string& resourceType, const std::string& resourceId)
{
    mClient.Send("queryResourceUsage", {{"resourceType", resourceType}, {"resourceId", resourceId}});
}

void UiCommands::PreviewRemoteResource(const std::string& resourceType, const std::string& tempResourceId,
                                       const std::string& nodeId, int resourceIndex, bool isZip,
                                       const std::string& base64)
{
    mClient.Send("previewRemoteResource", {{"resourceType", resourceType},
                                           {"tempResourceId", tempResourceId},
                                           {"nodeId", nodeId},
                                           {"resourceIndex", std::max(0, resourceIndex)},
                                           {"isZip", isZip},
                                           {"data", base64}});
}

void UiCommands::CancelPreviewResource(const std::string& nodeId, int resourceIndex, bool restoreOriginal)
{
    mClient.Send(
        "cancelPreviewResource",
        {{"nodeId", nodeId}, {"resourceIndex", std::max(0, resourceIndex)}, {"restoreOriginal", restoreOriginal}});
}

void UiCommands::AudioDevice(const std::string& action, nlohmann::json payload)
{
    if (!payload.is_object())
    {
        payload = nlohmann::json::object();
    }

    payload["action"] = action;
    mClient.Send("audioDevice", std::move(payload));
}

void UiCommands::RunSignalPathTest()
{
    mClient.Send("runSignalPathTest", {{"frequency", 440}, {"duration", 1.0}});
}

void UiCommands::BrowseUiBackgroundImage()
{
    mClient.Send("browseUiBackgroundImage", nlohmann::json::object());
}

void UiCommands::ClearUiBackgroundImage()
{
    SetSetting(visualizer_background::kImageSetting, nullptr);
    mClient.Send("clearUiBackgroundImage", nlohmann::json::object());
}

void UiCommands::OpenUrl(const std::string& url)
{
    mClient.Send("openUrl", {{"url", url}});
}

void UiCommands::SetWindowChrome(std::uint32_t caption, std::uint32_t text, std::uint32_t border)
{
    const auto hex = [](std::uint32_t rgb) {
        char out[8];
        std::snprintf(out, sizeof(out), "#%06x", static_cast<unsigned>(rgb & 0xffffffu));
        return std::string(out);
    };
    mClient.Send("setWindowChrome", {{"caption", hex(caption)}, {"text", hex(text)}, {"border", hex(border)}});
}

void UiCommands::AnswerAppClose(bool close)
{
    mClient.Send("appClose", {{"state", close ? "close" : "asking"}});
}

// ── Effect layouts ───────────────────────────────────────────────────────────

void UiCommands::SaveEffectLayout(const std::string& effectType, const std::string& blendId,
                                  const std::string& layoutId, const nlohmann::json& layout)
{
    mClient.Send("saveEffectLayout",
                 {{"effectType", effectType}, {"blendId", blendId}, {"layoutId", layoutId}, {"layout", layout}});
}

void UiCommands::DeleteEffectLayout(const std::string& effectType, const std::string& blendId,
                                    const std::string& layoutId)
{
    mClient.Send("deleteLayout", {{"effectType", effectType}, {"blendId", blendId}, {"layoutId", layoutId}});
}

void UiCommands::DeleteBlendDefinition(const std::string& blendId)
{
    mClient.Send("deleteBlendDefinition", {{"blendId", blendId}});
}

void UiCommands::DeleteCompositeDefinition(const std::string& compositeId)
{
    mClient.Send("deleteCompositeDefinition", {{"id", compositeId}});
}

void UiCommands::BrowseLayoutImage(const std::string& layoutId, const std::string& purpose, int layerIndex,
                                   const std::string& paramKey, const std::string& pickerId)
{
    nlohmann::json payload = {
        {"layoutId", layoutId}, {"purpose", purpose}, {"layerIndex", layerIndex}, {"paramKey", paramKey}};

    if (!pickerId.empty())
    {
        payload["pickerId"] = pickerId;
    }

    mClient.Send("browseLayoutImage", std::move(payload));
}

void UiCommands::SetLayoutImageCategory(const std::string& imageId, const std::string& category)
{
    if (imageId.empty())
    {
        return;
    }

    auto& images = mClient.MutableState().layouts.images;

    if (const auto it = images.find(imageId); it != images.end() && !it->second.factory)
    {
        it->second.category = category;
        ++mClient.MutableState().layouts.revision;
        mClient.Notify(Topic::EffectLayouts);
    }

    mClient.Send("setLayoutImageCategory", {{"imageId", imageId}, {"category", category}});
}

void UiCommands::SetLayoutImageCredit(const std::string& imageId, const std::string& license, const std::string& credit)
{
    if (imageId.empty())
    {
        return;
    }

    auto& images = mClient.MutableState().layouts.images;

    if (const auto it = images.find(imageId); it != images.end() && !it->second.factory)
    {
        it->second.license = license;
        it->second.credit = credit;
        ++mClient.MutableState().layouts.revision;
        mClient.Notify(Topic::EffectLayouts);
    }

    mClient.Send("setLayoutImageCredit", {{"imageId", imageId}, {"license", license}, {"credit", credit}});
}

void UiCommands::ExportEffectLayout(const nlohmann::json& layout, const std::string& fileName)
{
    mClient.Send("exportEffectLayout", {{"layout", layout}, {"fileName", fileName}});
}

void UiCommands::ImportEffectLayout(const std::string& layoutId, const std::string& effectType,
                                    const std::string& blendId)
{
    nlohmann::json payload = {{"layoutId", layoutId}, {"effectType", effectType}};

    if (!blendId.empty())
    {
        payload["blendId"] = blendId;
    }

    mClient.Send("importEffectLayout", std::move(payload));
}

// ── Tone sharing ─────────────────────────────────────────────────────────────

void UiCommands::InstallPresetArchives(const nlohmann::json& entry, const std::string& folder, nlohmann::json archives)
{
    const auto entryId = entry.value("id", std::string{});
    mClient.MutableState().toneInstalls[entryId] = ToneInstall{};
    mClient.Notify(Topic::Tones);

    nlohmann::json payload = {{"requestId", entryId}, {"entry", entry}, {"archives", std::move(archives)}};

    if (!folder.empty())
    {
        payload["folder"] = folder;
    }

    mClient.Send("installPresetArchives", std::move(payload));
}

void UiCommands::ImportPresetArchiveFile(const std::string& requestId, const std::string& path)
{
    nlohmann::json payload = {{"requestId", requestId}};

    if (!path.empty())
    {
        payload["path"] = path;
    }

    mClient.Send("importPresetArchiveFile", std::move(payload));
}

void UiCommands::ExportPresetArchive(const std::vector<std::string>& presetIds, const std::string& name,
                                     const std::string& folderId, bool collection)
{
    nlohmann::json payload = {{"presetIds", presetIds}, {"name", name}};

    if (!folderId.empty())
    {
        payload["folderId"] = folderId;
    }

    if (collection)
    {
        payload["collection"] = true;
    }

    mClient.Send("exportPresetArchive", std::move(payload));
}

bool UiCommands::StartPresetArchiveSession(const std::string& path)
{
    // The engine takes the archive's bytes, as the web UI's drop sends them (archive.ts).
    const auto file = util::PathFromUtf8(path);
    const auto bytes = util::ReadFileBytes(file);

    if (bytes.empty())
    {
        return false;
    }

    mClient.Send("startPresetArchiveSession",
                 {{"fileName", util::PathToUtf8(file.filename())}, {"data", util::EncodeBase64(bytes)}});
    return true;
}

void UiCommands::EndPresetArchiveSession()
{
    mClient.Send("endPresetArchiveSession");
}

void UiCommands::ExportPresetArchiveSession()
{
    const auto& state = mClient.State();
    std::vector<std::string> ids;

    for (const auto& preset : state.presetList)
    {
        ids.push_back(preset.id);
    }

    // The engine takes an archive suffix (.soundshed.presets, .zip) off the name itself.
    const std::string name = state.presetArchiveSession && !state.presetArchiveSession->archiveName.empty()
                                 ? state.presetArchiveSession->archiveName
                                 : std::string("Preset-Archive-Session");
    ExportPresetArchive(ids, name, kPresetFolderAll, true);
}

void UiCommands::DeleteInstalledPresetArchive(const std::string& entryId)
{
    mClient.Send("deleteInstalledPresetArchive", {{"id", entryId}});
}

// ── MIDI and automation ─────────────────────────────────────────────────────────

void UiCommands::GetAutomation()
{
    mClient.Send("getAutomation");
}

void UiCommands::SetAutomationSlot(const std::string& slotId, const std::optional<std::string>& label,
                                   const std::optional<std::string>& address, const std::string& presetId,
                                   const std::string& nodeSelector)
{
    nlohmann::json payload = {{"slotId", slotId}};

    if (label)
    {
        payload["label"] = *label;
    }

    if (address)
    {
        payload["address"] = *address;
    }

    if (!presetId.empty())
    {
        payload["presetId"] = presetId;
    }

    if (!nodeSelector.empty())
    {
        payload["nodeSelector"] = nodeSelector;
    }

    mClient.Send("setAutomationSlot", std::move(payload));
}

void UiCommands::SetAutomationMidiMap(const std::string& slotId, const AutomationMidiMap& map)
{
    mClient.Send("setAutomationSlot", {{"slotId", slotId},
                                       {"midiMap",
                                        {{"eventType", map.eventType},
                                         {"channel", map.channel},
                                         {"controller", map.controller},
                                         {"mode", map.mode},
                                         {"sensitivity", map.sensitivity},
                                         {"pickupRange", map.pickupRange}}}});
}

void UiCommands::ClearAutomationMidiMap(const std::string& slotId)
{
    mClient.Send("setAutomationSlot", {{"slotId", slotId}, {"midiMap", nullptr}});
}

void UiCommands::ClearAutomationKeyMap(const std::string& slotId)
{
    mClient.Send("setAutomationSlot", {{"slotId", slotId}, {"keyMap", nullptr}});
}

void UiCommands::RemoveAutomationSlot(const std::string& slotId)
{
    mClient.Send("removeAutomationSlot", {{"slotId", slotId}});
}

void UiCommands::SetAutomationValue(const std::string& slotId, double value, bool toggle)
{
    nlohmann::json payload = {{"slotId", slotId}, {"value", value}, {"source", "ui"}};

    if (toggle)
    {
        payload["toggle"] = true;
    }

    mClient.Send("setAutomationValue", std::move(payload));
}

void UiCommands::ArmMidiLearn(const std::string& slotId, std::optional<int> mode)
{
    // The engine does not say which slot listens; this UI keeps it, as the web UI does.
    mClient.MutableState().automation.midiLearnSlotId = slotId;
    nlohmann::json payload = {{"slotId", slotId}};

    if (mode)
    {
        payload["mode"] = *mode;
    }

    mClient.Send("armMidiLearn", std::move(payload));
    mClient.Notify(Topic::Automation);
}

void UiCommands::CancelMidiLearn()
{
    auto& automation = mClient.MutableState().automation;

    if (automation.midiLearnSlotId.empty())
    {
        return;
    }

    automation.midiLearnSlotId.clear();
    mClient.Send("cancelMidiLearn");
    mClient.Notify(Topic::Automation);
}

void UiCommands::SetMidiLogEnabled(bool enabled)
{
    mClient.MutableState().automation.midiLogEnabled = enabled;
    mClient.Send("setMidiLogEnabled", {{"enabled", enabled}});
    mClient.Notify(Topic::Automation);
}

void UiCommands::ArmKeyLearn(const std::string& slotId)
{
    // Shown at once; the engine's answer (keyLearnSlotId in "automation") stands.
    mClient.MutableState().automation.keyLearnSlotId = slotId;
    mClient.Send("armKeyLearn", {{"slotId", slotId}});
    mClient.Notify(Topic::Automation);
}

void UiCommands::AutomationKey(const std::string& key, bool repeat, bool ctrl, bool alt, bool meta)
{
    nlohmann::json payload = {{"key", key}, {"repeat", repeat}};

    if (ctrl)
    {
        payload["ctrl"] = true;
    }

    if (alt)
    {
        payload["alt"] = true;
    }

    if (meta)
    {
        payload["meta"] = true;
    }

    mClient.Send("automationKey", std::move(payload));
}
} // namespace guitarfx::uiclient
