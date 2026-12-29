#pragma once

// What the engine bridge (nano-rune/bridge/RuneBridge.cpp) needs of the Android app around it: the
// audio device, HTTP, and a browser to open links in. The app is SoundshedRuneActivity.

#include <cstdint>
#include <functional>
#include <memory>
#include <string>

namespace guitarfx::net
{
class HttpTransport;
}

namespace soundshed::rune_bridge::android
{
/// How the app's audio reaches the engine.
struct EngineAudio
{
    /// Main thread, with no audio running: builds the audio path for this rate and block size.
    std::function<void(double sampleRate, int maxFrames)> prepare;
    /// Main thread, once the audio has stopped.
    std::function<void()> reset;
    /// Audio thread. False if there was nothing to play: the block is then silent.
    std::function<bool(float** inputs, float** outputs, int frames)> process;
};

/// The engine is ready to play. The app opens the audio device when it is next polled, if the
/// activity wants sound.
void AttachEngine(EngineAudio audio);

/// Stops the audio. When this returns, none of the engine's functions is running or will run.
void DetachEngine();

/// HTTP through Java's HttpURLConnection, which uses the system's certificates and proxy.
[[nodiscard]] std::shared_ptr<guitarfx::net::HttpTransport> MakeHttpTransport();

/// Opens a link in the user's browser. Any thread.
void OpenUrl(const std::string& url);
} // namespace soundshed::rune_bridge::android
