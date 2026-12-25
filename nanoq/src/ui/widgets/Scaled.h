#pragma once

// An element drawn larger or smaller than it is laid out: a custom layout, and the play stage in a
// window with room for it (Shell::StageZoom).

#include "ui/widgets/Layout.h"

#include <algorithm>
#include <optional>

namespace nanoq::ui
{
/// Draws its subject at a scale (x and y apart, as a CSS scale() may be), from its top-left
/// corner, optionally clipped to a rounded rectangle of the subject's own size. Points and
/// bounds are mapped on the way in, so the subject handles events in its own coordinates and a
/// refresh it asks for lands where it is on screen (the view maps it through the canvas).
template <el::concepts::Element Subject> class ScaledElement : public el::proxy<Subject>
{
  public:
    using base_type = el::proxy<Subject>;

    ScaledElement(Subject subject, float sx, float sy, float radius)
        : base_type(std::move(subject)), mSx(sx), mSy(sy), mRadius(radius)
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = this->subject().limits(ctx);
        l.min.x *= mSx;
        l.min.y *= mSy;
        l.max.x = std::min(l.max.x * mSx, el::full_extent);
        l.max.y = std::min(l.max.y * mSy, el::full_extent);
        return l;
    }

    void draw(const el::context& ctx) override
    {
        mDrawing = true;
        base_type::draw(ctx);
        mDrawing = false;
    }

    void prepare_subject(el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        mState.emplace(cnv);
        cnv.translate(b.left, b.top);
        cnv.scale(mSx, mSy);
        ctx.bounds = el::rect{0.0f, 0.0f, b.width() / mSx, b.height() / mSy};

        // Clipped only while drawing: the canvas an event is handled with is not drawing, and
        // Direct2D clips only between the begin and end of a draw.
        if (mRadius > 0.0f && mDrawing)
        {
            cnv.begin_path();
            cnv.add_round_rect(ctx.bounds, mRadius);
            cnv.clip();
        }
    }

    void prepare_subject(el::context& ctx, el::point& p) override
    {
        const auto b = ctx.bounds;
        p = el::point{(p.x - b.left) / mSx, (p.y - b.top) / mSy};
        prepare_subject(ctx);
    }

    void restore_subject(el::context& ctx) override
    {
        mState.reset();
    }

  private:
    float mSx, mSy, mRadius;
    bool mDrawing = false;
    // Pushed in prepare_subject and popped in restore_subject, so held in between.
    std::optional<el::canvas::state> mState;
};

/// Marks where a scaled subject's own coordinates begin, for Elements' culling. A composite
/// skips any child outside the innermost port's bounds (get_port_bounds), and those bounds are
/// the enclosing scroller's, in window coordinates. Under ScaledElement the children are placed
/// from 0,0 in the subject's coordinates, so a child whose local rectangle missed the scroller's
/// window rectangle was never drawn: a backdrop layout's default controls, at 126,102 on a
/// layout drawn half way down the page, vanished entirely. This port's bounds are the subject's
/// own, in the same coordinates as its children; the canvas clip still culls what is off screen.
class LocalPort : public el::port_base
{
  public:
    void draw(const el::context& ctx) override
    {
        el::proxy_base::draw(ctx); // no clip of its own: ScaledElement clips when it needs to
    }

    double halign() const override
    {
        return 0.0;
    }

    void halign(double) override
    {
    }

    double valign() const override
    {
        return 0.0;
    }

    void valign(double) override
    {
    }
};

/// `content` at a scale across and down, clipped to a rounded rectangle when it has a radius.
inline Ptr Scaled(Ptr content, float sx, float sy, float radius)
{
    using Held = decltype(el::hold_any(std::move(content)));
    return el::share(ScaledElement(el::proxy<Held, LocalPort>(el::hold_any(std::move(content))), sx, sy, radius));
}

/// `content` at one scale both ways; at 1, as it is.
inline Ptr Zoomed(Ptr content, float zoom)
{
    return zoom == 1.0f ? content : Scaled(std::move(content), zoom, zoom, 0.0f);
}
} // namespace nanoq::ui
