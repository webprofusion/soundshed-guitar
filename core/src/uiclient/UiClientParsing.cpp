/**
 * UiClientParsing.cpp - Engine payloads into ClientState values.
 */

#include "uiclient/UiClientParsing.h"

#include "presets/PresetStorage.h"

#include <cmath>

namespace guitarfx::uiclient::parse
{
std::vector<std::string> StringArray(const nlohmann::json& object, const char* key)
{
    std::vector<std::string> result;

    if (!object.is_object() || !object.contains(key) || !object[key].is_array())
    {
        return result;
    }

    for (const auto& value : object[key])
    {
        if (value.is_string())
        {
            result.push_back(value.get<std::string>());
        }
    }

    return result;
}

std::optional<Preset> ParsePreset(const nlohmann::json& preset)
{
    if (!preset.is_object())
    {
        return std::nullopt;
    }

    return PresetStorage::DeserializeFromJson(preset.dump());
}

LibraryResource Resource(const nlohmann::json& entry, const std::string& type)
{
    LibraryResource resource;
    resource.type = type;
    resource.id = entry.value("id", "");
    resource.name = entry.value("name", resource.id);
    resource.category = entry.value("category", "");
    resource.description = entry.value("description", "");
    resource.filePath = entry.value("filePath", "");
    resource.hash = entry.value("hash", "");
    resource.fileMissing = entry.value("fileMissing", false);
    resource.fileSizeBytes = entry.value("fileSizeBytes", std::uint64_t{0});

    if (const auto it = entry.find("inAppData"); it != entry.end() && it->is_boolean())
    {
        resource.inAppData = it->get<bool>();
        resource.inAppDataKnown = true;
    }

    resource.inUse = entry.value("inUse", false);
    resource.usedBy = StringArray(entry, "usedBy");

    if (const auto it = entry.find("usedByItems"); it != entry.end() && it->is_array())
    {
        for (const auto& item : *it)
        {
            if (item.is_object())
            {
                resource.usedByItems.push_back({item.value("kind", "preset"), item.value("id", ""),
                                                item.value("name", ""), item.value("effectType", "")});
            }
        }
    }
    else if (!resource.usedBy.empty())
    {
        for (const auto& label : resource.usedBy)
        {
            const bool isBlend = label.rfind("Blend: ", 0) == 0;
            resource.usedByItems.push_back({isBlend ? "blend" : "preset", "", isBlend ? label.substr(7) : label, ""});
        }
    }

    resource.usedByCount =
        entry.value("usedByCount", static_cast<int>(std::max(resource.usedBy.size(), resource.usedByItems.size())));
    resource.tags = StringArray(entry, "tags");

    if (entry.contains("metadata") && entry["metadata"].is_object())
    {
        resource.metadata = entry["metadata"];
    }

    return resource;
}

std::map<std::string, std::vector<LibraryResource>> ResourceLibrary(const nlohmann::json& library)
{
    std::map<std::string, std::vector<LibraryResource>> result;

    for (const auto& [type, entries] : library.items())
    {
        if (!entries.is_array())
        {
            continue; // "totalCount"
        }

        auto& list = result[type];

        for (const auto& entry : entries)
        {
            if (entry.is_object())
            {
                list.push_back(Resource(entry, type));
            }
        }
    }

    return result;
}

EffectParamInfo EffectParam(const nlohmann::json& param)
{
    EffectParamInfo info;
    info.key = param.value("key", "");
    info.name = param.value("name", info.key);
    info.unit = param.value("unit", "");
    info.group = param.value("group", "");
    info.minValue = param.value("min", 0.0);
    info.maxValue = param.value("max", 1.0);
    info.defaultValue = param.value("default", info.minValue);
    info.step = param.value("step", 0.0);
    info.advanced = param.value("advanced", false);
    info.logTaper = param.value("taper", std::string{}) == "log";
    info.labels = StringArray(param, "labels");

    if (const auto found = param.find("labelInfo");
        found != param.end() && found->is_array() && found->size() == info.labels.size())
    {
        for (const auto& entry : *found)
        {
            const bool isObject = entry.is_object();
            info.labelGroups.push_back(isObject ? entry.value("group", std::string{}) : std::string{});
            info.labelSubgroups.push_back(isObject ? entry.value("subgroup", std::string{}) : std::string{});
            info.labelIcons.push_back(isObject ? entry.value("icon", std::string{}) : std::string{});
            info.labelDetails.push_back(isObject ? entry.value("detail", std::string{}) : std::string{});
        }
    }

    info.control = param.value("control", std::string{});

    if (const auto found = param.find("visibleWhen"); found != param.end() && found->is_object())
    {
        info.visibleWhenKey = found->value("key", std::string{});

        if (const auto values = found->find("values"); values != found->end() && values->is_array())
        {
            for (const auto& value : *values)
            {
                if (value.is_number())
                {
                    info.visibleWhenValues.push_back(static_cast<int>(std::llround(value.get<double>())));
                }
            }
        }

        if (info.visibleWhenValues.empty())
        {
            info.visibleWhenKey.clear();
        }
    }

    return info;
}

EffectPresetInfo EffectPreset(const nlohmann::json& preset, const std::string& defaultSource)
{
    EffectPresetInfo info;
    info.id = preset.value("id", "");
    info.name = preset.value("name", info.id);
    info.source = preset.value("source", defaultSource);

    if (preset.contains("parameters") && preset["parameters"].is_object())
    {
        for (const auto& [key, value] : preset["parameters"].items())
        {
            if (value.is_number())
            {
                info.parameters[key] = value.get<double>();
            }
        }
    }

    info.parameterOrder = StringArray(preset, "parameterOrder");
    return info;
}

std::vector<CustomEffectEntry> CustomEffectLibrary(const nlohmann::json& entries)
{
    std::vector<CustomEffectEntry> result;

    if (!entries.is_array())
    {
        return result;
    }

    const auto text = [](const nlohmann::json& e, const char* key) {
        const auto it = e.find(key);
        return it != e.end() && it->is_string() ? it->get<std::string>() : std::string();
    };

    for (const auto& e : entries)
    {
        if (!e.is_object())
        {
            continue;
        }

        CustomEffectEntry entry;
        entry.id = text(e, "id");
        entry.name = text(e, "name");
        entry.category = text(e, "category");
        entry.description = text(e, "description");
        entry.moduleResourceType = text(e, "moduleResourceType");
        entry.moduleResourceId = text(e, "moduleResourceId");
        entry.thumbnailDataUrl = text(e, "thumbnailDataUrl");

        if (const auto params = e.find("defaultParams"); params != e.end() && params->is_object())
        {
            for (const auto& [key, value] : params->items())
            {
                if (value.is_number())
                {
                    entry.defaultParams[key] = value.get<double>();
                }
            }
        }

        if (entry.id.empty() || entry.moduleResourceId.empty())
        {
            continue;
        }

        result.push_back(std::move(entry));
    }

    return result;
}

std::vector<EffectTypeInfo> EffectCatalog(const nlohmann::json& catalog)
{
    std::vector<EffectTypeInfo> result;

    if (!catalog.is_array())
    {
        return result;
    }

    for (const auto& entry : catalog)
    {
        if (!entry.is_object())
        {
            continue;
        }

        EffectTypeInfo info;
        info.type = entry.value("type", "");
        info.name = entry.value("name", info.type);
        info.category = entry.value("category", "");
        info.requiresResource = entry.value("requiresResource", false);
        info.resourceType = entry.value("resourceType", "");

        if (entry.contains("parameters") && entry["parameters"].is_array())
        {
            for (const auto& param : entry["parameters"])
            {
                if (param.is_object())
                {
                    info.parameters.push_back(EffectParam(param));
                }
            }
        }

        if (entry.contains("presets") && entry["presets"].is_array())
        {
            for (const auto& preset : entry["presets"])
            {
                if (preset.is_object())
                {
                    info.presets.push_back(EffectPreset(preset, "factory"));
                }
            }
        }

        if (const auto found = entry.find("exposedResources"); found != entry.end() && found->is_array())
        {
            for (const auto& raw : *found)
            {
                if (!raw.is_object())
                {
                    continue;
                }

                ExposedResourceInfo slot;
                slot.resourceId = raw.value("resourceId", std::string{});
                slot.displayName = raw.value("displayName", std::string{});
                slot.resourceType = raw.value("resourceType", std::string{});
                // A composite's node has one slot per exposed resource, in declaration order; the
                // index its definition gives is the inner node's slot (exposedResourceSlots.ts).
                const int declaration = static_cast<int>(info.exposedResources.size());
                slot.resourceIndex =
                    info.type.rfind("composite:", 0) == 0 ? declaration : raw.value("resourceIndex", declaration);
                slot.allowBrowseFile = raw.value("allowBrowseFile", true);
                slot.parameterId = raw.value("parameterId", std::string{});

                if (const auto value = raw.find("parameterValue"); value != raw.end() && value->is_number())
                {
                    slot.parameterValue = value->get<double>();
                }

                info.exposedResources.push_back(std::move(slot));
            }
        }

        if (!info.type.empty())
        {
            result.push_back(std::move(info));
        }
    }

    return result;
}
} // namespace guitarfx::uiclient::parse
