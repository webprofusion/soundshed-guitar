#pragma once

// What stands under the setlist's pads, as the web UI's (setlistPads/liveRows.ts,
// performance-rows.css): the stomps, which are pedals, each its own box with a footswitch; and the
// scenes, one strip of segments, since only one plays. PadStage shares the height between the three.

#include "ui/UiText.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/ControlSkin.h"

#include <algorithm>
#include <array>
#include <memory>
#include <vector>

namespace nanoq::ui::pad_widgets
{
/// `amount` of `over` on `under`.
inline el::color Tint(el::color over, el::color under, float amount)
{
    return el::color{over.red * amount + under.red * (1.0f - amount),
                     over.green * amount + under.green * (1.0f - amount),
                     over.blue * amount + under.blue * (1.0f - amount), 1.0f};
}

/// A footswitch: a metal cap in a washer. The ring between the two is its lamp, lit in `colour`.
inline void DrawFootswitch(el::canvas& cnv, el::point centre, float size, el::color colour, bool on, bool light)
{
    const float r = size * 0.5f;
    const auto disc = [&cnv, centre](float radius) { cnv.add_circle(artist::circle(centre, radius)); };

    if (on)
    {
        const float reach = r * 1.42f;
        artist::canvas::radial_gradient glow{centre, r * 0.9f, centre, reach};
        glow.add_color_stop(0.0f, colour.opacity(0.55f));
        glow.add_color_stop(1.0f, colour.opacity(0.0f));
        cnv.begin_path();
        cnv.fill_style(glow);
        disc(reach);
        cnv.fill();
    }

    const auto unlit = light ? el::rgba(139, 144, 152, 255) : el::rgba(21, 23, 26, 255);
    cnv.begin_path();
    cnv.fill_style(on ? Tint(colour, el::rgba(255, 255, 255, 255), 0.88f) : Tint(colour, unlit, light ? 0.22f : 0.28f));
    disc(r);
    cnv.fill();

    const float cap = r * 0.74f;
    artist::canvas::radial_gradient metal{centre, 0.0f, centre, cap};
    metal.add_color_stop(0.0f, el::rgba(185, 190, 198, 255));
    metal.add_color_stop(0.62f, el::rgba(185, 190, 198, 255));
    metal.add_color_stop(0.72f, el::rgba(109, 115, 124, 255));
    metal.add_color_stop(0.86f, el::rgba(154, 160, 169, 255));
    metal.add_color_stop(1.0f, el::rgba(86, 91, 99, 255));
    cnv.begin_path();
    cnv.fill_style(metal);
    disc(cap);
    cnv.fill();

    const el::point spot{centre.x - cap * 0.24f, centre.y - cap * 0.4f};
    artist::canvas::radial_gradient shine{spot, 0.0f, spot, cap * 0.6f};
    shine.add_color_stop(0.0f, el::rgba(255, 255, 255, 190));
    shine.add_color_stop(1.0f, el::rgba(255, 255, 255, 0));
    cnv.begin_path();
    cnv.fill_style(shine);
    cnv.add_circle(artist::circle(spot, cap * 0.58f));
    cnv.fill();
}

/// A stomp (.performance-stomp): a footswitch over its effect's name, both in the colour of its
/// kind, lit while the effect plays. A short one has the switch beside the name.
class StompPedal final : public Pressable
{
  public:
    StompPedal(const Theme& theme, Icons& icons, std::string name, std::string icon, el::color colour, bool on)
        : mTheme(theme), mIcons(icons), mName(std::move(name)), mIcon(std::move(icon)), mColour(colour), mOn(on)
    {
    }

    std::string hint; // the whole name, and whether it is on

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Button;
        info.name = mName;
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
        const bool light = mTheme.IsLight();
        const float radius = std::min(12.0f, b.height() * 0.3f);
        cnv.fill_style(mTheme.Card());
        cnv.fill_round_rect(b, radius);

        if (mOn)
        {
            artist::canvas::linear_gradient wash{b.top_left(), b.bottom_left()};
            wash.add_color_stop(0.0f, mColour.opacity(light ? 0.2f : 0.3f));
            wash.add_color_stop(1.0f, mColour.opacity(light ? 0.2f : 0.14f));
            cnv.fill_style(wash);
        }
        else
        {
            cnv.fill_style(mColour.opacity(0.05f));
        }

        cnv.fill_round_rect(b, radius);
        cnv.stroke_style(mHover ? mColour : mOn ? mColour.opacity(0.75f) : Tint(mColour, mTheme.Border(), 0.32f));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), radius);

        const bool tall = b.height() >= 54.0f;
        // Small: the name comes before the size of the switch.
        const bool small = b.height() < 92.0f && b.width() <= 150.0f;
        const float size = tall ? std::min({58.0f, b.height() * (small ? 0.38f : 0.52f), b.width() * 0.6f})
                                : std::min({34.0f, b.height() * 0.74f, b.width() * 0.34f});
        const float gap = tall ? std::min(9.0f, b.height() * 0.08f) : 9.0f;
        const auto font = Font(Weight::SemiBold).size(small || b.width() < 84.0f ? 11.0f : 13.0f);
        const float iconSpace = b.width() > (tall ? 105.0f : 150.0f) ? 22.0f : 0.0f;
        const float edge = 5.0f;
        const float nameRoom = b.width() - edge * 2.0f - iconSpace - (tall ? 0.0f : size + gap);
        // A long name takes a second line where there is height for it.
        const bool two = b.height() >= 92.0f || (small && b.height() >= 30.0f);
        const auto lines = WrapLines(cnv, mName, font, nameRoom, two ? 2 : 1);
        float widest = 0.0f;

        for (const auto& line : lines)
        {
            widest = std::max(widest, MeasureTextWidth(line, font));
        }

        const float label = iconSpace + widest;
        const auto middle = cycfi::artist::center_point(b);
        const float lineHeight = small ? 13.0f : 16.0f;
        const float block = lineHeight * static_cast<float>(lines.size());
        const float top = middle.y - (size + gap + block) * 0.5f;
        const float left = middle.x - (tall ? label : size + gap + label) * 0.5f;
        const el::point centre =
            tall ? el::point{middle.x, top + size * 0.5f} : el::point{left + size * 0.5f, middle.y};
        const float x = tall ? left : left + size + gap;
        const float y = tall ? top + size + gap + block * 0.5f : middle.y;
        DrawFootswitch(cnv, centre, size, mColour, mOn, light);

        if (iconSpace > 0.0f)
        {
            mIcons.Draw(cnv, mIcon, el::rect{x, y - 8.0f, x + 16.0f, y + 8.0f},
                        Tint(mColour, mOn ? mTheme.Text() : mTheme.TextSecondary(), mOn ? 0.75f : 0.65f));
        }

        float lineTop = y - block * 0.5f;

        for (const auto& line : lines)
        {
            FillText(cnv, line, font, mOn ? mTheme.Text() : mTheme.TextSecondary(),
                     el::rect{x + iconSpace, lineTop, x + label, lineTop + lineHeight}, HAlign::Centre);
            lineTop += lineHeight;
        }
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mName, mIcon;
    el::color mColour;
    bool mOn;
};

/// A scene (.performance-scene): a segment of the scenes' strip, its number before its title, and
/// solid green with a lit edge while it plays.
class ScenePad final : public Pressable
{
  public:
    ScenePad(const Theme& theme, std::string number, std::string title, bool on)
        : mTheme(theme), mNumber(std::move(number)), mTitle(std::move(title)), mOn(on)
    {
    }

    /// Whether each side is an end of the strip, as PadStage lays it out.
    struct Ends
    {
        bool left = true, top = true, right = true, bottom = true;
    };

    Ends ends;

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Button;
        info.name = mTitle;
        info.value = mNumber;
        info.toggled = mOn ? 1 : 0;
        return info;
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
        const float radius = std::min(12.0f, b.height() * 0.3f);
        // Drawn past the sides that are not an end and cut off there, so only the ends are round.
        const el::rect strip{ends.left ? b.left : b.left - radius, ends.top ? b.top : b.top - radius,
                             ends.right ? b.right : b.right + radius, ends.bottom ? b.bottom : b.bottom + radius};
        DrawSegment(cnv, b, strip, radius);

        const bool narrow = b.width() < 100.0f;
        const auto ink = mOn ? el::rgba(255, 255, 255, 255) : mHover ? mTheme.Text() : mTheme.TextSecondary();
        const auto numberFont = Font(Weight::Title).size(narrow ? 15.0f : b.height() < 44.0f ? 17.0f : 24.0f);
        const auto font = Font(Weight::SemiBold).size(b.width() < 84.0f ? 11.0f : 13.0f);
        const float lead = mNumber.empty() ? 0.0f : MeasureTextWidth(mNumber, numberFont) + (narrow ? 5.0f : 10.0f);
        const auto title = Ellipsize(cnv, mTitle, font, b.width() - 10.0f - lead);
        const float x = b.left + (b.width() - lead - MeasureTextWidth(title, font)) * 0.5f;
        FillText(cnv, mNumber, numberFont, mOn ? ink : ink.opacity(0.6f), el::rect{x, b.top, b.right, b.bottom},
                 HAlign::Left);
        FillText(cnv, title, font, ink, el::rect{x + lead, b.top, b.right, b.bottom}, HAlign::Left);
    }

  private:
    void DrawSegment(el::canvas& cnv, const el::rect& b, const el::rect& strip, float radius) const
    {
        const auto base = el::rgba(16, 21, 26, 255);
        const auto state = cnv.new_state();
        cnv.begin_path();
        cnv.add_rect(b);
        cnv.clip();

        if (mOn)
        {
            artist::canvas::linear_gradient lit{b.top_left(), b.bottom_left()};
            lit.add_color_stop(0.0f, Tint(mTheme.Success(), base, mTheme.IsLight() ? 0.78f : 0.62f));
            lit.add_color_stop(1.0f, Tint(mTheme.Success(), base, mTheme.IsLight() ? 0.78f : 0.42f));
            cnv.fill_style(lit);
        }
        else
        {
            cnv.fill_style(mTheme.Card());
        }

        cnv.fill_round_rect(strip, radius);

        if (mHover && !mOn)
        {
            cnv.fill_style(mTheme.Success().opacity(0.12f));
            cnv.fill_round_rect(strip, radius);
        }

        if (mOn)
        {
            const auto edge = cnv.new_state();
            cnv.begin_path();
            cnv.add_rect(el::rect{b.left, b.top, b.right, b.top + 3.0f});
            cnv.clip();
            cnv.fill_style(Tint(mTheme.Success(), el::rgba(255, 255, 255, 255), 0.8f));
            cnv.fill_round_rect(strip, radius);
        }

        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(strip.inset(0.5f, 0.5f), radius);
        cnv.fill_style(mTheme.Border());

        if (!ends.right)
        {
            cnv.fill_rect(el::rect{b.right - 1.0f, b.top, b.right, b.bottom});
        }

        if (!ends.bottom)
        {
            cnv.fill_rect(el::rect{b.left, b.bottom - 1.0f, b.right, b.bottom});
        }
    }

    const Theme& mTheme;
    std::string mNumber, mTitle; // no number when the title is only that
    bool mOn;
};

/// The pads over the stomps over the scenes, sharing the height there is so that nothing scrolls
/// (performance-rows.css): one row of four pads has 1.7 of what a row of stomps has, two rows of
/// them 2.9. A preset with no stomps, or one scene, leaves their row empty, so the pads do not move from
/// one preset to the next.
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
                if (auto scene = std::dynamic_pointer_cast<ScenePad>(child))
                {
                    mScenes.push_back(std::move(scene));
                }

                push_back(std::move(child));
            }
        }
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{120.0f, 90.0f}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        const auto strip = LiveBlock(ctx.bounds, mCounts[2]);

        for (std::size_t i = 0; i < mScenes.size(); ++i)
        {
            const std::size_t col = i % strip.cols, line = i / strip.cols;
            mScenes[i]->ends = {col == 0, line == 0, col + 1 == strip.cols, line + 1 == strip.lines};
        }

        el::vector_composite<el::layer_element>::draw(ctx);
    }

    el::rect bounds_of(const el::context& ctx, std::size_t index) const override
    {
        const auto& b = ctx.bounds;
        std::array<Block, 3> blocks{PadBlock(b), LiveBlock(b, mCounts[1]), LiveBlock(b, mCounts[2])};
        float room = b.height() - 2.0f * mGap;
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
                // The scenes are one strip.
                const float gap = i == 2 ? 0.0f : mGap;
                const float w = (b.width() - gap * (cols - 1.0f)) / cols;
                const float h = (block.height - gap * (lines - 1.0f)) / lines;
                const float x = b.left + (w + gap) * static_cast<float>(index % block.cols);
                const float y = top + (h + gap) * static_cast<float>(index / block.cols);
                return {x, y, x + std::max(1.0f, w), y + std::max(1.0f, h)};
            }

            index -= mCounts[i];
            top += block.height + mGap;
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
        count = std::max<std::size_t>(1, count);
        // On a phone held upright, seven or more would be too narrow to read; so would eleven in a
        // small window.
        const bool two = (b.width() <= 560.0f && count >= 7) || (b.width() <= 900.0f && count >= 11);
        const std::size_t cols = two ? std::max<std::size_t>(4, (count + 1) / 2) : count;
        const std::size_t lines = (count + cols - 1) / cols;
        return {cols, lines, lines > 1 ? 1.6f : 1.0f, lines > 1 ? 200.0f : 120.0f};
    }

    float mGap;
    std::array<std::size_t, 3> mCounts;
    std::vector<std::shared_ptr<ScenePad>> mScenes;
};
} // namespace nanoq::ui::pad_widgets
