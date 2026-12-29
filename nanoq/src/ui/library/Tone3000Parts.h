#pragma once

// The Tone 3000 tab's state (Shell::Tone3000Browse) and the drawn parts its Discover view
// (TonesDiscover.cpp) and tone pages (TonesTonePage.cpp) share, as the web UI's
// tone3000-discover.css and tone3000-tone-page.css draw them: pill buttons, text links, chips,
// pictures with initials under them, and the light ink of the hero's darkened picture.

#include "ui/shell/Shell.h"

#include "uiclient/TonesBrowse.h"

#include <algorithm>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

namespace nanoq::ui
{
namespace t3 = guitarfx::uiclient::tone3000;
struct Tone3000AudioSearchState;

/// One tone as a page of its own: the stack the tab shows over its list holds these.
struct Tone3000TonePage
{
    t3::Tone tone;
    std::optional<std::vector<t3::Model>> models; // nullopt while they load
    std::string modelsError;
    std::set<std::string> selected;
    bool importing = false;
    std::string progress; // "Importing 2 of 5…", "Imported 5 models."
    bool descriptionOpen = false;
    double scroll = 0.0;                      // where it was scrolled to when a page went over it
    std::weak_ptr<el::port_base> modelScroll; // a long model list scrolls in its card

    /// "More from <creator>" or "Similar tones": asked for once first drawn.
    struct Row
    {
        bool requested = false;
        bool loaded = false;
        std::vector<t3::Tone> tones;
        std::string message; // shown in place of tones: an error, "Add a Tone3000 API key…"
    };

    Row creator, similar;
};

/// What Discover shows and its carousel.
struct Tone3000DiscoverView
{
    std::optional<guitarfx::uiclient::Tone3000DiscoverData> data;   // on screen
    std::optional<guitarfx::uiclient::Tone3000DiscoverData> cached; // a complete answer, kept the hour
    bool started = false;
    bool loading = false;
    bool waitingForKey = false;
    std::string failure; // every request failed and there is nothing to show
    int sequence = 0;
    int hero = 0; // the slide showing
    // The carousel's clock: how long the slide has shown, unpaused (8 s to the next).
    double elapsed = 0.0;
    double lastTick = -1.0;
    std::weak_ptr<el::port_base> scroll;
    std::optional<double> scrollTo;        // where it was when a tone page went over it
    std::weak_ptr<el::port_base> creators; // the creators' strip, for ‹ ›
};

struct Shell::Tone3000Browse
{
    bool started = false; // the tab's first search has gone out
    guitarfx::uiclient::Tone3000Mode mode = guitarfx::uiclient::Tone3000Mode::Discover;
    std::string category = "pedal";
    std::string sort = "popular";
    std::string creator, creatorLabel; // Search kept to one creator's tones, picked in Discover
    int page = 1, totalPages = 1;
    int lastSearchPage = 1; // the search page last shown, for coming back to Search
    bool loading = false;
    bool waitingForKey = false; // the last search stopped at "Add a Tone3000 API key"
    std::string error;
    std::vector<t3::Tone> tones;
    std::weak_ptr<ScrollAnchor> resultsScroll; // kept across a rebuild; each search starts at the top
    std::optional<std::chrono::system_clock::time_point> fetchedAt; // of the results on screen
    int sequence = 0;                                               // an older search's answer is dropped
    int version = 0;                                                // bumped by every change it shows
    int favoritesInvalidation = 0;                                  // last ToneService invalidation version seen
    guitarfx::uiclient::Tone3000ResultsCache cache;
    std::shared_ptr<el::basic_input_box> box;
    Ptr boxElement;
    std::string typed; // the search as typed, run on Search or Enter
    /// The tones whose models are being imported: how many of how many are done.
    std::map<std::string, std::pair<std::size_t, std::size_t>> importing;

    Tone3000DiscoverView discover;
    std::shared_ptr<Tone3000AudioSearchState> audio;
    std::weak_ptr<ScrollAnchor> audioScroll;
    /// The tone pages open, the one showing last; Back pops one.
    std::vector<std::shared_ptr<Tone3000TonePage>> pages;
    std::weak_ptr<el::port_base> pageScroll;
    std::optional<double> pageScrollTo; // where the next page built starts scrolled
    guitarfx::uiclient::Tone3000RowCache rows;

    [[nodiscard]] bool Favourites() const
    {
        return mode == guitarfx::uiclient::Tone3000Mode::Favourites;
    }

    [[nodiscard]] bool Audio() const
    {
        return mode == guitarfx::uiclient::Tone3000Mode::Audio;
    }
};

namespace t3k
{
// The hero's and banner's text sits on a darkened picture, so it is light in every theme
// (--t3k-hero-ink, -ink-dim, -shade).
inline el::color HeroInk()
{
    return el::rgba(255, 255, 255, 255);
}

inline el::color HeroInkDim()
{
    return el::rgba(255, 255, 255, 199);
}

inline el::color HeroShade()
{
    return el::rgba(8, 8, 12, 224);
}

inline constexpr float kRadius2xl = 12.0f; // --radius-2xl
inline constexpr float kRadiusXl = 10.0f;

inline std::string ResourceTypeOf(const t3::Tone& tone)
{
    return Lower(tone.platform) == "ir" || Lower(tone.format) == "ir" ? "ir" : "nam";
}

/// A thousands-grouped count ("1,234"), 0 for one not known.
inline std::string Count(std::int64_t value)
{
    return t3::FormatCount(std::max<std::int64_t>(0, value));
}

/// A tone's picture covering `r`, rounded by `radius`, or its initials on the accent's wash
/// (.t3k-chart-thumb, .t3k-poster-art, .t3k-page-cover).
inline void DrawPicture(artist::canvas& cnv, const Theme& theme, el::rect r, float radius,
                        const std::shared_ptr<artist::image>& picture, const std::string& initials, float fontSize)
{
    auto state = cnv.new_state();
    cnv.begin_path();
    cnv.add_round_rect(r, radius);
    cnv.clip();

    if (picture)
    {
        DrawImageCovering(cnv, *picture, r);
        return;
    }

    cnv.fill_style(theme.Card());
    cnv.fill_rect(r);
    artist::canvas::linear_gradient wash{r.top_left(), r.bottom_right()};
    wash.add_color_stop(0.0f, theme.Accent().opacity(0.4f));
    wash.add_color_stop(0.7f, theme.Accent().opacity(0.06f));
    cnv.fill_style(wash);
    cnv.fill_rect(r);
    FillText(cnv, initials, Font(Weight::Title).size(fontSize), theme.TextSecondary(), r, HAlign::Centre);
}

/// A round avatar (.t3k-avatar): the picture, or the creator's initials.
inline void DrawAvatar(artist::canvas& cnv, const Theme& theme, el::rect r,
                       const std::shared_ptr<artist::image>& picture, const std::string& label)
{
    DrawPicture(cnv, theme, r, r.width() * 0.5f, picture, guitarfx::uiclient::Tone3000Initials(label),
                std::max(7.0f, r.width() * 0.3f));
}

/// Something drawn by `paint` at a size of its own (or as wide or tall as it is given, with 0).
class Painted final : public el::element
{
  public:
    Painted(float width, float height, std::function<void(const el::context&)> paint)
        : mWidth(width), mHeight(height), mPaint(std::move(paint))
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, mHeight},
                {mWidth > 0.0f ? mWidth : el::full_extent, mHeight > 0.0f ? mHeight : el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        if (mPaint)
        {
            mPaint(ctx);
        }
    }

  private:
    float mWidth, mHeight;
    std::function<void(const el::context&)> mPaint;
};

/// A clickable thing drawn by `paint` (given whether it is under the pointer): a chart row, a
/// creator's card, a poster.
class PaintedButton final : public Pressable
{
  public:
    PaintedButton(float width, float height, std::string name,
                  std::function<void(const el::context&, bool hover)> paint)
        : mWidth(width), mHeight(height), mName(std::move(name)), mPaint(std::move(paint))
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mName);
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, mHeight},
                {mWidth > 0.0f ? mWidth : el::full_extent, mHeight > 0.0f ? mHeight : el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);

        if (mPaint)
        {
            mPaint(ctx, mHover);
        }
    }

    [[nodiscard]] bool Hovered() const
    {
        return mHover;
    }

  private:
    float mWidth, mHeight;
    std::string mName;
    std::function<void(const el::context&, bool)> mPaint;
};

enum class PillLook
{
    Outline, // .t3k-btn--outline: a ring of the accent, the primary action
    Glass,   // .t3k-btn--glass: frosted, on the hero's picture
    Solid,   // .t3k-btn--solid: filled with the accent
    Ghost    // .t3k-btn--ghost: an edge only
};

/// .t3k-btn: a pill of 12 px bold text, at least `minWidth` wide.
class PillButton final : public Pressable
{
  public:
    PillButton(const Theme& theme, std::string label, PillLook look, bool onPicture, float minWidth = 108.0f)
        : mTheme(theme), mLabel(std::move(label)), mLook(look), mOnPicture(onPicture), mMinWidth(minWidth)
    {
    }

    static el::font_descr LabelFont()
    {
        return Font(Weight::SemiBold).size(12.0f);
    }

    [[nodiscard]] float Width() const
    {
        return std::max(mMinWidth, MeasureTextWidth(mLabel, LabelFont()) + 40.0f);
    }

    PillButton& Disabled(bool disabled)
    {
        mEnabled = !disabled;
        return *this;
    }

    PillButton& Label(std::string label)
    {
        mLabel = std::move(label);
        return *this;
    }

    [[nodiscard]] bool Hovered() const
    {
        return mHover;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mLabel);
        return info;
    }

    [[nodiscard]] std::string TooltipText() const override
    {
        return mTooltip;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float h = metrics::Hit(34.0f, 40.0f);
        return {{Width(), h}, {Width(), h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = metrics::Face(ctx.bounds, ctx.bounds.width(), 34.0f).inset(0.75f, 0.75f);
        const float radius = b.height() * 0.5f;
        const auto ink = mOnPicture ? HeroInk() : mTheme.Text();
        el::color fill = el::rgba(0, 0, 0, 0), line = el::rgba(0, 0, 0, 0), text = ink;
        float lineWidth = 1.0f;

        switch (mLook)
        {
        case PillLook::Outline:
            fill = mOnPicture ? HeroShade().opacity(0.62f) : mTheme.Card().opacity(0.9f);
            fill = mHover && mEnabled ? mTheme.Accent().opacity(0.18f) : fill;
            line = mTheme.Accent();
            lineWidth = 1.5f;
            break;
        case PillLook::Glass:
            fill = HeroInk().opacity(mHover && mEnabled ? 0.26f : 0.16f);
            line = HeroInk().opacity(0.35f);
            text = HeroInk();
            break;
        case PillLook::Solid:
            fill = mTheme.Accent();
            line = mTheme.Accent();
            text = mTheme.OnAccent();
            break;
        case PillLook::Ghost:
            fill = mHover && mEnabled ? mTheme.Elevated() : el::rgba(0, 0, 0, 0);
            line = mHover && mEnabled ? mTheme.Accent().opacity(0.6f) : mTheme.TextMuted().opacity(0.6f);
            break;
        }

        auto group = cnv.new_group(mEnabled ? 1.0f : 0.5f);
        cnv.fill_style(fill);
        cnv.fill_round_rect(b, radius);
        cnv.stroke_style(line);
        cnv.line_width(lineWidth);
        cnv.stroke_round_rect(b, radius);
        FillText(cnv, Ellipsize(cnv, mLabel, LabelFont(), b.width() - 20.0f), LabelFont(), text,
                 b.move(0.0f, mDown ? 1.0f : 0.0f), HAlign::Centre);
    }

  private:
    const Theme& mTheme;
    std::string mLabel;
    PillLook mLook;
    bool mOnPicture;
    float mMinWidth;
};

/// .t3k-text-btn and .t3k-creator-link: text that is a button, underlined under the pointer, as
/// wide as its text.
class TextLink final : public Pressable
{
  public:
    TextLink(const Theme& theme, std::string label, float size, el::color colour, Weight weight = Weight::SemiBold)
        : mTheme(theme), mLabel(std::move(label)), mSize(size), mColour(colour), mWeight(weight)
    {
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, Font(mWeight).size(mSize)) + 2.0f;
    }

    TextLink& MaxWidth(float width)
    {
        mMax = width;
        return *this;
    }

    TextLink& Disabled(bool disabled)
    {
        mEnabled = !disabled;
        return *this;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mLabel);
        return info;
    }

    [[nodiscard]] std::string TooltipText() const override
    {
        return mTooltip;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float w = mMax > 0.0f ? std::min(mMax, Width()) : Width();
        const float h = metrics::Hit(mSize + 8.0f, 32.0f);
        return {{w, h}, {w, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto font = Font(mWeight).size(mSize);
        const auto text = Ellipsize(cnv, mLabel, font, ctx.bounds.width());
        auto group = cnv.new_group(mEnabled ? 1.0f : 0.5f);
        FillText(cnv, text, font, mColour, ctx.bounds, HAlign::Left);

        if (mHover && mEnabled)
        {
            const float w = std::min(ctx.bounds.width(), MeasureTextWidth(text, font));
            const float y = cycfi::artist::center_point(ctx.bounds).y + mSize * 0.55f;
            cnv.fill_style(mColour);
            cnv.fill_rect(el::rect{ctx.bounds.left, y, ctx.bounds.left + w, y + 1.0f});
        }
    }

  private:
    const Theme& mTheme;
    std::string mLabel;
    float mSize;
    el::color mColour;
    Weight mWeight;
    float mMax = 0.0f;
};

/// A small pill (.t3k-chip, .t3k-fact): a tag or a gear that runs a search, or a fact.
class Chip final : public Pressable
{
  public:
    struct Look
    {
        el::color fill, line, text, hoverLine;
        float size = 11.0f;
        Weight weight = Weight::Regular;
    };

    Chip(std::string label, Look look) : mLabel(std::move(label)), mLook(look)
    {
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, Font(mLook.weight).size(mLook.size)) + 20.0f;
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

    [[nodiscard]] std::string TooltipText() const override
    {
        return mTooltip;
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
        cnv.fill_style(mLook.fill);
        cnv.fill_round_rect(b, b.height() * 0.5f);
        cnv.stroke_style(mHover && onClick ? mLook.hoverLine : mLook.line);
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, b.height() * 0.5f);
        FillText(cnv, mLabel, Font(mLook.weight).size(mLook.size), mLook.text, b, HAlign::Centre);
    }

  private:
    std::string mLabel;
    Look mLook;
};

/// Items of known widths laid out in rows that wrap at `width` (CSS flex-wrap).
inline Ptr Flow(const std::vector<std::pair<float, Ptr>>& items, float width, float gap, float rowHeight)
{
    std::vector<Ptr> rows, row;
    float x = 0.0f;

    for (const auto& [w, item] : items)
    {
        if (!row.empty() && x + gap + w > width)
        {
            row.push_back(Stretch());
            rows.push_back(FixedHeight(rowHeight, Row(row)));
            rows.push_back(VGap(gap));
            row.clear();
            x = 0.0f;
        }

        if (!row.empty())
        {
            row.push_back(HGap(gap));
            x += gap;
        }

        row.push_back(FixedWidth(std::min(w, width), item));
        x += w;
    }

    if (!row.empty())
    {
        row.push_back(Stretch());
        rows.push_back(FixedHeight(rowHeight, Row(row)));
    }

    return Col(rows);
}

/// A muted line of text (.t3k-page-muted, .t3k-message).
inline Ptr Muted(const Theme& theme, const std::string& text, float width, float size = 12.0f)
{
    auto p = std::make_shared<Paragraph>(theme, text, width, size);
    p->Colour(theme.TextMuted());
    return p;
}
} // namespace t3k
} // namespace nanoq::ui
