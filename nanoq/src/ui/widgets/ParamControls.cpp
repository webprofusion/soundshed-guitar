// The controls that show a parameter: ParamSlider and ParamKnob (declared in Widgets.h), and the
// keys that turn them.

#include "ui/widgets/Widgets.h"

#include "ui/widgets/ControlSkin.h"
#include "ui/widgets/Graphics.h"
#include "ui/widgets/Layout.h"
#include "ui/widgets/LongPress.h"
#include "ui/UiText.h"
#include "ui/widgets/HoverTip.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdio>
#include <optional>

namespace nanoq::ui
{
namespace
{
using cycfi::artist::canvas;
} // namespace

// ── Turning a knob or slider from the keyboard ─────────────────────────────────

std::optional<double> KeyedPosition(const el::key_info& k, double value, int steps)
{
    using el::key_code;

    if ((k.action != el::key_action::press && k.action != el::key_action::repeat) ||
        (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) != 0)
    {
        return std::nullopt;
    }

    const double step =
        steps > 1 ? 1.0 / static_cast<double>(steps - 1) : ((k.modifiers & el::mod_shift) ? 0.001 : 0.01);
    const double page = std::max(step, 0.1);
    double next = value;

    switch (k.key)
    {
    case key_code::up:
    case key_code::right:
        next = value + step;
        break;
    case key_code::down:
    case key_code::left:
        next = value - step;
        break;
    case key_code::page_up:
        next = value + page;
        break;
    case key_code::page_down:
        next = value - page;
        break;
    case key_code::home:
        next = 0.0;
        break;
    case key_code::end:
        next = 1.0;
        break;
    default:
        return std::nullopt;
    }

    next = std::clamp(next, 0.0, 1.0);

    if (steps > 1)
    {
        next = std::round(next * static_cast<double>(steps - 1)) / static_cast<double>(steps - 1);
    }

    return next;
}

bool IsResetKey(const el::key_info& k)
{
    return k.action == el::key_action::press && (k.key == el::key_code::_delete || k.key == el::key_code::backspace);
}

// ── ParamSlider ─────────────────────────────────────────────────────────────────

ParamSlider::ParamSlider(const Theme& theme, std::string name) : mTheme(theme), mName(std::move(name))
{
}

el::view_limits ParamSlider::limits(const el::basic_context&) const
{
    constexpr float h = 52.0f;
    return {{120.0f, h}, {el::full_extent, h}};
}

void ParamSlider::draw(const el::context& ctx)
{
    NoteDrawn(ctx);

    // Disabled, the whole control fades as one layer, as a disabled range input does.
    if (mDisabled)
    {
        auto group = ctx.canvas.new_group(0.45f);
        DrawFace(ctx);
    }
    else
    {
        DrawFace(ctx);
    }
}

void ParamSlider::DrawFace(const el::context& ctx)
{
    auto& cnv = ctx.canvas;
    const auto b = ctx.bounds;

    const auto nameFont = Font(Weight::Medium).size(metrics::kSmallText);
    const float valueWidth = el::measure_text(cnv, mValueText, nameFont).x;

    auto top = el::rect{b.left, b.top, b.right, b.top + 20.0f};
    auto nameBounds = top;
    nameBounds.right = std::max(nameBounds.left, top.right - valueWidth - 8.0f);
    FillText(cnv, Ellipsize(cnv, mName, nameFont, nameBounds.width()), nameFont, mTheme.TextSecondary(), nameBounds,
             Text::Align::Left);
    FillText(cnv, mValueText, nameFont, mTheme.Text(), top, Text::Align::Right);
    mValueLeft = top.right - valueWidth;

    if (onEditValue)
    {
        cnv.fill_style(mTheme.TextSecondary().opacity(0.6f));
        cnv.fill_rect(el::rect{mValueLeft, top.bottom - 2.0f, top.right, top.bottom - 1.0f});
    }

    // The track, with the travel filled in the accent: the one place an effect page uses it.
    const float trackY = b.bottom - 14.0f;
    const float trackH = 6.0f;
    const auto track = el::rect{b.left + 6.0f, trackY - trackH * 0.5f, b.right - 6.0f, trackY + trackH * 0.5f};
    cnv.fill_style(mTheme.Input());
    cnv.fill_round_rect(track, trackH * 0.5f);

    const float v = static_cast<float>(std::clamp(mValue, 0.0, 1.0));
    const float x = track.left + v * track.width();
    auto travel = track;
    travel.right = std::max(track.left + trackH, x);
    cnv.fill_style(mTheme.AccentFill());
    cnv.fill_round_rect(travel, trackH * 0.5f);

    const float r = (mDragging || mHover) ? 9.0f : 8.0f;
    cnv.fill_style(mTheme.Text());
    cnv.add_circle(cycfi::artist::circle(el::point{x, trackY}, r));
    cnv.fill();
    cnv.stroke_style(mTheme.BorderStrong());
    cnv.line_width(1.0f);
    cnv.add_circle(cycfi::artist::circle(el::point{x, trackY}, r));
    cnv.stroke();
}

void ParamSlider::Move(const el::context& ctx, el::point p)
{
    const float left = ctx.bounds.left + 6.0f;
    const float width = std::max(1.0f, ctx.bounds.width() - 12.0f);
    mValue = std::clamp(static_cast<double>((p.x - left) / width), 0.0, 1.0);

    if (onChange)
    {
        onChange(mValue);
    }

    ctx.view.refresh(ctx);
}

bool ParamSlider::click(const el::context& ctx, el::mouse_button btn)
{
    if (btn.state != el::mouse_button::left)
    {
        return false;
    }

    // Disabled, a press is taken (nothing under it should get it) and does nothing; a drag that
    // began before it was disabled still ends.
    if (mDisabled && !(mDragging && !btn.down))
    {
        return true;
    }

    if (btn.down)
    {
        if (onEditValue && btn.pos.y < ctx.bounds.top + 20.0f && btn.pos.x >= mValueLeft - 4.0f)
        {
            onEditValue();
            return true;
        }

        if (btn.num_clicks == 2 && onReset)
        {
            onReset();
            return true;
        }

        mDragging = true;
        Move(ctx, btn.pos);
    }
    else
    {
        const bool wasDragging = mDragging;
        mDragging = false;
        ctx.view.refresh(ctx);

        if (wasDragging && onRelease)
        {
            onRelease();
        }
    }

    return true;
}

void ParamSlider::drag(const el::context& ctx, el::mouse_button btn)
{
    if (mDragging)
    {
        Move(ctx, btn.pos);
    }
}

bool ParamSlider::cursor(const el::context& ctx, el::point, el::cursor_tracking status)
{
    const bool hover = status != el::cursor_tracking::leaving;
    HoverTip(*this, ctx, status);

    if (hover != mHover)
    {
        mHover = hover;
        ctx.view.refresh(ctx);
    }

    return false;
}

bool ParamSlider::scroll(const el::context& ctx, el::point dir, el::point)
{
    // A wheel nudges by 2%; the page's own scroller gets it when the slider is not hovered.
    if (dir.y == 0.0f || !mHover || !ParamKnob::sWheelAdjusts || mDisabled)
    {
        return false;
    }

    mValue = std::clamp(mValue + (dir.y > 0.0f ? 0.02 : -0.02), 0.0, 1.0);

    if (onChange)
    {
        onChange(mValue);
    }

    if (onRelease)
    {
        onRelease();
    }

    ctx.view.refresh(ctx);
    return true;
}

bool ParamSlider::key(const el::context& ctx, el::key_info k)
{
    if (mDisabled)
    {
        return false;
    }

    if (onEditValue && k.key == el::key_code::enter && k.action == el::key_action::press)
    {
        onEditValue();
        return true;
    }

    if (IsResetKey(k) && onReset)
    {
        onReset();
        return true;
    }

    const auto next = KeyedPosition(k, mValue, 0);

    if (!next)
    {
        return false;
    }

    SetPosition(*next);
    ctx.view.refresh(ctx);
    return true;
}

AccessInfo ParamSlider::Describe() const
{
    AccessInfo info;
    info.role = AccessRole::Slider;
    info.name = NameOr(mName);
    info.value = mValueText;
    info.position = mValue;
    info.units = mUnits;
    info.enabled = !mDisabled;
    return info;
}

bool ParamSlider::SetPosition(double normalised)
{
    if (mDisabled)
    {
        return false;
    }

    // A step from the keyboard is a whole gesture: previewed and committed at once.
    mValue = std::clamp(normalised, 0.0, 1.0);

    if (onChange)
    {
        onChange(mValue);
    }

    if (onRelease)
    {
        onRelease();
    }

    RepaintSoon(DrawnArea(), DrawnView());
    return true;
}

void ParamSlider::Update(double normalised, std::string valueText)
{
    if (mDragging)
    {
        return;
    }

    mValue = normalised;
    mValueText = std::move(valueText);
}

// ── ParamKnob ───────────────────────────────────────────────────────────────────

namespace
{
// The web UI's node-param-group: a 9 px capital label, a 34 px knob, a 10 px value.
constexpr float kKnobCellWidth = 60.0f;
constexpr float kKnobNameHeight = 12.0f;
constexpr float kKnobValueHeight = 13.0f;
constexpr float kKnobDiameter = 34.0f;
// The effect editor's (.default-effect-shell .node-param-group): the label's line, 8, a 38 px
// knob, 8, the value's line; 66 px at least.
constexpr float kLargeCellWidth = 66.0f;
constexpr float kLargeNameHeight = 11.0f;
constexpr float kLargeValueHeight = 13.0f;
constexpr float kLargeDiameter = 38.0f;
constexpr float kLargeGap = 8.0f;
// The control bar's (.control-bar .knob-control): 38 px, the value 12 px tall 4 px under it.
constexpr float kBarDiameter = 38.0f;
constexpr float kBarValueGap = 4.0f;
constexpr float kBarValueHeight = 12.0f;
constexpr float kKnobDragPixels = 200.0f;
} // namespace

ParamKnob::ParamKnob(const Theme& theme, std::string name) : mTheme(theme), mName(std::move(name))
{
}

el::view_limits ParamKnob::limits(const el::basic_context&) const
{
    if (mBare > 0.0f)
    {
        return {{mBare, mBare}, {mBare, mBare}};
    }

    const float w = mCellWidth > 0.0f ? mCellWidth : (mLarge ? kLargeCellWidth : kKnobCellWidth);
    const auto g = Layout();
    const float h = g.name + g.nameGap + g.diameter + g.valueGap + g.value;
    return {{w, h}, {w, h}};
}

ParamKnob::Geometry ParamKnob::Layout() const
{
    if (mBar)
    {
        return {0.0f, 0.0f, kBarDiameter, kBarValueGap, kBarValueHeight};
    }

    if (mLarge)
    {
        return {kLargeNameHeight, kLargeGap, kLargeDiameter, kLargeGap, kLargeValueHeight};
    }

    return {kKnobNameHeight, 2.0f, kKnobDiameter, 2.0f, kKnobValueHeight};
}

void ParamKnob::draw(const el::context& ctx)
{
    NoteDrawn(ctx);
    auto& cnv = ctx.canvas;
    // At the web's .45 while what it sets is off.
    std::optional<cycfi::artist::canvas::group> dim;

    if (mDimmed)
    {
        dim.emplace(cnv, 0.45f);
    }

    const auto b = ctx.bounds;
    // The web UI's .node-param-label and .node-param-value, in the theme's ink, case and spacing:
    // the effect editor's at the web's sizes, the control bar's value a size down.
    const auto& skin = mTheme.Controls();
    const float labelSize = metrics::Readable(skin.label.size);
    const float valueSize = skin.value.size + (mLarge ? 0.0f : -1.0f);
    const auto valueFont = ControlFont(skin.value, valueSize);
    const auto g = Layout();
    const float nameHeight = g.name;
    const float valueHeight = g.value;

    const auto nameBounds = el::rect{b.left, b.top, b.right, b.top + nameHeight};

    if (mBare <= 0.0f && nameHeight > 0.0f)
    {
        DrawControlText(cnv, mName, skin.label, nameBounds, HAlign::Centre, labelSize);
    }

    const float diameter = mBare > 0.0f ? mBare : g.diameter;
    const float cx = (b.left + b.right) * 0.5f;
    const float cy = mBare > 0.0f ? (b.top + b.bottom) * 0.5f : nameBounds.bottom + g.nameGap + diameter * 0.5f;
    const float v = static_cast<float>(std::clamp(mValue, 0.0, 1.0));
    DrawKnob(cnv, mTheme, el::point{cx, cy}, diameter, v);

    // The marks on the knob's ring, over its 270 degrees of travel (.knob-mapped-point): a
    // grey dot, the accent with a glow where the other knobs reach it, green where it is on it.
    for (const auto& mark : mMarks)
    {
        const float angle =
            (static_cast<float>(std::clamp(mark.position, 0.0, 1.0)) * 270.0f - 135.0f) * 3.14159265f / 180.0f;
        const float r = diameter * 0.5f - 2.0f;
        const el::point at{cx + r * std::sin(angle), cy - r * std::cos(angle)};
        const float dot = mark.selected ? 2.3f : 2.0f;

        if (mark.selectable && !mark.selected)
        {
            cnv.fill_style(mTheme.Accent().opacity(0.45f));
            cnv.fill_round_rect({at.x - 4.0f, at.y - 4.0f, at.x + 4.0f, at.y + 4.0f}, 4.0f);
        }

        cnv.fill_style(mark.selected     ? el::rgba(80, 184, 120, 255)
                       : mark.selectable ? mTheme.Accent()
                                         : el::rgba(107, 107, 124, 179));
        cnv.fill_round_rect({at.x - dot, at.y - dot, at.x + dot, at.y + dot}, dot);
    }

    if (mBare > 0.0f)
    {
        return;
    }

    if (mEdit.Active())
    {
        mEdit.Draw(cnv, ValueBox(b), mTheme, valueFont);
        return;
    }

    const auto valueBounds = el::rect{b.left, b.bottom - valueHeight, b.right - mValueInset, b.bottom};
    DrawControlText(cnv, mValueText, skin.value, valueBounds, HAlign::Centre, valueSize);
}

void ParamKnob::SetMarks(std::vector<Mark> marks)
{
    if (marks != mMarks)
    {
        mMarks = std::move(marks);
        RepaintSoon(DrawnArea());
    }
}

el::rect ParamKnob::ValueBox(const el::rect& b) const
{
    const float valueHeight = Layout().value;
    return el::rect{b.left + 1.0f, b.bottom - valueHeight - 2.0f, b.right - 1.0f - mValueInset, b.bottom + 1.0f};
}

void ParamKnob::BeginEdit(std::string text)
{
    mDragging = false;
    mEdit.Begin(std::move(text));
}

void ParamKnob::FinishEdit(bool commit)
{
    const auto typed = mEdit.Value();
    mEdit.End();
    RepaintSoon(DrawnArea(), DrawnView());

    if (commit && onTyped)
    {
        const auto typedTo = onTyped; // it may rebuild the region this sits in
        typedTo(typed);
    }
}

bool ParamKnob::end_focus()
{
    // Going elsewhere keeps what was typed, as leaving the web UI's field does.
    if (mEdit.Active())
    {
        FinishEdit(true);
    }

    NoteFocus(false);
    return true;
}

void ParamKnob::Turn(const el::context& ctx, double normalised)
{
    mValue = normalised;

    if (onChange)
    {
        onChange(mValue);
    }

    ctx.view.refresh(ctx);
}

bool ParamKnob::key(const el::context& ctx, el::key_info k)
{
    using el::key_code;

    if (mDimmed)
    {
        return false;
    }

    if (mEdit.Active())
    {
        switch (mEdit.Key(k))
        {
        case InlineEdit::Outcome::Commit:
            FinishEdit(true);
            ctx.view.refresh(ctx);
            return true;
        case InlineEdit::Outcome::Cancel:
            FinishEdit(false);
            ctx.view.refresh(ctx);
            return true;
        case InlineEdit::Outcome::Used:
            ctx.view.refresh(ctx);
            return true;
        case InlineEdit::Outcome::Unused:
            return false;
        }
    }

    if (IsMenuKey(k) && onMenu)
    {
        onMenu(ToView(ctx, cycfi::artist::center_point(ctx.bounds)));
        return true;
    }

    const bool plain = (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) == 0;
    const bool typeable = editText && onTyped && mBare <= 0.0f;

    if (k.action == el::key_action::press && plain && typeable)
    {
        if (k.key == key_code::enter || k.key == key_code::kp_enter || k.key == key_code::f2)
        {
            BeginEdit(editText());
            ctx.view.refresh(ctx);
            return true;
        }

        // A number typed straight away opens the field for it; the character comes as text().
        const bool digit = (k.key >= key_code::_0 && k.key <= key_code::_9 && (k.modifiers & el::mod_shift) == 0) ||
                           (k.key >= key_code::kp_0 && k.key <= key_code::kp_9);

        if (digit || k.key == key_code::minus || k.key == key_code::period || k.key == key_code::kp_subtract ||
            k.key == key_code::kp_decimal)
        {
            BeginEdit({});
            ctx.view.refresh(ctx);
            return true;
        }
    }

    if (IsResetKey(k) && onReset)
    {
        onReset();
        ctx.view.refresh(ctx);
        return true;
    }

    if (const auto next = KeyedPosition(k, mValue, mKeySteps))
    {
        Turn(ctx, *next);
        return true;
    }

    return false;
}

bool ParamKnob::text(const el::context& ctx, el::text_info info)
{
    if (!mEdit.Char(info))
    {
        return false;
    }

    ctx.view.refresh(ctx);
    return true;
}

AccessInfo ParamKnob::Describe() const
{
    AccessInfo info;
    info.role = mEdit.Active() ? AccessRole::Edit : AccessRole::Slider;
    info.name = NameOr(mName);
    info.value = mEdit.Active() ? mEdit.Value() : mValueText;
    info.enabled = !mDimmed;
    info.position = mValue;
    info.steps = mKeySteps;
    info.units = mUnits;
    return info;
}

bool ParamKnob::SetPosition(double normalised)
{
    if (mDimmed)
    {
        return false;
    }

    mValue = std::clamp(normalised, 0.0, 1.0);

    if (onChange)
    {
        onChange(mValue);
    }

    RepaintSoon(DrawnArea(), DrawnView());
    return true;
}

bool ParamKnob::click(const el::context& ctx, el::mouse_button btn)
{
    // Off, the pointer passes it by (pointer-events: none), as the web's.
    if (mDimmed && !mDragging)
    {
        return false;
    }

    if (btn.state == el::mouse_button::right && onMenu)
    {
        if (btn.down)
        {
            onMenu(ToView(ctx, btn.pos));
        }

        return true;
    }

    if (btn.state != el::mouse_button::left)
    {
        return false;
    }

    if (btn.down)
    {
        if (btn.num_clicks == 2)
        {
            mDragging = false;

            if (editText && onTyped && mBare <= 0.0f && btn.pos.y >= ctx.bounds.bottom - Layout().value - 2.0f)
            {
                // The value turns into a field where it is; the knob takes focus for the keys
                // once this click is done with.
                BeginEdit(editText());
                ctx.view.refresh(ctx);
                ctx.view.post([self = weak_from_this(), &view = ctx.view] {
                    if (const auto knob = self.lock())
                    {
                        FocusInView(view, *knob);
                    }
                });
            }
            else if (onReset)
            {
                onReset();
            }

            return true;
        }

        mDragging = true;
        mDragStartY = btn.pos.y;
        mDragStartValue = mValue;

        // Held, a finger's press is the right click: MIDI Learn (LongPress.h).
        if (onMenu)
        {
            LongPress::Press(ToView(ctx, btn.pos), [self = weak_from_this(), at = ToView(ctx, btn.pos)] {
                if (const auto knob = self.lock())
                {
                    static_cast<ParamKnob&>(*knob).HeldForMenu(at);
                }
            });
        }
    }
    else
    {
        mDragging = false;
        ctx.view.refresh(ctx);
    }

    return true;
}

void ParamKnob::HeldForMenu(el::point at)
{
    if (mDragging && mValue != mDragStartValue)
    {
        mValue = mDragStartValue;

        if (onChange)
        {
            onChange(mValue);
        }
    }

    mDragging = false;
    RepaintSoon(DrawnArea());

    if (onMenu)
    {
        const auto menu = onMenu; // it opens a menu over whatever rebuilds
        menu(at);
    }
}

void ParamKnob::drag(const el::context& ctx, el::mouse_button btn)
{
    if (!mDragging)
    {
        return;
    }

    // Up turns it up. Holding Shift slows the turn to a fifth.
    const float scale = btn.modifiers & el::mod_shift ? 5.0f : 1.0f;
    const double delta = static_cast<double>(mDragStartY - btn.pos.y) / (kKnobDragPixels * scale);
    mValue = std::clamp(mDragStartValue + delta, 0.0, 1.0);

    if (onChange)
    {
        onChange(mValue);
    }

    ctx.view.refresh(ctx);
}

bool ParamKnob::cursor(const el::context& ctx, el::point p, el::cursor_tracking status)
{
    const bool hover = status != el::cursor_tracking::leaving;

    if (mEdit.Active())
    {
        Tooltips::Leave(this);
    }
    else if (editText && onTyped && mBare <= 0.0f && p.y >= ctx.bounds.bottom - Layout().value - 2.0f)
    {
        HoverTip(this, ctx, status, Tr("common.tipTypeValue"));
    }
    else
    {
        const auto name = HoverText();
        const bool named = mTooltip.empty() && !name.empty();
        HoverTip(this, ctx, status, named ? std::string(Tr("common.tipKnob", {{"name", name}})) : name);
    }

    if (hover != mHover)
    {
        mHover = hover;
        ctx.view.refresh(ctx);
    }

    return false;
}

bool ParamKnob::scroll(const el::context& ctx, el::point dir, el::point)
{
    if (dir.y == 0.0f || !mHover || !sWheelAdjusts || mDimmed)
    {
        return false;
    }

    const double step = mKeySteps > 1 ? 1.0 / static_cast<double>(mKeySteps - 1) : 0.02;
    mValue = std::clamp(mValue + (dir.y > 0.0f ? step : -step), 0.0, 1.0);

    if (onChange)
    {
        onChange(mValue);
    }

    ctx.view.refresh(ctx);
    return true;
}

void ParamKnob::Update(double normalised, std::string valueText)
{
    if (mDragging)
    {
        return;
    }

    mValue = normalised;
    mValueText = std::move(valueText);
}
} // namespace nanoq::ui
