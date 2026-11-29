// Tones > Tone 3000 > Discover, as the web UI's tone3000Discover.ts with tone3000-discover.css and
// tone3000-discover-sections.css: this week's trending top 10 as a hero carousel with the hot list
// beside it (under it in a narrower window), "Something different" from one other kind of gear,
// and the most downloaded creators, who open Search kept to their tones.
//
// The three requests go out together, and an answer to all three is kept for the hour
// (uiclient/TonesBrowse.h), so coming back to Discover sends nothing until it goes stale.
//
// The carousel moves on every 8 seconds, held while the pointer is on it or the keyboard is in it,
// and not at all with reduced motion. Its clock is a feed on the progress bar along its foot
// (mLive), and the hero, the Import under it and the hot list are bound to the slide showing, so a
// slide changing redraws them without rebuilding the page.

#include "ui/shell/Shell.h"

#include "ui/input/SystemPreferences.h"
#include "ui/library/Tone3000Parts.h"

#include "uiclient/TonesBrowse.h"

#include <algorithm>
#include <chrono>
#include <cmath>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr double kSlideSeconds = 8.0;
constexpr float kChartRow = 38.0f; // .t3k-chart-row: a 28 px thumb, 4 px of padding, its edge
constexpr float kCreatorCard = 150.0f;
constexpr float kCreatorGap = 12.0f;
constexpr float kCreatorHeight = 156.0f; // the card, and the 2 px it rises under the pointer

const char* const kDown = "\xE2\x86\x93";  // ↓
const char* const kHeart = "\xE2\x99\xA5"; // ♥
const char* const kTick = "\xE2\x9C\x93";  // ✓

std::string TitleOf(const t3::Tone& tone)
{
    return tone.title.empty() ? std::string("Untitled tone") : tone.title;
}

const t3::Tone* SlideOf(const Tone3000DiscoverView& d)
{
    if (!d.data || d.data->trending.empty())
    {
        return nullptr;
    }

    const int last = static_cast<int>(d.data->trending.size()) - 1;
    return &d.data->trending[static_cast<std::size_t>(std::clamp(d.hero, 0, last))];
}

/// Shows slide `index` (wrapping round) and starts its 8 seconds again.
void SelectSlide(Tone3000DiscoverView& d, int index)
{
    if (!d.data || d.data->trending.empty())
    {
        return;
    }

    const int count = static_cast<int>(d.data->trending.size());
    d.hero = ((index % count) + count) % count;
    d.elapsed = 0.0;
}

/// The hero's measurements (.t3k-hero-body, and its narrower ones at 640 px).
struct HeroLayout
{
    bool narrow = false;
    float padX = 30.0f, padTop = 26.0f, padBottom = 44.0f;
    float rankSize = 64.0f, titleSize = 26.0f;
    float minHeight = 330.0f;

    static HeroLayout For(bool narrow)
    {
        return narrow ? HeroLayout{true, 18.0f, 18.0f, 40.0f, 44.0f, 20.0f, 300.0f} : HeroLayout{};
    }

    [[nodiscard]] float TitleLine() const
    {
        return std::round(titleSize * 1.15f);
    }

    [[nodiscard]] el::font_descr TitleFont() const
    {
        return Font(Weight::Title).size(titleSize);
    }

    /// The text's width in a hero `width` wide: at most 560 px, or 82%, less the padding.
    [[nodiscard]] float BodyWidth(float width) const
    {
        return (narrow ? width : std::min(560.0f, 0.82f * width)) - 2.0f * padX;
    }

    /// The slides share one cell, so the hero is as tall as the tallest one's text: the eyebrow
    /// and rank at the top, then the title over the creator, the contents, the counts and the
    /// buttons, which sit on the bottom.
    [[nodiscard]] float HeightFor(int titleLines) const
    {
        const float top = padTop + 14.0f + 6.0f + 4.0f + rankSize;
        const float stack = 20.0f + static_cast<float>(titleLines) * TitleLine() + 6.0f + 20.0f + 6.0f + 20.0f + 6.0f +
                            16.0f + 20.0f + 34.0f + padBottom;
        return std::max(minHeight, top + stack);
    }

    /// Where the buttons' row starts, from the top of a hero `height` tall.
    [[nodiscard]] float ActionsTop(float height) const
    {
        return height - padBottom - 34.0f;
    }
};

/// The hero: the slide showing, over its picture darkened from the left and along the foot, and
/// the dots that pick a slide. The creator's name opens their tones. Details and Import lie over
/// it as buttons of their own; Enter opens the slide's Details, and the arrow keys step.
class HeroView final : public Pressable
{
  public:
    struct Hooks
    {
        std::function<std::shared_ptr<artist::image>(const std::string&)> image;
        std::function<std::string(const t3::Tone&)> badge; // "In your library", "Partly imported", ""
        std::function<void(const t3::Tone&)> creator;
    };

    HeroView(const Theme& theme, std::weak_ptr<Tone3000DiscoverView> view, HeroLayout layout, float height, Hooks hooks)
        : mTheme(theme), mView(std::move(view)), mLayout(layout), mHeight(height), mHooks(std::move(hooks))
    {
    }

    [[nodiscard]] bool Hovered() const
    {
        return mHover;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = "Tone3000 hot list";

        if (const auto v = mView.lock())
        {
            if (const auto* tone = SlideOf(*v))
            {
                info.value = "#" + std::to_string(v->hero + 1) + " of " + std::to_string(v->data->trending.size()) +
                             ": " + TitleOf(*tone);
            }
        }

        info.help = "Left and Right step through the hot list; Enter opens the tone";
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{0.0f, mHeight}, {el::full_extent, mHeight}};
    }

    bool key(const el::context& ctx, el::key_info k) override
    {
        const bool step = (k.action == el::key_action::press || k.action == el::key_action::repeat) &&
                          (k.key == el::key_code::left || k.key == el::key_code::right) &&
                          (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super | el::mod_shift)) == 0;

        if (step)
        {
            if (const auto v = mView.lock())
            {
                SelectSlide(*v, v->hero + (k.key == el::key_code::right ? 1 : -1));
            }

            return true;
        }

        return Pressable::key(ctx, k);
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left)
        {
            return false;
        }

        const int region = RegionAt(ctx, btn.pos);

        if (btn.down)
        {
            mPressed = region;
            return true;
        }

        const bool fire = region == mPressed && region != kNone;
        mPressed = kNone;

        if (!fire)
        {
            return true;
        }

        const auto v = mView.lock();
        const auto* tone = v ? SlideOf(*v) : nullptr;

        if (!tone)
        {
            return true;
        }

        if (region == kCreator)
        {
            if (const auto creator = mHooks.creator)
            {
                creator(t3::Tone(*tone)); // it rebuilds the page this is on
            }
        }
        else
        {
            SelectSlide(*v, region);
        }

        return true;
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        Pressable::cursor(ctx, p, status);
        const int region = status == el::cursor_tracking::leaving ? kNone : RegionAt(ctx, p);

        if (region != mHoverRegion)
        {
            mHoverRegion = region;
            ctx.view.refresh(ctx);
        }

        return false;
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        mRegions.clear();
        const auto v = mView.lock();
        const auto* tone = v ? SlideOf(*v) : nullptr;

        if (!tone)
        {
            return;
        }

        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const auto shade = t3k::HeroShade();

        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(b, t3k::kRadius2xl);
            cnv.clip();
            cnv.fill_style(shade);
            cnv.fill_rect(b);
            const auto picture = mHooks.image ? mHooks.image(tone->imageUrl) : nullptr;

            if (picture)
            {
                DrawImageCovering(cnv, *picture, b);
            }
            else
            {
                // .t3k-hero-bg--empty: the accent's wash and the initials, large, at the right.
                artist::canvas::linear_gradient wash{b.top_left(), b.bottom_right()};
                wash.add_color_stop(0.0f, mTheme.Accent().opacity(0.4f));
                wash.add_color_stop(0.7f, mTheme.Accent().opacity(0.06f));
                cnv.fill_style(wash);
                cnv.fill_rect(b);
                const auto font = Font(Weight::Title).size(120.0f);
                FillText(cnv, Tone3000Initials(tone->title), font, t3k::HeroInk().opacity(0.14f),
                         el::rect{b.left, b.top, b.right - 0.08f * b.width(), b.bottom}, HAlign::Right);
            }

            // Darker at the left, where the text is, and along the foot for the dots.
            artist::canvas::linear_gradient across{b.top_left(), el::point{b.right, b.top}};
            across.add_color_stop(0.0f, shade);
            across.add_color_stop(0.42f, shade.opacity(shade.alpha * 0.72f));
            across.add_color_stop(0.78f, shade.opacity(0.0f));
            across.add_color_stop(1.0f, shade.opacity(0.0f));
            cnv.fill_style(across);
            cnv.fill_rect(b);
            artist::canvas::linear_gradient up{b.bottom_left(), b.top_left()};
            up.add_color_stop(0.0f, shade.opacity(shade.alpha * 0.8f));
            up.add_color_stop(0.38f, shade.opacity(0.0f));
            up.add_color_stop(1.0f, shade.opacity(0.0f));
            cnv.fill_style(up);
            cnv.fill_rect(b);
        }

        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), t3k::kRadius2xl);

        const auto& L = mLayout;
        const auto ink = t3k::HeroInk(), dim = t3k::HeroInkDim();
        const float x = b.left + L.padX;
        const float w = std::max(40.0f, L.BodyWidth(b.width()));
        const float right = x + w;

        // The eyebrow and the rank.
        float y = b.top + L.padTop;
        FillTrackedText(cnv, Upper("On the Tone3000 hot list"), Font(Weight::Title).size(10.0f), mTheme.Accent(),
                        el::rect{x, y, right, y + 14.0f}, HAlign::Left, 0.14f);
        y += 14.0f + 6.0f + 4.0f;
        FillText(cnv, "#" + std::to_string(v->hero + 1), Font(Weight::Title).size(L.rankSize), ink,
                 el::rect{x, y, right, y + L.rankSize}, HAlign::Left);

        // The rest sits on the bottom, from the counts up.
        const float statsTop = b.top + L.ActionsTop(b.height()) - 20.0f - 16.0f;
        const float metaTop = statsTop - 6.0f - 20.0f;
        const float byTop = metaTop - 6.0f - 20.0f;
        const float titleBottom = byTop - 6.0f;

        const auto lines = WrapLines(cnv, TitleOf(*tone), L.TitleFont(), w, 2);
        float ty = titleBottom - static_cast<float>(lines.size()) * L.TitleLine();

        for (const auto& line : lines)
        {
            FillText(cnv, line, L.TitleFont(), ink, el::rect{x, ty, right, ty + L.TitleLine()}, HAlign::Left);
            ty += L.TitleLine();
        }

        // "by" and the creator, who opens their tones.
        const auto label = Tone3000CreatorLabel(*tone);
        t3k::DrawAvatar(cnv, mTheme, el::rect{x, byTop, x + 20.0f, byTop + 20.0f},
                        mHooks.image ? mHooks.image(tone->creatorAvatarUrl) : nullptr, label);
        const auto byFont = Font(Weight::Regular).size(13.0f), nameFont = Font(Weight::SemiBold).size(13.0f);
        float bx = x + 26.0f;
        const float byWidth = MeasureTextWidth("by", byFont);
        FillText(cnv, "by", byFont, dim, el::rect{bx, byTop, bx + byWidth + 1.0f, byTop + 20.0f}, HAlign::Left);
        bx += byWidth + 6.0f;
        const auto tick = Font(Weight::Title).size(12.0f);
        const float tickWidth = tone->creatorVerified ? MeasureTextWidth(kTick, tick) + 4.0f : 0.0f;
        const auto name = Ellipsize(cnv, label, nameFont, std::max(20.0f, right - bx - tickWidth));
        const float nameWidth = MeasureTextWidth(name, nameFont);
        const el::rect nameBox{bx, byTop, bx + nameWidth, byTop + 20.0f};
        FillText(cnv, name, nameFont, ink, el::rect{bx, byTop, bx + nameWidth + 1.0f, byTop + 20.0f}, HAlign::Left);

        if (!Tone3000CreatorUsername(*tone).empty())
        {
            mRegions.push_back({kCreator, Local(b, nameBox)});

            if (mHoverRegion == kCreator)
            {
                cnv.fill_style(ink);
                cnv.fill_rect(el::rect{bx, byTop + 17.0f, bx + nameWidth, byTop + 18.0f});
            }
        }

        if (tone->creatorVerified)
        {
            FillText(cnv, kTick, tick, ink, el::rect{nameBox.right + 4.0f, byTop, right, byTop + 20.0f}, HAlign::Left);
        }

        // What it holds and its gear, and the badge when the library has some of it.
        const auto metaFont = Font(Weight::Regular).size(11.0f);
        const auto badge = mHooks.badge ? mHooks.badge(*tone) : std::string();
        const auto badgeFont = Font(Weight::Title).size(10.0f);
        const float badgeWidth = badge.empty() ? 0.0f : MeasureTextWidth(badge, badgeFont) + 16.0f;
        const auto meta =
            Ellipsize(cnv, DescribeTone3000Contents(*tone) + " \xC2\xB7 " + DescribeTone3000Gear(tone->gear), metaFont,
                      std::max(20.0f, w - (badge.empty() ? 0.0f : badgeWidth + 8.0f)));
        const float metaWidth = MeasureTextWidth(meta, metaFont);
        FillText(cnv, meta, metaFont, dim, el::rect{x, metaTop, x + metaWidth + 1.0f, metaTop + 20.0f}, HAlign::Left);

        if (!badge.empty())
        {
            const float left = x + metaWidth + 8.0f;
            const el::rect pill{left, metaTop + 2.0f, left + badgeWidth, metaTop + 18.0f};
            cnv.fill_style(mTheme.Success().opacity(0.26f));
            cnv.fill_round_rect(pill, 8.0f);
            cnv.stroke_style(mTheme.Success().opacity(0.6f));
            cnv.stroke_round_rect(pill.inset(0.5f, 0.5f), 8.0f);
            FillText(cnv, badge, badgeFont, ink, pill, HAlign::Centre);
        }

        // ↓ downloads and ♥ favourites, the numbers bold.
        const auto statFont = Font(Weight::Regular).size(12.0f), strongFont = Font(Weight::Title).size(12.0f);
        float sx = x;

        for (const auto& [mark, number, word] :
             {std::tuple{std::string(kDown), t3k::Count(tone->downloads), std::string(" downloads")},
              std::tuple{std::string(kHeart), t3k::Count(tone->favorites), std::string(" favourites")}})
        {
            const auto lead = mark + " ";
            const float lw = MeasureTextWidth(lead, statFont), nw = MeasureTextWidth(number, strongFont),
                        ww = MeasureTextWidth(word, statFont);

            if (sx + lw + nw + ww > b.right - 12.0f)
            {
                break;
            }

            FillText(cnv, lead, statFont, dim, el::rect{sx, statsTop, sx + lw + 1.0f, statsTop + 16.0f}, HAlign::Left);
            FillText(cnv, number, strongFont, ink, el::rect{sx + lw, statsTop, sx + lw + nw + 1.0f, statsTop + 16.0f},
                     HAlign::Left);
            FillText(cnv, word, statFont, dim,
                     el::rect{sx + lw + nw, statsTop, sx + lw + nw + ww + 1.0f, statsTop + 16.0f}, HAlign::Left);
            sx += lw + nw + ww + 16.0f;
        }

        // The dots, the slide showing a longer one.
        const int count = static_cast<int>(v->data->trending.size());
        const float dotsWidth = static_cast<float>(count - 1) * (8.0f + 6.0f) + 24.0f;
        float dx = b.right - 22.0f - dotsWidth;
        const float dy = b.bottom - 18.0f - 8.0f;

        for (int i = 0; i < count; ++i)
        {
            const float dw = i == v->hero ? 24.0f : 8.0f;
            const el::rect dot{dx, dy, dx + dw, dy + 8.0f};
            cnv.fill_style(i == v->hero ? ink : ink.opacity(mHoverRegion == i ? 0.7f : 0.42f));
            cnv.fill_round_rect(dot, 4.0f);
            mRegions.push_back({i, Local(b, dot.inset(-3.0f, -6.0f))});
            dx += dw + 6.0f;
        }
    }

  private:
    static constexpr int kNone = -1;
    static constexpr int kCreator = -2;

    static el::rect Local(const el::rect& bounds, const el::rect& r)
    {
        return r.move(-bounds.left, -bounds.top);
    }

    int RegionAt(const el::context& ctx, el::point p) const
    {
        const el::point at{p.x - ctx.bounds.left, p.y - ctx.bounds.top};

        for (const auto& [region, r] : mRegions)
        {
            if (r.includes(at))
            {
                return region;
            }
        }

        return kNone;
    }

    const Theme& mTheme;
    std::weak_ptr<Tone3000DiscoverView> mView;
    HeroLayout mLayout;
    float mHeight;
    Hooks mHooks;
    std::vector<std::pair<int, el::rect>> mRegions; // where the dots and the creator are, in its bounds
    int mHoverRegion = kNone, mPressed = kNone;
};

/// The carousel's clock along the hero's foot (.t3k-hero-progress): how much of the slide's 8
/// seconds has run.
class HeroProgress final : public el::element, public Drawn
{
  public:
    explicit HeroProgress(const Theme& theme) : mTheme(theme)
    {
    }

    /// True when it moved far enough to redraw.
    bool Set(float fraction)
    {
        fraction = std::clamp(fraction, 0.0f, 1.0f);

        if (std::abs(fraction - mFraction) < 0.002f && (fraction > 0.0f || mFraction == 0.0f))
        {
            return false;
        }

        mFraction = fraction;
        return true;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{0.0f, 3.0f}, {el::full_extent, 3.0f}};
    }

    el::element* hit_test(const el::context&, el::point, bool, bool) override
    {
        return nullptr;
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        auto state = cnv.new_state();
        // Kept inside the hero's rounded corners.
        cnv.begin_path();
        cnv.add_round_rect(el::rect{b.left, b.bottom - 2.0f * t3k::kRadius2xl, b.right, b.bottom}, t3k::kRadius2xl);
        cnv.clip();
        cnv.fill_style(t3k::HeroInk().opacity(0.1f));
        cnv.fill_rect(b);
        cnv.fill_style(mTheme.Accent());
        cnv.fill_rect(el::rect{b.left, b.top, b.left + b.width() * mFraction, b.bottom});
    }

  private:
    const Theme& mTheme;
    float mFraction = 0.0f;
};

/// A card's face drawn behind what lies on it (.t3k-chart, .t3k-suggest, a skeleton).
Ptr CardBackground(const Theme& theme, bool suggestion = false)
{
    return std::make_shared<t3k::Painted>(0.0f, 0.0f, [&theme, suggestion](const el::context& ctx) {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        cnv.fill_style(theme.Card());
        cnv.fill_round_rect(b, t3k::kRadius2xl);

        if (suggestion)
        {
            artist::canvas::linear_gradient wash{b.top_left(), el::point{b.right, b.top + b.height() * 0.18f}};
            wash.add_color_stop(0.0f, theme.Accent().opacity(0.3f));
            wash.add_color_stop(0.55f, theme.Accent().opacity(0.1f));
            wash.add_color_stop(1.0f, theme.Accent().opacity(0.0f));
            cnv.fill_style(wash);
            cnv.fill_round_rect(b, t3k::kRadius2xl);
        }

        cnv.stroke_style(suggestion ? theme.Accent().opacity(0.4f) : theme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, t3k::kRadius2xl);
    });
}

/// A line of text at a fixed height.
Ptr Line(const Theme& theme, const std::string& text, float size, Weight weight, el::color colour, float height)
{
    auto t = std::make_shared<Text>(theme, text, size, weight);
    t->Colour(colour);
    return FixedHeight(height, t);
}
} // namespace

int Shell::Tone3000HotListRank(const std::string& toneId) const
{
    if (!mT3 || !mT3->discover.data)
    {
        return 0;
    }

    const auto& trending = mT3->discover.data->trending;

    for (std::size_t i = 0; i < trending.size(); ++i)
    {
        if (trending[i].id == toneId)
        {
            return static_cast<int>(i) + 1;
        }
    }

    return 0;
}

void Shell::LoadTone3000Discover(bool refresh)
{
    if (!mT3)
    {
        return;
    }

    auto& b = *mT3;
    auto& d = b.discover;
    auto& service = mSession.Tones();
    const auto now = std::chrono::system_clock::now();
    d.started = true;
    ++b.version;

    // The hour's answer first: nothing goes to Tone3000 for it.
    if (!refresh && d.cached && Tone3000ResultsCache::IsFresh(d.cached->fetchedAt, now))
    {
        d.loading = false;
        d.waitingForKey = false;
        d.failure.clear();

        if (!d.data || d.data->fetchedAt != d.cached->fetchedAt)
        {
            d.data = d.cached;
            d.hero = 0;
            d.suggestion = 0;
            d.elapsed = 0.0;
        }

        Mark(kPage);
        return;
    }

    const int sequence = ++d.sequence;
    d.failure.clear();

    if (service.Tone3000NeedsKey())
    {
        d.waitingForKey = true;
        d.loading = false;
        d.data.reset();
        Mark(kPage);
        return;
    }

    d.waitingForKey = false;
    d.loading = true;
    Mark(kPage);

    // The three answers, each nullopt until it comes (or for good, when it fails); the last in
    // shows them.
    struct Pending
    {
        Tone3000DiscoverAnswers answers;
        std::string trendingError;
        int left = 3;
    };

    auto pending = std::make_shared<Pending>();
    const auto gear = PickTone3000SuggestionGear(now);
    auto finish = [this, alive = std::weak_ptr<bool>(mAlive), state = std::weak_ptr(mT3), sequence, pending, gear] {
        if (--pending->left > 0)
        {
            return;
        }

        const auto browse = state.lock();

        if (!alive.lock() || !browse || browse->discover.sequence != sequence)
        {
            return;
        }

        auto& view = browse->discover;
        const auto& answers = pending->answers;
        view.loading = false;
        ++browse->version;

        if (!answers.trending && !answers.creators && !answers.suggestions)
        {
            // What was shown stays; with nothing shown, why.
            if (!view.data)
            {
                view.failure = "Tone3000 could not be reached (" + pending->trendingError + ").";
            }
        }
        else
        {
            auto next = guitarfx::uiclient::BuildTone3000Discover(answers, gear, std::chrono::system_clock::now());

            // A partial answer is shown but not kept, so the next look asks again for what failed.
            if (answers.Complete())
            {
                view.cached = next;
            }

            view.data = std::move(next);
            view.hero = 0;
            view.suggestion = 0;
            view.elapsed = 0.0;
        }

        Mark(kPage);
        mSession.View().refresh();
    };

    service.Tone3000Trending({}, [pending, finish](const t3::Page<t3::Tone>& page, const std::string& error) {
        if (error.empty())
        {
            pending->answers.trending = page.items;
        }
        else
        {
            pending->trendingError = error;
        }

        finish();
    });
    service.Tone3000Users([pending, finish](const std::vector<t3::User>& users, const std::string& error) {
        if (error.empty())
        {
            pending->answers.creators = users;
        }

        finish();
    });
    service.Tone3000Trending(gear, [pending, finish](const t3::Page<t3::Tone>& page, const std::string& error) {
        if (error.empty())
        {
            pending->answers.suggestions = page.items;
        }

        finish();
    });
}

Ptr Shell::BuildTone3000Discover(float width)
{
    auto& b = *mT3;
    auto& d = b.discover;
    const std::shared_ptr<Tone3000DiscoverView> viewShared(mT3, &mT3->discover);
    const std::weak_ptr<Tone3000DiscoverView> view = viewShared;
    // The web UI's breakpoints are the window's: the hot list beside the hero above 980 px, and
    // the phone layout at 640.
    const bool sideBySide = ViewSize().x > 980.0f;
    const bool narrow = ViewSize().x <= 640.0f;
    const auto image = [this](const std::string& url) { return RemoteImage(url); };

    const auto retryLink = [this] {
        auto retry = std::make_shared<t3k::TextLink>(mTheme, "Retry", 12.0f, mTheme.Accent());
        retry->onClick = [this] { LoadTone3000Discover(true); };
        return retry;
    };

    // .t3k-message: a line, and Retry after it where it fits (under it where it does not).
    const auto message = [this, width, retryLink](const std::string& text, bool retry, float padY) -> Ptr {
        const auto font = Font(Weight::Regular).size(12.0f);
        const float room = width - 16.0f;

        if (!retry)
        {
            auto p = std::make_shared<Paragraph>(mTheme, text, room, 12.0f);
            p->Colour(mTheme.TextSecondary());
            return Pad(8, padY, 8, padY, p);
        }

        auto link = retryLink();

        if (MeasureTextWidth(text, font) + 4.0f + link->Width() <= room)
        {
            auto t = std::make_shared<Text>(mTheme, text, 12.0f);
            t->Colour(mTheme.TextSecondary()).Fixed(true);
            return Pad(8, padY, 8, padY,
                       FixedHeight(20, Row({Middle(t), HGap(4), FixedWidth(link->Width(), Middle(link)), Stretch()})));
        }

        auto p = std::make_shared<Paragraph>(mTheme, text, room, 12.0f);
        p->Colour(mTheme.TextSecondary());
        return Pad(8, padY, 8, padY,
                   Col({p, VGap(4), FixedHeight(20, Row({FixedWidth(link->Width(), Middle(link)), Stretch()}))}));
    };

    // It keeps its place across a rebuild, and comes back to it from a tone page.
    const auto scrolled = [&d](Ptr content) {
        auto scroller = KeptVScroll(Pad(0, 2, 14, 8, std::move(content)), d.scroll);

        if (const auto port = d.scroll.lock(); port && d.scrollTo)
        {
            port->valign(*d.scrollTo);
            d.scrollTo.reset();
        }

        return scroller;
    };

    // Before there is anything to show: why, or the skeleton.
    if (!d.data)
    {
        if (d.waitingForKey)
        {
            return scrolled(message(
                "Add a Tone3000 API key in Settings, or turn on the Soundshed Tone Search API, to discover tones.",
                false, 32.0f));
        }

        if (!d.failure.empty())
        {
            return scrolled(message(d.failure, true, 32.0f));
        }

        const auto heroBox = Over(Col({FixedHeight(56, Pad(16, 18, 16, 0,
                                                           Line(mTheme, "Discovering\xE2\x80\xA6", 12.0f,
                                                                Weight::Regular, mTheme.TextSecondary(), 20.0f))),
                                       std::make_shared<el::element>()}),
                                  CardBackground(mTheme));
        const float heroHeight = HeroLayout::For(narrow).minHeight;
        Ptr top =
            sideBySide
                ? FixedHeight(heroHeight,
                              Row({heroBox, HGap(14),
                                   FixedWidth(std::max(250.0f, (width - 14.0f) / 2.85f), CardBackground(mTheme))}))
                : Col({FixedHeight(heroHeight, heroBox), VGap(14), FixedHeight(130, CardBackground(mTheme))});
        return scrolled(Col({top, VGap(16), FixedHeight(130, CardBackground(mTheme, true))}));
    }

    const auto& data = *d.data;
    const auto badgeFor = [this](const t3::Tone& tone) -> std::string {
        const auto status = Tone3000ToneImportStatus(mState, tone);
        return status.kind == Tone3000ImportStatus::Kind::Imported  ? "In your library"
               : status.kind == Tone3000ImportStatus::Kind::Partial ? "Partly imported"
                                                                    : "";
    };
    // The cards' Import, as the search results' (and "Importing 2/5..." while it runs).
    const auto importLabel = [this, badgeFor](const t3::Tone& tone) -> std::string {
        if (const auto it = mT3->importing.find(tone.id); it != mT3->importing.end())
        {
            return it->second.second == 0 ? std::string("Importing...")
                                          : "Importing " + std::to_string(it->second.first) + "/" +
                                                std::to_string(it->second.second) + "...";
        }

        return badgeFor(tone).empty() ? "Import" : "Re-import";
    };
    const auto browseCreator = [this](const t3::Tone& tone) {
        const auto username = Tone3000CreatorUsername(tone);

        if (!username.empty())
        {
            BrowseTone3000Creator(username, Tone3000CreatorLabel(tone));
        }
    };

    std::vector<Ptr> sections;

    // ── The hero and the hot list ──
    const auto layout = HeroLayout::For(narrow);
    const float chartWidth = sideBySide ? std::max(250.0f, (width - 14.0f) / 2.85f) : width;
    const float heroWidth = sideBySide ? width - 14.0f - chartWidth : width;
    const int chartColumns = sideBySide || narrow ? 1 : 2;

    if (data.trending.empty())
    {
        sections.push_back(
            Over(Col({message("Trending tones could not be loaded.", true, 18.0f), std::make_shared<el::element>()}),
                 CardBackground(mTheme)));
    }
    else
    {
        int titleLines = 1;

        for (const auto& tone : data.trending)
        {
            if (MeasureTextWidth(TitleOf(tone), layout.TitleFont()) > layout.BodyWidth(heroWidth))
            {
                titleLines = 2;
            }
        }

        const auto chartRows = static_cast<int>((data.trending.size() + chartColumns - 1) / chartColumns);
        const float chartHeight =
            14.0f + 40.0f + static_cast<float>(chartRows) * (kChartRow + 1.0f) - 1.0f + 23.0f + 10.0f;
        float heroHeight = layout.HeightFor(titleLines);
        heroHeight = sideBySide ? std::max(heroHeight, chartHeight) : heroHeight;

        HeroView::Hooks hooks;
        hooks.image = image;
        hooks.badge = badgeFor;
        hooks.creator = browseCreator;
        auto hero = std::make_shared<HeroView>(mTheme, view, layout, heroHeight, hooks);
        hero->onClick = [this, view] {
            const auto v = view.lock();

            if (const auto* tone = v ? SlideOf(*v) : nullptr)
            {
                OpenTone3000TonePage(t3::Tone(*tone));
            }
        };
        mLive.Bind(hero, [view] { return view.lock() ? view.lock()->hero : -1; }, [](HeroView&, int) {});

        // Details and Import (.t3k-hero-actions), for the slide showing.
        auto details = std::make_shared<t3k::PillButton>(mTheme, "Details", t3k::PillLook::Outline, true);
        details->onClick = hero->onClick;
        auto import = std::make_shared<t3k::PillButton>(mTheme, "Import", t3k::PillLook::Glass, true);
        import->onClick = [this, view] {
            const auto v = view.lock();

            if (const auto* tone = v ? SlideOf(*v) : nullptr)
            {
                ImportTone3000Tone(t3::Tone(*tone));
            }
        };
        mLive.Bind(
            import, [view] { return view.lock() ? view.lock()->hero : -1; },
            [this, view, importLabel](t3k::PillButton& button, int) {
                const auto v = view.lock();

                if (const auto* tone = v ? SlideOf(*v) : nullptr)
                {
                    button.Label(importLabel(*tone)).Disabled(mT3->importing.count(tone->id) > 0);
                    button.AccessName(importLabel(*tone) + " " + TitleOf(*tone));
                }
            });

        auto progress = std::make_shared<HeroProgress>(mTheme);
        mLive.Feed(progress, [view, heroWeak = std::weak_ptr(hero), detailsWeak = std::weak_ptr(details),
                              importWeak = std::weak_ptr(import), still = ReducedMotion()](HeroProgress& bar) {
            const auto v = view.lock();

            if (!v || !v->data || v->data->trending.size() < 2)
            {
                return bar.Set(0.0f);
            }

            const double now = UiSession::Now();
            const double dt = v->lastTick < 0.0 ? 0.0 : std::clamp(now - v->lastTick, 0.0, 0.25);
            v->lastTick = now;

            if (still)
            {
                return bar.Set(0.0f);
            }

            // Held while the pointer is on the hero or its buttons, or the keyboard is in it.
            const auto h = heroWeak.lock();
            const auto details = detailsWeak.lock();
            const auto import = importWeak.lock();
            const bool keyboard =
                Focusable::FocusVisible() &&
                ((h && h->HasFocus()) || (details && details->HasFocus()) || (import && import->HasFocus()));
            const bool held =
                keyboard || (h && h->Hovered()) || (details && details->Hovered()) || (import && import->Hovered());

            if (!held)
            {
                v->elapsed += dt;
            }

            if (v->elapsed >= kSlideSeconds)
            {
                SelectSlide(*v, v->hero + 1);
            }

            return bar.Set(static_cast<float>(v->elapsed / kSlideSeconds));
        });

        const float actionsTop = layout.ActionsTop(heroHeight);
        auto actions = Col({FixedHeight(actionsTop, std::make_shared<NoHit>()),
                            FixedHeight(34, Row({HGap(layout.padX), FixedWidth(details->Width(), details), HGap(10),
                                                 FixedWidth(import->Width(), import), std::make_shared<NoHit>()})),
                            FixedHeight(heroHeight - actionsTop - 34.0f - 3.0f, std::make_shared<NoHit>()),
                            FixedHeight(3, progress)});
        Ptr heroElement = FixedHeight(heroHeight, Over(actions, hero));

        // The hot list (.t3k-chart): a row per tone, the slide showing marked; a row shows its slide.
        std::vector<Ptr> rows;

        for (int r = 0; r < chartRows; ++r)
        {
            std::vector<Ptr> cells;

            for (int c = 0; c < chartColumns; ++c)
            {
                const auto index = static_cast<std::size_t>(r * chartColumns + c);

                if (c > 0)
                {
                    cells.push_back(HGap(8));
                }

                if (index >= data.trending.size())
                {
                    cells.push_back(std::make_shared<el::element>());
                    continue;
                }

                const auto& tone = data.trending[index];
                const int i = static_cast<int>(index);
                auto row = std::make_shared<t3k::PaintedButton>(
                    0.0f, kChartRow, "#" + std::to_string(i + 1) + " " + TitleOf(tone),
                    [this, view, i, tone](const el::context& ctx, bool hover) {
                        auto& cnv = ctx.canvas;
                        const auto v = view.lock();
                        const bool active = v && v->hero == i;
                        const auto r = ctx.bounds.inset(0.5f, 0.5f);

                        if (active)
                        {
                            cnv.fill_style(mTheme.Accent().opacity(0.16f));
                            cnv.fill_round_rect(r, 6.0f);
                            cnv.stroke_style(mTheme.Accent().opacity(0.55f));
                            cnv.line_width(1.0f);
                            cnv.stroke_round_rect(r, 6.0f);
                        }
                        else if (hover)
                        {
                            cnv.fill_style(mTheme.Elevated());
                            cnv.fill_round_rect(r, 6.0f);
                        }

                        const float cy = cycfi::artist::center_point(ctx.bounds).y;
                        float x = ctx.bounds.left + 7.0f;
                        FillText(cnv, std::to_string(i + 1), Font(Weight::Title).size(16.0f),
                                 active ? mTheme.Accent() : mTheme.TextSecondary(),
                                 el::rect{x, cy - 12.0f, x + 22.0f, cy + 12.0f}, HAlign::Centre);
                        x += 30.0f;
                        t3k::DrawPicture(cnv, mTheme, el::rect{x, cy - 14.0f, x + 28.0f, cy + 14.0f}, 4.0f,
                                         RemoteImage(tone.imageUrl), Tone3000Initials(tone.title), 9.0f);
                        x += 36.0f;
                        const auto countFont = Font(Weight::Regular).size(10.0f);
                        const auto count =
                            std::string(kDown) + " " + FormatCompactCount(std::max<std::int64_t>(0, tone.downloads));
                        const float countWidth = MeasureTextWidth(count, countFont);
                        const float right = ctx.bounds.right - 7.0f;
                        FillText(cnv, count, countFont, active ? mTheme.Accent() : mTheme.TextSecondary(),
                                 el::rect{right - countWidth - 1.0f, cy - 8.0f, right, cy + 8.0f}, HAlign::Right);
                        const float textRight = right - countWidth - 8.0f;
                        const auto titleFont = Font(Weight::SemiBold).size(12.0f);
                        const auto creatorFont = Font(Weight::Regular).size(10.0f);
                        FillText(cnv, Ellipsize(cnv, TitleOf(tone), titleFont, textRight - x), titleFont, mTheme.Text(),
                                 el::rect{x, cy - 14.0f, textRight, cy + 1.0f}, HAlign::Left);
                        FillText(cnv, Ellipsize(cnv, Tone3000CreatorLabel(tone), creatorFont, textRight - x),
                                 creatorFont, mTheme.TextMuted(), el::rect{x, cy + 1.0f, textRight, cy + 14.0f},
                                 HAlign::Left);
                    });
                row->Tooltip(t3k::Count(tone.downloads) + " downloads");
                row->onClick = [view, i] {
                    if (const auto v = view.lock())
                    {
                        SelectSlide(*v, i);
                    }
                };
                mLive.Bind(
                    row, [view] { return view.lock() ? view.lock()->hero : -1; }, [](t3k::PaintedButton&, int) {});
                cells.push_back(row);
            }

            if (r > 0)
            {
                rows.push_back(VGap(1));
            }

            rows.push_back(FixedHeight(kChartRow, Row(cells)));
        }

        auto more =
            std::make_shared<t3k::TextLink>(mTheme, "Popular in each category \xE2\x86\x92", 11.0f, mTheme.Accent());
        more->onClick = [this] { BrowseTone3000Trending(); };
        auto chartBody =
            Pad(10, 14, 10, 10,
                Col({Pad(6, 0, 6, 8,
                         Col({Line(mTheme, "Popular Captures", 15.0f, Weight::Title, mTheme.Text(), 19.0f),
                              Line(mTheme, "The most downloaded captures right now", 11.0f, Weight::Regular,
                                   mTheme.TextMuted(), 13.0f)})),
                     Col(rows), std::make_shared<el::element>(),
                     FixedHeight(23, Pad(6, 6, 0, 0, Row({FixedWidth(more->Width(), more), Stretch()})))}));
        Ptr chart = Over(chartBody, CardBackground(mTheme));

        if (sideBySide)
        {
            sections.push_back(FixedHeight(heroHeight, Row({heroElement, HGap(14), FixedWidth(chartWidth, chart)})));
        }
        else
        {
            sections.push_back(heroElement);
            sections.push_back(VGap(14));
            sections.push_back(FixedHeight(chartHeight, chart));
        }
    }

    // ── Something different (.t3k-suggest) ──
    const auto suggestions = OrderTone3000Suggestions(
        data.suggestions,
        [this](const t3::Tone& tone) {
            return Tone3000ToneImportStatus(mState, tone).kind != Tone3000ImportStatus::Kind::None;
        },
        data.trending);

    if (!suggestions.empty())
    {
        const auto& tone = suggestions[static_cast<std::size_t>(d.suggestion) % suggestions.size()];
        const bool inLibrary = Tone3000ToneImportStatus(mState, tone).kind != Tone3000ImportStatus::Kind::None;
        const float artWidth = narrow ? 88.0f : 180.0f;
        const float artHeight = narrow ? 88.0f : 108.0f;
        auto art = std::make_shared<t3k::Painted>(artWidth, artHeight, [this, tone](const el::context& ctx) {
            t3k::DrawPicture(ctx.canvas, mTheme, ctx.bounds, 8.0f, RemoteImage(tone.imageUrl),
                             Tone3000Initials(tone.title), 28.0f);
        });

        auto details = std::make_shared<t3k::PillButton>(mTheme, "Details", t3k::PillLook::Outline, false, 150.0f);
        details->onClick = [this, tone] { OpenTone3000TonePage(tone); };
        auto another =
            std::make_shared<t3k::PillButton>(mTheme, "\xE2\x86\xBB Another idea", t3k::PillLook::Ghost, false, 150.0f);
        another->Disabled(suggestions.size() < 2);
        another->onClick = [this] {
            if (mT3)
            {
                ++mT3->discover.suggestion;
                ++mT3->version;
                Mark(kPage);
            }
        };

        // The body: its eyebrow, title, "by <creator> · gear · contents" and a note.
        const float actionsWidth = narrow ? 0.0f : 150.0f + 18.0f;
        const float bodyWidth = width - 14.0f - (narrow ? 12.0f : 22.0f) - artWidth - 18.0f - actionsWidth;
        const auto titleFont = Font(Weight::Title).size(20.0f);
        const int titleLines = MeasureTextWidth(TitleOf(tone), titleFont) > bodyWidth ? 2 : 1;
        auto eyebrow = std::make_shared<t3k::Painted>(
            0.0f, 14.0f, [this, plural = DescribeTone3000GearPlural(data.suggestionGear)](const el::context& ctx) {
                FillTrackedText(ctx.canvas,
                                Ellipsize(ctx.canvas, Upper("Something different \xC2\xB7 popular " + plural),
                                          Font(Weight::Title).size(10.0f), ctx.bounds.width()),
                                Font(Weight::Title).size(10.0f), mTheme.Accent(), ctx.bounds, HAlign::Left, 0.14f);
            });
        auto title = std::make_shared<t3k::Painted>(
            0.0f, static_cast<float>(titleLines) * 24.0f, [this, tone, titleFont](const el::context& ctx) {
                float y = ctx.bounds.top;

                for (const auto& line : WrapLines(ctx.canvas, TitleOf(tone), titleFont, ctx.bounds.width(), 2))
                {
                    FillText(ctx.canvas, line, titleFont, mTheme.Text(),
                             el::rect{ctx.bounds.left, y, ctx.bounds.right, y + 24.0f}, HAlign::Left);
                    y += 24.0f;
                }
            });
        auto by = std::make_shared<Text>(mTheme, "by ", 12.0f);
        by->Colour(mTheme.TextSecondary()).Fixed(true);
        auto creator = std::make_shared<t3k::TextLink>(mTheme, Tone3000CreatorLabel(tone), 12.0f, mTheme.Text());
        creator->MaxWidth(std::max(40.0f, bodyWidth * 0.5f));
        creator->Disabled(Tone3000CreatorUsername(tone).empty());
        creator->onClick = [browseCreator, tone] { browseCreator(tone); };
        auto rest = std::make_shared<Text>(
            mTheme, " \xC2\xB7 " + DescribeTone3000Gear(tone.gear) + " \xC2\xB7 " + DescribeTone3000Contents(tone),
            12.0f);
        rest->Colour(mTheme.TextSecondary());
        const auto loved = tone.favorites > 0 ? std::string(kHeart) + " " + t3k::Count(tone.favorites) + " favourites"
                                              : std::string("Fresh on Tone3000");
        auto body = Col(
            {FixedHeight(14, eyebrow), VGap(5), FixedHeight(static_cast<float>(titleLines) * 24.0f, title), VGap(5),
             FixedHeight(
                 18, Row({Middle(by),
                          FixedWidth(std::min(creator->Width(), std::max(40.0f, bodyWidth * 0.5f)), Middle(creator)),
                          Middle(rest)})),
             VGap(5),
             Line(mTheme, loved + " \xC2\xB7 " + (inLibrary ? "you have this one" : "new to your library"), 11.0f,
                  Weight::Regular, mTheme.TextMuted(), 14.0f)});
        const float bodyHeight = 14.0f + 5.0f + static_cast<float>(titleLines) * 24.0f + 5.0f + 18.0f + 5.0f + 14.0f;
        Ptr card;

        if (narrow)
        {
            const float top = std::max(artHeight, bodyHeight);
            const float half = (width - 24.0f - 8.0f) * 0.5f;
            const float height = 12.0f + top + 18.0f + 34.0f + 12.0f;
            card = FixedHeight(
                height,
                Over(Pad(12, 12, 12, 12,
                         Col({FixedHeight(top, Row({FixedWidth(artWidth, Middle(art)), HGap(18), Middle(body)})),
                              VGap(18),
                              FixedHeight(34, Row({FixedWidth(half, details), HGap(8), FixedWidth(half, another)}))})),
                     CardBackground(mTheme, true)));
        }
        else
        {
            const float height = std::max(130.0f, std::max(artHeight, std::max(bodyHeight, 76.0f)) + 28.0f);
            card =
                FixedHeight(height, Over(Pad(14, 14, 22, 14,
                                             Row({FixedWidth(artWidth, Middle(art)), HGap(18), Middle(body), HGap(18),
                                                  FixedWidth(150, Middle(Col({FixedHeight(34, details), VGap(8),
                                                                              FixedHeight(34, another)})))})),
                                         CardBackground(mTheme, true)));
        }

        sections.push_back(VGap(16));
        sections.push_back(card);
    }

    // ── Creators (.t3k-creators) ──
    {
        std::vector<t3::User> creators;

        for (const auto& user : data.creators)
        {
            if (!user.username.empty())
            {
                creators.push_back(user);
            }
        }

        const float contentWidth = creators.empty() ? 0.0f
                                                    : static_cast<float>(creators.size()) * kCreatorCard +
                                                          static_cast<float>(creators.size() - 1) * kCreatorGap;
        std::vector<Ptr> head;
        auto sub = std::make_shared<Paragraph>(
            mTheme, "Who is behind the most downloaded captures on Tone3000. Choose one to see everything they share.",
            width - (creators.empty() ? 0.0f : 78.0f), 11.0f);
        sub->Colour(mTheme.TextMuted());
        head.push_back(Col({Line(mTheme, "Creators", 15.0f, Weight::Title, mTheme.Text(), 19.0f), VGap(2), sub}));

        // ‹ › (.t3k-round-btn) scroll the strip by most of its width.
        const auto scrollBy = [this, view, contentWidth, width](float direction) {
            const auto v = view.lock();
            const auto strip = v ? v->creators.lock() : nullptr;
            const float range = contentWidth - width;

            if (!strip || range <= 0.0f)
            {
                return;
            }

            const double step = std::max(160.0f, width * 0.8f) / range;
            strip->halign(std::clamp(strip->halign() + direction * step, 0.0, 1.0));
            mSession.View().refresh();
        };

        if (!creators.empty())
        {
            std::vector<Ptr> buttons;

            for (const auto& [glyph, direction, name] : {std::tuple{"\xE2\x80\xB9", -1.0f, "Scroll creators left"},
                                                         std::tuple{"\xE2\x80\xBA", 1.0f, "Scroll creators right"}})
            {
                auto button = std::make_shared<t3k::PaintedButton>(
                    30.0f, 30.0f, name, [this, text = std::string(glyph)](const el::context& ctx, bool hover) {
                        auto& cnv = ctx.canvas;
                        const auto r = ctx.bounds.inset(0.5f, 0.5f);
                        cnv.fill_style(hover ? mTheme.Elevated() : mTheme.Card());
                        cnv.fill_round_rect(r, r.height() * 0.5f);
                        cnv.stroke_style(hover ? mTheme.Accent().opacity(0.6f) : mTheme.Border());
                        cnv.line_width(1.0f);
                        cnv.stroke_round_rect(r, r.height() * 0.5f);
                        FillText(cnv, text, Font(Weight::Regular).size(18.0f), mTheme.Text(), r.move(0.0f, -1.0f),
                                 HAlign::Centre);
                    });
                button->onClick = [scrollBy, direction] { scrollBy(direction); };

                if (!buttons.empty())
                {
                    buttons.push_back(HGap(6));
                }

                buttons.push_back(FixedWidth(30, button));
            }

            head.push_back(HGap(12));
            head.push_back(FixedWidth(66, Col({std::make_shared<el::element>(), FixedHeight(30, Row(buttons))})));
        }

        sections.push_back(VGap(16));
        sections.push_back(Row(head));
        sections.push_back(VGap(10));

        if (creators.empty())
        {
            sections.push_back(
                message(data.creatorsFailed ? "Creators could not be loaded." : "No creators to show.", true, 18.0f));
        }
        else
        {
            std::vector<Ptr> cards;

            for (const auto& user : creators)
            {
                const auto label = Tone3000CreatorLabel(user);
                auto card = std::make_shared<t3k::PaintedButton>(
                    kCreatorCard, kCreatorHeight, label, [this, user, label](const el::context& ctx, bool hover) {
                        auto& cnv = ctx.canvas;
                        // It rises 2 px under the pointer (.t3k-creator:hover).
                        const auto r = el::rect{ctx.bounds.left, ctx.bounds.top + (hover ? 0.0f : 2.0f),
                                                ctx.bounds.right, ctx.bounds.bottom - (hover ? 2.0f : 0.0f)}
                                           .inset(0.5f, 0.5f);
                        cnv.fill_style(mTheme.Card());
                        cnv.fill_round_rect(r, t3k::kRadius2xl);
                        cnv.stroke_style(hover ? mTheme.Accent() : mTheme.Border());
                        cnv.line_width(1.0f);
                        cnv.stroke_round_rect(r, t3k::kRadius2xl);

                        const float cx = cycfi::artist::center_point(r).x;
                        float y = r.top + 16.0f;
                        const el::rect avatar{cx - 32.0f, y, cx + 32.0f, y + 64.0f};
                        cnv.stroke_style(mTheme.Accent().opacity(0.45f));
                        cnv.stroke_round_rect(avatar.inset(-2.5f, -2.5f), 34.5f);
                        t3k::DrawAvatar(cnv, mTheme, avatar, RemoteImage(user.avatarUrl), label);
                        y += 64.0f + 8.0f + 3.0f;

                        const auto nameFont = Font(Weight::Title).size(12.0f);
                        const auto tick = std::string(user.verified ? " " : "") + (user.verified ? kTick : "");
                        const float tickWidth = user.verified ? MeasureTextWidth(tick, nameFont) : 0.0f;
                        const auto name = Ellipsize(cnv, label, nameFont, r.width() - 20.0f - tickWidth);
                        const float nameWidth = MeasureTextWidth(name, nameFont);
                        const float nx = cx - (nameWidth + tickWidth) * 0.5f;
                        FillText(cnv, name, nameFont, mTheme.Text(), el::rect{nx, y, nx + nameWidth + 1.0f, y + 16.0f},
                                 HAlign::Left);

                        if (user.verified)
                        {
                            FillText(cnv, tick, nameFont, mTheme.Accent(),
                                     el::rect{nx + nameWidth, y, nx + nameWidth + tickWidth + 1.0f, y + 16.0f},
                                     HAlign::Left);
                        }

                        y += 16.0f + 3.0f;
                        const auto statFont = Font(Weight::Regular).size(10.0f);
                        const auto tones = t3k::Count(user.tonesCount) + (user.tonesCount == 1 ? " tone" : " tones");
                        FillText(cnv, tones, statFont, mTheme.TextMuted(), el::rect{r.left, y, r.right, y + 13.0f},
                                 HAlign::Centre);
                        y += 13.0f + 3.0f;
                        FillText(cnv, std::string(kDown) + " " + FormatCompactCount(user.downloads), statFont,
                                 mTheme.TextMuted(), el::rect{r.left, y, r.right, y + 13.0f}, HAlign::Centre);
                    });
                const auto bio = user.bio.substr(0, 200);
                card->Tooltip(bio.empty() ? "Tones by " + label : bio);
                card->onClick = [this, username = user.username, label] { BrowseTone3000Creator(username, label); };

                if (!cards.empty())
                {
                    cards.push_back(HGap(kCreatorGap));
                }

                cards.push_back(FixedWidth(kCreatorCard, card));
            }

            const auto old = d.creators.lock();
            auto strip = MakeScroller(Pad(0, 0, 0, 8, FixedWidth(contentWidth, Row(cards))), el::no_vscroll);
            strip->halign(old ? old->halign() : 0.0);
            d.creators = strip;
            sections.push_back(FixedHeight(kCreatorHeight + 8.0f, strip));
        }
    }

    Ptr content = Col(sections);

    // While Refresh fetches, what is shown stays, faded (.tone3000-discover.is-loading).
    if (d.loading)
    {
        content = Fade(0.72f, content);
    }

    return scrolled(content);
}
} // namespace nanoq::ui
