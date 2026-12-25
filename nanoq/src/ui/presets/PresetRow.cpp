// PresetRow.cpp - the rows of a preset list, its folders' rows, and a preset's stars (see PresetRow.h).

#include "ui/presets/PresetRow.h"

#include "ui/UiText.h"
#include "ui/widgets/Spinner.h"
#include "ui/widgets/TextDraw.h"

#include <algorithm>

namespace nanoq::ui
{
namespace
{
// The loading ring after the name: 9 px, 2 px of the accent with its top clear, 0.65 s a turn.
constexpr float kSpinnerSize = 9.0f;
constexpr double kSpinnerPeriod = 0.65;

SpinnerLook SpinnerFor(const Theme& theme)
{
    SpinnerLook look;
    look.diameter = kSpinnerSize;
    look.stroke = 2.0f;
    look.head = theme.Accent();
    look.headDegrees = 270.0f;
    look.period = kSpinnerPeriod;
    return look;
}

/// A round of the heart's or "..."'s slot.
float SlotWidth()
{
    return metrics::Hit(26.0f, 40.0f);
}

void DrawMore(el::canvas& cnv, const el::rect& slot, el::color ink)
{
    const auto c = cycfi::artist::center_point(slot);
    cnv.fill_style(ink);

    for (int i = -1; i <= 1; ++i)
    {
        cnv.begin_path();
        cnv.add_circle(el::circle{c.x + static_cast<float>(i) * 5.0f, c.y, 1.4f});
        cnv.fill();
    }
}

/// A tap on `slot`: taken on the way down, run on the way up.
bool SlotTap(const el::rect& slot, el::mouse_button btn, const std::function<void()>& run)
{
    if (btn.state != el::mouse_button::left || !slot.includes(btn.pos))
    {
        return false;
    }

    if (!btn.down)
    {
        const auto copy = run; // it may rebuild the list this row is in
        copy();
    }

    return true;
}
} // namespace

// ── A preset ─────────────────────────────────────────────────────────────────────

PresetRow::PresetRow(const Theme& theme, Icons& icons, Content content)
    : mTheme(theme), mIcons(icons), mC(std::move(content))
{
    if (mC.name.empty())
    {
        mC.name = Tr("common.untitledPreset2");
    }

    Tooltip(mC.description);
}

float PresetRow::Height()
{
    return metrics::Hit(32.0f, 44.0f);
}

AccessInfo PresetRow::Describe() const
{
    AccessInfo info = Pressable::Describe();
    info.role = AccessRole::ListItem;
    info.name = NameOr(mC.name);
    info.selected = mC.active;
    const auto add = [&info](const std::string& text) {
        if (!text.empty())
        {
            info.value += (info.value.empty() ? "" : ", ") + text;
        }
    };
    add(mC.loading ? Tr("library.loading") : "");
    add(mC.folder);

    for (const auto& tag : mC.tags)
    {
        add(tag);
    }

    add(mC.favourite ? Tr("common.favourite") : "");
    return info;
}

bool PresetRow::key(const el::context& ctx, el::key_info k)
{
    if (onFavourite && k.action == el::key_action::press && k.key == el::key_code::f &&
        (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) == 0)
    {
        RunFromCopy(onFavourite);
        return true;
    }

    return Pressable::key(ctx, k);
}

el::view_limits PresetRow::limits(const el::basic_context&) const
{
    return {{200.0f, Height()}, {el::full_extent, Height()}};
}

el::rect PresetRow::MoreRect(const el::rect& b)
{
    return el::rect{b.right - 4.0f - SlotWidth(), b.top, b.right - 4.0f, b.bottom};
}

el::rect PresetRow::HeartRect(const el::rect& b)
{
    const auto more = MoreRect(b);
    return el::rect{more.left - SlotWidth(), b.top, more.left, b.bottom};
}

void PresetRow::draw(const el::context& ctx)
{
    NoteDrawn(ctx);

    if (mC.loading)
    {
        auto group = ctx.canvas.new_group(0.75f);
        DrawRow(ctx.canvas, ctx.bounds);
    }
    else
    {
        DrawRow(ctx.canvas, ctx.bounds);
    }
}

void PresetRow::DrawRow(el::canvas& cnv, const el::rect& b) const
{
    const auto face = b.inset(0.0f, 1.0f);

    if (mC.active || mHover || mC.striped)
    {
        cnv.fill_style(mC.active ? mTheme.AccentTint() : mTheme.Text().opacity(mHover ? 0.09f : 0.03f));
        cnv.fill_round_rect(face, 6.0f);
    }

    if (mC.active)
    {
        cnv.fill_style(mTheme.Accent());
        cnv.fill_round_rect(el::rect{face.left, face.top, face.left + 3.0f, face.bottom}, 1.5f);
    }

    // The name, its folder and its tags in 3:2:3; narrow, the name takes the tags' room, then the folder's.
    const float left = b.left + 12.0f;
    const float room = HeartRect(b).left - 8.0f - left;
    const bool showTags = room >= 380.0f;
    const bool showFolder = room >= 250.0f;
    const float nameWidth = showTags ? room * 0.375f : showFolder ? room * 0.6f : room;
    const float folderWidth = showTags ? room * 0.25f : showFolder ? room * 0.4f : 0.0f;

    const auto nameFont = Font(Weight::SemiBold).size(13.0f);
    const float spinnerRoom = mC.loading ? 7.0f + kSpinnerSize : 0.0f;
    const auto name = Ellipsize(cnv, mC.name, nameFont, nameWidth - 10.0f - spinnerRoom);
    FillText(cnv, name, nameFont, mC.active ? mTheme.Accent() : mTheme.Text(),
             el::rect{left, b.top, left + nameWidth, b.bottom}, HAlign::Left);

    if (mC.loading)
    {
        const float x = left + MeasureTextWidth(name, nameFont) + 7.0f + kSpinnerSize * 0.5f;
        DrawSpinner(cnv, el::point{x, b.top + b.height() * 0.5f}, SpinnerFor(mTheme), mTurn);
    }

    if (showFolder && !mC.folder.empty())
    {
        const auto font = Font(Weight::Regular).size(11.0f);
        const float x = left + nameWidth;
        FillText(cnv, Ellipsize(cnv, mC.folder, font, folderWidth - 10.0f), font, mTheme.TextMuted(),
                 el::rect{x, b.top, x + folderWidth, b.bottom}, HAlign::Left);
    }

    if (showTags)
    {
        const auto font = Font(Weight::Regular).size(11.0f);
        const float mid = b.top + b.height() * 0.5f;
        const float right = left + room;
        float x = left + nameWidth + folderWidth;

        for (const auto& tag : mC.tags)
        {
            const float w = MeasureTextWidth(tag, font) + 12.0f;

            if (x + w > right)
            {
                break;
            }

            const el::rect chip{x, mid - 9.0f, x + w, mid + 9.0f};
            cnv.fill_style(mTheme.Accent().opacity(0.12f));
            cnv.fill_round_rect(chip, 9.0f);
            FillText(cnv, tag, font, mTheme.TextSecondary(), chip, HAlign::Centre);
            x += w + 4.0f;
        }
    }

    const auto heart = cycfi::artist::center_point(HeartRect(b));
    mIcons.Draw(cnv, mC.favourite ? "ui-heart-filled" : "ui-heart",
                el::rect{heart.x - 7.5f, heart.y - 7.5f, heart.x + 7.5f, heart.y + 7.5f},
                mC.favourite ? mTheme.Accent() : mTheme.TextMuted().opacity(mHover ? 1.0f : 0.7f));
    DrawMore(cnv, MoreRect(b), mHover ? mTheme.Text() : mTheme.TextMuted());
}

bool PresetRow::Tick()
{
    const double turn = mC.loading ? SpinnerTurn(kSpinnerPeriod) : mTurn;
    return std::exchange(mTurn, turn) != turn;
}

bool PresetRow::click(const el::context& ctx, el::mouse_button btn)
{
    const auto more = MoreRect(ctx.bounds);

    if (onFavourite && SlotTap(HeartRect(ctx.bounds), btn, onFavourite))
    {
        return true;
    }

    if (onMore && SlotTap(more, btn, [this, more] { onMore(more); }))
    {
        return true;
    }

    return Pressable::click(ctx, btn);
}

// ── A folder ─────────────────────────────────────────────────────────────────────

float PresetFolderRow::Height()
{
    return metrics::Hit(30.0f, 40.0f);
}

AccessInfo PresetFolderRow::Describe() const
{
    AccessInfo info = Pressable::Describe();
    info.role = AccessRole::ListItem;
    info.name = NameOr(mName);
    info.value = mCount;
    info.selected = mActive;
    return info;
}

el::view_limits PresetFolderRow::limits(const el::basic_context&) const
{
    return {{80.0f, Height()}, {el::full_extent, Height()}};
}

el::rect PresetFolderRow::MoreRect(const el::rect& b)
{
    return el::rect{b.right - SlotWidth(), b.top, b.right, b.bottom};
}

void PresetFolderRow::draw(const el::context& ctx)
{
    NoteDrawn(ctx);
    auto& cnv = ctx.canvas;
    const auto b = ctx.bounds;

    if (mActive || mHover)
    {
        cnv.fill_style(mActive ? mTheme.AccentTint() : mTheme.Elevated().opacity(0.7f));
        cnv.fill_round_rect(b.inset(0.0f, 1.0f), 6.0f);
    }

    // The counts line up whether or not a row has its "...".
    const auto countFont = Font(Weight::Regular).size(11.0f);
    const float countRight = MoreRect(b).left - 2.0f;
    const float countWidth = MeasureTextWidth(mCount, countFont);
    FillText(cnv, mCount, countFont, mTheme.TextMuted(), el::rect{countRight - countWidth, b.top, countRight, b.bottom},
             HAlign::Right);

    const auto font = Font(mActive ? Weight::SemiBold : Weight::Medium).size(12.5f);
    const float left = b.left + 10.0f, right = countRight - countWidth - 8.0f;
    FillText(cnv, Ellipsize(cnv, mName, font, right - left), font, mTheme.Text(),
             el::rect{left, b.top, right, b.bottom}, HAlign::Left);

    if (onMore && (mActive || mHover || metrics::Touch() || HasFocus()))
    {
        DrawMore(cnv, MoreRect(b), mTheme.TextSecondary());
    }
}

bool PresetFolderRow::click(const el::context& ctx, el::mouse_button btn)
{
    const auto more = MoreRect(ctx.bounds);

    if (onMore && SlotTap(more, btn, [this, more] { onMore(more); }))
    {
        return true;
    }

    return Pressable::click(ctx, btn);
}

// ── A rating ─────────────────────────────────────────────────────────────────────

StarRating::StarRating(const Theme& theme, int rating) : mTheme(theme), mRating(rating)
{
    onClick = [] {}; // takes the focus; a press goes to a star
}

AccessInfo StarRating::Describe() const
{
    AccessInfo info = Pressable::Describe();
    info.name = NameOr(Tr("common.rating"));
    info.value = mRating > 0 ? Tr("common.starRating", {{"count", mRating}}) : std::string(Tr("common.notRated"));
    return info;
}

void StarRating::Rate(int rating)
{
    mRating = rating;

    if (const auto run = onRate)
    {
        run(rating);
    }
}

bool StarRating::key(const el::context& ctx, el::key_info k)
{
    if (k.action == el::key_action::press && k.key >= el::key_code::_0 && k.key <= el::key_code::_5 &&
        (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) == 0)
    {
        Rate(static_cast<int>(k.key) - static_cast<int>(el::key_code::_0));
        ctx.view.refresh(ctx);
        return true;
    }

    return false;
}

el::view_limits StarRating::limits(const el::basic_context&) const
{
    const float w = 5.0f * metrics::Hit(22.0f, 40.0f), h = metrics::Hit(24.0f, 40.0f);
    return {{w, h}, {w, h}};
}

void StarRating::draw(const el::context& ctx)
{
    NoteDrawn(ctx);
    const float slot = ctx.bounds.width() / 5.0f;
    const float mid = ctx.bounds.top + ctx.bounds.height() * 0.5f;

    for (int i = 0; i < 5; ++i)
    {
        const float x = ctx.bounds.left + (static_cast<float>(i) + 0.5f) * slot;
        FillStar(ctx.canvas, el::rect{x - 8.0f, mid - 8.0f, x + 8.0f, mid + 8.0f},
                 i < mRating ? mTheme.Accent() : mTheme.TextMuted().opacity(mHover ? 0.65f : 0.4f));
    }
}

bool StarRating::click(const el::context& ctx, el::mouse_button btn)
{
    if (btn.state != el::mouse_button::left)
    {
        return false;
    }

    if (!btn.down && ctx.bounds.includes(btn.pos))
    {
        const int star =
            std::clamp(static_cast<int>((btn.pos.x - ctx.bounds.left) / (ctx.bounds.width() / 5.0f)), 0, 4);
        Rate(star + 1 == mRating ? 0 : star + 1);
        ctx.view.refresh(ctx);
    }

    return true;
}
} // namespace nanoq::ui
