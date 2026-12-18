// RuneUiSurface on Linux: an X11 window inside JUCE's.

#include "RuneUiSurface.h"

#include <X11/Xlib.h>
#include <dlfcn.h>

#include <algorithm>
#include <atomic>
#include <cstdint>
#include <mutex>

namespace
{
std::mutex errorTrapMutex;
std::atomic<int> trappedError{0};

int trapError(Display*, XErrorEvent* event)
{
    trappedError.store(event->error_code, std::memory_order_relaxed);
    return 0;
}

/// Keeps an X error in the calls it covers from reaching the handler in place, which in a plugin
/// is the host's, or Xlib's own, which ends the process.
class ErrorTrap
{
  public:
    explicit ErrorTrap(Display* display) : mLock(errorTrapMutex), mDisplay(display)
    {
        XSync(mDisplay, False);
        trappedError.store(0, std::memory_order_relaxed);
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
        return trappedError.load(std::memory_order_relaxed) != 0;
    }

  private:
    std::unique_lock<std::mutex> mLock;
    Display* mDisplay;
    XErrorHandler mPrevious = nullptr;
};

void setEmptyInputShape(Display* display, Window window)
{
    using FnCombineRects = void (*)(Display*, Window, int, int, int, XRectangle*, int, int, int);
    static FnCombineRects fn = []() -> FnCombineRects {
        void* handle = dlopen("libXext.so.6", RTLD_LAZY | RTLD_LOCAL);

        if (handle == nullptr)
        {
            handle = dlopen("libXext.so", RTLD_LAZY | RTLD_LOCAL);
        }

        return handle != nullptr ? reinterpret_cast<FnCombineRects>(dlsym(handle, "XShapeCombineRectangles")) : nullptr;
    }();

    if (fn != nullptr)
    {
        // ShapeInput = 2, ShapeSet = 0, Unsorted = 0: makes the child window transparent to
        // pointer hits and XDND drops so JUCE's parent window receives them directly.
        fn(display, window, 2, 0, 0, nullptr, 0, 0, 0);
    }
}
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
        setEmptyInputShape(mImpl->display, window);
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
