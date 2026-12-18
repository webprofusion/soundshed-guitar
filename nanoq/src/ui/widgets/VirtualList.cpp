#include "ui/widgets/VirtualList.h"

#include <algorithm>

namespace nanoq::ui
{
el::element_ptr VirtualRows::compose(std::size_t index)
{
    if (index >= mRows.size())
    {
        return std::make_shared<el::element>();
    }

    if (mMeasured[index])
    {
        return mMeasured[index];
    }

    auto made = mRows[index].make ? mRows[index].make() : nullptr;
    return made ? made : std::make_shared<el::element>();
}

el::cell_composer::limits VirtualRows::secondary_axis_limits(const el::basic_context&) const
{
    return {0.0f, el::full_extent};
}

float VirtualRows::main_axis_size(std::size_t index, const el::basic_context& ctx) const
{
    if (index >= mRows.size())
    {
        return 0.0f;
    }

    auto& row = mRows[index];

    if (row.height < 0.0f)
    {
        auto& made = mMeasured[index];
        made = row.make ? row.make() : nullptr;
        row.height = made ? std::max(0.0f, made->limits(ctx).min.y) : 0.0f;
    }

    return row.height;
}

void VirtualList::draw(const el::context& ctx)
{
    el::list::draw(ctx);

    // The window, from the scroller's bounds rather than what this paint covers: a repaint of one
    // row must not let the others go.
    const auto port = el::get_port_bounds(ctx);
    const double top = port.top - ctx.bounds.top;
    const double bottom = port.bottom - ctx.bounds.top;
    mScrolled = static_cast<float>(std::max(0.0, top));

    const auto first =
        std::lower_bound(_cells.begin(), _cells.end(), top,
                         [](const cell_info& cell, double pivot) { return cell.pos + cell.main_axis_size < pivot; }) -
        _cells.begin();
    const auto end = std::upper_bound(_cells.begin(), _cells.end(), bottom,
                                      [](double pivot, const cell_info& cell) { return pivot < cell.pos; }) -
                     _cells.begin();
    const auto from = static_cast<std::size_t>(first) > mOverscan ? static_cast<std::size_t>(first) - mOverscan : 0;
    const auto to = std::min(_cells.size(), static_cast<std::size_t>(end) + mOverscan);
    const int focus = focus_index();

    for (std::size_t i = 0; i < _cells.size(); ++i)
    {
        auto& cell = _cells[i];

        if (i >= from && i < to)
        {
            if (!cell.elem_ptr)
            {
                // Made now so Tab can reach it; laid out when it is first drawn.
                (void)at(i);
                cell.layout_id = -1;
            }
        }
        else if (cell.elem_ptr && static_cast<int>(i) != focus)
        {
            cell.elem_ptr.reset();
            cell.layout_id = -1;
        }
    }
}

void VirtualList::layout(const el::context& ctx)
{
    el::list::layout(ctx);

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

bool VirtualList::wants_focus() const
{
    return std::any_of(_cells.begin(), _cells.end(),
                       [](const cell_info& cell) { return cell.elem_ptr && cell.elem_ptr->wants_focus(); });
}

bool VirtualList::wants_control() const
{
    return std::any_of(_cells.begin(), _cells.end(),
                       [](const cell_info& cell) { return cell.elem_ptr && cell.elem_ptr->wants_control(); });
}

namespace
{
/// Elements' in_context_do, without its skipping what is out of the scroller's view: a row's
/// part above or below it (an open row's line, scrolled up past its details) is still found.
bool FindIn(const el::context& ctx, el::element& root, el::element& e, const el::element::context_function& f)
{
    if (&root == &e)
    {
        f(ctx);
        return true;
    }

    if (auto* rows = dynamic_cast<VirtualList*>(&root))
    {
        for (std::size_t i = 0; i < rows->size(); ++i)
        {
            if (rows->Held(i))
            {
                auto& child = rows->at(i);

                if (FindIn(el::context{ctx, &child, rows->bounds_of(ctx, i)}, child, e, f))
                {
                    return true;
                }
            }
        }

        return false;
    }

    if (auto* c = dynamic_cast<el::composite_base*>(&root))
    {
        for (std::size_t i = 0; i < c->size(); ++i)
        {
            auto& child = c->at(i);

            if (FindIn(el::context{ctx, &child, c->bounds_of(ctx, i)}, child, e, f))
            {
                return true;
            }
        }

        return false;
    }

    if (auto* p = dynamic_cast<el::proxy_base*>(&root))
    {
        el::context sctx{ctx, &p->subject(), ctx.bounds};
        p->prepare_subject(sctx);
        const bool found = FindIn(sctx, p->subject(), e, f);
        p->restore_subject(sctx);
        return found;
    }

    if (auto* i = dynamic_cast<el::indirect_base*>(&root))
    {
        return FindIn(el::context{ctx, &i->get(), ctx.bounds}, i->get(), e, f);
    }

    return false;
}
} // namespace

void VirtualList::in_context_do(const el::context& ctx, el::element& e, context_function f)
{
    FindIn(ctx, *this, e, f);
}
} // namespace nanoq::ui
