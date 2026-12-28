/**
 * PluginControllerEffectPresets.cpp - User-saved presets for a single effect
 * type.
 *
 * Factory presets live in the effect registry (EffectTypeInfo::presets); these
 * are the custom half of that same vocabulary, kept in UI storage so they are
 * shared across presets rather than baked into any one of them.
 *
 * A registry factory preset is only parameter values. A user preset is
 * everything the node was set to — its parameters, its resources (the NAM model,
 * the IR, the hosted plugin) and its config (a blend, an oversampling override, a
 * hosted plugin's state) — so loading it into another chain gives the same sound.
 * Entries saved before resources and config were captured carry parameters
 * only, and loading one leaves the node's resources and config alone.
 *
 * Factory archives can ship entries of that same shape (mFactoryArchiveEffectPresets),
 * choosing the factory models, IRs and blends they carry. They are read-only, sent to
 * the UI as `factoryByEffectType`, and applied here like a user preset.
 */

#include "PluginController.h"

#include "controller/internal/ControllerUtils.h"
#include "controller/internal/HostedPluginSupport.h"
#include "controller/internal/NamResourceMetadata.h"
#include "dsp/EffectRegistry.h"
#include "presets/PresetStorage.h"
#include "i18n/Strings.h"

#include <map>
#include <set>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
constexpr const char* kEffectPresetsFile = "effect-presets.json";

nlohmann::json NormalizeEffectPresetsDocument(nlohmann::json document)
{
    if (!document.is_object())
    {
        document = nlohmann::json::object();
    }

    if (!document.contains("byEffectType") || !document["byEffectType"].is_object())
    {
        document["byEffectType"] = nlohmann::json::object();
    }

    return document;
}

/// Config a node carries about its moment rather than its settings: a request to open the
/// plugin editor, the last load error, and the length that stands in for a scrubbed plugin
/// state. None of it is saved, and loading a preset leaves the node's own copy in place.
bool IsTransientNodeConfigKey(const std::string& key)
{
    return key == "showPluginEditor" || key == "openPluginEditor" || key == kHostedPluginLastErrorCodeConfigKey ||
           key == kHostedPluginStateLengthConfigKey;
}

/// Injected from the interface calibration each time a chain is built, never the node's own.
bool IsCalibrationParam(const std::string& id)
{
    return id == "calibrationInputLevel" || id == "calibrationInputLevelEnabled" || id == "calibrationOutputLevel";
}

/// The node's settings as an effect preset entry, without its id or name.
nlohmann::json CaptureNodeSettings(const GraphNode& node)
{
    nlohmann::json entry;
    entry["parameters"] = nlohmann::json::object();

    for (const auto& [key, value] : node.params)
    {
        if (IsCalibrationParam(key))
        {
            continue;
        }

        entry["parameters"][key] = value;
    }

    entry["resources"] = nlohmann::json::array();

    for (const auto& resource : node.resources)
    {
        entry["resources"].push_back(SerializeResourceRef(resource));
    }

    entry["config"] = nlohmann::json::object();

    for (const auto& [key, value] : node.config)
    {
        if (!IsTransientNodeConfigKey(key))
        {
            entry["config"][key] = value;
        }
    }

    return entry;
}

/// Every declared parameter as the entry has it: older ids and values brought up to date as a stored
/// preset's are, and a parameter newer than the entry at its default, so that nothing of the node's
/// own (an extra EQ band) plays on under the preset.
std::map<std::string, double> CompleteSavedParams(const std::string& type, const nlohmann::json& saved)
{
    GraphNode node;
    node.type = type;

    for (const auto& [key, value] : saved.items())
    {
        if (value.is_number())
        {
            node.params[key] = value.get<double>();
        }
    }

    CanonicalizeNodeParams(node);
    MigrateLegacyNodeParams(node);

    if (const auto info = EffectRegistry::Instance().GetTypeInfo(type))
    {
        for (const auto& def : info->parameters)
        {
            if (!IsCalibrationParam(def.id))
            {
                node.params.try_emplace(def.id, def.defaultValue);
            }
        }
    }

    return node.params;
}

/// The entry with `presetId` among `byEffectType[effectType]`, or nullptr.
const nlohmann::json* FindEffectPresetEntry(const nlohmann::json& byEffectType, const std::string& effectType,
                                            const std::string& presetId)
{
    const auto presets = byEffectType.find(effectType);

    if (presets == byEffectType.end() || !presets->is_array())
    {
        return nullptr;
    }

    for (const auto& entry : *presets)
    {
        if (entry.is_object() && entry.value("id", "") == presetId)
        {
            return &entry;
        }
    }

    return nullptr;
}

/// Compared as saved: a node's refs also carry library metadata that is never stored, and
/// would otherwise make every load look like a new model.
bool SameResources(const std::vector<ResourceRef>& a, const std::vector<ResourceRef>& b)
{
    return std::equal(a.begin(), a.end(), b.begin(), b.end(), [](const ResourceRef& x, const ResourceRef& y) {
        return SerializeResourceRef(x) == SerializeResourceRef(y);
    });
}

/// The store as the UI sees it: hosted plugin state chunks can be megabytes and the UI never
/// needs them, the same rule ScrubHostedPluginStateForUi applies to graphs.
nlohmann::json ScrubEffectPresetsForUi(nlohmann::json byEffectType)
{
    for (auto& [effectType, presets] : byEffectType.items())
    {
        if (!presets.is_array())
        {
            continue;
        }

        for (auto& entry : presets)
        {
            if (!entry.is_object() || !entry.contains("config") || !entry["config"].is_object())
            {
                continue;
            }

            auto& config = entry["config"];

            if (config.contains(kHostedPluginStateConfigKey) && config[kHostedPluginStateConfigKey].is_string())
            {
                config[kHostedPluginStateLengthConfigKey] =
                    std::to_string(config[kHostedPluginStateConfigKey].get_ref<const std::string&>().size());
                config.erase(kHostedPluginStateConfigKey);
            }
        }
    }

    return byEffectType;
}
} // namespace

void PluginController::BroadcastEffectPresets()
{
    const auto document =
        NormalizeEffectPresetsDocument(LoadUiStorageJson(kEffectPresetsFile, nlohmann::json::object()));
    nlohmann::json msg;
    msg["type"] = "effectPresets";
    msg["byEffectType"] = ScrubEffectPresetsForUi(document["byEffectType"]);
    msg["factoryByEffectType"] = IsFactoryPresetArchiveLoadingEnabled()
                                     ? ScrubEffectPresetsForUi(mFactoryArchiveEffectPresets)
                                     : nlohmann::json::object();
    SendMessageToUI(msg.dump());
}

void PluginController::HandleGetEffectPresetsRequest()
{
    BroadcastEffectPresets();
}

void PluginController::HandleSaveEffectPresetRequest(const nlohmann::json& payload)
{
    const std::string effectType = payload.value("effectType", "");
    const std::string name = payload.value("name", "");
    const std::string nodeId = payload.value("nodeId", "");

    if (effectType.empty() || name.empty())
    {
        return;
    }

    // With a nodeId the engine's own copy of the node is the snapshot: the UI's draft has
    // no hosted plugin state, and the live plugin may have moved on from the stored one.
    // Without one (an older client), the parameters it sent are all there is to save.
    nlohmann::json settings;
    auto* graph = nodeId.empty() ? nullptr : ResolveEditTarget();
    const auto* node = graph ? graph->FindNode(nodeId) : nullptr;

    if (node)
    {
        settings = CaptureNodeSettings(*node);

        if (IsHostedPluginNode(*node) && !mActivePresetId.empty())
        {
            auto liveState = ReadLiveNodeConfig(mActivePresetId, nodeId, kHostedPluginStateConfigKey);

            if (!liveState.empty())
            {
                settings["config"][kHostedPluginStateConfigKey] = std::move(liveState);
            }
        }
    }
    else
    {
        const auto parameters = payload.value("parameters", nlohmann::json::object());

        if (!parameters.is_object())
        {
            return;
        }

        settings["parameters"] = parameters;
    }

    auto document = NormalizeEffectPresetsDocument(LoadUiStorageJson(kEffectPresetsFile, nlohmann::json::object()));

    auto& presets = document["byEffectType"][effectType];

    if (!presets.is_array())
    {
        presets = nlohmann::json::array();
    }

    // Saving under an existing name overwrites that entry in place, keeping its id
    // so any UI selection pointing at it stays valid.
    auto existing = std::find_if(presets.begin(), presets.end(),
                                 [&name](const nlohmann::json& entry) { return entry.value("name", "") == name; });

    if (existing == presets.end())
    {
        nlohmann::json entry;
        entry["id"] = "efp-" + GenerateGuidV4String();
        entry["name"] = name;
        presets.push_back(std::move(entry));
        existing = std::prev(presets.end());
    }

    // Replaced whole, so an entry saved from a node without resources does not keep an older
    // save's model.
    existing->erase("resources");
    existing->erase("config");

    for (auto it = settings.begin(); it != settings.end(); ++it)
    {
        (*existing)[it.key()] = std::move(it.value());
    }

    SaveUiStorageJson(kEffectPresetsFile, document);
    InvalidateResourceUsageIndex();
    BroadcastEffectPresets();
}

void PluginController::HandleApplyEffectPresetRequest(const nlohmann::json& payload)
{
    const std::string nodeId = payload.value("nodeId", "");
    const std::string effectType = payload.value("effectType", "");
    const std::string presetId = payload.value("presetId", "");

    if (nodeId.empty() || effectType.empty() || presetId.empty())
    {
        return;
    }

    const auto document =
        NormalizeEffectPresetsDocument(LoadUiStorageJson(kEffectPresetsFile, nlohmann::json::object()));
    auto& registry = EffectRegistry::Instance();
    const auto* found = FindEffectPresetEntry(document["byEffectType"], effectType, presetId);

    // A factory archive's entries sit under the canonical type, and are offered only while
    // factory archives load.
    if (!found && IsFactoryPresetArchiveLoadingEnabled())
    {
        found = FindEffectPresetEntry(mFactoryArchiveEffectPresets, registry.Resolve(effectType), presetId);
    }

    if (!found)
    {
        ReportErrorToUI(Tr("engine.effectPresetNotFound"), Tr("engine.noSavedPresetWithId", {{"presetId", presetId}}));
        return;
    }

    const nlohmann::json entry = *found;

    auto* graph = ResolveEditTarget();
    auto* node = graph ? graph->FindNode(nodeId) : nullptr;

    if (!node)
    {
        return;
    }

    if (registry.Resolve(node->type) != registry.Resolve(effectType))
    {
        AppendSessionLog("Effect preset " + presetId + " is for " + effectType + ", not node " + nodeId + " (" +
                         node->type + ")");
        return;
    }

    // Parameters in the order the effect declares them, which is the order the ones that
    // bound others (Graphic EQ's band count) are declared in, then anything the effect does
    // not declare but the node already has: WASM and composite nodes carry their own.
    // A key neither knows is a parameter since renamed, and is left out.
    std::vector<std::pair<std::string, double>> params;
    const auto storedParams = entry.value("parameters", nlohmann::json::object());

    if (storedParams.is_object())
    {
        const auto savedParams = CompleteSavedParams(node->type, storedParams);
        const auto typeInfo = registry.GetTypeInfo(node->type);
        std::set<std::string> declared;

        if (typeInfo)
        {
            for (const auto& def : typeInfo->parameters)
            {
                declared.insert(def.id);

                if (const auto it = savedParams.find(def.id); it != savedParams.end())
                {
                    params.emplace_back(def.id, it->second);
                }
            }
        }

        const bool declaresNone = !typeInfo || typeInfo->parameters.empty();

        for (const auto& [key, value] : savedParams)
        {
            if (!declared.contains(key) && (declaresNone || node->params.contains(key)))
            {
                params.emplace_back(key, value);
            }
        }
    }

    // Resources and config replace the node's whole, when the entry carries them.
    std::optional<std::vector<ResourceRef>> resources;

    if (entry.contains("resources") && entry["resources"].is_array())
    {
        resources.emplace();

        for (const auto& resource : entry["resources"])
        {
            if (resource.is_object())
            {
                resources->push_back(DeserializeResourceRef(resource));
            }
        }
    }

    std::optional<std::map<std::string, std::string>> config;

    if (entry.contains("config") && entry["config"].is_object())
    {
        config.emplace();

        for (const auto& [key, value] : node->config)
        {
            if (IsTransientNodeConfigKey(key))
            {
                (*config)[key] = value;
            }
        }

        for (const auto& [key, value] : entry["config"].items())
        {
            if (value.is_string() && !IsTransientNodeConfigKey(key))
            {
                (*config)[key] = value.get<std::string>();
            }
        }
    }

    const bool resourcesChange = resources && !SameResources(*resources, node->resources);
    const bool configChanges = config && *config != node->config;

    for (const auto& [key, value] : params)
    {
        node->params[key] = value;
    }

    if (!resourcesChange && !configChanges)
    {
        // Parameters alone: set on the running chain, as a knob turn would, with no rebuild.
        const std::string slotId = mActivePresetId.empty() ? "p1" : mActivePresetId;
        SyncActivePresetSceneGraph();
        {
            std::lock_guard<std::mutex> lock(mDSPMutex);

            for (const auto& [key, value] : params)
            {
                mPresetMixer.SetNodeParam(slotId, nodeId, key, value);
            }
        }

        ApplyDeferredNodeRebuilds();
        MirrorActivePresetJson();
        mPendingStateBroadcast = true;

        return;
    }

    // A new model, IR, plugin or config means rebuilding the chain, as choosing one does.
    // Other hosted plugins in it are torn down and restored from config, so their live
    // state is folded in first.
    CaptureLiveHostedPluginStateIntoActivePreset();
    graph = ResolveEditTarget();
    node = graph ? graph->FindNode(nodeId) : nullptr;

    if (!node)
    {
        return;
    }

    if (resourcesChange)
    {
        node->resources = std::move(*resources);
    }

    if (configChanges)
    {
        node->config = std::move(*config);
    }

    RefreshWasmNodeDescriptor(*node);

    // The rebuild replaces the working copy, so nothing may read `node` after it.
    const bool resetNamLevels =
        IsNamEffectType(node->type) && !node->resources.empty() && node->resources.front().IsValid();
    node = nullptr;
    graph = nullptr;

    if (!mActivePreset)
    {
        return;
    }

    SyncActivePresetSceneGraph();
    ApplyActivePresetInItsSlot();
    mPendingStateBroadcast = true;

    if (resetNamLevels)
    {
        ResetNamNodeLevelState(nodeId);
    }
}

void PluginController::HandleDeleteEffectPresetRequest(const nlohmann::json& payload)
{
    const std::string effectType = payload.value("effectType", "");
    const std::string presetId = payload.value("presetId", "");

    if (effectType.empty() || presetId.empty())
    {
        return;
    }

    auto document = NormalizeEffectPresetsDocument(LoadUiStorageJson(kEffectPresetsFile, nlohmann::json::object()));

    if (!document["byEffectType"].contains(effectType))
    {
        return;
    }

    auto& presets = document["byEffectType"][effectType];

    if (!presets.is_array())
    {
        return;
    }

    nlohmann::json remaining = nlohmann::json::array();

    for (const auto& entry : presets)
    {
        if (entry.value("id", "") != presetId)
        {
            remaining.push_back(entry);
        }
    }

    if (remaining.size() == presets.size())
    {
        return; // nothing matched — leave the file untouched
    }

    if (remaining.empty())
    {
        document["byEffectType"].erase(effectType);
    }
    else
    {
        presets = std::move(remaining);
    }

    SaveUiStorageJson(kEffectPresetsFile, document);
    InvalidateResourceUsageIndex();
    BroadcastEffectPresets();
}

void PluginController::ForEachEffectPresetResourceRef(
    const std::function<void(const ResourceRef& ref, const std::string& presetName, const std::string& presetId,
                             const std::string& effectType)>& visit) const
{
    const auto visitAll = [&visit](const nlohmann::json& byEffectType) {
        if (!byEffectType.is_object())
        {
            return;
        }

        for (auto it = byEffectType.begin(); it != byEffectType.end(); ++it)
        {
            const std::string effectType = it.key();
            const auto& presets = it.value();

            if (!presets.is_array())
            {
                continue;
            }

            for (const auto& entry : presets)
            {
                if (!entry.is_object() || !entry.contains("resources") || !entry["resources"].is_array())
                {
                    continue;
                }

                const std::string presetId = entry.value("id", "");
                std::string name = entry.value("name", "");

                if (name.empty())
                {
                    name = presetId.empty() ? "Unnamed effect preset" : presetId;
                }

                for (const auto& resource : entry["resources"])
                {
                    if (resource.is_object())
                    {
                        visit(DeserializeResourceRef(resource), name, presetId, effectType);
                    }
                }
            }
        }
    };

    const auto document =
        NormalizeEffectPresetsDocument(LoadUiStorageJson(kEffectPresetsFile, nlohmann::json::object()));
    visitAll(document.at("byEffectType"));
    // A factory model or IR one of these alone uses is as much in use as one a factory preset does.
    visitAll(mFactoryArchiveEffectPresets);
}
} // namespace guitarfx
