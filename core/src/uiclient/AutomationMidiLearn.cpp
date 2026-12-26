/**
 * AutomationMidiLearn.cpp - How a MIDI mapping reads, and the MIDI learn menu a control opens (see
 * Automation.h).
 */

#include "uiclient/Automation.h"

#include "automation/AutomationSlotTable.h"
#include "i18n/Strings.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/UiCommands.h"

#include <algorithm>
#include <cstdio>
#include <optional>
#include <string>
#include <vector>

namespace guitarfx::uiclient
{
namespace
{
const char* const kMidiEventNames[] = {"CC", "PC", "NoteOn", "NoteOff", "PBend"};
} // namespace

// ── How mappings read ────────────────────────────────────────────────────────────

std::string FormatMidiChannel(int channel)
{
    return channel < 0 ? "any" : std::to_string(channel + 1);
}

std::string DescribeMidiMap(int eventType, int channel, int controller, std::optional<int> mode)
{
    const bool knownEvent = eventType >= 0 && eventType < static_cast<int>(std::size(kMidiEventNames));
    std::string text = std::string(knownEvent ? kMidiEventNames[eventType] : "CC") + " " + std::to_string(controller) +
                       " ch" + FormatMidiChannel(channel);

    if (mode)
    {
        const char* const names[] = {Tr("midi.abs"), Tr("midi.rel"), Tr("common.toggle"), Tr("midi.pickup")};
        const bool knownMode = *mode >= 0 && *mode < static_cast<int>(std::size(names));
        text += std::string(" ") + names[knownMode ? *mode : 0];
    }

    return text;
}

std::string DescribeMidiMap(const AutomationMidiMap& map)
{
    return DescribeMidiMap(map.eventType, map.channel, map.controller, map.mode);
}

std::string DescribeKeyMaps(const AutomationSlotInfo& slot)
{
    std::string text;

    for (const auto& key : slot.keyMap)
    {
        char value[32];
        std::snprintf(value, sizeof(value), " = %.2f", key.value);
        text += (text.empty() ? "" : ", ") + (key.key == " " ? std::string("Space") : key.key) +
                (key.mode == 0 ? std::string() : std::string(value));
    }

    return text;
}

std::string DescribeMappingScope(const ClientState& state, const AutomationSlotInfo& slot)
{
    if (slot.presetId.empty())
    {
        const auto target =
            slot.isDefault || slot.address.empty() ? std::string() : DeriveSlotLabel(state, slot.address);
        return target == slot.label ? std::string() : target;
    }

    const auto* preset = state.FindPresetSummary(slot.presetId);
    auto scope = Tr("midi.onlyIn", {{"preset", preset != nullptr ? preset->name : slot.presetId}});
    const auto nodeId = NodeIdFromSelector(slot.nodeSelector);

    if (nodeId.empty())
    {
        return scope;
    }

    // Named as the chain names it, while its preset is the one loaded.
    const auto* node = state.activePreset && state.activePresetId == slot.presetId
                           ? state.activePreset->graph.FindNode(nodeId)
                           : nullptr;
    const auto name = node != nullptr ? NodeDisplayName(state, *node) : Tr("midi.node", {{"nodeId", nodeId}});
    return slot.label.find(name) == std::string::npos ? scope + " \xC2\xB7 " + name : scope;
}

std::vector<const AutomationSlotInfo*> ListedMidiMappings(const std::vector<AutomationSlotInfo>& slots,
                                                          const std::string& learningSlotId)
{
    std::vector<const AutomationSlotInfo*> listed;

    for (const auto& slot : slots)
    {
        if (slot.midiMap || !slot.isDefault || slot.slotId == learningSlotId)
        {
            listed.push_back(&slot);
        }
    }

    const auto rank = [](const AutomationSlotInfo* s) { return s->isDefault ? 0 : s->presetId.empty() ? 1 : 2; };
    std::stable_sort(listed.begin(), listed.end(), [&](const auto* a, const auto* b) { return rank(a) < rank(b); });
    return listed;
}

std::vector<const AutomationSlotInfo*> ListedKeyMappings(const std::vector<AutomationSlotInfo>& slots,
                                                         const std::string& learningSlotId)
{
    std::vector<const AutomationSlotInfo*> listed;

    for (const auto& slot : slots)
    {
        if (slot.presetId.empty() && (!slot.keyMap.empty() || slot.slotId == learningSlotId))
        {
            listed.push_back(&slot);
        }
    }

    return listed;
}

bool KeepsSlotWithoutMidi(const AutomationSlotInfo& slot)
{
    return slot.isDefault || (slot.midiMap && slot.presetId.empty() && !slot.keyMap.empty());
}

bool KeyIsMapped(const AutomationState& automation, const std::string& key)
{
    const std::string pressed = AutomationSlotTable::NormalizeMappedKey(key);

    if (pressed.empty() || AutomationSlotTable::IsUnmappableKey(pressed))
    {
        return false;
    }

    return std::any_of(automation.slots.begin(), automation.slots.end(), [&](const AutomationSlotInfo& slot) {
        return std::any_of(slot.keyMap.begin(), slot.keyMap.end(), [&](const AutomationKeyMap& map) {
            return AutomationSlotTable::NormalizeMappedKey(map.key) == pressed;
        });
    });
}

// ── The right-click menu ─────────────────────────────────────────────────────────

std::vector<MidiLearnMenuItem> BuildMidiLearnMenuItems(const AutomationState& automation, const MidiLearnTarget& target,
                                                       const std::string& activePresetId)
{
    const auto* slot = FindSlotForAddress(automation.slots, target.address);
    const auto* presetSlot = FindPresetSlotForAddress(automation.slots, activePresetId, target.address, target.nodeId);
    const auto& armed = automation.midiLearnSlotId;
    const bool listening = !armed.empty() && ((slot != nullptr && slot->slotId == armed) ||
                                              (presetSlot != nullptr && presetSlot->slotId == armed));
    std::vector<MidiLearnMenuItem> items;

    if (listening)
    {
        items.push_back({MidiLearnMenuAction::Cancel, Tr("midi.cancelMidiLearn"), Tr("midi.listening"), false});
    }
    else
    {
        // With one kind of learn on offer there is nothing to tell it apart from.
        const bool perPreset = !activePresetId.empty() && AllowsPresetMapping(target.address);
        // A control no slot drives yet needs a free slot to learn into.
        const bool noCustomSlot = slot == nullptr && CountCustomSlots(automation.slots) >= automation.maxCustomSlots;
        const std::string customFull =
            noCustomSlot ? Tr("midi.allCustomSlotsInUse", {{"maxCustomSlots", automation.maxCustomSlots}}) : "";

        const bool stomp = IsStompAddress(target.address);

        if (stomp || IsTunerAddress(target.address))
        {
            items.push_back({MidiLearnMenuAction::LearnToggle,
                             perPreset ? Tr("midi.midiLearnToggleAllPresets") : Tr("midi.midiLearnToggle"),
                             customFull.empty() ? Tr("midi.eachPressSwitchesIt") : customFull, noCustomSlot});
            items.push_back({MidiLearnMenuAction::Learn,
                             perPreset ? Tr("midi.midiLearnLatchAllPresets") : Tr("midi.midiLearnLatch"),
                             customFull.empty() ? "127 on, 0 off" : customFull, noCustomSlot});
        }
        else
        {
            items.push_back({MidiLearnMenuAction::Learn,
                             perPreset ? Tr("midi.midiLearnAllPresets") : Tr("common.midiLearn"), customFull,
                             noCustomSlot});
        }

        if (perPreset)
        {
            const bool noPresetSlot = presetSlot == nullptr &&
                                      CountPresetSlots(automation.slots, activePresetId) >= automation.maxPresetSlots;
            const std::string full =
                noPresetSlot ? Tr("midi.allPresetSlotsInUse", {{"maxPresetSlots", automation.maxPresetSlots}}) : "";

            if (stomp || IsBypassAddress(target.address))
            {
                items.push_back({MidiLearnMenuAction::LearnPreset, Tr("midi.midiLearnLatchForThis"),
                                 full.empty() ? "127 on, 0 off" : full, noPresetSlot});
                items.push_back({MidiLearnMenuAction::LearnPresetToggle, Tr("midi.midiLearnToggleForThis"),
                                 full.empty() ? Tr("midi.eachPressSwitchesIt") : full, noPresetSlot});

                if (stomp)
                {
                    // As for every preset: the toggle first.
                    std::swap(items.back(), items[items.size() - 2]);
                }
            }
            else
            {
                items.push_back(
                    {MidiLearnMenuAction::LearnPreset, Tr("midi.midiLearnForThisPreset"), full, noPresetSlot});
            }
        }
    }

    if (presetSlot != nullptr && presetSlot->midiMap)
    {
        items.push_back({MidiLearnMenuAction::Clear, Tr("midi.clearMapping"),
                         Tr("midi.thisPreset", {{"midiMap", DescribeMidiMap(*presetSlot->midiMap)}}), false});
    }
    else if (slot != nullptr && slot->midiMap)
    {
        items.push_back({MidiLearnMenuAction::Clear, Tr("midi.clearMapping"), DescribeMidiMap(*slot->midiMap), false});
    }

    return items;
}

std::string MidiLearnMenuTitle(const AutomationState& automation, const MidiLearnTarget& target,
                               const std::string& activePresetId)
{
    if (const auto* slot = FindSlotForAddress(automation.slots, target.address);
        slot != nullptr && !slot->label.empty())
    {
        return slot->label;
    }

    if (const auto* slot = FindPresetSlotForAddress(automation.slots, activePresetId, target.address, target.nodeId);
        slot != nullptr && !slot->label.empty())
    {
        return slot->label;
    }

    return target.label;
}

std::string RunMidiLearnMenuAction(UiCommands& commands, const ClientState& state, MidiLearnMenuAction action,
                                   const MidiLearnTarget& target, bool* refused)
{
    if (refused != nullptr)
    {
        *refused = false;
    }

    const auto& automation = state.automation;
    const std::string& presetId = state.activePresetId;
    const auto* slot = FindSlotForAddress(automation.slots, target.address);
    const auto* presetSlot = FindPresetSlotForAddress(automation.slots, presetId, target.address, target.nodeId);

    switch (action)
    {
    case MidiLearnMenuAction::Cancel:
        commands.CancelMidiLearn();
        return {};

    case MidiLearnMenuAction::Clear:

        // The active preset's own mapping goes first; the global one is left for the next clear.
        if (presetSlot != nullptr && presetSlot->midiMap)
        {
            // A per-preset slot is nothing but its mapping, so the slot goes with it; one still
            // listening would leave the engine a learn with nowhere to land.
            const std::string id = presetSlot->slotId;
            const std::string label = presetSlot->label;

            if (automation.midiLearnSlotId == id)
            {
                commands.CancelMidiLearn();
            }

            commands.RemoveAutomationSlot(id);
            const auto* preset = state.FindPresetSummary(presetId);
            return Tr("midi.clearedMidiMappingForIn",
                      {{"label", label}, {"presetId", (preset != nullptr ? preset->name : presetId)}});
        }

        if (slot != nullptr)
        {
            // The slot stays, with any keys and DAW automation, for a later learn to fill again.
            commands.ClearAutomationMidiMap(slot->slotId);
            return Tr("midi.clearedMidiMappingFor", {{"label", slot->label}});
        }

        return {};

    case MidiLearnMenuAction::Learn:
    case MidiLearnMenuAction::LearnToggle:
    case MidiLearnMenuAction::LearnPreset:
    case MidiLearnMenuAction::LearnPresetToggle:
        break;
    }

    const bool forPreset =
        action == MidiLearnMenuAction::LearnPreset || action == MidiLearnMenuAction::LearnPresetToggle;

    if (forPreset && presetId.empty())
    {
        return {};
    }

    const auto* existing = forPreset ? presetSlot : slot;
    std::string slotId = existing != nullptr ? existing->slotId : std::string();
    // A per-preset mapping drives the node it was learned on, not the first of its type.
    const std::string nodeSelector = forPreset && !target.nodeId.empty() ? NodeSelectorFor(target.nodeId) : "";

    // The engine handles messages in order, so a slot made here exists by the time learn is armed on it.
    if (slotId.empty() && forPreset)
    {
        if (CountPresetSlots(automation.slots, presetId) >= automation.maxPresetSlots)
        {
            if (refused != nullptr)
            {
                *refused = true;
            }

            return Tr("midi.midiLearnUnavailableThisPreset", {{"maxPresetSlots", automation.maxPresetSlots}});
        }

        slotId = NextPresetSlotId(automation.slots);
        const std::string label = !nodeSelector.empty() && !target.nodeLabel.empty() ? target.nodeLabel : target.label;
        commands.SetAutomationSlot(slotId, label, target.address, presetId, nodeSelector);
    }
    else if (!slotId.empty() && !nodeSelector.empty() && existing->nodeSelector != nodeSelector)
    {
        // A mapping from before mappings named their node: tie it to the one learned on.
        commands.SetAutomationSlot(slotId, std::nullopt, std::nullopt, {}, nodeSelector);
    }
    else if (slotId.empty())
    {
        if (CountCustomSlots(automation.slots) >= automation.maxCustomSlots)
        {
            if (refused != nullptr)
            {
                *refused = true;
            }

            return Tr("midi.midiLearnUnavailableAllCustom", {{"maxCustomSlots", automation.maxCustomSlots}});
        }

        slotId = NextCustomSlotId(automation.slots);
        commands.SetAutomationSlot(slotId, target.label, target.address);
    }

    // The latch on an effect's on/off learns as one whatever the slot had; the toggle as a toggle;
    // anything else keeps the mode a re-learned slot had (Absolute for a new one).
    std::optional<int> mode;

    if (action == MidiLearnMenuAction::LearnPresetToggle || action == MidiLearnMenuAction::LearnToggle)
    {
        mode = kMidiModeToggle;
    }
    else if ((action == MidiLearnMenuAction::LearnPreset && IsOnOffAddress(target.address)) ||
             (action == MidiLearnMenuAction::Learn &&
              (IsTunerAddress(target.address) || IsStompAddress(target.address))))
    {
        mode = kMidiModeAbsolute;
    }
    else if (existing != nullptr && existing->midiMap)
    {
        mode = existing->midiMap->mode;
    }

    commands.ArmMidiLearn(slotId, mode);
    return {};
}
} // namespace guitarfx::uiclient
