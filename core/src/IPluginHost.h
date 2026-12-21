#pragma once

/**
 * IPluginHost — Abstract interface between the shared PluginController
 * and the framework-specific plugin host.
 *
 * Framework adapters implement this interface to provide:
 *   - WebView message transport
 *   - File dialogs
 *   - Thread bouncing (audio → main thread)
 *   - Platform storage paths
 *   - DAW integration hooks
 *
 * The PluginController and MessageDispatcher call through this interface
 * so they never reference host-framework types directly.
 */

#include "config/AppConfig.generated.h"
#include <filesystem>
#include <functional>
#include <memory>
#include <string>
#include <vector>

namespace guitarfx
{
namespace net
{
class HttpTransport;
}

/// The app setting that picks the editor where the host can build either (SupportsNativeEditor):
/// true for the native UI (Nano Q's, drawn with Elements), false or missing for the WebView. Both
/// UIs write it with "setSetting"; the host reads it when it next builds an editor. Ignored where
/// the host builds only the native UI (NativeEditorOnly: Linux, and Nano-only Windows installs).
inline constexpr const char* kNativeEditorSettingKey = settings::kUiNativeEditor;

/// Experimental setting: when kNativeEditorSettingKey is true, launch the Rust + Rune native UI
/// (`RuneUiEditor`) instead of the C++ Nano Q (Elements) UI while keeping audio inside JUCE.
inline constexpr const char* kRuneNativeEditorSettingKey = settings::kUiRuneNativeEditor;

/// Debug setting: the host shows every editor it can build in tabs, all open at once on the one
/// engine, so the same screen can be compared between them (SupportsEditorComparison).
inline constexpr const char* kCompareEditorsSettingKey = settings::kUiCompareEditors;

/// Categories for file browse dialogs.
enum class BrowseFileType
{
    NAMModel,
    IRFile,
    PresetFile,
    ImageFile,
    AudioFile,
    ArchiveFile,
    PluginFile,
    /// A score for the Practice Tool's tab view: Guitar Pro, MusicXML, Capella or alphaTex.
    TablatureFile,
    Folder,
    Any
};

/// Result of a file browse operation.
struct BrowseFileResult
{
    bool success = false;
    std::filesystem::path path;
};

/**
 * Interface that framework-specific plugin hosts must implement.
 * One instance per plugin instance; owned by the framework adapter.
 */
class IPluginHost
{
  public:
    virtual ~IPluginHost() = default;

    // ── WebView message transport ──────────────────────────────────
    /// Send a JSON message string to the WebView UI.
    virtual void SendMessageToUI(const std::string& jsonMessage) = 0;

    // ── File dialogs ───────────────────────────────────────────────
    /// Open a native file browser asynchronously. Callback fires on main thread.
    virtual void BrowseFileAsync(BrowseFileType type, const std::string& title,
                                 std::function<void(const BrowseFileResult&)> callback) = 0;

    /// Open a native save-file dialog asynchronously. Callback thread is host-specific;
    /// controller code that touches UI or framework state must bounce explicitly.
    virtual void SaveFileAsync(BrowseFileType type, const std::string& title, const std::string& defaultName,
                               std::function<void(const BrowseFileResult&)> callback) = 0;

    // ── Threading ──────────────────────────────────────────────────
    /// Run a function on the main/UI thread. Safe to call from the audio thread.
    virtual void RunOnMainThread(std::function<void()> fn) = 0;

    /// True on the thread RunOnMainThread() runs functions on. The controller hands work
    /// that belongs to that thread over to it when a host calls in from elsewhere (see
    /// PluginController::SerializeState). A host that cannot tell answers true, which leaves
    /// every call on the thread it arrived on.
    [[nodiscard]] virtual bool IsMessageThread() const
    {
        return true;
    }

    /// False when nothing will ever run what RunOnMainThread() is given: a plugin wrapper
    /// running with no message loop drops it. The controller then does that work itself where
    /// it can rather than wait for it (see PluginController::Prepare).
    [[nodiscard]] virtual bool RunsPostedTasks() const
    {
        return true;
    }

    /// Whether Initialize() defers building the startup preset's DSP graph (NAM weights, IR
    /// convolution, hosted plugins) until the posted message-thread task runs, while keeping
    /// the working copy populated immediately so the UI can paint the full signal chain first.
    /// Defaults to !IsStandalone() so headless standalone tests still build synchronously; the
    /// JUCE standalone app opts in once it has a message loop.
    [[nodiscard]] virtual bool DeferStartupPresetBuild() const
    {
        return !IsStandalone();
    }

    // ── Platform paths ─────────────────────────────────────────────
    /// Root directory for user data (~/.guitarfx/ or platform equivalent).
    [[nodiscard]] virtual std::filesystem::path GetUserDataPath() const = 0;

    /// Root directory for bundled assets (factory presets, default IRs, etc.).
    [[nodiscard]] virtual std::filesystem::path GetBundledAssetsPath() const = 0;

    /// Whether a file is on a disk that can be taken away: a USB stick on a kiosk. The library
    /// keeps a copy of a file there, where it otherwise keeps the file's path. Any thread.
    [[nodiscard]] virtual bool IsOnRemovableDisk(const std::filesystem::path& /*path*/) const
    {
        return false;
    }

    // ── Audio context ──────────────────────────────────────────────
    [[nodiscard]] virtual double GetSampleRate() const = 0;
    [[nodiscard]] virtual int GetBlockSize() const = 0;

    // ── Host-specific features ─────────────────────────────────────
    /// True where HandleAudioDeviceRequest() does something: the standalone app, whose
    /// Settings panel then shows its own audio and MIDI device controls.
    [[nodiscard]] virtual bool SupportsAudioDeviceSettings() const
    {
        return false;
    }

    /// One request from those controls: the JSON text of an "audioDevice" message, whose
    /// "action" says what to do. The host answers with an "audioDeviceState" message.
    /// Message thread. See docs/user-interface.md for the actions.
    virtual void HandleAudioDeviceRequest(const std::string& /*requestJson*/)
    {
    }

    /// True where the host can build either editor, the WebView or the native UI, and picks one
    /// by kNativeEditorSettingKey. The theme flyout then shows the App UI choice between them (beta).
    [[nodiscard]] virtual bool SupportsNativeEditor() const
    {
        return false;
    }

    /// True where the host builds only the native UI, whatever kNativeEditorSettingKey says: on
    /// Linux always, and on Windows when it was installed that way or the web UI cannot run (no
    /// WebView2 runtime). The native UI then hides its way back to the web UI.
    [[nodiscard]] virtual bool NativeEditorOnly() const
    {
        return false;
    }

    /// True where the experimental Rust + Rune native editor DLL is supported and available.
    [[nodiscard]] virtual bool SupportsRuneNativeEditor() const
    {
        return false;
    }

    /// True where the host can show its editors in tabs, all open at once, when
    /// kCompareEditorsSettingKey is on: the desktop app, where it can build more than one.
    [[nodiscard]] virtual bool SupportsEditorComparison() const
    {
        return false;
    }

    /// Notify host that plugin state has changed (marks DAW project dirty).
    virtual void NotifyStateChanged()
    {
    }

    /// Message thread. A restore that PluginController::DeserializeState() returned from
    /// before applying it has now been applied. Tell the host whatever it would have been told
    /// when that call returned, such as that parameter values have changed.
    virtual void NotifyDeferredStateRestored()
    {
    }

    /// Notify the host that algorithmic latency has changed (e.g. after loading an IR).
    /// Implementations should call the host's latency-reporting API (e.g. setLatencySamples).
    virtual void NotifyLatencyChanged(int /*latencySamples*/)
    {
    }

    /// Message thread: the audio device's input plus output latency in samples, as the driver reports
    /// it. A note played along with the output reaches the input this much later, which the looper
    /// takes off. 0 in a plugin, where the host compensates.
    [[nodiscard]] virtual int GetDeviceLatencySamples() const
    {
        return 0;
    }

    /// Get the DAW/host tempo in BPM, if available.
    [[nodiscard]] virtual double GetHostTempo() const
    {
        return 120.0;
    }

    /// Check if DAW is currently playing.
    [[nodiscard]] virtual bool IsHostPlaying() const
    {
        return false;
    }

    /// True for standalone app builds; false for DAW plugin formats.
    [[nodiscard]] virtual bool IsStandalone() const
    {
        return false;
    }

    /// How many channels the input can supply and the output can reproduce.
    struct AudioChannelCounts
    {
        int inputs = 2;
        int outputs = 2;
    };

    /// The DAW's main bus layout, or for the standalone app the audio device's active
    /// channels. Read when the stream is prepared: whether the chains run in stereo is
    /// configuration, never measured from the audio.
    [[nodiscard]] virtual AudioChannelCounts GetAudioChannelCounts() const
    {
        return {};
    }

    /// Optional host-provided HTTP transport for engine services (e.g. JUCE URL on Linux when
    /// libcurl is not enabled). Returning nullptr lets services use net::MakePlatformTransport().
    [[nodiscard]] virtual std::shared_ptr<net::HttpTransport> MakeHttpTransport() const
    {
        return nullptr;
    }
};
} // namespace guitarfx
