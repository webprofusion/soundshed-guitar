#pragma once

// What the engine bridge (nano-rune/bridge/RuneBridge.cpp) needs of the Android app around it: the
// audio device, HTTP, and a browser to open links in. The app is SoundshedRuneActivity.

#include "IPluginHost.h"
#include "StandaloneDevices.h"

#include <functional>
#include <memory>
#include <string>

namespace guitarfx
{
class PluginController;
}

namespace guitarfx::net
{
class HttpTransport;
}

namespace soundshed::rune_bridge::android
{
/// What an Android app has of its own among the things a plugin's host does: MIDI devices. Android
/// chooses the audio ones.
class PluginHost : public guitarfx::IPluginHost
{
public:
    [[nodiscard]] bool SupportsMidiDeviceSettings() const override
    {
        return mDevices.SupportsMidi();
    }

    /// Any thread: it runs when the app is next polled.
    void HandleAudioDeviceRequest(const std::string& requestJson) override
    {
        mDevices.Queue(requestJson);
    }

protected:
    nanoq::StandaloneDevices mDevices{[this](const std::string& json) { SendMessageToUI(json); }};
};

/// How the app's audio and MIDI reach the engine.
struct EngineAudio
{
    /// Main thread, with no audio running: builds the audio path for this rate and block size.
    std::function<void(double sampleRate, int maxFrames)> prepare;
    /// Main thread, once the audio has stopped.
    std::function<void()> reset;
    /// Plays, on the audio thread.
    guitarfx::PluginController* controller = nullptr;
    /// The MIDI devices' settings requests, and what the engine has for the MIDI output: pumped on
    /// the main thread several times a second while the activity is on screen.
    nanoq::StandaloneDevices* devices = nullptr;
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
