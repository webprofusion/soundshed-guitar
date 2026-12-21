// RuneUiSurface on macOS: an NSView over JUCE's, backed by the Metal layer Rune draws into.
// Built with ARC (juce/CMakeLists.txt).

#import <Cocoa/Cocoa.h>
#import <QuartzCore/CAMetalLayer.h>
#import <QuartzCore/CATransaction.h>
#import <objc/runtime.h>

#include "RuneUiSurface.h"

#include <algorithm>

namespace
{
/// An NSView that the mouse passes through, so JUCE's view below goes on getting every event.
/// Made at run time under a name of its own: Objective-C has one set of class names for the whole
/// process, and a host may have this plugin loaded in several formats at once.
Class surfaceViewClass()
{
    static const Class viewClass = [] {
        NSString* name = [@"SoundshedRuneSurface_"
            stringByAppendingString:[NSUUID.UUID.UUIDString stringByReplacingOccurrencesOfString:@"-" withString:@""]];
        const Class made = objc_allocateClassPair([NSView class], name.UTF8String, 0);
        if (made == Nil)
        {
            return [NSView class];
        }
        const SEL hitTest = @selector(hitTest:);
        class_addMethod(made, hitTest, imp_implementationWithBlock(^NSView*(id, NSPoint) { return nil; }),
                        method_getTypeEncoding(class_getInstanceMethod([NSView class], hitTest)));
        objc_registerClassPair(made);
        return made;
    }();

    return viewClass;
}
} // namespace

struct RuneUiSurface::Impl
{
    NSView* view = nil;
    CAMetalLayer* layer = nil;
};

RuneUiSurface::RuneUiSurface(void* parent) : mImpl(std::make_unique<Impl>())
{
    NSView* parentView = (__bridge NSView*)parent;

    if (parentView == nil)
    {
        return;
    }

    mImpl->layer = [CAMetalLayer layer];
    mImpl->layer.opaque = YES;
    mImpl->view = [[surfaceViewClass() alloc] initWithFrame:NSMakeRect(0, 0, 1, 1)];
    // The layer before wantsLayer: the view then hosts this one rather than making its own.
    mImpl->view.layer = mImpl->layer;
    mImpl->view.wantsLayer = YES;
    mImpl->view.autoresizingMask = NSViewNotSizable;
    [parentView addSubview:mImpl->view];
}

RuneUiSurface::~RuneUiSurface()
{
    [mImpl->view removeFromSuperview];
}

bool RuneUiSurface::isValid() const
{
    return mImpl->layer != nil;
}

void* RuneUiSurface::window() const
{
    return (__bridge void*)mImpl->layer;
}

void* RuneUiSurface::display() const
{
    return nullptr;
}

void RuneUiSurface::place(int x, int y, int width, int height, bool visible, float pixelsPerUnit)
{
    const int clampedW = std::max(1, width);
    const int clampedH = std::max(1, height);
    NSView* view = mImpl->view;
    NSView* parent = view.superview;
    CGFloat top = y;

    // An unflipped parent counts from the bottom.
    if (parent != nil && !parent.isFlipped)
    {
        top = parent.bounds.size.height - y - clampedH;
    }

    // Without the quarter of a second Core Animation would take to get there.
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    view.frame = NSMakeRect(x, top, clampedW, clampedH);
    view.hidden = !visible;
    mImpl->layer.contentsScale = pixelsPerUnit;
    [CATransaction commit];
}

float RuneUiSurface::backingScale(void* parent)
{
    NSView* view = (__bridge NSView*)parent;
    NSWindow* window = view.window;
    const CGFloat scale = window != nil ? window.backingScaleFactor : NSScreen.mainScreen.backingScaleFactor;
    return scale > 0.0 ? static_cast<float>(scale) : 1.0f;
}
