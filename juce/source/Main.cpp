#include "JucePathConversion.h"
#include "LaunchCurtain.h"
#include "PluginProcessorAdapter.h"
#include "ProductInfo.h"
#include "ProfileFolder.h"
#include "StandaloneAudioSettings.h"
#include "WindowChrome.h"
#include "editor/SoundshedEditorBase.h"
#include <juce_audio_devices/juce_audio_devices.h>
#include <juce_audio_processors/juce_audio_processors.h>
#include <juce_audio_utils/juce_audio_utils.h>
#include <juce_audio_plugin_client/Standalone/juce_StandaloneFilterWindow.h>
#include <juce_gui_basics/juce_gui_basics.h>

#if JUCE_ANDROID
    #include "AndroidUsbAudioPath.h"

    #include <sys/system_properties.h>

    #include <optional>
#endif

#if JUCE_MAC
    #include "MacQuitReason.h"
#endif

//==============================================================================
namespace
{
juce::String extractToneSharingDeepLinkQuery(juce::String commandLine)
{
    auto normalized = juce::URL::removeEscapeChars(commandLine.unquoted().trim());

    auto extractValue = [&normalized](const juce::String& key) -> juce::String {
        const auto marker = key + "=";
        const auto index = normalized.indexOfIgnoreCase(marker);

        if (index < 0)
        {
            return {};
        }

        auto value = normalized.substring(index + marker.length());
        const auto ampPos = value.indexOfChar('&');

        if (ampPos >= 0)
        {
            value = value.substring(0, ampPos);
        }

        const auto spacePos = value.indexOfChar(' ');

        if (spacePos >= 0)
        {
            value = value.substring(0, spacePos);
        }

        const auto quotePos = value.indexOfChar('\"');

        if (quotePos >= 0)
        {
            value = value.substring(0, quotePos);
        }

        const auto hashPos = value.indexOfChar('#');

        if (hashPos >= 0)
        {
            value = value.substring(0, hashPos);
        }

        return value.trim();
    };

    const auto itemId = extractValue("itemId");
    const auto packId = extractValue("packId");

    juce::String sanitized;

    if (itemId.isNotEmpty())
    {
        sanitized << "itemId=" << itemId;
    }

    if (packId.isNotEmpty())
    {
        if (sanitized.isNotEmpty())
        {
            sanitized << "&";
        }

        sanitized << "packId=" << packId;
    }

    return sanitized;
}
} // namespace

#if JUCE_ANDROID
//==============================================================================
// Audio buffer-size control (Android only).
//
// JUCE picks the Android buffer size in
// AndroidHighPerformanceAudioHelpers::getDefaultBufferSize(), which asks for 40ms
// of buffering on a "low latency" device. With the 96-frame native burst of
// typical hardware that is 1920 frames: twenty bursts, and 40ms of latency
// before the input and output paths are even counted. Fine for a media app,
// hopeless for an amp sim.
//
// Two things to know about what the number means on this platform:
//
//  * It is the output stream's buffering depth, not the callback block. JUCE's
//    Oboe device never sets frames-per-callback, so AAudio calls back one
//    hardware burst at a time whatever is requested here. Raising the value
//    adds jitter margin; it never gives the DSP a bigger block.
//
//  * Two bursts is Oboe's own recommendation for a low-latency stream: one
//    playing, one being filled. Fewer invites underruns; more is latency.
//
// The value reaches the device two ways. As the holder's preferred setup, the
// default applies to any open that has no saved setup to restore, which
// includes the first run: there the open waits for the microphone permission
// and happens long after MainWindow has been constructed. A saved setup wins
// over the default from then on. Settings > Audio Device writes one as soon as
// anything changes there, so a size chosen in the app sticks across launches.
//
// The property is different: while it is set it is enforced whenever a device
// is open, saved setup or not, which is what makes tuning without a rebuild
// possible. Clear it to hand control back to the settings.
//
//     adb shell setprop debug.soundshed.audio.buffer 384
//     adb shell am force-stop com.soundshed.guitar   (then relaunch)
//     adb shell setprop debug.soundshed.audio.buffer '""'   (clear it again)
//
// Set it to 0 to keep JUCE's default.
namespace
{
constexpr const char* kBufferSizeProperty = "debug.soundshed.audio.buffer";

// Two native bursts, see above.
constexpr int kDefaultAndroidBufferFrames = 192;

// The tuning property, or nothing if it is not set.
std::optional<int> readRequestedBufferFrames()
{
    char value[PROP_VALUE_MAX] = {};

    if (__system_property_get(kBufferSizeProperty, value) > 0)
    {
        const auto parsed = juce::String(value).trim().getIntValue();

        if (parsed >= 0)
        {
            return parsed;
        }
    }

    return std::nullopt;
}

// Enforces the tuning property, if set, on the open device.
void applyAndroidBufferSize(juce::StandalonePluginHolder& holder)
{
    // Only the property is enforced. Without it the device keeps whatever
    // it opened with: the default from the preferred setup, or a saved
    // setup, which is how a size chosen in Settings > Audio Device is
    // left alone rather than snapped back on the next change message.
    const auto requested = readRequestedBufferFrames();

    if (!requested.has_value() || *requested <= 0)
    {
        return;
    }

    // Nothing to do until a device exists. On a first run the open is
    // deferred behind the microphone permission, and that open takes its
    // buffer size from the preferred setup handed to the holder instead.
    // Applying an override here would only discard an empty setup.
    if (holder.deviceManager.getCurrentAudioDevice() == nullptr)
    {
        return;
    }

    auto setup = holder.deviceManager.getAudioDeviceSetup();

    if (setup.bufferSize == *requested)
    {
        return;
    }

    juce::Logger::writeToLog("[audio] requesting buffer size " + juce::String(*requested) + " (was " +
                             juce::String(setup.bufferSize) + ")");

    setup.bufferSize = *requested;

    if (const auto error = holder.deviceManager.setAudioDeviceSetup(setup, true); error.isNotEmpty())
    {
        juce::Logger::writeToLog("[audio] buffer size request failed: " + error);
    }
}
} // namespace
#endif

#if JUCE_IOS
namespace
{
// The default buffer size on iOS; see createPluginHolder(). An iOS 12 (legacy) build runs on
// A7 and A8 devices, two cores and far slower ones: on an iPad mini 2 at 48 kHz, 64 frames
// glitched with the load readout well short of full, and 256 (5.3 ms) played much better.
    #if defined(__ENVIRONMENT_IPHONE_OS_VERSION_MIN_REQUIRED__) &&                                                     \
        __ENVIRONMENT_IPHONE_OS_VERSION_MIN_REQUIRED__ < 130000
constexpr int kDefaultIosBufferFrames = 256;
    #else
constexpr int kDefaultIosBufferFrames = 128;
    #endif
} // namespace
#endif

//==============================================================================
class MainWindow : public juce::DocumentWindow
#if JUCE_ANDROID
    ,
                   private juce::ChangeListener
#endif
{
  public:
    MainWindow(const juce::String& appName, std::unique_ptr<juce::StandalonePluginHolder> pluginHolderIn
#if !SOUNDSHED_MOBILE
               ,
               std::unique_ptr<LaunchCurtain> launchCurtain
#endif
               )
        : DocumentWindow(appName,
                         juce::Desktop::getInstance().getDefaultLookAndFeel().findColour(
                             juce::ResizableWindow::backgroundColourId),
                         juce::DocumentWindow::allButtons),
          mPluginHolder(std::move(pluginHolderIn)), mAppName(appName)
    {
#if !SOUNDSHED_MOBILE
        // Already on screen, put up by the app before the plugin holder (see LaunchCurtain
        // for why covering MainWindow cannot wait until after the editor exists).
        const auto state = loadWindowState();
        mLaunchCurtain = std::move(launchCurtain);

        if (mLaunchCurtain != nullptr)
        {
            mLaunchCurtain->onTimedOut = [this] { dismissLaunchCurtain(); };
            mLaunchCurtain->coverMainWindow();
        }

#endif

        // On Android and iOS this also matters for layout, not just looks: it is
        // what stops ResizableWindow reserving a border and insetting the content
        // by a pixel. Mobile peers have no decoration to draw anyway.
        setUsingNativeTitleBar(true);

#if SOUNDSHED_MOBILE
        // There is no window manager to negotiate with — the activity (or the iOS
        // scene) owns the screen, and the window fills it.
        setResizable(false, false);
#else
        setResizable(true, true);
        setResizeLimits(minWindowWidth, minWindowHeight, maxWindowSize, maxWindowSize);
#endif

        // The audio and MIDI device controls in the Settings panel. They stand in for
        // JUCE's own dialog, which on Android and iOS cannot share the screen with the WebView.
        // Before the editor: the native UI reads its first state while it is being created, and
        // that state says whether there are device settings to ask for.
        if (auto* adapter = getAdapter())
        {
            mAudioSettings = std::make_unique<StandaloneAudioSettings>(
                *mPluginHolder, [adapter](const juce::String& json) { adapter->SendMessageToUI(json.toStdString()); });

            adapter->setAudioDeviceRequestHandler([this](const std::string& requestJson) {
                if (mAudioSettings != nullptr)
                {
                    mAudioSettings->handleRequest(requestJson);
                }
            });

            adapter->setDeviceLatencyQuery(
                [this] { return mAudioSettings != nullptr ? mAudioSettings->deviceLatencySamples() : 0; });
        }

        if (auto* processor = mPluginHolder != nullptr ? mPluginHolder->processor.get() : nullptr)
        {
#if !SOUNDSHED_MOBILE

            // Give the editor the standalone window's saved size upfront so Rune and WebView
            // create their surface/layout once at the final dimensions instead of starting at
            // the default 1280x800 and resizing right after centreWithSize().
            if (auto* adapter = getAdapter())
            {
                auto targetW = state.width;
                auto targetH = state.height;

                if (state.maximized || hasCommandLineFlag("--fullscreen"))
                {
                    if (auto* primary = juce::Desktop::getInstance().getDisplays().getPrimaryDisplay())
                    {
                        const auto userBounds = primary->userBounds.toNearestInt();
                        targetW = userBounds.getWidth();
                        targetH = userBounds.getHeight();
                    }
                }

                adapter->setPreferredInitialEditorSize(targetW, targetH);
            }

#endif
            auto* editor =
                processor->hasEditor()
                    ? processor->createEditorAndMakeActive()
                    : static_cast<juce::AudioProcessorEditor*>(new juce::GenericAudioProcessorEditor(*processor));

            if (auto* adapter = getAdapter())
            {
                mShownEditor = adapter->desiredEditorKind();
            }

            updateTitle();

            if (editor != nullptr)
            {
                setContentOwned(editor, true);
#if !SOUNDSHED_MOBILE
                setResizable(editor->isResizable(), true);

                if (auto* soundshedEditor = dynamic_cast<soundshed::editor::SoundshedEditorBase*>(editor))
                {
                    soundshedEditor->whenReadyToShow([this] { dismissLaunchCurtain(); });
                }
                else
                {
                    // A plain GenericAudioProcessorEditor (processor->hasEditor() was
                    // false): nothing async to wait for, so nothing will ever call
                    // notifyReadyToShow() for it.
                    dismissLaunchCurtain();
                }

#endif
            }

#if !SOUNDSHED_MOBILE
            else
            {
                dismissLaunchCurtain();
            }
#endif
        }

#if !SOUNDSHED_MOBILE
        else
        {
            dismissLaunchCurtain();
        }
#endif

#if !SOUNDSHED_MOBILE
        centreWithSize(state.width, state.height);

        if (state.maximized || hasCommandLineFlag("--fullscreen"))
        {
            setFullScreen(true);
        }

        // For a dedicated device (a small board with a touch screen): no title bar, no
        // desktop, just the app.
        if (hasCommandLineFlag("--kiosk"))
        {
            juce::Desktop::getInstance().setKioskModeComponent(this, false);
        }

#endif

        mPluginHolder->startPlaying();

        if (auto* adapter = getAdapter())
        {
#if !SOUNDSHED_MOBILE
            // The page sends its header colours whenever the theme changes, and is told
            // whether the caption took them, so it can drop the title it would repeat.
            // Answered even when nothing changed: a reloaded page sends the same colours.
            adapter->setWindowChromeHandler([this, adapter](const juce::var& message) {
                if (const auto colours = soundshed::WindowChromeColours::fromVar(message))
                {
                    setWindowChrome(*colours);
                }

                adapter->SendMessageToUI(mCustomCaption ? R"({"type":"windowChromeState","customCaption":true})"
                                                        : R"({"type":"windowChromeState","customCaption":false})");
            });

            // Later, not now: closing destroys the editor this is called from.
            adapter->setAppCloseHandler([safe = juce::Component::SafePointer<MainWindow>(this)](bool close) {
                juce::MessageManager::callAsync([safe, close] {
                    if (safe == nullptr)
                    {
                        return;
                    }

                    safe->mCloseAsk = 0;

                    if (close)
                    {
                        safe->closeNow();
                    }
                });
            });

            // The theme flyout's App UI choice between the WebView and the native UI: the
            // editor is swapped in place, no relaunch. Later, not now: the change arrives from
            // inside the editor being replaced.
            adapter->setEditorSwitchHandler([safe = juce::Component::SafePointer<MainWindow>(this)] {
                juce::MessageManager::callAsync([safe] {
                    if (safe != nullptr)
                    {
                        safe->switchEditorIfChosen();
                    }
                });
            });
#endif
        }

#if JUCE_ANDROID
        // The tuning override hangs off the device manager's change
        // notifications so it covers every open: the one the holder's
        // constructor already did, the deferred first-run open behind the
        // microphone permission, and any later reopen.
        mPluginHolder->deviceManager.addChangeListener(this);
        applyAndroidBufferSize(*mPluginHolder);

        // A USB interface that AAudio's MMAP path mangles came or went (AndroidUsbAudioPath):
        // reopen the device so its streams take the path now allowed. If it was ruled out
        // before this window existed, a device the holder already opened is reopened now.
        soundshed::android_audio::SetUsbAudioPathHandler([safe = juce::Component::SafePointer<MainWindow>(this)] {
            juce::MessageManager::callAsync([safe] {
                if (safe != nullptr)
                {
                    safe->reopenAudioDevice();
                }
            });
        });

        if (!soundshed::android_audio::UsbMMapAllowed())
        {
            reopenAudioDevice();
        }

#endif

#if !SOUNDSHED_MOBILE

        // Last run's theme colours, so the title bar matches from the first frame rather
        // than switching once the page has loaded and sent them again. Last of the window
        // set-up: setUsingNativeTitleBar() and each setResizable() that changes the style
        // make a new native peer, which starts with the system's colours.
        if (state.chrome.has_value())
        {
            setWindowChrome(*state.chrome);
        }

#endif

        setVisible(true);

#if JUCE_ANDROID
        // Fill the display, ignoring any persisted desktop geometry — but only
        // now, after setVisible() has put the window on the desktop.
        //
        // Order matters. The editor hosts the WebView through JUCE's
        // AndroidViewComponent, which positions a real android.webkit.WebView
        // from the JUCE component's screen bounds, and it can only do that once
        // the component has a peer. Size the window before it is visible and the
        // native view stays 1x1 in the corner: the window never changes size
        // afterwards, so resized() never fires again to correct it, and the app
        // comes up blank with a perfectly healthy page inside a one-pixel view.
        //
        // Note this deliberately does not call setFullScreen(). On Android that
        // collapses the window to 0x0 — the peer already covers the activity, so
        // there is no separate full-screen state to ask for.
        setBounds(juce::Desktop::getInstance().getDisplays().getPrimaryDisplay()->userBounds.toNearestInt());
#elif JUCE_IOS
        // The opposite of Android: on iOS full screen is exactly what is wanted. The peer
        // takes the display's user area (the screen less the safe-area insets, so the UI
        // stays clear of the camera housing and the home indicator) and takes it again
        // whenever the display changes, which is what a rotation looks like from here.
        // It is what JUCE's own StandaloneFilterWindow does on iOS.
        //
        // Soundshed Guitar also hides the status bar, which on an iPad otherwise draws its
        // clock and battery over the header's title and settings button. The Info.plist's
        // UIStatusBarHidden cannot do it: JUCE turns on view-controller-based status bar
        // appearance, and its view controller hides the bar only for the kiosk component.
        // On iOS, kiosk mode is exactly that plus setFullScreen (true).
        juce::Desktop::getInstance().setKioskModeComponent(this, false);
#endif
    }

    ~MainWindow() override
    {
        if (auto* adapter = getAdapter())
        {
            adapter->setAudioDeviceRequestHandler(nullptr);
            adapter->setDeviceLatencyQuery(nullptr);
            adapter->setWindowChromeHandler(nullptr);
            adapter->setAppCloseHandler(nullptr);
            adapter->setEditorSwitchHandler(nullptr);
        }

        mAudioSettings = nullptr;

        // JUCE asserts if a kiosk component leaves the desktop still in kiosk mode (iOS, or
        // --kiosk on a desktop).
        if (juce::Desktop::getInstance().getKioskModeComponent() == this)
        {
            juce::Desktop::getInstance().setKioskModeComponent(nullptr, false);
        }

#if JUCE_ANDROID
        soundshed::android_audio::SetUsbAudioPathHandler({});

        if (mPluginHolder != nullptr)
        {
            mPluginHolder->deviceManager.removeChangeListener(this);
        }

#endif

        saveWindowState();

        if (auto* editor = dynamic_cast<juce::AudioProcessorEditor*>(getContentComponent()))
        {
            if (auto* processor = mPluginHolder != nullptr ? mPluginHolder->processor.get() : nullptr)
            {
                processor->editorBeingDeleted(editor);
            }
        }

        clearContentComponent();

        if (mPluginHolder != nullptr)
        {
            mPluginHolder->stopPlaying();
        }
    }

    void resized() override
    {
        juce::DocumentWindow::resized();

        if (!isFullScreen())
        {
            mLastNonMaximizedBounds = getBounds();
        }
    }

#if JUCE_ANDROID
    // A rotation. JUCE refreshes its display list when the window's insets change and then
    // tells each peer the screen changed, which arrives here. The window is not full screen
    // as JUCE counts it (see the constructor), so ResizableWindow leaves its size alone and
    // the UI would keep the old orientation's size; follow the display instead.
    void parentSizeChanged() override
    {
        juce::DocumentWindow::parentSizeChanged();

        if (const auto* display = juce::Desktop::getInstance().getDisplays().getPrimaryDisplay())
        {
            const auto userBounds = display->userBounds.toNearestInt();

            if (isVisible() && getBounds() != userBounds)
            {
                setBounds(userBounds);
            }
        }
    }
#endif

    void closeButtonPressed() override
    {
        if (!askAboutUnsavedChanges())
        {
            closeNow();
        }
    }

    // Has the UI ask to save changed presets, and answers whether it was asked to. It says at once that
    // it is asking ("appClose"), so a UI that is not there or hangs only delays closing. Only for the
    // user closing the window or quitting: nothing may hold up the system shutting down.
    bool askAboutUnsavedChanges()
    {
        if (mClosing)
        {
            return false;
        }

        auto* adapter = getAdapter();

        if (adapter == nullptr || getContentComponent() == nullptr || !adapter->getController().HasUnsavedRigs())
        {
            return false;
        }

        static int asks = 0;
        const int ask = ++asks;
        mCloseAsk = ask;
#if !SOUNDSHED_MOBILE

        // The question is in the window, which can be closed from the taskbar or the Dock unseen.
        if (isMinimised())
        {
            setMinimised(false);
        }

        toFront(true);
#endif
        adapter->SendMessageToUI(R"({"type":"confirmAppClose"})");

        constexpr int kLongestSilenceMs = 2000;
        juce::Timer::callAfterDelay(kLongestSilenceMs, [safe = juce::Component::SafePointer<MainWindow>(this), ask] {
            if (safe != nullptr && safe->mCloseAsk == ask)
            {
                safe->closeNow();
            }
        });
        return true;
    }

    // Closing for certain, so nothing asks again.
    void setClosing()
    {
        mClosing = true;
    }

    void closeNow()
    {
        setClosing();
        saveWindowState();

        if (mPluginHolder != nullptr)
        {
            mPluginHolder->savePluginState();
        }

        juce::JUCEApplication::getInstance()->systemRequestedQuit();
    }

    juce::StandalonePluginHolder* getPluginHolder() const noexcept
    {
        return mPluginHolder.get();
    }

  private:
#if JUCE_ANDROID
    // Closes and reopens the open device as it was set up, so its streams are opened again under
    // AAudio's current MMAP policy.
    void reopenAudioDevice()
    {
        if (mPluginHolder == nullptr || mPluginHolder->deviceManager.getCurrentAudioDevice() == nullptr)
        {
            return;
        }

        juce::Logger::writeToLog(juce::String("[audio] reopening the device: USB MMAP path ") +
                                 (soundshed::android_audio::UsbMMapAllowed() ? "allowed" : "off"));
        mPluginHolder->deviceManager.closeAudioDevice();
        mPluginHolder->deviceManager.restartLastAudioDevice();
    }

    void changeListenerCallback(juce::ChangeBroadcaster*) override
    {
        // Also fires for MIDI device changes and for the open that happened
        // before this window existed. Without the tuning property set this
        // does nothing, and with it applying the same size again is a no-op.
        if (mPluginHolder != nullptr)
        {
            applyAndroidBufferSize(*mPluginHolder);
        }
    }
#endif

    // The product's own limits (ProductInfo.h).
    static constexpr int minWindowWidth = soundshed::product::minEditorWidth;
    static constexpr int minWindowHeight = soundshed::product::minEditorHeight;
    static constexpr int maxWindowSize = 8192;

    struct WindowState
    {
        int width = soundshed::product::defaultWindowWidth;
        int height = soundshed::product::defaultWindowHeight;
        bool maximized = false;
        // The editor shown when the window last closed: the launch's guess at the next one,
        // made before the controller has read the setting (launchWarmupKind).
        PluginProcessorAdapter::EditorKind editorKind = PluginProcessorAdapter::EditorKind::Rune;
        std::optional<soundshed::WindowChromeColours> chrome;
    };

    static bool hasCommandLineFlag(const juce::String& flag)
    {
        return juce::JUCEApplicationBase::getCommandLineParameterArray().contains(flag);
    }

  public:
#if !SOUNDSHED_MOBILE
    // Mirrors the centreWithSize()/setFullScreen() pair in the constructor, which only runs
    // once this window has an editor sized to show - too late for the curtain, which needs
    // to be up before that work (and the flicker it causes) even starts.
    static juce::Rectangle<int> launchCurtainBounds()
    {
        const auto state = loadWindowState();
        auto* primary = juce::Desktop::getInstance().getDisplays().getPrimaryDisplay();

        if (primary == nullptr)
        {
            return {state.width, state.height};
        }

        const auto userBounds = primary->userBounds.toNearestInt();

        if (state.maximized || hasCommandLineFlag("--fullscreen"))
        {
            return userBounds;
        }

        return juce::Rectangle<int>(state.width, state.height).withCentre(userBounds.getCentre());
    }

    // Which editor warmup the curtain should run in parallel with engine + audio device init:
    // WebView2 browser process for WebView, or Rune DLL + GPU device prewarm for Rune.
    // If the guess is wrong either way, the launch just takes a little longer.
    static LaunchCurtain::Warmup launchWarmupKind()
    {
        switch (PluginProcessorAdapter::expectsEditorKindAtLaunch(loadWindowState().editorKind))
        {
        case PluginProcessorAdapter::EditorKind::Rune:
            return LaunchCurtain::Warmup::Rune;
        case PluginProcessorAdapter::EditorKind::NanoQ:
            return LaunchCurtain::Warmup::None;
        case PluginProcessorAdapter::EditorKind::WebView:
        default:
            return LaunchCurtain::Warmup::WebView;
        }
    }
#endif

  private:
#if !SOUNDSHED_MOBILE
    void dismissLaunchCurtain()
    {
        if (mLaunchCurtain == nullptr)
        {
            return;
        }

        mLaunchCurtain->dismiss([safeThis = juce::Component::SafePointer<MainWindow>(this)] {
            if (safeThis != nullptr)
            {
                safeThis->mLaunchCurtain = nullptr;
            }
        });
    }
#endif

    PluginProcessorAdapter* getAdapter() const
    {
        return dynamic_cast<PluginProcessorAdapter*>(mPluginHolder != nullptr ? mPluginHolder->processor.get()
                                                                              : nullptr);
    }

    // The window says when it is not the default UI.
    void updateTitle()
    {
        switch (mShownEditor)
        {
        case PluginProcessorAdapter::EditorKind::Rune:
            setName(mAppName);
            break;
        case PluginProcessorAdapter::EditorKind::NanoQ:
            setName(mAppName + " (Nano Q UI)");
            break;
        case PluginProcessorAdapter::EditorKind::Compare:
            setName(mAppName + " (UI comparison)");
            break;
        case PluginProcessorAdapter::EditorKind::WebView:
        default:
            setName(mAppName + " (Standard UI)");
            break;
        }
    }

#if !SOUNDSHED_MOBILE
    /// Replaces the editor with the other one when the theme flyout or Settings has just chosen it
    /// (WebView, Nano Q, Rune, or all of them in tabs), keeping the window where and as big as it is. The
    /// engine and JUCE audio carry on uninterrupted.
    void switchEditorIfChosen()
    {
        auto* processor = mPluginHolder != nullptr ? mPluginHolder->processor.get() : nullptr;
        auto* adapter = getAdapter();

        if (processor == nullptr || adapter == nullptr || adapter->desiredEditorKind() == mShownEditor)
        {
            return;
        }

        const bool wasFullScreen = isFullScreen();
        const auto bounds = getBounds();

        if (auto* old = dynamic_cast<juce::AudioProcessorEditor*>(getContentComponent()))
        {
            processor->editorBeingDeleted(old);
        }

        clearContentComponent();

        mShownEditor = adapter->desiredEditorKind();
        updateTitle();

        if (auto* editor = processor->createEditorAndMakeActive())
        {
            setContentOwned(editor, true);
            setResizable(editor->isResizable(), true);
        }

        // setContentOwned() sized the window to the new editor; put it back.
        if (wasFullScreen)
        {
            setFullScreen(true);
        }
        else
        {
            setBounds(bounds);
        }
    }
#endif

    // The profile folder is the adapter's user data path (PluginProcessorAdapter::GetUserDataPath),
    // read here directly so the curtain can be sized before the adapter exists.
    static juce::File getWindowStateFile()
    {
        return soundshed::profileFolder()
            .getChildFile("data")
            .getChildFile("v1")
            .getChildFile("settings")
            .getChildFile("ui")
            .getChildFile(soundshed::product::windowStateFileName);
    }

    static WindowState loadWindowState()
    {
        WindowState state;

        const auto file = getWindowStateFile();

        if (file.existsAsFile())
        {
            const auto parsed = juce::JSON::parse(file.loadFileAsString());

            if (auto* obj = parsed.getDynamicObject(); obj != nullptr)
            {
                const auto widthId = juce::Identifier{"width"};
                const auto heightId = juce::Identifier{"height"};
                const auto maximizedId = juce::Identifier{"maximized"};

                if (obj->hasProperty(widthId))
                {
                    state.width = static_cast<int>(obj->getProperty(widthId));
                }

                if (obj->hasProperty(heightId))
                {
                    state.height = static_cast<int>(obj->getProperty(heightId));
                }

                if (obj->hasProperty(maximizedId))
                {
                    state.maximized = static_cast<bool>(obj->getProperty(maximizedId));
                }

                const auto savedKind = obj->getProperty("editorKind").toString();

                if (savedKind == "rune")
                {
                    state.editorKind = PluginProcessorAdapter::EditorKind::Rune;
                }
                else if (savedKind == "nanoq")
                {
                    state.editorKind = PluginProcessorAdapter::EditorKind::NanoQ;
                }
                else if (savedKind == "webview")
                {
                    state.editorKind = PluginProcessorAdapter::EditorKind::WebView;
                }
                else if (static_cast<bool>(obj->getProperty("nativeEditor")))
                {
                    state.editorKind = PluginProcessorAdapter::EditorKind::NanoQ;
                }

                state.chrome = soundshed::WindowChromeColours::fromVar(obj->getProperty("chrome"));
            }
        }

        // The window's own limits first, then the primary display's usable area last, so
        // the display always wins: on a screen smaller than the minimum (an 800x480 touch
        // panel, say) the window fits the screen rather than hanging off it.
        state.width = juce::jlimit(minWindowWidth, maxWindowSize, state.width);
        state.height = juce::jlimit(minWindowHeight, maxWindowSize, state.height);

        if (auto* primary = juce::Desktop::getInstance().getDisplays().getPrimaryDisplay())
        {
            const auto userBounds = primary->userBounds.toNearestInt();
            state.width = juce::jmin(state.width, userBounds.getWidth());
            state.height = juce::jmin(state.height, userBounds.getHeight());
        }

        return state;
    }

    void saveWindowState() const
    {
        const auto file = getWindowStateFile();

        if (file == juce::File{})
        {
            return;
        }

        file.getParentDirectory().createDirectory();

        juce::DynamicObject::Ptr state(new juce::DynamicObject());
        state->setProperty("width", mLastNonMaximizedBounds.getWidth());
        state->setProperty("height", mLastNonMaximizedBounds.getHeight());
        state->setProperty("maximized", isFullScreen());
        // The UI comparison opens on the editor the App UI choice asks for, so that is the one
        // the next launch should warm up for.
        auto launchEditor = mShownEditor;

        if (launchEditor == PluginProcessorAdapter::EditorKind::Compare)
        {
            auto* adapter = getAdapter();
            launchEditor =
                adapter != nullptr ? adapter->chosenSingleEditorKind() : PluginProcessorAdapter::EditorKind::WebView;
        }

        state->setProperty("nativeEditor", launchEditor != PluginProcessorAdapter::EditorKind::WebView);
        state->setProperty("editorKind",
                           launchEditor == PluginProcessorAdapter::EditorKind::Rune
                               ? "rune"
                               : (launchEditor == PluginProcessorAdapter::EditorKind::NanoQ ? "nanoq" : "webview"));

        if (mWindowChrome.has_value())
        {
            state->setProperty("chrome", mWindowChrome->toVar());
        }

        file.replaceWithText(juce::JSON::toString(juce::var(state)));
    }

    void setWindowChrome(const soundshed::WindowChromeColours& colours)
    {
        // The colours live on the native window, so a recreated peer (a style change, kiosk
        // mode) needs them again even when they are the same.
        auto* handle = getWindowHandle();

        if (mWindowChrome == colours && handle == mChromeWindowHandle)
        {
            return;
        }

        mWindowChrome = colours;
        mChromeWindowHandle = handle;
        mCustomCaption = soundshed::applyWindowChrome(*this, colours);
    }

    std::unique_ptr<juce::StandalonePluginHolder> mPluginHolder;

    // After the holder, so it goes first: it listens to the holder's device manager.
    std::unique_ptr<StandaloneAudioSettings> mAudioSettings;

#if !SOUNDSHED_MOBILE
    std::unique_ptr<LaunchCurtain> mLaunchCurtain;
#endif

    juce::Rectangle<int> mLastNonMaximizedBounds{0, 0, soundshed::product::defaultWindowWidth,
                                                 soundshed::product::defaultWindowHeight};

    // The close question the UI has not answered yet; 0 for none.
    int mCloseAsk = 0;
    bool mClosing = false;

    // What the title bar was last given (setWindowChrome), kept in the window state file.
    std::optional<soundshed::WindowChromeColours> mWindowChrome;
    void* mChromeWindowHandle = nullptr; // the native window they were applied to
    bool mCustomCaption = false;

    // Which editor is up: WebView, Nano Q, Rune, or all in tabs (switchEditorIfChosen).
    PluginProcessorAdapter::EditorKind mShownEditor = PluginProcessorAdapter::EditorKind::WebView;
    // The title without updateTitle's suffix.
    juce::String mAppName;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(MainWindow)
};

//==============================================================================
class SoundshedGuitarApplication : public juce::JUCEApplication
{
  public:
    SoundshedGuitarApplication()
    {
        // The audio device setup and the standalone's saved plugin state live here. Named for
        // the shared profile rather than the product, so both products open the same device
        // and come back to the same rig.
        juce::PropertiesFile::Options options;
        options.applicationName = soundshed::kProfileFolderName;
        options.filenameSuffix = ".settings";
        options.osxLibrarySubFolder = "Application Support";
#if JUCE_LINUX || JUCE_BSD
        options.folderName = "~/.config";
#else
        options.folderName = {};
#endif
        mAppProperties.setStorageParameters(options);
    }

    const juce::String getApplicationName() override
    {
        return PRODUCT_NAME_WITHOUT_VERSION;
    }

    const juce::String getApplicationVersion() override
    {
        return JucePlugin_VersionString;
    }

    bool moreThanOneInstanceAllowed() override
    {
        return false;
    }

    void initialise(const juce::String&) override
    {
        if (juce::Desktop::getInstance().getDisplays().displays.isEmpty())
        {
            jassertfalse;
            return;
        }

#if !SOUNDSHED_MOBILE
        mStandaloneLock = std::make_unique<juce::InterProcessLock>(soundshed::product::standaloneLockName);

        if (!mStandaloneLock->enter(0))
        {
            // Not systemRequestedQuit(): there is no window or plugin state to save yet.
            juce::AlertWindow::showMessageBoxAsync(
                juce::MessageBoxIconType::WarningIcon, getApplicationName(),
                "Soundshed Guitar is already running.\n\n"
                "Two copies would share one profile and one audio device, so only one "
                "can run at a time. Close the other one, then start this again.",
                "OK", nullptr, juce::ModalCallbackFunction::create([](int) { quit(); }));
            return;
        }

#endif

#if !SOUNDSHED_MOBILE && !JUCE_LINUX
        // --native-ui (or --nano) opens the native UI and --web-ui the standard one, and the
        // choice stays, as the theme flyout's App UI would keep it. Read when the first editor
        // is built. Not on Linux, where the native UI is the only one
        // (IPluginHost::NativeEditorOnly): the flags are accepted and do nothing.
        const auto arguments = juce::JUCEApplicationBase::getCommandLineParameterArray();

        if (arguments.contains("--native-ui") || arguments.contains("--nano"))
        {
            PluginProcessorAdapter::setLaunchEditorChoice(true);
        }
        else if (arguments.contains("--web-ui"))
        {
            PluginProcessorAdapter::setLaunchEditorChoice(false);
        }

#endif

#if !SOUNDSHED_MOBILE
        // Before the plugin holder, whose constructor initialises the engine and opens the
        // audio device on this thread: a window now, and WebView2 / Rune GPU booting meanwhile.
        auto launchCurtain =
            std::make_unique<LaunchCurtain>(MainWindow::launchCurtainBounds(), MainWindow::launchWarmupKind());
        mMainWindow =
            std::make_unique<MainWindow>(getApplicationName(), createPluginHolder(), std::move(launchCurtain));
#else
        mMainWindow = std::make_unique<MainWindow>(getApplicationName(), createPluginHolder());
#endif

#if JUCE_MAC
        installAppMenu();
#endif
    }

    void shutdown() override
    {
#if JUCE_MAC
        juce::MenuBarModel::setMacMainMenu(nullptr);
#endif
        mMainWindow = nullptr;
        mAppProperties.saveIfNeeded();
    }

    void systemRequestedQuit() override
    {
#if JUCE_MAC

        // Cmd+Q and the Dock's Quit come here without closing the window first.
        if (mMainWindow != nullptr)
        {
            if (soundshed::macQuitIsFromSystem())
            {
                mMainWindow->setClosing();
            }
            else if (mMainWindow->askAboutUnsavedChanges())
            {
                return;
            }
        }

#endif

        if (mMainWindow != nullptr)
        {
            if (auto* holder = mMainWindow->getPluginHolder())
            {
                holder->savePluginState();
            }
        }

        if (juce::ModalComponentManager::getInstance()->cancelAllModalComponents())
        {
            juce::Timer::callAfterDelay(100, []() {
                if (auto* app = juce::JUCEApplicationBase::getInstance())
                {
                    app->systemRequestedQuit();
                }
            });

            return;
        }

        quit();
    }

    // Android (and iOS) can stop a backgrounded app without ever asking it to quit, so the
    // saves above never run. Save the rig and flush the settings file each time it goes to
    // the background instead.
    void suspended() override
    {
        if (mMainWindow != nullptr)
        {
            if (auto* holder = mMainWindow->getPluginHolder())
            {
                holder->savePluginState();
            }
        }

        mAppProperties.saveIfNeeded();
    }

    void anotherInstanceStarted(const juce::String& commandLine) override
    {
        // Extract deep link from incoming command line and route to existing instance
        const auto deepLink = extractToneSharingDeepLinkQuery(commandLine);

        if (deepLink.isNotEmpty() && mMainWindow != nullptr)
        {
            if (auto* editor =
                    dynamic_cast<soundshed::editor::SoundshedEditorBase*>(mMainWindow->getContentComponent()))
            {
                juce::MessageManager::callAsync(
                    [editor, deepLink]() { editor->handleDeepLinkFromAnotherInstance(deepLink); });
            }
        }
    }

#if JUCE_MAC
    void getAllCommands(juce::Array<juce::CommandID>& commands) override
    {
        juce::JUCEApplication::getAllCommands(commands);
        commands.add(openSettingsCommand);
    }

    void getCommandInfo(juce::CommandID commandID, juce::ApplicationCommandInfo& result) override
    {
        if (commandID == openSettingsCommand)
        {
            result.setInfo("Settings" + juce::String::charToString(0x2026), "Open Settings", "Application", 0);
            result.addDefaultKeypress(',', juce::ModifierKeys::commandModifier);
            return;
        }

        juce::JUCEApplication::getCommandInfo(commandID, result);
    }

    bool perform(const InvocationInfo& info) override
    {
        if (info.commandID == openSettingsCommand)
        {
            openSettings();
            return true;
        }

        return juce::JUCEApplication::perform(info);
    }
#endif

  private:
#if JUCE_MAC
    static constexpr juce::CommandID openSettingsCommand = 0x5e7701;

    // Only the app menu: no top-level menus of its own.
    struct AppMenuModel : juce::MenuBarModel
    {
        juce::StringArray getMenuBarNames() override
        {
            return {};
        }

        juce::PopupMenu getMenuForIndex(int, const juce::String&) override
        {
            return {};
        }

        void menuItemSelected(int, int) override
        {
        }
    };

    // "Settings…" (⌘,) in the app menu, as every macOS app has. The menu takes its key
    // equivalent from the command manager's mapping, and invokes the command through it.
    void installAppMenu()
    {
        mCommandManager.registerAllCommandsForTarget(this);
        mCommandManager.setFirstCommandTarget(this);

        juce::PopupMenu appMenuItems;
        appMenuItems.addCommandItem(&mCommandManager, openSettingsCommand);
        juce::MenuBarModel::setMacMainMenu(&mAppMenuModel, &appMenuItems);
    }

    void openSettings()
    {
        if (mMainWindow == nullptr)
        {
            return;
        }

        if (mMainWindow->isMinimised())
        {
            mMainWindow->setMinimised(false);
        }

        mMainWindow->toFront(true);

        if (auto* editor = dynamic_cast<soundshed::editor::SoundshedEditorBase*>(mMainWindow->getContentComponent()))
        {
            editor->openSettings();
        }
    }

    juce::ApplicationCommandManager mCommandManager;
    AppMenuModel mAppMenuModel;
#endif

    std::unique_ptr<juce::StandalonePluginHolder> createPluginHolder()
    {
        constexpr auto autoOpenMidiDevices =
#if (JUCE_ANDROID || JUCE_IOS) && !JUCE_DONT_AUTO_OPEN_MIDI_DEVICES_ON_MOBILE
            true;
#else
            false;
#endif

#ifdef JucePlugin_PreferredChannelConfigurations
        constexpr juce::StandalonePluginHolder::PluginInOuts channels[]{JucePlugin_PreferredChannelConfigurations};
        const juce::Array<juce::StandalonePluginHolder::PluginInOuts> channelConfig(channels,
                                                                                    juce::numElementsInArray(channels));
#else
        const juce::Array<juce::StandalonePluginHolder::PluginInOuts> channelConfig;
#endif

#if JUCE_ANDROID
        // Buffer size for any open that has no saved setup to restore, which
        // includes the first run: there the open waits for the microphone
        // permission and happens after MainWindow has been constructed. A saved
        // setup takes precedence over this, and only the tuning property, which
        // MainWindow enforces once a device is open, overrides a saved one. See
        // the Android audio notes above.
        std::optional<juce::AudioDeviceManager::AudioDeviceSetup> preferredSetup;

        if (const auto bufferFrames = readRequestedBufferFrames().value_or(kDefaultAndroidBufferFrames);
            bufferFrames > 0)
        {
            preferredSetup.emplace();
            preferredSetup->bufferSize = bufferFrames;
        }

        const auto* preferredSetupOptions = preferredSetup.has_value() ? &*preferredSetup : nullptr;
#elif JUCE_IOS
        // JUCE asks iOS for 256 frames (512 in the simulator): a media-app default, about
        // 6 ms of output buffering before the input side is counted. Every iPhone and iPad
        // this deployment target runs on holds 128 frames; 64 is worth trying on a recent
        // one, from Settings > Audio Device. As on Android, a saved setup wins over this.
        juce::AudioDeviceManager::AudioDeviceSetup preferredSetup;
        preferredSetup.bufferSize = kDefaultIosBufferFrames;
        const auto* preferredSetupOptions = &preferredSetup;
#else
            const juce::AudioDeviceManager::AudioDeviceSetup* preferredSetupOptions = nullptr;
#endif

        return std::make_unique<juce::StandalonePluginHolder>(mAppProperties.getUserSettings(), false, juce::String{},
                                                              preferredSetupOptions, channelConfig,
                                                              autoOpenMidiDevices);
    }

    juce::ApplicationProperties mAppProperties;
    std::unique_ptr<juce::InterProcessLock> mStandaloneLock;
    std::unique_ptr<MainWindow> mMainWindow;
};

//==============================================================================
#if JUCE_ANDROID

// Android has no main(): JUCE's startup finds the app's entry point by looking
// up "juce_CreateApplication" with dlsym at runtime (juce_Messaging_android.cpp).
//
// START_JUCE_APPLICATION would emit exactly this function, but without any
// visibility attribute — and this project builds with -fvisibility=hidden, which
// keeps the symbol out of the dynamic symbol table that dlsym searches. The
// result is an app that loads its library and then sits on a blank screen,
// because no JUCEApplication is ever created. Spell it out instead.
//
// The matching half of this is in android/CMakeLists.txt, which forces the
// linker to keep this translation unit at all.
extern "C" __attribute__((visibility("default"))) juce::JUCEApplicationBase* juce_CreateApplication()
{
    return new SoundshedGuitarApplication();
}

#else
START_JUCE_APPLICATION(SoundshedGuitarApplication)
#endif
