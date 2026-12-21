#pragma once

#if defined(_WIN32)

#include <windows.h>
#include <objbase.h>

#include <algorithm>
#include <cmath>
#include <string>

namespace soundshed::win32_wv2
{

inline std::wstring Utf8ToWide(const std::string& s)
{
    if (s.empty())
    {
        return {};
    }

    const int n = MultiByteToWideChar(CP_UTF8, 0, s.data(), static_cast<int>(s.size()), nullptr, 0);

    if (n <= 0)
    {
        return {};
    }

    std::wstring out(static_cast<size_t>(n), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, s.data(), static_cast<int>(s.size()), out.data(), n);
    return out;
}

inline std::string WideToUtf8(const std::wstring& w)
{
    if (w.empty())
    {
        return {};
    }

    const int n = WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);

    if (n <= 0)
    {
        return {};
    }

    std::string out(static_cast<size_t>(n), '\0');
    WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), out.data(), n, nullptr, nullptr);
    return out;
}

inline void EnsureClipChildren(HWND parent)
{
    if (parent != nullptr)
    {
        SetWindowLongPtrW(parent, GWL_STYLE, GetWindowLongPtrW(parent, GWL_STYLE) | WS_CLIPCHILDREN);
    }
}

inline RECT LogicalToPhysicalBounds(HWND parent, float x, float y, float w, float h)
{
    const float dpi = static_cast<float>(GetDpiForWindow(parent)) / 96.0f;
    const float scale = dpi > 0.5f ? dpi : 1.0f;
    RECT bounds{};
    bounds.left = static_cast<LONG>(std::lround(x * scale));
    bounds.top = static_cast<LONG>(std::lround(y * scale));
    bounds.right = static_cast<LONG>(std::lround((x + std::max(1.0f, w)) * scale));
    bounds.bottom = static_cast<LONG>(std::lround((y + std::max(1.0f, h)) * scale));
    return bounds;
}

/// RAII apartment COM initializer used when standalone RuneBridge owns WebView2 overlays.
class ScopedComApt
{
  public:
    explicit ScopedComApt(bool enable)
    {
        if (enable)
        {
            const HRESULT co = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
            mShouldUninit = (co == S_OK || co == S_FALSE);
        }
    }

    ~ScopedComApt()
    {
        if (mShouldUninit)
        {
            CoUninitialize();
        }
    }

    ScopedComApt(const ScopedComApt&) = delete;
    ScopedComApt& operator=(const ScopedComApt&) = delete;

  private:
    bool mShouldUninit = false;
};

} // namespace soundshed::win32_wv2

#endif
