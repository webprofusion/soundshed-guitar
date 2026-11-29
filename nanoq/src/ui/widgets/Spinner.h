#pragma once

// A loading spinner, as the web UI's CSS ones: a ring, part of it in the head colour and the rest
// in the track's (none where the track is clear), turning at a steady rate (animation: spin
// linear infinite). Under reduced motion it holds still. Owners tick it from the shell's
// bindings (Bindings::Feed), as the chain's cables are, so it costs nothing while none shows.

#include "ui/Drawn.h"
#include "ui/UiSession.h"
#include "ui/input/SystemPreferences.h"
#include "ui/widgets/Theme.h"

#include <elements.hpp>

#include <cmath>

namespace nanoq::ui
{
struct SpinnerLook
{
    float diameter = 12.0f; // outside the ring, as the CSS box with box-sizing: border-box
    float stroke = 2.0f;
    el::color head;
    el::color track = el::rgba(0, 0, 0, 0);
    float headDegrees = 270.0f; // a border with its top clear: three quarters; a top border alone: one
    double period = 0.8;        // seconds a turn
};

/// How far round a spinner of `period` seconds a turn is now, 0..1; 0 under reduced motion.
[[nodiscard]] inline double SpinnerTurn(double period)
{
    return ReducedMotion() || period <= 0.0 ? 0.0 : std::fmod(UiSession::Now() / period, 1.0);
}

/// Draws the ring centred on `centre`, turned `turn` of the way round.
inline void DrawSpinner(el::canvas& cnv, el::point centre, const SpinnerLook& look, double turn)
{
    constexpr float kPi = 3.14159265358979f;
    const float r = (look.diameter - look.stroke) * 0.5f;
    auto state = cnv.new_state();
    cnv.line_width(look.stroke);

    if (look.track.alpha > 0.0f)
    {
        cnv.begin_path();
        cnv.add_circle(cycfi::artist::circle(centre, r));
        cnv.stroke_style(look.track);
        cnv.stroke();
    }

    // At rest the head is centred on the top for a quarter (border-top-color) and leaves the top
    // clear for three quarters (border-top-color: transparent); both then turn clockwise.
    const float sweep = look.headDegrees * kPi / 180.0f;
    const float top = -kPi * 0.5f;
    const float middle = look.headDegrees >= 180.0f ? top + kPi : top;
    const float start = middle - sweep * 0.5f + static_cast<float>(turn) * 2.0f * kPi;
    cnv.begin_path();
    cnv.arc(centre.x, centre.y, r, start, start + sweep);
    cnv.stroke_style(look.head);
    cnv.stroke();
}

/// The spinner on its own, centred in its box.
class Spinner final : public el::element, public Drawn
{
  public:
    explicit Spinner(SpinnerLook look) : mLook(look)
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mLook.diameter, mLook.diameter}, {mLook.diameter, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        DrawSpinner(ctx.canvas, cycfi::artist::center_point(ctx.bounds), mLook, mTurn);
    }

    /// Takes the turn for now: true when it moved and wants drawing.
    bool Tick()
    {
        const double turn = SpinnerTurn(mLook.period);

        if (turn == mTurn)
        {
            return false;
        }

        mTurn = turn;
        return true;
    }

  private:
    SpinnerLook mLook;
    double mTurn = -1.0;
};
} // namespace nanoq::ui
