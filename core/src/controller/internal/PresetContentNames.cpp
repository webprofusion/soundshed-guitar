#include "controller/internal/PresetContentNames.h"

#include "controller/internal/BlendSupport.h"
#include "dsp/EffectRegistry.h"
#include "resources/ResourceLibrary.h"

#include <algorithm>

namespace guitarfx::controller_detail
{
PresetContentNames::PresetContentNames(const ResourceLibrary& library, const nlohmann::json& blends)
    : mLibrary(library), mBlends(blends)
{
}

const std::string& PresetContentNames::EffectName(const std::string& type)
{
    const auto known = mEffectNames.find(type);

    if (known != mEffectNames.end())
    {
        return known->second;
    }

    const auto info = EffectRegistry::Instance().GetTypeInfo(type);
    return mEffectNames.emplace(type, info ? info->displayName : std::string{}).first->second;
}

const std::string& PresetContentNames::ResourceName(const std::string& type, const std::string& id)
{
    const auto key = std::make_pair(type, id);
    const auto known = mResourceNames.find(key);

    if (known != mResourceNames.end())
    {
        return known->second;
    }

    const auto resource = id.empty() ? std::nullopt : mLibrary.LookupResource(type, id);
    return mResourceNames.emplace(key, resource ? resource->name : std::string{}).first->second;
}

std::vector<std::string> PresetContentNames::Of(const PresetContents& contents)
{
    std::vector<std::string> names;
    const auto add = [&names](const std::string& name) {
        if (!name.empty() && std::find(names.begin(), names.end(), name) == names.end())
        {
            names.push_back(name);
        }
    };

    for (const auto& type : contents.effectTypes)
    {
        add(EffectName(type));
    }

    for (const auto& title : contents.titles)
    {
        add(title);
    }

    for (const auto& resource : contents.resources)
    {
        const auto& name = ResourceName(resource.type, resource.id);
        add(name.empty() ? resource.name : name);
    }

    for (const auto& blendId : contents.blendIds)
    {
        if (const auto* blend = FindBlendDefinition(mBlends, blendId))
        {
            add(blend->value("name", ""));

            for (const auto& modelId : CollectBlendModelIds(*blend))
            {
                add(ResourceName("nam", modelId));
            }
        }
    }

    return names;
}
} // namespace guitarfx::controller_detail
