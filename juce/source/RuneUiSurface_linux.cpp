// RuneUiSurface on Linux: an X11 window inside JUCE's.

#include "RuneUiSurface.h"

#include <X11/Xlib.h>

#include <algorithm>
#include <cstdint>

namespace
{
int trappedError = 0;

int trapError(Display*, XErrorEvent* event)
{
    trappedError = event->error_code;
    return 0;
}

/// Keeps an X error in the calls it covers from reaching the handler in place, which in a plugin
/// is the host's, or Xlib's own, which ends the process.
class ErrorTrap
{
  public:
    explicit ErrorTrap(Display* display) : mDisplay(display)
    {
        XSync(mDisplay, False);
        trappedError = 0;
        mPrevious = XSetErrorHandler(trapError);
    }

    ~ErrorTrap()
    {
        XSync(mDisplay, False);
        XSetErrorHandler(mPrevious);
    }

    ErrorTrap(const ErrorTrap&) = delete;
    ErrorTrap& operator=(const ErrorTrap&) = delete;

    [[nodiscard]] bool failed() const
    {
        XSync(mDisplay, False);
        return trappedError != 0;
    }

  private:
    Display* mDisplay;
    XErrorHandler mPrevious = nullptr;
};
} // namespace

struct RuneUiSurface::Impl
{
    // A connection of its own: the GPU driver waits on it, which must not swallow JUCE's events.
    Display* display = nullptr;
    Window window = 0;
    bool mapped = false;
};

RuneUiSurface::RuneUiSurface(void* parent) : mImpl(std::make_unique<Impl>())
{
    mImpl->display = XOpenDisplay(nullptr);

    if (mImpl->display == nullptr || parent == nullptr)
    {
        return;
    }

    const ErrorTrap trap(mImpl->display);

    // No event mask, so the mouse goes to the parent as if the window were not there. No
    // background either, which would flash between the resize and the next frame.
    XSetWindowAttributes attributes{};
    attributes.event_mask = NoEventMask;
    attributes.bit_gravity = NorthWestGravity;
    const auto parentWindow = static_cast<Window>(reinterpret_cast<std::uintptr_t>(parent));
    const Window window = XCreateWindow(mImpl->display, parentWindow, 0, 0, 1, 1, 0, CopyFromParent, InputOutput,
                                        nullptr, CWEventMask | CWBitGravity, &attributes);

    if (!trap.failed())
    {
        mImpl->window = window;
    }
}

RuneUiSurface::~RuneUiSurface()
{
    if (mImpl->display == nullptr)
    {
        return;
    }

    if (mImpl->window != 0)
    {
        // Already gone when the host closed the window it was in.
        const ErrorTrap trap(mImpl->display);
        XDestroyWindow(mImpl->display, mImpl->window);
    }

    XCloseDisplay(mImpl->display);
}

bool RuneUiSurface::isValid() const
{
    return mImpl->window != 0;
}

void* RuneUiSurface::window() const
{
    return reinterpret_cast<void*>(static_cast<std::uintptr_t>(mImpl->window));
}

void* RuneUiSurface::display() const
{
    return mImpl->display;
}

void RuneUiSurface::place(int x, int y, int width, int height, bool visible, float /*pixelsPerUnit*/)
{
    if (mImpl->window == 0)
    {
        return;
    }

    const ErrorTrap trap(mImpl->display);
    XMoveResizeWindow(mImpl->display, mImpl->window, x, y, static_cast<unsigned int>(std::max(1, width)),
                      static_cast<unsigned int>(std::max(1, height)));

    if (visible != mImpl->mapped)
    {
        mImpl->mapped = visible;

        if (visible)
        {
            XMapWindow(mImpl->display, mImpl->window);
        }
        else
        {
            XUnmapWindow(mImpl->display, mImpl->window);
        }
    }
}

float RuneUiSurface::backingScale(void* /*parent*/)
{
    return 1.0f;
}
