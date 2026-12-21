#pragma once

#if defined(_WIN32)

#include "Win32WebView2Base.h"

#include <windows.h>
#include <wrl.h>
#include <WebView2.h>
#include <WebView2EnvironmentOptions.h>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <filesystem>
#include <functional>
#include <memory>
#include <string>

namespace soundshed
{

/// Shared Win32 WebView2 YouTube player overlay used by both the standalone RuneBridge
/// and the embedded JUCE RuneUiEditor host.
class Win32YouTubeWebView
{
  public:
    using OpenUrlFn = std::function<void(const std::string&)>;

    Win32YouTubeWebView(HWND parent, const std::filesystem::path& dataFolder, OpenUrlFn onOpenUrl,
                        bool initCom = false)
        : mParent(parent), mOnOpenUrl(std::move(onOpenUrl)), mCom(initCom)
    {
        using Microsoft::WRL::Callback;
        win32_wv2::EnsureClipChildren(mParent);

        auto opts = Microsoft::WRL::Make<CoreWebView2EnvironmentOptions>();
        opts->put_AdditionalBrowserArguments(L"--autoplay-policy=no-user-gesture-required");

        std::error_code ec;
        std::filesystem::create_directories(dataFolder, ec);

        auto alive = mAlive;
        const HRESULT hr = CreateCoreWebView2EnvironmentWithOptions(
            nullptr, dataFolder.wstring().c_str(), opts.Get(),
            Callback<ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler>(
                [this, alive](HRESULT res, ICoreWebView2Environment* env) -> HRESULT {
                    if (!alive->load(std::memory_order_acquire) || FAILED(res) || env == nullptr ||
                        mParent == nullptr || !IsWindow(mParent))
                    {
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
                                    return S_OK;
                                }
                                mController = ctrl;
                                mController->get_CoreWebView2(&mWebView);
                                if (mWebView != nullptr)
                                {
                                    Microsoft::WRL::ComPtr<ICoreWebView2Settings> settings;
                                    if (SUCCEEDED(mWebView->get_Settings(&settings)) && settings != nullptr)
                                    {
                                        settings->put_AreDefaultContextMenusEnabled(FALSE);
                                        settings->put_AreDevToolsEnabled(FALSE);
                                        settings->put_IsStatusBarEnabled(FALSE);
                                    }
                                    auto openFn = mOnOpenUrl;
                                    if (SUCCEEDED(mWebView->add_NewWindowRequested(
                                            Callback<ICoreWebView2NewWindowRequestedEventHandler>(
                                                [alive, openFn](ICoreWebView2*,
                                                                ICoreWebView2NewWindowRequestedEventArgs* args)
                                                    -> HRESULT {
                                                    if (!alive->load(std::memory_order_acquire))
                                                    {
                                                        return S_OK;
                                                    }
                                                    LPWSTR uri = nullptr;
                                                    if (SUCCEEDED(args->get_Uri(&uri)) && uri != nullptr)
                                                    {
                                                        if (openFn)
                                                        {
                                                            openFn(win32_wv2::WideToUtf8(uri));
                                                        }
                                                        CoTaskMemFree(uri);
                                                    }
                                                    args->put_Handled(TRUE);
                                                    return S_OK;
                                                })
                                                .Get(),
                                            &mNewWindowToken)))
                                    {
                                        mHasNewWindowToken = true;
                                    }
                                }
                                ApplyState();
                                return S_OK;
                            })
                            .Get());
                    return S_OK;
                })
                .Get());
        (void)hr;
    }

    ~Win32YouTubeWebView()
    {
        mAlive->store(false, std::memory_order_release);
        if (mWebView != nullptr && mHasNewWindowToken)
        {
            mWebView->remove_NewWindowRequested(mNewWindowToken);
            mHasNewWindowToken = false;
        }
        if (mController != nullptr)
        {
            mController->Close();
            mController.Reset();
        }
        mWebView.Reset();
    }

    void Update(const std::string& url, float x, float y, float w, float h, bool visible)
    {
        mUrl = url;
        mX = x;
        mY = y;
        mW = w;
        mH = h;
        mVisible = visible && !url.empty();
        ApplyState();
    }

  private:
    void ApplyState()
    {
        if (mController == nullptr || mWebView == nullptr || mParent == nullptr || !IsWindow(mParent))
        {
            return;
        }
        const RECT bounds = win32_wv2::LogicalToPhysicalBounds(mParent, mX, mY, mW, mH);
        mController->put_Bounds(bounds);
        mController->put_IsVisible(mVisible ? TRUE : FALSE);

        const std::string target = mUrl.empty() ? "about:blank" : mUrl;
        if (target != mNavigatedUrl)
        {
            mNavigatedUrl = target;
            mWebView->Navigate(win32_wv2::Utf8ToWide(target).c_str());
        }
    }

    HWND mParent = nullptr;
    OpenUrlFn mOnOpenUrl;
    win32_wv2::ScopedComApt mCom;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
    Microsoft::WRL::ComPtr<ICoreWebView2Controller> mController;
    Microsoft::WRL::ComPtr<ICoreWebView2> mWebView;
    EventRegistrationToken mNewWindowToken{};
    bool mHasNewWindowToken = false;
    std::string mUrl;
    std::string mNavigatedUrl;
    float mX = 0.0f;
    float mY = 0.0f;
    float mW = 360.0f;
    float mH = 202.0f;
    bool mVisible = false;
};

} // namespace soundshed

#endif
