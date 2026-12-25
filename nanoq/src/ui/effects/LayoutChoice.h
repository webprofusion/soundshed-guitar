#pragma once

// One choice in the Effect layout popover (LayoutPicker.cpp): the web's .layout-picker-option and
// its drop-down's trigger and items (layoutPicker.ts).

#include "ui/UiText.h"
#include "ui/widgets/Buttons.h"
#include "ui/widgets/Graphics.h"
#include "ui/widgets/Pressable.h"
#include "ui/widgets/TextDraw.h"
#include "ui/widgets/Theme.h"

#include <algorithm>
#include <memory>
#include <string>

namespace nanoq::ui
{
/// One choice in the picker (.layout-picker-option and its dropdown's trigger and items): an
/// optional radio, a 44 x 30 picture (the layout's thumbnail, else an icon), the name with a
/// Factory badge, and a muted line under it. Lit in the accent when it is the one chosen.
class LayoutChoice final : public Pressable
{
  public:
    enum class Kind
    {
        Option,  // one of the standard / custom radio pair
        Trigger, // the custom layouts' drop-down, closed or open
        Item,    // a row of that drop-down's list
    };

    LayoutChoice(const Theme& theme, Icons& icons, Kind kind) : mTheme(theme), mIcons(icons), mKind(kind)
    {
    }

    LayoutChoice& Content(std::string name, std::string meta)
    {
        mName = std::move(name);
        mMeta = std::move(meta);
        return *this;
    }

    LayoutChoice& Picture(std::shared_ptr<artist::image> image, std::string icon)
    {
        mImage = std::move(image);
        mIcon = std::move(icon);
        return *this;
    }

    LayoutChoice& Badge(std::string badge)
    {
        mBadge = std::move(badge);
        return *this;
    }

    /// The radio's dot, and for an option or an item its lit face: this is the one chosen.
    LayoutChoice& Chosen(bool chosen)
    {
        mChosen = chosen;
        return *this;
    }

    LayoutChoice& Open(bool open)
    {
        mOpen = open;
        return *this;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mName);
        info.help = mMeta;

        switch (mKind)
        {
        case Kind::Option:
            info.role = AccessRole::Tab;
            info.selected = mChosen;
            break;
        case Kind::Trigger:
            info.role = AccessRole::ComboBox;
            info.name = NameOr(Tr("common.customLayout"));
            info.value = mName;
            info.expanded = mOpen ? 1 : 0;
            break;
        case Kind::Item:
            info.role = AccessRole::ListItem;
            info.selected = mChosen;
            break;
        }

        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{160.0f, kHeight}, {el::full_extent, kHeight}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        constexpr float kRadius = 8.0f;
        const bool lit = mChosen && mKind != Kind::Trigger;

        // .layout-picker-option.is-active: an accent edge over a faint accent wash; under the
        // pointer a faint face; the trigger always has its field's edge.
        if (lit)
        {
            cnv.fill_style(mTheme.Accent().opacity(0.12f));
            cnv.fill_round_rect(b, kRadius);
            cnv.stroke_style(mTheme.Accent().opacity(0.55f));
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), kRadius);
        }
        else if (mKind == Kind::Trigger)
        {
            cnv.fill_style(mTheme.Text().opacity(mHover ? 0.08f : 0.04f));
            cnv.fill_round_rect(b, kRadius);
            cnv.stroke_style(mHover ? mTheme.Accent() : mTheme.BorderStrong());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), kRadius);
        }
        else if (mHover)
        {
            cnv.fill_style(mTheme.Text().opacity(0.06f));
            cnv.fill_round_rect(b, kRadius);
        }

        float x = b.left + 7.0f;
        const float cy = b.top + b.height() * 0.5f;

        if (mKind == Kind::Option)
        {
            const el::point centre{x + 8.0f, cy};
            cnv.fill_style(mTheme.Bar());
            cnv.begin_path();
            cnv.add_circle({centre, 8.0f});
            cnv.fill();
            cnv.stroke_style(mChosen || mHover ? mTheme.Accent() : mTheme.BorderStrong());
            cnv.line_width(1.0f);
            cnv.begin_path();
            cnv.add_circle({centre, 7.5f});
            cnv.stroke();

            if (mChosen)
            {
                cnv.fill_style(mTheme.Accent());
                cnv.begin_path();
                cnv.add_circle({centre, 4.0f});
                cnv.fill();
            }

            x += 16.0f + 9.0f;
        }

        // The picture (.layout-picker-option-thumb): the layout's own, cropped to fill, else the
        // icon of what the choice is.
        const el::rect thumb{x, cy - 15.0f, x + 44.0f, cy + 15.0f};
        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(thumb, 4.0f);
            cnv.clip();
            cnv.fill_style(mTheme.Text().opacity(0.07f));
            cnv.fill_rect(thumb);

            if (mImage)
            {
                DrawImageCovering(cnv, *mImage, thumb);
            }
            else if (!mIcon.empty())
            {
                const auto c = cycfi::artist::center_point(thumb);
                mIcons.Draw(cnv, mIcon, el::rect{c.x - 8.0f, c.y - 8.0f, c.x + 8.0f, c.y + 8.0f}, mTheme.TextMuted());
            }
        }

        x = thumb.right + 9.0f;
        const float right = b.right - (mKind == Kind::Trigger ? 30.0f : 8.0f);
        const auto nameFont = Font(Weight::SemiBold).size(metrics::Readable(12.0f));
        const auto metaFont = Font(Weight::Regular).size(metrics::Readable(10.5f));
        const auto badgeFont = Font(Weight::SemiBold).size(10.0f);
        const std::string badge = Upper(mBadge);
        const float badgeW = badge.empty() ? 0.0f : TrackedWidth(cnv, badge, badgeFont, 0.08f) + 12.0f;
        const float nameRoom = std::max(20.0f, right - x - (badgeW > 0.0f ? badgeW + 6.0f : 0.0f));
        const auto name = Ellipsize(cnv, mName, nameFont, nameRoom);
        const float nameW = MeasureTextWidth(name, nameFont);
        const float nameTop = mMeta.empty() ? cy - 9.0f : cy - 16.0f;
        FillText(cnv, name, nameFont, mTheme.Text(), el::rect{x, nameTop, x + nameW + 1.0f, nameTop + 18.0f},
                 HAlign::Left);

        // .layout-picker-badge: a small pill of spaced capitals after the name.
        if (badgeW > 0.0f)
        {
            const float bx = x + nameW + 6.0f;
            const el::rect pill{bx, nameTop + 3.0f, bx + badgeW, nameTop + 15.0f};
            cnv.fill_style(mTheme.Text().opacity(0.12f));
            cnv.fill_round_rect(pill, 6.0f);
            FillTrackedText(cnv, badge, badgeFont, mTheme.TextSecondary(), pill.inset(6.0f, 0.0f), HAlign::Left, 0.08f);
        }

        if (!mMeta.empty())
        {
            FillText(cnv, Ellipsize(cnv, mMeta, metaFont, right - x), metaFont, mTheme.TextMuted(),
                     el::rect{x, cy + 1.0f, right, cy + 17.0f}, HAlign::Left);
        }

        if (mKind == Kind::Trigger)
        {
            // The caret turns up while the list is down (.layout-picker-dropdown[open]).
            const el::rect at{b.right - 24.0f, cy - 6.0f, b.right - 12.0f, cy + 6.0f};
            auto state = cnv.new_state();

            if (mOpen)
            {
                const auto c = cycfi::artist::center_point(at);
                cnv.translate(c.x, c.y);
                cnv.rotate(3.14159265f);
                cnv.translate(-c.x, -c.y);
            }

            mIcons.Draw(cnv, "ui-caret", at, mTheme.TextSecondary());
        }
    }

    static constexpr float kHeight = 44.0f;

  private:
    const Theme& mTheme;
    Icons& mIcons;
    Kind mKind;
    std::string mName, mMeta, mBadge, mIcon;
    std::shared_ptr<artist::image> mImage;
    bool mChosen = false, mOpen = false;
};
} // namespace nanoq::ui
