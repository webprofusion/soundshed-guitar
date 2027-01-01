#include "RuneUiEditor.h"

#include "PluginProcessorAdapter.h"
#include "i18n/Strings.h"
#include "rune/RuneUiImpl.h"
#include "rune/ScreenReader.h"
#include "util/PathEncoding.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <cmath>
#include <mutex>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#if JUCE_WINDOWS
    #include <shellapi.h>
#endif

using namespace soundshed::rune_host;

namespace
{
/// Physical pixels per unit the peer measures itself in.
float peerScale(const juce::ComponentPeer& peer)
{
#if JUCE_MAC
    // JUCE measures in points here and leaves the pixels to the system.
    return RuneUiSurface::backingScale(peer.getNativeHandle());
#else
    return static_cast<float>(peer.getPlatformScaleFactor());
#endif
}

/// Physical pixels per Rune logical pixel. The display's scale is in the peer for the standalone and
/// VST3, and in the editor's own transform where the host supplies it and the peer is pinned to 1.0
/// (SoundshedEditorBase::applyHostScaleWorkaround), so it is always the product of the two.
float renderScale(const juce::Component& editor, const juce::ComponentPeer& peer)
{
    return std::max(1.0f, juce::Component::getApproximateScaleFactorForComponent(&editor) * peerScale(peer));
}

/// The editor's place in its window, in physical pixels.
juce::Rectangle<int> pixelArea(const juce::Component& editor, const juce::ComponentPeer& peer)
{
    const auto area = (peer.getAreaCoveredBy(editor).toFloat() * peerScale(peer)).getSmallestIntegerContainer();
    return area.withSize(std::max(1, area.getWidth()), std::max(1, area.getHeight()));
}
} // namespace

class RuneUiEditor::Placement final : public juce::ComponentMovementWatcher
{
  public:
    explicit Placement(RuneUiEditor& editor) : juce::ComponentMovementWatcher(&editor), mEditor(editor)
    {
    }

    using juce::ComponentMovementWatcher::componentMovedOrResized;
    using juce::ComponentMovementWatcher::componentVisibilityChanged;

    void componentMovedOrResized(bool, bool) override
    {
        mEditor.placeChildWindow();
    }

    void componentPeerChanged() override
    {
        mEditor.attachToPeer();
    }

    void componentVisibilityChanged() override
    {
        mEditor.attachToPeer();
    }

  private:
    RuneUiEditor& mEditor;
};

bool RuneUiEditor::isLibraryAvailable()
{
    return !isRuneMarkedUnavailable() && findRuneUiDll().existsAsFile();
}

void RuneUiEditor::prewarmAsync()
{
    if (isRuneMarkedUnavailable())
    {
        return;
    }

    static std::once_flag prewarmOnce;
    std::call_once(prewarmOnce, [] {
        std::thread([] {
            RuneApi api;

            if (acquireSharedRuneApi(api) && api.prewarm != nullptr)
            {
                api.prewarm();
            }
        }).detach();
    });
}

RuneUiEditor* RuneUiEditor::tryCreate(PluginProcessorAdapter& processor)
{
    auto impl = std::make_unique<Impl>();

    if (!acquireSharedRuneApi(impl->api))
    {
        if (findRuneUiDll().existsAsFile())
        {
            markRuneUnavailable();
        }

        return nullptr;
    }

    impl->processor = &processor;
    impl->httpWorkers = std::make_unique<guitarfx::net::HttpWorkers>(makeHttpTransport(), 4);
    return new RuneUiEditor(processor, std::move(impl));
}

RuneUiEditor::RuneUiEditor(PluginProcessorAdapter& processor, std::unique_ptr<Impl> impl)
    : SoundshedEditorBase(processor, {}), mImpl(std::move(impl))
{
    mImpl->owner = this;
    setOpaque(true);
    setWantsKeyboardFocus(true);
    applyInitialEditorSize();
    mPlacement = std::make_unique<Placement>(*this);
    mRefresh = std::make_unique<juce::VBlankAttachment>(this, [this] { displayRefreshed(); });

    if (isShowing())
    {
        attachToPeer();
    }
}

RuneUiEditor::~RuneUiEditor()
{
    mImpl->alive->store(false, std::memory_order_release);
    mRefresh.reset();
    mPlacement.reset();
    detachFromPeer();
    mImpl->httpWorkers.reset();
}

void RuneUiEditor::paint(juce::Graphics& g)
{
    // Seen before the first frame covers it, or for good when there is none.
    g.fillAll(juce::Colour(0xff141519));

    if (mStartFailed)
    {
        g.setColour(juce::Colours::white);
        g.setFont(juce::FontOptions(16.0f));
        g.drawFittedText(juce::String::fromUTF8(guitarfx::Tr("settings.runeStartFailedFallback")),
                         getLocalBounds().reduced(24), juce::Justification::centred, 4);
    }
}

void RuneUiEditor::resized()
{
    rememberEditorSize();
    placeChildWindow();
}

void RuneUiEditor::idleTick()
{
    reportUiVisible(isShowing());

    // Not from drawFrame(), which runs in the child window's own messages.
    if (std::exchange(mGpuLost, false))
    {
        gpuWasLost();
    }

    if (std::exchange(mSwitchEditor, false))
    {
        // The standalone swaps to the UI that stands in. A plugin's window is the host's to close, so it stays
        // up with the message paint() shows.
        processorRef.editorChoiceChanged();
    }

#if !JUCE_WINDOWS

    if (mPeer != nullptr && mImpl->surface != nullptr &&
        !juce::approximatelyEqual(renderScale(*this, *mPeer), mImpl->placedScale))
    {
        placeChildWindow();
    }

#endif

    // Refreshes stop being reported with the display off, for one.
    constexpr double refreshesStoppedMs = 100.0;

    if (juce::Time::getMillisecondCounterHiRes() - mImpl->refreshedAtMs > refreshesStoppedMs)
    {
        displayRefreshed();
    }
}

void RuneUiEditor::displayRefreshed()
{
    mImpl->refreshedAtMs = juce::Time::getMillisecondCounterHiRes();
    mImpl->refreshFree = true;

    if (isShowing() && mImpl->needsFrame())
    {
        drawFrame();
    }
}

void RuneUiEditor::requestFrame()
{
    mImpl->frameDue.store(true, std::memory_order_release);

    if (mImpl->refreshFree)
    {
        drawFrame();
    }
}

void RuneUiEditor::attachToPeer()
{
    auto* peer = getPeer();

    if (peer != mPeer)
    {
        detachFromPeer();
        mPeer = peer;

        if (mPeer != nullptr && !mStartFailed)
        {
            createChildWindow();
        }
    }

    placeChildWindow();
}

void RuneUiEditor::createChildWindow()
{
    const auto area = pixelArea(*this, *mPeer);

#if JUCE_WINDOWS
    const ATOM cls = Impl::ensureWindowClass();
    const HINSTANCE hInst = Impl::moduleInstance();
    auto* parentHwnd = static_cast<HWND>(mPeer->getNativeHandle());
    mImpl->childHwnd = CreateWindowExW(
        0, MAKEINTRESOURCEW(cls), L"", WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN, area.getX(),
        area.getY(), area.getWidth(), area.getHeight(), parentHwnd, nullptr, hInst, nullptr);

    if (mImpl->childHwnd == nullptr)
    {
        runeFailedToStart();
        return;
    }

    SetWindowLongPtrW(mImpl->childHwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(mImpl.get()));
    DragAcceptFiles(mImpl->childHwnd, TRUE);
    startRune(mImpl->childHwnd, hInst, area.getWidth(), area.getHeight());
#else
    mImpl->surface = std::make_unique<RuneUiSurface>(mPeer->getNativeHandle());

    if (!mImpl->surface->isValid())
    {
        runeFailedToStart();
        return;
    }

    // Before Rune attaches to it, which takes its size and scale as it finds them.
    placeSurface();
    startRune(mImpl->surface->window(), mImpl->surface->display(), area.getWidth(), area.getHeight());
#endif
}

void RuneUiEditor::startRune(void* window, void* display, int pixelWidth, int pixelHeight)
{
    RuneHostCallbacksC cbs{};
    cbs.user_data = mImpl.get();
    cbs.send_to_engine = &Impl::cbSendToEngine;
    cbs.http_request = &Impl::cbHttpRequest;
    cbs.open_url = &Impl::cbOpenUrl;
    cbs.resolve_layout_image = &Impl::cbResolveLayoutImage;
    cbs.wake_host = &Impl::cbWakeHost;

    // Wire engine -> Rune messages BEFORE rune_ui_create, buffering any that arrive
    // synchronously before runeInst is assigned so startup responses (presetList,
    // presetFolders, state) are never dropped.
    processorRef.setWebMessageCallback(this, [impl = mImpl.get()](const juce::String& message) {
        if (impl->runeInst != nullptr)
        {
            impl->api.pushMessage(impl->runeInst, message.toRawUTF8());
            Impl::cbWakeHost(impl);
        }
        else
        {
            std::lock_guard<std::mutex> lock(impl->pendingMsgMutex);
            impl->pendingMessages.emplace_back(message.toRawUTF8());
        }
    });

    const auto assetRoot = guitarfx::util::PathToUtf8(processorRef.GetBundledAssetsPath());
    const float scale = renderScale(*this, *mPeer);
    mImpl->bufferingStartupToEngine = true;
    mImpl->startupToEngineMessages.clear();
    mImpl->runeInst = mImpl->api.create(window, display, static_cast<float>(pixelWidth) / scale,
                                        static_cast<float>(pixelHeight) / scale, scale, assetRoot.c_str(), &cbs);
    mImpl->bufferingStartupToEngine = false;

    std::vector<std::string> buffered;
    {
        std::lock_guard<std::mutex> lock(mImpl->pendingMsgMutex);
        buffered.swap(mImpl->pendingMessages);
    }

    if (mImpl->runeInst == nullptr)
    {
        mImpl->startupToEngineMessages.clear();
        runeFailedToStart();
        return;
    }

    for (const auto& msg : buffered)
    {
        mImpl->api.pushMessage(mImpl->runeInst, msg.c_str());
    }

    // Deliver Tier-1 startup messages (uiReady, setSignalDiagnosticsEnabled, uiVisibility)
    // synchronously on this message thread before drawing Frame 1. OnWebContentLoaded()
    // immediately pushes the initial resourceLibrary, state, effectCatalog, and layoutLibrary
    // back into runeInst via our callback, so Frame 1 renders the complete signal chain instead
    // of an empty shell before LaunchCurtain dismisses.
    std::vector<std::string> startupToEngine;
    startupToEngine.swap(mImpl->startupToEngineMessages);

    for (const auto& msg : startupToEngine)
    {
        processorRef.handleWebMessage(juce::String::fromUTF8(msg.c_str()));
    }

    mImpl->lastPlacedWidth = pixelWidth;
    mImpl->lastPlacedHeight = pixelHeight;
    mImpl->lastPlacedScale = scale;

    drawFrame();
    notifyReadyToShow();
    offerStandardUiToScreenReader();
}

void RuneUiEditor::offerStandardUiToScreenReader()
{
    static bool asked = false;

    // Nothing to go back to where this is the only UI, and the comparison is there to look at it.
    if (asked || processorRef.NativeEditorOnly() || isHostedInComparison() || !isScreenReaderRunning())
    {
        return;
    }

    asked = true;
    auto message = juce::String::fromUTF8(guitarfx::Tr("app.theNativeUiNanoCant"));

    if (!processorRef.IsStandalone())
    {
        message << juce::String::fromUTF8(guitarfx::Tr("app.itOpensWhenThePlugin"));
    }

    constexpr int useStandardUi = 1;
    const auto options = juce::MessageBoxOptions()
                             .withIconType(juce::MessageBoxIconType::QuestionIcon)
                             .withTitle(juce::String::fromUTF8(guitarfx::Tr("app.aScreenReaderIsRunning")))
                             .withMessage(message)
                             .withButton(juce::String::fromUTF8(guitarfx::Tr("app.useTheStandardUi")), useStandardUi)
                             .withButton(juce::String::fromUTF8(guitarfx::Tr("common.cancel")), 0)
                             .withAssociatedComponent(this);
    juce::NativeMessageBox::showForOptionsAsync(
        options, [safeThis = juce::Component::SafePointer<RuneUiEditor>(this)](int result) {
            if (safeThis != nullptr && result == useStandardUi)
            {
                soundshed::editor::sendUiMessage(safeThis->processorRef, "setSetting",
                                                 {{"key", guitarfx::kNativeEditorSettingKey}, {"value", false}});
            }
        });
}

void RuneUiEditor::runeFailedToStart()
{
    juce::Logger::writeToLog("The Rune UI could not start; another UI is used instead");
    markRuneUnavailable();
    processorRef.setWebMessageCallback(this, nullptr);
    destroyChildWindow();
    mStartFailed = true;
    // From idleTick: this can run while the window that would swap the editor is being built.
    mSwitchEditor = true;
    repaint();
    notifyReadyToShow();
}

void RuneUiEditor::gpuWasLost()
{
    // Rune still holds the lost device while it makes the next one, so Windows gives it the same one
    // back and it draws in software from then on. Another UI takes over, until the app starts again.
    juce::Logger::writeToLog("The Rune UI lost its GPU");
    detachFromPeer();
    runeFailedToStart();
}

void RuneUiEditor::detachFromPeer()
{
    processorRef.setWebMessageCallback(this, nullptr);

    if (mImpl->runeInst != nullptr)
    {
        mImpl->api.destroy(mImpl->runeInst);
        mImpl->runeInst = nullptr;
    }

    destroyChildWindow();
}

void RuneUiEditor::destroyChildWindow()
{
#if JUCE_WINDOWS
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
    mImpl->ytPlayer.reset();
    mImpl->practiceTab.reset();
    #endif

    if (mImpl->childHwnd != nullptr)
    {
        SetWindowLongPtrW(mImpl->childHwnd, GWLP_USERDATA, 0);
        DestroyWindow(mImpl->childHwnd);
        mImpl->childHwnd = nullptr;
        mImpl->trackingMouse = false;
    }

#else
    mImpl->surface.reset();
    mImpl->keysDown.clear();
#endif
}

#if !JUCE_WINDOWS
void RuneUiEditor::placeSurface()
{
    #if JUCE_MAC
    const auto area = mPeer->getAreaCoveredBy(*this);
    #else
    const auto area = pixelArea(*this, *mPeer);
    #endif
    mImpl->surface->place(area.getX(), area.getY(), area.getWidth(), area.getHeight(), isShowing(), peerScale(*mPeer));
    mImpl->placedScale = renderScale(*this, *mPeer);
}
#endif

void RuneUiEditor::placeChildWindow()
{
    if (mPeer == nullptr)
    {
        return;
    }

    const auto area = pixelArea(*this, *mPeer);
    const float scale = renderScale(*this, *mPeer);

#if JUCE_WINDOWS

    if (mImpl->childHwnd == nullptr)
    {
        return;
    }

    SetWindowPos(mImpl->childHwnd, nullptr, area.getX(), area.getY(), area.getWidth(), area.getHeight(),
                 SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER);
    ShowWindow(mImpl->childHwnd, isShowing() ? SW_SHOWNA : SW_HIDE);
    POINT screen{0, 0};
    ClientToScreen(mImpl->childHwnd, &screen);
    const juce::Point<int> origin(screen.x, screen.y);
#else

    if (mImpl->surface == nullptr)
    {
        return;
    }

    placeSurface();
    const auto origin = (getScreenPosition().toFloat() * scale).roundToInt();
#endif

    if (mImpl->runeInst != nullptr)
    {
        if (mImpl->api.setOrigin)
        {
            mImpl->api.setOrigin(mImpl->runeInst, origin.x, origin.y);
        }

        const bool sizeChanged = mImpl->lastPlacedWidth != area.getWidth() ||
                                 mImpl->lastPlacedHeight != area.getHeight() ||
                                 std::abs(mImpl->lastPlacedScale - scale) > 1e-4f;

        if (sizeChanged)
        {
            mImpl->lastPlacedWidth = area.getWidth();
            mImpl->lastPlacedHeight = area.getHeight();
            mImpl->lastPlacedScale = scale;
            mImpl->api.resize(mImpl->runeInst, static_cast<float>(area.getWidth()) / scale,
                              static_cast<float>(area.getHeight()) / scale, scale);
            drawFrame();
        }

#if JUCE_WINDOWS
        // That frame covered the whole window, so it needs no WM_PAINT for the resize as well.
        ValidateRect(mImpl->childHwnd, nullptr);
#endif
    }
}

void RuneUiEditor::drawFrame()
{
    if (mImpl->runeInst != nullptr && mImpl->api.frame != nullptr)
    {
        mImpl->refreshFree = false;
        // Cleared first, so a wake that arrives during the frame asks for another.
        mImpl->frameDue.store(false, std::memory_order_release);
        constexpr uint32_t animatingFlag = 2;
        constexpr uint32_t gpuLostFlag = 4;
        const uint32_t drawn = mImpl->api.frame(mImpl->runeInst);
        mImpl->animating = (drawn & animatingFlag) != 0;
        mGpuLost = mGpuLost || (drawn & gpuLostFlag) != 0;
        const double wakeAfter = mImpl->api.wakeAfter(mImpl->runeInst);
        mImpl->wakeAtMs = wakeAfter >= 0.0 ? juce::Time::getMillisecondCounterHiRes() + wakeAfter * 1000.0 : -1.0;
#if !JUCE_WINDOWS
        showRuneCursor();
#endif
    }
}

void RuneUiEditor::openSettings()
{
    if (mImpl && mImpl->runeInst != nullptr && mImpl->api.pushMessage != nullptr)
    {
        mImpl->api.pushMessage(mImpl->runeInst, R"({"type":"openSettings"})");
        requestFrame();
    }
}

void RuneUiEditor::handleDeepLinkFromAnotherInstance(const juce::String& url)
{
    SoundshedEditorBase::handleDeepLinkFromAnotherInstance(url);

    if (mImpl && mImpl->runeInst != nullptr && mImpl->api.pushMessage != nullptr)
    {
        const nlohmann::json msg = {
            {"type", "navigateToToneSharingDeepLink"},
            {"deepLink", url.toStdString()},
        };
        const auto dumped = msg.dump();
        mImpl->api.pushMessage(mImpl->runeInst, dumped.c_str());
        requestFrame();
    }
}
