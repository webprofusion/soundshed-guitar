#pragma once

// The Models & IRs page's small pieces (ModelsIrsPage.h): an entry of its rail, a filter chip, a
// pack's header, a line of the Tags list and a tag pill of the tags dialog.

#include "ui/UiText.h"
#include "ui/library/ResourceRow.h"

namespace nanoq::ui::resource_browser
{
/// One entry of the page's rail: a name, a count at its right, and optionally a small button at
/// the far right (a saved filter's cross, a saved folder's menu). `warn` marks a folder whose
/// drive is not connected.
class RailEntry final : public Pressable
{
  public:
    RailEntry(const Theme& theme, Icons& icons, std::string label, std::string count, bool active)
        : mTheme(theme), mIcons(icons), mLabel(std::move(label)), mCount(std::move(count)), mActive(active)
    {
    }

    std::string sideIcon; // "ui-close", "ui-more"
    std::string sideTooltip;
    std::function<void(el::rect at)> onSide;
    std::string leadIcon; // before the name ("ui-folder-add")
    bool warn = false;

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Tab;
        info.name = NameOr(mLabel);
        info.value = warn ? Tr("library.driveNotConnected") : mCount;
        info.selected = mActive;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float h = metrics::Hit(30.0f, 40.0f);
        return {{100.0f, h}, {el::full_extent, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = metrics::Face(ctx.bounds, ctx.bounds.width(), 30.0f);

        if (mActive || mHover)
        {
            cnv.fill_style(mActive ? mTheme.Card() : mTheme.Text().opacity(0.04f));
            cnv.fill_round_rect(b, 6.0f);
        }

        if (mActive)
        {
            cnv.stroke_style(mTheme.Accent());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 6.0f);
        }

        const float cy = b.top + b.height() * 0.5f;
        float right = b.right - 6.0f;
        mSide = {};

        if (!sideIcon.empty() && onSide && (mHover || mActive || metrics::Touch()))
        {
            mSide = el::rect{right - 20.0f, cy - 10.0f, right, cy + 10.0f};

            if (mOverSide)
            {
                cnv.fill_style(mTheme.Text().opacity(0.1f));
                cnv.fill_round_rect(mSide, 5.0f);
            }

            mIcons.Draw(cnv, sideIcon, mSide.inset(5.0f, 5.0f), mOverSide ? mTheme.Ink() : mTheme.TextSecondary());
            right = mSide.left - 4.0f;
        }
        else if (!mCount.empty() || warn)
        {
            const auto font = Font(Weight::Regular).size(11.0f);
            const std::string text = warn ? std::string("\xE2\x9A\xA0") : mCount;
            const float w = MeasureTextWidth(text, font);
            FillText(cnv, text, font, warn ? mTheme.Warning() : mTheme.TextMuted(),
                     el::rect{right - w - 2.0f, b.top, right, b.bottom}, HAlign::Right);
            right -= w + 10.0f;
        }

        float left = b.left + 10.0f;

        if (!leadIcon.empty())
        {
            mIcons.Draw(cnv, leadIcon, el::rect{left, cy - 7.0f, left + 14.0f, cy + 7.0f}, mTheme.TextSecondary());
            left += 20.0f;
        }

        const auto font = Font(mActive ? Weight::SemiBold : Weight::Medium).size(12.0f);
        FillText(cnv, Ellipsize(cnv, mLabel, font, std::max(0.0f, right - left)), font,
                 mActive ? mTheme.Ink() : mTheme.TextSecondary(), el::rect{left, b.top, right, b.bottom}, HAlign::Left);
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state == el::mouse_button::left && !btn.down && mSide.width() > 0.0f && mSide.includes(btn.pos) &&
            onSide && !ReleasedAway(btn))
        {
            mDown = false;
            const auto run = onSide;
            run(mSide);
            return true;
        }

        return Pressable::click(ctx, btn);
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        const bool over = status != el::cursor_tracking::leaving && mSide.width() > 0.0f && mSide.includes(p);

        if (over != mOverSide)
        {
            mOverSide = over;
            ctx.view.refresh(ctx);
        }

        return Pressable::cursor(ctx, p, status);
    }

    [[nodiscard]] std::string TooltipText() const override
    {
        if (mOverSide)
        {
            return sideTooltip;
        }

        return warn ? Tr("library.driveNotConnected2",
                         {{"tooltip", (mTooltip.empty() ? std::string() : ": " + mTooltip)}})
                    : mTooltip;
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mLabel, mCount;
    bool mActive;
    bool mOverSide = false;
    el::rect mSide;
};

/// A filter in force, in the chips row: what it is and a cross that takes it off. One with no
/// cross is a plain action ("Clear all").
class FilterChip final : public Pressable
{
  public:
    FilterChip(const Theme& theme, Icons& icons, std::string label, bool cross, bool warn = false)
        : mTheme(theme), mIcons(icons), mLabel(std::move(label)), mCross(cross), mWarn(warn)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mCross ? Tr("library.removeFilter", {{"label", mLabel}}) : mLabel);
        return info;
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, Font(Weight::Medium).size(11.0f)) + (mCross ? 34.0f : 20.0f);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float w = Width();
        const float h = metrics::Hit(24.0f, 36.0f);
        return {{w, h}, {w, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = metrics::Face(ctx.bounds, ctx.bounds.width(), 24.0f);
        const auto tone = mWarn ? mTheme.Warning() : mTheme.Accent();

        if (mCross || mWarn)
        {
            cnv.fill_style(tone.opacity(mHover ? 0.3f : 0.18f));
            cnv.fill_round_rect(b, b.height() * 0.5f);
        }
        else if (mHover)
        {
            cnv.fill_style(mTheme.Text().opacity(0.06f));
            cnv.fill_round_rect(b, b.height() * 0.5f);
        }

        const auto font = Font(Weight::Medium).size(11.0f);
        const float cy = b.top + b.height() * 0.5f;
        FillText(cnv, mLabel, font, mCross || mWarn ? mTheme.Ink() : mTheme.TextSecondary(),
                 el::rect{b.left + 10.0f, b.top, b.right - (mCross ? 22.0f : 8.0f), b.bottom}, HAlign::Left);

        if (mCross)
        {
            mIcons.Draw(cnv, "ui-close", el::rect{b.right - 19.0f, cy - 4.5f, b.right - 10.0f, cy + 4.5f},
                        mHover ? mTheme.Ink() : mTheme.TextSecondary());
        }
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mLabel;
    bool mCross, mWarn;
};

/// A pack's header in the library list: a chevron, the pack's picture, its name over what it
/// holds, and its menu. A click opens or closes it; nothing else is on it.
class PackHeader final : public Pressable
{
  public:
    static constexpr float kHeight = 44.0f;

    PackHeader(const Theme& theme, Icons& icons, std::string title, std::string meta, bool open)
        : mTheme(theme), mIcons(icons), mTitle(std::move(title)), mMeta(std::move(meta)), mOpen(open)
    {
    }

    std::function<std::shared_ptr<artist::image>()> picture;
    std::function<void(el::rect at)> onMenu;

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mTitle);
        info.value = mMeta;
        info.expanded = mOpen ? 1 : 0;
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
        const auto face = ctx.bounds.inset(0.0f, 2.0f);
        cnv.fill_style(
            mTheme.DarkOr(el::rgba(255, 255, 255, mHover ? 18 : 11), mHover ? mTheme.Elevated() : mTheme.Card()));
        cnv.fill_round_rect(face, 6.0f);
        const float cy = face.top + face.height() * 0.5f;
        // Reserve the checkbox column (8 px inset + 16 px box + 8 px gap = 32 px) so pack
        // thumbnails line up with selectable rows and never jump horizontally.
        float x = face.left + 32.0f;

        {
            const el::rect slot{x, cy - 16.0f, x + 32.0f, cy + 16.0f};
            const auto image = picture ? picture() : nullptr;
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(slot, 4.0f);

            if (image)
            {
                cnv.clip();
                DrawImageCovering(cnv, *image, slot);
            }
            else
            {
                cnv.fill_style(mTheme.Input());
                cnv.fill();
                mIcons.Draw(cnv, "ui-package", slot.inset(9.0f, 9.0f), mTheme.TextSecondary());
            }

            x = slot.right + 12.0f;
        }

        float right = face.right - 8.0f;
        mMenu = {};

        if (onMenu)
        {
            mMenu = el::rect{right - 28.0f, cy - 14.0f, right, cy + 14.0f};

            if (mOverMenu)
            {
                cnv.fill_style(mTheme.Text().opacity(0.1f));
                cnv.fill_round_rect(mMenu, 6.0f);
            }

            mIcons.Draw(cnv, "ui-more", mMenu.inset(7.0f, 7.0f),
                        mOverMenu ? mTheme.Ink() : mTheme.TextSecondary().opacity(mHover ? 1.0f : 0.6f));
            right = mMenu.left - 2.0f;
        }

        // Expand chevron on the right, matching the resource picker and web group header.
        const el::rect chevron{right - 24.0f, face.top, right, face.bottom};
        FillText(cnv, mOpen ? "\xE2\x96\xB4" : "\xE2\x96\xBE", Font(Weight::Regular).size(12.0f),
                 mTheme.TextSecondary(), chevron, HAlign::Centre);
        right = chevron.left - 6.0f;

        const auto titleFont = Font(Weight::SemiBold).size(12.0f);
        const auto metaFont = Font(Weight::Regular).size(11.0f);
        FillText(cnv, Ellipsize(cnv, mTitle, titleFont, std::max(0.0f, right - x)), titleFont, mTheme.Ink(),
                 el::rect{x, face.top + 4.0f, right, face.top + 21.0f}, HAlign::Left);
        FillText(cnv, Ellipsize(cnv, mMeta, metaFont, std::max(0.0f, right - x)), metaFont, mTheme.TextMuted(),
                 el::rect{x, face.top + 21.0f, right, face.bottom - 4.0f}, HAlign::Left);
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state == el::mouse_button::right && onMenu)
        {
            if (btn.down)
            {
                const auto run = onMenu;
                run(el::rect{btn.pos.x, btn.pos.y, btn.pos.x + 1.0f, btn.pos.y + 1.0f});
            }

            return true;
        }

        if (btn.state == el::mouse_button::left && !btn.down && mMenu.width() > 0.0f && mMenu.includes(btn.pos) &&
            onMenu && !ReleasedAway(btn))
        {
            mDown = false;
            const auto run = onMenu;
            run(mMenu);
            return true;
        }

        return Pressable::click(ctx, btn);
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        const bool over = status != el::cursor_tracking::leaving && mMenu.width() > 0.0f && mMenu.includes(p);

        if (over != mOverMenu)
        {
            mOverMenu = over;
            ctx.view.refresh(ctx);
        }

        return Pressable::cursor(ctx, p, status);
    }

    [[nodiscard]] std::string TooltipText() const override
    {
        return mOverMenu ? std::string(Tr("common.more3")) : mTooltip;
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mTitle, mMeta;
    bool mOpen;
    bool mOverMenu = false;
    el::rect mMenu;
};

/// One tag of the Tags list: a tick while it is on, the tag and how many carry it, where that is known. Whether it is
/// on is read as it draws, so ticking it rebuilds nothing.
class TagPickRow final : public Pressable
{
  public:
    TagPickRow(const Theme& theme, Icons& icons, std::string tag, int count)
        : mTheme(theme), mIcons(icons), mTag(std::move(tag)), mCount(count)
    {
    }

    std::function<bool()> on;

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::CheckBox;
        info.name = NameOr(mTag);
        info.value = mCount > 0 ? std::to_string(mCount) : std::string();
        info.toggled = on && on() ? 1 : 0;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float h = metrics::Hit(28.0f, 40.0f);
        return {{100.0f, h}, {el::full_extent, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const bool isOn = on && on();

        if (mHover)
        {
            cnv.fill_style(mTheme.Text().opacity(0.06f));
            cnv.fill_round_rect(b.inset(2.0f, 1.0f), 5.0f);
        }

        const float cy = b.top + b.height() * 0.5f;

        if (isOn)
        {
            mIcons.Draw(cnv, "ui-check", el::rect{b.left + 11.0f, cy - 6.0f, b.left + 23.0f, cy + 6.0f},
                        mTheme.Accent());
        }

        const auto countFont = Font(Weight::Regular).size(11.0f);
        const auto count = mCount > 0 ? std::to_string(mCount) : std::string();
        const float cw = MeasureTextWidth(count, countFont);
        FillText(cnv, count, countFont, mTheme.TextMuted(),
                 el::rect{b.right - cw - 12.0f, b.top, b.right - 10.0f, b.bottom}, HAlign::Right);
        const auto font = Font(isOn ? Weight::SemiBold : Weight::Regular).size(12.0f);
        const float left = b.left + 34.0f, right = b.right - cw - 20.0f;
        FillText(cnv, Ellipsize(cnv, mTag, font, std::max(0.0f, right - left)), font,
                 isOn ? mTheme.Ink() : mTheme.Text(), el::rect{left, b.top, right, b.bottom}, HAlign::Left);
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mTag;
    int mCount;
};

/// A tag on the selection, in the tags dialog: a pill with a cross that takes it off every item.
/// One only some of the selection carries is drawn hollow; a click on it puts it on the rest.
class TagPill final : public Pressable
{
  public:
    TagPill(const Theme& theme, Icons& icons, std::string tag, bool partial)
        : mTheme(theme), mIcons(icons), mTag(std::move(tag)), mPartial(partial)
    {
    }

    std::function<void()> onRemove;
    std::string partialTooltip; // "On 2 of 5. Click to put it on all."

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mTag);
        info.value = mPartial ? partialTooltip : std::string();
        return info;
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mTag, Font(Weight::Medium).size(11.0f)) + 36.0f;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float w = Width();
        const float h = metrics::Hit(24.0f, 36.0f);
        return {{w, h}, {w, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = metrics::Face(ctx.bounds, ctx.bounds.width(), 24.0f);
        const float radius = b.height() * 0.5f;

        if (mPartial)
        {
            cnv.fill_style(mTheme.Text().opacity(mHover ? 0.08f : 0.03f));
            cnv.fill_round_rect(b, radius);
            cnv.stroke_style(mTheme.BorderStrong());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), radius);
        }
        else
        {
            cnv.fill_style(mTheme.Accent().opacity(mHover ? 0.3f : 0.2f));
            cnv.fill_round_rect(b, radius);
        }

        const float cy = b.top + b.height() * 0.5f;
        mCross = el::rect{b.right - 22.0f, b.top, b.right, b.bottom};
        FillText(cnv, mTag, Font(Weight::Medium).size(11.0f), mPartial ? mTheme.TextSecondary() : mTheme.Ink(),
                 el::rect{b.left + 10.0f, b.top, mCross.left, b.bottom}, HAlign::Left);
        mIcons.Draw(cnv, "ui-close", el::rect{b.right - 19.0f, cy - 4.5f, b.right - 10.0f, cy + 4.5f},
                    mOverCross ? mTheme.Ink() : mTheme.TextSecondary());
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state == el::mouse_button::left && !btn.down && mCross.includes(btn.pos) && onRemove &&
            !ReleasedAway(btn))
        {
            mDown = false;
            const auto run = onRemove;
            run();
            return true;
        }

        return Pressable::click(ctx, btn);
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        const bool over = status != el::cursor_tracking::leaving && mCross.includes(p);

        if (over != mOverCross)
        {
            mOverCross = over;
            ctx.view.refresh(ctx);
        }

        return Pressable::cursor(ctx, p, status);
    }

    [[nodiscard]] std::string TooltipText() const override
    {
        return mOverCross ? std::string(Tr("library.removeFromTheSelection"))
                          : (mPartial ? partialTooltip : std::string());
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mTag;
    bool mPartial;
    bool mOverCross = false;
    el::rect mCross;
};
} // namespace nanoq::ui::resource_browser
