#pragma once

// An offer drawn as a dashed chip ("+ Save this filter", "+ plexi"), and the "SUGGESTED" row of
// tags under a tags field: a click on one hands its tag over and takes the chip away
// (the web UI's .tag-suggest-row and .tones-saved-filter-add).

#include "ui/UiText.h"
#include "ui/widgets/Graphics.h"
#include "ui/widgets/Layout.h"
#include "ui/widgets/Pressable.h"
#include "ui/widgets/TextDraw.h"
#include "ui/widgets/Theme.h"
#include "ui/widgets/Widgets.h"

#include <algorithm>
#include <functional>
#include <memory>
#include <string>
#include <utility>
#include <vector>

namespace nanoq::ui
{
/// A pill with a dashed edge: something that is not there yet and a click would add.
class DashedChip final : public Pressable
{
  public:
    DashedChip(const Theme& theme, std::string label, float size = 11.0f)
        : mTheme(theme), mLabel(std::move(label)), mSize(size)
    {
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, Font(Weight::Medium).size(mSize)) + 20.0f;
    }

    [[nodiscard]] static float Height()
    {
        return 22.0f;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mLabel);
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{Width(), Height()}, {Width(), Height()}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        const auto accent = mTheme.Accent();

        if (mHover)
        {
            cnv.fill_style(accent.opacity(0.10f));
            cnv.fill_round_rect(b, b.height() * 0.5f);
        }

        cnv.stroke_style(mHover ? accent : mTheme.TextSecondary().opacity(0.7f));
        cnv.line_width(1.0f);
        StrokeDashedRoundRect(cnv, b, b.height() * 0.5f, 4.0f, 3.0f);
        FillText(cnv, mLabel, Font(Weight::Medium).size(mSize), mHover ? mTheme.Ink() : mTheme.TextSecondary(), b,
                 HAlign::Centre);
    }

  private:
    const Theme& mTheme;
    std::string mLabel;
    float mSize;
};

/// The tags still on offer under a tags field, and where they are drawn.
struct SuggestedTags
{
    SlotPtr slot;        // the row, refilled as chips are taken; empty once none is left
    float height = 0.0f; // the room it takes as first drawn (0 with nothing to suggest)
};

namespace suggested_tags
{
struct State
{
    const Theme& theme;
    el::view& view;
    std::vector<std::string> remaining;
    float width;
    el::color labelColour;
    std::function<void(const std::string&)> onAdd;
};

constexpr float kRowHeight = 26.0f;
constexpr float kGap = 6.0f;

/// "SUGGESTED" and a chip for each tag left, wrapped at the row's width. `height` gets its room.
inline Ptr Build(const std::shared_ptr<State>& state, const std::weak_ptr<Slot>& slot, float* height = nullptr)
{
    if (state->remaining.empty())
    {
        if (height != nullptr)
        {
            *height = 0.0f;
        }

        return VGap(0.0f);
    }

    auto label = std::make_shared<Text>(state->theme, TrUpper("common.suggested"), 10.0f, Weight::SemiBold);
    label->Colour(state->labelColour).Tracking(0.06f).Fixed(true);
    const float labelWidth =
        MeasureTextWidth(TrUpper("common.suggested"), Font(Weight::SemiBold).size(10.0f)) * 1.12f + 4.0f;

    std::vector<Ptr> rows, row{FixedWidth(labelWidth, Middle(label))};
    float x = labelWidth;

    for (const auto& tag : state->remaining)
    {
        auto chip = std::make_shared<DashedChip>(state->theme, "+ " + tag);
        chip->Tooltip(Tr("library.addTheTag", {{"tag", tag}}));
        chip->onClick = [state, slot, tag] {
            state->onAdd(tag);
            std::erase(state->remaining, tag);
            // Refilled once this click is over: the chip clicked is in the row being replaced.
            state->view.post([state, slot] {
                if (const auto row = slot.lock())
                {
                    Fill(*row, Build(state, slot));
                    state->view.layout();
                    state->view.refresh();
                }
            });
        };
        const float w = std::min(chip->Width(), std::max(40.0f, state->width - labelWidth - kGap));

        if (x + kGap + w > state->width && row.size() > 1)
        {
            row.push_back(Stretch());
            rows.push_back(FixedHeight(kRowHeight, Row(row)));
            row = {HGap(labelWidth)};
            x = labelWidth;
        }

        row.push_back(HGap(kGap));
        row.push_back(FixedWidth(w, Middle(chip)));
        x += kGap + w;
    }

    row.push_back(Stretch());
    rows.push_back(FixedHeight(kRowHeight, Row(row)));

    if (height != nullptr)
    {
        *height = kRowHeight * static_cast<float>(rows.size());
    }

    return Col(rows);
}
} // namespace suggested_tags

/// The suggestions row for a tags field `width` wide. `onAdd` is given the tag of a chip clicked;
/// the chip then goes, and the row with the last of them.
[[nodiscard]] inline SuggestedTags MakeSuggestedTags(const Theme& theme, el::view& view,
                                                     std::vector<std::string> suggestions, float width,
                                                     el::color labelColour,
                                                     std::function<void(const std::string&)> onAdd)
{
    SuggestedTags out;
    out.slot = MakeSlot();
    auto state = std::make_shared<suggested_tags::State>(
        suggested_tags::State{theme, view, std::move(suggestions), width, labelColour, std::move(onAdd)});
    Fill(*out.slot, suggested_tags::Build(state, out.slot, &out.height));
    return out;
}
} // namespace nanoq::ui
