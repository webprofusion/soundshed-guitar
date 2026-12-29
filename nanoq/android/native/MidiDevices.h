#pragma once

// The Android apps' MIDI devices, shared by Nano Q's app and the Rust Rune UI's. The ports are
// Java's (android/shared/java/com/soundshed/audio/MidiDevices.java, over android.media.midi); this
// is the native half of that class:
//
//   MIDI threads  a port's bytes come in on a thread of its own, are parsed into channel messages
//                 and queued
//   audio thread  PopMidiInput, before each block
//   main thread   the DeviceBackend that StandaloneDevices drives for Settings > MIDI Devices and
//                 the MIDI output. It registers itself at static initialisation, as the desktop's
//                 does (src/standalone/ClapWrapperDevices.cpp), and has no audio controls:
//                 Android chooses the audio devices.
//
// See docs/android-build.md, "MIDI devices in Nano Q and Rune".

#include "MidiStreamParser.h"

namespace nanoq::android
{
/// Audio thread: the oldest message not yet taken. False when there is none.
bool PopMidiInput(MidiMessage& out);

/// Main thread, with no audio running: forgets what arrived while there was nothing to play it.
void DropMidiInput();
} // namespace nanoq::android
