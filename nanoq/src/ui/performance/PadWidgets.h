#pragma once

// The performance pads' parts, as the web UI's (setlistPads/view.ts, liveRows.ts,
// performance-pads.css, performance-rows.css): a pad, the stomps and scenes under the pads, and the
// setlist's name in the bar. The Performance tab (PadsView.cpp) and the setlist builder beside
// Tones > Your Presets (TonesSetlist.cpp) both draw the pads; the builder's are `compact`, sized for
// a column, with a clear button where the save button would be. The bank steps and the bank's own
// card are the builder's.

#include "ui/UiText.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/ControlSkin.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <cmath>

namespace nanoq::ui::pad_widgets
{
constexpr float kPadRadius = 19.0f;

/// The green of the pad playing (.performance-setlist-pad.is-active) and its CURRENT.
inline el::color CurrentInk(const Theme& theme)
{
    return theme.DarkOr(el::rgba(143, 196, 143, 240), theme.Success());
}

/// One pad (.performance-setlist-pad): its number in a chip at the top left, the save button at the
/// top right, and the preset's name at the foot with CURRENT or TAP TO LOAD under it. It takes
/// whatever height it is given: a shorter one sheds that line, then the number's own row. The one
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
        return compact  ? el::view_limits{{90.0f, 80.0f}, {el::full_extent, el::full_extent}}
               : effect ? el::view_limits{{120.0f, 96.0f}, {el::full_extent, el::full_extent}}
                        : el::view_limits{{24.0f, 24.0f}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const bool light = mTheme.IsLight();
        const bool playing = !compact && !effect; // a setlist's pad on the Performance tab
        const float radius = playing ? std::min(16.0f, b.height() * 0.3f) : kPadRadius;

        if (mState == State::Empty)
        {
            const float edge = playing ? 1.0f : 2.5f;
            cnv.fill_style(mTheme.Card().opacity(mHover ? 0.8f : 0.62f));
            cnv.fill_round_rect(b, radius);
            cnv.stroke_style(mTheme.TextMuted().opacity(mHover ? 1.0f : 0.85f));
            cnv.line_width(edge);
            StrokeDashedRoundRect(cnv, b.inset(edge * 0.6f, edge * 0.6f), radius - edge * 0.6f, playing ? 4.0f : 8.0f,
                                  playing ? 3.0f : 5.0f);
        }
        else
        {
            {
                auto state = cnv.new_state();
                cnv.shadow_style(el::point{0.0f, 4.0f}, 16.0f, el::rgba(0, 0, 0, light ? 40 : 150));
                cnv.fill_style(mTheme.Card());
                cnv.fill_round_rect(b, radius);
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
            cnv.fill_round_rect(b, radius);
            // An effect pad's off is outlined in the accent, a missing node's pad in the error
            // colour over a red wash (.performance-effect-pad.is-off.is-assigned, .is-missing).
            const bool missing = effect && effect->missing;

            if (missing)
            {
                cnv.fill_style(mTheme.Error().opacity(0.18f));
                cnv.fill_round_rect(b, radius);
            }

            cnv.stroke_style(missing                    ? mTheme.Error()
                             : mState == State::Current ? CurrentInk(mTheme).opacity(0.55f)
                             : effect                   ? mTheme.Accent().opacity(mHover ? 0.8f : 0.54f)
                                                        : mTheme.Text().opacity(mHover ? 0.16f : 0.06f));
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), radius);
        }

        // The pad being assigned has a ring in the accent (.performance-pad.is-editing).
        if (effect && effect->editing)
        {
            cnv.stroke_style(mTheme.Accent().opacity(0.45f));
            cnv.line_width(3.0f);
            cnv.stroke_round_rect(b.inset(-1.5f, -1.5f), kPadRadius + 1.5f);
        }

        if (playing)
        {
            DrawSetlistFace(cnv, b);
            return;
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
        const float textRight = b.right - inset;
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
        }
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

    /// So short that the number, the name and the save button share a line.
    static bool OneLine(const el::rect& b)
    {
        return b.height() <= 62.0f;
    }

    static el::rect SaveRect(const el::rect& b)
    {
        constexpr float kSize = 28.0f;
        const float top = OneLine(b) ? b.top + (b.height() - kSize) * 0.5f : b.top + 7.0f;
        return el::rect{b.right - 7.0f - kSize, top, b.right - 7.0f, top + kSize};
    }

    /// A setlist pad's number, name, line and save button, by the room it has (performance-rows.css).
    void DrawSetlistFace(cycfi::artist::canvas& cnv, const el::rect& b)
    {
        const bool oneLine = OneLine(b);
        const float inset = b.width() <= 130.0f || oneLine ? 8.0f : 12.0f;
        const auto numberFont = Font(Weight::SemiBold).size(11.0f);
        const auto number = std::to_string(mNumber);
        const float chipTop = oneLine ? b.top + (b.height() - 20.0f) * 0.5f : b.top + 10.0f;
        const el::rect chip{b.left + inset, chipTop, b.left + inset + 26.0f, chipTop + 20.0f};
        cnv.fill_style(mTheme.Text().opacity(0.08f));
        cnv.fill_round_rect(chip, chip.height() * 0.5f);
        FillText(cnv, number, numberFont, mTheme.TextSecondary(), chip, HAlign::Centre);

        const std::string name = mState == State::Empty ? std::string(Tr("common.empty")) : mName;
        const auto ink = mState == State::Empty ? mTheme.TextSecondary() : mTheme.Text();
        const auto save = SaveRect(b);
        const bool roomy = b.width() >= 190.0f && b.height() >= 110.0f;
        const float size = b.width() <= 130.0f || oneLine ? 13.0f : roomy ? 18.0f : 15.0f;
        const auto font = Font(Weight::Medium).size(size);
        const float line = std::ceil(size * 1.16f);
        const float left = oneLine ? chip.right + 8.0f : b.left + inset;
        const float right = oneLine && HasSave() ? save.left - 6.0f : b.right - inset;
        // The line under the name: the name comes first, so a short pad goes without.
        const bool hasSub = b.height() > 92.0f;
        const float foot = b.bottom - (hasSub ? 26.0f : 10.0f);
        const int fits = static_cast<int>((oneLine ? b.height() - 4.0f : foot - chip.bottom - 4.0f) / line);
        const int most = std::clamp(fits, 1, b.height() >= 180.0f ? 5 : 2);
        const auto lines = WrapLines(cnv, name, font, right - left, most);
        const float block = line * static_cast<float>(lines.size());
        float top = oneLine ? b.top + (b.height() - block) * 0.5f : foot - block;

        for (const auto& text : lines)
        {
            FillText(cnv, text, font, ink, el::rect{left, top, right, top + line}, HAlign::Left);
            top += line;
        }

        if (hasSub)
        {
            const std::string sub = mState == State::Current    ? TrUpper("common.current")
                                    : mState == State::Loadable ? TrUpper("setlist.tapToLoad")
                                                                : Upper(addHint);
            const auto subFont = Font(Weight::SemiBold).size(11.0f);
            FillText(cnv, Ellipsize(cnv, sub, subFont, right - left), subFont,
                     mState == State::Current ? CurrentInk(mTheme) : mTheme.TextSecondary(),
                     el::rect{left, foot + 2.0f, right, foot + 18.0f}, HAlign::Left);
        }

        if (!HasSave())
        {
            return;
        }

        // The save button (.performance-pad-assign-btn).
        cnv.fill_style(mTheme.DarkOr(el::rgba(69, 43, 36, 255), mTheme.AccentTint()));
        cnv.fill_round_rect(save, save.height() * 0.5f);
        cnv.stroke_style(mTheme.Accent().opacity(mSaveHover ? 1.0f : 0.62f));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(save.inset(0.5f, 0.5f), save.height() * 0.5f);
        mIcons.Draw(cnv, "ui-pad-save", save.inset(7.0f, 7.0f), mTheme.Text());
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

/// The bank before or after in the setlist builder (.performance-bank-nav-btn): a triangle pointing
/// down for the one before and up for the one after. Its name, or First / Last at the ends, is left
/// to the screen reader.
class BankStep final : public Pressable
{
  public:
    BankStep(const Theme& theme, bool up, std::string label) : mTheme(theme), mUp(up), mLabel(std::move(label))
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(std::string(mUp ? Tr("app.nextBank") : Tr("app.previousBank")) + mLabel);
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{40.0f, 52.0f}, {el::full_extent, el::full_extent}};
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
        const float cy = b.top + b.height() * 0.5f;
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

/// The setlist's name in the bar (.performance-bar-setlist), as wide as it reads, with `note` after
/// it when the pads chosen are too few to show all its presets. A right click learns bank select.
class SetlistName final : public Pressable
{
  public:
    SetlistName(const Theme& theme, std::string name, std::string note)
        : mTheme(theme), mName(std::move(name)), mNote(std::move(note))
    {
        AccessName(mName);
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mName, NameFont()) + 10.0f + (mNote.empty() ? 0.0f : NoteWidth() + 8.0f);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{30.0f, 24.0f}, {Width(), el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(4.0f, 0.0f);
        const float noteWidth = mNote.empty() ? 0.0f : NoteWidth() + 8.0f;
        const bool showNote = b.width() - noteWidth >= 60.0f;
        const float nameWidth = b.width() - (showNote ? noteWidth : 0.0f);
        const auto name = Ellipsize(cnv, mName, NameFont(), nameWidth);
        FillText(cnv, name, NameFont(), mTheme.Text(), b, HAlign::Left);

        if (showNote && !mNote.empty())
        {
            const float left = b.left + MeasureTextWidth(name, NameFont()) + 8.0f;
            FillText(cnv, mNote, Font(Weight::Regular).size(11.0f), mTheme.TextSecondary(),
                     el::rect{left, b.top, b.right, b.bottom}, HAlign::Left);
        }
    }

  private:
    static el::font_descr NameFont()
    {
        return Font(Weight::SemiBold).size(15.0f);
    }

    [[nodiscard]] float NoteWidth() const
    {
        return MeasureTextWidth(mNote, Font(Weight::Regular).size(11.0f));
    }

    const Theme& mTheme;
    std::string mName, mNote;
};

/// A stomp (.performance-stomp): its lamp, icon and effect type, lit in the accent while any of its
/// effects plays; or a scene (.performance-scene): its number and title, green while it plays.
class LivePad final : public Pressable
{
  public:
    LivePad(const Theme& theme, Icons& icons, std::string name, bool on)
        : mTheme(theme), mIcons(icons), mName(std::move(name)), mOn(on)
    {
    }

    std::string icon;   // a stomp's; empty for a scene
    std::string kicker; // the line over a scene's title
    std::string hint;   // the effects a stomp switches

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Button;
        info.name = mName;
        info.value = kicker;
        info.toggled = mOn ? 1 : 0;
        return info;
    }

    [[nodiscard]] std::string TooltipText() const override
    {
        return hint;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{20.0f, 20.0f}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const bool stomp = !icon.empty();
        const float radius = std::min(12.0f, b.height() * 0.3f);
        const auto lit = stomp ? mTheme.Accent() : mTheme.Success();
        const auto ink = mOn ? mTheme.Text() : mTheme.TextSecondary();
        cnv.fill_style(mTheme.Card());
        cnv.fill_round_rect(b, radius);

        if (mOn)
        {
            cnv.fill_style(lit.opacity(stomp ? 0.16f : 0.26f));
            cnv.fill_round_rect(b, radius);
        }

        cnv.stroke_style(mHover ? mTheme.Accent() : mOn ? lit.opacity(0.7f) : mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), radius);

        const auto font = Font(Weight::SemiBold).size(b.width() < 84.0f ? 11.0f : 13.0f);
        const bool tall = b.height() >= 38.0f;
        const float middle = b.top + b.height() * 0.5f;
        const auto lamp = [&](el::rect at) {
            cnv.fill_style(mOn ? lit : mTheme.TextSecondary().opacity(0.35f));
            cnv.fill_round_rect(at, at.height() * 0.5f);
        };

        // Too short for two lines: a stomp's lamp goes before its name, a scene's number goes.
        if (!tall || (!stomp && kicker.empty()))
        {
            const float lead = stomp ? 14.0f : 0.0f;
            const auto name = Ellipsize(cnv, mName, font, b.width() - 10.0f - lead);
            const float left = b.left + (b.width() - MeasureTextWidth(name, font) - lead) * 0.5f;

            if (stomp)
            {
                lamp(el::rect{left, middle - 3.5f, left + 7.0f, middle + 3.5f});
            }

            FillText(cnv, name, font, ink, el::rect{left + lead, b.top, b.right, b.bottom}, HAlign::Left);
            return;
        }

        const el::rect lower{b.left + 5.0f, middle + 1.0f, b.right - 5.0f, middle + 18.0f};
        FillText(cnv, Ellipsize(cnv, mName, font, lower.width()), font, ink, lower, HAlign::Centre);

        if (stomp)
        {
            const float centre = b.left + b.width() * 0.5f;
            mIcons.Draw(cnv, icon, el::rect{centre - 9.0f, middle - 18.0f, centre + 9.0f, middle}, ink);
            lamp(el::rect{b.right - 14.0f, b.top + 7.0f, b.right - 7.0f, b.top + 14.0f});
        }
        else
        {
            FillText(cnv, kicker, Font(Weight::Regular).size(11.0f), mTheme.TextSecondary(),
                     el::rect{lower.left, middle - 16.0f, lower.right, middle}, HAlign::Centre);
        }
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mName;
    bool mOn;
};

/// The pads over the stomps over the scenes, sharing the height there is so that nothing scrolls
/// (performance-rows.css): one row of four pads has 1.7 of what a row of stomps has, two rows of
/// them 2.9.
class PadStage final : public el::vector_composite<el::layer_element>
{
  public:
    PadStage(std::vector<Ptr> pads, std::vector<Ptr> stomps, std::vector<Ptr> scenes, float gap)
        : mGap(gap), mCounts{pads.size(), stomps.size(), scenes.size()}
    {
        for (auto* group : {&pads, &stomps, &scenes})
        {
            for (auto& child : *group)
            {
                push_back(std::move(child));
            }
        }
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{120.0f, 90.0f}, {el::full_extent, el::full_extent}};
    }

    el::rect bounds_of(const el::context& ctx, std::size_t index) const override
    {
        const auto& b = ctx.bounds;
        std::array<Block, 3> blocks{PadBlock(b), LiveBlock(b, mCounts[1]), LiveBlock(b, mCounts[2])};
        float room = b.height() - mGap * static_cast<float>((mCounts[1] > 0 ? 1 : 0) + (mCounts[2] > 0 ? 1 : 0));
        const float unit = room / (blocks[0].weight + blocks[1].weight + blocks[2].weight);

        for (std::size_t i = 1; i < blocks.size(); ++i)
        {
            blocks[i].height = std::min(blocks[i].weight * unit, blocks[i].most);
            room -= blocks[i].height;
        }

        blocks[0].height = room;
        float top = b.top;

        for (std::size_t i = 0; i < blocks.size(); ++i)
        {
            const auto& block = blocks[i];

            if (index < mCounts[i])
            {
                const auto cols = static_cast<float>(block.cols), lines = static_cast<float>(block.lines);
                const float w = (b.width() - mGap * (cols - 1.0f)) / cols;
                const float h = (block.height - mGap * (lines - 1.0f)) / lines;
                const float x = b.left + (w + mGap) * static_cast<float>(index % block.cols);
                const float y = top + (h + mGap) * static_cast<float>(index / block.cols);
                return {x, y, x + std::max(1.0f, w), y + std::max(1.0f, h)};
            }

            index -= mCounts[i];
            top += mCounts[i] > 0 ? block.height + mGap : 0.0f;
        }

        return {};
    }

  private:
    struct Block
    {
        std::size_t cols = 1, lines = 1;
        float weight = 0.0f, most = 0.0f, height = 0.0f;
    };

    [[nodiscard]] Block PadBlock(const el::rect& b) const
    {
        const std::size_t count = std::max<std::size_t>(1, mCounts[0]);
        // Wide and short: one row of six or eight is taller than two.
        const bool one = count <= 4 || (b.width() >= 900.0f && b.height() <= 300.0f);
        return {one ? count : count / 2, one ? 1u : 2u, one ? 1.7f : 2.9f};
    }

    [[nodiscard]] static Block LiveBlock(const el::rect& b, std::size_t count)
    {
        if (count == 0)
        {
            return {};
        }

        // On a phone held upright, seven or more would be too narrow to read.
        const std::size_t cols = b.width() <= 560.0f && count >= 7 ? std::max<std::size_t>(4, (count + 1) / 2) : count;
        const std::size_t lines = (count + cols - 1) / cols;
        return {cols, lines, lines > 1 ? 1.6f : 1.0f, lines > 1 ? 200.0f : 120.0f};
    }

    float mGap;
    std::array<std::size_t, 3> mCounts;
};
} // namespace nanoq::ui::pad_widgets
