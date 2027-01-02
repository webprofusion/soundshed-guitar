#pragma once

// What the engine bridge (nano-rune/bridge/RuneBridge.cpp) needs of the iOS app around it: the audio
// device. Android's counterpart is nano-rune/android/native/AndroidHost.h.

#include <functional>

namespace guitarfx
{
class PluginController;
}

namespace soundshed::rune_bridge::ios
{
/// How the app's audio reaches the engine.
struct EngineAudio
{
    /// Main thread, with no audio running: builds the audio path for this rate and block size.
    std::function<void(double sampleRate, int maxFrames)> prepare;
    /// Main thread, once the audio has stopped.
    std::function<void()> reset;
    /// Plays, on the audio thread.
    guitarfx::PluginController* controller = nullptr;
};

/// Main thread. The engine is ready to play: asks for the microphone and opens the audio device a
/// moment later, once the first page is on screen.
void AttachEngine(EngineAudio audio);

/// Main thread. Stops the audio: when this returns, none of the engine's functions is running or will
/// run.
void DetachEngine();
} // namespace soundshed::rune_bridge::ios
