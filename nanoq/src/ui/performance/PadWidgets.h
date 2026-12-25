#pragma once

// The performance pads' parts, as the web UI's (setlistPads/view.ts, performance-pads.css): a pad,
// the bank steps either side and the bank's own card. The Performance tab's pads (PadsView.cpp)
// and the setlist builder beside Tones > Your Presets (TonesSetlist.cpp) both draw them; the
// builder's are `compact`, sized for a column: smaller type, the steps only their arrows, and a
// pad's clear button at its top right where the save button would be.

#include "ui/UiText.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/ControlSkin.h"

#include <algorithm>
#include <cctype>

namespace nanoq::ui::pad_widgets
{
constexpr float kPadRadius = 19.0f;

/// The green of the pad playing (.performance-setlist-pad.is-active) and its CURRENT.
inline el::color CurrentInk(const Theme& theme)
{
    return theme.DarkOr(el::rgba(143, 196, 143, 240), theme.Success());
}

/// One pad (.performance-setlist-pad): its number in a chip at the top, the preset's name large
/// at the foot with CURRENT or TAP TO LOAD under it, and the save button at the right. The one
/// playing is green; an empty one is drawn dashed, says what a press adds to it, and has no save
/// button. A `compact` pad (the setlist builder's) reads DRAG TO MOVE, and has a clear button at
/// its top right instead.
/// An `effect` pad (the Effects mode's .performance-effect-pad) names a node: green while it is on
/// (Current), outlined in the accent while off (Loadable), dashed with none (Empty), red when its
/// node has gone, ringed while it is the pad being assigned; it has no save button.
class PerformancePad final : public Pressable
{
  public:
    enum class State
    {
        Current,
        Loadable,
        Empty
    };

    PerformancePad(const Theme& theme, Icons& icons, int number, std::string name, State state)
        : mTheme(theme), mIcons(icons), mNumber(number), mName(std::move(name)), mState(state)
    {
    }

    struct Effect
    {
        std::string sub; // ON, OFF, MISSING or TAP TO ASSIGN
        bool missing = false;
        bool editing = false;
    };

    std::optional<Effect> effect;

    /// An empty pad's line: "Press to add {preset}", or nothing with no preset to add.
    std::string addHint;

    /// The save button held (and S): put the preset playing on this pad.
    std::function<void()> onAssign;
    /// The save button tapped, let go before the hold: a hint, and the pad's preset loaded.
    std::function<void()> onSaveTap;
    /// A compact pad's clear button (and Delete): empty this pad.
    std::function<void()> onClear;
    bool compact = false;

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::ListItem;
        info.name = NameOr(Tr("common.pad", {{"index", mNumber}}));
        info.value = effect                   ? mName + ", " + effect->sub
                     : mState == State::Empty ? Tr("common.empty") + (addHint.empty() ? std::string() : ", " + addHint)
                                              : mName;
        info.selected = mState == State::Current;
        return info;
    }

    // S saves the preset playing to the pad, as its save button does; Delete clears a compact one.
    bool key(const el::context& ctx, el::key_info k) override
    {
        const bool plain =
            k.action == el::key_action::press && (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) == 0;

        if (onAssign && plain && k.key == el::key_code::s)
        {
            onAssign();
            return true;
        }

        if (onClear && plain && (k.key == el::key_code::_delete || k.key == el::key_code::backspace))
        {
            onClear();
            return true;
        }

        return Pressable::key(ctx, k);
    }

    // Even an empty pad takes focus: S assigns it.
    bool wants_focus() const override
    {
        return FocusWanted(mEnabled && (onClick != nullptr || onAssign != nullptr));
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return compact ? el::view_limits{{90.0f, 80.0f}, {el::full_extent, el::full_extent}}
                       : el::view_limits{{120.0f, 96.0f}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const bool light = mTheme.IsLight();

        if (mState == State::Empty)
        {
            cnv.fill_style(mTheme.Card().opacity(mHover ? 0.8f : 0.62f));
            cnv.fill_round_rect(b, kPadRadius);
            cnv.stroke_style(mTheme.TextMuted().opacity(mHover ? 1.0f : 0.85f));
            cnv.line_width(2.5f);
            StrokeDashedRoundRect(cnv, b.inset(1.5f, 1.5f), kPadRadius - 1.5f, 8.0f, 5.0f);
        }
        else
        {
            {
                auto state = cnv.new_state();
                cnv.shadow_style(el::point{0.0f, 4.0f}, 16.0f, el::rgba(0, 0, 0, light ? 40 : 150));
                cnv.fill_style(mTheme.Card());
                cnv.fill_round_rect(b, kPadRadius);
            }

            artist::canvas::linear_gradient face{b.top_left(), b.bottom_left()};

            if (mState == State::Current)
            {
                face.add_color_stop(0.0f, mTheme.DarkOr(el::rgba(60, 88, 66, 255), mTheme.Success().opacity(0.3f)));
                face.add_color_stop(1.0f, mTheme.DarkOr(el::rgba(37, 50, 42, 255), mTheme.Success().opacity(0.16f)));
            }
            else
            {
                face.add_color_stop(0.0f, mTheme.Elevated().opacity(mHover ? 1.0f : 0.8f));
                face.add_color_stop(1.0f, mTheme.Card());
            }

            cnv.fill_style(face);
            cnv.fill_round_rect(b, kPadRadius);
            // An effect pad's off is outlined in the accent, a missing node's pad in the error
            // colour over a red wash (.performance-effect-pad.is-off.is-assigned, .is-missing).
            const bool missing = effect && effect->missing;

            if (missing)
            {
                cnv.fill_style(mTheme.Error().opacity(0.18f));
                cnv.fill_round_rect(b, kPadRadius);
            }

            cnv.stroke_style(missing                    ? mTheme.Error()
                             : mState == State::Current ? CurrentInk(mTheme).opacity(0.55f)
                             : effect                   ? mTheme.Accent().opacity(mHover ? 0.8f : 0.54f)
                                                        : mTheme.Text().opacity(mHover ? 0.16f : 0.06f));
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), kPadRadius);
        }

        // The pad being assigned has a ring in the accent (.performance-pad.is-editing).
        if (effect && effect->editing)
        {
            cnv.stroke_style(mTheme.Accent().opacity(0.45f));
            cnv.line_width(3.0f);
            cnv.stroke_round_rect(b.inset(-1.5f, -1.5f), kPadRadius + 1.5f);
        }

        // The number, in its chip.
        const float inset = compact ? 11.0f : 16.0f;
        const auto numberFont = Font(Weight::SemiBold).size(compact ? 10.5f : 12.0f);
        const auto number = std::to_string(mNumber);
        const float chipWidth = std::max(compact ? 28.0f : 34.0f, MeasureTextWidth(number, numberFont) + 16.0f);
        const el::rect chip{b.left + inset, b.top + inset, b.left + inset + chipWidth,
                            b.top + inset + (compact ? 21.0f : 27.0f)};
        cnv.fill_style(mTheme.Text().opacity(0.08f));
        cnv.fill_round_rect(chip, chip.height() * 0.5f);
        FillText(cnv, number, numberFont, mTheme.TextSecondary(), chip, HAlign::Centre);

        // The name, large, and what a tap does under it.
        const auto save = SaveRect(b);
        const float textRight = compact || effect || mState == State::Empty ? b.right - inset : save.left - 10.0f;
        const float textWidth = textRight - b.left - inset;
        // As large as the pad's height allows, smaller (down to 15, 12 compact) before a long name
        // is cut short.
        const std::string name = mState == State::Empty && !effect ? std::string(Tr("common.empty")) : mName;
        const float smallest = compact ? 12.0f : 15.0f;
        float nameSize = compact ? 15.0f : std::clamp(b.height() * 0.16f, 17.0f, 24.5f);

        while (nameSize > smallest && MeasureTextWidth(name, Font(Weight::Medium).size(nameSize)) > textWidth)
        {
            nameSize -= 1.0f;
        }

        const float foot = compact ? 24.0f : 34.0f;
        const auto nameFont = Font(Weight::Medium).size(nameSize);
        FillText(cnv, Ellipsize(cnv, name, nameFont, textWidth), nameFont,
                 mState == State::Empty ? mTheme.TextSecondary() : mTheme.Text(),
                 el::rect{b.left + inset, b.bottom - foot - nameSize * 1.4f, textRight, b.bottom - foot}, HAlign::Left);
        const std::string sub = effect                     ? Upper(effect->sub)
                                : mState == State::Current ? TrUpper("common.current")
                                : mState == State::Loadable
                                    ? (compact ? TrUpper("setlist.dragToMove") : TrUpper("setlist.tapToLoad"))
                                    : Upper(addHint);
        const auto subFont = Font(Weight::SemiBold).size(compact ? 9.5f : 11.0f);
        FillText(
            cnv, Ellipsize(cnv, sub, subFont, textWidth), subFont,
            mState == State::Current ? CurrentInk(mTheme) : mTheme.TextSecondary(),
            el::rect{b.left + inset, b.bottom - foot + 2.0f, textRight, b.bottom - foot + (compact ? 15.0f : 19.0f)},
            HAlign::Left);

        if (compact)
        {
            // The clear button (.performance-pad-clear-btn), on a pad with a preset.
            if (onClear && mState != State::Empty)
            {
                const auto x = ClearRect(b);
                cnv.fill_style(mClearHover ? mTheme.Elevated() : mTheme.Bar().opacity(0.85f));
                cnv.fill_round_rect(x, x.height() * 0.5f);
                cnv.stroke_style(mClearHover ? mTheme.Accent() : mTheme.BorderStrong());
                cnv.line_width(1.0f);
                cnv.stroke_round_rect(x.inset(0.5f, 0.5f), x.height() * 0.5f);
                mIcons.Draw(cnv, "ui-close", x.inset(7.0f, 7.0f),
                            mClearHover ? mTheme.Text() : mTheme.TextSecondary().opacity(mHover ? 1.0f : 0.7f));
            }

            return;
        }

        if (!HasSave())
        {
            return;
        }

        // The save button (.performance-pad-assign-btn).
        {
            auto state = cnv.new_state();
            cnv.shadow_style(el::point{0.0f, 2.0f}, 8.0f, el::rgba(0, 0, 0, light ? 30 : 128));
            cnv.fill_style(mTheme.DarkOr(el::rgba(69, 43, 36, 255), mTheme.AccentTint()));
            cnv.fill_round_rect(save, save.height() * 0.5f);
        }

        cnv.stroke_style(mTheme.Accent().opacity(mSaveHover ? 1.0f : 0.62f));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(save.inset(0.5f, 0.5f), save.height() * 0.5f);
        mIcons.Draw(cnv, "ui-pad-save", save.inset(10.0f, 10.0f), mTheme.Text());
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state == el::mouse_button::left)
        {
            if (btn.down)
            {
                mClearDown = compact && onClear && mState != State::Empty &&
                             ClearRect(ctx.bounds).inset(-3.0f, -3.0f).includes(btn.pos);

                if (mClearDown)
                {
                    return true;
                }

                // The save button is held to assign, by a mouse as by a finger (performancePads.ts
                // handleAssignPointerDown): the shell's tick runs onAssign once it has been held
                // LongPress::kHoldSeconds; let go sooner, it is a tap (onSaveTap).
                mSaveDown = HasSave() && SaveRect(ctx.bounds).inset(-3.0f, -3.0f).includes(btn.pos);

                if (mSaveDown)
                {
                    LongPress::Hold(btn.pos, onAssign);
                    return true;
                }
            }
            else if (mClearDown)
            {
                mClearDown = false;

                if (!ReleasedAway(btn) && ClearRect(ctx.bounds).inset(-3.0f, -3.0f).includes(btn.pos) && onClear)
                {
                    const auto clear = onClear; // it rebuilds the pads
                    clear();
                }

                return true;
            }
            else if (mSaveDown)
            {
                mSaveDown = false;

                if (!LongPress::Fired())
                {
                    LongPress::Cancel();

                    if (!ReleasedAway(btn) && onSaveTap)
                    {
                        const auto tap = onSaveTap; // it may rebuild the pads
                        tap();
                    }
                }

                return true;
            }
        }

        return Pressable::click(ctx, btn);
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        const bool in = status != el::cursor_tracking::leaving;
        const bool saveHover = HasSave() && in && SaveRect(ctx.bounds).includes(p);
        const bool clearHover = compact && in && ClearRect(ctx.bounds).includes(p);

        if (saveHover != mSaveHover || clearHover != mClearHover)
        {
            mSaveHover = saveHover;
            mClearHover = clearHover;
            ctx.view.refresh(ctx);
        }

        return Pressable::cursor(ctx, p, status);
    }

  private:
    /// The save button is on the setlist's full pads: a press alone fills an empty one.
    [[nodiscard]] bool HasSave() const
    {
        return !compact && !effect && mState != State::Empty;
    }

    static el::rect SaveRect(const el::rect& b)
    {
        return el::rect{b.right - 16.0f - 38.0f, b.bottom - 16.0f - 38.0f, b.right - 16.0f, b.bottom - 16.0f};
    }

    static el::rect ClearRect(const el::rect& b)
    {
        return el::rect{b.right - 8.0f - 24.0f, b.top + 8.0f, b.right - 8.0f, b.top + 8.0f + 24.0f};
    }

    static std::string Upper(std::string text)
    {
        std::transform(text.begin(), text.end(), text.begin(),
                       [](unsigned char c) { return static_cast<char>(std::toupper(c)); });
        return text;
    }

    const Theme& mTheme;
    Icons& mIcons;
    int mNumber;
    std::string mName;
    State mState;
    bool mSaveHover = false, mClearHover = false;
    bool mSaveDown = false; // the save button is being held
    bool mClearDown = false;
};

/// The bank before or after (.performance-bank-nav-btn): a triangle pointing down for the one
/// before and up for the one after, over its name, or First / Last at the ends.
class BankStep final : public Pressable
{
  public:
    BankStep(const Theme& theme, bool up, std::string label) : mTheme(theme), mUp(up), mLabel(std::move(label))
    {
    }

    bool compact = false; // the arrow alone, its name left to the screen reader

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(std::string(mUp ? Tr("app.nextBank") : Tr("app.previousBank")) + mLabel);
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{compact ? 40.0f : 72.0f, compact ? 52.0f : 60.0f}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        {
            auto state = cnv.new_state();
            cnv.shadow_style(el::point{0.0f, 2.0f}, 8.0f, el::rgba(0, 0, 0, mTheme.IsLight() ? 30 : 128));
            cnv.fill_style(mHover && mEnabled ? mTheme.Elevated() : mTheme.Card());
            cnv.fill_round_rect(b, kPadRadius);
        }

        const float fade = mEnabled ? 1.0f : 0.45f;
        const float cx = b.left + b.width() * 0.5f;
        const float cy = b.top + b.height() * 0.5f - (compact ? 0.0f : 12.0f);
        cnv.begin_path();

        if (mUp)
        {
            cnv.move_to(cx, cy - 7.0f);
            cnv.line_to(cx + 11.0f, cy + 7.0f);
            cnv.line_to(cx - 11.0f, cy + 7.0f);
        }
        else
        {
            cnv.move_to(cx - 11.0f, cy - 7.0f);
            cnv.line_to(cx + 11.0f, cy - 7.0f);
            cnv.line_to(cx, cy + 7.0f);
        }

        cnv.close_path();
        cnv.fill_style(mTheme.Accent().opacity(fade));
        cnv.fill();

        if (compact)
        {
            return;
        }

        const auto font = Font(Weight::Regular).size(12.0f);
        FillText(cnv, Ellipsize(cnv, mLabel, font, b.width() - 24.0f), font, mTheme.TextSecondary().opacity(fade),
                 el::rect{b.left + 12.0f, cy + 16.0f, b.right - 12.0f, cy + 34.0f}, HAlign::Centre);
    }

  private:
    const Theme& mTheme;
    bool mUp;
    std::string mLabel;
};

/// The bank playing (.performance-bank-current): its number in the accent, its name, how many of
/// its paths the pads show, and Edit at the top right.
class BankCurrent final : public el::element, public Drawn, public Focusable
{
  public:
    BankCurrent(const Theme& theme, std::string bank, std::string name, std::string detail, bool editable)
        : mTheme(theme), mBank(std::move(bank)), mName(std::move(name)), mDetail(std::move(detail)), mEditable(editable)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info;
        info.role = AccessRole::Button;
        info.name = NameOr(Tr("common.edit"));
        info.enabled = mEditable;
        return info;
    }

    bool Activate(const el::rect&) override
    {
        if (!mEditable || !onEdit)
        {
            return false;
        }

        const auto run = onEdit;
        run();
        return true;
    }

    bool wants_focus() const override
    {
        return FocusWanted(mEditable);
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

    bool key(const el::context& ctx, el::key_info k) override
    {
        if (IsMenuKey(k) && onMenu)
        {
            onMenu(cycfi::artist::center_point(ctx.bounds));
            return true;
        }

        if (mEditable && IsPressKey(k) && onEdit)
        {
            const auto run = onEdit;
            run();
            return true;
        }

        return false;
    }

    std::function<void()> onEdit;
    /// A right click anywhere on it: the bank select MIDI Learn menu, at the click.
    std::function<void(el::point)> onMenu;
    bool compact = false; // the setlist builder's: smaller type, the text clear of Edit at the left

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{160.0f, 60.0f}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        {
            auto state = cnv.new_state();
            cnv.shadow_style(el::point{0.0f, 2.0f}, 8.0f, el::rgba(0, 0, 0, mTheme.IsLight() ? 30 : 128));
            cnv.fill_style(mTheme.Card());
            cnv.fill_round_rect(b, kPadRadius);
        }

        const el::rect line = compact ? el::rect{b.left + 12.0f, 0.0f, b.right - 56.0f, 0.0f}
                                      : el::rect{b.left + 60.0f, 0.0f, b.right - 60.0f, 0.0f};
        const auto align = compact ? HAlign::Left : HAlign::Centre;
        const float k = compact ? 0.78f : 1.0f;
        const auto detailFont = Font(Weight::Regular).size(compact ? 11.0f : 12.0f);
        // A detail too long for one line takes two, the block raised to make room (the Effects
        // mode's hint, which wraps on the web).
        std::string first = mDetail, second;

        if (!compact && MeasureTextWidth(mDetail, detailFont) > line.width())
        {
            for (auto space = mDetail.find(' '); space != std::string::npos; space = mDetail.find(' ', space + 1))
            {
                if (MeasureTextWidth(mDetail.substr(0, space), detailFont) > line.width())
                {
                    break;
                }

                first = mDetail.substr(0, space);
                second = mDetail.substr(space + 1);
            }
        }

        const float cy = b.top + b.height() * 0.5f - (second.empty() ? 0.0f : 8.0f);
        FillText(cnv, ToUpper(mBank), Font(Weight::SemiBold).size(12.0f * k), mTheme.Accent(),
                 el::rect{line.left, cy - 31.0f * k, line.right, cy - 15.0f * k}, align);
        const auto nameFont = Font(Weight::SemiBold).size(20.0f * k);
        FillText(cnv, Ellipsize(cnv, mName, nameFont, line.width()), nameFont, mTheme.Text(),
                 el::rect{line.left, cy - 15.0f * k, line.right, cy + 9.0f * k}, align);
        const el::rect detail{line.left, cy + 12.0f * k, compact ? b.right - 12.0f : line.right, cy + 30.0f * k};
        FillText(cnv, compact ? Ellipsize(cnv, mDetail, detailFont, detail.width()) : first, detailFont,
                 mTheme.TextSecondary(), detail, align);

        if (!second.empty())
        {
            FillText(cnv, Ellipsize(cnv, second, detailFont, detail.width()), detailFont, mTheme.TextSecondary(),
                     el::rect{detail.left, detail.top + 16.0f, detail.right, detail.bottom + 16.0f}, align);
        }

        if (mEditable)
        {
            const auto e = EditRect(b);
            cnv.fill_style(mHover ? mTheme.Elevated() : mTheme.Bar());
            cnv.fill_round_rect(e, e.height() * 0.5f);
            cnv.stroke_style(mHover ? mTheme.Accent() : mTheme.BorderStrong());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(e.inset(0.5f, 0.5f), e.height() * 0.5f);
            FillText(cnv, Tr("common.edit"), Font(Weight::SemiBold).size(11.0f), mTheme.TextSecondary(), e,
                     HAlign::Centre);
        }
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state == el::mouse_button::right && onMenu)
        {
            if (btn.down)
            {
                onMenu(btn.pos);
            }

            return true;
        }

        if (!mEditable || btn.state != el::mouse_button::left)
        {
            return false;
        }

        if (btn.down)
        {
            mEditDown = EditRect(ctx.bounds).includes(btn.pos);
            return mEditDown;
        }

        const bool wasDown = mEditDown;
        mEditDown = false;

        if (wasDown && !ReleasedAway(btn) && EditRect(ctx.bounds).includes(btn.pos) && onEdit)
        {
            const auto run = onEdit;
            run();
            return true;
        }

        return false;
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        const bool hover = mEditable && status != el::cursor_tracking::leaving && EditRect(ctx.bounds).includes(p);

        if (hover != mHover)
        {
            mHover = hover;
            ctx.view.refresh(ctx);
        }

        return false;
    }

    bool wants_control() const override
    {
        return mEditable || static_cast<bool>(onMenu);
    }

  private:
    static el::rect EditRect(const el::rect& b)
    {
        return el::rect{b.right - 52.0f, b.top + 10.0f, b.right - 10.0f, b.top + 36.0f};
    }

    static std::string ToUpper(std::string text)
    {
        std::transform(text.begin(), text.end(), text.begin(),
                       [](unsigned char c) { return static_cast<char>(std::toupper(c)); });
        return text;
    }

    const Theme& mTheme;
    std::string mBank, mName, mDetail;
    bool mEditable;
    bool mEditDown = false;
    bool mHover = false;
};
} // namespace nanoq::ui::pad_widgets
