#pragma once

/**
 * RuneUiSurface — the native child surface that Rune draws into on macOS and Linux.
 *
 * It sits over the editor inside the window JUCE made and takes no input of its own, so JUCE goes
 * on receiving the mouse and the keys, and RuneUiEditor passes them on. (On Windows Rune draws
 * into a child HWND that takes its own input: RuneUiEditor.cpp.)
 *
 * No JUCE or X11 types here: X11's macros clash with JUCE's names.
 */

#include <memory>

class RuneUiSurface
{
  public:
    /// `parent` is ComponentPeer::getNativeHandle(): an NSView*, or an X11 Window.
    explicit RuneUiSurface(void* parent);
    ~RuneUiSurface();

    RuneUiSurface(const RuneUiSurface&) = delete;
    RuneUiSurface& operator=(const RuneUiSurface&) = delete;

    /// False when the window system refused it (no display, say).
    [[nodiscard]] bool isValid() const;

    /// What rune_ui_create takes as its window: a CAMetalLayer*, or an X11 Window.
    [[nodiscard]] void* window() const;

    /// What rune_ui_create takes as its display: the X11 Display*, or nullptr on macOS.
    [[nodiscard]] void* display() const;

    /// Places it from the parent's top left, in the parent's own units: points on macOS, pixels
    /// on Linux. `pixelsPerUnit` is how many pixels Rune draws to each of them.
    void place(int x, int y, int width, int height, bool visible, float pixelsPerUnit);

    /// Pixels per point of the screen `parent` is on. Always 1 on Linux, where JUCE knows it.
    [[nodiscard]] static float backingScale(void* parent);

  private:
    struct Impl;
    std::unique_ptr<Impl> mImpl;
};
