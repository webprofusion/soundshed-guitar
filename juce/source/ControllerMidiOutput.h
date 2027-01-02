#pragma once

// What the plugin sends to the MIDI output: the preset name for the controller's display
// (ControllerDisplayFeed), then the bank and setlist slot picked in the app (SetlistMidiOut), and
// the notes of any Guitar to MIDI with Send MIDI Out on (HostNoteOutput).
// Called from processBlock after the incoming messages were cleared, so nothing is echoed
// back out. Never blocks or allocates.

#include "PluginController.h"
#include "controller/ControllerDisplayFeed.h"
#include "controller/SetlistMidiOut.h"

#include <juce_audio_basics/juce_audio_basics.h>

#include <array>

/// The notes at their own places in the block, for the next plugin in the DAW or the standalone's
/// MIDI output.
inline void AddHostNotes(guitarfx::PluginController& controller, juce::MidiBuffer& midiMessages)
{
    for (const auto& message : controller.TakeHostNotes())
    {
        const juce::uint8 bytes[3]{message.status, message.data1, message.data2};
        midiMessages.addEvent(bytes, 3, message.sampleOffset);
    }
}

inline void AddControllerMidiOutput(guitarfx::PluginController& controller, juce::MidiBuffer& midiMessages)
{
    guitarfx::ControllerDisplayFeed::SysExBuffer displaySysEx{};

    if (const auto size = controller.TakeControllerDisplaySysEx(displaySysEx); size > 0)
    {
        midiMessages.addEvent(displaySysEx.data(), static_cast<int>(size), 0);
    }

    // Bank Select before Program Change: events at the same position keep the order added.
    std::array<guitarfx::SetlistMidiOut::ShortMessage, guitarfx::SetlistMidiOut::kMaxMessages> setlistPick{};
    const auto pickCount = controller.TakeSetlistMidiOut(setlistPick);

    for (std::size_t i = 0; i < pickCount; ++i)
    {
        midiMessages.addEvent(setlistPick[i].bytes.data(), setlistPick[i].size, 0);
    }

    AddHostNotes(controller, midiMessages);
}
