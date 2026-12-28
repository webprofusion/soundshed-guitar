#include "RuneUiImpl.h"
#include "RuneUiInput.h"

#if JUCE_WINDOWS

    #include <algorithm>
    #include <shellapi.h>
    #include <windowsx.h>

namespace
{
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

uint32_t typedCharForVk(uint32_t vk)
{
    return (vk == VK_SPACE) ? static_cast<uint32_t>(' ') : (MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) & 0xFFFFu);
}

LRESULT forwardKeyToParent(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam)
{
    if (HWND parent = GetParent(hwnd); parent != nullptr && parent != hwnd)
    {
        return SendMessageW(parent, msg, wParam, lParam);
    }

    return DefWindowProcW(hwnd, msg, wParam, lParam);
}
} // namespace

LRESULT CALLBACK RuneUiEditor::Impl::wndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam)
{
    auto* self = reinterpret_cast<Impl*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));

    if (self == nullptr || self->runeInst == nullptr)
    {
        return DefWindowProcW(hwnd, msg, wParam, lParam);
    }

    switch (msg)
    {
    case WM_GETDLGCODE: {
        // Keep Tab, Shift+Tab, Arrow keys, Enter, and Escape inside Rune so DAW FX dialogs
        // (such as REAPER's IsDialogMessage loop) do not turn Escape into IDCANCEL, while
        // letting keys declined by Rune (e.g., Space for DAW transport) reach the host.
        if (lParam != 0 && self->api.takesKey != nullptr)
        {
            const auto* dlgMsg = reinterpret_cast<const MSG*>(lParam);

            if (dlgMsg->message == WM_KEYDOWN || dlgMsg->message == WM_SYSKEYDOWN)
            {
                const auto vk = static_cast<uint32_t>(dlgMsg->wParam);
                const uint8_t mods = currentWin32Mods();

                if (self->api.takesKey(self->runeInst, vk, mods, typedCharForVk(vk)) == 0)
                {
                    return 0;
                }
            }
            else if (dlgMsg->message == WM_CHAR && dlgMsg->wParam != VK_ESCAPE)
            {
                const uint8_t mods = currentWin32Mods();

                if (self->api.takesKey(self->runeInst, 0, mods, static_cast<uint32_t>(dlgMsg->wParam)) == 0)
                {
                    return 0;
                }
            }
        }

        return DLGC_WANTALLKEYS | DLGC_WANTMESSAGE | DLGC_WANTARROWS | DLGC_WANTTAB | DLGC_WANTCHARS;
    }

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
                const int utf8Len = WideCharToMultiByte(CP_UTF8, 0, buf.c_str(), static_cast<int>(buf.size()), nullptr,
                                                        0, nullptr, nullptr);

                if (utf8Len > 0)
                {
                    std::string u8(static_cast<size_t>(utf8Len), '\0');
                    WideCharToMultiByte(CP_UTF8, 0, buf.c_str(), static_cast<int>(buf.size()), u8.data(), utf8Len,
                                        nullptr, nullptr);
                    paths.push_back(std::move(u8));
                }
            }
        }

        // Client pixels, as the mouse messages give: the file goes to what is under the pointer.
        POINT dropPoint{};
        DragQueryPoint(hDrop, &dropPoint);
        DragFinish(hDrop);

        if (!paths.empty() && self->api.pushMessage)
        {
            const nlohmann::json dropMsg = {
                {"type", "runeFilesDropped"}, {"paths", paths}, {"x", dropPoint.x}, {"y", dropPoint.y}};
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
        if (self->api.takesKey != nullptr && self->api.takesKey(self->runeInst, vk, mods, typedCharForVk(vk)) == 0)
        {
            if (std::find(self->declinedKeys.begin(), self->declinedKeys.end(), vk) == self->declinedKeys.end())
            {
                self->declinedKeys.push_back(vk);
            }

            return forwardKeyToParent(hwnd, msg, wParam, lParam);
        }

        self->declinedKeys.erase(std::remove(self->declinedKeys.begin(), self->declinedKeys.end(), vk),
                                 self->declinedKeys.end());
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
        const uint32_t vk = static_cast<uint32_t>(wParam);

        if (const auto it = std::find(self->declinedKeys.begin(), self->declinedKeys.end(), vk);
            it != self->declinedKeys.end())
        {
            self->declinedKeys.erase(it);
            return forwardKeyToParent(hwnd, msg, wParam, lParam);
        }

        if (self->api.key)
        {
            self->api.key(self->runeInst, vk, currentWin32Mods(), 0, 0);
            cbWakeHost(self);
        }

        return msg == WM_SYSKEYUP ? DefWindowProcW(hwnd, msg, wParam, lParam) : 0;
    }

    case WM_CHAR: {
        if (wParam == VK_ESCAPE)
        {
            return 0;
        }

        const uint8_t mods = currentWin32Mods();
        const uint32_t ch = static_cast<uint32_t>(wParam);
        const bool declinedSpace =
            ch == static_cast<uint32_t>(' ') &&
            std::find(self->declinedKeys.begin(), self->declinedKeys.end(), VK_SPACE) != self->declinedKeys.end();

        if (declinedSpace || (self->api.takesKey != nullptr && self->api.takesKey(self->runeInst, 0, mods, ch) == 0))
        {
            return forwardKeyToParent(hwnd, msg, wParam, lParam);
        }

        if (self->api.onChar)
        {
            self->api.onChar(self->runeInst, ch, mods);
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
        self->declinedKeys.clear();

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

HINSTANCE RuneUiEditor::Impl::moduleInstance()
{
    HMODULE hMod = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                       reinterpret_cast<LPCWSTR>(&Impl::wndProc), &hMod);
    return hMod != nullptr ? hMod : GetModuleHandleW(nullptr);
}

ATOM RuneUiEditor::Impl::ensureWindowClass()
{
    // Taken back when the plugin is unloaded: Windows keeps a DLL's classes, and one left behind stops
    // the class being registered when the DLL is loaded again at the same address.
    struct Registration
    {
        ATOM atom = 0;
        HINSTANCE instance = nullptr;

        ~Registration()
        {
            if (atom != 0)
            {
                UnregisterClassW(MAKEINTRESOURCEW(atom), instance);
            }
        }
    };

    static Registration registration;

    if (registration.atom == 0)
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
        registration.instance = hInst;
        registration.atom = RegisterClassExW(&wc);
    }

    return registration.atom;
}

bool RuneUiEditor::keyPressed(const juce::KeyPress& key)
{
    if (mImpl->runeInst == nullptr || mImpl->api.key == nullptr)
    {
        return false;
    }

    const int code = key.getKeyCode();
    const auto mods = soundshed::rune_host::runeMods(key.getModifiers());
    const auto vk = soundshed::rune_host::virtualKeyFor(code);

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
