#pragma once

// The one row a model or an IR is listed as: on Tones > Models & IRs (library and folder sources)
// and in a slot's resource dialog (pick mode). A tick box, the picture, the name over one line of
// facts and tag pills, state badges, and the same actions everywhere (Shell::MakeResourceRow
// fills one in from a RowSpec).
//
// Everything that changes without the list being rebuilt (ticked, highlighted, being listened
// to, starred) is read as the row draws, so a tick or a heart redraws one row and builds nothing.

#include "ui/UiText.h"
#include "ui/library/ResourceBrowserParts.h"

#include <functional>
#include <string>
#include <vector>

namespace nanoq::ui::resource_browser
{
/// A real tick box: a square of fixed size that fills with the accent and a tick when on. The
/// row's text starts at the same place either way.
inline void DrawTickBox(artist::canvas& cnv, const Theme& theme, Icons& icons, const el::rect& box, bool on, bool hover)
{
    cnv.fill_style(on ? theme.Accent() : theme.Input());
    cnv.fill_round_rect(box, 4.0f);
    cnv.stroke_style(on ? theme.Accent() : (hover ? theme.TextSecondary() : theme.BorderStrong()));
    cnv.line_width(1.0f);
    cnv.stroke_round_rect(box.inset(0.5f, 0.5f), 4.0f);

    if (on)
    {
        icons.Draw(cnv, "ui-check", box.inset(2.5f, 2.5f), theme.OnAccent());
    }
}

class ResourceRow final : public el::element, public Focusable, public TapTarget
{
  public:
    static constexpr float kHeight = 48.0f;
    static constexpr float kGroupIndent = 24.0f;

    ResourceRow(const Theme& theme, Icons& icons, std::string title)
        : mTheme(theme), mIcons(icons), mTitle(std::move(title))
    {
    }

    // ── What it says ──
    std::string kind;    // "Model · Amps"
    std::string creator; // drawn "by <creator>"; a click filters when onCreator is set
    std::string rest;    // the other facts, joined
    std::vector<std::string> tags;

    struct Badge
    {
        enum class Tone
        {
            Quiet, // "In use"
            Warn,  // "Not found", "Moved", "Drive not connected"
            Link   // "3 copies": a click shows them
        };

        std::string text;
        Tone tone = Tone::Quiet;
        std::function<void()> onClick;
        std::string tooltip;
    };

    std::vector<Badge> badges;
    std::function<std::shared_ptr<artist::image>()> picture; // read as it draws: it may arrive later
    std::string icon;                                        // in the picture's place (a folder)
    std::string fullName;                                    // where the title leaves its pack's name out

    // ── Its state, read as it draws ──
    std::function<bool()> ticked;      // given: a tick box is drawn
    std::function<bool()> highlighted; // the keyboard's place in the list
    std::function<bool()> marked;      // being listened to
    bool selected = false;             // pick mode: the choice
    bool dimmed = false;               // listed, not to be had (its drive is away)
    bool groupMember = false;          // under its pack's header
    bool tickSpace = false;            // no tick box, but the room of one: a folder among ticked rows

    // ── What it does ──
    struct Action
    {
        std::string icon;
        std::string tooltip;
        std::function<void(el::rect row)> onClick;
        std::function<bool()> lit; // drawn in the accent while true (a favourite, its heart filled)
        bool enabled = true;
        std::string label; // words in place of the icon: the quiet "In library" mark
    };

    std::vector<Action> actions;
    std::function<void(bool range)> onTick; // `range`: Shift was held
    std::function<void()> onClick, onDouble, onActivate, onStar;
    std::function<void(el::rect row)> onMenu;
    std::function<void(const std::string& tag)> onTag;
    std::function<void()> onCreator;
    std::function<void()> onShown; // once, the first time it is drawn
    el::rect bounds;               // where it was last drawn, for a menu to hang from

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info;
        info.role = AccessRole::ListItem;
        info.name = NameOr(mTitle);
        info.value = kind;

        for (const auto* part : {&creator, &rest})
        {
            if (!part->empty())
            {
                info.value += (info.value.empty() ? "" : ", ") +
                              (part == &creator ? Tr("common.by", {{"author", *part}}) : *part);
            }
        }

        for (const auto& badge : badges)
        {
            info.value += (info.value.empty() ? "" : ", ") + badge.text;
        }

        info.selected = selected || (ticked && ticked());
        return info;
    }

    bool Activate(const el::rect&) override
    {
        return RunFromCopy(onActivate ? onActivate : (onDouble ? onDouble : onClick));
    }

    bool wants_focus() const override
    {
        return FocusWanted(onClick || onDouble || onActivate);
    }

    void begin_focus(focus_request) override
    {
        NoteFocus(true);
    }

    bool end_focus() override
    {
        NoteFocus(false);
        return true;
    }

    bool wants_control() const override
    {
        return true;
    }

    // With focus: Enter listens (or takes it, in pick mode), Space ticks it (or picks it), F stars
    // it and the Menu key opens its menu.
    bool key(const el::context& ctx, el::key_info k) override
    {
        if (IsMenuKey(k) && onMenu)
        {
            onMenu(ctx.bounds);
            return true;
        }

        if (k.action != el::key_action::press || (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) != 0)
        {
            return false;
        }

        if (k.key == el::key_code::space)
        {
            if (onTick)
            {
                onTick((k.modifiers & el::mod_shift) != 0);
                ctx.view.refresh(ctx);
                return true;
            }

            return RunFromCopy(onClick ? onClick : onDouble);
        }

        if (k.key == el::key_code::f && onStar)
        {
            return RunFromCopy(onStar);
        }

        return (k.key == el::key_code::enter || k.key == el::key_code::kp_enter) && Activate(ctx.bounds);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{160.0f, kHeight}, {el::full_extent, kHeight}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        auto b = ctx.bounds;

        if (onShown)
        {
            const auto shown = std::move(onShown);
            onShown = nullptr;
            shown();
        }

        if (groupMember)
        {
            // On the left only: its actions stay in line with those of the rows outside a pack.
            b.left += kGroupIndent;
        }

        bounds = b;

        const auto face = b.inset(0.0f, 2.0f);
        const bool isHighlighted = highlighted && highlighted();
        const bool isTicked = ticked && ticked();
        cnv.fill_style(selected || isTicked ? mTheme.Accent().opacity(selected ? 0.22f : 0.12f).level(0.8f)
                                            : mTheme.DarkOr(el::rgba(255, 255, 255, mHover ? 14 : 7),
                                                            mHover ? mTheme.Elevated() : mTheme.Card()));
        cnv.fill_round_rect(face, 6.0f);

        if (selected)
        {
            cnv.stroke_style(mTheme.Accent().opacity(0.45f));
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(face.inset(0.5f, 0.5f), 6.0f);
        }

        // The keyboard's place: an outline in the text's colour, which neither the choice (an
        // accent fill) nor a tick is.
        if (isHighlighted)
        {
            cnv.stroke_style(mTheme.Text().opacity(0.55f));
            cnv.line_width(1.5f);
            cnv.stroke_round_rect(face.inset(0.75f, 0.75f), 6.0f);
        }

        if (marked && marked())
        {
            DrawRowMark(cnv, face, mTheme.Accent(), mTheme.Border(), 6.0f);
        }

        if (groupMember)
        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(face, 6.0f);
            cnv.clip();
            cnv.fill_style(mTheme.Border());
            cnv.fill_rect(el::rect{face.left, face.top, face.left + 2.0f, face.bottom});
        }

        const float cy = face.top + face.height() * 0.5f;
        float x = face.left + 8.0f;

        if (ticked)
        {
            mTick = el::rect{x, cy - 8.0f, x + 16.0f, cy + 8.0f};
            DrawTickBox(cnv, mTheme, mIcons, mTick, isTicked, mHoverPart == Part::Tick);
            x = mTick.right + 8.0f;
        }
        else
        {
            mTick = {};
            x += tickSpace ? 24.0f : 0.0f;
        }

        // The picture's slot: the picture, else an icon (a folder), else an empty box, so names
        // line up down the list.
        {
            const el::rect slot{x, cy - kSlot * 0.5f, x + kSlot, cy + kSlot * 0.5f};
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

                if (!icon.empty())
                {
                    mIcons.Draw(cnv, icon, slot.inset(10.0f, 10.0f), mTheme.TextSecondary());
                }
            }

            x = slot.right + 12.0f;
        }

        // The actions, last first from the right: always there (a touch screen has no hover),
        // quiet until the pointer is on the row.
        float right = face.right - 8.0f;
        mActionRects.assign(actions.size(), el::rect{});

        for (std::size_t i = actions.size(); i-- > 0;)
        {
            const auto& action = actions[i];

            if (!action.label.empty())
            {
                const auto font = Font(Weight::Medium).size(11.0f);
                const float w = MeasureTextWidth(action.label, font) + 18.0f;
                const el::rect r{right - w, cy - 13.0f, right, cy + 13.0f};
                mActionRects[i] = r;
                mIcons.Draw(cnv, action.icon, el::rect{r.left, cy - 6.0f, r.left + 12.0f, cy + 6.0f},
                            mTheme.TextMuted());
                FillText(cnv, action.label, font, mTheme.TextMuted(),
                         el::rect{r.left + 16.0f, r.top, r.right, r.bottom}, HAlign::Left);
                right = r.left - 6.0f;
                continue;
            }

            const el::rect r{right - kAction, cy - kAction * 0.5f, right, cy + kAction * 0.5f};
            mActionRects[i] = r;
            const bool hot = mHoverPart == Part::Action && mHoverIndex == static_cast<int>(i) && action.enabled;
            const bool lit = action.lit && action.lit();

            if (hot)
            {
                cnv.fill_style(mTheme.Text().opacity(0.1f));
                cnv.fill_round_rect(r, 6.0f);
            }

            mIcons.Draw(cnv, lit && action.icon == "ui-heart" ? "ui-heart-filled" : action.icon, r.inset(7.0f, 7.0f),
                        !action.enabled            ? mTheme.TextMuted().opacity(0.3f)
                        : lit                      ? mTheme.Accent()
                        : action.icon == "ui-play" ? mTheme.Accent().opacity(mHover ? 1.0f : 0.75f)
                        : hot                      ? mTheme.Ink()
                                                   : mTheme.TextSecondary().opacity(mHover ? 1.0f : 0.6f));
            right = r.left - 2.0f;
        }

        right -= 8.0f;
        const auto titleFont = Font(Weight::SemiBold).size(12.5f);
        const auto detailFont = Font(Weight::Regular).size(11.0f);
        const auto ink = dimmed ? mTheme.TextMuted() : mTheme.Ink();
        const el::rect titleLine{x, face.top + 5.0f, right, face.top + 22.0f};
        const el::rect metaLine{x, face.top + 23.0f, right, face.bottom - 4.0f};

        // The badges at the title line's right end; the title takes what is left.
        float badgeLeft = right;
        mBadgeRects.assign(badges.size(), el::rect{});
        const auto badgeFont = Font(Weight::SemiBold).size(11.0f);

        for (std::size_t i = badges.size(); i-- > 0;)
        {
            const float w = MeasureTextWidth(badges[i].text, badgeFont) + 12.0f;

            if (badgeLeft - w < x + 80.0f)
            {
                break; // the name keeps some room
            }

            const el::rect r{badgeLeft - w, titleLine.top + 1.0f, badgeLeft, titleLine.bottom - 1.0f};
            mBadgeRects[i] = r;
            const bool hot = mHoverPart == Part::Badge && mHoverIndex == static_cast<int>(i) && badges[i].onClick;
            const auto tone = badges[i].tone == Badge::Tone::Warn   ? mTheme.Warning()
                              : badges[i].tone == Badge::Tone::Link ? mTheme.Accent()
                                                                    : mTheme.TextSecondary();
            cnv.fill_style(tone.opacity(hot ? 0.28f : 0.13f));
            cnv.fill_round_rect(r, r.height() * 0.5f);
            FillText(cnv, badges[i].text, badgeFont, badges[i].tone == Badge::Tone::Quiet ? mTheme.TextMuted() : tone,
                     r, HAlign::Centre);
            badgeLeft = r.left - 5.0f;
        }

        const auto shownTitle = Ellipsize(cnv, mTitle, titleFont, std::max(0.0f, badgeLeft - 4.0f - x));
        FillText(cnv, shownTitle, titleFont, ink, el::rect{x, titleLine.top, badgeLeft, titleLine.bottom},
                 HAlign::Left);
        mTitleRect = el::rect{x, titleLine.top, badgeLeft, titleLine.bottom};
        mTitleTip = !fullName.empty() ? fullName : (shownTitle != mTitle ? mTitle : std::string());

        // The line of facts: kind, "by creator" (a click filters), the rest, then the tag pills.
        const auto muted = dimmed ? mTheme.TextMuted().opacity(0.6f) : mTheme.TextMuted().opacity(0.84f);
        const auto sep = muted.opacity(0.65f);
        const std::string dot = " \xC2\xB7 ";
        float mx = metaLine.left;
        const auto say = [&](const std::string& text, el::color colour) {
            const auto fitted = Ellipsize(cnv, text, detailFont, std::max(0.0f, metaLine.right - mx));
            const float w = MeasureTextWidth(fitted, detailFont);
            FillText(cnv, fitted, detailFont, colour, el::rect{mx, metaLine.top, mx + w + 1.0f, metaLine.bottom},
                     HAlign::Left);
            const el::rect at{mx, metaLine.top, mx + w, metaLine.bottom};
            mx += w;
            return at;
        };

        say(kind, muted);
        mCreator = {};

        if (!creator.empty() && mx < metaLine.right - 40.0f)
        {
            say(kind.empty() ? "" : dot, sep);
            const bool hot = mHoverPart == Part::Creator && onCreator;
            mCreator = say(Tr("common.by", {{"author", creator}}), hot ? mTheme.Accent() : muted);
        }

        if (!rest.empty() && mx < metaLine.right - 40.0f)
        {
            say(mx > metaLine.left ? dot : "", sep);
            say(rest, muted);
        }

        mTagRects.assign(tags.size(), el::rect{});
        const auto pillFont = Font(Weight::Medium).size(11.0f);
        mx += tags.empty() ? 0.0f : 8.0f;

        for (std::size_t i = 0; i < tags.size(); ++i)
        {
            const float w = MeasureTextWidth(tags[i], pillFont) + 12.0f;

            if (mx + w > metaLine.right)
            {
                break;
            }

            const el::rect r{mx, metaLine.top + 1.0f, mx + w, metaLine.bottom - 1.0f};
            mTagRects[i] = r;
            const bool hot = mHoverPart == Part::Tag && mHoverIndex == static_cast<int>(i) && onTag;
            cnv.fill_style(hot ? mTheme.Accent().opacity(0.25f) : mTheme.Text().opacity(0.08f));
            cnv.fill_round_rect(r, r.height() * 0.5f);
            FillText(cnv, tags[i], pillFont, hot ? mTheme.Ink() : mTheme.TextSecondary(), r, HAlign::Centre);
            mx += w + 4.0f;
        }
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state == el::mouse_button::right && onMenu)
        {
            if (btn.down)
            {
                onMenu(el::rect{btn.pos.x, btn.pos.y, btn.pos.x + 1.0f, btn.pos.y + 1.0f});
            }

            return true;
        }

        if (btn.state != el::mouse_button::left || btn.down)
        {
            return btn.state == el::mouse_button::left;
        }

        if (ReleasedAway(btn))
        {
            return true; // the list scrolled from here instead
        }

        const auto [part, index] = PartAt(btn.pos);
        const auto at = static_cast<std::size_t>(std::max(0, index));

        switch (part)
        {
        case Part::Tick:

            if (onTick)
            {
                onTick((btn.modifiers & el::mod_shift) != 0);
                ctx.view.refresh(ctx);
            }

            return true;
        case Part::Action:

            if (actions[at].enabled && actions[at].onClick)
            {
                const auto run = actions[at].onClick; // it may rebuild the list this row is in
                run(bounds);
            }

            return true;
        case Part::Badge:

            if (badges[at].onClick)
            {
                return RunFromCopy(badges[at].onClick), true;
            }

            break;
        case Part::Tag:

            if (onTag)
            {
                const auto run = onTag;
                const auto tag = tags[at];
                run(tag);
                return true;
            }

            break;
        case Part::Creator:

            if (onCreator)
            {
                return RunFromCopy(onCreator), true;
            }

            break;
        default:
            break;
        }

        // A Shift-click on a row with a tick box ticks the range up to it.
        if (onTick && (btn.modifiers & el::mod_shift) != 0)
        {
            onTick(true);
            ctx.view.refresh(ctx);
            return true;
        }

        if (btn.num_clicks >= 2 && onDouble)
        {
            RunFromCopy(onDouble);
        }
        else if (btn.num_clicks < 2 && onClick)
        {
            RunFromCopy(onClick);
        }

        return true;
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        const bool inside = status != el::cursor_tracking::leaving;
        const auto [part, index] = inside ? PartAt(p) : std::pair{Part::None, -1};

        if (part == Part::Action && !actions[static_cast<std::size_t>(index)].tooltip.empty())
        {
            Tooltips::Hover(this, mActionRects[static_cast<std::size_t>(index)],
                            actions[static_cast<std::size_t>(index)].tooltip);
        }
        else if (part == Part::Badge && !badges[static_cast<std::size_t>(index)].tooltip.empty())
        {
            Tooltips::Hover(this, mBadgeRects[static_cast<std::size_t>(index)],
                            badges[static_cast<std::size_t>(index)].tooltip);
        }
        else if (inside && !mTitleTip.empty() && mTitleRect.includes(p))
        {
            Tooltips::Hover(this, mTitleRect, mTitleTip);
        }
        else
        {
            Tooltips::Leave(this);
        }

        if (inside != mHover || part != mHoverPart || index != mHoverIndex)
        {
            mHover = inside;
            mHoverPart = part;
            mHoverIndex = index;
            ctx.view.refresh(ctx);
        }

        return false;
    }

  private:
    enum class Part
    {
        None,
        Tick,
        Action,
        Badge,
        Tag,
        Creator
    };

    [[nodiscard]] std::pair<Part, int> PartAt(el::point p) const
    {
        if (ticked && mTick.inset(-8.0f, -12.0f).includes(p))
        {
            return {Part::Tick, 0};
        }

        const auto in = [&p](const std::vector<el::rect>& rects) {
            for (std::size_t i = 0; i < rects.size(); ++i)
            {
                if (rects[i].width() > 0.0f && rects[i].includes(p))
                {
                    return static_cast<int>(i);
                }
            }

            return -1;
        };

        if (const int i = in(mActionRects); i >= 0 && i < static_cast<int>(actions.size()))
        {
            return {Part::Action, i};
        }

        if (const int i = in(mBadgeRects); i >= 0 && i < static_cast<int>(badges.size()))
        {
            return {Part::Badge, i};
        }

        if (const int i = in(mTagRects); i >= 0 && i < static_cast<int>(tags.size()))
        {
            return {Part::Tag, i};
        }

        if (mCreator.width() > 0.0f && mCreator.includes(p))
        {
            return {Part::Creator, 0};
        }

        return {Part::None, -1};
    }

    static constexpr float kSlot = 36.0f;
    static constexpr float kAction = 28.0f;

    const Theme& mTheme;
    Icons& mIcons;
    std::string mTitle;
    std::string mTitleTip; // the whole name, where the row does not show it
    el::rect mTitleRect;
    bool mHover = false;
    Part mHoverPart = Part::None;
    int mHoverIndex = -1;
    el::rect mTick, mCreator;
    std::vector<el::rect> mActionRects, mBadgeRects, mTagRects;
};

/// A toolbar's drop-down button (Shell::ToolSelect): what is chosen and a caret, as wide as its
/// words; lit when what is chosen is not the default, and with a count when it holds several.
class DropButton final : public Pressable
{
  public:
    DropButton(const Theme& theme, Icons& icons, std::string text, bool chosen)
        : mTheme(theme), mIcons(icons), mText(std::move(text)), mChosen(chosen)
    {
    }

    int count = 0;       // drawn as a badge (the tags on)
    float face = 26.0f;  // how tall it is drawn
    bool yields = false; // may be given less than its width, and cuts its words short

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::ComboBox;
        info.name = NameOr(mText);
        info.value = count > 0 ? Tr("common.on3", {{"label", count}}) : (mChosen ? mText : std::string());
        info.expanded = 0;
        return info;
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mText, TextFont()) + 32.0f + (count > 0 ? 20.0f : 0.0f);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float w = Width();
        return {{yields ? 40.0f : w, face}, {w, metrics::Hit(face, face + 10.0f)}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const bool centred = metrics::Touch() || face != 26.0f;
        const auto b = centred ? metrics::Face(ctx.bounds, ctx.bounds.width(), face) : ctx.bounds;
        cnv.fill_style(mChosen ? mTheme.Accent().opacity(mHover ? 0.3f : 0.22f).level(0.75f)
                               : (mHover ? mTheme.Elevated() : mTheme.Input()));
        cnv.fill_round_rect(b, 6.0f);
        cnv.stroke_style(mChosen ? mTheme.Accent().opacity(0.42f) : mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 6.0f);
        const float cy = b.top + b.height() * 0.5f;
        float right = b.right - 22.0f;

        if (count > 0)
        {
            const el::rect badge{right - 18.0f, cy - 8.0f, right, cy + 8.0f};
            cnv.fill_style(mTheme.Accent());
            cnv.fill_round_rect(badge, 8.0f);
            FillText(cnv, std::to_string(count), Font(Weight::SemiBold).size(11.0f), mTheme.OnAccent(), badge,
                     HAlign::Centre);
            right = badge.left - 2.0f;
        }

        const auto text = yields ? Ellipsize(cnv, mText, TextFont(), right - b.left - 9.0f) : mText;
        FillText(cnv, text, TextFont(), mChosen ? mTheme.Ink() : mTheme.TextSecondary(),
                 el::rect{b.left + 9.0f, b.top, right, b.bottom}, HAlign::Left);
        mIcons.Draw(cnv, "ui-caret", el::rect{b.right - 18.0f, cy - 5.0f, b.right - 8.0f, cy + 5.0f},
                    mTheme.TextSecondary());
    }

  private:
    static el::font_descr TextFont()
    {
        return Font(Weight::Medium).size(12.0f);
    }

    const Theme& mTheme;
    Icons& mIcons;
    std::string mText;
    bool mChosen;
};

/// What a row is, for Shell::MakeResourceRow: a library entry, a folder or index file, or a file
/// that is also an entry. The pointers are read while the row is made and not kept.
struct RowSpec
{
    std::string type;                                  // "nam" or "ir"
    const LibraryResource* entry = nullptr;            // its library entry, when it has one
    const ResourceFolderListing::File* file = nullptr; // the folder or index file it was listed from
    const nlohmann::json* toneDetails = nullptr;       // what a Tone3000 lookup found for the file
    bool pick = false;                                 // a slot's dialog: no tick box, a click previews
    bool selected = false;                             // pick mode: the choice
    bool inChain = false;                              // the active preset's chain holds it
    bool groupMember = false;                          // under its pack's header
    std::string packTitle;                             // its pack's, taken off the front of its name
    int copies = 0;                                    // library entries holding the same content
    bool showFolder = false;                           // an index row: the folder it lies in is said
    std::function<std::shared_ptr<artist::image>()> picture;
    std::function<bool()> ticked, highlighted;
    std::function<void(bool range)> onTick;
    std::function<void()> onClick;   // pick mode: preview. The page: moves the highlight here
    std::function<void()> onListen;  // the play button; on the page also Enter
    std::function<void()> onConfirm; // pick mode: Enter and a double click
    std::function<void()> onDetails; // the details button; on the page also a double click
    std::function<void()> onInUse;   // the "In use" badge: opens details on the Used by tab
    std::function<void(const std::string& tag)> onTag;
    std::function<void(const std::string& creator)> onCreator;
    std::function<void(const std::string& contentKey, const std::string& name)> onCopies;
    /// In place of the shell's own way of making a folder file a library entry: a slot's dialog
    /// files it under what the slot takes. `favourite`: it is being starred as well.
    std::function<void(bool favourite)> onAdd;
    /// After its menu changed what a folder or the index lists (an entry edited or removed, a
    /// file added): the list asks again.
    std::function<void()> onChanged;
};
} // namespace nanoq::ui::resource_browser
