#pragma once

#if defined(_WIN32)

#include "Win32WebView2Base.h"
#include "i18n/TabViewerPage.h"

#include <wrl.h>
#include <WebView2.h>
#include <WebView2EnvironmentOptions.h>

#include <nlohmann/json.hpp>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <functional>
#include <memory>
#include <string>
#include <vector>

namespace soundshed
{

/// Shared Win32 WebView2 alphaTab tablature host used by both the standalone RuneBridge
/// and the embedded JUCE RuneUiEditor host. The page is Nano Q's too (i18n/TabViewerPage.h).
class Win32PracticeTabWebView
{
  public:
    using MessageFn = std::function<void(const std::string&)>;

    /// Locates the directory containing `alphaTab.min.js`, `tabViewer.js` and `font/Bravura.woff2`
    /// relative to a Rune `assetRoot` (either `resources/ui`, `resources`, or `core/ui`).
    static std::filesystem::path FindAlphaTabDir(const std::filesystem::path& assetRoot)
    {
        std::vector<std::filesystem::path> candidates;

        if (!assetRoot.empty())
        {
            candidates.push_back(assetRoot / "dist" / "vendor" / "alphatab");
            candidates.push_back(assetRoot / "ui" / "dist" / "vendor" / "alphatab");
            candidates.push_back(assetRoot / "alphatab");
            candidates.push_back(assetRoot / "ui" / "alphatab");
            if (assetRoot.has_parent_path())
            {
                const auto parent = assetRoot.parent_path();
                candidates.push_back(parent / "ui" / "dist" / "vendor" / "alphatab");
                candidates.push_back(parent / "core" / "ui" / "dist" / "vendor" / "alphatab");
                candidates.push_back(parent / "ui" / "alphatab");
            }
        }

        for (const auto& dir : candidates)
        {
            if (guitarfx::IsTabViewerFolder(dir))
            {
                return dir;
            }
        }

        return {};
    }

    Win32PracticeTabWebView(HWND parent, const std::filesystem::path& dataFolder,
                            const std::filesystem::path& alphaTabDir, MessageFn onMessage, bool initCom = false)
        : mParent(parent), mAlphaTabDir(alphaTabDir), mOnMessage(std::move(onMessage)), mCom(initCom)
    {
        using Microsoft::WRL::Callback;

        win32_wv2::EnsureClipChildren(mParent);

        if (mAlphaTabDir.empty())
        {
            NotifyUnavailable();
            return;
        }

        auto opts = Microsoft::WRL::Make<CoreWebView2EnvironmentOptions>();
        std::error_code ec;
        std::filesystem::create_directories(dataFolder, ec);

        auto alive = mAlive;
        const HRESULT hr = CreateCoreWebView2EnvironmentWithOptions(
            nullptr, dataFolder.wstring().c_str(), opts.Get(),
            Callback<ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler>(
                [this, alive](HRESULT res, ICoreWebView2Environment* env) -> HRESULT {
                    if (!alive->load(std::memory_order_acquire) || mParent == nullptr || !IsWindow(mParent))
                    {
                        return S_OK;
                    }
                    if (FAILED(res) || env == nullptr)
                    {
                        NotifyUnavailable();
                        return S_OK;
                    }
                    env->CreateCoreWebView2Controller(
                        mParent,
                        Callback<ICoreWebView2CreateCoreWebView2ControllerCompletedHandler>(
                            [this, alive](HRESULT made, ICoreWebView2Controller* ctrl) -> HRESULT {
                                if (!alive->load(std::memory_order_acquire) || mParent == nullptr || !IsWindow(mParent))
                                {
                                    if (ctrl != nullptr)
                                    {
                                        ctrl->Close();
                                    }
                                    return S_OK;
                                }
                                if (FAILED(made) || ctrl == nullptr)
                                {
                                    NotifyUnavailable();
                                    return S_OK;
                                }
                                mController = ctrl;
                                mController->get_CoreWebView2(&mWebView);
                                if (mWebView == nullptr)
                                {
                                    NotifyUnavailable();
                                    return S_OK;
                                }

                                Microsoft::WRL::ComPtr<ICoreWebView2Settings> settings;
                                if (SUCCEEDED(mWebView->get_Settings(&settings)) && settings != nullptr)
                                {
                                    settings->put_AreDefaultContextMenusEnabled(FALSE);
                                    settings->put_AreDevToolsEnabled(FALSE);
                                    settings->put_IsStatusBarEnabled(FALSE);
                                    settings->put_IsZoomControlEnabled(FALSE);
                                }

                                Microsoft::WRL::ComPtr<ICoreWebView2Controller2> ctrl2;
                                if (SUCCEEDED(mController.As(&ctrl2)) && ctrl2 != nullptr)
                                {
                                    ctrl2->put_DefaultBackgroundColor(COREWEBVIEW2_COLOR{255, 253, 253, 251});
                                }

                                Microsoft::WRL::ComPtr<ICoreWebView2_3> view3;
                                if (SUCCEEDED(mWebView.As(&view3)) && view3 != nullptr)
                                {
                                    view3->SetVirtualHostNameToFolderMapping(
                                        L"rune-alphatab.local", mAlphaTabDir.wstring().c_str(),
                                        COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW);
                                }

                                if (SUCCEEDED(mWebView->add_WebMessageReceived(
                                        Callback<ICoreWebView2WebMessageReceivedEventHandler>(
                                            [this, alive](ICoreWebView2*,
                                                          ICoreWebView2WebMessageReceivedEventArgs* args) -> HRESULT {
                                                if (!alive->load(std::memory_order_acquire))
                                                {
                                                    return S_OK;
                                                }
                                                LPWSTR raw = nullptr;
                                                if (SUCCEEDED(args->TryGetWebMessageAsString(&raw)) && raw != nullptr)
                                                {
                                                    const std::string msg = win32_wv2::WideToUtf8(raw);
                                                    CoTaskMemFree(raw);
                                                    HandleJsMessage(msg);
                                                }
                                                return S_OK;
                                            })
                                            .Get(),
                                        &mWebMsgToken)))
                                {
                                    mHasWebMsgToken = true;
                                }

                                ApplyBounds();
                                mWebView->NavigateToString(
                                    win32_wv2::Utf8ToWide(guitarfx::TabViewerHtml("https://rune-alphatab.local/"))
                                        .c_str());
                                return S_OK;
                            })
                            .Get());
                    return S_OK;
                })
                .Get());
        if (FAILED(hr))
        {
            NotifyUnavailable();
        }
    }

    ~Win32PracticeTabWebView()
    {
        mAlive->store(false, std::memory_order_release);
        if (mWebView != nullptr && mHasWebMsgToken)
        {
            mWebView->remove_WebMessageReceived(mWebMsgToken);
            mHasWebMsgToken = false;
        }
        if (mController != nullptr)
        {
            mController->Close();
            mController.Reset();
        }
        mWebView.Reset();
    }

    void HandleCommand(const nlohmann::json& cmd)
    {
        const std::string action = cmd.value("action", std::string{});
        if (action == "bounds")
        {
            mX = cmd.value("x", 0.0f);
            mY = cmd.value("y", 0.0f);
            mW = cmd.value("w", 0.0f);
            mH = cmd.value("h", 0.0f);
            mVisible = cmd.value("visible", false) && mW >= 40.0f && mH >= 40.0f;
            ApplyBounds();
        }
        else if (action == "load")
        {
            mPendingGen = cmd.value("generation", static_cast<uint64_t>(0));
            mPendingData = cmd.value("data", std::string{});
            mPendingTrackIdx = cmd.value("trackIdx", 0);
            mPendingStaves = cmd.value("staves", std::string("tab"));
            mPendingPoints = cmd.value("syncPoints", nlohmann::json::array());
            PushPendingScore();
        }
        else if (action == "setTrack")
        {
            mPendingTrackIdx = cmd.value("trackIdx", 0);
            ForwardOnceLoaded(cmd);
        }
        else if (action == "setStaves")
        {
            mPendingStaves = cmd.value("staves", std::string("tab"));
            ForwardOnceLoaded(cmd);
        }
        else if (action == "setPoints")
        {
            mPendingPoints = cmd.value("syncPoints", nlohmann::json::array());
            ForwardOnceLoaded(cmd);
        }
        else if (action == "tick")
        {
            mLastTick = cmd;
            ForwardOnceLoaded(cmd);
        }
        else if (action == "clear")
        {
            mPendingData.clear();
            mPendingGen = 0;
            mLoadedGen = 0;
            mVisible = false;
            ApplyBounds();
            if (mPageReady)
            {
                EvalJs(guitarfx::TabViewerCall({{"action", "clear"}}));
            }
        }
    }

  private:
    void NotifyUnavailable()
    {
        if (mOnMessage)
        {
            mOnMessage(nlohmann::json{{"type", "runePracticeTabEvent"}, {"event", "unavailable"}}.dump());
        }
    }

    void HandleJsMessage(const std::string& raw)
    {
        const auto parsed = nlohmann::json::parse(raw, nullptr, false);
        if (!parsed.is_object())
        {
            return;
        }
        const std::string kind = parsed.value("type", std::string{});
        if (kind == "ready")
        {
            mPageReady = true;
            mLoadedGen = 0;
            PushPendingScore();
            return;
        }
        if (!mOnMessage)
        {
            return;
        }
        if (kind == "tracks")
        {
            nlohmann::json out = {{"type", "runePracticeTabEvent"}, {"event", "tracks"}};
            if (parsed.contains("tracks") && parsed["tracks"].is_array())
            {
                out["tracks"] = parsed["tracks"];
            }
            else
            {
                out["tracks"] = nlohmann::json::array();
            }
            mOnMessage(out.dump());
        }
        else if (kind == "seek")
        {
            const double ms = parsed.value("ms", -1.0);
            if (ms >= 0.0 && std::isfinite(ms))
            {
                mOnMessage(nlohmann::json{{"type", "runePracticeTabEvent"}, {"event", "seek"}, {"ms", ms}}.dump());
            }
        }
        else if (kind == "playPause")
        {
            mOnMessage(nlohmann::json{{"type", "runePracticeTabEvent"}, {"event", "playPause"}}.dump());
        }
        else if (kind == "points")
        {
            mOnMessage(nlohmann::json{
                {"type", "runePracticeTabEvent"},
                {"event", "points"},
                {"syncPoints", parsed.value("syncPoints", nlohmann::json::array())},
                {"generation", parsed.value("gen", static_cast<uint64_t>(0))},
            }
                           .dump());
        }
        else if (kind == "error")
        {
            mOnMessage(nlohmann::json{
                {"type", "runePracticeTabEvent"},
                {"event", "error"},
                {"message", parsed.value("message", std::string{})},
            }
                           .dump());
        }
    }

    void EvalJs(const std::string& script)
    {
        if (mWebView != nullptr && !script.empty())
        {
            mWebView->ExecuteScript(win32_wv2::Utf8ToWide(script).c_str(), nullptr);
        }
    }

    void ForwardOnceLoaded(const nlohmann::json& cmd)
    {
        if (mPageReady && mLoadedGen != 0)
        {
            EvalJs(guitarfx::TabViewerCall(cmd));
        }
    }

    void PushPendingScore()
    {
        if (!mPageReady || mPendingData.empty() || mPendingGen == 0 || mPendingGen == mLoadedGen)
        {
            return;
        }
        mLoadedGen = mPendingGen;
        EvalJs(guitarfx::TabViewerCall({{"action", "load"},
                                        {"data", mPendingData},
                                        {"trackIdx", mPendingTrackIdx},
                                        {"staves", mPendingStaves},
                                        {"gen", mPendingGen},
                                        {"syncPoints", mPendingPoints},
                                        {"texts", guitarfx::TabViewerTexts()}}));

        // A tick that came before the page did: a paused track sends no other.
        if (!mLastTick.is_null())
        {
            EvalJs(guitarfx::TabViewerCall(mLastTick));
        }
    }

    void ApplyBounds()
    {
        if (mController == nullptr || mParent == nullptr || !IsWindow(mParent))
        {
            return;
        }
        const RECT bounds = win32_wv2::LogicalToPhysicalBounds(mParent, mX, mY, mW, mH);
        mController->put_Bounds(bounds);
        mController->put_IsVisible(mVisible ? TRUE : FALSE);
    }

    HWND mParent = nullptr;
    std::filesystem::path mAlphaTabDir;
    MessageFn mOnMessage;
    win32_wv2::ScopedComApt mCom;
    bool mPageReady = false;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
    Microsoft::WRL::ComPtr<ICoreWebView2Controller> mController;
    Microsoft::WRL::ComPtr<ICoreWebView2> mWebView;
    EventRegistrationToken mWebMsgToken{};
    bool mHasWebMsgToken = false;

    float mX = 0.0f;
    float mY = 0.0f;
    float mW = 0.0f;
    float mH = 0.0f;
    bool mVisible = false;

    uint64_t mPendingGen = 0;
    uint64_t mLoadedGen = 0;
    std::string mPendingData;
    int mPendingTrackIdx = 0;
    std::string mPendingStaves = "tab";
    nlohmann::json mPendingPoints = nlohmann::json::array();
    nlohmann::json mLastTick;
};

} // namespace soundshed

#endif
