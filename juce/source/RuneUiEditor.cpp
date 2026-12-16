#include "RuneUiEditor.h"

#include "PluginProcessorAdapter.h"
#include "net/Http.h"
#include "util/Base64.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

#include <nlohmann/json.hpp>

#include <atomic>
#include <cstring>
#include <mutex>
#include <string>
#include <vector>

#if JUCE_WINDOWS
    #include <windows.h>
    #include <windowsx.h>
    #include <shellapi.h>
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
        #include <wrl.h>
        #include <WebView2.h>
        #include <WebView2EnvironmentOptions.h>
    #endif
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
    using FnCreate = void* (*)(void* hwnd, void* hinstance, float w, float h, float scale, const char* asset_root,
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
    using FnFocus = void (*)(void* inst, uint8_t focused);
    using FnGetCursor = uint32_t (*)(void* inst);
}

struct RuneApi
{
    juce::DynamicLibrary lib;
    FnAbiVersion abiVersion = nullptr;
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
    FnFocus focus = nullptr;
    FnGetCursor getCursor = nullptr;

    bool load(const juce::File& dllFile)
    {
        if (!dllFile.existsAsFile() || !lib.open(dllFile.getFullPathName()))
        {
            return false;
        }

        abiVersion = reinterpret_cast<FnAbiVersion>(lib.getFunction("rune_ui_abi_version"));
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
        focus = reinterpret_cast<FnFocus>(lib.getFunction("rune_ui_focus"));
        getCursor = reinterpret_cast<FnGetCursor>(lib.getFunction("rune_ui_get_cursor"));
        return abiVersion != nullptr && abiVersion() == 1 && create != nullptr && destroy != nullptr &&
               pushMessage != nullptr && resize != nullptr && frame != nullptr && wakeAfter != nullptr;
    }
};

juce::File findRuneUiDll()
{
#if JUCE_WINDOWS
    const juce::String dllName = "soundshed_nano_rune_ui.dll";

    if (const auto envPath = juce::SystemStats::getEnvironmentVariable("SOUNDSHED_RUNE_UI_DLL", {});
        envPath.isNotEmpty())
    {
        juce::File f(envPath);

        if (f.existsAsFile())
        {
            return f;
        }
    }

    const auto exeDir = juce::File::getSpecialLocation(juce::File::currentExecutableFile).getParentDirectory();

    if (auto f = exeDir.getChildFile(dllName); f.existsAsFile())
    {
        return f;
    }

    #ifdef SOUNDSHED_RUNE_UI_DEV_DLL_DIR
    {
        juce::File devRel(juce::String::fromUTF8(SOUNDSHED_RUNE_UI_DEV_DLL_DIR));

        if (auto f = devRel.getChildFile(dllName); f.existsAsFile())
        {
            return f;
        }

        if (auto f = devRel.getSiblingFile("debug").getChildFile(dllName); f.existsAsFile())
        {
            return f;
        }
    }
    #endif

    // Walk up from executable dir to handle running out of Builds/.../Standalone
    auto dir = exeDir;

    for (int i = 0; i < 6; ++i)
    {
        if (auto f = dir.getChildFile("nano-rune/target/release").getChildFile(dllName); f.existsAsFile())
        {
            return f;
        }

        if (auto f = dir.getChildFile("nano-rune/target/debug").getChildFile(dllName); f.existsAsFile())
        {
            return f;
        }

        auto parent = dir.getParentDirectory();

        if (parent == dir)
        {
            break;
        }

        dir = parent;
    }

#endif
    return {};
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
#if JUCE_WINDOWS
    HWND childHwnd = nullptr;
    bool trackingMouse = false;
    bool releasingCapture = false;
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
    Microsoft::WRL::ComPtr<ICoreWebView2Controller> ytController;
    Microsoft::WRL::ComPtr<ICoreWebView2> ytWebView;
    bool ytInitStarted = false;
    std::string ytUrl;
    std::string ytNavigatedUrl;
    float ytX = 0.0f;
    float ytY = 0.0f;
    float ytW = 360.0f;
    float ytH = 202.0f;
    bool ytVisible = false;

    void applyYouTubeWebViewState()
    {
        if (ytController == nullptr || ytWebView == nullptr || childHwnd == nullptr)
        {
            return;
        }

        const float dpi = static_cast<float>(GetDpiForWindow(childHwnd)) / 96.0f;
        const float scale = dpi > 0.5f ? dpi : 1.0f;
        RECT bounds{};
        bounds.left = static_cast<LONG>(ytX * scale);
        bounds.top = static_cast<LONG>(ytY * scale);
        bounds.right = static_cast<LONG>((ytX + std::max(1.0f, ytW)) * scale);
        bounds.bottom = static_cast<LONG>((ytY + std::max(1.0f, ytH)) * scale);
        ytController->put_Bounds(bounds);
        ytController->put_IsVisible((ytVisible && !ytUrl.empty()) ? TRUE : FALSE);
        const std::string target = ytUrl.empty() ? "about:blank" : ytUrl;

        if (target != ytNavigatedUrl)
        {
            ytNavigatedUrl = target;
            ytWebView->Navigate(juce::String::fromUTF8(target.c_str()).toWideCharPointer());
        }
    }

    void updateYouTubePlayer(const std::string& url, float x, float y, float w, float h, bool visible)
    {
        ytUrl = url;
        ytX = x;
        ytY = y;
        ytW = w;
        ytH = h;
        ytVisible = visible;

        if (ytController != nullptr)
        {
            applyYouTubeWebViewState();
            return;
        }

        if (ytInitStarted || url.empty() || childHwnd == nullptr)
        {
            return;
        }

        ytInitStarted = true;
        auto opts = Microsoft::WRL::Make<CoreWebView2EnvironmentOptions>();
        opts->put_AdditionalBrowserArguments(L"--autoplay-policy=no-user-gesture-required");
        const auto dataDir = juce::File::getSpecialLocation(juce::File::userApplicationDataDirectory)
                                 .getChildFile("Soundshed Guitar")
                                 .getChildFile("RuneWebView2");
        dataDir.createDirectory();
        auto aliveFlag = alive;
        CreateCoreWebView2EnvironmentWithOptions(
            nullptr, dataDir.getFullPathName().toWideCharPointer(), opts.Get(),
            Microsoft::WRL::Callback<ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler>(
                [this, aliveFlag](HRESULT res, ICoreWebView2Environment* env) -> HRESULT {
                    if (!aliveFlag->load(std::memory_order_acquire) || FAILED(res) || env == nullptr ||
                        childHwnd == nullptr)
                    {
                        return S_OK;
                    }

                    env->CreateCoreWebView2Controller(
                        childHwnd,
                        Microsoft::WRL::Callback<ICoreWebView2CreateCoreWebView2ControllerCompletedHandler>(
                            [this, aliveFlag](HRESULT made, ICoreWebView2Controller* ctrl) -> HRESULT {
                                if (!aliveFlag->load(std::memory_order_acquire))
                                {
                                    if (ctrl != nullptr)
                                    {
                                        ctrl->Close();
                                    }

                                    return S_OK;
                                }

                                if (FAILED(made) || ctrl == nullptr)
                                {
                                    return S_OK;
                                }

                                ytController = ctrl;
                                ytController->get_CoreWebView2(&ytWebView);

                                if (ytWebView != nullptr)
                                {
                                    Microsoft::WRL::ComPtr<ICoreWebView2Settings> settings;

                                    if (SUCCEEDED(ytWebView->get_Settings(&settings)) && settings != nullptr)
                                    {
                                        settings->put_AreDefaultContextMenusEnabled(FALSE);
                                        settings->put_AreDevToolsEnabled(FALSE);
                                        settings->put_IsStatusBarEnabled(FALSE);
                                    }

                                    EventRegistrationToken tok{};
                                    ytWebView->add_NewWindowRequested(
                                        Microsoft::WRL::Callback<ICoreWebView2NewWindowRequestedEventHandler>(
                                            [](ICoreWebView2*,
                                               ICoreWebView2NewWindowRequestedEventArgs* args) -> HRESULT {
                                                LPWSTR uri = nullptr;

                                                if (SUCCEEDED(args->get_Uri(&uri)) && uri != nullptr)
                                                {
                                                    juce::URL(juce::String(uri)).launchInDefaultBrowser();
                                                    CoTaskMemFree(uri);
                                                }

                                                args->put_Handled(TRUE);
                                                return S_OK;
                                            })
                                            .Get(),
                                        &tok);
                                }

                                applyYouTubeWebViewState();
                                return S_OK;
                            })
                            .Get());
                    return S_OK;
                })
                .Get());
    }
    #endif
#endif
    std::shared_ptr<std::atomic<bool>> alive = std::make_shared<std::atomic<bool>>(true);
    std::atomic<bool> wakePending{false};
    /// Something changed since the last frame. Set from any thread; pumpFrame() clears it.
    std::atomic<bool> frameDue{true};
    /// The last frame left something moving, so the next tick draws again.
    bool animating = false;
    /// When Rune's next timer is due (Time::getMillisecondCounterHiRes()), or negative for none.
    double wakeAtMs = -1.0;

    /// Whether the idle tick has a frame to draw. A frame always waits for the display, so drawing
    /// on every tick holds the message thread the whole time.
    [[nodiscard]] bool needsFrame() const
    {
        return animating || frameDue.load(std::memory_order_acquire) ||
               (wakeAtMs >= 0.0 && juce::Time::getMillisecondCounterHiRes() >= wakeAtMs);
    }

    static void cbSendToEngine(void* ud, const char* jsonUtf8)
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

    static void cbHttpRequest(void* ud, const char* requestId, const char* method, const char* url,
                              const char* headersJson, const uint8_t* body, int32_t bodyLen, int32_t asBinary)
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
                {"sessionId", res.Header("x-session-id")},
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
                        implPtr->owner->pumpFrame();
                    }
                }
            });
        });
    }

    static void cbOpenUrl(void* /*ud*/, const char* urlUtf8)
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

    static int32_t cbResolveLayoutImage(void* ud, const char* imageId, char* outBuf, int32_t outCap)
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

            if (!fileName.empty() && fileName.find('/') == std::string::npos && fileName.find('\\') == std::string::npos
                && fileName.find("..") == std::string::npos)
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
        const auto n = static_cast<int32_t>(std::min<size_t>(utf8.size(), static_cast<size_t>(outCap - 1)));
        std::memcpy(outBuf, utf8.data(), static_cast<size_t>(n));
        outBuf[n] = '\0';
        return n;
    }

    static void cbWakeHost(void* ud)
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

            // A click, key or tick may have drawn it since.
            if (self->owner != nullptr && self->frameDue.load(std::memory_order_acquire))
            {
                self->owner->pumpFrame();
            }
        });

        if (!posted)
        {
            // The idle tick draws it instead.
            self->wakePending.store(false, std::memory_order_release);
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
            // Keep Tab, Shift+Tab, Arrow keys, Enter, and Escape inside Rune for keyboard navigation.
            return DLGC_WANTALLKEYS;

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

            // Coalesce high-frequency pointer moves (up to 1000 Hz) onto the message loop instead of
            // blocking every WM_MOUSEMOVE with a synchronous GPU submit.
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
                self->owner->pumpFrame();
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
                self->owner->pumpFrame();
            }

            return 0;
        }

        case WM_LBUTTONUP:
        case WM_RBUTTONUP:
        case WM_MBUTTONUP: {
            const float x = static_cast<float>(GET_X_LPARAM(lParam));
            const float y = static_cast<float>(GET_Y_LPARAM(lParam));
            const uint8_t btn = msg == WM_LBUTTONUP ? 0 : (msg == WM_RBUTTONUP ? 1 : 2);

            if (self->api.pointerButton)
            {
                self->api.pointerButton(self->runeInst, x, y, btn, 0);
            }

            if (GetCapture() == hwnd && (wParam & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON)) == 0)
            {
                self->releasingCapture = true;
                ReleaseCapture();
                self->releasingCapture = false;
            }

            if (self->owner)
            {
                self->owner->pumpFrame();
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
                self->owner->pumpFrame();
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
                self->owner->pumpFrame();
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
                self->owner->pumpFrame();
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
            // Always allow Windows system shortcuts (Alt+F4, Alt+Space, Alt+Tab) to behave natively.
            if (msg == WM_SYSKEYDOWN && (wParam == VK_F4 || wParam == VK_SPACE || wParam == VK_TAB))
            {
                return DefWindowProcW(hwnd, msg, wParam, lParam);
            }

            const uint8_t repeat = (lParam & (1 << 30)) != 0 ? 1 : 0;

            if (self->api.key)
            {
                self->api.key(self->runeInst, static_cast<uint32_t>(wParam), currentWin32Mods(), 1, repeat);
            }

            if (self->owner)
            {
                self->owner->pumpFrame();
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
            if (self->api.onChar)
            {
                self->api.onChar(self->runeInst, static_cast<uint32_t>(wParam), currentWin32Mods());
            }

            if (self->owner)
            {
                self->owner->pumpFrame();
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

    static ATOM ensureWindowClass()
    {
        static ATOM atom = 0;

        if (atom == 0)
        {
            WNDCLASSEXW wc{};
            wc.cbSize = sizeof(wc);
            wc.style = CS_OWNDC | CS_DBLCLKS;
            wc.lpfnWndProc = &Impl::wndProc;
            wc.hInstance = GetModuleHandleW(nullptr);
            wc.hCursor = LoadCursor(nullptr, IDC_ARROW);
            wc.lpszClassName = L"SoundshedRuneChildHost";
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
    return findRuneUiDll().existsAsFile();
}

RuneUiEditor* RuneUiEditor::tryCreate(PluginProcessorAdapter& processor)
{
#if JUCE_WINDOWS
    const auto dll = findRuneUiDll();

    if (!dll.existsAsFile())
    {
        return nullptr;
    }

    auto impl = std::make_unique<Impl>();

    if (!impl->api.load(dll))
    {
        return nullptr;
    }

    impl->processor = &processor;
    impl->httpWorkers = std::make_unique<guitarfx::net::HttpWorkers>(guitarfx::net::MakePlatformTransport(), 4);
    return new RuneUiEditor(processor, std::move(impl));
#else
    juce::ignoreUnused(processor);
    return nullptr;
#endif
}

RuneUiEditor::RuneUiEditor(PluginProcessorAdapter& processor, std::unique_ptr<Impl> impl)
    : SoundshedEditorBase(processor, SizeLimits{640, 400, 8192, 8192, 1280, 800}), mImpl(std::move(impl))
{
    mImpl->owner = this;
    setOpaque(true);
    applyInitialEditorSize();
    mPlacement = std::make_unique<Placement>(*this);

    if (isShowing())
    {
        attachToPeer();
    }
}

RuneUiEditor::~RuneUiEditor()
{
    mImpl->alive->store(false, std::memory_order_release);
    mPlacement.reset();
    detachFromPeer();
    mImpl->httpWorkers.reset();
}

void RuneUiEditor::paint(juce::Graphics& g)
{
    g.fillAll(juce::Colour(0xff141519));
}

void RuneUiEditor::resized()
{
    rememberEditorSize();
    placeChildWindow();
}

void RuneUiEditor::idleTick()
{
    reportUiVisible(isShowing());

    if (isShowing() && mImpl->needsFrame())
    {
        pumpFrame();
    }
}

void RuneUiEditor::attachToPeer()
{
    auto* peer = getPeer();

    if (peer != mPeer)
    {
        detachFromPeer();
        mPeer = peer;

#if JUCE_WINDOWS

        if (mPeer != nullptr)
        {
            Impl::ensureWindowClass();
            const float scale = static_cast<float>(std::max(1.0, mPeer->getPlatformScaleFactor()));
            const auto area = (mPeer->getAreaCoveredBy(*this).toFloat() * scale).getSmallestIntegerContainer();
            const int w = std::max(1, area.getWidth());
            const int h = std::max(1, area.getHeight());

            auto* parentHwnd = static_cast<HWND>(mPeer->getNativeHandle());
            mImpl->childHwnd = CreateWindowExW(
                0, L"SoundshedRuneChildHost", L"", WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                area.getX(), area.getY(), w, h, parentHwnd, nullptr, GetModuleHandleW(nullptr), nullptr);

            if (mImpl->childHwnd != nullptr)
            {
                SetWindowLongPtrW(mImpl->childHwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(mImpl.get()));
                DragAcceptFiles(mImpl->childHwnd, TRUE);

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
                processorRef.setWebMessageCallback([impl = mImpl.get()](const juce::String& message) {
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
                mImpl->runeInst =
                    mImpl->api.create(mImpl->childHwnd, GetModuleHandleW(nullptr), static_cast<float>(w) / scale,
                                      static_cast<float>(h) / scale, scale, assetRoot.c_str(), &cbs);

                if (mImpl->runeInst != nullptr)
                {
                    std::vector<std::string> buffered;
                    {
                        std::lock_guard<std::mutex> lock(mImpl->pendingMsgMutex);
                        buffered.swap(mImpl->pendingMessages);
                    }

                    for (const auto& msg : buffered)
                    {
                        mImpl->api.pushMessage(mImpl->runeInst, msg.c_str());
                    }

                    pumpFrame();
                    notifyReadyToShow();
                }
            }
        }

#endif
    }

    placeChildWindow();
}

void RuneUiEditor::detachFromPeer()
{
    processorRef.setWebMessageCallback(nullptr);

    if (mImpl->runeInst != nullptr)
    {
        mImpl->api.destroy(mImpl->runeInst);
        mImpl->runeInst = nullptr;
    }

#if JUCE_WINDOWS
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2

    if (mImpl->ytController != nullptr)
    {
        mImpl->ytController->Close();
        mImpl->ytController.Reset();
    }

    mImpl->ytWebView.Reset();
    mImpl->ytInitStarted = false;
    #endif

    if (mImpl->childHwnd != nullptr)
    {
        SetWindowLongPtrW(mImpl->childHwnd, GWLP_USERDATA, 0);
        DestroyWindow(mImpl->childHwnd);
        mImpl->childHwnd = nullptr;
        mImpl->trackingMouse = false;
    }

#endif
}

void RuneUiEditor::placeChildWindow()
{
#if JUCE_WINDOWS

    if (mImpl->childHwnd == nullptr || mPeer == nullptr)
    {
        return;
    }

    const float scale = static_cast<float>(std::max(1.0, mPeer->getPlatformScaleFactor()));
    const auto area = (mPeer->getAreaCoveredBy(*this).toFloat() * scale).getSmallestIntegerContainer();
    const int w = std::max(1, area.getWidth());
    const int h = std::max(1, area.getHeight());
    SetWindowPos(mImpl->childHwnd, nullptr, area.getX(), area.getY(), w, h,
                 SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER);
    ShowWindow(mImpl->childHwnd, isShowing() ? SW_SHOWNA : SW_HIDE);

    if (mImpl->runeInst != nullptr)
    {
        POINT origin{0, 0};
        ClientToScreen(mImpl->childHwnd, &origin);

        if (mImpl->api.setOrigin)
        {
            mImpl->api.setOrigin(mImpl->runeInst, origin.x, origin.y);
        }

        mImpl->api.resize(mImpl->runeInst, static_cast<float>(w) / scale, static_cast<float>(h) / scale, scale);
        pumpFrame();
        // That frame covered the whole window, so it needs no WM_PAINT for the resize as well.
        ValidateRect(mImpl->childHwnd, nullptr);
    }

#endif
}

void RuneUiEditor::pumpFrame()
{
    if (mImpl->runeInst != nullptr && mImpl->api.frame != nullptr)
    {
        // Cleared first, so a wake that arrives during the frame asks for another.
        mImpl->frameDue.store(false, std::memory_order_release);
        constexpr uint32_t animatingFlag = 2;
        mImpl->animating = (mImpl->api.frame(mImpl->runeInst) & animatingFlag) != 0;
        const double wakeAfter = mImpl->api.wakeAfter(mImpl->runeInst);
        mImpl->wakeAtMs = wakeAfter >= 0.0 ? juce::Time::getMillisecondCounterHiRes() + wakeAfter * 1000.0 : -1.0;
    }
}

void RuneUiEditor::openSettings()
{
    if (mImpl && mImpl->runeInst != nullptr && mImpl->api.pushMessage != nullptr)
    {
        mImpl->api.pushMessage(mImpl->runeInst, R"({"type":"openSettings"})");
        pumpFrame();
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
        pumpFrame();
    }
}
