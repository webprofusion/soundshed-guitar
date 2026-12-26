/**
 * Automation.cpp - MIDI mapping for the native UIs (see Automation.h).
 */

#include "uiclient/Automation.h"

#include "automation/AutomationSlotTable.h"
#include "dsp/EffectGuids.h"
#include "i18n/Strings.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/LibraryManagerDetail.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/UiCommands.h"

#include <algorithm>
#include <cctype>
#include <cstdio>

namespace guitarfx::uiclient
{
namespace
{
/// The control-bar knobs and the global addresses they set.
const std::pair<const char*, const char*> kGlobalKnobAddresses[] = {{"input", "global.inputTrim"},
                                                                    {"output", "global.outputTrim"}};

/// The chain's Input and Output nodes: hidden from the catalog, but their gain is a node
/// address like any other (presetV2.ts ROUTING_NODE_EFFECTS).
const auto& RoutingNodes()
{
    static const std::pair<const char*, const char*> kNodes[] = {{"input", Tr("common.input")},
                                                                 {"output", Tr("common.output")}};
    return kNodes;
}

/// Effect types whose parameters belong to what a node has loaded, not to its type.
bool HasPerNodeParameters(const std::string& type)
{
    return type == EffectGuids::kPluginHost || type == EffectGuids::kWasmHost;
}

std::string NextNumberedSlotId(const std::vector<AutomationSlotInfo>& slots, const std::string& prefix)
{
    int highest = 0;

    for (const auto& slot : slots)
    {
        if (slot.slotId.size() <= prefix.size() + 1 || slot.slotId.compare(0, prefix.size() + 1, prefix + ".") != 0)
        {
            continue;
        }

        const std::string digits = slot.slotId.substr(prefix.size() + 1);

        if (!digits.empty() &&
            std::all_of(digits.begin(), digits.end(), [](unsigned char c) { return std::isdigit(c) != 0; }))
        {
            highest = std::max(highest, std::stoi(digits));
        }
    }

    return prefix + "." + std::to_string(highest + 1);
}

/// "node.<type>.<param>" split, or false.
bool SplitNodeAddress(const std::string& address, std::string& type, std::string& param)
{
    if (address.rfind("node.", 0) != 0)
    {
        return false;
    }

    const auto dot = address.find('.', 5);

    if (dot == std::string::npos || dot == 5 || dot + 1 >= address.size())
    {
        return false;
    }

    type = address.substr(5, dot - 5);
    param = address.substr(dot + 1);
    return true;
}

std::string EffectName(const ClientState& state, const std::string& type)
{
    for (const auto& routing : RoutingNodes())
    {
        if (type == routing.first)
        {
            return routing.second;
        }
    }

    const auto* info = state.FindEffectType(type);
    return info != nullptr && !info->name.empty() ? info->name : type;
}
} // namespace

const AutomationSlotInfo* AutomationState::FindSlot(const std::string& slotId) const
{
    const auto it =
        std::find_if(slots.begin(), slots.end(), [&](const AutomationSlotInfo& s) { return s.slotId == slotId; });
    return it != slots.end() ? &*it : nullptr;
}

const AutomationRegistryEntry* AutomationState::FindRegistryEntry(const std::string& address) const
{
    const auto it = std::find_if(registry.begin(), registry.end(),
                                 [&](const AutomationRegistryEntry& e) { return e.address == address; });
    return it != registry.end() ? &*it : nullptr;
}

std::vector<AutomationSlotInfo> ParseAutomationSlots(const nlohmann::json& slots)
{
    std::vector<AutomationSlotInfo> parsed;

    if (!slots.is_array())
    {
        return parsed;
    }

    for (const auto& s : slots)
    {
        if (!s.is_object() || !s.contains("slotId") || !s["slotId"].is_string())
        {
            continue;
        }

        AutomationSlotInfo slot;
        slot.slotId = s["slotId"].get<std::string>();
        slot.label = s.value("label", std::string());
        slot.address = s.value("address", std::string());
        slot.nodeSelector = s.value("nodeSelector", std::string());
        slot.isDefault = s.value("isDefault", false);
        slot.presetId = s.value("presetId", std::string());
        slot.value = s.value("value", 0.0);

        if (const auto map = s.find("midiMap"); map != s.end() && map->is_object())
        {
            AutomationMidiMap m;
            m.eventType = map->value("eventType", 0);
            m.channel = map->value("channel", 0);
            m.controller = map->value("controller", 0);
            m.mode = map->value("mode", 0);
            m.sensitivity = map->value("sensitivity", 0.1);
            m.pickupRange = map->value("pickupRange", 0.1);
            slot.midiMap = m;
        }

        if (const auto keys = s.find("keyMap"); keys != s.end() && keys->is_array())
        {
            for (const auto& k : *keys)
            {
                if (k.is_object())
                {
                    slot.keyMap.push_back({k.value("key", std::string()), k.value("mode", 0), k.value("value", 0.0)});
                }
            }
        }

        parsed.push_back(std::move(slot));
    }

    return parsed;
}

std::vector<AutomationRegistryEntry> ParseAutomationRegistry(const nlohmann::json& registry)
{
    std::vector<AutomationRegistryEntry> parsed;

    if (!registry.is_array())
    {
        return parsed;
    }

    for (const auto& e : registry)
    {
        if (!e.is_object() || !e.contains("address") || !e["address"].is_string())
        {
            continue;
        }

        AutomationRegistryEntry entry;
        entry.address = e["address"].get<std::string>();
        entry.label = e.value("label", entry.address);
        entry.unit = e.value("unit", std::string());
        entry.min = e.value("min", 0.0);
        entry.max = e.value("max", 1.0);
        entry.isStepped = e.value("isStepped", false);
        entry.isTrigger = e.value("isTrigger", false);
        parsed.push_back(std::move(entry));
    }

    return parsed;
}

// ── What a control drives ────────────────────────────────────────────────────────

std::optional<MidiLearnTarget> RegistryLearnTarget(const AutomationState& automation, const std::string& address)
{
    const auto* entry = automation.FindRegistryEntry(address);
    return entry != nullptr ? std::optional<MidiLearnTarget>(MidiLearnTarget{address, entry->label}) : std::nullopt;
}

std::optional<MidiLearnTarget> GlobalKnobLearnTarget(const AutomationState& automation, const std::string& knob)
{
    for (const auto& [name, address] : kGlobalKnobAddresses)
    {
        if (knob == name)
        {
            return RegistryLearnTarget(automation, address);
        }
    }

    return std::nullopt;
}

std::optional<MidiLearnTarget> NodeParamLearnTarget(const EffectTypeInfo* type, const std::string& paramKey)
{
    // Only a parameter the type declares has a range the engine can map a MIDI value onto.
    const auto* param = type != nullptr && !HasPerNodeParameters(type->type) ? type->FindParam(paramKey) : nullptr;

    if (param == nullptr)
    {
        return std::nullopt;
    }

    return MidiLearnTarget{"node." + type->type + "." + paramKey, (type->name.empty() ? type->type : type->name) +
                                                                      ": " +
                                                                      (param->name.empty() ? paramKey : param->name)};
}

std::optional<MidiLearnTarget> NodeParamLearnTarget(const ClientState& state, const GraphNode& node,
                                                    const std::string& paramKey)
{
    auto target = NodeParamLearnTarget(state.FindEffectType(node.type), paramKey);

    if (target)
    {
        const auto* type = state.FindEffectType(node.type);
        const auto* param = type != nullptr ? type->FindParam(paramKey) : nullptr;
        target->nodeId = node.id;
        target->nodeLabel =
            NodeDisplayName(state, node) + ": " + (param != nullptr && !param->name.empty() ? param->name : paramKey);
    }

    return target;
}

std::optional<MidiLearnTarget> NodeBypassLearnTarget(const ClientState& state, const GraphNode& node)
{
    const auto* type = state.FindEffectType(node.type);

    if (type == nullptr)
    {
        return std::nullopt;
    }

    const std::string effect = type->name.empty() ? type->type : type->name;
    return MidiLearnTarget{"node." + type->type + ".enabled", Tr("midi.onOff", {{"effectLabel", effect}}), node.id,
                           Tr("midi.onOff", {{"effectLabel", NodeDisplayName(state, node)}})};
}

const std::vector<MidiModeOption>& MidiModeOptions()
{
    static const std::vector<MidiModeOption> options{
        {kMidiModeAbsolute, Tr("midi.absolute"), Tr("midi.theControlsValueSetsThe")},
        {kMidiModeToggle, Tr("common.toggle"), Tr("midi.eachPressValue64Or")},
        {kMidiModeRelative, Tr("midi.relative"), Tr("midi.anEndlessEncoderValuesAbove")},
        {kMidiModePickup, Tr("midi.pickup"), Tr("midi.theTargetOnlyFollowsOnce")},
    };
    return options;
}

std::string NodeSelectorFor(const std::string& nodeId)
{
    return std::string(kNodeSelectorIdPrefix) + nodeId;
}

std::optional<MidiLearnTarget> SetlistPadLearnTarget(const AutomationState& automation, int slotIndex)
{
    return slotIndex >= 0 ? RegistryLearnTarget(automation, "setlist.preset" + std::to_string(slotIndex + 1))
                          : std::nullopt;
}

// ── Slots ────────────────────────────────────────────────────────────────────────

const AutomationSlotInfo* FindSlotForAddress(const std::vector<AutomationSlotInfo>& slots, const std::string& address)
{
    for (const auto& slot : slots)
    {
        if (slot.isDefault && slot.address == address)
        {
            return &slot;
        }
    }

    for (const auto& slot : slots)
    {
        if (slot.presetId.empty() && slot.address == address)
        {
            return &slot;
        }
    }

    return nullptr;
}

const AutomationSlotInfo* FindPresetSlotForAddress(const std::vector<AutomationSlotInfo>& slots,
                                                   const std::string& presetId, const std::string& address,
                                                   const std::string& nodeId)
{
    const AutomationSlotInfo* untied = nullptr;

    for (const auto& slot : slots)
    {
        if (presetId.empty() || slot.presetId != presetId || slot.address != address)
        {
            continue;
        }

        if (nodeId.empty() || NodeIdFromSelector(slot.nodeSelector) == nodeId)
        {
            return &slot;
        }

        if (slot.nodeSelector.empty() && untied == nullptr)
        {
            untied = &slot;
        }
    }

    return untied;
}

bool AllowsPresetMapping(const std::string& address)
{
    if (address.rfind("node.", 0) == 0 || IsStompAddress(address))
    {
        return true;
    }

    return std::any_of(std::begin(kGlobalKnobAddresses), std::end(kGlobalKnobAddresses),
                       [&](const auto& knob) { return address == knob.second; });
}

int CountCustomSlots(const std::vector<AutomationSlotInfo>& slots)
{
    return static_cast<int>(std::count_if(
        slots.begin(), slots.end(), [](const AutomationSlotInfo& s) { return !s.isDefault && s.presetId.empty(); }));
}

int CountPresetSlots(const std::vector<AutomationSlotInfo>& slots, const std::string& presetId)
{
    return static_cast<int>(
        std::count_if(slots.begin(), slots.end(), [&](const AutomationSlotInfo& s) { return s.presetId == presetId; }));
}

std::string NextCustomSlotId(const std::vector<AutomationSlotInfo>& slots)
{
    return NextNumberedSlotId(slots, "custom");
}

std::string NextPresetSlotId(const std::vector<AutomationSlotInfo>& slots)
{
    return NextNumberedSlotId(slots, "preset");
}

// ── The panel ─────────────────────────────────────────────────────────────────────

bool IsBypassAddress(const std::string& address)
{
    std::string type, param;
    return SplitNodeAddress(address, type, param) && param.find('.') == std::string::npos &&
           (param == "bypassed" || param == "bypass" || param == "enabled");
}

bool IsTunerAddress(const std::string& address)
{
    return address == kTunerAddress;
}

bool IsStompAddress(const std::string& address)
{
    return address.rfind(kStompAddressPrefix, 0) == 0;
}

bool IsOnOffAddress(const std::string& address)
{
    return IsBypassAddress(address) || IsStompAddress(address) || IsTunerAddress(address);
}

std::string DeriveSlotLabel(const ClientState& state, const std::string& address)
{
    if (const auto* entry = state.automation.FindRegistryEntry(address))
    {
        return entry->label;
    }

    std::string type, param;

    if (SplitNodeAddress(address, type, param))
    {
        const std::string effect = EffectName(state, type);

        if (param == "enabled")
        {
            return Tr("midi.onOff", {{"effectLabel", effect}});
        }

        if (param == "bypassed" || param == "bypass")
        {
            return Tr("midi.bypass", {{"effectLabel", effect}});
        }

        const bool routing = type == "input" || type == "output";
        const auto* info = routing ? nullptr : state.FindEffectType(type);
        const auto* p = info != nullptr ? info->FindParam(param) : nullptr;
        const std::string paramName = routing && param == "gainDb"       ? Tr("common.gain2")
                                      : p != nullptr && !p->name.empty() ? p->name
                                                                         : param;
        return effect + ": " + paramName;
    }

    return Tr("common.custom");
}

bool ShowsTestButton(const AutomationState& automation, const AutomationSlotInfo& slot)
{
    const auto* entry = automation.FindRegistryEntry(slot.address);
    return (entry != nullptr && entry->isTrigger) || !slot.isDefault || IsTunerAddress(slot.address);
}

double TestValue(const AutomationState& automation, const AutomationSlotInfo& slot)
{
    const auto* entry = automation.FindRegistryEntry(slot.address);

    if (IsOnOffAddress(slot.address) || (slot.midiMap && slot.midiMap->mode == 2))
    {
        return slot.value < 0.5 ? 1.0 : 0.0;
    }

    if (entry == nullptr || !entry->isTrigger)
    {
        return slot.value < 0.99 ? 1.0 : 0.0;
    }

    return 1.0;
}

namespace
{
/// Whether the picker offers an effect's controls: one with parameters of its type's own.
bool OffersTargets(const EffectTypeInfo& info)
{
    return !info.parameters.empty() && info.type != EffectGuids::kAmpNamBlend &&
           info.type != EffectGuids::kPickupMatch && info.type.rfind("composite:", 0) != 0;
}

void AddEffectTargets(std::vector<AutomationTargetOption>& options, const EffectTypeInfo& info,
                      const std::string& group, AutomationTargetSection section)
{
    const std::string name = info.name.empty() ? info.type : info.name;
    // Both senses of on/off, as the web UI offers them: "enabled" turns the effect on with a high
    // value, "bypassed" turns it off.
    options.push_back({"node." + info.type + ".enabled", Tr("midi.onOff", {{"effectLabel", name}}), group, section});
    options.push_back({"node." + info.type + ".bypassed", Tr("midi.bypass", {{"effectLabel", name}}), group, section});

    for (const auto& param : info.parameters)
    {
        options.push_back({"node." + info.type + "." + param.key,
                           name + ": " + (param.name.empty() ? param.key : param.name), group, section});
    }
}

/// The nodes of a chain as it is drawn, left to right, each branch of a split in turn.
void AddNodesInOrder(const std::vector<ChainItem>& items, std::vector<std::string>& nodeIds)
{
    for (const auto& item : items)
    {
        if (item.kind == ChainItem::Kind::Node)
        {
            nodeIds.push_back(item.nodeId);
        }

        for (const auto& branch : item.branches)
        {
            AddNodesInOrder(branch.items, nodeIds);
        }
    }
}
} // namespace

std::vector<AutomationTargetOption> BuildTargetOptions(const ClientState& state)
{
    using Section = AutomationTargetSection;
    std::vector<AutomationTargetOption> options;

    // ── The effects in the active preset ──
    if (state.activePreset)
    {
        const auto& graph = state.activePreset->graph;
        std::vector<std::string> nodeIds;
        std::vector<std::string> listed;
        AddNodesInOrder(BuildChainLayout(graph).items, nodeIds);

        for (const auto& nodeId : nodeIds)
        {
            const auto* node = graph.FindNode(nodeId);
            const auto* info = node != nullptr ? state.FindEffectType(node->type) : nullptr;

            if (info != nullptr && OffersTargets(*info) &&
                std::find(listed.begin(), listed.end(), info->type) == listed.end())
            {
                listed.push_back(info->type);
                AddEffectTargets(options, *info, info->name.empty() ? info->type : info->name, Section::Preset);
            }
        }
    }

    // ── The app: levels, scenes, stomps, pads, setlists, presets, then the rest ──
    struct AppGroup
    {
        const char* prefix;
        std::string name;
    };

    const AppGroup groups[] = {{"global.", Tr("midi.global")},
                               {"scene.", Tr("common.scenes")},
                               {"stomp.", Tr("setlist.stompPads")},
                               {"setlist.preset", Tr("setlist.pads")},
                               {"setlist.", Tr("common.setlist")},
                               {"preset.", Tr("common.presets")},
                               {"", Tr("common.other")}};
    const auto groupOf = [&groups](const std::string& address) {
        return std::find_if(std::begin(groups), std::end(groups),
                            [&](const AppGroup& group) { return address.rfind(group.prefix, 0) == 0; });
    };

    for (const auto& group : groups)
    {
        const bool last = group.prefix[0] == '\0';

        if (last)
        {
            for (const auto& routing : RoutingNodes())
            {
                options.push_back({std::string("node.") + routing.first + ".gainDb",
                                   Tr("midi.gain", {{"name", std::string(routing.second)}}), Tr("common.signalChain"),
                                   Section::App});
            }
        }

        for (const auto& entry : state.automation.registry)
        {
            if (groupOf(entry.address) == &group)
            {
                options.push_back({entry.address, entry.label, group.name, Section::App});
            }
        }
    }

    // ── Every effect the catalog offers with parameters, by category ──
    std::vector<const EffectTypeInfo*> effects;

    for (const auto& info : state.catalog)
    {
        if (OffersTargets(info))
        {
            effects.push_back(&info);
        }
    }

    std::sort(effects.begin(), effects.end(), [](const EffectTypeInfo* a, const EffectTypeInfo* b) {
        if (a->category != b->category)
        {
            return a->category < b->category;
        }

        return (a->name.empty() ? a->type : a->name) < (b->name.empty() ? b->type : b->name);
    });

    for (const auto* info : effects)
    {
        AddEffectTargets(options, *info, info->category.empty() ? std::string(Tr("common.effects")) : info->category,
                         Section::Effects);
    }

    return options;
}

std::vector<AutomationTargetOption> WithCurrentTargetOption(std::vector<AutomationTargetOption> options,
                                                            const std::string& address, const std::string& label)
{
    if (address.empty() || std::any_of(options.begin(), options.end(),
                                       [&](const AutomationTargetOption& o) { return o.address == address; }))
    {
        return options;
    }

    options.insert(options.begin(), {address, label, Tr("common.current"), AutomationTargetSection::Current});
    return options;
}

std::vector<AutomationTargetOption> SearchTargetOptions(const std::vector<AutomationTargetOption>& options,
                                                        const std::string& query)
{
    const auto words = PresetSearchWords(query);

    if (words.empty())
    {
        return options;
    }

    std::vector<AutomationTargetOption> found;

    for (const auto& option : options)
    {
        const std::string text = library_manager::detail::Lower(option.label + "\n" + option.group);
        const bool matches = std::all_of(words.begin(), words.end(), [&text](const std::string& word) {
            return text.find(word) != std::string::npos;
        });

        if (matches && std::none_of(found.begin(), found.end(), [&option](const AutomationTargetOption& earlier) {
                return earlier.address == option.address;
            }))
        {
            found.push_back(option);
        }
    }

    return found;
}

std::string TargetSectionLabel(AutomationTargetSection section)
{
    switch (section)
    {
    case AutomationTargetSection::Current:
        return Tr("common.current");
    case AutomationTargetSection::Preset:
        return Tr("midi.inThisPreset");
    case AutomationTargetSection::App:
        return Tr("midi.appControls");
    case AutomationTargetSection::Effects:
        break;
    }

    return Tr("midi.allEffects");
}
} // namespace guitarfx::uiclient
