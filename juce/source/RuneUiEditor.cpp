#include "RuneUiEditor.h"

#include "JuceHttpTransport.h"
#include "PluginProcessorAdapter.h"
#include "net/Http.h"
#include "util/Base64.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstring>
#include <mutex>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#if JUCE_WINDOWS
    #include <windows.h>
    #include <windowsx.h>
    #include <shellapi.h>
    #include <shlobj.h>
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
        #include "../../nano-rune/bridge/Win32PracticeTabWebView.h"
        #include "../../nano-rune/bridge/Win32YouTubeWebView.h"
    #endif
#else
    #include "RuneUiSurface.h"

    #include <dlfcn.h>
#endif

namespace
{
extern "C"
{
    struct RuneHostCallbacksC
    {
        void* user_data;
        void (*send_to_engine)(void* user_data, const char* json_utf8);
        void (*http_request)(void* user_data, const char* request_id, const char* method, const char* url,
                             const char* headers_json, const uint8_t* body, int32_t body_len, int32_t as_binary);
        void (*open_url)(void* user_data, const char* url_utf8);
        int32_t (*resolve_layout_image)(void* user_data, const char* image_id, char* out_buf, int32_t out_cap);
        void (*wake_host)(void* user_data);
    };

    using FnAbiVersion = uint32_t (*)();
    using FnPrewarm = void (*)();
    // Windows: an HWND and the module's HINSTANCE. macOS: a CAMetalLayer* and null. Linux: an X11
    // Window and its Display*.
    using FnCreate = void* (*)(void* window, void* display, float w, float h, float scale, const char* asset_root,
                               const RuneHostCallbacksC* callbacks);
    using FnDestroy = void (*)(void* inst);
    using FnPushMessage = void (*)(void* inst, const char* json_utf8);
    using FnResize = void (*)(void* inst, float w, float h, float scale);
    using FnSetOrigin = void (*)(void* inst, int32_t x, int32_t y);
    using FnFrame = uint32_t (*)(void* inst);
    using FnWakeAfter = double (*)(const void* inst);
    using FnPointerMove = void (*)(void* inst, float x, float y);
    using FnPointerButton = void (*)(void* inst, float x, float y, uint8_t button, uint8_t down);
    using FnPointerLeave = void (*)(void* inst);
    using FnPointerCancel = void (*)(void* inst);
    using FnWheel = void (*)(void* inst, float x, float y, float dx, float dy, uint8_t mods);
    using FnKey = void (*)(void* inst, uint32_t vk, uint8_t mods, uint8_t down, uint8_t repeat);
    using FnChar = void (*)(void* inst, uint32_t utf16, uint8_t mods);
    using FnTakesKey = uint8_t (*)(void* inst, uint32_t vk, uint8_t mods, uint32_t typed);
    using FnFocus = void (*)(void* inst, uint8_t focused);
    using FnGetCursor = uint32_t (*)(void* inst);
}

/// Keeps a loaded library in memory until the process ends. Rune leaves threads of its own running
/// for a moment after its window is gone, and unloading the code under them is a crash.
void keepLoaded(const juce::File& library)
{
#if JUCE_WINDOWS
    HMODULE module = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN, library.getFullPathName().toWideCharPointer(), &module);
#else
    dlopen(library.getFullPathName().toRawUTF8(), RTLD_NOW | RTLD_NODELETE);
#endif
}

struct RuneApi
{
    juce::DynamicLibrary lib;
    FnAbiVersion abiVersion = nullptr;
    FnPrewarm prewarm = nullptr;
    FnCreate create = nullptr;
    FnDestroy destroy = nullptr;
    FnPushMessage pushMessage = nullptr;
    FnResize resize = nullptr;
    FnSetOrigin setOrigin = nullptr;
    FnFrame frame = nullptr;
    FnWakeAfter wakeAfter = nullptr;
    FnPointerMove pointerMove = nullptr;
    FnPointerButton pointerButton = nullptr;
    FnPointerLeave pointerLeave = nullptr;
    FnPointerCancel pointerCancel = nullptr;
    FnWheel wheel = nullptr;
    FnKey key = nullptr;
    FnChar onChar = nullptr;
    FnTakesKey takesKey = nullptr;
    FnFocus focus = nullptr;
    FnGetCursor getCursor = nullptr;

    bool load(const juce::File& dllFile)
    {
        if (!dllFile.existsAsFile() || !lib.open(dllFile.getFullPathName()))
        {
            return false;
        }

        keepLoaded(dllFile);
        abiVersion = reinterpret_cast<FnAbiVersion>(lib.getFunction("rune_ui_abi_version"));
        prewarm = reinterpret_cast<FnPrewarm>(lib.getFunction("rune_ui_prewarm"));
        create = reinterpret_cast<FnCreate>(lib.getFunction("rune_ui_create"));
        destroy = reinterpret_cast<FnDestroy>(lib.getFunction("rune_ui_destroy"));
        pushMessage = reinterpret_cast<FnPushMessage>(lib.getFunction("rune_ui_push_message"));
        resize = reinterpret_cast<FnResize>(lib.getFunction("rune_ui_resize"));
        setOrigin = reinterpret_cast<FnSetOrigin>(lib.getFunction("rune_ui_set_window_origin"));
        frame = reinterpret_cast<FnFrame>(lib.getFunction("rune_ui_frame"));
        wakeAfter = reinterpret_cast<FnWakeAfter>(lib.getFunction("rune_ui_wake_after"));
        pointerMove = reinterpret_cast<FnPointerMove>(lib.getFunction("rune_ui_pointer_move"));
        pointerButton = reinterpret_cast<FnPointerButton>(lib.getFunction("rune_ui_pointer_button"));
        pointerLeave = reinterpret_cast<FnPointerLeave>(lib.getFunction("rune_ui_pointer_leave"));
        pointerCancel = reinterpret_cast<FnPointerCancel>(lib.getFunction("rune_ui_pointer_cancel"));
        wheel = reinterpret_cast<FnWheel>(lib.getFunction("rune_ui_wheel"));
        key = reinterpret_cast<FnKey>(lib.getFunction("rune_ui_key"));
        onChar = reinterpret_cast<FnChar>(lib.getFunction("rune_ui_char"));
        takesKey = reinterpret_cast<FnTakesKey>(lib.getFunction("rune_ui_takes_key"));
        focus = reinterpret_cast<FnFocus>(lib.getFunction("rune_ui_focus"));
        getCursor = reinterpret_cast<FnGetCursor>(lib.getFunction("rune_ui_get_cursor"));
        // Version 2 added rune_ui_takes_key.
        return abiVersion != nullptr && abiVersion() == 2 && create != nullptr && destroy != nullptr &&
               pushMessage != nullptr && resize != nullptr && frame != nullptr && wakeAfter != nullptr &&
               takesKey != nullptr;
    }
};

/// Loads the Rune DLL once for the process (pinned via keepLoaded) so background prewarm and
/// subsequent editor opens reuse the same loaded library handle without repeating LoadLibrary.
struct SharedRuneApi
{
    std::mutex mutex;
    bool attempted = false;
    bool loaded = false;
    RuneApi api;
};

SharedRuneApi& sharedRuneApi()
{
    static SharedRuneApi instance;
    return instance;
}

juce::File findRuneUiDll();

bool acquireSharedRuneApi(RuneApi& outApi)
{
    auto& shared = sharedRuneApi();
    std::lock_guard<std::mutex> lock(shared.mutex);

    if (!shared.attempted)
    {
        shared.attempted = true;
        const auto dll = findRuneUiDll();
        shared.loaded = dll.existsAsFile() && shared.api.load(dll);
    }

    if (!shared.loaded)
    {
        return false;
    }

    outApi.abiVersion = shared.api.abiVersion;
    outApi.prewarm = shared.api.prewarm;
    outApi.create = shared.api.create;
    outApi.destroy = shared.api.destroy;
    outApi.pushMessage = shared.api.pushMessage;
    outApi.resize = shared.api.resize;
    outApi.setOrigin = shared.api.setOrigin;
    outApi.frame = shared.api.frame;
    outApi.wakeAfter = shared.api.wakeAfter;
    outApi.pointerMove = shared.api.pointerMove;
    outApi.pointerButton = shared.api.pointerButton;
    outApi.pointerLeave = shared.api.pointerLeave;
    outApi.pointerCancel = shared.api.pointerCancel;
    outApi.wheel = shared.api.wheel;
    outApi.key = shared.api.key;
    outApi.onChar = shared.api.onChar;
    outApi.takesKey = shared.api.takesKey;
    outApi.focus = shared.api.focus;
    outApi.getCursor = shared.api.getCursor;
    return true;
}

#if JUCE_WINDOWS
constexpr const char* runeUiLibraryName = "soundshed_nano_rune_ui.dll";
#elif JUCE_MAC
constexpr const char* runeUiLibraryName = "libsoundshed_nano_rune_ui.dylib";
#else
constexpr const char* runeUiLibraryName = "libsoundshed_nano_rune_ui.so";
#endif

/// Where the installer puts the one copy that the app and every plugin format load. Only an
/// administrator can write to these folders, as code loaded into a host has to be.
juce::File installedRuneUiFolder()
{
#if JUCE_WINDOWS
    PWSTR path = nullptr;
    juce::File folder;

    if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_ProgramFilesCommon, 0, nullptr, &path)))
    {
        folder = juce::File(juce::String(path)).getChildFile("Soundshed").getChildFile(PRODUCT_NAME_WITHOUT_VERSION);
    }

    CoTaskMemFree(path);
    #if defined(_M_ARM64EC)
    // Beside the ARM64 one. An ARM64EC process loads x64 libraries, and not ARM64 ones.
    return folder == juce::File() ? folder : folder.getChildFile("x64");
    #else
    return folder;
    #endif
#elif JUCE_MAC
    return juce::File("/Library/Application Support")
        .getChildFile(PRODUCT_NAME_WITHOUT_VERSION)
        .getChildFile("resources");
#else
    return juce::File("/opt/Soundshed/soundshed-guitar");
#endif
}

juce::File findRuneUiDll()
{
    if (const auto envPath = juce::SystemStats::getEnvironmentVariable("SOUNDSHED_RUNE_UI_DLL", {});
        juce::File::isAbsolutePath(envPath))
    {
        if (const juce::File f(envPath); f.existsAsFile())
        {
            return f;
        }
    }

    const auto binary = juce::File::getSpecialLocation(juce::File::currentExecutableFile);

    if (auto f = binary.getSiblingFile(runeUiLibraryName); f.existsAsFile())
    {
        return f;
    }

#ifdef SOUNDSHED_RUNE_UI_DEV_CRATE_DIR

    // A build run from the repository it was made in takes what cargo last built there. An
    // installed one never looks: on another PC anyone might have made that folder.
    if (const juce::File crate(juce::String::fromUTF8(SOUNDSHED_RUNE_UI_DEV_CRATE_DIR));
        binary.isAChildOf(crate.getParentDirectory()))
    {
        for (const auto* profile : {"release", "debug"})
        {
            if (auto f = crate.getChildFile("target").getChildFile(profile).getChildFile(runeUiLibraryName);
                f.existsAsFile())
            {
                return f;
            }
        }
    }

#endif

    const auto installed = installedRuneUiFolder();
    return installed == juce::File() ? installed : installed.getChildFile(runeUiLibraryName);
}

/// Set when Rune could not load or start, for want of a GPU, say. It would fail again, so
/// the rest of this process uses Nano Q. The user's choice stays stored, for a later run to try.
std::atomic<bool> runeCannotStart{false};

std::shared_ptr<guitarfx::net::HttpTransport> makeHttpTransport()
{
#if JUCE_WINDOWS || JUCE_MAC || JUCE_IOS
    return guitarfx::net::MakePlatformTransport();
#else
    return std::make_shared<JuceHttpTransport>();
#endif
}

bool isToneSharingSessionRequest(const std::string& requestId)
{
    return requestId.rfind("ts-pub:put-", 0) != 0 &&
           (requestId.rfind("ts-", 0) == 0 || requestId.rfind("community-", 0) == 0);
}

#if JUCE_WINDOWS
uint8_t currentWin32Mods()
{
    uint8_t m = 0;

    if ((GetKeyState(VK_SHIFT) & 0x8000) != 0)
    {
        m |= 1;
    }

    if ((GetKeyState(VK_CONTROL) & 0x8000) != 0)
    {
        m |= 2;
    }

    if ((GetKeyState(VK_MENU) & 0x8000) != 0)
    {
        m |= 4;
    }

    if (((GetKeyState(VK_LWIN) | GetKeyState(VK_RWIN)) & 0x8000) != 0)
    {
        m |= 8;
    }

    return m;
}
#endif

/// JUCE's modifiers as the bits rune_ui_key takes.
uint8_t runeMods(const juce::ModifierKeys& mods)
{
    uint8_t m = 0;
    m |= mods.isShiftDown() ? 1 : 0;
    m |= mods.isCtrlDown() ? 2 : 0;
    m |= mods.isAltDown() ? 4 : 0;
#if JUCE_MAC
    m |= mods.isCommandDown() ? 8 : 0;
#endif
    return m;
}

/// The Windows virtual-key code of a JUCE key code, which is what rune_ui_key takes on every
/// platform, or 0 for a key Rune has no use for.
uint32_t virtualKeyFor(int keyCode)
{
    const std::pair<int, uint32_t> named[] = {
        {juce::KeyPress::backspaceKey, 0x08},
        {juce::KeyPress::tabKey, 0x09},
        {juce::KeyPress::returnKey, 0x0D},
        {juce::KeyPress::escapeKey, 0x1B},
        {juce::KeyPress::spaceKey, 0x20},
        {juce::KeyPress::pageUpKey, 0x21},
        {juce::KeyPress::pageDownKey, 0x22},
        {juce::KeyPress::endKey, 0x23},
        {juce::KeyPress::homeKey, 0x24},
        {juce::KeyPress::leftKey, 0x25},
        {juce::KeyPress::upKey, 0x26},
        {juce::KeyPress::rightKey, 0x27},
        {juce::KeyPress::downKey, 0x28},
        {juce::KeyPress::deleteKey, 0x2E},
        {juce::KeyPress::numberPadAdd, 0x6B},
        {juce::KeyPress::numberPadSubtract, 0x6D},
        {juce::KeyPress::F1Key, 0x70},
        {juce::KeyPress::F2Key, 0x71},
        {juce::KeyPress::F3Key, 0x72},
        {juce::KeyPress::F4Key, 0x73},
        {juce::KeyPress::F5Key, 0x74},
        {juce::KeyPress::F6Key, 0x75},
        {juce::KeyPress::F7Key, 0x76},
        {juce::KeyPress::F8Key, 0x77},
        {juce::KeyPress::F9Key, 0x78},
        {juce::KeyPress::F10Key, 0x79},
        {juce::KeyPress::F11Key, 0x7A},
        {juce::KeyPress::F12Key, 0x7B},
        {';', 0xBA},
        {'=', 0xBB},
        {'+', 0xBB},
        {',', 0xBC},
        {'-', 0xBD},
        {'.', 0xBE},
        {'/', 0xBF},
        {'`', 0xC0},
        {'[', 0xDB},
        {'\\', 0xDC},
        {']', 0xDD},
        {'\'', 0xDE},
    };

    for (const auto& [code, vk] : named)
    {
        if (code == keyCode)
        {
            return vk;
        }
    }

    if (keyCode >= 'a' && keyCode <= 'z')
    {
        return static_cast<uint32_t>(keyCode - 'a' + 'A');
    }

    const bool sameOnBoth = (keyCode >= 'A' && keyCode <= 'Z') || (keyCode >= '0' && keyCode <= '9');
    return sameOnBoth ? static_cast<uint32_t>(keyCode) : 0;
}

#if !JUCE_WINDOWS

/// Which of rune_ui_pointer_button's buttons is down. A Control-click on a Mac is a right click.
uint8_t runeButton(const juce::ModifierKeys& mods)
{
    if (mods.isBackButtonDown())
    {
        return 3;
    }

    if (mods.isForwardButtonDown())
    {
        return 4;
    }

    if (mods.isMiddleButtonDown())
    {
        return 2;
    }

    return mods.isPopupMenu() ? 1 : 0;
}
#endif
} // namespace

struct RuneUiEditor::Impl
{
    RuneUiEditor* owner = nullptr;
    PluginProcessorAdapter* processor = nullptr;
    RuneApi api;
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
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
    std::unique_ptr<soundshed::Win32YouTubeWebView> ytPlayer;

    std::filesystem::path webViewDataDir(const char* subfolder) const
    {
        if (processor != nullptr)
        {
            const auto userData = processor->GetUserDataPath();

            if (!userData.empty())
            {
                return userData / "RuneWebView2" / subfolder;
            }
        }

        const auto fallback = juce::File::getSpecialLocation(juce::File::userApplicationDataDirectory)
                                  .getChildFile("Soundshed Guitar")
                                  .getChildFile("RuneWebView2")
                                  .getChildFile(subfolder);
        return guitarfx::util::PathFromUtf8(fallback.getFullPathName().toStdString());
    }

    void updateYouTubePlayer(const std::string& url, float x, float y, float w, float h, bool visible)
    {
        if (!ytPlayer)
        {
            if (url.empty() || childHwnd == nullptr)
            {
                return;
            }

            ytPlayer = std::make_unique<soundshed::Win32YouTubeWebView>(
                childHwnd, webViewDataDir("youtube"),
                [](const std::string& u) {
                    if (u.rfind("https://", 0) == 0 || u.rfind("http://", 0) == 0)
                    {
                        juce::URL(juce::String::fromUTF8(u.c_str())).launchInDefaultBrowser();
                    }
                },
                false);
        }

        ytPlayer->Update(url, x, y, w, h, visible);
    }

    std::unique_ptr<soundshed::Win32PracticeTabWebView> practiceTab;

    void handlePracticeTab(const nlohmann::json& cmd)
    {
        const std::string action = cmd.value("action", std::string{});

        if (!practiceTab)
        {
            if (action == "clear" || (action == "bounds" && !cmd.value("visible", false)) || childHwnd == nullptr)
            {
                return;
            }

            auto alphaTabDir = soundshed::Win32PracticeTabWebView::FindAlphaTabDir(
                processor != nullptr ? processor->GetBundledAssetsPath() : std::filesystem::path{});

            if (alphaTabDir.empty())
            {
                const auto exeDir = juce::File::getSpecialLocation(juce::File::currentExecutableFile)
                                        .getParentDirectory()
                                        .getChildFile("resources");
                alphaTabDir = soundshed::Win32PracticeTabWebView::FindAlphaTabDir(
                    guitarfx::util::PathFromUtf8(exeDir.getFullPathName().toStdString()));
            }

            auto aliveFlag = alive;
            practiceTab = std::make_unique<soundshed::Win32PracticeTabWebView>(
                childHwnd, webViewDataDir("practicetab"), alphaTabDir,
                [this, aliveFlag](const std::string& msg) {
                    if (aliveFlag->load(std::memory_order_acquire) && runeInst != nullptr && api.pushMessage != nullptr)
                    {
                        api.pushMessage(runeInst, msg.c_str());
                        cbWakeHost(this);
                    }
                },
                false);
        }

        practiceTab->HandleCommand(cmd);
    }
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

    void releaseKeys(bool all)
    {
        const auto mods = runeMods(juce::ModifierKeys::currentModifiers);
        const auto released = std::partition(keysDown.begin(), keysDown.end(), [all](int code) {
            return !all && juce::KeyPress::isKeyCurrentlyDown(code);
        });

        if (released == keysDown.end())
        {
            return;
        }

        if (runeInst != nullptr && api.key != nullptr)
        {
            for (auto it = released; it != keysDown.end(); ++it)
            {
                api.key(runeInst, virtualKeyFor(*it), mods, 0, 0);
            }
        }

        keysDown.erase(released, keysDown.end());
        cbWakeHost(this);
    }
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

    static void cbSendToEngine(void* ud, const char* jsonUtf8)
    {
        try
        {
            auto* self = static_cast<Impl*>(ud);

            if (self == nullptr || jsonUtf8 == nullptr || self->processor == nullptr)
            {
                return;
            }

            // Intercept host-only Rune YouTube WebView overlay sync messages before forwarding to the engine.
            if (std::strstr(jsonUtf8, "\"runeYouTubePlayer\"") != nullptr)
            {
#if JUCE_WINDOWS && defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2

                if (auto parsed = nlohmann::json::parse(jsonUtf8, nullptr, false);
                    parsed.is_object() && parsed.value("type", "") == "runeYouTubePlayer")
                {
                    const std::string url = parsed.value("url", "");
                    const float x = parsed.value("x", 0.0f);
                    const float y = parsed.value("y", 0.0f);
                    const float w = parsed.value("w", 360.0f);
                    const float h = parsed.value("h", 202.0f);
                    const bool visible = parsed.value("visible", false);
                    auto aliveFlag = self->alive;
                    juce::MessageManager::callAsync([self, aliveFlag, url, x, y, w, h, visible] {
                        if (aliveFlag->load(std::memory_order_acquire))
                        {
                            self->updateYouTubePlayer(url, x, y, w, h, visible);
                        }
                    });
                }

#endif
                // Elsewhere the UI opens the video in the browser instead of asking for the player.
                return;
            }

            // Intercept host-only Rune alphaTab WebView overlay commands before forwarding to the engine.
            if (std::strstr(jsonUtf8, "\"runePracticeTab\"") != nullptr)
            {
                if (auto parsed = nlohmann::json::parse(jsonUtf8, nullptr, false);
                    parsed.is_object() && parsed.value("type", "") == "runePracticeTab")
                {
                    auto aliveFlag = self->alive;
#if JUCE_WINDOWS && defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
                    juce::MessageManager::callAsync([self, aliveFlag, cmd = std::move(parsed)] {
                        if (aliveFlag->load(std::memory_order_acquire))
                        {
                            self->handlePracticeTab(cmd);
                        }
                    });
#else

                    if (parsed.value("action", "") == "load")
                    {
                        juce::MessageManager::callAsync([self, aliveFlag] {
                            if (aliveFlag->load(std::memory_order_acquire) && self->runeInst != nullptr &&
                                self->api.pushMessage != nullptr)
                            {
                                self->api.pushMessage(self->runeInst,
                                                      R"({"type":"runePracticeTabEvent","event":"unavailable"})");
                                cbWakeHost(self);
                            }
                        });
                    }

#endif
                }

                return;
            }

            if (self->bufferingStartupToEngine)
            {
                self->startupToEngineMessages.emplace_back(jsonUtf8);
                return;
            }

            juce::String msg = juce::String::fromUTF8(jsonUtf8);
            juce::MessageManager::callAsync(
                [proc = juce::WeakReference<PluginProcessorAdapter>(self->processor), msg = std::move(msg)] {
                    if (auto* p = proc.get())
                    {
                        p->handleWebMessage(msg);
                    }
                });
        }
        catch (...)
        {
        }
    }

    static void cbHttpRequest(void* ud, const char* requestId, const char* method, const char* url,
                              const char* headersJson, const uint8_t* body, int32_t bodyLen, int32_t asBinary)
    {
        try
        {
            auto* self = static_cast<Impl*>(ud);

            if (self == nullptr || !self->httpWorkers || requestId == nullptr || url == nullptr)
            {
                return;
            }

            guitarfx::net::HttpRequest req;
            req.method = method != nullptr ? method : "GET";
            req.url = url;

            if (headersJson != nullptr && *headersJson != '\0')
            {
                if (auto parsed = nlohmann::json::parse(headersJson, nullptr, false); parsed.is_object())
                {
                    for (const auto& [k, v] : parsed.items())
                    {
                        if (v.is_string())
                        {
                            req.headers.emplace_back(k, v.get<std::string>());
                        }
                    }
                }
            }

            if (body != nullptr && bodyLen > 0)
            {
                req.body.assign(reinterpret_cast<const char*>(body), static_cast<size_t>(bodyLen));
            }

            if (req.method == "PUT")
            {
                req.timeoutMs = 60000;
            }

            const std::string rid = requestId;
            const bool binary = asBinary != 0;
            auto alive = self->alive;
            auto* implPtr = self;

            self->httpWorkers->Run([implPtr, alive, req = std::move(req), rid, binary] {
                if (!alive->load(std::memory_order_acquire))
                {
                    return;
                }

                const auto res = implPtr->httpWorkers->Perform(req);

                if (!alive->load(std::memory_order_acquire))
                {
                    return;
                }

                nlohmann::json msg = {
                    {"type", "runeHttpResponse"},
                    {"requestId", rid},
                    {"status", res.status},
                    {"contentType", res.Header("content-type")},
                    {"sessionId", isToneSharingSessionRequest(rid) ? res.Header("x-session-id") : std::string{}},
                    {"contentDisposition", res.Header("content-disposition")},
                    {"error", res.error},
                    {"cancelled", res.cancelled},
                };

                if (binary)
                {
                    std::vector<uint8_t> bytes(res.body.begin(), res.body.end());
                    msg["bodyBase64"] = guitarfx::util::EncodeBase64(bytes);
                }
                else
                {
                    msg["bodyText"] = res.body;
                }

                std::string dumped = msg.dump();
                juce::MessageManager::callAsync([implPtr, alive, dumped = std::move(dumped)] {
                    if (alive->load(std::memory_order_acquire) && implPtr->runeInst != nullptr)
                    {
                        implPtr->api.pushMessage(implPtr->runeInst, dumped.c_str());

                        if (implPtr->owner != nullptr)
                        {
                            implPtr->owner->requestFrame();
                        }
                    }
                });
            });
        }
        catch (...)
        {
        }
    }

    static void cbOpenUrl(void* /*ud*/, const char* urlUtf8)
    {
        try
        {
            if (urlUtf8 == nullptr)
            {
                return;
            }

            const auto url = juce::String::fromUTF8(urlUtf8);

            if (url.startsWith("https://") || url.startsWith("http://"))
            {
                juce::MessageManager::callAsync([url] { juce::URL(url).launchInDefaultBrowser(); });
            }
        }
        catch (...)
        {
        }
    }

    static int32_t cbResolveLayoutImage(void* ud, const char* imageId, char* outBuf, int32_t outCap)
    {
        try
        {
            auto* self = static_cast<Impl*>(ud);

            if (self == nullptr || self->processor == nullptr || imageId == nullptr || outBuf == nullptr || outCap <= 1)
            {
                return 0;
            }

            std::optional<std::filesystem::path> resolved;
            const std::string idStr(imageId);

            if (idStr.rfind("ui-backgrounds/", 0) == 0)
            {
                const std::string fileName = idStr.substr(std::strlen("ui-backgrounds/"));

                if (!fileName.empty() && fileName.find('/') == std::string::npos &&
                    fileName.find('\\') == std::string::npos && fileName.find("..") == std::string::npos)
                {
                    const auto p = guitarfx::FileSystem{}.ResolveDataV1Directory() / "ui-backgrounds" / fileName;
                    std::error_code ec;

                    if (std::filesystem::is_regular_file(p, ec))
                    {
                        resolved = p;
                    }
                }
            }
            else
            {
                resolved = self->processor->getController().ResolveLayoutImageFile(imageId);
            }

            if (!resolved)
            {
                return 0;
            }

            const auto utf8 = guitarfx::util::PathToUtf8(*resolved);
            const auto copyLen = std::min<size_t>(utf8.size(), static_cast<size_t>(outCap - 1));
            std::memcpy(outBuf, utf8.data(), copyLen);
            outBuf[copyLen] = '\0';
            return static_cast<int32_t>(utf8.size());
        }
        catch (...)
        {
            return 0;
        }
    }

    static void cbWakeHost(void* ud)
    {
        try
        {
            auto* self = static_cast<Impl*>(ud);

            if (self == nullptr || !self->alive->load(std::memory_order_acquire))
            {
                return;
            }

            self->frameDue.store(true, std::memory_order_release);

            if (self->wakePending.exchange(true, std::memory_order_acq_rel))
            {
                return;
            }

            auto alive = self->alive;
            const bool posted = juce::MessageManager::callAsync([self, alive] {
                if (!alive->load(std::memory_order_acquire))
                {
                    return;
                }

                self->wakePending.store(false, std::memory_order_release);

                // A click or key may have drawn it since.
                if (self->owner != nullptr && self->frameDue.load(std::memory_order_acquire))
                {
                    self->owner->requestFrame();
                }
            });

            if (!posted)
            {
                // The next refresh draws it instead.
                self->wakePending.store(false, std::memory_order_release);
            }
        }
        catch (...)
        {
        }
    }

#if JUCE_WINDOWS
    static LRESULT CALLBACK wndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam)
    {
        auto* self = reinterpret_cast<Impl*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));

        if (self == nullptr || self->runeInst == nullptr)
        {
            return DefWindowProcW(hwnd, msg, wParam, lParam);
        }

        switch (msg)
        {
        case WM_GETDLGCODE:
            // Keep Tab, Shift+Tab, Arrow keys, Enter, and Escape inside Rune so DAW FX dialogs
            // (such as REAPER's IsDialogMessage loop) do not turn Escape into IDCANCEL.
            return DLGC_WANTALLKEYS | DLGC_WANTMESSAGE | DLGC_WANTARROWS | DLGC_WANTTAB | DLGC_WANTCHARS;

        case WM_ERASEBKGND:
            return 1;

        case WM_PAINT:
            cbWakeHost(self);
            break;

        case WM_MOUSEMOVE: {
            if (!self->trackingMouse)
            {
                TRACKMOUSEEVENT tme{sizeof(TRACKMOUSEEVENT), TME_LEAVE, hwnd, 0};
                TrackMouseEvent(&tme);
                self->trackingMouse = true;
            }

            const float x = static_cast<float>(GET_X_LPARAM(lParam));
            const float y = static_cast<float>(GET_Y_LPARAM(lParam));

            if (self->api.pointerMove)
            {
                self->api.pointerMove(self->runeInst, x, y);
            }

            // From the message loop, so that the moves already waiting (up to 1000 a second) share
            // its frame.
            cbWakeHost(self);

            return 0;
        }

        case WM_MOUSELEAVE:
            self->trackingMouse = false;

            if (self->api.pointerLeave)
            {
                self->api.pointerLeave(self->runeInst);
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return 0;

        case WM_LBUTTONDOWN:
        case WM_RBUTTONDOWN:
        case WM_MBUTTONDOWN:
        case WM_LBUTTONDBLCLK:
        case WM_RBUTTONDBLCLK:
        case WM_MBUTTONDBLCLK: {
            SetFocus(hwnd);
            SetCapture(hwnd);
            const float x = static_cast<float>(GET_X_LPARAM(lParam));
            const float y = static_cast<float>(GET_Y_LPARAM(lParam));
            const uint8_t btn = (msg == WM_LBUTTONDOWN || msg == WM_LBUTTONDBLCLK)
                                    ? 0
                                    : ((msg == WM_RBUTTONDOWN || msg == WM_RBUTTONDBLCLK) ? 1 : 2);

            if (self->api.pointerButton)
            {
                self->api.pointerButton(self->runeInst, x, y, btn, 1);
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return 0;
        }

        case WM_LBUTTONUP:
        case WM_RBUTTONUP:
        case WM_MBUTTONUP: {
            const float x = static_cast<float>(GET_X_LPARAM(lParam));
            const float y = static_cast<float>(GET_Y_LPARAM(lParam));
            const uint8_t btn = msg == WM_LBUTTONUP ? 0 : (msg == WM_RBUTTONUP ? 1 : 2);

            // Release OS mouse capture BEFORE dispatching button-up handlers so modal dialogs or
            // slow callbacks never hold desktop-wide mouse capture.
            if (GetCapture() == hwnd && (wParam & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON)) == 0)
            {
                self->releasingCapture = true;
                ReleaseCapture();
                self->releasingCapture = false;
            }

            if (self->api.pointerButton)
            {
                self->api.pointerButton(self->runeInst, x, y, btn, 0);
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return 0;
        }

        case WM_CAPTURECHANGED:

            if (!self->releasingCapture && reinterpret_cast<HWND>(lParam) != hwnd)
            {
                if (self->api.pointerCancel)
                {
                    self->api.pointerCancel(self->runeInst);
                    cbWakeHost(self);
                }
            }

            return 0;

        case WM_MOUSEWHEEL:
        case WM_MOUSEHWHEEL: {
            POINT pt{GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam)};
            ScreenToClient(hwnd, &pt);
            const float notches = static_cast<float>(GET_WHEEL_DELTA_WPARAM(wParam)) / static_cast<float>(WHEEL_DELTA);
            const float dx = msg == WM_MOUSEHWHEEL ? -notches : 0.0f;
            const float dy = msg == WM_MOUSEWHEEL ? notches : 0.0f;

            if (self->api.wheel)
            {
                self->api.wheel(self->runeInst, static_cast<float>(pt.x), static_cast<float>(pt.y), dx, dy,
                                currentWin32Mods());
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return 0;
        }

        case WM_XBUTTONDOWN:
        case WM_XBUTTONDBLCLK: {
            SetFocus(hwnd);
            const float x = static_cast<float>(GET_X_LPARAM(lParam));
            const float y = static_cast<float>(GET_Y_LPARAM(lParam));
            const uint8_t btn = HIWORD(wParam) == XBUTTON1 ? 3 : 4;

            if (self->api.pointerButton)
            {
                self->api.pointerButton(self->runeInst, x, y, btn, 1);
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return TRUE;
        }

        case WM_XBUTTONUP: {
            const float x = static_cast<float>(GET_X_LPARAM(lParam));
            const float y = static_cast<float>(GET_Y_LPARAM(lParam));
            const uint8_t btn = HIWORD(wParam) == XBUTTON1 ? 3 : 4;

            if (self->api.pointerButton)
            {
                self->api.pointerButton(self->runeInst, x, y, btn, 0);
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return TRUE;
        }

        case WM_DROPFILES: {
            auto* hDrop = reinterpret_cast<HDROP>(wParam);
            const UINT count = DragQueryFileW(hDrop, 0xFFFFFFFFu, nullptr, 0);
            nlohmann::json paths = nlohmann::json::array();

            for (UINT i = 0; i < count; ++i)
            {
                const UINT len = DragQueryFileW(hDrop, i, nullptr, 0);

                if (len > 0)
                {
                    std::wstring buf(len + 1, L'\0');
                    DragQueryFileW(hDrop, i, buf.data(), len + 1);
                    buf.resize(len);
                    const int utf8Len = WideCharToMultiByte(CP_UTF8, 0, buf.c_str(), static_cast<int>(buf.size()),
                                                            nullptr, 0, nullptr, nullptr);

                    if (utf8Len > 0)
                    {
                        std::string u8(static_cast<size_t>(utf8Len), '\0');
                        WideCharToMultiByte(CP_UTF8, 0, buf.c_str(), static_cast<int>(buf.size()), u8.data(), utf8Len,
                                            nullptr, nullptr);
                        paths.push_back(std::move(u8));
                    }
                }
            }

            DragFinish(hDrop);

            if (!paths.empty() && self->api.pushMessage)
            {
                const nlohmann::json dropMsg = {{"type", "runeFilesDropped"}, {"paths", paths}};
                self->api.pushMessage(self->runeInst, dropMsg.dump().c_str());
                cbWakeHost(self);
            }

            return 0;
        }

        case WM_KEYDOWN:
        case WM_SYSKEYDOWN: {
            // Always allow Windows system shortcuts (Alt+F4, Alt+Space, Alt+Tab) and IME composition
            // keys (VK_PROCESSKEY) to behave natively via DefWindowProcW.
            if ((msg == WM_SYSKEYDOWN && (wParam == VK_F4 || wParam == VK_SPACE || wParam == VK_TAB)) ||
                wParam == VK_PROCESSKEY)
            {
                return DefWindowProcW(hwnd, msg, wParam, lParam);
            }

            const uint8_t mods = currentWin32Mods();
            const uint32_t vk = static_cast<uint32_t>(wParam);

            // Ask Rune whether it wants this key so DAW transport Space and host shortcuts pass through.
            if (self->api.takesKey != nullptr)
            {
                const uint32_t typed =
                    (vk == VK_SPACE) ? static_cast<uint32_t>(' ') : (MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) & 0xFFFFu);

                if (self->api.takesKey(self->runeInst, vk, mods, typed) == 0)
                {
                    return DefWindowProcW(hwnd, msg, wParam, lParam);
                }
            }

            const uint8_t repeat = (lParam & (1 << 30)) != 0 ? 1 : 0;

            if (self->api.key)
            {
                self->api.key(self->runeInst, vk, mods, 1, repeat);
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return msg == WM_SYSKEYDOWN ? DefWindowProcW(hwnd, msg, wParam, lParam) : 0;
        }

        case WM_KEYUP:
        case WM_SYSKEYUP: {
            if (self->api.key)
            {
                self->api.key(self->runeInst, static_cast<uint32_t>(wParam), currentWin32Mods(), 0, 0);
                cbWakeHost(self);
            }

            return msg == WM_SYSKEYUP ? DefWindowProcW(hwnd, msg, wParam, lParam) : 0;
        }

        case WM_CHAR: {
            if (wParam == VK_ESCAPE)
            {
                return 0;
            }

            if (self->api.onChar)
            {
                self->api.onChar(self->runeInst, static_cast<uint32_t>(wParam), currentWin32Mods());
            }

            if (self->owner)
            {
                self->owner->requestFrame();
            }

            return 0;
        }

        case WM_SETFOCUS:

            if (self->api.focus)
            {
                self->api.focus(self->runeInst, 1);
                cbWakeHost(self);
            }

            return 0;

        case WM_KILLFOCUS:

            if (self->api.focus)
            {
                self->api.focus(self->runeInst, 0);
                cbWakeHost(self);
            }

            return 0;

        case WM_SETCURSOR:

            if (LOWORD(lParam) == HTCLIENT && self->api.getCursor != nullptr)
            {
                LPCTSTR idc = IDC_ARROW;

                switch (self->api.getCursor(self->runeInst))
                {
                case 1:
                    idc = IDC_HAND;
                    break;
                case 2:
                    idc = IDC_IBEAM;
                    break;
                case 3:
                    idc = IDC_SIZEWE;
                    break;
                case 4:
                    idc = IDC_SIZENS;
                    break;
                case 5:
                    idc = IDC_SIZEALL;
                    break;
                case 6:
                    idc = IDC_NO;
                    break;
                default:
                    idc = IDC_ARROW;
                    break;
                }

                SetCursor(LoadCursor(nullptr, idc));
                return TRUE;
            }

            break;

        default:
            break;
        }

        return DefWindowProcW(hwnd, msg, wParam, lParam);
    }

    static HINSTANCE moduleInstance()
    {
        HMODULE hMod = nullptr;
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           reinterpret_cast<LPCWSTR>(&Impl::wndProc), &hMod);
        return hMod != nullptr ? hMod : GetModuleHandleW(nullptr);
    }

    static ATOM ensureWindowClass()
    {
        static ATOM atom = 0;

        if (atom == 0)
        {
            const HINSTANCE hInst = moduleInstance();
            wchar_t className[64]{};
            _snwprintf_s(className, _countof(className), _TRUNCATE, L"SoundshedRuneChildHost_%p",
                         static_cast<const void*>(hInst));
            WNDCLASSEXW wc{};
            wc.cbSize = sizeof(wc);
            wc.style = CS_OWNDC | CS_DBLCLKS;
            wc.lpfnWndProc = &Impl::wndProc;
            wc.hInstance = hInst;
            wc.hCursor = LoadCursor(nullptr, IDC_ARROW);
            wc.lpszClassName = className;
            atom = RegisterClassExW(&wc);
        }

        return atom;
    }
#endif
};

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
    return !runeCannotStart.load(std::memory_order_relaxed) && findRuneUiDll().existsAsFile();
}

void RuneUiEditor::prewarmAsync()
{
    if (runeCannotStart.load(std::memory_order_relaxed))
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
            runeCannotStart.store(true, std::memory_order_relaxed);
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
        g.drawFittedText("The Rune interface could not start on this computer.\n"
                         "Close this window and open it again to use the standard native interface.",
                         getLocalBounds().reduced(24), juce::Justification::centred, 4);
    }
}

void RuneUiEditor::resized()
{
    rememberEditorSize();
    placeChildWindow();
}

/// Physical pixels per unit the peer measures itself in.
static float peerScale(const juce::ComponentPeer& peer)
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
static float renderScale(const juce::Component& editor, const juce::ComponentPeer& peer)
{
    return std::max(1.0f, juce::Component::getApproximateScaleFactorForComponent(&editor) * peerScale(peer));
}

/// The editor's place in its window, in physical pixels.
static juce::Rectangle<int> pixelArea(const juce::Component& editor, const juce::ComponentPeer& peer)
{
    const auto area = (peer.getAreaCoveredBy(editor).toFloat() * peerScale(peer)).getSmallestIntegerContainer();
    return area.withSize(std::max(1, area.getWidth()), std::max(1, area.getHeight()));
}

void RuneUiEditor::idleTick()
{
    reportUiVisible(isShowing());

    if (std::exchange(mSwitchEditor, false))
    {
        // The standalone swaps to Nano Q. A plugin's window is the host's to close, so it stays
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

        if (mPeer != nullptr)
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
}

void RuneUiEditor::runeFailedToStart()
{
    juce::Logger::writeToLog("The Rune UI could not start; Nano Q is used instead");
    runeCannotStart.store(true, std::memory_order_relaxed);
    processorRef.setWebMessageCallback(this, nullptr);
    destroyChildWindow();
    mStartFailed = true;
    // From idleTick: this can run while the window that would swap the editor is being built.
    mSwitchEditor = true;
    repaint();
    notifyReadyToShow();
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

#if !JUCE_WINDOWS

// ── Input (macOS and Linux) ─────────────────────────────────────────────────
// The surface Rune draws into lets everything through to JUCE, which hands it over here.

void RuneUiEditor::movePointer(const juce::MouseEvent& e)
{
    if (mImpl->runeInst != nullptr && mImpl->api.pointerMove != nullptr)
    {
        const auto at = e.position * mImpl->placedScale;
        mImpl->api.pointerMove(mImpl->runeInst, at.x, at.y);
        Impl::cbWakeHost(mImpl.get());
    }
}

void RuneUiEditor::pressPointer(const juce::MouseEvent& e, bool down)
{
    if (mImpl->runeInst == nullptr || mImpl->api.pointerButton == nullptr)
    {
        return;
    }

    const auto at = e.position * mImpl->placedScale;
    uint8_t curMask = 0;

    if (e.mods.isLeftButtonDown())
    {
        curMask |= static_cast<uint8_t>(1u << (e.mods.isPopupMenu() ? 1u : 0u));
    }

    if (e.mods.isRightButtonDown())
    {
        curMask |= static_cast<uint8_t>(1u << 1u);
    }

    if (e.mods.isMiddleButtonDown())
    {
        curMask |= static_cast<uint8_t>(1u << 2u);
    }

    if (down)
    {
        uint8_t newlyPressed = static_cast<uint8_t>(curMask & ~mImpl->pressedButtonsMask);

        if (newlyPressed == 0)
        {
            newlyPressed = static_cast<uint8_t>(1u << runeButton(e.mods));
        }

        mImpl->pressedButtonsMask |= newlyPressed;

        for (uint8_t b = 0; b < 5; ++b)
        {
            if ((newlyPressed & (1u << b)) != 0)
            {
                mImpl->api.pointerButton(mImpl->runeInst, at.x, at.y, b, 1);
            }
        }
    }
    else
    {
        // JUCE reports remaining held buttons on mouseUp; fall back to releasing all tracked
        // buttons if curMask matches pressedButtonsMask (single-button release where mods still has it).
        uint8_t released = static_cast<uint8_t>(mImpl->pressedButtonsMask & ~curMask);

        if (released == 0)
        {
            released = mImpl->pressedButtonsMask != 0 ? mImpl->pressedButtonsMask
                                                      : static_cast<uint8_t>(1u << runeButton(e.mods));
        }

        mImpl->pressedButtonsMask = static_cast<uint8_t>(mImpl->pressedButtonsMask & ~released);

        for (uint8_t b = 0; b < 5; ++b)
        {
            if ((released & (1u << b)) != 0)
            {
                mImpl->api.pointerButton(mImpl->runeInst, at.x, at.y, b, 0);
            }
        }
    }

    requestFrame();
}

void RuneUiEditor::mouseMove(const juce::MouseEvent& e)
{
    movePointer(e);
}

void RuneUiEditor::mouseDrag(const juce::MouseEvent& e)
{
    movePointer(e);
}

void RuneUiEditor::mouseDown(const juce::MouseEvent& e)
{
    grabKeyboardFocus();
    pressPointer(e, true);
}

void RuneUiEditor::mouseUp(const juce::MouseEvent& e)
{
    pressPointer(e, false);
}

void RuneUiEditor::mouseExit(const juce::MouseEvent&)
{
    if (mImpl->runeInst != nullptr && mImpl->api.pointerLeave != nullptr)
    {
        mImpl->api.pointerLeave(mImpl->runeInst);
        requestFrame();
    }
}

void RuneUiEditor::mouseWheelMove(const juce::MouseEvent& e, const juce::MouseWheelDetails& wheel)
{
    if (mImpl->runeInst == nullptr || mImpl->api.wheel == nullptr)
    {
        return;
    }

    // Back to notches from the factors JUCE multiplies by: 50/256 a notch on Linux, 10/256 a line
    // on macOS, and 0.5/256 a point for a trackpad, 48 of which Rune scrolls for a notch.
    #if JUCE_MAC
    const float notches = wheel.isSmooth ? 256.0f / (0.5f * 48.0f) : 256.0f / 10.0f;
    #else
    const float notches = 256.0f / 50.0f;
    #endif
    const auto at = e.position * mImpl->placedScale;
    const uint8_t mods = static_cast<uint8_t>(runeMods(e.mods) | (wheel.isSmooth ? 0x10u : 0u));
    mImpl->api.wheel(mImpl->runeInst, at.x, at.y, wheel.deltaX * notches, wheel.deltaY * notches, mods);
    requestFrame();
}

bool RuneUiEditor::keyPressed(const juce::KeyPress& key)
{
    if (mImpl->runeInst == nullptr || mImpl->api.key == nullptr)
    {
        return false;
    }

    const int code = key.getKeyCode();
    const auto mods = runeMods(key.getModifiers());

    // A key Rune has no use for goes back to the host: the menu's shortcuts (Cmd+Q, Cmd+W) and,
    // in a DAW, Space for its transport.
    if (mImpl->api.takesKey(mImpl->runeInst, virtualKeyFor(code), mods,
                            static_cast<uint32_t>(key.getTextCharacter())) == 0)
    {
        return false;
    }

    if (const auto vk = virtualKeyFor(code); vk != 0)
    {
        const bool repeat = std::find(mImpl->keysDown.begin(), mImpl->keysDown.end(), code) != mImpl->keysDown.end();

        if (!repeat)
        {
            mImpl->keysDown.push_back(code);
        }

        mImpl->api.key(mImpl->runeInst, vk, mods, 1, repeat ? 1 : 0);
    }

    // What the key types, if it is not a shortcut. Option types characters on a Mac; Alt does not
    // on Linux, where AltGr, which does, is a modifier JUCE leaves out.
    const auto typed = key.getTextCharacter();
    #if JUCE_MAC
    const bool shortcut = key.getModifiers().isCtrlDown() || key.getModifiers().isCommandDown();
    #else
    const bool shortcut = key.getModifiers().isCtrlDown() || key.getModifiers().isAltDown();
    #endif

    if (!shortcut && typed >= 0x20 && typed != 0x7F && mImpl->api.onChar != nullptr)
    {
        const auto text = juce::String::charToString(typed);

        for (const auto* unit = text.toUTF16().getAddress(); *unit != 0; ++unit)
        {
            mImpl->api.onChar(mImpl->runeInst, static_cast<uint16_t>(*unit), mods);
        }
    }

    requestFrame();
    return true;
}

bool RuneUiEditor::keyStateChanged(bool isKeyDown)
{
    if (!isKeyDown)
    {
        mImpl->releaseKeys(false);
    }

    return false;
}

void RuneUiEditor::focusGained(FocusChangeType)
{
    setRuneFocus(true);
}

void RuneUiEditor::focusLost(FocusChangeType)
{
    mImpl->pressedButtonsMask = 0;

    if (mImpl->runeInst != nullptr && mImpl->api.pointerCancel != nullptr)
    {
        mImpl->api.pointerCancel(mImpl->runeInst);
    }

    mImpl->releaseKeys(true);
    setRuneFocus(false);
}

void RuneUiEditor::setRuneFocus(bool focused)
{
    if (mImpl->runeInst != nullptr && mImpl->api.focus != nullptr)
    {
        mImpl->api.focus(mImpl->runeInst, focused ? 1 : 0);
        Impl::cbWakeHost(mImpl.get());
    }
}

bool RuneUiEditor::isInterestedInFileDrag(const juce::StringArray&)
{
    return mImpl->runeInst != nullptr;
}

void RuneUiEditor::filesDropped(const juce::StringArray& files, int, int)
{
    if (mImpl->runeInst == nullptr || files.isEmpty())
    {
        return;
    }

    nlohmann::json paths = nlohmann::json::array();

    for (const auto& file : files)
    {
        paths.push_back(file.toStdString());
    }

    const nlohmann::json message = {{"type", "runeFilesDropped"}, {"paths", paths}};
    mImpl->api.pushMessage(mImpl->runeInst, message.dump().c_str());
    Impl::cbWakeHost(mImpl.get());
}

void RuneUiEditor::showRuneCursor()
{
    if (mImpl->api.getCursor == nullptr)
    {
        return;
    }

    const auto shown = mImpl->api.getCursor(mImpl->runeInst);

    if (shown == mImpl->shownCursor)
    {
        return;
    }

    mImpl->shownCursor = shown;

    // rune_ui_get_cursor's numbers. JUCE has no "not allowed" (6), which stays an arrow.
    switch (shown)
    {
    case 1:
        setMouseCursor(juce::MouseCursor::PointingHandCursor);
        break;
    case 2:
        setMouseCursor(juce::MouseCursor::IBeamCursor);
        break;
    case 3:
        setMouseCursor(juce::MouseCursor::LeftRightResizeCursor);
        break;
    case 4:
        setMouseCursor(juce::MouseCursor::UpDownResizeCursor);
        break;
    case 5:
        setMouseCursor(juce::MouseCursor::UpDownLeftRightResizeCursor);
        break;
    default:
        setMouseCursor(juce::MouseCursor::NormalCursor);
        break;
    }
}

#endif

#if JUCE_WINDOWS
bool RuneUiEditor::keyPressed(const juce::KeyPress& key)
{
    if (mImpl->runeInst == nullptr || mImpl->api.key == nullptr)
    {
        return false;
    }

    const int code = key.getKeyCode();
    const auto mods = runeMods(key.getModifiers());
    const auto vk = virtualKeyFor(code);

    if (mImpl->api.takesKey != nullptr &&
        mImpl->api.takesKey(mImpl->runeInst, vk, mods, static_cast<uint32_t>(key.getTextCharacter())) == 0)
    {
        return false;
    }

    if (vk != 0)
    {
        mImpl->api.key(mImpl->runeInst, vk, mods, 1, 0);
        mImpl->api.key(mImpl->runeInst, vk, mods, 0, 0);
    }

    const auto typed = key.getTextCharacter();
    const bool shortcut = key.getModifiers().isCtrlDown() || key.getModifiers().isAltDown();

    if (!shortcut && typed >= 0x20 && typed != 0x7F && mImpl->api.onChar != nullptr)
    {
        const auto text = juce::String::charToString(typed);

        for (const auto* unit = text.toUTF16().getAddress(); *unit != 0; ++unit)
        {
            mImpl->api.onChar(mImpl->runeInst, static_cast<uint16_t>(*unit), mods);
        }
    }

    requestFrame();
    return true;
}

void RuneUiEditor::focusGained(FocusChangeType)
{
    if (mImpl->childHwnd != nullptr && GetFocus() != mImpl->childHwnd)
    {
        SetFocus(mImpl->childHwnd);
    }
}
#endif

void RuneUiEditor::drawFrame()
{
    if (mImpl->runeInst != nullptr && mImpl->api.frame != nullptr)
    {
        mImpl->refreshFree = false;
        // Cleared first, so a wake that arrives during the frame asks for another.
        mImpl->frameDue.store(false, std::memory_order_release);
        constexpr uint32_t animatingFlag = 2;
        mImpl->animating = (mImpl->api.frame(mImpl->runeInst) & animatingFlag) != 0;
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
