#include "RuneUiImpl.h"
#include "RuneUiInput.h"

#include <algorithm>
#include <utility>

namespace soundshed::rune_host
{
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
} // namespace soundshed::rune_host

#if !JUCE_WINDOWS

namespace
{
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
} // namespace

void RuneUiEditor::Impl::releaseKeys(bool all)
{
    const auto mods = soundshed::rune_host::runeMods(juce::ModifierKeys::currentModifiers);
    const auto released = std::partition(keysDown.begin(), keysDown.end(),
                                         [all](int code) { return !all && juce::KeyPress::isKeyCurrentlyDown(code); });

    if (released == keysDown.end())
    {
        return;
    }

    if (runeInst != nullptr && api.key != nullptr)
    {
        for (auto it = released; it != keysDown.end(); ++it)
        {
            api.key(runeInst, soundshed::rune_host::virtualKeyFor(*it), mods, 0, 0);
        }
    }

    keysDown.erase(released, keysDown.end());
    cbWakeHost(this);
}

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
    const uint8_t mods = static_cast<uint8_t>(soundshed::rune_host::runeMods(e.mods) | (wheel.isSmooth ? 0x10u : 0u));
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
    const auto mods = soundshed::rune_host::runeMods(key.getModifiers());
    const auto vk = soundshed::rune_host::virtualKeyFor(code);

    // A key Rune has no use for goes back to the host: the menu's shortcuts (Cmd+Q, Cmd+W) and,
    // in a DAW, Space for its transport.
    if (mImpl->api.takesKey(mImpl->runeInst, vk, mods, static_cast<uint32_t>(key.getTextCharacter())) == 0)
    {
        return false;
    }

    if (vk != 0)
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

void RuneUiEditor::filesDropped(const juce::StringArray& files, int x, int y)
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

    const nlohmann::json message = {{"type", "runeFilesDropped"},
                                    {"paths", paths},
                                    {"x", static_cast<float>(x) * mImpl->placedScale},
                                    {"y", static_cast<float>(y) * mImpl->placedScale}};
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
