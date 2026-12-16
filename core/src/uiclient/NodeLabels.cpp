/**
 * NodeLabels.cpp - Node display names (see NodeLabels.h).
 */

#include "uiclient/NodeLabels.h"

#include "dsp/EffectGuids.h"
#include "dsp/FiniteCheck.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/Strings.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdlib>
#include <filesystem>

namespace guitarfx::uiclient
{
namespace
{
std::string Trim(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string{}
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

std::string MetadataString(const nlohmann::json& metadata, const char* key)
{
    if (!metadata.is_object() || !metadata.contains(key))
    {
        return {};
    }

    const auto& value = metadata[key];

    if (value.is_string())
    {
        return value.get<std::string>();
    }

    if (value.is_number_integer())
    {
        return std::to_string(value.get<long long>());
    }

    return {};
}
} // namespace

std::string NodeResourceName(const ClientState& state, const GraphNode& node, std::size_t index)
{
    if (index >= node.resources.size())
    {
        return {};
    }

    const auto& ref = node.resources[index];

    if (ref.IsLibraryRef())
    {
        if (const auto* resource = state.FindLibraryResource(ref.resourceType, ref.resourceId))
        {
            return resource->name;
        }
    }

    if (ref.IsFilePath())
    {
        return util::PathToUtf8(ref.filePath.stem());
    }

    if (!ref.IsLibraryRef())
    {
        return {};
    }

    // A model the library no longer has is named as it was when the preset was saved
    // (ResourceRef.source), as the web UI's getNodeResourceDisplayName.
    if (const auto saved = ref.source.find("name"); saved != ref.source.end())
    {
        if (auto name = Trim(saved->second); !name.empty())
        {
            return name;
        }
    }

    return ref.resourceId;
}

std::string NodeDisplayName(const ClientState& state, const GraphNode& node)
{
    if (node.id == kInputNodeId || node.type == kNodeTypeInput)
    {
        return Tr("common.input");
    }

    if (node.id == kOutputNodeId || node.type == kNodeTypeOutput)
    {
        return Tr("common.output");
    }

    // A name the user gave the node comes first, as the web UI's getNodeUserTitle.
    if (const auto title = Trim(node.title); !title.empty())
    {
        return title;
    }

    const auto* typeInfo = state.FindEffectType(node.type);

    if (typeInfo != nullptr && typeInfo->requiresResource)
    {
        std::string names;

        for (std::size_t i = 0; i < node.resources.size(); ++i)
        {
            const auto name = NodeResourceName(state, node, i);

            if (!name.empty())
            {
                names += names.empty() ? name : " + " + name;
            }
        }

        if (!names.empty())
        {
            return names;
        }
    }

    if (const auto label = Trim(node.label); !label.empty())
    {
        return label;
    }

    if (IsSplitterType(node.type))
    {
        return Tr("common.split");
    }

    if (IsMixerType(node.type))
    {
        return Tr("common.mix");
    }

    if (typeInfo != nullptr && !typeInfo->name.empty())
    {
        return typeInfo->name;
    }

    return node.type.empty() ? std::string("(Unknown)") : node.type;
}

std::string NodeArchitectureBadge(const ClientState& state, const GraphNode& node)
{
    for (const auto& ref : node.resources)
    {
        if (!ref.IsLibraryRef() || ref.resourceType != "nam")
        {
            continue;
        }

        const auto* resource = state.FindLibraryResource(ref.resourceType, ref.resourceId);

        if (resource == nullptr)
        {
            continue;
        }

        // architectureVersion is the A1/A2 the engine reads from the file itself (or the
        // Tone3000 API's "1"/"2"); "architecture" is the file's own name for it, such as
        // "WaveNet", which says nothing about A1 or A2. The same order as the web UI.
        for (const char* key : {"architectureVersion", "architecture_version", "architecture"})
        {
            auto raw = MetadataString(resource->metadata, key);
            std::transform(raw.begin(), raw.end(), raw.begin(),
                           [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
            raw = Trim(raw);

            if (raw == "2" || raw == "a2")
            {
                return "A2";
            }

            if (raw == "1" || raw == "a1")
            {
                return "A1";
            }

            if (raw == "custom")
            {
                return Tr("common.custom");
            }
        }
    }

    return {};
}

std::string NodeCategory(const ClientState& state, const GraphNode& node)
{
    if (!node.category.empty())
    {
        return node.category;
    }

    if (const auto* typeInfo = state.FindEffectType(node.type); typeInfo != nullptr && !typeInfo->category.empty())
    {
        return typeInfo->category;
    }

    return "utility";
}

bool NodeNamFullyCalibrated(const ClientState& state, const GraphNode& node)
{
    if (node.type != EffectGuids::kAmpNamOptimized && node.type != EffectGuids::kFxNam)
    {
        return false;
    }

    // A number the metadata holds, as text or as a number.
    const auto hasLevel = [](const nlohmann::json& metadata, const char* key) {
        const auto text = Trim(MetadataString(metadata, key));

        if (text.empty())
        {
            return false;
        }

        char* end = nullptr;
        const double value = std::strtod(text.c_str(), &end);
        return end != nullptr && *end == '\0' && guitarfx::IsFinite(value);
    };

    int considered = 0;
    int calibrated = 0;

    for (const auto& ref : node.resources)
    {
        if (ref.resourceId.empty())
        {
            continue;
        }

        ++considered;
        const auto* resource = state.FindLibraryResource("nam", ref.resourceId);

        if (resource != nullptr && hasLevel(resource->metadata, "inputLevelDbu") &&
            hasLevel(resource->metadata, "outputLevelDbu"))
        {
            ++calibrated;
        }
    }

    return considered > 0 && calibrated == considered;
}
} // namespace guitarfx::uiclient
