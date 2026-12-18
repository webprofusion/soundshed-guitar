#pragma once

// A long list that makes only the rows near what is shown, as the web UI's virtualList.ts does:
// the rows in the scroller's window and `overscan` either side of it are held, the others made
// again when they come back into view. Each row's height is known up front (or measured once,
// for a row that cannot say), so the list is its full height and the scroller's bar is right.

#include <elements.hpp>

#include <cstddef>
#include <functional>
#include <optional>
#include <utility>
#include <vector>

namespace nanoq::ui
{
namespace el = cycfi::elements;

/// One row of a VirtualList: its height (gap included), or a negative one to measure the row
/// once it is made, and how to make it.
struct VirtualRow
{
    float height = 0.0f;
    std::function<el::element_ptr()> make;
};

/// The rows, for Elements' list.
class VirtualRows final : public el::cell_composer
{
  public:
    explicit VirtualRows(std::vector<VirtualRow> rows) : mRows(std::move(rows)), mMeasured(mRows.size())
    {
    }

    std::size_t size() const override
    {
        return mRows.size();
    }

    void resize(std::size_t size) override
    {
        mRows.resize(size);
        mMeasured.resize(size);
    }

    el::element_ptr compose(std::size_t index) override;
    limits secondary_axis_limits(const el::basic_context& ctx) const override;
    float main_axis_size(std::size_t index, const el::basic_context& ctx) const override;

  private:
    mutable std::vector<VirtualRow> mRows;
    mutable std::vector<el::element_ptr> mMeasured; // a measured row, kept: it is what was measured
};

/// Elements' list, holding the rows in view and `overscan` each side, and the focused one
/// wherever it is. The focus walk (Focus.cpp) visits only the held rows, so Tab moves into a row
/// near the window and scrolling it into view brings the next ones in.
class VirtualList final : public el::list
{
  public:
    explicit VirtualList(std::shared_ptr<VirtualRows> rows, std::size_t overscan = 6)
        : el::list(std::move(rows), false), mOverscan(overscan)
    {
    }

    void draw(const el::context& ctx) override;
    void layout(const el::context& ctx) override;
    // Finds a held row wherever it is, not only one in view, so a row Tab moves to below the
    // window is scrolled into view.
    void in_context_do(const el::context& ctx, el::element& e, context_function f) override;
    // Asked of the held rows only: Elements asks every child, which would make them all.
    bool wants_focus() const override;
    bool wants_control() const override;

    /// Whether row `index` is made now.
    [[nodiscard]] bool Held(std::size_t index) const
    {
        return index < _cells.size() && _cells[index].elem_ptr != nullptr;
    }

    /// How far down it was scrolled when last drawn, in pixels.
    [[nodiscard]] float Scrolled() const
    {
        return mScrolled;
    }

    /// Scrolls the scroller holding it to `scrolled` pixels down at its first layout: a rebuilt
    /// list stays where the one it replaces was.
    void StartAt(float scrolled)
    {
        mStartAt = scrolled;
        // Where it is until drawn: rebuilt again before a layout, the next list starts here too.
        mScrolled = scrolled;
    }

    /// Brings the rows from `top` to `bottom` (pixels down the list) into view at its first
    /// layout, if they are not, scrolling no further than that takes.
    void Reveal(float top, float bottom)
    {
        mReveal = std::pair(top, bottom);
    }

  private:
    std::size_t mOverscan;
    float mScrolled = 0.0f;
    std::optional<float> mStartAt;
    std::optional<std::pair<float, float>> mReveal;
};
} // namespace nanoq::ui
