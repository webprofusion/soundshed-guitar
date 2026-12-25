// The Jam tab, as the web UI draws it (ui-components/panels/jam-panel.html, css/jam.css; at the
// compact size css/compact/panels.css): its sections along the top - Backing Tracks, Scales, the
// Riff Library and the Practice Tool - then the one open.
//
// Backing tracks are YouTube videos: the search is the shared ToneService's, with the engine's
// bundled key, and the results, the one cached search and the favourites are kept in the web UI's
// own settings (core/src/uiclient/Jam.h), so a favourite starred in either product shows in both.
// A track plays in YouTube's embedded player, which is web content: a web view of its own beside
// the results (nanoq/src/WebView.h), playing on while other pages are shown, with a bar over them
// to bring it back or stop it; where there is no web view (not Windows, or no WebView2 Runtime) it
// plays in the browser. Scales is the Scale Guide, drawn natively (ScaleGuidePage.cpp). The
// Practice Tool is PracticeToolPage.cpp's.

#include "ui/library/ModelsIrsWidgets.h"
#include "ui/performance/RiffEditHelpers.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"

#include "Log.h"
#include "Paths.h"
#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cmath>

namespace nanoq::ui
{
namespace jam = guitarfx::uiclient::jam;
using guitarfx::uiclient::Feature;
using guitarfx::uiclient::IsFeatureEnabled;

/// Where a web view goes: an empty dark area the layout keeps for it. It notes where it was last
/// drawn, which is where the native view is put; Elements' drawing is under that view.
class WebViewSlot final : public el::element
{
  public:
    WebViewSlot(const Theme& theme, float width, float height, std::string text)
        : mTheme(theme), mWidth(width), mHeight(height), mText(std::move(text))
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        if (mWidth <= 0.0f)
        {
            return {{60.0f, mHeight}, {el::full_extent, mHeight > 0.0f ? mHeight : el::full_extent}};
        }

        return {{mWidth, mHeight}, {mWidth, mHeight}};
    }

    void draw(const el::context& ctx) override
    {
        mBounds = ctx.bounds;
        mDrawn = true;
        auto& cnv = ctx.canvas;
        cnv.fill_style(el::rgba(0, 0, 0, 255));
        cnv.fill_round_rect(ctx.bounds, 6.0f);
        FillText(cnv, mText, Font(Weight::Regular).size(11.0f), mTheme.TextMuted(), ctx.bounds, HAlign::Centre);
    }

    /// Where it was drawn, in the view's coordinates; nothing before its first draw.
    [[nodiscard]] std::optional<el::rect> Bounds() const
    {
        return mDrawn ? std::optional<el::rect>(mBounds) : std::nullopt;
    }

  private:
    const Theme& mTheme;
    float mWidth, mHeight;
    std::string mText;
    el::rect mBounds;
    bool mDrawn = false;
};

namespace
{
constexpr float kCardGap = 10.0f;
constexpr float kPlayerGap = 12.0f;
constexpr float kBarHeight = 40.0f;
constexpr float kBarAboveFooter = 40.0f;
constexpr float kCardMin = 220.0f; // .jam-results: minmax(220px, 1fr)

/// One backing track as a card (.jam-result-card): the thumbnail with a play mark over it, the
/// title and channel, and the favourite heart. With focus Enter plays it and F favourites it.
class VideoCard final : public el::element, public Focusable, public TapTarget
{
  public:
    VideoCard(const Theme& theme, Icons& icons, jam::Video video, bool favorite,
              std::function<std::shared_ptr<artist::image>(const std::string&)> image, float width)
        : mTheme(theme), mIcons(icons), mVideo(std::move(video)), mFavorite(favorite), mImage(std::move(image)),
          mWidth(width)
    {
    }

    std::function<void()> onPlay, onFavorite;

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info;
        info.role = AccessRole::ListItem;
        info.name = NameOr(mVideo.title);
        info.value = mVideo.channelTitle + (mFavorite ? ", favourite" : "");
        return info;
    }

    bool Activate(const el::rect&) override
    {
        if (!onPlay)
        {
            return false;
        }

        const auto play = onPlay;
        play();
        return true;
    }

    bool wants_focus() const override
    {
        return FocusWanted(onPlay != nullptr);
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
        if (onFavorite && k.action == el::key_action::press && k.key == el::key_code::f &&
            (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) == 0)
        {
            const auto star = onFavorite;
            star();
            return true;
        }

        return IsPressKey(k) && Activate(ctx.bounds);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, Height()}, {mWidth, Height()}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        constexpr float kRadius = 10.0f;
        const auto art = ArtRect(b);

        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(b, kRadius);
            cnv.clip();
            cnv.fill_style(mTheme.DarkOr(el::rgba(26, 26, 33, 255), mTheme.Card()));
            cnv.fill_rect(b);
            cnv.fill_style(el::rgba(0, 0, 0, 255));
            cnv.fill_rect(art);

            if (const auto picture = mImage ? mImage(mVideo.thumbnailUrl) : nullptr)
            {
                DrawImageCovering(cnv, *picture, art);
            }

            if (mHoverArt)
            {
                cnv.fill_style(el::rgba(0, 0, 0, 70));
                cnv.fill_rect(art);
            }
        }
        cnv.stroke_style(mTheme.DarkOr(mHover ? el::rgba(255, 255, 255, 40) : el::rgba(255, 255, 255, 18),
                                       mHover ? mTheme.BorderStrong() : mTheme.Border()));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, kRadius);

        // The play mark, in a dark disc.
        const el::point c{art.left + art.width() * 0.5f, art.top + art.height() * 0.5f};
        cnv.fill_style(el::rgba(0, 0, 0, mHoverArt ? 200 : 150));
        cnv.add_circle(artist::circle(c, 18.0f));
        cnv.fill();
        cnv.fill_style(el::rgba(255, 255, 255, 235));
        cnv.move_to(c.x - 5.0f, c.y - 8.0f);
        cnv.line_to(c.x + 9.0f, c.y);
        cnv.line_to(c.x - 5.0f, c.y + 8.0f);
        cnv.close_path();
        cnv.fill();

        // The title (two lines at most), the channel, and the heart at the right.
        const auto star = StarRect(b);
        const float x = b.left + 10.0f, w = star.left - 6.0f - x;
        float y = art.bottom + 8.0f;
        const auto titleFont = Font(Weight::SemiBold).size(11.5f);

        for (const auto& line : WrapLines(cnv, mVideo.title, titleFont, w, 2))
        {
            FillText(cnv, line, titleFont, mTheme.Ink(), el::rect{x, y, x + w, y + 15.0f}, HAlign::Left);
            y += 15.0f;
        }

        const auto chipFont = Font(Weight::Medium).size(9.5f);
        const auto channel = Ellipsize(cnv, mVideo.channelTitle, chipFont, w - 12.0f);
        const float cw = el::measure_text(cnv, channel, chipFont).x + 12.0f;
        const el::rect chip{x, b.bottom - 24.0f, x + cw, b.bottom - 8.0f};
        cnv.fill_style(mTheme.DarkOr(el::rgba(255, 255, 255, 18), mTheme.Panel()));
        cnv.fill_round_rect(chip, 8.0f);
        FillText(cnv, channel, chipFont, mTheme.TextSecondary(), chip, HAlign::Centre);

        cnv.fill_style(mHoverStar ? mTheme.Text().opacity(0.08f) : el::rgba(0, 0, 0, 0));
        cnv.fill_round_rect(star, 6.0f);
        mIcons.Draw(cnv, mFavorite ? "ui-heart-filled" : "ui-heart", star.inset(7.0f, 7.0f),
                    mFavorite ? mTheme.PresetFavorite() : mTheme.TextSecondary());
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left)
        {
            return false;
        }

        if (!btn.down)
        {
            const auto b = ctx.bounds.inset(0.5f, 0.5f);

            if (StarRect(b).includes(btn.pos))
            {
                if (onFavorite)
                {
                    onFavorite();
                }
            }
            else if (ArtRect(b).includes(btn.pos) && onPlay)
            {
                onPlay();
            }
        }

        return true;
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        const bool inside = status != el::cursor_tracking::leaving;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        const bool art = inside && ArtRect(b).includes(p);
        const bool star = inside && StarRect(b).includes(p);

        if (inside != mHover || art != mHoverArt || star != mHoverStar)
        {
            mHover = inside;
            mHoverArt = art;
            mHoverStar = star;
            ctx.view.refresh(ctx);
        }

        return false;
    }

    bool wants_control() const override
    {
        return true;
    }

  private:
    [[nodiscard]] float Height() const
    {
        return mWidth * 9.0f / 16.0f + 70.0f;
    }

    [[nodiscard]] el::rect ArtRect(const el::rect& b) const
    {
        return el::rect{b.left, b.top, b.right, b.top + b.width() * 9.0f / 16.0f};
    }

    [[nodiscard]] static el::rect StarRect(const el::rect& b)
    {
        return el::rect{b.right - 34.0f, b.bottom - 34.0f, b.right - 6.0f, b.bottom - 6.0f};
    }

    const Theme& mTheme;
    Icons& mIcons;
    jam::Video mVideo;
    bool mFavorite;
    std::function<std::shared_ptr<artist::image>(const std::string&)> mImage;
    float mWidth;
    bool mHover = false, mHoverArt = false, mHoverStar = false;
};

Ptr Message(const Theme& theme, const std::string& text, bool error = false)
{
    auto t = std::make_shared<Text>(theme, text, 12.0f);
    t->Colour(error ? el::rgba(232, 110, 110, 255) : theme.TextMuted()).Alignment(Text::Align::Centre);
    return FixedHeight(60, t);
}
} // namespace

bool Shell::JamShown() const
{
    return IsFeatureEnabled(mState, Feature::Jam) || IsFeatureEnabled(mState, Feature::RiffLibrary) ||
           IsFeatureEnabled(mState, Feature::PracticeTool);
}

std::vector<Shell::JamSection> Shell::JamSections() const
{
    // The web UI's order; each section follows its feature switch (Scales is always there).
    std::vector<JamSection> sections;

    if (IsFeatureEnabled(mState, Feature::Jam))
    {
        sections.push_back(JamSection::BackingTracks);
    }

    sections.push_back(JamSection::Scales);

    if (IsFeatureEnabled(mState, Feature::RiffLibrary))
    {
        sections.push_back(JamSection::Riffs);
    }

    if (IsFeatureEnabled(mState, Feature::PracticeTool))
    {
        sections.push_back(JamSection::Practice);
    }

    return sections;
}

std::string Shell::JamPageSignature() const
{
    const auto sections = JamSections();
    std::string s = std::string(mTheme.Name()) + "|" + std::to_string(static_cast<int>(mJamSection)) + "|" +
                    std::to_string(sections.size()) + "|" + std::to_string(static_cast<int>(ViewSize().x / 16.0f)) +
                    "x" + std::to_string(static_cast<int>(ViewSize().y / 16.0f)) +
                    (mJamWebViewUnavailable ? "|nw" : "");

    switch (mJamSection)
    {
    case JamSection::BackingTracks: {
        s += "|" + mJamQuery + (mJamLoading ? "|l" : "|") + mJamError + "|v" +
             (mJamVideo ? mJamVideo->videoId : std::string());
        const auto favorites = jam::Favorites(mState.appSettings);

        for (const auto& v : mJamResults.empty() ? favorites : mJamResults)
        {
            s += "|" + v.videoId + (jam::IsFavorite(favorites, v.videoId) ? "*" : "");
        }

        s += "|" + std::to_string(favorites.size());
        break;
    }
    case JamSection::Practice:
        s += "|" + PracticeToolSignature();
        break;
    case JamSection::Scales:
        s += "|" + ScaleGuideSignature();
        break;
    case JamSection::Riffs:
        s += "|" + RiffSectionSignature();
        break;
    }

    return s;
}

void Shell::RunJamSearch()
{
    const auto query = jam::NormalizeQuery(mJamQuery);

    if (query.empty())
    {
        // Back to the favourites, or the ready-made searches; nothing is asked of the service.
        ++mJamGeneration;
        mJamLoading = false;
        mJamError.clear();
        mJamResults.clear();
        Mark(kPage);
        return;
    }

    // The last search is kept: asked again, it answers without the network.
    if (const auto cached = jam::CachedSearch(mState.appSettings, mJamQuery))
    {
        ++mJamGeneration; // supersedes an answer still on its way
        mJamResults = cached->results;
        mJamLoading = false;
        mJamError = mJamResults.empty() ? Tr("jam.noMatchingBackingTracksFound") : "";
        Mark(kPage);
        return;
    }

    const auto key = jam::ApiKey(mState.appSettings);

    if (key.empty())
    {
        mJamError = Tr("jam.jamSearchIsUnavailableIn");
        mJamResults.clear();
        Mark(kPage);
        return;
    }

    const int generation = ++mJamGeneration;
    mJamLoading = true;
    mJamError.clear();
    Mark(kPage);
    const auto rawQuery = mJamQuery;
    mSession.Tones().SearchBackingTracks(
        query, key,
        [this, alive = std::weak_ptr<bool>(mAlive), generation, rawQuery](const std::vector<jam::Video>& videos,
                                                                          const std::string& error) {
            if (alive.expired() || generation != mJamGeneration)
            {
                return;
            }

            mJamLoading = false;

            if (!error.empty())
            {
                mJamResults.clear();
                mJamError = error;
            }
            else
            {
                mJamResults = videos;
                mJamError = videos.empty() ? Tr("jam.noMatchingBackingTracksFound") : "";
                mSession.Commands().SetSetting(jam::kSearchCacheSetting, jam::SearchCacheJson(rawQuery, videos));
            }

            Mark(kPage);
        });
}

void Shell::ToggleJamFavorite(const jam::Video& video)
{
    auto favorites = jam::ToggleFavorite(jam::Favorites(mState.appSettings), video);
    mSession.Commands().SetSetting(jam::kFavoritesSetting, jam::VideosJson(favorites));
    Mark(kPage);
}

nanoq::WebView* Shell::JamWebView()
{
    auto& view = mJamPlayerView;

    if (view && view->Failed())
    {
        view.reset();
        mJamWebViewUnavailable = true;
    }

    if (!view && !mJamWebViewUnavailable)
    {
        nanoq::WebView::Options options;
        // Beside the profile's other folders, so the player keeps its cookies (YouTube's consent).
        options.dataFolder = ProfileFolder() / "webview";
        options.allowNavigation = [](const std::string& url) { return jam::StaysInWebView(url); };
        options.openExternal = [this, alive = std::weak_ptr<bool>(mAlive)](const std::string& url) {
            if (alive.lock())
            {
                mSession.Commands().OpenUrl(url);
            }
        };
        view = nanoq::WebView::Create(static_cast<void*>(mSession.View().host()), std::move(options));

        if (!view)
        {
            mJamWebViewUnavailable = true;
        }
    }

    return view.get();
}

void Shell::PlayJamVideo(const jam::Video& video)
{
    auto* player = JamWebView();

    if (player == nullptr)
    {
        // No web view here: YouTube plays it in the browser.
        mSession.Commands().OpenUrl(jam::WatchUrl(video.videoId));
        return;
    }

    mJamVideo = video;
    player->Navigate(jam::EmbedUrl(video.videoId));
    Mark(kPage);
}

void Shell::CloseJamPlayer()
{
    mJamVideo.reset();
    // Gone, not hidden: a hidden player would play on.
    mJamPlayerView.reset();
    Mark(kPage);
}

Ptr Shell::BuildJamPlayer(float width, float besideWidth)
{
    // The web UI's floating player (.jam-floating-player), docked beside the results: the title
    // and channel over the video, with the favourite heart and close.
    const auto& video = *mJamVideo;
    auto title = std::make_shared<Text>(mTheme, video.title, 12.0f, Weight::SemiBold);
    title->Colour(mTheme.Ink());
    auto channel = std::make_shared<Text>(mTheme, video.channelTitle, 10.5f);
    channel->Colour(mTheme.TextSecondary());
    const bool favorite = jam::IsFavorite(jam::Favorites(mState.appSettings), video.videoId);
    auto star = std::make_shared<IconButton>(mTheme, mIcons, favorite ? "ui-heart-filled" : "ui-heart",
                                             IconButton::Look::Ghost);
    star->Size(30, 30).IconSize(15);

    if (favorite)
    {
        star->Ink(mTheme.PresetFavorite());
    }

    star->onClick = [this, video] { ToggleJamFavorite(video); };
    auto youtube = std::make_shared<IconButton>(mTheme, mIcons, "ui-share", IconButton::Look::Ghost);
    youtube->Size(30, 30).IconSize(13);
    youtube->onClick = [this, video] { mSession.Commands().OpenUrl(jam::WatchUrl(video.videoId)); };
    auto close = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
    close->Size(30, 30).Label("\xC3\x97", 16.0f);
    close->onClick = [this] { CloseJamPlayer(); };

    const float videoHeight = std::floor(width * 9.0f / 16.0f);
    auto slot = std::make_shared<WebViewSlot>(mTheme, width, videoHeight, Tr("jam.loadingThePlayer"));
    mJamPlayerSlot = slot;
    auto header =
        FixedHeight(36, Row({Col({FixedHeight(18, title), FixedHeight(16, channel)}), HGap(4), star, youtube, close}));

    // Over the results (a narrow stage): the video at the left, its title and buttons beside it.
    if (besideWidth > 0.0f)
    {
        return FixedHeight(videoHeight,
                           Row({FixedWidth(width, slot), HGap(12), FixedWidth(besideWidth, Col({header, Stretch()}))}));
    }

    return Col({header, VGap(6), FixedHeight(videoHeight, slot), Stretch()});
}

void Shell::SyncJamWebViews()
{
    // A native window sits over everything Elements draws: it shows only while its slot is on
    // screen with nothing (a dialog, a drop-down, a toast) opened over the page.
    const bool covered = mOverlay != nullptr || mDropdown != nullptr || mThemeFlyout != nullptr;
    const float scale = mSession.View().scale();
    const float dpi = nanoq::WebView::PixelScale(static_cast<void*>(mSession.View().host()));
    const auto place = [&](nanoq::WebView* web, const std::weak_ptr<WebViewSlot>& weak, bool wanted) {
        if (web == nullptr)
        {
            return;
        }

        const auto slot = weak.lock();
        const auto bounds = slot ? slot->Bounds() : std::nullopt;

        if (!wanted || covered || !bounds)
        {
            web->Show(false);
            return;
        }

        const float k = scale * dpi;
        const int x = static_cast<int>(std::lround(bounds->left * k));
        const int y = static_cast<int>(std::lround(bounds->top * k));
        web->Place(x, y, static_cast<int>(std::lround(bounds->right * k)) - x,
                   static_cast<int>(std::lround(bounds->bottom * k)) - y);
        web->Show(true);
    };
    const bool jam = mPage == Page::Jam;

    if (mJamPlayerView)
    {
        place(mJamPlayerView.get(), mJamPlayerSlot, jam && mJamVideo && mJamSection == JamSection::BackingTracks);
    }

    SyncPracticeTabWebView(covered, scale, dpi);

    // Whether the player is making sound, in the log: what tells a hidden player still plays.
    if (const bool audible = mJamPlayerView && mJamPlayerView->PlayingAudio(); audible != mJamPlayerAudible)
    {
        mJamPlayerAudible = audible;
        nanoq::Log(std::string(Tr("jam.jamPlayer")) + (audible ? "playing" : "silent") +
                   (mPage == Page::Jam ? "" : " (on another page)"));
    }

    // A view that could not start: the player goes to the browser from now on.
    if (mJamPlayerView && mJamPlayerView->Failed())
    {
        if (mJamVideo)
        {
            mSession.Commands().OpenUrl(jam::WatchUrl(mJamVideo->videoId));
        }

        mJamPlayerView.reset();
        mJamVideo.reset();
        mJamWebViewUnavailable = true;
        Mark(kPage);
    }
}

void Shell::SyncJamPlayerBar()
{
    // Away from the Jam tab, a bar over the page says what plays, with Show and Stop.
    const bool wanted = mJamVideo && mJamPlayerView && mPage != Page::Jam;
    const auto signature =
        wanted ? mJamVideo->videoId + "|" + mAppliedTheme + "|" + std::to_string(static_cast<int>(ViewSize().x / 40.0f))
               : std::string();

    if (signature == mJamPlayerBarShown)
    {
        return;
    }

    mJamPlayerBarShown = signature;

    if (std::exchange(mJamPlayerBar, nullptr))
    {
        ShowBar(mJamBarSlot, nullptr);
    }

    if (!wanted)
    {
        return;
    }

    auto icon = std::make_shared<IconButton>(mTheme, mIcons, "ui-jam", IconButton::Look::Ghost);
    icon->Size(24, 24).IconSize(14).Ink(mTheme.Accent());
    auto text = std::make_shared<Text>(mTheme, Tr("jam.backingTrack", {{"title", mJamVideo->title}}),
                                       metrics::kSmallText, Weight::Medium);
    auto show = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    show->Size(64, 28).Label(Tr("jam.show"), 10.5f);
    show->onClick = [this] {
        mJamSection = JamSection::BackingTracks; // where the player shows
        ShowPage(Page::Jam);
    };
    auto stop = std::make_shared<IconButton>(mTheme, mIcons, "ui-stop", IconButton::Look::Primary);
    stop->Size(70, 28).IconSize(12).Label(Tr("common.stop"), 10.5f);
    stop->onClick = [this] { CloseJamPlayer(); };

    const float width = std::min(520.0f, std::max(300.0f, ViewSize().x - 24.0f));
    auto content = PadXY(10, 6, Row({icon, HGap(6), text, HGap(8), show, HGap(6), stop}));
    auto face = Over(content, el::share(Surface(mTheme.Elevated(), mTheme.Accent().opacity(0.55f), 10.0f)));
    mJamPlayerBar = AvoidKeyboard(el::share(el::align_bottom(
        el::align_center(el::margin({0.0f, 0.0f, 0.0f, kBarAboveFooter},
                                    el::hold_any(FixedWidth(width, FixedHeight(kBarHeight, Expand(face)))))))));
    ShowBar(mJamBarSlot, mJamPlayerBar);
}

Ptr Shell::BuildJamStart(float width)
{
    // With no search and no favourites: ready-made searches to press. Nothing is searched for until the player
    // asks, as every player shares one daily allowance of searches.
    auto title = std::make_shared<Text>(mTheme, Tr("jam.whatDoYouWantToPlay"), 15.0f, Weight::SemiBold);
    title->Colour(mTheme.Ink()).Alignment(Text::Align::Centre);
    auto hint = std::make_shared<Text>(mTheme, Tr("jam.typeAnArtistSongKeyOr"), 12.0f);
    hint->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
    const float rowHeight = metrics::Hit(32.0f);
    std::vector<Ptr> rows{VGap(18), FixedHeight(24, title), FixedHeight(22, hint), VGap(10)}, row;
    float used = 0.0f;
    const auto endRow = [&] {
        row.insert(row.begin(), Stretch());
        row.push_back(Stretch());
        rows.push_back(FixedHeight(rowHeight, Row(std::exchange(row, {}))));
        rows.push_back(VGap(8));
        used = 0.0f;
    };

    for (const char* words : guitarfx::uiclient::shared::kJamStarterSearches)
    {
        const float w = MeasureTextWidth(words, Font(Weight::Medium).size(metrics::kSmallText)) + 28.0f;

        if (!row.empty() && used + w > std::min(width, 620.0f))
        {
            endRow();
        }

        auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
        button->Size(w, rowHeight).Label(words, metrics::kSmallText);
        button->onClick = [this, words] {
            mJamQuery = words;

            if (mJamSearchBox)
            {
                mJamSearchBox->set_text(mJamQuery);
            }

            RunJamSearch();
        };

        if (!row.empty())
        {
            row.push_back(HGap(8));
        }

        row.push_back(button);
        used += w + 8.0f;
    }

    endRow();
    return Col(std::move(rows));
}

Ptr Shell::BuildBackingTracks(float width)
{
    // A search field over one list: the answer to a search while there is one, and otherwise the
    // player's favourites, or ready-made searches until there are any. A search that found nothing
    // or failed leaves the favourites there (jam/panel.ts renderBackingTracks).
    std::vector<Ptr> body;

    if (IsFeatureEnabled(mState, Feature::Jam))
    {
        if (!mJamSearchBox)
        {
            auto [element, box] = el::input_box(Tr("jam.searchByArtistSongKey"), Font(Weight::Regular), 1.0f);
            mJamSearchBox = box;
            mJamSearchElement = el::share(std::move(element));
            mJamSearchBox->on_text = [this](std::string_view text) {
                mJamQuery = std::string(text);

                if (mJamQuery.empty())
                {
                    RunJamSearch(); // puts the favourites back
                }
            };
            mJamSearchBox->on_escape = [this] {
                mJamSearchBox->set_text("");
                mJamQuery.clear();
                RunJamSearch();
            };
            mJamSearchBox->on_enter = [this](std::string_view text) {
                mJamQuery = std::string(text);
                RunJamSearch();
                return true;
            };
            mJamSearchBox->set_text(mJamQuery);
        }

        auto go = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Accent);
        go->Size(80, 30)
            .Label(mJamLoading ? Tr("common.searching2") : Tr("common.search"), 11.0f)
            .Disabled(mJamLoading);
        go->onClick = [this] { RunJamSearch(); }; // the box keeps mJamQuery current
        body.push_back(FixedHeight(30, Row({mJamSearchElement, HGap(8), go})));
        body.push_back(VGap(10));
    }

    const auto favorites = jam::Favorites(mState.appSettings);
    const auto& list = mJamResults.empty() ? favorites : mJamResults;

    if (!IsFeatureEnabled(mState, Feature::Jam))
    {
        body.push_back(Message(mTheme, Tr("jam.backingTracksAreTurnedOff")));
    }
    else if (mJamLoading)
    {
        body.push_back(Message(mTheme, Tr("jam.searchingYoutubeForBackingTracks")));
    }
    else if (list.empty())
    {
        body.push_back(mJamError.empty() ? BuildJamStart(width) : Message(mTheme, mJamError, true));
    }
    else
    {
        if (mJamResults.empty())
        {
            if (!mJamError.empty())
            {
                body.push_back(Message(mTheme, mJamError, true));
            }

            auto heading = std::make_shared<Text>(mTheme, Tr("common.favourites"), 13.0f, Weight::SemiBold);
            heading->Colour(mTheme.Ink());
            body.push_back(FixedHeight(22, heading));
            body.push_back(VGap(6));
        }

        const int columns = std::max(1, static_cast<int>((width + kCardGap) / (kCardMin + kCardGap)));
        const float cardWidth = (width - static_cast<float>(columns - 1) * kCardGap) / static_cast<float>(columns);
        auto image = [this](const std::string& url) { return RemoteImage(url); };
        std::vector<Ptr> rows;

        for (std::size_t i = 0; i < list.size(); i += static_cast<std::size_t>(columns))
        {
            std::vector<Ptr> row;
            float height = 0.0f;

            for (std::size_t j = i; j < std::min(list.size(), i + static_cast<std::size_t>(columns)); ++j)
            {
                const auto video = list[j];
                auto card = std::make_shared<VideoCard>(mTheme, mIcons, video,
                                                        jam::IsFavorite(favorites, video.videoId), image, cardWidth);
                card->onPlay = [this, video] { PlayJamVideo(video); };
                card->onFavorite = [this, video] { ToggleJamFavorite(video); };
                height = cardWidth * 9.0f / 16.0f + 70.0f;

                if (!row.empty())
                {
                    row.push_back(HGap(kCardGap));
                }

                row.push_back(card);
            }

            row.push_back(Stretch());

            if (!rows.empty())
            {
                rows.push_back(VGap(kCardGap));
            }

            rows.push_back(FixedHeight(height, Row(row)));
        }

        body.push_back(Col(rows));
    }

    body.push_back(VGap(16));
    return Col(body);
}

Ptr Shell::BuildRiffSection()
{
    // The web's Riff Library section (jam-panel.html): header bar with New Riff / Import /
    // Refresh, search & filter pills, then the saved riffs as clean cards. Storage lives in
    // Settings -> General -> Library. Capture and the list's rows are RiffDialogs.cpp's.
    if (!mState.riffs.known)
    {
        mSession.Commands().GetRiffLibrary();
    }

    const float width = std::min(820.0f, StageWidth() - (mWide ? 245.0f : 0.0f) - 40.0f);

    // ── Header: title, count, and primary action buttons ──
    auto title = std::make_shared<Text>(mTheme, Tr("jam.riffLibrary"), 16.0f, Weight::SemiBold);
    title->Colour(mTheme.Ink()).Fixed(true);

    const std::size_t totalCount = mState.riffs.riffs.size();
    std::string countText;

    if (totalCount > 0)
    {
        const std::string q = riff_edit_detail::LowerText(riff_edit_detail::TrimText(mRiffQuery));
        const bool isFiltered = mRiffFilter != 0 || !q.empty() || !mRiffTags.empty();

        if (isFiltered)
        {
            std::size_t shownCount = 0;

            for (const auto& riff : mState.riffs.riffs)
            {
                if ((mRiffFilter == 1 && !riff.favorite) || (mRiffFilter == 2 && riff.used) ||
                    !riff_edit_detail::RiffHasAllTags(riff, mRiffTags))
                {
                    continue;
                }

                if (q.empty() || riff_edit_detail::LowerText(riff.title).find(q) != std::string::npos ||
                    riff_edit_detail::LowerText(riff.notes).find(q) != std::string::npos ||
                    std::any_of(riff.tags.begin(), riff.tags.end(),
                                [&q](const std::string& t) {
                                    return riff_edit_detail::LowerText(t).find(q) != std::string::npos;
                                }) ||
                    std::any_of(riff.categories.begin(), riff.categories.end(),
                                [&q](const std::string& c) {
                                    return riff_edit_detail::LowerText(c).find(q) != std::string::npos;
                                }) ||
                    (riff.PreferredTake() != nullptr &&
                     riff_edit_detail::LowerText(riff.PreferredTake()->presetName).find(q) != std::string::npos))
                {
                    ++shownCount;
                }
            }

            countText = Tr("common.of", {{"count", shownCount}, {"total", totalCount}});
        }
        else
        {
            countText = Tr("riffs.count", {{"count", totalCount}});
        }
    }

    auto count = std::make_shared<Text>(mTheme, countText, 11.5f);
    count->Colour(mTheme.TextMuted()).Fixed(true);

    auto capture = std::make_shared<IconButton>(mTheme, mIcons, "ui-record", IconButton::Look::Accent);
    capture->Size(108, 32).IconSize(14).Label(Tr("common.newRiff"), 11.5f);
    capture->onClick = [this] { OpenRiffCapture(false); };

    auto import = std::make_shared<IconButton>(mTheme, mIcons, "ui-folder", IconButton::Look::Boxed);
    import->Size(92, 32).IconSize(14).Label(Tr("common.import2"), 11.5f);
    import->onClick = [this] { ImportRiffAudio(); };

    auto refresh = std::make_shared<IconButton>(mTheme, mIcons, "ui-refresh", IconButton::Look::Boxed);
    refresh->Size(32, 32).IconSize(14);
    refresh->AccessName(Tr("jam.refreshLibrary"));
    refresh->onClick = [this] { mSession.Commands().GetRiffLibrary(); };

    auto header = FixedHeight(34, Row({Middle(title), HGap(10), Middle(count), Stretch(), Middle(capture), HGap(8),
                                       Middle(import), HGap(8), Middle(refresh)}));

    // ── Toolbar: search input + filter pills (All / Favourites / Unused) ──
    if (!mRiffSearchBox)
    {
        auto [element, box] = el::input_box(Tr("jam.searchRiffsTagsNotes"), Font(Weight::Regular), 1.0f);
        mRiffSearchBox = box;
        mRiffSearchField = el::share(std::move(element));
        mRiffSearchBox->on_text = [this](std::string_view text) {
            mRiffQuery = std::string(text);
            Mark(kPage);
        };
    }

    std::vector<Ptr> toolbarItems{
        Middle(FixedHeight(32, Rounded(mTheme.Tertiary(), 6.0f, mRiffSearchField))), HGap(8),
        Middle(ToolSelect(
            Tr("common.tags"), !mRiffTags.empty(), [this](el::rect anchor) { OpenRiffTagsPanel(anchor); },
            static_cast<int>(mRiffTags.size()))),
        HGap(8)};
    const char* filterLabels[] = {Tr("common.all"), Tr("common.favourites"), Tr("common.unused")};

    for (int i = 0; i < 3; ++i)
    {
        auto pill = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
        pill->Size(i == 0 ? 44.0f : (i == 1 ? 80.0f : 66.0f), 30.0f)
            .Label(filterLabels[i], 11.0f)
            .Lit(mRiffFilter == i);
        pill->onClick = [this, i] {
            if (mRiffFilter != i)
            {
                mRiffFilter = i;
                Mark(kPage);
            }
        };

        if (i > 0)
        {
            toolbarItems.push_back(HGap(4));
        }

        toolbarItems.push_back(Middle(pill));
    }

    const bool useRiffPreset = frame::BoolSetting(mState.appSettings, frame::kRiffUsePresetSetting, false);
    auto usePresetBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
    usePresetBtn->Size(108.0f, 30.0f).Label(Tr("jam.useRiffPreset"), 11.0f).Lit(useRiffPreset);
    usePresetBtn->AccessName(Tr("jam.switchToTheRiffsSaved"));
    usePresetBtn->onClick = [this, useRiffPreset] {
        mSession.Commands().SetSetting(frame::kRiffUsePresetSetting, !useRiffPreset);
        Mark(kPage);
    };
    toolbarItems.push_back(HGap(8));
    toolbarItems.push_back(Middle(usePresetBtn));

    auto toolbar = FixedHeight(34, Row(std::move(toolbarItems)));

    std::vector<Ptr> sections{header, VGap(10), toolbar};

    if (!mRiffTags.empty())
    {
        std::vector<Ptr> chips;

        for (const auto& tag : mRiffTags)
        {
            auto chip = std::make_shared<resource_browser::FilterChip>(mTheme, mIcons, "#" + tag, true);
            chip->onClick = [this, tag] {
                mRiffTags = riff_edit_detail::ToggleRiffTag(mRiffTags, tag);
                Mark(kPage);
            };
            chips.push_back(Middle(chip));
            chips.push_back(HGap(6));
        }

        auto clear = std::make_shared<resource_browser::FilterChip>(mTheme, mIcons, Tr("common.clearAll"), false);
        clear->onClick = [this] {
            mRiffTags.clear();
            Mark(kPage);
        };
        chips.push_back(Middle(clear));
        chips.push_back(Stretch());
        sections.push_back(VGap(6));
        sections.push_back(FixedHeight(metrics::Hit(24.0f, 36.0f) + 2.0f, HScroll(Row(std::move(chips)))));
    }

    auto hint = std::make_shared<Text>(mTheme, Tr("jam.tipStarFavouriteARiff"), 11.0f);
    hint->Colour(mTheme.TextMuted());

    sections.push_back(VGap(6));
    sections.push_back(FixedHeight(18, hint));
    sections.push_back(VGap(10));
    sections.push_back(BuildRiffRows());
    sections.push_back(VGap(16));

    return KeptVScroll(FixedWidth(width, Col(std::move(sections))), mJamScroll);
}

void Shell::OpenRiffTagsPanel(el::rect anchor)
{
    struct Panel
    {
        std::string query;
        SlotPtr list = MakeSlot();
        std::vector<std::pair<std::string, int>> tags;
    };

    auto panel = std::make_shared<Panel>();
    panel->tags = riff_edit_detail::CollectRiffTagCounts(mState.riffs);

    for (const auto& tag : mRiffTags)
    {
        const bool present = std::any_of(panel->tags.begin(), panel->tags.end(), [&tag](const auto& entry) {
            return riff_edit_detail::SameRiffTag(entry.first, tag);
        });

        if (!present)
        {
            panel->tags.emplace_back(tag, 0);
        }
    }

    std::sort(panel->tags.begin(), panel->tags.end(), [](const auto& a, const auto& b) {
        const auto la = riff_edit_detail::LowerText(a.first);
        const auto lb = riff_edit_detail::LowerText(b.first);
        return la != lb ? la < lb : a.first < b.first;
    });

    const auto fill = [this, panel] {
        std::vector<Ptr> rows;
        const auto needle = riff_edit_detail::LowerText(riff_edit_detail::TrimText(panel->query));

        for (const auto& [tag, count] : panel->tags)
        {
            if (!needle.empty() && riff_edit_detail::LowerText(tag).find(needle) == std::string::npos)
            {
                continue;
            }

            auto row = std::make_shared<resource_browser::TagPickRow>(mTheme, mIcons, tag, count);
            row->on = [this, tag] { return riff_edit_detail::HasRiffTag(mRiffTags, tag); };
            row->onClick = [this, tag] {
                mRiffTags = riff_edit_detail::ToggleRiffTag(mRiffTags, tag);
                Mark(kPage);
                mSession.View().refresh();
            };
            rows.push_back(row);
        }

        if (rows.empty())
        {
            auto none = std::make_shared<Text>(
                mTheme, panel->tags.empty() ? Tr("library.noTagsYet2") : Tr("library.noTagMatches"), 11.5f);
            none->Colour(mTheme.TextMuted());
            rows.push_back(Pad(10, 8, 10, 8, none));
        }

        Fill(*panel->list, VScroll(Col(std::move(rows))));
    };
    fill();

    auto [element, box] = el::input_box(Tr("library.findATag"), Font(Weight::Regular), 1.0f);
    box->on_text = [this, panel, fill](std::string_view typed) {
        panel->query = std::string(typed);
        fill();
        mSession.View().layout();
        mSession.View().refresh();
    };
    auto search = Over(PadXY(10, 0, Middle(el::share(std::move(element)))),
                       el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));
    const float rowHeight = metrics::Hit(28.0f, 40.0f);
    const float listHeight =
        std::clamp(static_cast<float>(std::max<std::size_t>(1, panel->tags.size())) * rowHeight, rowHeight, 260.0f);
    auto body = Pad(8, 8, 8, 8, Col({FixedHeight(30, search), VGap(6), FixedHeight(listHeight, panel->list)}));
    const float width = 250.0f;
    const float height = 8.0f + 30.0f + 6.0f + listHeight + 8.0f;
    CloseDropdown();
    mDropdown = KeyLayer(PlacePanel(body, anchor, width, height, false, [this] { CloseDropdown(); }));
    mSession.View().add(mDropdown);
}

Ptr Shell::BuildJamPage()
{
    const auto sections = JamSections();

    if (std::find(sections.begin(), sections.end(), mJamSection) == sections.end())
    {
        mJamSection = sections.front();
    }

    // The side list takes 245 px in the full layout.
    const float stageWidth = StageWidth() - (mWide ? 245.0f : 0.0f);
    const float contentWidth = stageWidth - 2.0f * 12.0f - 14.0f; // margins, scroll bar

    // ── The sections: the web UI's side list, chips along the top at the compact size ──
    SectionNav nav;
    const auto label = [](JamSection section) {
        switch (section)
        {
        case JamSection::BackingTracks:
            return Tr("jam.backingTracks");
        case JamSection::Scales:
            return Tr("common.scales");
        case JamSection::Riffs:
            return Tr("jam.riffLibrary");
        case JamSection::Practice:
            return Tr("common.practiceTool");
        }

        return "";
    };

    for (const auto section : sections)
    {
        nav.items.push_back({label(section), mJamSection == section, [this, section] {
                                 if (mJamSection == section)
                                 {
                                     return;
                                 }

                                 mJamSection = section;
                                 mJamScroll.reset(); // a section opens at its top
                                 Mark(kPage);
                             }});
    }

    if (mJamSection == JamSection::BackingTracks)
    {
        nav.help = Tr("jam.findABackingTrackPin");
    }

    Ptr content;

    switch (mJamSection)
    {
    case JamSection::BackingTracks:

        if (mJamVideo)
        {
            // The player beside the results, as wide as leaves two columns of cards when it can.
            const float playerWidth = std::floor(std::clamp(stageWidth * 0.42f, 280.0f, 460.0f));
            const float resultsWidth = contentWidth - playerWidth - kPlayerGap;

            if (resultsWidth < 300.0f)
            {
                // A narrow stage (640): beside the player the results are one squeezed column, so
                // the player sits over them, its video a third of the stage high, and they scroll
                // under it at the full width. Not in the scroll: the video is a native window,
                // which would ride up over the section tabs.
                const float videoWidth =
                    std::floor(std::min(contentWidth * 0.55f, StageHeight() * 0.36f * 16.0f / 9.0f));
                content = Col({Pad(12, 10, 14, 0, BuildJamPlayer(videoWidth, contentWidth - videoWidth - 12.0f)),
                               KeptVScroll(Pad(12, 10, 14, 0, BuildBackingTracks(contentWidth)), mJamScroll)});
            }
            else
            {
                content = Row({KeptVScroll(Pad(12, 10, 14, 0, BuildBackingTracks(resultsWidth)), mJamScroll),
                               FixedWidth(playerWidth + 12.0f, Pad(0, 10, 12, 0, BuildJamPlayer(playerWidth)))});
            }
        }
        else
        {
            content = KeptVScroll(Pad(12, 10, 14, 0, BuildBackingTracks(contentWidth)), mJamScroll);
        }

        break;
    case JamSection::Scales:
        content = KeptVScroll(Pad(12, 10, 14, 0, BuildScaleGuide(contentWidth)), mJamScroll);
        break;
    case JamSection::Riffs:
        content = Pad(12, 10, 14, 0, BuildRiffSection());
        break;
    case JamSection::Practice:
        content = KeptVScroll(Pad(12, 10, 14, 0, BuildPracticeTool(contentWidth)), mJamScroll);
        break;
    }

    return Over(WithSectionNav(std::move(nav), content), std::make_shared<StageBackdrop>(mTheme));
}

void Shell::SyncJam()
{
    if (mPractice)
    {
        mPractice->Tick(UiSession::Now());

        // The undo banner goes after ten seconds, as the web UI's.
        if (const auto& deleted = mPractice->DeletedLoop())
        {
            if (mPracticeDeletedAt <= 0.0 || deleted->id != mPracticeDeletedId)
            {
                mPracticeDeletedAt = UiSession::Now();
                mPracticeDeletedId = deleted->id;
            }
            else if (UiSession::Now() - mPracticeDeletedAt > 10.0)
            {
                mPractice->ForgetDeleted();
                mPracticeDeletedId.clear();
            }
        }
        else
        {
            mPracticeDeletedAt = 0.0;
            mPracticeDeletedId.clear();
        }
    }

    SyncJamWebViews();
    SyncJamPlayerBar();
    SyncScaleGuidePlayback();
    SyncScaleGuideListen();
}
} // namespace nanoq::ui
