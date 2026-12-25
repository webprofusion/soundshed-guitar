// The layout editor's canvas (LayoutEditor.h): the draft drawn with the editor's marks over it,
// and the gestures that pick, move and resize its elements, pan and zoom.

#include "ui/effects/LayoutEditor.h"

#include "ui/UiText.h"
#include "ui/widgets/Graphics.h"
#include "ui/widgets/TextDraw.h"

#include <algorithm>
#include <cmath>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;

namespace
{
constexpr float kMargin = 24.0f;    // round the canvas, in view pixels
constexpr float kHandle = 9.0f;     // a resize handle's side
constexpr float kDragStart = 3.0f;  // how far a press moves before it is a drag
constexpr double kGuideReach = 5.0; // view pixels within which an edge meets a guide
constexpr double kMinZoom = 0.25, kMaxZoom = 3.0;

double DesignWidth(const nlohmann::json& draft)
{
    return draft.contains("dimensions") ? draft["dimensions"].value("width", layout_edit::kDefaultWidth)
                                        : layout_edit::kDefaultWidth;
}

double DesignHeight(const nlohmann::json& draft)
{
    return draft.contains("dimensions") ? draft["dimensions"].value("height", layout_edit::kDefaultHeight)
                                        : layout_edit::kDefaultHeight;
}
} // namespace

LayoutEditorCanvas::LayoutEditorCanvas(const Theme& theme, std::weak_ptr<LayoutEditorState> state, Hooks hooks)
    : mTheme(theme), mState(std::move(state)), mHooks(std::move(hooks))
{
    AccessName(Tr("layouts.layoutCanvas"));
}

void LayoutEditorCanvas::SetSubject(Ptr subject, el::extent size)
{
    mSubject = std::move(subject);
    mSubjectSize = size;
    mLaidOut = false;
}

double LayoutEditorCanvas::FitZoom() const
{
    const auto st = mState.lock();

    if (!st || mLastBounds.width() <= 0.0f)
    {
        return 1.0;
    }

    const double zx = (mLastBounds.width() - 2.0 * kMargin) / std::max(1.0, DesignWidth(st->draft));
    const double zy = (mLastBounds.height() - 2.0 * kMargin) / std::max(1.0, DesignHeight(st->draft));
    // A step the zoom keys land on, so fitting and stepping agree: down to the 0.05 below.
    return std::clamp(std::floor(std::min(zx, zy) * 20.0) / 20.0, kMinZoom, kMaxZoom);
}

el::point LayoutEditorCanvas::ViewCentre() const
{
    const auto st = mState.lock();

    if (!st || mLastBounds.width() <= 0.0f)
    {
        return {200.0f, 140.0f};
    }

    const auto c =
        el::point{(mLastBounds.left + mLastBounds.right) * 0.5f, (mLastBounds.top + mLastBounds.bottom) * 0.5f};
    const auto p = ToLayout(mLastBounds, c);
    return {std::clamp(p.x, 0.0f, static_cast<float>(DesignWidth(st->draft))),
            std::clamp(p.y, 0.0f, static_cast<float>(DesignHeight(st->draft)))};
}

el::view_limits LayoutEditorCanvas::limits(const el::basic_context&) const
{
    return {{120.0f, 120.0f}, {el::full_extent, el::full_extent}};
}

el::rect LayoutEditorCanvas::LayoutRect(el::rect bounds) const
{
    const float w = mSubjectSize.x, h = mSubjectSize.y;
    const float left = w + 2.0f * kMargin <= bounds.width() ? bounds.left + std::round((bounds.width() - w) * 0.5f)
                                                            : bounds.left + kMargin - mPan.x;
    const float top = h + 2.0f * kMargin <= bounds.height() ? bounds.top + std::round((bounds.height() - h) * 0.5f)
                                                            : bounds.top + kMargin - mPan.y;
    return {left, top, left + w, top + h};
}

el::point LayoutEditorCanvas::ToLayout(el::rect bounds, el::point p) const
{
    const auto st = mState.lock();
    const float zoom = st ? static_cast<float>(st->zoom) : 1.0f;
    const auto r = LayoutRect(bounds);
    return {(p.x - r.left) / zoom, (p.y - r.top) / zoom};
}

el::rect LayoutEditorCanvas::ToView(el::rect bounds, const layout_edit::Box& box) const
{
    const auto st = mState.lock();
    const auto zoom = st ? st->zoom : 1.0;
    const auto r = LayoutRect(bounds);
    return {r.left + static_cast<float>(box.x * zoom), r.top + static_cast<float>(box.y * zoom),
            r.left + static_cast<float>((box.x + box.width) * zoom),
            r.top + static_cast<float>((box.y + box.height) * zoom)};
}

void LayoutEditorCanvas::ClampPan(el::rect bounds)
{
    mPan.x = std::clamp(mPan.x, 0.0f, std::max(0.0f, mSubjectSize.x + 2.0f * kMargin - bounds.width()));
    mPan.y = std::clamp(mPan.y, 0.0f, std::max(0.0f, mSubjectSize.y + 2.0f * kMargin - bounds.height()));
}

el::context LayoutEditorCanvas::SubjectContext(const el::context& ctx) const
{
    return el::context{ctx, mSubject.get(), LayoutRect(ctx.bounds)};
}

const LayoutEditorItem* LayoutEditorCanvas::ItemAt(const LayoutEditorState& state, el::point p) const
{
    // Top first: the text, the controls, the rectangles, the standard controls. A footswitch
    // drawn over a knob would otherwise hide it from the pointer; the layers list reaches either.
    const auto order = {Kind::Label, Kind::Control, Kind::Overlay, Kind::DefaultControls};
    const layout_edit::Box at{p.x, p.y, 0.0, 0.0};

    for (const auto kind : order)
    {
        for (auto it = state.items.rbegin(); it != state.items.rend(); ++it)
        {
            const auto& b = it->box;

            if (it->ref.kind == kind && at.x >= b.x && at.x <= b.x + b.width && at.y >= b.y && at.y <= b.y + b.height)
            {
                return &*it;
            }
        }
    }

    return nullptr;
}

LayoutEditorCanvas::HandleKind LayoutEditorCanvas::HitHandle(const LayoutEditorState& state, el::rect bounds,
                                                             el::point p) const
{
    const auto* item = state.FindItem(state.selected);

    if (item == nullptr || item->resize == LayoutEditorItem::Resize::None)
    {
        return HandleKind::None;
    }

    const auto r = ToView(bounds, item->box);
    const float reach = kHandle * 0.5f + 3.0f;
    const auto isNear = [&](el::point pt) { return std::abs(p.x - pt.x) <= reach && std::abs(p.y - pt.y) <= reach; };

    if (item->resize == LayoutEditorItem::Resize::Width)
    {
        return isNear({r.right, (r.top + r.bottom) * 0.5f}) ? HandleKind::RightEdge : HandleKind::None;
    }

    if (isNear({r.right, r.bottom}))
    {
        return HandleKind::BottomRight;
    }

    if (isNear({r.left, r.top}))
    {
        return HandleKind::TopLeft;
    }

    if (isNear({r.right, r.top}))
    {
        return HandleKind::TopRight;
    }

    if (isNear({r.left, r.bottom}))
    {
        return HandleKind::BottomLeft;
    }

    return HandleKind::None;
}

void LayoutEditorCanvas::draw(const el::context& ctx)
{
    const auto st = mState.lock();

    if (!st)
    {
        return;
    }

    auto& cnv = ctx.canvas;
    const auto b = ctx.bounds;

    if (b != mLastBounds)
    {
        mLaidOut = false;
    }

    mLastBounds = b;

    if (st->fitPending && mHooks.zoom)
    {
        st->fitPending = false;
        mHooks.zoom(FitZoom(), true);
    }

    ClampPan(b);
    auto state = cnv.new_state();
    cnv.begin_path();
    cnv.add_rect(b);
    cnv.clip();
    cnv.fill_style(mTheme.Background());
    cnv.fill_rect(b);

    const auto r = LayoutRect(b);
    const float zoom = static_cast<float>(st->zoom);

    // The canvas lifted off its surround, and a face under a layout with no background.
    cnv.fill_style(el::rgba(0, 0, 0, 70));
    cnv.fill_round_rect(el::rect{r.left + 1.0f, r.top + 3.0f, r.right + 1.0f, r.bottom + 4.0f}, 9.0f);
    cnv.fill_style(mTheme.Panel());
    cnv.fill_round_rect(r, 8.0f);

    if (mSubject)
    {
        auto sctx = SubjectContext(ctx);

        if (!mLaidOut)
        {
            mSubject->layout(sctx);
            mLaidOut = true;
        }

        mSubject->draw(sctx);
    }

    if (st->preview)
    {
        return;
    }

    // The grid, where its lines are far enough apart to read.
    if (st->grid)
    {
        const float step = static_cast<float>(layout_edit::GridSize(st->draft)) * zoom;
        const float every = step >= 6.0f ? step : step * std::ceil(6.0f / step);
        cnv.stroke_style(mTheme.Text().opacity(0.07f));
        cnv.line_width(1.0f);
        cnv.begin_path();

        for (float x = r.left + every; x < r.right - 0.5f; x += every)
        {
            cnv.move_to({std::round(x) + 0.5f, r.top});
            cnv.line_to({std::round(x) + 0.5f, r.bottom});
        }

        for (float y = r.top + every; y < r.bottom - 0.5f; y += every)
        {
            cnv.move_to({r.left, std::round(y) + 0.5f});
            cnv.line_to({r.right, std::round(y) + 0.5f});
        }

        cnv.stroke();
    }

    const auto hovered = mHover && mGesture == Gesture::None ? ItemAt(*st, *mHover) : nullptr;
    const auto accent = mTheme.Accent();

    for (const auto& item : st->items)
    {
        const auto box = ToView(b, item.box);

        if (item.placeholder)
        {
            // What the effect cannot draw here, so it can still be found, moved and deleted.
            const bool standard = item.ref.kind == Kind::DefaultControls;
            cnv.fill_style((standard ? accent : mTheme.Warning()).opacity(standard ? 0.08f : 0.12f));
            cnv.fill_round_rect(box, 4.0f);
            cnv.stroke_style((standard ? accent : mTheme.Warning()).opacity(0.7f));
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(box.inset(0.5f, 0.5f), 4.0f);
            FillText(cnv, item.caption, Font(Weight::Medium).size(std::clamp(11.0f * zoom, 8.0f, 13.0f)),
                     mTheme.Text().opacity(0.8f), box.inset(6.0f, 4.0f), HAlign::Centre);
        }

        if (item.hiddenOverlay && !item.placeholder)
        {
            cnv.stroke_style(mTheme.TextMuted().opacity(0.45f));
            cnv.line_width(1.0f);
            cnv.stroke_rect(box.inset(0.5f, 0.5f));
        }

        if (item.powerBadge && box.width() >= 20.0f && box.height() >= 14.0f)
        {
            const el::rect pill{box.left + 3.0f, box.top + 3.0f, std::min(box.right - 3.0f, box.left + 35.0f),
                                std::min(box.bottom - 3.0f, box.top + 17.0f)};
            cnv.fill_style(el::rgba(20, 20, 24, 195));
            cnv.fill_round_rect(pill, 3.0f);
            FillText(cnv, Tr("layouts.pwr"), Font(Weight::SemiBold).size(10.0f), accent, pill, HAlign::Centre);
        }

        if (&item == hovered && !(item.ref == st->selected))
        {
            cnv.stroke_style(accent.opacity(0.55f));
            cnv.line_width(1.0f);
            cnv.stroke_rect(box.inset(-1.5f, -1.5f));
        }
    }

    // The selection: an outline, and the handle(s) it resizes from.
    if (st->selected.kind == Kind::Background)
    {
        cnv.stroke_style(accent);
        cnv.line_width(2.0f);
        cnv.stroke_round_rect(r.inset(-2.0f, -2.0f), 9.0f);
    }
    else if (const auto* item = st->FindItem(st->selected))
    {
        const auto box = ToView(b, item->box).inset(-2.0f, -2.0f);
        cnv.stroke_style(accent);
        cnv.line_width(1.5f);
        cnv.stroke_rect(box);

        if (item->resize != LayoutEditorItem::Resize::None)
        {
            const auto drawHandle = [&](el::point at) {
                const el::rect handle{at.x - kHandle * 0.5f, at.y - kHandle * 0.5f, at.x + kHandle * 0.5f,
                                      at.y + kHandle * 0.5f};
                cnv.fill_style(mTheme.Panel());
                cnv.fill_rect(handle);
                cnv.stroke_style(accent);
                cnv.line_width(1.5f);
                cnv.stroke_rect(handle);
            };

            if (item->resize == LayoutEditorItem::Resize::Corner)
            {
                drawHandle({box.left, box.top});
                drawHandle({box.right, box.top});
                drawHandle({box.left, box.bottom});
                drawHandle({box.right, box.bottom});
            }
            else
            {
                drawHandle({box.right, (box.top + box.bottom) * 0.5f});
            }
        }
    }

    // The guides the element being moved has met.
    if (!mGuides.empty())
    {
        cnv.stroke_style(el::rgba(255, 70, 170, 230));
        cnv.line_width(1.0f);
        cnv.begin_path();

        for (const auto& guide : mGuides)
        {
            const float at = static_cast<float>(guide.at) * zoom;

            if (guide.vertical)
            {
                cnv.move_to({std::round(r.left + at) + 0.5f, r.top - 6.0f});
                cnv.line_to({std::round(r.left + at) + 0.5f, r.bottom + 6.0f});
            }
            else
            {
                cnv.move_to({r.left - 6.0f, std::round(r.top + at) + 0.5f});
                cnv.line_to({r.right + 6.0f, std::round(r.top + at) + 0.5f});
            }
        }

        cnv.stroke();
    }
}

el::element* LayoutEditorCanvas::hit_test(const el::context& ctx, el::point p, bool, bool)
{
    return ctx.bounds.includes(p) ? this : nullptr;
}

bool LayoutEditorCanvas::click(const el::context& ctx, el::mouse_button btn)
{
    const auto st = mState.lock();

    if (!st)
    {
        return false;
    }

    // Preview: the draft's controls play the effect.
    if (st->preview)
    {
        if (!mSubject)
        {
            return true;
        }

        auto sctx = SubjectContext(ctx);

        if (btn.down)
        {
            mGesture = sctx.bounds.includes(btn.pos) ? Gesture::Preview : Gesture::None;
        }

        if (mGesture == Gesture::Preview)
        {
            mSubject->click(sctx, btn);
        }

        if (!btn.down)
        {
            mGesture = Gesture::None;
        }

        ctx.view.refresh(ctx);
        return true;
    }

    const auto at = ToLayout(ctx.bounds, btn.pos);

    if (btn.state == el::mouse_button::right)
    {
        if (btn.down)
        {
            const auto* item = ItemAt(*st, at);
            const Ref ref = item != nullptr ? item->ref : Ref{};

            if (mHooks.select && !(ref == st->selected))
            {
                mHooks.select(ref);
            }

            if (mHooks.menu)
            {
                mHooks.menu(ref, btn.pos);
            }
        }

        return true;
    }

    if (btn.state != el::mouse_button::left)
    {
        return false;
    }

    if (btn.down)
    {
        mPressAt = btn.pos;
        mMoved = false;
        mGuides.clear();
        mBefore = st->draft;

        if (const auto handle = HitHandle(*st, ctx.bounds, btn.pos); handle != HandleKind::None)
        {
            mGesture = Gesture::Resize;
            mResizeHandle = handle;
            mStartBox = st->FindItem(st->selected)->box;
        }
        else if (const auto* item = ItemAt(*st, at))
        {
            const Ref ref = item->ref;
            mStartBox = item->box;

            if (mHooks.select && !(ref == st->selected))
            {
                mHooks.select(ref);
            }

            const auto corner = layout_edit::PositionOf(st->draft, ref);
            mStartCorner = corner ? el::point{static_cast<float>(corner->x), static_cast<float>(corner->y)}
                                  : el::point{static_cast<float>(mStartBox.x), static_cast<float>(mStartBox.y)};
            mGesture = Gesture::Move;
        }
        else
        {
            if (mHooks.select && !st->selected.Empty())
            {
                mHooks.select(Ref{});
            }

            mStartPan = mPan;
            mGesture = Gesture::Pan;
        }

        ctx.view.refresh(ctx);
        return true;
    }

    const auto ended = mGesture;
    mGesture = Gesture::None;
    mGuides.clear();

    if ((ended == Gesture::Move || ended == Gesture::Resize) && mMoved && mHooks.committed)
    {
        mHooks.committed(mBefore);
    }

    mBefore = nullptr;
    ctx.view.refresh(ctx);
    return true;
}

el::point LayoutEditorCanvas::Snap(const LayoutEditorState& state, layout_edit::Box moving)
{
    mGuides.clear();
    const double reach = kGuideReach / std::max(0.05, state.zoom);
    const double w = DesignWidth(state.draft), h = DesignHeight(state.draft);
    std::vector<double> xs{0.0, w * 0.5, w}, ys{0.0, h * 0.5, h};

    for (const auto& item : state.items)
    {
        if (item.ref == state.selected || item.ref.kind == Kind::Background)
        {
            continue;
        }

        const auto& b = item.box;
        xs.insert(xs.end(), {b.x, b.x + b.width * 0.5, b.x + b.width});
        ys.insert(ys.end(), {b.y, b.y + b.height * 0.5, b.y + b.height});
    }

    // The nearest of the box's three lines to any guide, if within reach.
    const auto best = [reach](double start, double size, const std::vector<double>& guides, double& met) {
        double shift = 0.0, nearest = reach + 1.0;

        for (const double edge : {start, start + size * 0.5, start + size})
        {
            for (const double guide : guides)
            {
                if (std::abs(guide - edge) < nearest)
                {
                    nearest = std::abs(guide - edge);
                    shift = guide - edge;
                    met = guide;
                }
            }
        }

        return nearest <= reach ? std::optional<double>(shift) : std::nullopt;
    };

    double metX = 0.0, metY = 0.0;

    if (const auto dx = best(moving.x, moving.width, xs, metX))
    {
        moving.x += *dx;
        mGuides.push_back({true, metX});
    }

    if (const auto dy = best(moving.y, moving.height, ys, metY))
    {
        moving.y += *dy;
        mGuides.push_back({false, metY});
    }

    return {static_cast<float>(moving.x), static_cast<float>(moving.y)};
}

void LayoutEditorCanvas::drag(const el::context& ctx, el::mouse_button btn)
{
    const auto st = mState.lock();

    if (!st)
    {
        return;
    }

    if (mGesture == Gesture::Preview && mSubject)
    {
        auto sctx = SubjectContext(ctx);
        mSubject->drag(sctx, btn);
        ctx.view.refresh(ctx);
        return;
    }

    if (mGesture == Gesture::None)
    {
        return;
    }

    if (!mMoved && std::hypot(btn.pos.x - mPressAt.x, btn.pos.y - mPressAt.y) < kDragStart)
    {
        return;
    }

    mMoved = true;
    const double zoom = std::max(0.05, st->zoom);
    const double dx = (btn.pos.x - mPressAt.x) / zoom;
    const double dy = (btn.pos.y - mPressAt.y) / zoom;
    const bool free = (btn.modifiers & el::mod_alt) != 0;
    const int grid = layout_edit::GridSize(st->draft);

    if (mGesture == Gesture::Pan)
    {
        mPan = {mStartPan.x - (btn.pos.x - mPressAt.x), mStartPan.y - (btn.pos.y - mPressAt.y)};
        ClampPan(ctx.bounds);
        ctx.view.refresh(ctx);
        return;
    }

    if (mGesture == Gesture::Move)
    {
        double x = mStartCorner.x + dx, y = mStartCorner.y + dy;
        mGuides.clear();

        if (!free)
        {
            if (st->grid)
            {
                x = layout_edit::Snap(x, grid);
                y = layout_edit::Snap(y, grid);
            }

            // The box keeps its offset from the stored corner (a label's is the same; a guide
            // lines up what is drawn).
            const double ox = mStartBox.x - mStartCorner.x, oy = mStartBox.y - mStartCorner.y;
            const auto snapped = Snap(*st, {x + ox, y + oy, mStartBox.width, mStartBox.height});
            x = snapped.x - ox;
            y = snapped.y - oy;
        }

        if (layout_edit::SetPosition(st->draft, st->selected, x, y) && mHooks.changed)
        {
            mHooks.changed();
        }
    }
    else if (mGesture == Gesture::Resize)
    {
        const auto* item = st->FindItem(st->selected);
        const bool widthOnly = item != nullptr && item->resize == LayoutEditorItem::Resize::Width;
        double left = mStartBox.x;
        double top = mStartBox.y;
        double right = mStartBox.x + mStartBox.width;
        double bottom = mStartBox.y + mStartBox.height;
        const auto maybeSnap = [&](double v) { return (!free && st->grid) ? layout_edit::Snap(v, grid) : v; };

        if (mResizeHandle == HandleKind::TopLeft || mResizeHandle == HandleKind::BottomLeft)
        {
            left = std::clamp(maybeSnap(left + dx), 0.0, right - layout_edit::kMinOverlaySize);
        }
        else
        {
            right = maybeSnap(right + dx);
        }

        if (!widthOnly)
        {
            if (mResizeHandle == HandleKind::TopLeft || mResizeHandle == HandleKind::TopRight)
            {
                top = std::clamp(maybeSnap(top + dy), 0.0, bottom - layout_edit::kMinOverlaySize);
            }
            else
            {
                bottom = maybeSnap(bottom + dy);
            }
        }

        bool moved = false;

        if (mResizeHandle == HandleKind::TopLeft || mResizeHandle == HandleKind::TopRight ||
            mResizeHandle == HandleKind::BottomLeft)
        {
            moved = layout_edit::SetPosition(st->draft, st->selected, left, top);
        }

        const bool resized =
            layout_edit::SetSize(st->draft, st->selected, right - left, widthOnly ? mStartBox.height : bottom - top);

        if ((moved || resized) && mHooks.changed)
        {
            mHooks.changed();
        }
    }

    ctx.view.refresh(ctx);
}

bool LayoutEditorCanvas::cursor(const el::context& ctx, el::point p, el::cursor_tracking status)
{
    const auto st = mState.lock();

    if (!st)
    {
        return false;
    }

    if (st->preview)
    {
        if (mSubject)
        {
            auto sctx = SubjectContext(ctx);
            mSubject->cursor(sctx, p, status);
        }

        mHover.reset();
        return true;
    }

    const auto before = mHover ? ItemAt(*st, *mHover) : nullptr;

    if (status == el::cursor_tracking::leaving)
    {
        mHover.reset();
    }
    else
    {
        mHover = ToLayout(ctx.bounds, p);
    }

    const auto* now = mHover ? ItemAt(*st, *mHover) : nullptr;

    if (OnHandle(*st, ctx.bounds, p))
    {
        const auto* item = st->FindItem(st->selected);
        el::set_cursor(item->resize == LayoutEditorItem::Resize::Width ? el::cursor_type::h_resize
                                                                       : el::cursor_type::cross_hair);
    }
    else
    {
        el::set_cursor(now != nullptr ? el::cursor_type::hand : el::cursor_type::arrow);
    }

    if (before != now)
    {
        ctx.view.refresh(ctx);
    }

    return true;
}

void LayoutEditorCanvas::SetZoom(double zoom, el::rect bounds, el::point anchor)
{
    const auto st = mState.lock();

    if (!st)
    {
        return;
    }

    zoom = std::clamp(zoom, kMinZoom, kMaxZoom);

    if (std::abs(zoom - st->zoom) < 1e-6)
    {
        return;
    }

    // The point under the pointer stays under it.
    const auto at = ToLayout(bounds, anchor);
    mSubjectSize = {static_cast<float>(DesignWidth(st->draft) * zoom),
                    static_cast<float>(DesignHeight(st->draft) * zoom)};
    mPan = {static_cast<float>(bounds.left + kMargin - (anchor.x - at.x * zoom)),
            static_cast<float>(bounds.top + kMargin - (anchor.y - at.y * zoom))};
    ClampPan(bounds);

    if (mHooks.zoom)
    {
        mHooks.zoom(zoom, false);
    }
}

bool LayoutEditorCanvas::scroll(const el::context& ctx, el::point dir, el::point p)
{
    const auto st = mState.lock();

    if (!st)
    {
        return false;
    }

    // Ctrl and the wheel zoom about the pointer, as a drawing app's do.
    if (ControlHeld())
    {
        const double step = dir.y > 0.0f ? 1.1 : (dir.y < 0.0f ? 1.0 / 1.1 : 1.0);
        SetZoom(std::round(st->zoom * step * 100.0) / 100.0, ctx.bounds, p);
        ctx.view.refresh(ctx);
        return true;
    }

    if (st->preview && mSubject && LayoutRect(ctx.bounds).includes(p))
    {
        auto sctx = SubjectContext(ctx);

        if (mSubject->scroll(sctx, dir, p))
        {
            return true;
        }
    }

    // Otherwise the wheel pans a canvas bigger than its space; Shift turns it sideways.
    const bool sideways = ShiftHeld() || std::abs(dir.x) > std::abs(dir.y);
    const float amount = sideways ? (std::abs(dir.x) > 0.0f ? dir.x : dir.y) : dir.y;
    (sideways ? mPan.x : mPan.y) -= amount;
    ClampPan(ctx.bounds);
    ctx.view.refresh(ctx);
    return true;
}

bool LayoutEditorCanvas::key(const el::context& ctx, el::key_info k)
{
    const auto st = mState.lock();

    if (st && st->preview && mSubject && mSubject->key(ctx, k))
    {
        return true;
    }

    const bool handled = mHooks.key && mHooks.key(k);

    if (handled)
    {
        ctx.view.refresh(ctx);
    }

    return handled;
}

AccessInfo LayoutEditorCanvas::Describe() const
{
    AccessInfo info;
    info.role = AccessRole::List;
    info.name = Tr("layouts.layoutCanvas");

    if (const auto st = mState.lock())
    {
        const auto name = layout_edit::NameOf(st->draft, st->selected, nullptr);
        info.value = st->selected.Empty() ? std::string(Tr("layouts.canvas")) : name.kind + " " + name.name;
    }

    return info;
}
} // namespace nanoq::ui
