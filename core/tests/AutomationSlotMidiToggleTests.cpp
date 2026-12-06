#include <cstdint>
#include <iostream>
#include <optional>
#include <string>

#include "automation/AutomationSlotTable.h"
#include "dsp/MultiPresetMixer.h"
#include "resources/ResourceLibrary.h"

using namespace guitarfx;

namespace
{
bool Expect(const bool condition, const std::string& message)
{
    if (!condition)
    {
        std::cerr << message << std::endl;
        return false;
    }

    return true;
}
} // namespace

int main()
{
    bool allPassed = true;

    ResourceLibrary library;
    MultiPresetMixer mixer;
    mixer.SetResourceLibrary(&library);
    mixer.Prepare(48000.0, 64);

    AutomationSlotTable table;
    int bankUpCalls = 0;
    bool tunerActive = false;
    table.InitializeRegistry(
        mixer, []() { return 0.0; }, [](int) {}, [&](int step) { bankUpCalls += step; }, [](int) {}, []() { return 0; },
        []() { return 0; }, [](int) {}, []() { return 0; }, [](int) {}, []() { return -1; }, {},
        [&](bool enabled) { tunerActive = enabled; }, [&]() { return tunerActive; });

    MidiControlMap midiMap;
    midiMap.eventType = MidiControlMap::EventType::NoteOn;
    midiMap.channel = 0;
    midiMap.controller = 60;
    midiMap.mode = MidiControlMap::Mode::Toggle;

    allPassed &= Expect(table.SetDefaultSlotOverrides("default.bankUp", std::nullopt, midiMap, std::nullopt),
                        "Failed to set MIDI map on default.bankUp");

    const MidiEvent noteOn{0x90, 60, 100, 0};
    const MidiEvent noteOnVelocityZero{0x90, 60, 0, 0}; // NoteOff equivalent
    const MidiEvent noteOff{0x80, 60, 0, 0};

    table.HandleMidi(noteOn);
    allPassed &= Expect(bankUpCalls == 1, "First NoteOn should trigger exactly once");

    table.HandleMidi(noteOn);
    allPassed &=
        Expect(bankUpCalls == 2, "Repeated NoteOn presses should retrigger toggle even without explicit release");

    table.HandleMidi(noteOnVelocityZero);
    allPassed &= Expect(bankUpCalls == 2, "NoteOn velocity 0 release must not retrigger toggle");

    table.HandleMidi(noteOn);
    allPassed &= Expect(bankUpCalls == 3, "NoteOn should retrigger after release reset");

    table.HandleMidi(noteOff);
    allPassed &= Expect(bankUpCalls == 3, "Explicit NoteOff must not retrigger toggle");

    table.HandleMidi(noteOn);
    allPassed &= Expect(bankUpCalls == 4, "NoteOn should retrigger after explicit NoteOff reset");

    // global.tuner: CC Toggle mode (momentary footswitch: 127 on press, 0 on release)
    MidiControlMap tunerCcToggle;
    tunerCcToggle.eventType = MidiControlMap::EventType::CC;
    tunerCcToggle.channel = 0;
    tunerCcToggle.controller = 25;
    tunerCcToggle.mode = MidiControlMap::Mode::Toggle;
    allPassed &= Expect(table.SetDefaultSlotOverrides("default.tuner", std::nullopt, tunerCcToggle, std::nullopt),
                        "Failed to set CC Toggle MIDI map on default.tuner");

    table.HandleMidi(MidiEvent{0xB0, 25, 127, 0});
    allPassed &= Expect(tunerActive, "First CC 127 press should turn tuner on");
    table.HandleMidi(MidiEvent{0xB0, 25, 0, 0});
    allPassed &= Expect(tunerActive, "CC 0 release in Toggle mode must leave tuner on");
    table.HandleMidi(MidiEvent{0xB0, 25, 127, 0});
    allPassed &= Expect(!tunerActive, "Second CC 127 press should turn tuner off");
    table.HandleMidi(MidiEvent{0xB0, 25, 0, 0});
    allPassed &= Expect(!tunerActive, "CC 0 release must leave tuner off");

    // Live-state awareness: if tuner was opened from the UI, next toggle press closes it
    tunerActive = true;
    table.HandleMidi(MidiEvent{0xB0, 25, 127, 0});
    allPassed &= Expect(!tunerActive, "Toggle press must read live tuner state and turn it off");
    table.HandleMidi(MidiEvent{0xB0, 25, 0, 0});

    // global.tuner: CC Absolute mode (latching footswitch: 127 on, 0 off)
    MidiControlMap tunerCcLatch = tunerCcToggle;
    tunerCcLatch.mode = MidiControlMap::Mode::Absolute;
    allPassed &= Expect(table.SetDefaultSlotOverrides("default.tuner", std::nullopt, tunerCcLatch, std::nullopt),
                        "Failed to set CC Absolute MIDI map on default.tuner");

    table.HandleMidi(MidiEvent{0xB0, 25, 127, 0});
    allPassed &= Expect(tunerActive, "CC 127 in Absolute mode should turn tuner on");
    table.HandleMidi(MidiEvent{0xB0, 25, 0, 0});
    allPassed &= Expect(!tunerActive, "CC 0 in Absolute mode should turn tuner off");

    // global.tuner: Program Change in Absolute mode flips live state on each press
    MidiControlMap tunerPc;
    tunerPc.eventType = MidiControlMap::EventType::ProgramChange;
    tunerPc.channel = 0;
    tunerPc.controller = 7;
    tunerPc.mode = MidiControlMap::Mode::Absolute;
    allPassed &= Expect(table.SetDefaultSlotOverrides("default.tuner", std::nullopt, tunerPc, std::nullopt),
                        "Failed to set PC MIDI map on default.tuner");

    table.HandleMidi(MidiEvent{0xC0, 7, 0, 0});
    allPassed &= Expect(tunerActive, "First PC press should turn tuner on");
    table.HandleMidi(MidiEvent{0xC0, 7, 0, 0});
    allPassed &= Expect(!tunerActive, "Second PC press should turn tuner off");

    if (allPassed)
    {
        std::cout << "AutomationSlotTable NoteOn toggle release behavior test passed" << std::endl;
        return 0;
    }

    return 1;
}
