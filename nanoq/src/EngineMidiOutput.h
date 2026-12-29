#pragma once

// What the engine has for the MIDI output after a block, handed to the app's own port. Shared by
// Nano Q's processor and the Rust Rune UI's Android app.

#include "PluginController.h"
#include "StandaloneDevices.h"
#include "controller/ControllerDisplayFeed.h"
#include "controller/SetlistMidiOut.h"

#include <array>

namespace nanoq
{
/// Audio thread, once per block after ProcessAudio. As the JUCE adapter adds it to the block's MIDI
/// (ControllerMidiOutput.h): the preset name for the controller's display, then the bank and
/// setlist slot picked in the app. Only an app with ports of its own has somewhere to send it; a
/// plugin leaves it with the engine.
inline void QueueEngineMidiOutput(guitarfx::PluginController& controller, StandaloneDevices& devices)
{
    if (!devices.TakesMidiOutput())
    {
        return;
    }

    guitarfx::ControllerDisplayFeed::SysExBuffer displaySysEx{};

    if (const auto size = controller.TakeControllerDisplaySysEx(displaySysEx); size > 0)
    {
        devices.QueueMidiOutput({displaySysEx.data(), size});
    }

    // Taken whether or not there is room, so a full queue drops a pick rather than sending
    // a stale one later. A Bank Select goes with its Program Change or not at all.
    std::array<guitarfx::SetlistMidiOut::ShortMessage, guitarfx::SetlistMidiOut::kMaxMessages> setlistPick{};
    const auto pickCount = controller.TakeSetlistMidiOut(setlistPick);

    if (pickCount > 0 && devices.MidiOutputHasRoomFor(pickCount))
    {
        for (std::size_t i = 0; i < pickCount; ++i)
        {
            devices.QueueMidiOutput({setlistPick[i].bytes.data(), setlistPick[i].size});
        }
    }
}
} // namespace nanoq
