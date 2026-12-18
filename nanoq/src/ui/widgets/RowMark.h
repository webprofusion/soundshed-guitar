#pragma once

// RowMark - a list row marked out from its neighbours: the model or IR being auditioned (the web
// UI's .is-auditioning, core/ui/css/resource-audition.css). A faint wash of the accent, a border
// tinted with it and a bar down the row's left edge.

#include "ui/widgets/Layout.h"

#include <elements.hpp>

namespace nanoq::ui
{
/// Draws the mark over `bounds`: under a row's own content, over its surface.
inline void DrawRowMark(el::canvas& cnv, el::rect bounds, el::color accent, el::color border, float radius)
{
    cnv.fill_style(accent.opacity(0.09f));
    cnv.fill_round_rect(bounds, radius);
    // color-mix(accent 70%, border)
    cnv.stroke_style(el::color{accent.red * 0.7f + border.red * 0.3f, accent.green * 0.7f + border.green * 0.3f,
                               accent.blue * 0.7f + border.blue * 0.3f, 1.0f});
    cnv.line_width(1.0f);
    cnv.stroke_round_rect(bounds.inset(0.5f, 0.5f), radius);

    // The bar keeps to the row's rounded corners.
    const auto saved = cnv.new_state();
    cnv.begin_path();
    cnv.add_round_rect(bounds, radius);
    cnv.clip();
    cnv.fill_style(accent);
    cnv.fill_rect({bounds.left, bounds.top, bounds.left + 3.0f, bounds.bottom});
}

/// The mark as a layer of a row that has a surface of its own (Over(content, Over(mark, surface))).
class RowMark final : public el::element
{
  public:
    RowMark(el::color accent, el::color border, float radius) : mAccent(accent), mBorder(border), mRadius(radius)
    {
    }

    void draw(const el::context& ctx) override
    {
        DrawRowMark(ctx.canvas, ctx.bounds, mAccent, mBorder, mRadius);
    }

  private:
    el::color mAccent, mBorder;
    float mRadius;
};

/// A row with no surface of its own, marked: the mark is drawn around it, a little taller than
/// the row (its left edge is the list's, where a scroller would cut anything wider). With `reveal`, the ScrollAnchor
/// holding the row brings it into view at its first layout, `clearBelow` pixels clear of the foot of the list (what
/// lies over it there).
class MarkedRow final : public el::proxy_base
{
  public:
    MarkedRow(Ptr row, el::color accent, el::color border, bool reveal, float clearBelow)
        : mRow(std::move(row)), mAccent(accent), mBorder(border), mReveal(reveal), mClearBelow(clearBelow)
    {
    }

    el::element& subject() override
    {
        return *mRow;
    }

    const el::element& subject() const override
    {
        return *mRow;
    }

    void draw(const el::context& ctx) override
    {
        const auto& b = ctx.bounds;
        DrawRowMark(ctx.canvas, {b.left, b.top - 4.0f, b.right + 2.0f, b.bottom + 4.0f}, mAccent, mBorder, 6.0f);
        el::proxy_base::draw(ctx);
    }

    void layout(const el::context& ctx) override
    {
        el::proxy_base::layout(ctx);

        if (!mReveal)
        {
            return;
        }

        mReveal = false;
        auto* anchor = el::find_parent<ScrollAnchor*>(ctx);
        const auto* anchorCtx = el::find_parent_context<ScrollAnchor*>(ctx);

        if (anchor != nullptr && anchorCtx != nullptr)
        {
            anchor->Reveal(ctx.bounds.top - anchorCtx->bounds.top - 8.0f,
                           ctx.bounds.bottom - anchorCtx->bounds.top + mClearBelow);
        }
    }

  private:
    Ptr mRow;
    el::color mAccent, mBorder;
    bool mReveal;
    float mClearBelow;
};
} // namespace nanoq::ui
