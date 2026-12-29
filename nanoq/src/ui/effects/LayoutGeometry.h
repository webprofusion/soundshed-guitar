#pragma once

// What LayoutView.cpp, which lays a custom layout out, and LayoutControlView.cpp, which draws and
// plays its controls, both measure with.

#include <elements.hpp>

#include <cmath>

namespace nanoq::ui::layout_geometry
{
inline constexpr float kPi = 3.14159265f;
inline constexpr float kDragPixels = 200.0f; // a knob's full travel, as the web UI's and ParamKnob's

/// Between a control and a label beside it.
inline constexpr float kSideLabelGap = 6.0f;

inline float LabelLine(float size)
{
    return std::ceil(size * 1.25f);
}

inline float ValueLine(float size)
{
    return std::ceil(size * 1.3f);
}
} // namespace nanoq::ui::layout_geometry
