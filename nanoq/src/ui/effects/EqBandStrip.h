#pragma once

// The parametric EQ's row of band buttons (the web UI's eqBandStrip.ts). With 6 or 8 bands there is
// no room for every band's controls, so the EQ dialog and the effect editor show one band's,
// picked here or by its handle on the curve.

#include "ui/widgets/Pressable.h"

#include <functional>
#include <vector>

namespace nanoq::ui
{
struct EqBandStrip
{
    Ptr element;
    float width = 0.0f; // of its widest row
    float height = 0.0f;
};

/// Buttons for bands `labels`, wrapped to `room`; `onPick` hears the band's index.
[[nodiscard]] EqBandStrip BuildEqBandStrip(const Theme& theme, const std::vector<std::string>& labels, int selected,
                                           float room, const std::function<void(int band)>& onPick);
} // namespace nanoq::ui
