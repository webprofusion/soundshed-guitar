#pragma once

// The tooltip of a control that takes the pointer itself: call one of these from its cursor().

#include "ui/Drawn.h"
#include "ui/input/Focus.h"
#include "ui/widgets/Tooltip.h"

#include <elements.hpp>

#include <string>

namespace nanoq::ui
{
/// `text` over the control while the pointer is on it.
inline void HoverTip(const void* owner, const el::context& ctx, el::cursor_tracking status, const std::string& text)
{
    if (status == el::cursor_tracking::leaving)
    {
        Tooltips::Leave(owner);
    }
    else
    {
        Tooltips::Hover(owner, ToView(ctx, ctx.bounds), text);
    }
}

/// The control's own (Focusable::HoverText).
inline void HoverTip(Focusable& control, const el::context& ctx, el::cursor_tracking status)
{
    HoverTip(&control, ctx, status, status == el::cursor_tracking::leaving ? std::string() : control.HoverText());
}
} // namespace nanoq::ui
