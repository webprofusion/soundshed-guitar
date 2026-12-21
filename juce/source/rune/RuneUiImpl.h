#pragma once

#include "../RuneUiEditor.h"
#include "RuneUiLibrary.h"

#include <nlohmann/json.hpp>

#include <atomic>
#include <filesystem>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

#if JUCE_WINDOWS
    #include <windows.h>
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
        #include "../../../nano-rune/bridge/Win32PracticeTabWebView.h"
        #include "../../../nano-rune/bridge/Win32YouTubeWebView.h"
    #endif
#else
    #include "../RuneUiSurface.h"
#endif

class PluginProcessorAdapter;

struct RuneUiEditor::Impl
{
    RuneUiEditor* owner = nullptr;
    PluginProcessorAdapter* processor = nullptr;
    soundshed::rune_host::RuneApi api;
    std::unique_ptr<guitarfx::net::HttpWorkers> httpWorkers;
    void* runeInst = nullptr;
    std::mutex pendingMsgMutex;
    std::vector<std::string> pendingMessages;
    /// True while rune_ui_create() is executing on the message thread: outbound Tier-1 startup
    /// messages (uiReady, setSignalDiagnosticsEnabled, uiVisibility) are captured here and
    /// delivered synchronously right before Frame 1 so Frame 1 renders the complete signal chain.
    bool bufferingStartupToEngine = false;
    std::vector<std::string> startupToEngineMessages;
    int lastPlacedWidth = -1;
    int lastPlacedHeight = -1;
    float lastPlacedScale = 0.0f;
#if JUCE_WINDOWS
    HWND childHwnd = nullptr;
    bool trackingMouse = false;
    bool releasingCapture = false;
    /// Virtual keys declined by `takesKey` on WM_KEYDOWN so their matching WM_CHAR / WM_KEYUP
    /// are forwarded to the host parent instead of dispatched to Rune.
    std::vector<uint32_t> declinedKeys;
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
    std::unique_ptr<soundshed::Win32YouTubeWebView> ytPlayer;
    std::unique_ptr<soundshed::Win32PracticeTabWebView> practiceTab;

    std::filesystem::path webViewDataDir(const char* subfolder) const;
    void updateYouTubePlayer(const std::string& url, float x, float y, float w, float h, bool visible);
    void handlePracticeTab(const nlohmann::json& cmd);
    #endif
#else
    std::unique_ptr<RuneUiSurface> surface;
    /// The scale Rune was last given, to notice a move to a screen with another one.
    float placedScale = 0.0f;
    /// Bitmask of currently pressed Rune buttons (bits 0..4) so multi-button chords release cleanly.
    uint8_t pressedButtonsMask = 0;
    uint32_t shownCursor = 0;
    /// Keys Rune was told are down, as JUCE key codes, so it can be told when they come up.
    std::vector<int> keysDown;

    void releaseKeys(bool all);
#endif
    std::shared_ptr<std::atomic<bool>> alive = std::make_shared<std::atomic<bool>>(true);
    std::atomic<bool> wakePending{false};
    /// Something changed since the last frame. Set from any thread; drawFrame() clears it.
    std::atomic<bool> frameDue{true};
    /// No frame has been drawn since the display last refreshed. Rune queues a frame for each
    /// refresh, and holds the message thread until there is room for one more.
    bool refreshFree = true;
    /// When the display last refreshed (Time::getMillisecondCounterHiRes()).
    double refreshedAtMs = 0.0;
    /// The last frame left something moving, so the next refresh draws again.
    bool animating = false;
    /// When Rune's next timer is due (Time::getMillisecondCounterHiRes()), or negative for none.
    double wakeAtMs = -1.0;

    /// Whether there is a frame to draw.
    [[nodiscard]] bool needsFrame() const
    {
        return animating || frameDue.load(std::memory_order_acquire) ||
               (wakeAtMs >= 0.0 && juce::Time::getMillisecondCounterHiRes() >= wakeAtMs);
    }

    static void cbSendToEngine(void* ud, const char* jsonUtf8);
    static void cbHttpRequest(void* ud, const char* requestId, const char* method, const char* url,
                              const char* headersJson, const uint8_t* body, int32_t bodyLen, int32_t asBinary);
    static void cbOpenUrl(void* ud, const char* urlUtf8);
    static int32_t cbResolveLayoutImage(void* ud, const char* imageId, char* outBuf, int32_t outCap);
    static void cbWakeHost(void* ud);

#if JUCE_WINDOWS
    static LRESULT CALLBACK wndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam);
    static HINSTANCE moduleInstance();
    static ATOM ensureWindowClass();
#endif
};
