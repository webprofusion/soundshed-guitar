#pragma once

// How much larger the play stage (the scenes, the chain and the effect's panel) is drawn in a window
// with room to spare. The bars round it keep their size, so all a larger window gave it was empty
// space. The web UI's rule, ts/stageZoom.ts: 1 at 1200x850. The panel is at 1.35 at 1920x1080 and goes on to 2;
// the chain stops at 1.3, past which its cards are larger than they need to be, and goes down to 0.85 in a
// window smaller than the default, before the compact frame takes over.

#include <algorithm>
#include <cmath>

namespace nanoq::ui
{
struct ZoomRange
{
    float least, most;
};

inline constexpr ZoomRange kPanelZoom{1.0f, 2.0f};
inline constexpr ZoomRange kChainZoom{0.85f, 1.3f};

/// In steps, so that a window being resized is not laid out again for every pixel.
[[nodiscard]] inline float SnapStageZoom(float zoom, ZoomRange range = kPanelZoom) noexcept
{
    const float steps = std::floor(std::min(zoom, range.most) / 0.05f + 1e-3f);
    return std::max(range.least, std::round(steps * 5.0f) / 100.0f);
}

[[nodiscard]] inline float StageZoomFor(float width, float height, ZoomRange range = kPanelZoom) noexcept
{
    constexpr float kBars = 212.0f;
    return SnapStageZoom(std::min(width / 1200.0f, (height - kBars) / (850.0f - kBars)), range);
}

/// The largest zoom under `zoom` at which a panel that takes `height` there takes no more than `room`,
/// as far as can be told before it is laid out again.
[[nodiscard]] inline float FittedStageZoom(float zoom, float height, float room) noexcept
{
    return std::min(SnapStageZoom(zoom * std::max(0.0f, room) / height), SnapStageZoom(zoom - 0.05f));
}
} // namespace nanoq::ui
