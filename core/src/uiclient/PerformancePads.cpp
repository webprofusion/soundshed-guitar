/**
 * PerformancePads.cpp - The performance pads' Effects mode: the assignments setting, the pads'
 * labels and states, and the assignment panel's choice (see PresetBrowse.h, performancePads.ts).
 */

#include "uiclient/PresetBrowse.h"

#include "uiclient/ChainLayout.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/UiShared.generated.h"

#include "dsp/EffectGuids.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <string_view>

namespace guitarfx::uiclient
{
namespace
{
std::string Trim(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

/// Whether a list of words, a space between them, has `word`.
bool ListsWord(std::string_view list, std::string_view word)
{
    for (std::size_t at = 0; at <= list.size();)
    {
        const auto end = std::min(list.find(' ', at), list.size());

        if (list.substr(at, end - at) == word)
        {
            return true;
        }

        at = end + 1;
    }

    return false;
}
} // namespace

std::vector<StompPad> StompPads(const std::vector<StompNode>& nodes)
{
    std::vector<StompPad> stomps;

    for (const auto& node : nodes)
    {
        auto category = Trim(node.category);
        std::transform(category.begin(), category.end(), category.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        const auto group = std::find_if(shared::kStompGroups.begin(), shared::kStompGroups.end(),
                                        [&category](const auto& g) { return ListsWord(g.categories, category); });

        if (group == shared::kStompGroups.end())
        {
            continue;
        }

        auto stomp =
            std::find_if(stomps.begin(), stomps.end(), [&group](const StompPad& pad) { return pad.id == group->id; });

        if (stomp == stomps.end())
        {
            stomp = stomps.insert(stomps.end(), StompPad{group->id, TrText(group->name)});
        }

        stomp->on = stomp->on || node.enabled;
        stomp->nodeIds.push_back(node.id);
    }

    return stomps;
}

std::vector<std::string> ChainOrder(const SignalGraph& graph)
{
    auto ids = BuildChainLayout(graph).DrawnNodeIds();

    for (const auto& node : graph.nodes)
    {
        if (std::find(ids.begin(), ids.end(), node.id) == ids.end())
        {
            ids.push_back(node.id);
        }
    }

    return ids;
}

std::vector<StompPad> ActiveStomps(const ClientState& state)
{
    if (!state.activePreset)
    {
        return {};
    }

    const auto assignable = PadAssignableNodes(state);
    std::vector<StompNode> nodes;

    for (const auto& id : ChainOrder(state.activePreset->graph))
    {
        const auto it =
            std::find_if(assignable.begin(), assignable.end(), [&id](const auto* n) { return n->id == id; });

        if (it == assignable.end())
        {
            continue;
        }

        const auto* node = *it;
        // A Neural FX effect holds a pedal's capture, though its type is filed with the amps.
        const bool pedal = node->type == EffectGuids::kFxNam;
        nodes.push_back({node->id, pedal ? "fx" : NodeCategory(state, *node), node->enabled});
    }

    return StompPads(nodes);
}

bool EffectsPadModeActive(const ClientState& state)
{
    const auto it = state.appSettings.find(kPerformancePadModeSetting);
    return it != state.appSettings.end() && it->is_string() && it->get<std::string>() == "effects" &&
           IsFeatureEnabled(state, Feature::EffectsPerformancePads);
}

const PresetSummary* PresetForEmptyPad(const ClientState& state)
{
    return state.activePresetId.empty() ? nullptr : state.FindPresetSummary(state.activePresetId);
}

PerformancePadAssignments NormalisePadAssignments(const nlohmann::json& value)
{
    PerformancePadAssignments result;

    if (!value.is_object())
    {
        return result;
    }

    const auto text = [](const nlohmann::json& entry, const char* key) {
        const auto it = entry.find(key);
        return it != entry.end() && it->is_string() ? Trim(it->get<std::string>()) : std::string();
    };

    for (const auto& [presetId, entries] : value.items())
    {
        if (!entries.is_array())
        {
            continue;
        }

        std::vector<PerformancePadAssignment> pads;

        for (const auto& entry : entries)
        {
            if (!entry.is_object())
            {
                continue;
            }

            // A whole number, as Number.isInteger takes one: 2.0 is pad 2, 2.5 is nothing.
            const auto index = entry.find("padIndex");

            if (index == entry.end() || !index->is_number())
            {
                continue;
            }

            const double raw = index->get<double>();

            if (raw < 0.0 || raw != std::floor(raw) || raw > 1.0e6)
            {
                continue;
            }

            PerformancePadAssignment pad;
            pad.padIndex = static_cast<int>(raw);
            pad.nodeId = text(entry, "nodeId");
            pad.effectType = text(entry, "effectType");
            pad.label = text(entry, "label");

            if (!pad.nodeId.empty())
            {
                pads.push_back(std::move(pad));
            }
        }

        if (!pads.empty())
        {
            result[presetId] = std::move(pads);
        }
    }

    return result;
}

PerformancePadAssignments PadAssignments(const ClientState& state)
{
    const auto it = state.appSettings.find(kPerformancePadAssignmentsSetting);
    return it != state.appSettings.end() ? NormalisePadAssignments(*it) : PerformancePadAssignments{};
}

nlohmann::json PadAssignmentsJson(const PerformancePadAssignments& assignments)
{
    auto result = nlohmann::json::object();

    for (const auto& [presetId, pads] : assignments)
    {
        auto list = nlohmann::json::array();

        for (const auto& pad : pads)
        {
            list.push_back({{"padIndex", pad.padIndex},
                            {"nodeId", pad.nodeId},
                            {"effectType", pad.effectType},
                            {"label", pad.label}});
        }

        result[presetId] = std::move(list);
    }

    return result;
}

const PerformancePadAssignment* FindPadAssignment(const PerformancePadAssignments& assignments,
                                                  const std::string& presetId, int padIndex)
{
    const auto it = assignments.find(presetId);

    if (it == assignments.end())
    {
        return nullptr;
    }

    for (const auto& pad : it->second)
    {
        if (pad.padIndex == padIndex)
        {
            return &pad;
        }
    }

    return nullptr;
}

PerformancePadAssignments WithPadAssignment(PerformancePadAssignments assignments, const std::string& presetId,
                                            int padIndex, const std::optional<PerformancePadAssignment>& assignment)
{
    auto& pads = assignments[presetId];
    std::erase_if(pads, [padIndex](const PerformancePadAssignment& pad) { return pad.padIndex == padIndex; });

    if (assignment)
    {
        auto added = *assignment;
        added.padIndex = padIndex;
        pads.push_back(std::move(added));
    }

    std::stable_sort(pads.begin(), pads.end(),
                     [](const auto& left, const auto& right) { return left.padIndex < right.padIndex; });
    return assignments;
}

std::string PadEffectType(const std::string& type)
{
    // effectGuids.ts RETIRED_EFFECT_TYPES: stored in presets still, run as another effect.
    if (type == EffectGuids::kAmpNam)
    {
        return EffectGuids::kAmpNamOptimized;
    }

    if (type == EffectGuids::kAutoWah)
    {
        return EffectGuids::kWah;
    }

    return type;
}

std::string PadNodeTypeLabel(const ClientState& state, const GraphNode& node)
{
    if (const auto* info = state.FindEffectType(PadEffectType(node.type)); info != nullptr && !info->name.empty())
    {
        return info->name;
    }

    return !node.label.empty() ? node.label : node.type;
}

std::string PadNodeLabel(const ClientState& state, const GraphNode& node)
{
    const std::string typeLabel = PadNodeTypeLabel(state, node);
    const std::string title = Trim(node.title);
    const std::string name = !title.empty() ? title : node.label;
    return !name.empty() && name != typeLabel ? name + " \xC2\xB7 " + typeLabel : typeLabel;
}

std::vector<const GraphNode*> PadAssignableNodes(const ClientState& state)
{
    std::vector<const GraphNode*> nodes;

    if (!state.activePreset)
    {
        return nodes;
    }

    for (const auto& node : state.activePreset->graph.nodes)
    {
        if (!IsSplitterType(node.type) && !IsMixerType(node.type) && !IsBoundaryNode(node))
        {
            nodes.push_back(&node);
        }
    }

    return nodes;
}

std::vector<std::pair<std::string, std::string>> PadEffectTypeOptions(const ClientState& state)
{
    // As new Map(entries): each type where it first comes, named by the last of its nodes.
    std::vector<std::pair<std::string, std::string>> options;

    for (const auto* node : PadAssignableNodes(state))
    {
        const auto type = PadEffectType(node->type);
        const auto label = PadNodeTypeLabel(state, *node);
        const auto it =
            std::find_if(options.begin(), options.end(), [&type](const auto& o) { return o.first == type; });

        if (it == options.end())
        {
            options.emplace_back(type, label);
        }
        else
        {
            it->second = label;
        }
    }

    return options;
}

void SettleEffectPadDraft(const ClientState& state, EffectPadDraft& draft)
{
    const auto nodes = PadAssignableNodes(state);

    if (nodes.empty())
    {
        draft.effectType.clear();
        draft.nodeId.clear();
        return;
    }

    const auto ofType = [&draft](const GraphNode* node) { return PadEffectType(node->type) == draft.effectType; };

    if (std::none_of(nodes.begin(), nodes.end(), ofType))
    {
        draft.effectType = PadEffectType(nodes.front()->type);
    }

    const GraphNode* firstOfType = nullptr;
    bool nodeOfType = false;

    for (const auto* node : nodes)
    {
        if (ofType(node))
        {
            firstOfType = firstOfType != nullptr ? firstOfType : node;
            nodeOfType = nodeOfType || node->id == draft.nodeId;
        }
    }

    if (!nodeOfType)
    {
        draft.nodeId = firstOfType != nullptr ? firstOfType->id : nodes.front()->id;
    }
}

std::optional<PerformancePadAssignment> DraftPadAssignment(const ClientState& state, const EffectPadDraft& draft)
{
    const auto nodes = PadAssignableNodes(state);
    const GraphNode* chosen = nullptr;

    for (const auto* node : nodes)
    {
        if (node->id == draft.nodeId)
        {
            chosen = node;
            break;
        }
    }

    for (const auto* node : nodes)
    {
        if (chosen == nullptr && PadEffectType(node->type) == draft.effectType)
        {
            chosen = node;
        }
    }

    if (chosen == nullptr && !nodes.empty())
    {
        chosen = nodes.front();
    }

    if (chosen == nullptr)
    {
        return std::nullopt;
    }

    return PerformancePadAssignment{draft.padIndex, chosen->id, PadEffectType(chosen->type),
                                    PadNodeLabel(state, *chosen)};
}

EffectPadLook DescribeEffectPad(const ClientState& state, const PerformancePadAssignments& assignments, int padIndex)
{
    EffectPadLook look;
    const std::string presetId = state.activePreset ? state.activePreset->id : std::string();
    const auto* pad = presetId.empty() ? nullptr : FindPadAssignment(assignments, presetId, padIndex);
    const auto* node = pad != nullptr ? state.activePreset->graph.FindNode(pad->nodeId) : nullptr;
    look.assigned = pad != nullptr;
    look.missing = pad != nullptr && node == nullptr;
    look.on = node != nullptr && node->enabled;
    look.label = node != nullptr                         ? PadNodeLabel(state, *node)
                 : pad != nullptr && !pad->label.empty() ? pad->label
                                                         : std::string(Tr("common.unassigned"));
    look.sub = look.missing     ? Tr("common.missing")
               : pad != nullptr ? (look.on ? Tr("common.on2") : Tr("common.off"))
                                : Tr("setlist.tapToAssign");
    return look;
}

EffectPadTap TapEffectPad(const ClientState& state, const PerformancePadAssignments& assignments, int padIndex,
                          const GraphNode** node)
{
    if (!state.activePreset || state.activePreset->id.empty())
    {
        return EffectPadTap::NoPreset;
    }

    const auto* pad = FindPadAssignment(assignments, state.activePreset->id, padIndex);

    if (pad == nullptr)
    {
        return EffectPadTap::Unassigned;
    }

    const auto* found = state.activePreset->graph.FindNode(pad->nodeId);

    if (found == nullptr)
    {
        return EffectPadTap::Missing;
    }

    if (node != nullptr)
    {
        *node = found;
    }

    return EffectPadTap::Toggle;
}
} // namespace guitarfx::uiclient
