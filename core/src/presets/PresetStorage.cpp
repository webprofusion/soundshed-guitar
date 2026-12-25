#include "presets/PresetStorage.h"
#include "presets/PresetTypesJson.h"
#include "dsp/EffectRegistry.h"
#include "dsp/EffectGuids.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"
#include <nlohmann/json.hpp>
#include <algorithm>
#include <fstream>
#include <iostream>
#include <sstream>
#include <unordered_set>

namespace guitarfx
{
namespace
{
bool HasUnsafeRelativeSegments(const std::filesystem::path& path)
{
    if (path.empty() || path.is_absolute())
    {
        return false;
    }

    for (const auto& segment : path)
    {
        if (segment == "..")
        {
            return true;
        }
    }

    return false;
}

std::filesystem::path ResolveStoredPathForRuntime(const std::filesystem::path& storedPath,
                                                  const std::optional<std::filesystem::path>& baseDirectory)
{
    if (storedPath.empty() || storedPath.is_absolute() || !baseDirectory.has_value())
    {
        return storedPath;
    }

    if (HasUnsafeRelativeSegments(storedPath))
    {
        return storedPath;
    }

    return (baseDirectory.value() / storedPath).lexically_normal();
}

std::filesystem::path BuildPathForStorage(const std::filesystem::path& runtimePath,
                                          const std::optional<std::filesystem::path>& baseDirectory)
{
    if (runtimePath.empty() || !baseDirectory.has_value())
    {
        return runtimePath;
    }

    std::error_code ec;
    auto normalizedRuntimePath = std::filesystem::weakly_canonical(runtimePath, ec);

    if (ec)
    {
        normalizedRuntimePath = runtimePath.lexically_normal();
    }

    ec.clear();
    auto normalizedBase = std::filesystem::weakly_canonical(baseDirectory.value(), ec);

    if (ec)
    {
        normalizedBase = baseDirectory.value().lexically_normal();
    }

    const auto relativePath = normalizedRuntimePath.lexically_relative(normalizedBase);

    if (!relativePath.empty() && !relativePath.is_absolute() && !HasUnsafeRelativeSegments(relativePath))
    {
        return relativePath;
    }

    return runtimePath;
}

nlohmann::json SerializePresetResourceRef(const ResourceRef& ref,
                                          const std::optional<std::filesystem::path>& baseDirectory)
{
    nlohmann::json json;

    if (!ref.resourceType.empty())
    {
        json["resourceType"] = ref.resourceType;
    }

    if (!ref.resourceId.empty())
    {
        json["resourceId"] = ref.resourceId;
    }

    if (!ref.filePath.empty())
    {
        json["filePath"] = util::PathToUtf8(BuildPathForStorage(ref.filePath, baseDirectory));
    }

    if (!ref.embeddedId.empty())
    {
        json["embeddedId"] = ref.embeddedId;
    }

    if (!ref.parameterId.empty())
    {
        json["parameterId"] = ref.parameterId;
    }

    if (ref.parameterValue.has_value())
    {
        json["parameterValue"] = *ref.parameterValue;
    }

    if (!ref.parameters.empty())
    {
        json["parameters"] = nlohmann::json::object();

        for (const auto& [key, value] : ref.parameters)
        {
            json["parameters"][key] = value;
        }
    }

    if (!ref.source.empty())
    {
        json["source"] = ref.source;
    }

    return json;
}

ResourceRef DeserializePresetResourceRef(const nlohmann::json& json,
                                         const std::optional<std::filesystem::path>& baseDirectory)
{
    ResourceRef ref;
    // Support both long-form (resourceType/resourceId) and short-form (type/id)
    ref.resourceType = json.value("resourceType", json.value("type", ""));
    ref.resourceId = json.value("resourceId", json.value("id", ""));
    ref.filePath = ResolveStoredPathForRuntime(util::PathFromUtf8(json.value("filePath", "")), baseDirectory);
    ref.embeddedId = json.value("embeddedId", "");
    ref.parameterId = json.value("parameterId", "");

    if (json.contains("parameterValue") && json["parameterValue"].is_number())
    {
        ref.parameterValue = json["parameterValue"].get<double>();
    }

    if (json.contains("parameters") && json["parameters"].is_object())
    {
        for (const auto& [key, value] : json["parameters"].items())
        {
            if (value.is_number())
            {
                ref.parameters[key] = value.get<double>();
            }
        }
    }

    ref.source = DeserializeResourceSource(json);
    return ref;
}

nlohmann::json SerializeGraphNode(const GraphNode& node, const std::optional<std::filesystem::path>& baseDirectory)
{
    nlohmann::json json;
    json["id"] = node.id;
    json["type"] = node.type;

    if (!node.category.empty())
    {
        json["category"] = node.category;
    }

    if (!node.label.empty())
    {
        json["label"] = node.label;
    }

    if (!node.title.empty())
    {
        json["title"] = node.title;
    }

    if (!node.enabled)
    {
        json["enabled"] = node.enabled;
    }

    if (!node.channelMode.empty())
    {
        json["channelMode"] = node.channelMode;
    }

    if (!node.params.empty())
    {
        json["params"] = nlohmann::json::object();

        for (const auto& [key, value] : node.params)
        {
            json["params"][key] = value;
        }
    }

    if (!node.config.empty())
    {
        json["config"] = nlohmann::json::object();

        for (const auto& [key, value] : node.config)
        {
            json["config"][key] = value;
        }
    }

    const bool isBlendRef = node.type == EffectGuids::kAmpNamBlend && node.config.find("blendId") != node.config.end();

    if (!node.resources.empty() && !isBlendRef)
    {
        json["resources"] = nlohmann::json::array();

        for (const auto& res : node.resources)
        {
            if (res.IsValid())
            {
                json["resources"].push_back(SerializePresetResourceRef(res, baseDirectory));
            }
        }
    }

    return json;
}

GraphNode DeserializeGraphNode(const nlohmann::json& json, const std::optional<std::filesystem::path>& baseDirectory)
{
    GraphNode node;
    node.id = json.value("id", "");
    // The type as stored, legacy or retired id included: the migrations below read it that way,
    // and it is resolved to the canonical UUID once they have run.
    node.type = json.value("type", "");
    node.category = json.value("category", "");
    // Support both "label" and "displayName"
    node.label = json.value("label", json.value("displayName", ""));

    if (json.contains("title") && json["title"].is_string())
    {
        node.title = json["title"].get<std::string>();
    }

    if (json.contains("channelMode") && json["channelMode"].is_string())
    {
        node.channelMode = json["channelMode"].get<std::string>();
    }

    // Support both "enabled" and "bypassed" (inverted)
    if (json.contains("enabled"))
    {
        node.enabled = json.value("enabled", true);
    }
    else if (json.contains("bypassed"))
    {
        node.enabled = !json.value("bypassed", false);
    }
    else
    {
        node.enabled = true;
    }

    if (json.contains("params") && json["params"].is_object())
    {
        for (const auto& [key, value] : json["params"].items())
        {
            if (value.is_number())
            {
                node.params[key] = value.get<double>();
            }
        }
    }

    if (json.contains("config") && json["config"].is_object())
    {
        for (const auto& [key, value] : json["config"].items())
        {
            if (value.is_string())
            {
                node.config[key] = value.get<std::string>();
            }
        }
    }

    if (json.contains("resources") && json["resources"].is_array())
    {
        for (const auto& resJson : json["resources"])
        {
            if (resJson.is_object())
            {
                node.resources.push_back(DeserializePresetResourceRef(resJson, baseDirectory));
            }
        }
    }

    MigrateLegacyNodeParams(node);
    // Resolve legacy string IDs to canonical UUIDs for backward compatibility
    node.type = EffectRegistry::Instance().Resolve(node.type);
    return node;
}

nlohmann::json SerializeGraphEdge(const GraphEdge& edge)
{
    nlohmann::json json;
    json["from"] = edge.from;
    json["to"] = edge.to;

    if (edge.fromPort != 0)
    {
        json["fromPort"] = edge.fromPort;
    }

    if (edge.toPort != 0)
    {
        json["toPort"] = edge.toPort;
    }

    if (edge.gain != 1.0)
    {
        json["gain"] = edge.gain;
    }

    return json;
}

GraphEdge DeserializeGraphEdge(const nlohmann::json& json)
{
    GraphEdge edge;
    edge.from = json.value("from", "");
    edge.to = json.value("to", "");
    edge.fromPort = json.value("fromPort", 0);
    edge.toPort = json.value("toPort", 0);
    edge.gain = json.value("gain", 1.0);
    return edge;
}

nlohmann::json SerializeEmbeddedResource(const EmbeddedResource& res,
                                         const std::optional<std::filesystem::path>& baseDirectory)
{
    nlohmann::json json;
    json["id"] = res.id;
    json["type"] = res.type;
    json["name"] = res.name;

    if (!res.hash.empty())
    {
        json["hash"] = res.hash;
    }

    if (!res.data.empty())
    {
        json["data"] = res.data;
    }

    if (!res.originalPath.empty())
    {
        json["originalPath"] = util::PathToUtf8(BuildPathForStorage(res.originalPath, baseDirectory));
    }

    return json;
}

EmbeddedResource DeserializeEmbeddedResource(const nlohmann::json& json,
                                             const std::optional<std::filesystem::path>& baseDirectory)
{
    EmbeddedResource res;
    res.id = json.value("id", "");
    res.type = json.value("type", "");
    res.name = json.value("name", "");
    res.hash = json.value("hash", "");
    res.data = json.value("data", "");
    res.originalPath = ResolveStoredPathForRuntime(util::PathFromUtf8(json.value("originalPath", "")), baseDirectory);
    return res;
}

nlohmann::json SerializePresetScene(const PresetScene& scene, const std::optional<std::filesystem::path>& baseDirectory)
{
    nlohmann::json json;
    json["id"] = scene.id;

    if (!scene.title.empty())
    {
        json["title"] = scene.title;
    }

    nlohmann::json graph;
    graph["nodes"] = nlohmann::json::array();

    for (const auto& node : scene.graph.nodes)
    {
        graph["nodes"].push_back(SerializeGraphNode(node, baseDirectory));
    }

    graph["edges"] = nlohmann::json::array();

    for (const auto& edge : scene.graph.edges)
    {
        graph["edges"].push_back(SerializeGraphEdge(edge));
    }

    json["graph"] = std::move(graph);
    return json;
}

PresetScene DeserializePresetScene(const nlohmann::json& json,
                                   const std::optional<std::filesystem::path>& baseDirectory)
{
    PresetScene scene;
    scene.id = json.value("id", "");
    scene.title = json.value("title", "");

    if (json.contains("graph") && json["graph"].is_object())
    {
        const auto& graph = json["graph"];

        if (graph.contains("nodes") && graph["nodes"].is_array())
        {
            for (const auto& nodeJson : graph["nodes"])
            {
                scene.graph.nodes.push_back(DeserializeGraphNode(nodeJson, baseDirectory));
            }
        }

        if (graph.contains("edges") && graph["edges"].is_array())
        {
            for (const auto& edgeJson : graph["edges"])
            {
                scene.graph.edges.push_back(DeserializeGraphEdge(edgeJson));
            }
        }
    }

    EnsurePresetBoundaryGainNodes(scene.graph);
    return scene;
}
} // namespace

std::string PresetStorage::SerializeToJson(const Preset& preset)
{
    const std::optional<std::filesystem::path> noBaseDirectory;
    nlohmann::json json;
    Preset normalizedPreset = preset;
    NormalizePresetScenes(normalizedPreset);

    // Metadata
    json["id"] = normalizedPreset.id;
    json["name"] = normalizedPreset.name;
    json["version"] = normalizedPreset.version;

    if (!normalizedPreset.author.empty())
    {
        json["author"] = normalizedPreset.author;
    }

    if (!normalizedPreset.category.empty())
    {
        json["category"] = normalizedPreset.category;
    }

    if (!normalizedPreset.description.empty())
    {
        json["description"] = normalizedPreset.description;
    }

    if (!normalizedPreset.createdAt.empty())
    {
        json["createdAt"] = normalizedPreset.createdAt;
    }

    if (!normalizedPreset.modifiedAt.empty())
    {
        json["modifiedAt"] = normalizedPreset.modifiedAt;
    }

    if (!normalizedPreset.tags.empty())
    {
        json["tags"] = normalizedPreset.tags;
    }

    if (normalizedPreset.designedPeakInputDbfs.has_value())
    {
        json["designedPeakInputDbfs"] = normalizedPreset.designedPeakInputDbfs.value();
    }

    if (normalizedPreset.composite.has_value())
    {
        json["composite"] = SerializeCompositeSpec(*normalizedPreset.composite);
    }

    // Global signal chain settings are intentionally never persisted in presets—they are
    // per-instance state (app settings for standalone, host state for plugins) and must not
    // mix with portable preset data. Presets store only the signal graph / effects chain.

    if (!normalizedPreset.scenes.empty())
    {
        json["scenes"] = nlohmann::json::array();

        for (const auto& scene : normalizedPreset.scenes)
        {
            json["scenes"].push_back(SerializePresetScene(scene, noBaseDirectory));
        }
    }
    else
    {
        nlohmann::json graph;
        graph["nodes"] = nlohmann::json::array();

        for (const auto& node : normalizedPreset.graph.nodes)
        {
            graph["nodes"].push_back(SerializeGraphNode(node, noBaseDirectory));
        }

        graph["edges"] = nlohmann::json::array();

        for (const auto& edge : normalizedPreset.graph.edges)
        {
            graph["edges"].push_back(SerializeGraphEdge(edge));
        }

        json["graph"] = graph;
    }

    // Embedded resources
    if (!normalizedPreset.embeddedResources.empty())
    {
        json["embeddedResources"] = nlohmann::json::array();

        for (const auto& res : normalizedPreset.embeddedResources)
        {
            json["embeddedResources"].push_back(SerializeEmbeddedResource(res, noBaseDirectory));
        }
    }

    return json.dump(2);
}

std::optional<Preset> PresetStorage::DeserializeFromJson(const std::string& jsonStr)
{
    try
    {
        nlohmann::json json = nlohmann::json::parse(jsonStr);

        Preset preset;

        // Metadata
        preset.id = json.value("id", "");
        preset.name = json.value("name", "");

        // version can be an int or a string like "1.0"
        if (json.contains("version"))
        {
            if (json["version"].is_number())
            {
                preset.version = json["version"].get<int>();
            }
            else if (json["version"].is_string())
            {
                // Parse string version like "1.0" to int
                preset.version = std::stoi(json["version"].get<std::string>());
            }
        }

        // Also check formatVersion as an alternative
        if (json.contains("formatVersion") && json["formatVersion"].is_number())
        {
            preset.version = json["formatVersion"].get<int>();
        }

        preset.author = json.value("author", "");
        preset.category = json.value("category", "");
        preset.description = json.value("description", "");
        preset.createdAt = json.value("createdAt", "");
        preset.modifiedAt = json.value("modifiedAt", "");

        if (json.contains("tags") && json["tags"].is_array())
        {
            for (const auto& tag : json["tags"])
            {
                preset.tags.push_back(tag.get<std::string>());
            }
        }

        if (json.contains("designedPeakInputDbfs") && json["designedPeakInputDbfs"].is_number())
        {
            preset.designedPeakInputDbfs = json["designedPeakInputDbfs"].get<double>();
        }

        if (json.contains("composite") && json["composite"].is_object())
        {
            preset.composite = DeserializeCompositeSpec(json["composite"]);
        }

        // Legacy global/globalSignalChain settings are intentionally ignored.
        // Loaded presets should normalize to the graph-only model and discard any
        // saved global chain state from older files.
        preset.global = GlobalSettings{};
        preset.globalSignalChain.reset();

        // Signal graph
        if (json.contains("graph") && json["graph"].is_object())
        {
            const auto& graph = json["graph"];

            if (graph.contains("nodes") && graph["nodes"].is_array())
            {
                for (const auto& nodeJson : graph["nodes"])
                {
                    preset.graph.nodes.push_back(DeserializeGraphNode(nodeJson, std::nullopt));
                }
            }

            if (graph.contains("edges") && graph["edges"].is_array())
            {
                for (const auto& edgeJson : graph["edges"])
                {
                    preset.graph.edges.push_back(DeserializeGraphEdge(edgeJson));
                }
            }
        }

        if (json.contains("scenes") && json["scenes"].is_array())
        {
            for (const auto& sceneJson : json["scenes"])
            {
                if (sceneJson.is_object())
                {
                    preset.scenes.push_back(DeserializePresetScene(sceneJson, std::nullopt));
                }
            }
        }

        NormalizePresetScenes(preset);

        // Embedded resources
        if (json.contains("embeddedResources") && json["embeddedResources"].is_array())
        {
            for (const auto& resJson : json["embeddedResources"])
            {
                preset.embeddedResources.push_back(DeserializeEmbeddedResource(resJson, std::nullopt));
            }
        }

        return preset;
    }
    catch (const std::exception&)
    {
        return std::nullopt;
    }
}

bool PresetStorage::SaveToFile(const Preset& preset, const std::filesystem::path& path)
{
    try
    {
        std::filesystem::create_directories(path.parent_path());

        const std::optional<std::filesystem::path> baseDirectory = path.parent_path();
        Preset normalizedPreset = preset;
        NormalizePresetScenes(normalizedPreset);

        nlohmann::json json;

        json["id"] = normalizedPreset.id;
        json["name"] = normalizedPreset.name;
        json["version"] = normalizedPreset.version;

        if (!normalizedPreset.author.empty())
        {
            json["author"] = normalizedPreset.author;
        }

        if (!normalizedPreset.category.empty())
        {
            json["category"] = normalizedPreset.category;
        }

        if (!normalizedPreset.description.empty())
        {
            json["description"] = normalizedPreset.description;
        }

        if (!normalizedPreset.createdAt.empty())
        {
            json["createdAt"] = normalizedPreset.createdAt;
        }

        if (!normalizedPreset.modifiedAt.empty())
        {
            json["modifiedAt"] = normalizedPreset.modifiedAt;
        }

        if (!normalizedPreset.tags.empty())
        {
            json["tags"] = normalizedPreset.tags;
        }

        if (normalizedPreset.designedPeakInputDbfs.has_value())
        {
            json["designedPeakInputDbfs"] = normalizedPreset.designedPeakInputDbfs.value();
        }

        // Global signal chain settings are intentionally never persisted in presets—they are
        // per-instance state (app settings for standalone, host state for plugins) and must not
        // mix with portable preset data. Presets store only the signal graph / effects chain.

        if (!normalizedPreset.scenes.empty())
        {
            json["scenes"] = nlohmann::json::array();

            for (const auto& scene : normalizedPreset.scenes)
            {
                json["scenes"].push_back(SerializePresetScene(scene, baseDirectory));
            }
        }
        else
        {
            nlohmann::json graph;
            graph["nodes"] = nlohmann::json::array();

            for (const auto& node : normalizedPreset.graph.nodes)
            {
                graph["nodes"].push_back(SerializeGraphNode(node, baseDirectory));
            }

            graph["edges"] = nlohmann::json::array();

            for (const auto& edge : normalizedPreset.graph.edges)
            {
                graph["edges"].push_back(SerializeGraphEdge(edge));
            }

            json["graph"] = graph;
        }

        if (!normalizedPreset.embeddedResources.empty())
        {
            json["embeddedResources"] = nlohmann::json::array();

            for (const auto& res : normalizedPreset.embeddedResources)
            {
                json["embeddedResources"].push_back(SerializeEmbeddedResource(res, baseDirectory));
            }
        }

        return util::WriteTextFileAtomic(path, json.dump(2));
    }
    catch (const std::exception&)
    {
        return false;
    }
}

std::optional<Preset> PresetStorage::LoadFromFile(const std::filesystem::path& path)
{
    try
    {
        std::ifstream file(path);

        if (!file.is_open())
        {
            return std::nullopt;
        }

        nlohmann::json json = nlohmann::json::parse(file);
        Preset preset;

        preset.id = json.value("id", "");
        preset.name = json.value("name", "");

        if (json.contains("version"))
        {
            if (json["version"].is_number())
            {
                preset.version = json["version"].get<int>();
            }
            else if (json["version"].is_string())
            {
                preset.version = std::stoi(json["version"].get<std::string>());
            }
        }

        if (json.contains("formatVersion") && json["formatVersion"].is_number())
        {
            preset.version = json["formatVersion"].get<int>();
        }

        preset.author = json.value("author", "");
        preset.category = json.value("category", "");
        preset.description = json.value("description", "");
        preset.createdAt = json.value("createdAt", "");
        preset.modifiedAt = json.value("modifiedAt", "");

        if (json.contains("tags") && json["tags"].is_array())
        {
            for (const auto& tag : json["tags"])
            {
                preset.tags.push_back(tag.get<std::string>());
            }
        }

        if (json.contains("designedPeakInputDbfs") && json["designedPeakInputDbfs"].is_number())
        {
            preset.designedPeakInputDbfs = json["designedPeakInputDbfs"].get<double>();
        }

        if (json.contains("composite") && json["composite"].is_object())
        {
            preset.composite = DeserializeCompositeSpec(json["composite"]);
        }

        preset.global = GlobalSettings{};
        preset.globalSignalChain.reset();

        const std::optional<std::filesystem::path> baseDirectory = path.parent_path();

        if (json.contains("graph") && json["graph"].is_object())
        {
            const auto& graph = json["graph"];

            if (graph.contains("nodes") && graph["nodes"].is_array())
            {
                for (const auto& nodeJson : graph["nodes"])
                {
                    preset.graph.nodes.push_back(DeserializeGraphNode(nodeJson, baseDirectory));
                }
            }

            if (graph.contains("edges") && graph["edges"].is_array())
            {
                for (const auto& edgeJson : graph["edges"])
                {
                    preset.graph.edges.push_back(DeserializeGraphEdge(edgeJson));
                }
            }
        }

        if (json.contains("scenes") && json["scenes"].is_array())
        {
            for (const auto& sceneJson : json["scenes"])
            {
                if (sceneJson.is_object())
                {
                    preset.scenes.push_back(DeserializePresetScene(sceneJson, baseDirectory));
                }
            }
        }

        NormalizePresetScenes(preset);

        if (json.contains("embeddedResources") && json["embeddedResources"].is_array())
        {
            for (const auto& resJson : json["embeddedResources"])
            {
                preset.embeddedResources.push_back(DeserializeEmbeddedResource(resJson, baseDirectory));
            }
        }

        return preset;
    }
    catch (const std::exception&)
    {
        return std::nullopt;
    }
}

bool PresetStorage::SaveToStore(storage::JsonStore& store, const Preset& preset)
{
    if (preset.id.empty())
    {
        return false;
    }

    // Reuse the same serializer the file format uses, so a preset written to
    // the store and one exported to a file are byte-identical documents.
    return store.PutRaw(storage::ItemType::kPreset, preset.id, SerializeToJson(preset));
}

std::optional<Preset> PresetStorage::LoadFromStore(const storage::JsonStore& store, const std::string& id)
{
    const auto raw = store.GetRaw(storage::ItemType::kPreset, id);

    if (!raw)
    {
        return std::nullopt;
    }

    return DeserializeFromJson(*raw);
}

std::vector<Preset> PresetStorage::LoadAllFromStore(const storage::JsonStore& store)
{
    std::vector<Preset> presets;
    const auto items = store.List(storage::ItemType::kPreset);
    presets.reserve(items.size());

    for (const auto& item : items)
    {
        if (auto preset = DeserializeFromJson(item.json))
        {
            presets.push_back(std::move(*preset));
        }
    }

    return presets;
}

namespace
{
void AddOnce(std::vector<std::string>& list, const std::string& value)
{
    if (!value.empty() && std::find(list.begin(), list.end(), value) == list.end())
    {
        list.push_back(value);
    }
}

void AddEffect(PresetContents& contents, const std::string& type, const std::string& title, const std::string& blendId)
{
    if (type != kNodeTypeInput && type != kNodeTypeOutput)
    {
        AddOnce(contents.effectTypes, type);
    }

    AddOnce(contents.titles, title);

    if (type == EffectGuids::kAmpNamBlend)
    {
        AddOnce(contents.blendIds, blendId);
    }
}

void AddResource(PresetContents& contents, PresetContents::Resource resource)
{
    const auto same = [&](const PresetContents::Resource& known) {
        return known.type == resource.type && known.id == resource.id &&
               (!known.id.empty() || known.name == resource.name);
    };

    if ((!resource.id.empty() || !resource.name.empty()) &&
        std::none_of(contents.resources.begin(), contents.resources.end(), same))
    {
        contents.resources.push_back(std::move(resource));
    }
}

void AddGraph(PresetContents& contents, const SignalGraph& graph)
{
    for (const auto& node : graph.nodes)
    {
        const auto blend = node.config.find("blendId");
        AddEffect(contents, node.type, node.title, blend == node.config.end() ? std::string{} : blend->second);

        for (const auto& ref : node.resources)
        {
            const auto name = ref.source.find("name");
            AddResource(contents,
                        {ref.resourceType, ref.resourceId, name == ref.source.end() ? std::string{} : name->second});
        }
    }
}

/// The text at `key`, or empty: one odd value must not cost a preset its place in the list.
std::string TextAt(const nlohmann::json& object, const char* key)
{
    const auto it = object.is_object() ? object.find(key) : object.end();
    return it != object.end() && it->is_string() ? it->get<std::string>() : std::string{};
}

/// AddGraph from a stored graph, as DeserializeGraphNode would read it.
void AddStoredGraph(PresetContents& contents, const nlohmann::json& owner)
{
    static const nlohmann::json kNothing = nlohmann::json::object();
    const auto& graph = owner.is_object() && owner.contains("graph") ? owner["graph"] : kNothing;

    if (!graph.is_object() || !graph.contains("nodes") || !graph["nodes"].is_array())
    {
        return;
    }

    for (const auto& node : graph["nodes"])
    {
        if (!node.is_object())
        {
            continue;
        }

        AddEffect(contents, EffectRegistry::Instance().Resolve(TextAt(node, "type")), TextAt(node, "title"),
                  TextAt(node.contains("config") ? node["config"] : kNothing, "blendId"));

        if (!node.contains("resources") || !node["resources"].is_array())
        {
            continue;
        }

        for (const auto& ref : node["resources"])
        {
            if (ref.is_object())
            {
                AddResource(contents, {TextAt(ref, ref.contains("resourceType") ? "resourceType" : "type"),
                                       TextAt(ref, ref.contains("resourceId") ? "resourceId" : "id"),
                                       TextAt(ref.contains("source") ? ref["source"] : kNothing, "name")});
            }
        }
    }
}
} // namespace

PresetContents PresetStorage::ContentsOf(const Preset& preset)
{
    PresetContents contents;
    AddGraph(contents, preset.graph);

    for (const auto& scene : preset.scenes)
    {
        AddGraph(contents, scene.graph);
    }

    return contents;
}

std::optional<PresetListEntry> PresetStorage::SummarizeJson(const std::string& jsonStr)
{
    // Only these keys are kept while parsing. The effects' parameters and the connections, nearly
    // all of a preset's size, are skipped rather than built.
    static const std::unordered_set<std::string> kKeep = {"id",         "name",     "version",     "formatVersion",
                                                          "author",     "category", "description", "createdAt",
                                                          "modifiedAt", "tags",     "graph",       "scenes"};
    static const std::unordered_set<std::string> kKeepInside = {"graph",        "nodes",      "type",   "title",
                                                                "resources",    "resourceId", "source", "name",
                                                                "resourceType", "id",         "config", "blendId"};

    try
    {
        const auto json =
            nlohmann::json::parse(jsonStr, [](int depth, nlohmann::json::parse_event_t event, nlohmann::json& parsed) {
                return event != nlohmann::json::parse_event_t::key ||
                       (depth == 1 ? kKeep : kKeepInside).contains(parsed.get_ref<const std::string&>());
            });

        if (!json.is_object())
        {
            return std::nullopt;
        }

        // The same reads DeserializeFromJson makes of these, so a preset it would refuse over one
        // of them (a name that is not a string, say) is refused here too.
        PresetListEntry summary;
        summary.id = json.value("id", "");
        summary.name = json.value("name", "");

        if (json.contains("version") && json["version"].is_string())
        {
            (void)std::stoi(json["version"].get<std::string>());
        }

        (void)json.value("author", "");
        summary.category = json.value("category", "");
        summary.description = json.value("description", "");
        (void)json.value("createdAt", "");
        (void)json.value("modifiedAt", "");

        if (json.contains("tags") && json["tags"].is_array())
        {
            for (const auto& tag : json["tags"])
            {
                summary.tags.push_back(tag.get<std::string>());
            }
        }

        AddStoredGraph(summary.contents, json);

        if (json.contains("scenes") && json["scenes"].is_array())
        {
            for (const auto& scene : json["scenes"])
            {
                AddStoredGraph(summary.contents, scene);
            }
        }

        return summary;
    }
    catch (const std::exception&)
    {
        return std::nullopt;
    }
}

std::vector<PresetListEntry> PresetSummaryCache::Load(const storage::JsonStore& store)
{
    const std::lock_guard<std::mutex> lock(mMutex);
    std::unordered_map<std::string, Entry> next;
    std::vector<PresetListEntry> summaries;

    // A first look reads every row in one query; after that only the rows written since.
    if (mEntries.empty())
    {
        const auto items = store.List(storage::ItemType::kPreset);
        next.reserve(items.size());
        summaries.reserve(items.size());

        for (const auto& item : items)
        {
            Entry entry{item.updatedAt, PresetStorage::SummarizeJson(item.json)};

            if (entry.summary)
            {
                summaries.push_back(*entry.summary);
            }

            next.emplace(item.id, std::move(entry));
        }
    }
    else
    {
        const auto stamps = store.ListUpdatedAt(storage::ItemType::kPreset);
        next.reserve(stamps.size());
        summaries.reserve(stamps.size());

        for (const auto& [id, updatedAt] : stamps)
        {
            Entry entry;
            const auto known = mEntries.find(id);

            if (known != mEntries.end() && known->second.updatedAt == updatedAt)
            {
                entry = std::move(known->second);
            }
            else
            {
                // Written after the stamps were read, this keeps the older stamp, and is read
                // again next time: never the other way round.
                entry.updatedAt = updatedAt;

                if (const auto raw = store.GetRaw(storage::ItemType::kPreset, id))
                {
                    entry.summary = PresetStorage::SummarizeJson(*raw);
                }
            }

            if (entry.summary)
            {
                summaries.push_back(*entry.summary);
            }

            next.emplace(id, std::move(entry));
        }
    }

    mEntries = std::move(next);
    return summaries;
}

bool PresetStorage::RemoveFromStore(storage::JsonStore& store, const std::string& id)
{
    return store.Remove(storage::ItemType::kPreset, id);
}

bool PresetStorage::ExistsInStore(const storage::JsonStore& store, const std::string& id)
{
    return store.Has(storage::ItemType::kPreset, id);
}

std::vector<Preset> PresetStorage::LoadAllFromDirectory(const std::filesystem::path& directory)
{
    std::vector<Preset> presets;

    if (!std::filesystem::exists(directory))
    {
        return presets;
    }

    for (const auto& entry : std::filesystem::directory_iterator(directory))
    {
        if (entry.is_regular_file() && entry.path().extension() == ".json")
        {
            auto preset = LoadFromFile(entry.path());

            if (preset)
            {
                presets.push_back(*preset);
            }
        }
    }

    return presets;
}

void PresetStorage::SaveAllToDirectory(const std::vector<Preset>& presets, const std::filesystem::path& directory)
{
    std::filesystem::create_directories(directory);

    for (const auto& preset : presets)
    {
        auto filename = preset.id + ".json";
        (void)SaveToFile(preset, directory / filename);
    }
}
} // namespace guitarfx
