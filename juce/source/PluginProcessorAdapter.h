#pragma once

/**
 * PluginProcessorAdapter — JUCE thin adapter.
 *
 * Implements IPluginHost and delegates all business logic to PluginController.
 * This replaces the original monolithic PluginProcessor class.
 */

#include <juce_audio_processors/juce_audio_processors.h>

#include "AndroidAudioThread.h"
#include "IPluginHost.h"
#include "PluginController.h"

// Defined by clap_juce_extensions, which the CLAP build links into the shared code (not on Android).
#ifdef HAS_CLAP_JUCE_EXTENSIONS
    #include <clap-juce-extensions/clap-juce-extensions.h>
#endif

#include <array>
#include <atomic>
#include <cstddef>
#include <filesystem>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <string>

namespace juce
{
class FileChooser;
}

class PluginProcessorAdapter : public juce::AudioProcessor,
                               public guitarfx::IPluginHost
#ifdef HAS_CLAP_JUCE_EXTENSIONS
    ,
                               public clap_juce_extensions::clap_juce_audio_processor_capabilities
#endif
{
  public:
    PluginProcessorAdapter();
    ~PluginProcessorAdapter() override;

    // ── juce::AudioProcessor overrides ─────────────────────────────
    using juce::AudioProcessor::processBlock;
    using juce::AudioProcessor::processBlockBypassed;

    void prepareToPlay(double sampleRate, int samplesPerBlock) override;
    void releaseResources() override;
    bool isBusesLayoutSupported(const BusesLayout& layouts) const override;
    void processBlock(juce::AudioBuffer<float>&, juce::MidiBuffer&) override;
    void processBlockBypassed(juce::AudioBuffer<float>&, juce::MidiBuffer&) override;

#ifdef HAS_CLAP_JUCE_EXTENSIONS
    // ── CLAP outbound events ───────────────────────────────────────
    /// The CLAP wrapper's own MIDI output forwards only two- and three-byte messages, so the
    /// controller-display SysEx would never reach the host without taking the queue over.
    bool supportsOutboundEvents() override
    {
        return true;
    }

    void addOutboundEventsToQueue(const clap_output_events* outEvents, const juce::MidiBuffer& midiBuffer,
                                  int sampleOffset) override;
#endif

    juce::AudioProcessorEditor* createEditor() override;
    bool hasEditor() const override;

    const juce::String getName() const override;
    bool acceptsMidi() const override;
    bool producesMidi() const override;
    bool isMidiEffect() const override;
    double getTailLengthSeconds() const override;

    int getNumPrograms() override;
    int getCurrentProgram() override;
    void setCurrentProgram(int index) override;
    const juce::String getProgramName(int index) override;
    void changeProgramName(int index, const juce::String& newName) override;

    // ── Automation parameters ──────────────────────────────────────
    /// A JUCE parameter backed by an automation slot.
    class AutomationSlotParameter;

    /// Get all automation slot parameter IDs (for DAW exposure).
    [[nodiscard]] std::vector<juce::String> getAutomationParameterIds() const;

    /// Build the full list of DAW-exposed parameter IDs (defaults + reserved custom).
    /// Called once in the constructor to register parameters with stable indices.
    void registerAutomationParameters();

    void getStateInformation(juce::MemoryBlock& destData) override;
    void setStateInformation(const void* data, int sizeInBytes) override;

    /// The host flips this around an offline bounce/freeze/export. Forwarded to the
    /// controller so NAM renders at full quality when there is no realtime deadline.
    void setNonRealtime(bool isNonRealtime) noexcept override;

    // ── IPluginHost implementation ─────────────────────────────────
    void SendMessageToUI(const std::string& jsonMessage) override;
    void BrowseFileAsync(guitarfx::BrowseFileType type, const std::string& title,
                         std::function<void(const guitarfx::BrowseFileResult&)> callback) override;
    void SaveFileAsync(guitarfx::BrowseFileType type, const std::string& title, const std::string& defaultName,
                       std::function<void(const guitarfx::BrowseFileResult&)> callback) override;
    void RunOnMainThread(std::function<void()> fn) override;
    [[nodiscard]] bool IsMessageThread() const override;
    [[nodiscard]] bool RunsPostedTasks() const override;
    [[nodiscard]] bool DeferStartupPresetBuild() const override;
    [[nodiscard]] std::filesystem::path GetUserDataPath() const override;
    [[nodiscard]] std::filesystem::path GetBundledAssetsPath() const override;
    [[nodiscard]] double GetSampleRate() const override;
    [[nodiscard]] int GetBlockSize() const override;
    [[nodiscard]] bool SupportsAudioDeviceSettings() const override;
    void HandleAudioDeviceRequest(const std::string& requestJson) override;
    [[nodiscard]] bool SupportsNativeEditor() const override;
    [[nodiscard]] bool NativeEditorOnly() const override;
    [[nodiscard]] bool SupportsEditorComparison() const override;
    void NotifyStateChanged() override;
    void NotifyDeferredStateRestored() override;
    void NotifyLatencyChanged(int latencySamples) override;
    [[nodiscard]] int GetDeviceLatencySamples() const override;
    [[nodiscard]] double GetHostTempo() const override;
    [[nodiscard]] bool IsHostPlaying() const override;
    [[nodiscard]] bool IsStandalone() const override;
    [[nodiscard]] AudioChannelCounts GetAudioChannelCounts() const override;
    [[nodiscard]] std::shared_ptr<guitarfx::net::HttpTransport> MakeHttpTransport() const override;

    // ── WebView bridge ─────────────────────────────────────────────
    /// Where the engine's messages for the UI go: one callback per editor that is open, named
    /// by `owner`. Usually that is one editor; the UI comparison (UiCompareEditor) has up to
    /// three, and each is sent every message. An empty callback removes the owner's.
    void setWebMessageCallback(const void* owner, std::function<void(const juce::String&)> callback);
    void handleWebMessage(const juce::String& message);
    void sendMessageToUI(const juce::String& message);

    // ── Standalone audio device settings ───────────────────────────
    /// Where "audioDevice" requests go. The standalone app's window installs this once the
    /// device manager exists and clears it before that goes away; plugin formats never do.
    /// Message thread only, like the requests.
    using AudioDeviceRequestHandler = std::function<void(const std::string& requestJson)>;
    void setAudioDeviceRequestHandler(AudioDeviceRequestHandler handler);
    /// The standalone's answer to GetDeviceLatencySamples(), set while it owns the device.
    using DeviceLatencyQuery = std::function<int()>;
    void setDeviceLatencyQuery(DeviceLatencyQuery query);

    // ── Standalone window chrome ───────────────────────────────────
    /// Where "setWindowChrome" messages go: the page's colours for the native title bar.
    /// The standalone app's window installs this; in a plugin the host owns the window and
    /// the message is dropped. Message thread only.
    using WindowChromeHandler = std::function<void(const juce::var& message)>;
    void setWindowChromeHandler(WindowChromeHandler handler);

    // ── Closing the standalone ─────────────────────────────────────
    /// Where "appClose" messages go: the UI's answer to "confirmAppClose", which the standalone's
    /// window sends when it is closed over unsaved changes. True once the app may close, false
    /// when the UI has the question on screen. Message thread only.
    using AppCloseHandler = std::function<void(bool close)>;
    void setAppCloseHandler(AppCloseHandler handler);

    // ── Editor switch (experimental) ───────────────────────────────
    enum class EditorKind
    {
        WebView,
        NanoQ,
        Rune,
        /// Every editor this build has, in tabs (UiCompareEditor): the debug setting
        /// guitarfx::kCompareEditorsSettingKey.
        Compare,
    };

    /// True when the next editor should be the native UI: built in (SupportsNativeEditor), and
    /// either the only one this copy may use (NativeEditorOnly), chosen under App UI
    /// (guitarfx::kNativeEditorSettingKey), or, with nothing chosen, the default because Rune can
    /// run here. Message thread.
    [[nodiscard]] bool wantsNativeEditor() const;
    [[nodiscard]] bool wantsRuneNativeEditor() const;
    /// True when the next editor should be the UI comparison: supported here
    /// (SupportsEditorComparison) and switched on in Settings. Message thread.
    [[nodiscard]] bool wantsEditorComparison() const;
    /// The editor to build next: Compare when wantsEditorComparison(), else chosenSingleEditorKind().
    [[nodiscard]] EditorKind desiredEditorKind() const;
    /// The one editor the App UI choice asks for, never Compare: what is built without the
    /// comparison, and the comparison's first tab.
    [[nodiscard]] EditorKind chosenSingleEditorKind() const;

    /// The standalone's command line (--native-ui, --web-ui): the editor to choose before the
    /// first one is built. The first createEditor stores it as the setting, as Settings would,
    /// so it lasts. Call before the plugin holder exists. Not called on Linux, which builds
    /// only the native UI (NativeEditorOnly).
    static void setLaunchEditorChoice(std::optional<bool> nativeEditor);
    /// Desired initial editor size supplied by the standalone MainWindow from its saved
    /// window state, so editors open at the final window size without an immediate resize
    /// (and GPU swapchain rebuild for Rune) right after construction.
    void setPreferredInitialEditorSize(int width, int height);
    [[nodiscard]] std::optional<juce::Point<int>> preferredInitialEditorSize() const;

    /// Expected editor kind at launch before the controller has read settings (for
    /// LaunchCurtain warmup: WebView2 process boot vs Rune DLL/GPU prewarm).
    [[nodiscard]] static EditorKind expectsEditorKindAtLaunch(EditorKind lastShownEditor);
    /// Called after either UI changes guitarfx::kNativeEditorSettingKey. The standalone app's
    /// window installs this to swap its editor in place; in a plugin nothing is installed, and
    /// the host's next editor follows the setting. Message thread only; the handler must not
    /// delete the editor synchronously, as the change arrives from inside that editor.
    using EditorSwitchHandler = std::function<void()>;
    void setEditorSwitchHandler(EditorSwitchHandler handler);
    /// desiredEditorKind() may have changed: the standalone's window swaps its editor if so.
    void editorChoiceChanged();

    // ── Accessors ──────────────────────────────────────────────────
    [[nodiscard]] guitarfx::PluginController& getController()
    {
        return mController;
    }

  private:
    [[nodiscard]] std::filesystem::path locateAssetsRoot() const;
    /// wantsNativeEditor() for the first editor, counting the command line's choice that
    /// createEditor has not stored yet. After the controller has read the settings.
    [[nodiscard]] bool firstEditorIsNative() const;
    void ensureStandaloneProtocolHandlerRegistration();
    /// `mayBlock` false on the audio thread: see PluginController::ApplyAutomationFromDAW.
    void applyPendingDAWParamChanges(bool mayBlock);
    /// After a restore has been applied: tells the host that the parameters it reads back
    /// may have changed.
    void notifyHostOfRestoredState();

    // ── State ──────────────────────────────────────────────────────
    guitarfx::PluginController mController;

    // Replaced whole when an editor comes or goes, so sending a message copies a pointer.
    using WebMessageCallback = std::function<void(const juce::String&)>;
    using WebMessageCallbacks = std::vector<std::pair<const void*, WebMessageCallback>>;
    std::shared_ptr<const WebMessageCallbacks> mWebMessageCallbacks;
    std::mutex mWebMessageMutex;

    AudioDeviceRequestHandler mAudioDeviceRequestHandler;
    DeviceLatencyQuery mDeviceLatencyQuery;
    WindowChromeHandler mWindowChromeHandler;
    AppCloseHandler mAppCloseHandler;
    EditorSwitchHandler mEditorSwitchHandler;

    std::filesystem::path mAssetRoot;
    std::optional<juce::Point<int>> mPreferredInitialEditorSize;
    std::unique_ptr<juce::FileChooser> mFileChooser;
    bool mStandaloneProtocolRegistrationAttempted = false;

    // Pending DAW parameter changes, drained under the DSP lock by processBlock, or by
    // releaseResources for a block that is not coming. Each entry: (parameter index,
    // normalized 0..1), an index into mSlotIdsByParameter, so queuing one allocates nothing.
    // The queue is reserved up front and cleared in place, never swapped out, so the audio
    // thread neither grows nor frees it in the usual case.
    std::mutex mPendingDAWParamMutex;
    std::vector<std::pair<int, float>> mPendingDAWParamChanges;
    std::vector<std::string> mSlotIdsByParameter; ///< fixed once the parameters are registered

    // True from prepareToPlay to releaseResources. Only then does anything drain the
    // queue above, so only then does AutomationSlotParameter::setValue use it.
    std::atomic<bool> mAudioActive{false};

#if JUCE_ANDROID
    // Keeps the callback off a phone's little cores (AndroidAudioThread.h).
    soundshed::android_audio::AudioThreadPlacement mAudioThreadPlacement;
#endif

#ifdef HAS_CLAP_JUCE_EXTENSIONS
    // A CLAP SysEx event points at its bytes, and the host reads them after process()
    // returns, by which time the MidiBuffer has been reused for the next slice of the
    // block. They are copied here instead; the arena starts over with each process() call.
    // Audio thread only.
    std::array<juce::uint8, 512> mClapSysExArena{};
    std::size_t mClapSysExArenaUsed = 0;
#endif

    // Tells the host of DAW parameters the plugin itself moved (its UI, MIDI, a scene picked; see
    // AutomationSlotTable::TakeDawParametersChangedByPlugin), each inside a change gesture that
    // stays open until the parameter has been still for kPluginEditGestureIdleMs, which is how a
    // host's Touch and Latch automation modes know a hand is on it. Message thread, off the
    // drain timer below.
    void reportPluginParameterEdits();
    static constexpr double kPluginEditGestureIdleMs = 300.0;
    // Per parameter, sized by registerAutomationParameters; message thread.
    std::vector<double> mPluginEditLastMs;
    std::vector<bool> mPluginEditGestureOpen;

    // Applies the setlist steps, bank changes and scene switches that MIDI and DAW automation
    // park for the message thread, and folds the node changes they made into the working copy.
    // The editor's idle loop does too, but it only runs while the editor is open. Last, so it is
    // stopped before anything its callback uses is destroyed.
    static constexpr int kControlSurfaceDrainHz = 30;
    juce::TimedCallback mControlSurfaceDrain{[this] {
        mController.DrainControlSurfaceRequests();
        reportPluginParameterEdits();
    }};

    // What the play head said on the last block. It may only be asked on the audio thread, and
    // the controller asks for tempo and transport from the message thread.
    std::atomic<double> mHostTempoBpm{0.0};
    std::atomic<bool> mHostPlaying{false};

    // Delays a bypassed block by the latency the host is compensating for, so bypass does not
    // put this track early by that much. Sized in prepareToPlay; audio thread otherwise.
    juce::AudioBuffer<float> mBypassDelay;
    int mBypassDelayWritePos = 0;
    bool mBypassDelayPrimed = false;

    // For tasks posted to the message thread, which can run after this instance is gone.
    JUCE_DECLARE_WEAK_REFERENCEABLE(PluginProcessorAdapter)
    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(PluginProcessorAdapter)
};
