#pragma once

// Layout helpers over Elements' containers, for building a UI from element pointers.
//
// Elements' own builders (htile, margin, ...) take elements by value, which suits a UI written
// out as one expression. A UI rebuilt from state at run time holds pointers instead, so these
// wrap each pointer once (hold_any) and hand it to the container.
//
// A rule of Elements' tiles worth knowing: a column is as wide as the narrowest *maximum* width
// of its children, so one row made only of fixed-size buttons would cap the whole column at the
// width of that row. Row() and Col() therefore report no maximum width; a row of fixed buttons
// then sits at the left of a wide column instead of narrowing it.

#include "ui/widgets/DragScroll.h"

#include <elements.hpp>

#include <algorithm>
#include <initializer_list>
#include <optional>
#include <string>
#include <utility>
#include <functional>
#include <vector>

namespace nanoq::ui
{
namespace el = cycfi::elements;

/// Runs `f`, if it is set, from a copy: it may rebuild the region the element holding it sits in.
/// Says whether there was one to run.
inline bool RunFromCopy(const std::function<void()>& f)
{
    if (!f)
    {
        return false;
    }

    const auto run = f;
    run();
    return true;
}

using Ptr = el::element_ptr;

/// What a swappable region of the UI is: an element that shows another, replaceable one.
using Slot = el::indirect<el::shared_element<el::element>>;
using SlotPtr = std::shared_ptr<Slot>;

[[nodiscard]] inline SlotPtr MakeSlot()
{
    return std::make_shared<Slot>(el::hold_any(std::make_shared<el::element>()));
}

inline void Fill(Slot& slot, Ptr content)
{
    slot = std::move(content);
}

/// Nothing, which no click lands on: an empty layer over others leaves the pointer to them.
class NoHit final : public el::element
{
  public:
    el::element* hit_test(const el::context&, el::point, bool, bool) override
    {
        return nullptr;
    }
};

/// Its content, out of reach while `covered`: not drawn, not hit, and passed over by Tab and a
/// screen reader (CollectFocusTargets). What is over it is opaque.
class CoveredElement final : public el::proxy_base
{
  public:
    CoveredElement(std::function<bool()> covered, Ptr content)
        : mCovered(std::move(covered)), mContent(std::move(content))
    {
    }

    [[nodiscard]] bool Covered() const
    {
        return mCovered();
    }

    el::element& subject() override
    {
        return *mContent;
    }

    const el::element& subject() const override
    {
        return *mContent;
    }

    void draw(const el::context& ctx) override
    {
        if (!Covered())
        {
            proxy_base::draw(ctx);
        }
    }

    el::element* hit_test(const el::context& ctx, el::point p, bool leaf, bool control) override
    {
        return Covered() ? nullptr : proxy_base::hit_test(ctx, p, leaf, control);
    }

    bool key(const el::context& ctx, el::key_info k) override
    {
        return !Covered() && proxy_base::key(ctx, k);
    }

    bool text(const el::context& ctx, el::text_info info) override
    {
        return !Covered() && proxy_base::text(ctx, info);
    }

    bool wants_focus() const override
    {
        return !Covered() && proxy_base::wants_focus();
    }

  private:
    std::function<bool()> mCovered;
    Ptr mContent;
};

/// Its content in a part of the bounds, which follows the window; no size of its own.
class PlacedElement final : public el::proxy_base
{
  public:
    PlacedElement(std::function<el::rect(const el::rect& bounds)> area, Ptr content)
        : mArea(std::move(area)), mContent(std::move(content))
    {
    }

    el::element& subject() override
    {
        return *mContent;
    }

    const el::element& subject() const override
    {
        return *mContent;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{0.0f, 0.0f}, {el::full_extent, el::full_extent}};
    }

    using proxy_base::prepare_subject;

    void prepare_subject(el::context& ctx) override
    {
        ctx.bounds = mArea(ctx.bounds);
    }

    void draw(const el::context& ctx) override
    {
        auto state = ctx.canvas.new_state();
        ctx.canvas.add_rect(mArea(ctx.bounds));
        ctx.canvas.clip();
        proxy_base::draw(ctx);
    }

    el::element* hit_test(const el::context& ctx, el::point p, bool leaf, bool control) override
    {
        return mArea(ctx.bounds).includes(p) ? proxy_base::hit_test(ctx, p, leaf, control) : nullptr;
    }

  private:
    std::function<el::rect(const el::rect& bounds)> mArea;
    Ptr mContent;
};

/// Lets its subject grow without limit in the chosen directions: the subject's own minimum, and
/// no maximum. A scroller otherwise reports its content's height as its maximum, which would
/// cap the whole window at the height of the page it is showing.
template <el::concepts::Element Subject> class ExpandElement : public el::proxy<Subject>
{
  public:
    using base_type = el::proxy<Subject>;

    ExpandElement(Subject subject, bool horizontal, bool vertical)
        : base_type(std::move(subject)), mHorizontal(horizontal), mVertical(vertical)
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = this->subject().limits(ctx);

        if (mHorizontal)
        {
            l.max.x = el::full_extent;
        }

        if (mVertical)
        {
            l.max.y = el::full_extent;
        }

        return l;
    }

  private:
    bool mHorizontal, mVertical;
};

[[nodiscard]] inline Ptr Expand(Ptr content, bool horizontal = true, bool vertical = true)
{
    return el::share(ExpandElement(el::hold_any(std::move(content)), horizontal, vertical));
}

[[nodiscard]] inline Ptr ExpandWidth(Ptr content)
{
    return Expand(std::move(content), true, false);
}

/// Between `lo` and `hi` wide, whatever its content asks: a column that shares a bar's width.
template <el::concepts::Element Subject> class WidthRangeElement : public el::proxy<Subject>
{
  public:
    using base_type = el::proxy<Subject>;

    WidthRangeElement(Subject subject, float lo, float hi) : base_type(std::move(subject)), mLo(lo), mHi(hi)
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = this->subject().limits(ctx);
        l.min.x = mLo;
        l.max.x = mHi;
        return l;
    }

  private:
    float mLo, mHi;
};

[[nodiscard]] inline Ptr WidthRange(float lo, float hi, Ptr content)
{
    return el::share(WidthRangeElement(el::hold_any(std::move(content)), lo, hi));
}

/// As tall as `height` says each time it is laid out: a bar that is taller on some pages than on
/// others, or is only there at times, without building again what holds it.
class LiveHeightElement final : public el::proxy_base
{
  public:
    LiveHeightElement(std::function<float()> height, Ptr content)
        : mHeight(std::move(height)), mContent(std::move(content))
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = mContent->limits(ctx);
        l.min.y = l.max.y = mHeight();
        return l;
    }

    [[nodiscard]] el::element const& subject() const override
    {
        return *mContent;
    }

    [[nodiscard]] el::element& subject() override
    {
        return *mContent;
    }

  private:
    std::function<float()> mHeight;
    Ptr mContent;
};

[[nodiscard]] inline Ptr LiveHeight(std::function<float()> height, Ptr content)
{
    return std::make_shared<LiveHeightElement>(std::move(height), std::move(content));
}

/// Its content, noting how tall that is each time it is laid out (LiveHeight reads the note).
class NotedHeightElement final : public el::proxy_base
{
  public:
    NotedHeightElement(std::shared_ptr<float> note, Ptr content) : mNote(std::move(note)), mContent(std::move(content))
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = mContent->limits(ctx);
        *mNote = l.min.y;
        return l;
    }

    [[nodiscard]] el::element const& subject() const override
    {
        return *mContent;
    }

    [[nodiscard]] el::element& subject() override
    {
        return *mContent;
    }

  private:
    std::shared_ptr<float> mNote;
    Ptr mContent;
};

/// No minimum size: a region built for the window's last size, rebuilt for the new one at the
/// next tick, does not hold the window at the old size meanwhile.
template <el::concepts::Element Subject> class YieldingElement : public el::proxy<Subject>
{
  public:
    using base_type = el::proxy<Subject>;

    explicit YieldingElement(Subject subject) : base_type(std::move(subject))
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = this->subject().limits(ctx);
        l.min = {0.0f, 0.0f};
        return l;
    }
};

[[nodiscard]] inline Ptr Yielding(Ptr content)
{
    return el::share(YieldingElement(el::hold_any(std::move(content))));
}

/// Never smaller than w x h: the window's floor, which the host is told (clap gui resize hints).
template <el::concepts::Element Subject> class MinSizeElement : public el::proxy<Subject>
{
  public:
    using base_type = el::proxy<Subject>;

    MinSizeElement(Subject subject, float w, float h) : base_type(std::move(subject)), mW(w), mH(h)
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = this->subject().limits(ctx);
        l.min.x = std::max(l.min.x, mW);
        l.min.y = std::max(l.min.y, mH);
        l.max.x = std::max(l.max.x, l.min.x);
        l.max.y = std::max(l.max.y, l.min.y);
        return l;
    }

  private:
    float mW, mH;
};

[[nodiscard]] inline Ptr MinSize(float w, float h, Ptr content)
{
    return el::share(MinSizeElement(el::hold_any(std::move(content)), w, h));
}

/// Children left to right. A child of fixed width keeps it; the rest share what is left.
[[nodiscard]] inline Ptr Row(const std::vector<Ptr>& children)
{
    auto row = std::make_shared<el::htile_composite>();

    for (const auto& c : children)
    {
        row->push_back(c);
    }

    return ExpandWidth(row);
}

/// Children left to right, as wide as they are together: a group of buttons in a bar.
[[nodiscard]] inline Ptr Tight(const std::vector<Ptr>& children)
{
    auto row = std::make_shared<el::htile_composite>();

    for (const auto& c : children)
    {
        row->push_back(c);
    }

    return row;
}

/// Children top to bottom.
[[nodiscard]] inline Ptr Col(const std::vector<Ptr>& children)
{
    auto col = std::make_shared<el::vtile_composite>();

    for (const auto& c : children)
    {
        col->push_back(c);
    }

    return ExpandWidth(col);
}

/// `top` drawn over `bottom`, both given the same bounds.
[[nodiscard]] inline Ptr Over(Ptr top, Ptr bottom)
{
    auto layers = std::make_shared<el::layer_composite>();
    layers->push_back(std::move(bottom));
    layers->push_back(std::move(top));
    return layers;
}

/// Centred vertically at its own height in whatever height it is given: text in a fixed-height
/// row (a fixed height is no taller than its content allows).
[[nodiscard]] inline Ptr Middle(Ptr content)
{
    return el::share(el::align_middle(el::hold_any(std::move(content))));
}

/// Centred both ways at its own size.
[[nodiscard]] inline Ptr Centred(Ptr content)
{
    return el::share(el::align_center(el::align_middle(el::hold_any(std::move(content)))));
}

[[nodiscard]] inline Ptr Pad(float left, float top, float right, float bottom, Ptr content)
{
    return el::share(el::margin({left, top, right, bottom}, el::hold_any(std::move(content))));
}

[[nodiscard]] inline Ptr Pad(float all, Ptr content)
{
    return Pad(all, all, all, all, std::move(content));
}

[[nodiscard]] inline Ptr PadXY(float x, float y, Ptr content)
{
    return Pad(x, y, x, y, std::move(content));
}

[[nodiscard]] inline Ptr FixedHeight(float h, Ptr content)
{
    return el::share(el::vsize(h, el::hold_any(std::move(content))));
}

[[nodiscard]] inline Ptr FixedWidth(float w, Ptr content)
{
    return el::share(el::hsize(w, el::hold_any(std::move(content))));
}

/// Takes whatever room is left in a row or column. A small weight lets it give way to a
/// neighbour that wants the room more (a title beside a spacer).
[[nodiscard]] inline Ptr Stretch(Ptr content = nullptr, double weight = 1.0)
{
    if (!content)
    {
        content = std::make_shared<el::element>();
    }

    return el::share(el::hstretch(weight, el::hold_any(std::move(content))));
}

/// `content` drawn at `opacity` as one layer, as CSS opacity draws it: a control that does nothing
/// as things stand, still there to be set. It is hit and focused as it would be unfaded.
class Faded final : public el::proxy_base
{
  public:
    Faded(Ptr subject, float opacity) : mSubject(std::move(subject)), mOpacity(opacity)
    {
    }

    el::element& subject() override
    {
        return *mSubject;
    }

    const el::element& subject() const override
    {
        return *mSubject;
    }

    void draw(const el::context& ctx) override
    {
        auto group = ctx.canvas.new_group(mOpacity);
        proxy_base::draw(ctx);
    }

  private:
    Ptr mSubject;
    float mOpacity;
};

[[nodiscard]] inline Ptr Fade(float opacity, Ptr content)
{
    return std::make_shared<Faded>(std::move(content), opacity);
}

[[nodiscard]] inline Ptr Fill(el::color colour, Ptr content)
{
    return Over(std::move(content), el::share(el::box(colour)));
}

[[nodiscard]] inline Ptr Rounded(el::color colour, float radius, Ptr content)
{
    return Over(std::move(content), el::share(el::rbox(colour, radius)));
}

/// A fixed-size spacer in both directions. In a row or column prefer HGap / VGap: a fixed
/// width in a column would fix the whole column's.
[[nodiscard]] inline Ptr Space(float w, float h)
{
    return el::share(el::hsize(w, el::vsize(h, el::element{})));
}

/// A gap in a row: fixed width, any height.
[[nodiscard]] inline Ptr HGap(float w)
{
    return el::share(el::hsize(w, el::element{}));
}

/// A gap in a column: fixed height, any width.
[[nodiscard]] inline Ptr VGap(float h)
{
    return el::share(el::vsize(h, el::element{}));
}

/// Elements' scroller, with a drag on what it holds scrolling it as well (DragScroll.h).
[[nodiscard]] inline std::shared_ptr<DragScroller> MakeScroller(Ptr content, int traits)
{
    using Held = decltype(el::hold_any(content));
    return el::share(el::proxy<Held, DragScroller>{el::hold_any(std::move(content)), traits});
}

[[nodiscard]] inline Ptr VScroll(Ptr content)
{
    return Expand(MakeScroller(std::move(content), el::no_hscroll));
}

/// A VScroll that stays where it was scrolled to when its page is rebuilt: `keep` holds the
/// scroller, and the next one starts where it left off. Reset `keep` to start at the top.
[[nodiscard]] inline Ptr KeptVScroll(Ptr content, std::weak_ptr<el::port_base>& keep)
{
    const auto old = keep.lock();
    auto scroller = MakeScroller(std::move(content), el::no_hscroll);
    scroller->valign(old ? old->valign() : 0.0);
    keep = scroller;
    return Expand(scroller);
}

/// An HScroll that stays where it was scrolled to when its strip is rebuilt.
[[nodiscard]] inline Ptr KeptHScroll(Ptr content, std::weak_ptr<el::port_base>& keep)
{
    const auto old = keep.lock();
    auto scroller = MakeScroller(std::move(content), el::no_vscroll);
    scroller->halign(old ? old->halign() : 0.0);
    keep = scroller;
    return Expand(scroller);
}

/// What a vertical scroller holds, remembering how far down it is scrolled in pixels. A scroller
/// keeps a fraction of its travel, so content that grows or shrinks (a row's details opening,
/// more rows shown) would slide under the window; this puts it back at the same pixels.
class ScrollAnchor final : public el::proxy_base
{
  public:
    explicit ScrollAnchor(Ptr subject) : mSubject(std::move(subject))
    {
    }

    el::element& subject() override
    {
        return *mSubject;
    }

    const el::element& subject() const override
    {
        return *mSubject;
    }

    void draw(const el::context& ctx) override
    {
        el::proxy_base::draw(ctx);

        if (!mStartAt)
        {
            mScrolled = std::max(0.0f, el::get_port_bounds(ctx).top - ctx.bounds.top);
        }
    }

    void layout(const el::context& ctx) override
    {
        el::proxy_base::layout(ctx);

        if (!mStartAt && !mReveal)
        {
            return;
        }

        const auto* portCtx = el::find_parent_context<el::port_base*>(ctx);
        auto* port = el::find_parent<el::port_base*>(ctx);
        const float available = portCtx != nullptr ? portCtx->bounds.height() : 0.0f;

        if (port == nullptr || available <= 0.0f)
        {
            return;
        }

        float at = mStartAt.value_or(mScrolled);

        // A row asked to be seen (Reveal): scrolled no further than brings it in.
        if (mReveal)
        {
            if (mReveal->first < at)
            {
                at = std::max(0.0f, mReveal->first);
            }
            else if (mReveal->second > at + available)
            {
                at = mReveal->second - available;
            }

            mReveal.reset();
        }

        const float travel = ctx.bounds.height() - available;
        const float clamped = travel > 0.0f ? std::clamp(at, 0.0f, travel) : 0.0f;
        port->valign(travel > 0.0f ? static_cast<double>(clamped / travel) : 0.0);
        mScrolled = clamped;
        mStartAt.reset();
    }

    /// Brings the part of what it holds from `top` to `bottom` (pixels down it) into view at its
    /// next layout, if it is not; one of its rows asks, from its own layout (MarkedRow).
    void Reveal(float top, float bottom)
    {
        mReveal = std::pair(top, bottom);
    }

    /// How far down it was scrolled when last drawn, in pixels.
    [[nodiscard]] float Scrolled() const
    {
        return mScrolled;
    }

    /// Scrolls to `scrolled` pixels down at its next layout.
    void StartAt(float scrolled)
    {
        mStartAt = scrolled;
        mScrolled = scrolled;
    }

    /// What it holds is about to change height: at its next layout it is where it is now.
    void Hold()
    {
        mStartAt = mScrolled;
    }

  private:
    Ptr mSubject;
    float mScrolled = 0.0f;
    std::optional<float> mStartAt;
    std::optional<std::pair<float, float>> mReveal;
};

/// Has the ScrollAnchor holding the element of `ctx` bring it into view, with `above` and `below`
/// pixels clear of it. Asked from that element's own layout. A view's in_context_do is no use for
/// this: it finds only what is in view already.
inline void RevealInAnchor(const el::context& ctx, float above, float below)
{
    auto* anchor = el::find_parent<ScrollAnchor*>(ctx);
    const auto* anchorCtx = el::find_parent_context<ScrollAnchor*>(ctx);

    if (anchor != nullptr && anchorCtx != nullptr)
    {
        anchor->Reveal(ctx.bounds.top - anchorCtx->bounds.top - above,
                       ctx.bounds.bottom - anchorCtx->bounds.top + below);
    }
}

/// A row an AnchoredVScroll brings into view at its first layout, wherever it is in the list.
class RevealedRow final : public el::proxy_base
{
  public:
    explicit RevealedRow(Ptr row) : mRow(std::move(row))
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

    void layout(const el::context& ctx) override
    {
        el::proxy_base::layout(ctx);

        if (mReveal)
        {
            mReveal = false;
            RevealInAnchor(ctx, 0.0f, 0.0f);
        }
    }

  private:
    Ptr mRow;
    bool mReveal = true;
};

/// A VScroll that stays at the same pixels when its page is rebuilt, whatever the content's new
/// height: `keep` holds the anchor, and the next one starts where it was. StartAt(0) on the kept
/// anchor starts the next at the top.
[[nodiscard]] inline Ptr AnchoredVScroll(Ptr content, std::weak_ptr<ScrollAnchor>& keep)
{
    const auto old = keep.lock();
    auto anchor = std::make_shared<ScrollAnchor>(std::move(content));

    if (old)
    {
        anchor->StartAt(old->Scrolled());
    }

    keep = anchor;
    return VScroll(anchor);
}

[[nodiscard]] inline Ptr HScroll(Ptr content)
{
    return Expand(MakeScroller(std::move(content), el::no_vscroll));
}
} // namespace nanoq::ui
