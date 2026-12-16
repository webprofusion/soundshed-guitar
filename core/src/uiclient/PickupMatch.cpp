/**
 * PickupMatch.cpp - the global Pickup Match's state as the tab and the indicator read it (see
 * PickupMatch.h), after the web UI's pickupMatchGlobal.ts.
 */

#include "uiclient/PickupMatch.h"

#include "dsp/EffectGuids.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/ParamFormat.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/Strings.h"

#include <algorithm>
#include <cmath>
#include <cstdio>

namespace guitarfx::uiclient::pickup_match
{
namespace
{
/// The saved value for `info`, where the entry holds a usable one.
const double* SavedValue(const EffectPresetInfo& entry, const EffectParamInfo& info)
{
    const auto it = entry.parameters.find(info.key);
    return it != entry.parameters.end() && std::isfinite(it->second) ? &it->second : nullptr;
}

template <class Value> Conversion ConversionOf(const std::vector<EffectParamInfo>& params, Value value)
{
    struct Choice
    {
        std::string label, icon;
        bool known = false;
    };

    const auto choice = [&params, &value](const char* key) {
        Choice c;

        for (const auto& info : params)
        {
            if (info.key != key || info.labels.empty())
            {
                continue;
            }

            const int index = EnumLabelIndex(info, value(info));

            if (index >= 0 && static_cast<std::size_t>(index) < info.labels.size())
            {
                const auto i = static_cast<std::size_t>(index);
                c.label = info.labels[i];
                c.icon = i < info.labelIcons.size() ? info.labelIcons[i] : std::string();
                c.known = true;
            }
        }

        return c;
    };

    const auto source = choice("source");
    const auto target = choice("target");
    Conversion conversion;
    conversion.text = source.known && target.known ? source.label + " \xE2\x86\x92 " + target.label : std::string();
    conversion.icon = target.icon;
    return conversion;
}

std::string Number(const GraphNode* node, const char* key)
{
    if (node == nullptr)
    {
        return {};
    }

    const auto it = node->params.find(key);

    if (it == node->params.end())
    {
        return {};
    }

    char text[32];
    std::snprintf(text, sizeof(text), "%.9g", it->second);
    return text;
}

std::string Trimmed(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}
} // namespace

const GraphNode* GlobalNode(const ClientState& state)
{
    const auto& graph = state.globalChain.preChainGraph;

    if (const auto* node = graph.FindNode(kGlobalNodeId))
    {
        return node;
    }

    const auto found = std::find_if(graph.nodes.begin(), graph.nodes.end(),
                                    [](const GraphNode& n) { return n.type == EffectGuids::kPickupMatch; });
    return found != graph.nodes.end() ? &*found : nullptr;
}

const std::vector<EffectParamInfo>& Params(const ClientState& state)
{
    static const std::vector<EffectParamInfo> kNone;
    const auto* type = state.FindEffectType(EffectGuids::kPickupMatch);
    return type != nullptr ? type->parameters : kNone;
}

double ParamValue(const GraphNode* node, const EffectParamInfo& info)
{
    if (node != nullptr)
    {
        if (const auto it = node->params.find(info.key); it != node->params.end() && std::isfinite(it->second))
        {
            return it->second;
        }
    }

    return info.defaultValue;
}

bool IsOn(const ClientState& state)
{
    const auto* node = GlobalNode(state);
    return node != nullptr && node->enabled;
}

bool TabShown(const ClientState& state)
{
    return IsFeatureEnabled(state, Feature::PickupMatch);
}

bool IndicatorShown(const ClientState& state)
{
    return TabShown(state) && IsOn(state);
}

bool ShouldSwitchOff(const ClientState& state)
{
    return state.haveState && !TabShown(state) && IsOn(state);
}

std::vector<const EffectPresetInfo*> SavedGuitars(const ClientState& state)
{
    std::vector<const EffectPresetInfo*> guitars;
    const auto* node = GlobalNode(state);
    // Stored under the node's effect type, as the effect presets flyout stores them.
    const auto found = state.customEffectPresets.find(node != nullptr ? node->type : EffectGuids::kPickupMatch);

    if (found != state.customEffectPresets.end())
    {
        for (const auto& entry : found->second)
        {
            guitars.push_back(&entry);
        }
    }

    std::stable_sort(guitars.begin(), guitars.end(), [](const EffectPresetInfo* a, const EffectPresetInfo* b) {
        return CompareNamesNaturally(a->name, b->name) < 0;
    });
    return guitars;
}

bool GuitarMatches(const ClientState& state, const EffectPresetInfo& entry)
{
    const auto* node = GlobalNode(state);
    int compared = 0;

    for (const auto& info : Params(state))
    {
        const auto* saved = SavedValue(entry, info);

        if (saved == nullptr)
        {
            continue;
        }

        if (std::abs(*saved - ParamValue(node, info)) > 1e-6)
        {
            return false;
        }

        ++compared;
    }

    return compared > 0;
}

const EffectPresetInfo* CurrentGuitar(const ClientState& state)
{
    // In the stored order, as the web UI's find over the stored list.
    const auto* node = GlobalNode(state);
    const auto found = state.customEffectPresets.find(node != nullptr ? node->type : EffectGuids::kPickupMatch);

    if (found == state.customEffectPresets.end())
    {
        return nullptr;
    }

    for (const auto& entry : found->second)
    {
        if (GuitarMatches(state, entry))
        {
            return &entry;
        }
    }

    return nullptr;
}

std::vector<std::pair<std::string, double>> GuitarChanges(const ClientState& state, const EffectPresetInfo& entry)
{
    std::vector<std::pair<std::string, double>> changes;
    const auto* node = GlobalNode(state);

    for (const auto& info : Params(state))
    {
        const auto* saved = SavedValue(entry, info);

        if (saved != nullptr && *saved != ParamValue(node, info))
        {
            changes.emplace_back(info.key, *saved);
        }
    }

    return changes;
}

std::map<std::string, double> SaveParameters(const ClientState& state)
{
    std::map<std::string, double> parameters;
    const auto* node = GlobalNode(state);

    for (const auto& info : Params(state))
    {
        parameters[info.key] = ParamValue(node, info);
    }

    return parameters;
}

bool GuitarNameTaken(const ClientState& state, const std::string& name)
{
    const auto wanted = Trimmed(name);
    const auto guitars = SavedGuitars(state);
    return std::any_of(guitars.begin(), guitars.end(), [&wanted](const auto* g) { return g->name == wanted; });
}

Conversion CurrentConversion(const ClientState& state)
{
    const auto* node = GlobalNode(state);
    return ConversionOf(Params(state), [node](const EffectParamInfo& info) { return ParamValue(node, info); });
}

Conversion SavedConversion(const ClientState& state, const EffectPresetInfo& entry)
{
    return ConversionOf(Params(state), [&entry](const EffectParamInfo& info) {
        const auto* saved = SavedValue(entry, info);
        return saved != nullptr ? *saved : info.defaultValue;
    });
}

std::string IndicatorTitle(const std::string& guitar, const std::string& conversion)
{
    const auto detail = !guitar.empty() && !conversion.empty() ? guitar + " (" + conversion + ")"
                        : !guitar.empty()                      ? guitar
                                                               : conversion;
    return detail.empty() ? Tr("pickup.pickupMatchOn") : Tr("pickup.pickupMatchOn2", {{"value", detail}});
}

std::string IndicatorTitle(const ClientState& state)
{
    const auto* guitar = CurrentGuitar(state);
    return IndicatorTitle(guitar != nullptr ? guitar->name : std::string(), CurrentConversion(state).text);
}

std::string IndicatorAccessName(const ClientState& state)
{
    return Tr("pickup.openItsSettings", {{"title", IndicatorTitle(state)}});
}

std::string DeleteGuitarLabel(const EffectPresetInfo* current)
{
    return current != nullptr ? Tr("common.delete2", {{"name", current->name}}) : Tr("pickup.loadASavedGuitarTo");
}

std::string LayoutKey(const ClientState& state)
{
    const auto* node = GlobalNode(state);
    return std::string(IsOn(state) ? "true" : "false") + "|" + Number(node, "source") + "|" + Number(node, "target") +
           "|" + Number(node, "sourceDesignType") + "|" + Number(node, "targetDesignType") + "|" +
           std::to_string(Params(state).size());
}
} // namespace guitarfx::uiclient::pickup_match
