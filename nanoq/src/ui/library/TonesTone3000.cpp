// Tones > Tone 3000, as the web UI's (tone3000Browser.ts, tones-tone3000.html, css/tones.css and
// the browser's parts of css/settings.css): community NAM models and IRs from Tone3000, through
// Soundshed's relay or the player's own key. Discover | Search | Favourites (favourites need the
// player's own key); a search, the sort and Search; the categories down the side (a row of chips
// at the compact size), or "Tones by <creator> ×" while Search is kept to one creator; the tones
// as cards with Details and Import; then how old the results are, Refresh, and the pages.
//
// The tab opens on Discover (TonesDiscover.cpp). Details, there or on a card, opens the tone's
// page (TonesTonePage.cpp) over the list; Back returns to it.
//
// Tone3000 is asked as little as the web UI asks it: a page of results is kept for an hour under
// the request that fetched it (uiclient/TonesBrowse.h), so a category, a page, the sort, the mode
// or coming back to the tab send nothing while that hour lasts. Search, Enter and Refresh fetch
// again. The tab's first request goes out only when it is first shown. Unlike the web UI the
// results are not kept across a restart.

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"

#include "ui/library/Tone3000AudioPanel.h"
#include "ui/library/Tone3000Parts.h"
#include "ui/library/ToneCard.h"

#include "ui/UiText.h"
#include "uiclient/TonesBrowse.h"

#include <algorithm>
#include <cmath>
#include <map>
#include <set>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr float kCardMin = 220.0f; // .tone3000-results: minmax(220px, 1fr)
constexpr float kCardGap = 10.0f;
constexpr float kHeroHeight = 128.0f; // one height for every picture (tones.css)
constexpr float kActionBar = 48.0f;

bool OwnKey(ToneService& service)
{
    return service.Tone3000SignedIn();
}

std::string ResourceTypeOf(const t3::Tone& tone)
{
    return t3k::ResourceTypeOf(tone);
}

std::string CreatorOf(const t3::Tone& tone)
{
    auto name = !tone.creatorUsername.empty() ? tone.creatorUsername : tone.creatorName;

    while (!name.empty() && name.front() == '@')
    {
        name.erase(name.begin());
    }

    return name.empty() ? std::string("community") : name;
}

/// One of the categories (.tone3000-category): small capitals in a bordered box, the open one
/// on the selected face with a stronger edge.
class CategoryButton final : public Pressable
{
  public:
    CategoryButton(const Theme& theme, std::string label, bool active, bool chip)
        : mTheme(theme), mLabel(Upper(std::move(label))), mActive(active), mChip(chip)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Tab;
        info.name = NameOr(mLabel);
        info.selected = mActive;
        return info;
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, LabelFont()) + mLabel.size() * 0.6f + 24.0f;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float h = metrics::Hit(28.0f, 36.0f);

        if (mChip)
        {
            return {{Width(), h}, {Width(), h}};
        }

        return {{80.0f, h}, {el::full_extent, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = metrics::Face(ctx.bounds, ctx.bounds.width(), 28.0f).inset(0.5f, 0.5f);
        cnv.fill_style(mActive ? mTheme.AccentTint() : (mHover ? mTheme.Elevated() : mTheme.Card()));
        cnv.fill_round_rect(b, 6.0f);
        cnv.stroke_style(mActive ? mTheme.Accent().opacity(0.7f) : mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, 6.0f);
        FillTrackedText(cnv, mLabel, LabelFont(), mActive ? mTheme.Ink() : mTheme.TextSecondary(),
                        el::rect{b.left + 10.0f, b.top, b.right - 10.0f, b.bottom},
                        mChip ? HAlign::Centre : HAlign::Left, 0.06f);
    }

  private:
    static el::font_descr LabelFont()
    {
        return Font(Weight::Medium).size(10.0f);
    }

    const Theme& mTheme;
    std::string mLabel;
    bool mActive, mChip;
};

/// The import badge's text; none for a tone with nothing of it in the library.
std::string ImportBadge(guitarfx::uiclient::Tone3000ImportStatus::Kind kind)
{
    using Kind = guitarfx::uiclient::Tone3000ImportStatus::Kind;
    return kind == Kind::Imported ? Tr("common.imported2") : kind == Kind::Partial ? Tr("tone3000.partial") : "";
}

/// A tone's card (.tone3000-item) under its buttons: the picture (or the initials on a wash), the
/// title and its import badge, the gear, platform and creator as chips, then its counts, over the
/// bar the buttons sit in. Drawn only: the buttons over it take the clicks.
class Tone3000CardFace final : public el::element
{
  public:
    Tone3000CardFace(const Theme& theme, t3::Tone tone, std::string badge,
                     std::function<std::shared_ptr<artist::image>(const std::string&)> image, float width, float height,
                     std::string similarity = {}, std::string matchedModel = {})
        : mTheme(theme), mTone(std::move(tone)), mBadge(std::move(badge)), mImage(std::move(image)), mWidth(width),
          mHeight(height), mSimilarity(std::move(similarity)), mMatchedModel(std::move(matchedModel))
    {
    }

    static el::font_descr TitleFont()
    {
        return Font(Weight::SemiBold).size(13.0f);
    }

    /// How tall a card must be in `width`: the title on one line or two (plus matched capture line in By Audio mode).
    static float HeightFor(const t3::Tone& tone, const std::string& badge, float width,
                           const std::string& similarity = {}, const std::string& matchedModel = {})
    {
        const float badgeSpace = !similarity.empty() ? 82.0f : (!badge.empty() ? 70.0f : 0.0f);
        const float room = width - 20.0f - badgeSpace;
        const int lines = MeasureTextWidth(tone.title, TitleFont()) > room ? 2 : 1;
        const float matchExtra = matchedModel.empty() ? 0.0f : 18.0f;
        return kHeroHeight + 10.0f + static_cast<float>(lines) * 17.0f + matchExtra + 7.0f + 18.0f + 7.0f + 14.0f +
               10.0f + kActionBar;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, mHeight}, {mWidth, mHeight}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        const float kRadius = 12.0f;
        const el::rect hero{b.left, b.top, b.right, b.top + kHeroHeight};
        const el::rect bar{b.left, b.bottom - kActionBar, b.right, b.bottom};
        const auto picture = mImage ? mImage(mTone.imageUrl) : nullptr;

        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(b, kRadius);
            cnv.clip();
            cnv.fill_style(mTheme.Card());
            cnv.fill_rect(b);

            if (picture)
            {
                DrawImageCovering(cnv, *picture, hero);
            }
            else
            {
                const auto accent = tone_cards::AccentFor(mTone.id);
                artist::canvas::linear_gradient wash{hero.top_left(), hero.bottom_right()};
                wash.add_color_stop(0.0f, accent.opacity(0.34f));
                wash.add_color_stop(1.0f, mTheme.Accent().opacity(0.08f));
                cnv.fill_style(wash);
                cnv.fill_rect(hero);
                FillText(cnv, Tone3000Initials(mTone.title), Font(Weight::SemiBold).size(24.0f), mTheme.Ink(),
                         el::rect{hero.left + 8.0f, hero.bottom - 36.0f, hero.right - 8.0f, hero.bottom - 8.0f},
                         HAlign::Right);
            }

            cnv.fill_style(mTheme.Text().opacity(0.03f));
            cnv.fill_rect(bar);
        }

        cnv.fill_style(mTheme.Border().opacity(0.75f));
        cnv.fill_rect(el::rect{b.left, hero.bottom, b.right, hero.bottom + 1.0f});
        cnv.fill_rect(el::rect{b.left, bar.top, b.right, bar.top + 1.0f});
        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, kRadius);

        // The title, and the similarity or import badge at its right.
        const float x = b.left + 10.0f, w = b.width() - 20.0f;
        float y = hero.bottom + 10.0f;
        float titleRight = x + w;

        const std::string pillText = !mSimilarity.empty() ? mSimilarity : mBadge;

        if (!pillText.empty())
        {
            const auto font = Font(Weight::SemiBold).size(10.0f);
            const auto text = Upper(pillText);
            const float bw = MeasureTextWidth(text, font) + text.size() * 0.54f + 14.0f;
            const el::rect badge{x + w - bw, y + 1.0f, x + w, y + 16.0f};
            const auto ink = !mSimilarity.empty()                                          ? mTheme.Accent()
                             : mBadge == ImportBadge(Tone3000ImportStatus::Kind::Imported) ? mTheme.Success()
                                                                                           : mTheme.Warning();
            cnv.fill_style(ink.opacity(0.16f));
            cnv.fill_round_rect(badge, 7.5f);
            FillTrackedText(cnv, text, font, ink, badge, HAlign::Centre, 0.06f);
            titleRight = badge.left - 8.0f;
        }

        const auto title = mTone.title.empty() ? std::string(Tr("common.untitledTone")) : mTone.title;
        const auto lines = tone_cards::Wrap(cnv, title, TitleFont(), titleRight - x, 2);

        for (const auto& line : lines)
        {
            FillText(cnv, line, TitleFont(), mTheme.Ink(), el::rect{x, y, titleRight, y + 17.0f}, HAlign::Left);
            y += 17.0f;
        }

        if (!mMatchedModel.empty())
        {
            y += 2.0f;
            const auto matchFont = Font(Weight::Medium).size(11.0f);
            FillText(cnv, Ellipsize(cnv, Tr("tone3000.match", {{"matchedModel", mMatchedModel}}), matchFont, w),
                     matchFont, mTheme.Accent(), el::rect{x, y, x + w, y + 16.0f}, HAlign::Left);
            y += 16.0f;
        }

        // The chips (.tone3000-meta-chip): gear, platform, @creator, as many as fit.
        y += 7.0f;
        const auto chipFont = Font(Weight::Regular).size(10.0f);
        float cx = x;

        for (const auto& chip :
             {mTone.gear.empty() ? std::string("tone") : mTone.gear,
              Upper(mTone.platform.empty() ? std::string("unknown") : mTone.platform), "@" + CreatorOf(mTone)})
        {
            const float cw = MeasureTextWidth(chip, chipFont) + 14.0f;
            const float right = std::min(cx + cw, x + w);

            if (right - cx < 30.0f)
            {
                break;
            }

            const el::rect r{cx, y, right, y + 18.0f};
            cnv.fill_style(mTheme.Input());
            cnv.fill_round_rect(r, 9.0f);
            cnv.stroke_style(mTheme.Border());
            cnv.stroke_round_rect(r.inset(0.5f, 0.5f), 9.0f);
            FillText(cnv, Ellipsize(cnv, chip, chipFont, r.width() - 12.0f), chipFont, mTheme.TextSecondary(), r,
                     HAlign::Centre);
            cx = right + 6.0f;
        }

        // The counts (.tone3000-item-stats): the number bold, the word after it.
        y += 18.0f + 7.0f;
        const auto numberFont = Font(Weight::SemiBold).size(11.0f);
        const auto wordFont = Font(Weight::Regular).size(10.0f);
        float sx = x;

        for (const auto& [number, word] :
             {std::pair{FormatCompactCount(mTone.modelsCount), std::string(" models")},
              std::pair{FormatCompactCount(std::max<std::int64_t>(0, mTone.downloads)), std::string(" downloads")}})
        {
            const float nw = MeasureTextWidth(number, numberFont);
            FillText(cnv, number, numberFont, mTheme.Ink(), el::rect{sx, y, sx + nw, y + 14.0f}, HAlign::Left);
            const float ww = MeasureTextWidth(word, wordFont);
            FillText(cnv, word, wordFont, mTheme.TextSecondary(), el::rect{sx + nw, y, sx + nw + ww, y + 14.0f},
                     HAlign::Left);
            sx += nw + ww + 12.0f;
        }
    }

  private:
    const Theme& mTheme;
    t3::Tone mTone;
    std::string mBadge;
    std::function<std::shared_ptr<artist::image>(const std::string&)> mImage;
    float mWidth, mHeight;
    std::string mSimilarity;
    std::string mMatchedModel;
};
} // namespace

std::string Shell::TonesTone3000Signature() const
{
    if (!mT3)
    {
        return "none";
    }

    std::string s = std::to_string(mT3->version) + "|" + (mWide ? "W" : "") +
                    std::to_string(static_cast<int>(ViewSize().x / 32.0f)) + "|" +
                    (OwnKey(mSession.Tones()) ? "k" : "") + (mSession.Tones().Tone3000NeedsKey() ? "n" : "") + "|f" +
                    std::to_string(mSession.Tones().Tone3000FavoritesVersion());

    // The import badges follow the library.
    for (const char* type : {"nam", "ir"})
    {
        if (const auto it = mState.resources.find(type); it != mState.resources.end())
        {
            s += "|" + std::to_string(it->second.size());
        }
    }

    for (const auto& [id, progress] : mT3->importing)
    {
        s += "|i" + id + ":" + std::to_string(progress.first);
    }

    return s;
}

void Shell::BrowseTone3000(int page, bool refresh)
{
    if (!mT3)
    {
        return;
    }

    auto& b = *mT3;
    auto& service = mSession.Tones();

    if (b.favoritesInvalidation != service.Tone3000FavoritesInvalidationVersion())
    {
        b.favoritesInvalidation = service.Tone3000FavoritesInvalidationVersion();
        b.cache.ClearFavourites();
    }

    if (!b.Favourites() && service.Tone3000SignedIn())
    {
        service.EnsureTone3000FavoritesLoaded(refresh);
    }

    const int sequence = ++b.sequence;
    b.started = true;
    b.page = std::max(1, page);
    b.resultsScroll.reset(); // other results, from their top
    b.error.clear();
    b.waitingForKey = false;
    ++b.version;

    const bool favourites = b.Favourites();

    if (favourites && !OwnKey(service))
    {
        b.loading = false;
        b.tones.clear();
        b.fetchedAt.reset();
        b.totalPages = 1;
        Mark(kPage);
        return;
    }

    const auto& category = Tone3000CategoryById(b.category);
    Tone3000ResultsRequest request{favourites, b.category, favourites ? std::string() : b.typed, b.sort, b.page};

    if (!favourites)
    {
        request.creator = b.creator;
        request.creatorLabel = b.creatorLabel;
    }

    // The hour's results first: nothing goes to Tone3000 for them.
    if (!refresh)
    {
        if (const auto cached = b.cache.Find(request, std::chrono::system_clock::now()))
        {
            b.loading = false;
            b.tones = cached->tones;
            b.page = cached->page;
            b.totalPages = cached->totalPages;
            b.fetchedAt = cached->fetchedAt;
            b.lastSearchPage = favourites ? b.lastSearchPage : b.page;
            Mark(kPage);
            return;
        }
    }

    if (service.Tone3000NeedsKey())
    {
        b.waitingForKey = true;
        b.loading = false;
        b.tones.clear();
        b.fetchedAt.reset();
        Mark(kPage);
        return;
    }

    b.loading = true;
    b.tones.clear();
    b.fetchedAt.reset();
    Mark(kPage);

    // A creator's tones are listed whatever their gear or platform.
    const bool anyPlatform = favourites || !request.creator.empty();
    auto done = [this, alive = std::weak_ptr<bool>(mAlive), state = std::weak_ptr(mT3), sequence, request,
                 platform = std::string(anyPlatform ? "" : category.platform)](const t3::Page<t3::Tone>& result,
                                                                               const std::string& error) {
        const auto browse = state.lock();

        if (!alive.lock() || !browse || browse->sequence != sequence)
        {
            return;
        }

        browse->loading = false;
        browse->error = error;
        ++browse->version;

        if (error.empty())
        {
            Tone3000CachedResults results;
            results.request = request;
            results.tones = FilterTone3000ByPlatform(result.items, platform);
            results.page = std::max(1, result.page);
            results.totalPages = std::max(results.page, result.totalPages);
            results.fetchedAt = std::chrono::system_clock::now();
            browse->tones = results.tones;
            browse->page = results.page;
            browse->totalPages = results.totalPages;
            browse->fetchedAt = results.fetchedAt;
            browse->lastSearchPage = request.favourites ? browse->lastSearchPage : results.page;
            browse->cache.Store(std::move(results));
        }

        Mark(kPage);
        mSession.View().refresh();
    };

    if (favourites)
    {
        service.Tone3000Favourites(b.page, std::move(done));
        return;
    }

    t3::SearchQuery search;
    search.query = request.query;
    search.sort = Tone3000SortById(b.sort).api;
    search.page = b.page;

    if (!request.creator.empty())
    {
        search.creators = request.creator; // every one of the creator's tones, whatever the category
    }
    else
    {
        search.gear = category.gear;
    }

    service.SearchTone3000(search, std::move(done));
}

void Shell::SetTone3000Mode(Tone3000Mode mode)
{
    if (!mT3)
    {
        return;
    }

    if (mode == mT3->mode)
    {
        if (!mT3->pages.empty())
        {
            CloseTone3000TonePages();
        }

        return;
    }

    mT3->pages.clear();
    mT3->mode = mode;
    ++mT3->version;

    if (mode == Tone3000Mode::Discover)
    {
        LoadTone3000Discover(false);
    }
    else if (mode != Tone3000Mode::Audio)
    {
        BrowseTone3000(mode == Tone3000Mode::Search ? mT3->lastSearchPage : 1, false);
    }

    Mark(kPage);
}

void Shell::FindSimilarTone3000Model(const t3::Tone& tone, const t3::Model& model)
{
    if (!mT3)
    {
        mT3 = std::make_shared<Tone3000Browse>();
    }

    if (!mT3->audio)
    {
        mT3->audio = std::make_shared<Tone3000AudioSearchState>();
    }

    mT3->pages.clear();
    mT3->mode = Tone3000Mode::Audio;
    ++mT3->version;

    const float padX = mWide ? 24.0f : 10.0f;
    const float contentWidth = StageWidth() - 2.0f * padX - 14.0f;
    Tone3000AudioPanelHost host{
        mTheme,
        mIcons,
        mSession,
        mAlive,
        contentWidth,
        [this](std::function<void(const std::filesystem::path&)> onPicked) {
            FileDialogRequest req;
            req.save = false;
            req.type = guitarfx::BrowseFileType::AudioFile;
            req.title = Tr("tone3000.chooseAudioFile");
            req.done = [onPicked = std::move(onPicked)](const guitarfx::BrowseFileResult& res) {
                if (res.success && !res.path.empty() && onPicked)
                {
                    onPicked(res.path);
                }
            };
            OpenFilePicker(std::move(req));
        },
        [this](el::rect anchor, std::vector<MenuItem> items, float width) {
            OpenDropdown(anchor, std::move(items), width);
        },
        [this] {
            if (mT3)
            {
                ++mT3->version;
            }

            Mark(kPage);
            mSession.View().refresh();
        },
    };
    StartTone3000SimilarModelSearch(mT3->audio, host, tone, model);
    Mark(kPage);
}

void Shell::ImportTone3000Model(const t3::Tone& tone, const t3::Model& model)
{
    if (!mT3 || mT3->importing.count(tone.id) > 0)
    {
        return;
    }

    const std::string label = (tone.title.empty() ? std::string("TONE3000") : tone.title) + " - " +
                              (model.name.empty() ? model.id : model.name);
    mT3->importing[tone.id] = {0, 1};
    ++mT3->version;
    ShowToast(Tr("tone3000.importStarted"), label, false);
    Mark(kPage);

    const auto type = ResourceTypeOf(tone);
    const auto category = type == "ir" ? tone.gear : std::string();
    mSession.Tones().ImportTone3000(tone, model, type, category,
                                    [this, alive = std::weak_ptr<bool>(mAlive), state = std::weak_ptr(mT3),
                                     id = tone.id, label](const std::string&, const std::string& error) {
                                        if (!alive.lock())
                                        {
                                            return;
                                        }

                                        if (const auto browse = state.lock())
                                        {
                                            browse->importing.erase(id);
                                            ++browse->version;
                                        }

                                        if (error.empty())
                                        {
                                            ShowToast(Tr("tone3000.importComplete"), label, false);
                                        }
                                        else
                                        {
                                            ShowToast(Tr("common.importFailed"), error, true);
                                        }

                                        Mark(kPage);
                                        mSession.View().refresh();
                                    });
}

void Shell::BrowseTone3000Creator(const std::string& username, const std::string& label)
{
    if (!mT3)
    {
        return;
    }

    mT3->pages.clear();
    mT3->mode = Tone3000Mode::Search;
    mT3->creator = username;
    mT3->creatorLabel = label.empty() ? username : label;
    mT3->typed.clear();

    if (mT3->box)
    {
        mT3->box->set_text(std::string_view());
    }

    BrowseTone3000(1, false);
}

void Shell::BrowseTone3000Trending()
{
    if (!mT3)
    {
        return;
    }

    mT3->pages.clear();
    mT3->mode = Tone3000Mode::Search;
    mT3->creator.clear();
    mT3->creatorLabel.clear();
    mT3->typed.clear();
    mT3->sort = "trending";

    if (mT3->box)
    {
        mT3->box->set_text(std::string_view());
    }

    BrowseTone3000(1, false);
}

void Shell::SearchTone3000For(const std::string& query, const std::string& gear)
{
    if (!mT3)
    {
        return;
    }

    // Kept to the gear's category when there is one (searches take full-rig for amp-cab).
    const auto categoryGear = gear == "amp-cab" ? std::string("full-rig") : gear;

    for (const auto& category : Tone3000Categories())
    {
        if (!categoryGear.empty() && categoryGear == category.gear)
        {
            mT3->category = category.id;
        }
    }

    mT3->pages.clear();
    mT3->mode = Tone3000Mode::Search;
    mT3->creator.clear();
    mT3->creatorLabel.clear();
    mT3->typed = query;

    if (mT3->box)
    {
        mT3->box->set_text(query);
    }

    BrowseTone3000(1, false);
}

void Shell::ImportTone3000Tone(const t3::Tone& tone)
{
    if (!mT3 || mT3->importing.count(tone.id) > 0)
    {
        return;
    }

    mT3->importing[tone.id] = {0, 0};
    ++mT3->version;
    ShowToast(Tr("tone3000.importStarted"), tone.title.empty() ? std::string("TONE3000") : tone.title, false);
    Mark(kPage);

    auto finish = [this, state = std::weak_ptr(mT3), id = tone.id] {
        if (const auto browse = state.lock())
        {
            browse->importing.erase(id);
            ++browse->version;
        }

        Mark(kPage);
        mSession.View().refresh();
    };

    mSession.Tones().Tone3000Models(tone.id, [this, alive = std::weak_ptr<bool>(mAlive), state = std::weak_ptr(mT3),
                                              tone,
                                              finish](const std::vector<t3::Model>& models, const std::string& error) {
        if (!alive.lock())
        {
            return;
        }

        if (models.empty())
        {
            ShowToast(Tr("common.importFailed"),
                      error.empty() ? std::string(Tr("tone3000.noModelsFoundForTone")) : error, true);
            finish();
            return;
        }

        const auto type = ResourceTypeOf(tone);
        const auto category = type == "ir" ? tone.gear : std::string();
        // The rest of the models, in turn; each answer counts one done.
        auto remaining = std::make_shared<std::size_t>(models.size());
        auto failures = std::make_shared<std::vector<std::string>>();

        if (const auto browse = state.lock())
        {
            browse->importing[tone.id] = {0, models.size()};
            ++browse->version;
        }

        for (const auto& model : models)
        {
            mSession.Tones().ImportTone3000(
                tone, model, type, category,
                [this, alive, state, tone, remaining, failures, finish](const std::string&, const std::string& error) {
                    if (!alive.lock())
                    {
                        return;
                    }

                    if (!error.empty())
                    {
                        failures->push_back(error);
                    }

                    if (const auto browse = state.lock())
                    {
                        ++browse->importing[tone.id].first;
                        ++browse->version;
                    }

                    if (--*remaining > 0)
                    {
                        Mark(kPage);
                        return;
                    }

                    if (failures->empty())
                    {
                        ShowToast(Tr("tone3000.importComplete"),
                                  tone.title.empty() ? std::string("TONE3000") : tone.title, false);
                    }
                    else
                    {
                        ShowToast(Tr("common.importFailed"), failures->front(), true);
                    }

                    finish();
                });
        }
    });
}

Ptr Shell::BuildTonesTone3000()
{
    if (!mT3)
    {
        mT3 = std::make_shared<Tone3000Browse>();
    }

    if (!mT3->audio)
    {
        mT3->audio = std::make_shared<Tone3000AudioSearchState>();
    }

    auto& b = *mT3;
    auto& service = mSession.Tones();
    const auto now = std::chrono::system_clock::now();
    const bool discover = b.mode == Tone3000Mode::Discover;
    const bool audioMode = b.mode == Tone3000Mode::Audio;

    // The tab's first request goes out when it is first shown; coming back to it fetches only if
    // what it shows has gone stale, or the last one had no way to Tone3000 and there is one now.
    // A tone page open over the list leaves it alone.
    if (b.pages.empty() && discover)
    {
        auto& d = b.discover;
        const bool stale = d.data && !Tone3000ResultsCache::IsFresh(d.data->fetchedAt, now);

        if ((!d.started || stale || (d.waitingForKey && !service.Tone3000NeedsKey())) && !d.loading)
        {
            d.started = true;
            d.loading = true; // until the posted load runs
            mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
                if (alive.lock() && mT3)
                {
                    LoadTone3000Discover(false);
                }
            });
        }
    }
    else if (b.pages.empty() && !audioMode)
    {
        const bool stale = b.fetchedAt && !Tone3000ResultsCache::IsFresh(*b.fetchedAt, now);

        if ((!b.started || stale || (b.waitingForKey && !service.Tone3000NeedsKey())) && !b.loading)
        {
            b.started = true;
            b.loading = true; // until the posted search runs
            mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
                if (alive.lock() && mT3)
                {
                    BrowseTone3000(mT3->page, false);
                }
            });
        }
    }

    // Refresh asks Tone3000 again; Search/Enter with unchanged criteria reuses cached results.
    const auto searchFromField = [this] {
        if (mT3)
        {
            mT3->pages.clear();
            mT3->mode = Tone3000Mode::Search;
            BrowseTone3000(1, false);
        }
    };

    if (!b.box)
    {
        auto [element, box] = el::input_box(Tr("tone3000.searchTones"), Font(Weight::Regular), 1.0f);
        b.box = box;
        b.boxElement = el::share(std::move(element));
        b.box->on_text = [state = std::weak_ptr(mT3)](std::string_view text) {
            if (const auto browse = state.lock())
            {
                browse->typed = std::string(text);
            }
        };
        b.box->on_enter = [this, searchFromField](std::string_view text) {
            if (mT3)
            {
                mT3->typed = std::string(text);
                searchFromField();
            }

            return true;
        };
    }

    // The search keeps its focus while the page is rebuilt round it (results arriving).
    if (b.box->is_focus())
    {
        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), box = std::weak_ptr(b.box)] {
            const auto field = box.lock();

            if (alive.lock() && field && mT3 && field == mT3->box)
            {
                FocusInView(mSession.View(), *field);
            }
        });
    }

    const bool phone = Phone();
    const float padX = mWide ? 24.0f : 10.0f;
    // The width the view under the controls has: the stage less the margins and the scroll bar.
    const float contentWidth = StageWidth() - (phone ? 1.0f : 2.0f) * padX - 14.0f;
    std::vector<Ptr> column;
    const auto paged = [this, phone, padX, &b, &column]() -> Ptr {
        if (!phone)
        {
            return Pad(padX, 0, padX, 0, Col(column));
        }

        std::vector<Ptr> find;

        if (b.mode == Tone3000Mode::Discover || b.mode == Tone3000Mode::Search)
        {
            find.push_back(BarField(b.boxElement));
        }

        return Col({BuildTone3000Bar(std::move(find)), Pad(padX, 8, 0, 0, Col(column))});
    };

    if (!phone)
    {
        // Tone3000 brand header ("Powered by [TONE3000]") + hint (.tones-tone3000-brand).
        {
            auto brandLabel = std::make_shared<Text>(mTheme, Tr("common.poweredBy"), 11.0f);
            brandLabel->Colour(mTheme.TextMuted());
            auto logoClick = std::make_shared<BrandLogo>(mTheme, mIcons, "tone3000-logo", 118.0f, 18.0f, [this] {
                mSession.Commands().OpenUrl(guitarfx::links::kTone3000);
            });
            column.push_back(VGap(10));
            column.push_back(
                FixedHeight(22, Row({Middle(FixedWidth(68, brandLabel)), HGap(6), Middle(logoClick), Stretch()})));
        }

        // The hint (.tones-tone3000-hint), left out at the compact size as the web's.
        if (mWide)
        {
            auto hint = std::make_shared<Paragraph>(mTheme, Tr("tone3000.browseCommunityNamModelsAnd"),
                                                    StageWidth() - 2.0f * padX, 12.0f);
            hint->Colour(mTheme.TextSecondary());
            column.push_back(VGap(6));
            column.push_back(hint);
            column.push_back(VGap(10));
        }
        else
        {
            column.push_back(VGap(8));
        }

        // Discover | Search | By Audio | Favourites, then the search, the sort and Search (hidden for
        // audio/favourites).
        const auto modes = OfferedTone3000Modes(b.mode);
        std::vector<std::string> modeNames;

        for (const auto& entry : modes)
        {
            modeNames.push_back(entry.second);
        }

        auto mode = std::make_shared<Segmented>(mTheme, modeNames, 84.0f);
        mode->AccessName(Tr("common.browse"));

        for (std::size_t i = 0; i < modes.size(); ++i)
        {
            const int index = static_cast<int>(i);

            if (modes[i].first == b.mode)
            {
                mode->Select(index);
            }

            if (modes[i].first == Tone3000Mode::Audio)
            {
                mode->Tooltip(index, Tr("library.matchAGuitarAudioSnippet"));
            }
            else if (modes[i].first == Tone3000Mode::Favourites)
            {
                mode->Tooltip(index, OwnKey(service) ? Tr("tone3000.showYourTone3000Favourites")
                                                     : Tr("common.signInWithTone3000To"));
            }
        }

        mode->onSelect = [this, modes](int index) { SetTone3000Mode(modes[static_cast<std::size_t>(index)].first); };
        std::vector<Ptr> controls{FixedWidth(85.0f * static_cast<float>(modes.size()), Middle(mode))};

        if (!b.Favourites() && !audioMode)
        {
            auto sort = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            sort->Size(132, 30).Label(Tone3000SortById(b.sort).label, 11.0f).Caret(true);
            sort->AccessName(Tr("common.sort"));
            sort->onClick = [this, s = sort.get()] {
                std::vector<MenuItem> items;

                for (const auto& option : Tone3000SortOptions())
                {
                    items.push_back(
                        {option.label, mT3 && mT3->sort == option.id, false, [this, id = std::string(option.id)] {
                             if (mT3 && mT3->sort != id)
                             {
                                 mT3->sort = id;
                                 ++mT3->version;
                                 Mark(kPage);

                                 // Discover keeps the sort for the next search.
                                 if (mT3->mode == Tone3000Mode::Search && mT3->pages.empty())
                                 {
                                     BrowseTone3000(1, false);
                                 }
                             }
                         }});
                }

                OpenDropdown(s->Bounds(), std::move(items), 160.0f);
            };
            auto search = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
            search->Size(72, 30).Label(Tr("common.search"), 11.5f);
            // The field keeps `typed` as it changes (on_text).
            search->onClick = searchFromField;
            controls.push_back(HGap(14));
            controls.push_back(WidthRange(120.0f, el::full_extent, FramedField(mTheme, b.boxElement)));
            controls.push_back(HGap(8));
            controls.push_back(sort);
            controls.push_back(HGap(8));
            controls.push_back(search);
        }
        else
        {
            controls.push_back(Stretch());
        }

        column.push_back(FixedHeight(30, Row(controls)));
        column.push_back(VGap(12));
    }

    // A tone's page covers the list it was opened from, and its pages row, until Back.
    if (!b.pages.empty())
    {
        column.push_back(BuildTone3000TonePage(contentWidth));
        return paged();
    }

    const auto pageButton = [this](const std::string& label, float w, bool disabled, std::function<void()> onClick) {
        auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        button->Size(w, 28).Label(label, 11.0f).Disabled(disabled);
        button->onClick = std::move(onClick);
        return button;
    };
    const auto ageText = [this, now](std::chrono::system_clock::time_point at) {
        auto age = std::make_shared<Text>(mTheme, Tr("common.updated", {{"when", DescribeTone3000ResultsAge(at, now)}}),
                                          11.0f);
        age->Colour(mTheme.TextMuted()).Fixed(true);
        return Middle(age);
    };

    // Discover has no pages: the row under it keeps only its age and Refresh.
    if (discover)
    {
        column.push_back(BuildTone3000Discover(contentWidth));

        if (phone)
        {
            return paged(); // its age and Refresh are in the bar's menu
        }

        std::vector<Ptr> pager;

        if (b.discover.data)
        {
            pager.push_back(ageText(b.discover.data->fetchedAt));
            pager.push_back(HGap(10));
        }

        auto refresh = pageButton(Tr("common.refresh"), 72, b.discover.loading, [this] { LoadTone3000Discover(true); });
        refresh->Tooltip(Tr("tone3000.fetchTheseResultsFromTone3000"));
        pager.push_back(refresh);
        pager.push_back(Stretch());
        column.push_back(VGap(10));
        column.push_back(FixedHeight(30, Row(pager)));
        column.push_back(VGap(12));
        return Pad(padX, 0, padX, 0, Col(column));
    }

    // By Audio (Tone2Vec): shared snippet picker panel over the matched cards, no categories/pager.
    if (audioMode)
    {
        Tone3000AudioPanelHost audioHost{
            mTheme,
            mIcons,
            mSession,
            mAlive,
            contentWidth,
            [this](std::function<void(const std::filesystem::path&)> onPicked) {
                FileDialogRequest req;
                req.save = false;
                req.type = guitarfx::BrowseFileType::AudioFile;
                req.title = Tr("tone3000.chooseAudioFile");
                req.done = [onPicked = std::move(onPicked)](const guitarfx::BrowseFileResult& res) {
                    if (res.success && !res.path.empty() && onPicked)
                    {
                        onPicked(res.path);
                    }
                };
                OpenFilePicker(std::move(req));
            },
            [this](el::rect anchor, std::vector<MenuItem> items, float width) {
                OpenDropdown(anchor, std::move(items), width);
            },
            [this] {
                if (mT3)
                {
                    ++mT3->version;
                }

                Mark(kPage);
                mSession.View().refresh();
            },
        };
        const auto panel = FixedHeight(Tone3000AudioPanelHeight(*b.audio), BuildTone3000AudioPanel(b.audio, audioHost));

        if (!phone)
        {
            column.push_back(panel);
            column.push_back(VGap(10));
        }

        const auto message = [this, phone, contentWidth](const std::string& text) {
            if (phone)
            {
                auto p = std::make_shared<Paragraph>(mTheme, text, contentWidth - 8.0f, 12.0f);
                p->Colour(mTheme.TextSecondary());
                return Pad(4, 10, 4, 0, Row({el::share(el::hold_any(p)), Stretch()}));
            }

            auto t = std::make_shared<Text>(mTheme, text, 12.0f);
            t->Colour(mTheme.TextSecondary());
            return FixedHeight(56, Pad(4, 20, 4, 0, t));
        };

        std::vector<Ptr> audioCards;

        if (b.audio->results.empty())
        {
            audioCards.push_back(
                message(b.audio->busy && !b.audio->status.empty()
                            ? b.audio->status
                            : Tone3000AudioEmptyText(*b.audio, Tr("tone3000.chooseAnAudioFileAboveAnd"))));
        }
        else
        {
            const int columns = std::max(1, static_cast<int>((contentWidth + kCardGap) / (kCardMin + kCardGap)));
            const float cardWidth =
                (contentWidth - static_cast<float>(columns - 1) * kCardGap) / static_cast<float>(columns);
            const auto image = [this](const std::string& url) { return RemoteImage(url); };

            for (std::size_t i = 0; i < b.audio->results.size(); i += static_cast<std::size_t>(columns))
            {
                const auto end = std::min(b.audio->results.size(), i + static_cast<std::size_t>(columns));
                float height = 0.0f;

                for (std::size_t j = i; j < end; ++j)
                {
                    const auto& match = b.audio->results[j];
                    const auto simText = t3::FormatSimilarityPercent(match.similarity);
                    const auto modelLabel = match.model.name.empty() ? match.model.id : match.model.name;
                    height =
                        std::max(height, Tone3000CardFace::HeightFor(match.tone, {}, cardWidth, simText, modelLabel));
                }

                std::vector<Ptr> row;

                for (std::size_t j = i; j < end; ++j)
                {
                    const auto& match = b.audio->results[j];
                    const auto& tone = match.tone;
                    const auto& model = match.model;
                    const auto simText = t3::FormatSimilarityPercent(match.similarity);
                    const auto modelLabel = model.name.empty() ? model.id : model.name;
                    auto face = std::make_shared<Tone3000CardFace>(mTheme, tone, "", image, cardWidth, height, simText,
                                                                   modelLabel);

                    const bool signedIn = OwnKey(service);
                    const float buttonWidth =
                        signedIn ? (cardWidth - 20.0f - 30.0f - 12.0f) * 0.5f : (cardWidth - 20.0f - 6.0f) * 0.5f;

                    auto details = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                    details->Size(buttonWidth, 30).Label(Tr("common.details"), 10.5f);
                    details->AccessName(Tr("common.detailsOf", {{"name", tone.title}}));
                    details->onClick = [this, tone] { OpenTone3000TonePage(tone); };

                    const auto progress = b.importing.find(tone.id);
                    const std::string importLabel =
                        progress != b.importing.end() ? Tr("common.importing") : Tr("tone3000.importMatch");
                    auto import = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
                    import->Size(buttonWidth, 30).Label(importLabel, 10.5f).Disabled(progress != b.importing.end());
                    import->AccessName(importLabel + " " + modelLabel);
                    import->onClick = [this, tone, model] { ImportTone3000Model(tone, model); };

                    std::vector<Ptr> actionButtons;

                    if (signedIn)
                    {
                        const bool favorited = service.IsTone3000Favorited(tone.id);
                        const bool favPending = service.IsTone3000FavoritePending(tone.id);
                        auto fav = std::make_shared<IconButton>(
                            mTheme, mIcons, favorited ? "ui-heart-filled" : "ui-heart", IconButton::Look::Boxed);
                        fav->Size(30, 30)
                            .IconSize(14)
                            .Lit(favorited)
                            .LitColour(mTheme.PresetFavorite())
                            .Disabled(favPending);
                        fav->Tooltip(favorited ? Tr("tone3000.removeFromTone3000Favourites")
                                               : Tr("tone3000.addToTone3000Favourites"));
                        fav->onClick = [this, tone] { mSession.Tones().ToggleTone3000Favorite(tone); };
                        actionButtons.push_back(fav);
                        actionButtons.push_back(HGap(6));
                    }

                    actionButtons.push_back(details);
                    actionButtons.push_back(HGap(6));
                    actionButtons.push_back(import);

                    auto buttons = FixedHeight(kActionBar, Pad(10, 8, 10, 10, Row(actionButtons)));
                    auto card = Over(Col({FixedHeight(height - kActionBar, std::make_shared<NoHit>()), buttons}), face);
                    auto dragCard = std::make_shared<DragSource>(card);
                    dragCard->onDrag = [this, tone, model, modelLabel](el::point to, bool done) {
                        ResourceChainDrag payload;
                        payload.kind = ResourceChainDrag::Kind::Tone3000Model;
                        payload.resourceType = "nam";
                        payload.tone = tone;
                        payload.model = model;
                        payload.name = modelLabel;
                        DragResourceToChain(payload, to, done);
                    };

                    if (!row.empty())
                    {
                        row.push_back(HGap(kCardGap));
                    }

                    row.push_back(FixedWidth(cardWidth, dragCard));
                }

                row.push_back(Stretch());

                if (!audioCards.empty())
                {
                    audioCards.push_back(VGap(kCardGap));
                }

                audioCards.push_back(FixedHeight(height, Row(row)));
            }
        }

        audioCards.push_back(VGap(8));

        if (phone)
        {
            // The panel is most of a phone's height, so it scrolls with what it finds.
            audioCards.insert(audioCards.begin(), {panel, VGap(10)});
            column.push_back(AnchoredVScroll(Pad(0, 0, 14, 0, Col(audioCards)), b.audioScroll));
            return paged();
        }

        column.push_back(VScroll(Pad(0, 0, 14, 0, Col(audioCards))));
        column.push_back(VGap(12));
        return paged();
    }

    // The categories: a column at the left, or a row of chips over the results at the compact size
    // (and not for favourites, which span every category, nor a creator's tones, which are listed
    // whatever their gear: "Tones by <creator> ×" sits there instead).
    std::vector<Ptr> categories;
    const bool byCreator = !b.Favourites() && !b.creator.empty();

    if (byCreator)
    {
        const auto label = b.creatorLabel.empty() ? b.creator : b.creatorLabel;
        const auto regular = Font(Weight::Regular).size(12.0f), bold = Font(Weight::Title).size(12.0f);
        const float textWidth =
            MeasureTextWidth(Tr("tone3000.tonesBy2"), regular) + MeasureTextWidth(label, bold) + 2.0f;
        const float chipWidth = std::min(contentWidth, 12.0f + textWidth + 6.0f + 20.0f + 6.0f);
        auto face = std::make_shared<t3k::Painted>(0.0f, 28.0f, [this, label, regular, bold](const el::context& ctx) {
            auto& cnv = ctx.canvas;
            const auto r = ctx.bounds.inset(0.5f, 0.5f);
            cnv.fill_style(mTheme.Accent().opacity(0.14f));
            cnv.fill_round_rect(r, r.height() * 0.5f);
            cnv.stroke_style(mTheme.Accent().opacity(0.55f));
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(r, r.height() * 0.5f);
            const float lead = MeasureTextWidth(Tr("tone3000.tonesBy2"), regular);
            FillText(cnv, Tr("tone3000.tonesBy2"), regular, mTheme.Text(),
                     el::rect{r.left + 12.0f, r.top, r.right, r.bottom}, HAlign::Left);
            FillText(cnv, Ellipsize(cnv, label, bold, r.width() - 12.0f - lead - 32.0f), bold, mTheme.Text(),
                     el::rect{r.left + 12.0f + lead, r.top, r.right - 32.0f, r.bottom}, HAlign::Left);
        });
        auto clear = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Ghost);
        clear->Size(20, 20).IconSize(10);
        clear->AccessName(Tr("tone3000.showEveryCreatorsTones"));
        clear->Tooltip(Tr("tone3000.showEveryCreatorsTones"));
        clear->onClick = [this] {
            if (mT3)
            {
                mT3->creator.clear();
                mT3->creatorLabel.clear();
                BrowseTone3000(1, false);
            }
        };
        auto chip = Over(Row({Stretch(), Middle(clear), HGap(6)}), face);
        column.push_back(FixedHeight(28, Row({FixedWidth(chipWidth, chip), Stretch()})));
        column.push_back(VGap(10));
    }
    else if (!b.Favourites() && !phone)
    {
        for (const auto& category : Tone3000Categories())
        {
            auto button = std::make_shared<CategoryButton>(mTheme, category.label, b.category == category.id, !mWide);
            button->onClick = [this, id = std::string(category.id)] {
                if (mT3 && mT3->category != id)
                {
                    mT3->category = id;
                    BrowseTone3000(1, false);
                }
            };

            if (!categories.empty())
            {
                categories.push_back(mWide ? VGap(7) : HGap(6));
            }

            categories.push_back(mWide ? FixedHeight(metrics::Hit(28.0f, 36.0f), button) : Ptr(button));
        }
    }

    // The results' width: the content's less the categories' column.
    const bool sideCategories = mWide && !categories.empty();
    const float resultsWidth = contentWidth - (sideCategories ? 168.0f + 12.0f : 0.0f);

    const auto message = [this](const std::string& text) {
        auto t = std::make_shared<Text>(mTheme, text, 12.0f);
        t->Colour(mTheme.TextSecondary());
        return FixedHeight(56, Pad(4, 20, 4, 0, t));
    };

    std::vector<Ptr> results;

    if (b.Favourites() && !OwnKey(service))
    {
        results.push_back(message(Tr("library.signInWithYourTone3000")));
        auto signInBtn = std::make_shared<Button>(
            mTheme,
            service.Tone3000SignInPending() ? Tr("tone3000.waitingForBrowser") : Tr("common.signInWithTone3000"),
            [this] { mSession.Tones().StartTone3000SignIn(); }, Button::Style::Primary);
        signInBtn->MinWidth(180).TextSize(metrics::kSmallText).Enabled(!service.Tone3000SignInPending());
        results.push_back(FixedHeight(40, Row({Middle(FixedHeight(32, signInBtn)), Stretch()})));
    }
    else if (b.waitingForKey || service.Tone3000NeedsKey())
    {
        results.push_back(message(Tr("tone3000.addATone3000ApiKeyTo")));
    }
    else if (b.loading)
    {
        results.push_back(message(Tr("common.loading2")));
    }
    else if (!b.error.empty())
    {
        results.push_back(message(b.error));
    }
    else if (b.tones.empty())
    {
        results.push_back(message(b.Favourites() ? Tr("tone3000.noFavouriteTonesFoundFavourite")
                                                 : Tr("tone3000.noTonesFoundInThis")));
    }
    else
    {
        const int columns = std::max(1, static_cast<int>((resultsWidth + kCardGap) / (kCardMin + kCardGap)));
        const float cardWidth =
            (resultsWidth - static_cast<float>(columns - 1) * kCardGap) / static_cast<float>(columns);
        const auto image = [this](const std::string& url) { return RemoteImage(url); };

        for (std::size_t i = 0; i < b.tones.size(); i += static_cast<std::size_t>(columns))
        {
            const auto end = std::min(b.tones.size(), i + static_cast<std::size_t>(columns));
            std::vector<std::string> badges;
            float height = 0.0f;

            for (std::size_t j = i; j < end; ++j)
            {
                const auto status = Tone3000ToneImportStatus(mState, b.tones[j]);
                badges.push_back(ImportBadge(status.kind));
                height = std::max(height, Tone3000CardFace::HeightFor(b.tones[j], badges.back(), cardWidth));
            }

            std::vector<Ptr> row;

            for (std::size_t j = i; j < end; ++j)
            {
                const auto& tone = b.tones[j];
                const auto& badge = badges[j - i];
                auto face = std::make_shared<Tone3000CardFace>(mTheme, tone, badge, image, cardWidth, height);

                // The buttons (.tone3000-favorite-btn when signed in, .tone3000-details-btn, .tone3000-import-btn).
                const bool signedIn = OwnKey(service);
                const float buttonWidth =
                    signedIn ? (cardWidth - 20.0f - 30.0f - 12.0f) * 0.5f : (cardWidth - 20.0f - 6.0f) * 0.5f;
                auto details = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                details->Size(buttonWidth, 30).Label(Tr("common.details"), 10.5f);
                details->AccessName(Tr("common.detailsOf", {{"name", tone.title}}));
                details->onClick = [this, tone] { OpenTone3000TonePage(tone); };

                const auto progress = b.importing.find(tone.id);
                std::string importLabel = badge.empty() ? Tr("common.import2") : Tr("common.reImport");

                if (progress != b.importing.end())
                {
                    importLabel = progress->second.second == 0
                                      ? std::string(Tr("common.importing"))
                                      : Tr("common.importing3",
                                           {{"completed", progress->second.first}, {"total", progress->second.second}});
                }

                auto import = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
                import->Size(buttonWidth, 30).Label(importLabel, 10.5f).Disabled(progress != b.importing.end());
                import->AccessName(importLabel + " " + tone.title);
                import->onClick = [this, tone] { ImportTone3000Tone(tone); };

                std::vector<Ptr> actionButtons;

                if (signedIn)
                {
                    const bool favorited = service.IsTone3000Favorited(tone.id);
                    const bool favPending = service.IsTone3000FavoritePending(tone.id);
                    auto fav = std::make_shared<IconButton>(mTheme, mIcons, favorited ? "ui-heart-filled" : "ui-heart",
                                                            IconButton::Look::Boxed);
                    fav->Size(30, 30)
                        .IconSize(14)
                        .Lit(favorited)
                        .LitColour(mTheme.PresetFavorite())
                        .Disabled(favPending);
                    const std::string favLabel = favorited ? Tr("tone3000.removeFromTone3000Favourites")
                                                           : Tr("tone3000.addToTone3000Favourites");
                    fav->Tooltip(favLabel);
                    fav->AccessName(favLabel + ": " + tone.title);
                    fav->onClick = [this, tone] { mSession.Tones().ToggleTone3000Favorite(tone); };
                    actionButtons.push_back(fav);
                    actionButtons.push_back(HGap(6));
                }

                actionButtons.push_back(details);
                actionButtons.push_back(HGap(6));
                actionButtons.push_back(import);

                auto buttons = FixedHeight(kActionBar, Pad(10, 8, 10, 10, Row(actionButtons)));
                auto card = Over(Col({FixedHeight(height - kActionBar, std::make_shared<NoHit>()), buttons}), face);
                const std::string resType = guitarfx::uiclient::IsTone3000IrTone(tone) ? "ir" : "nam";
                const std::string toneName = tone.title.empty() ? tone.id : tone.title;
                auto dragCard = std::make_shared<DragSource>(card);
                dragCard->onDrag = [this, tone, resType, toneName](el::point to, bool done) {
                    ResourceChainDrag payload;
                    payload.kind = ResourceChainDrag::Kind::Tone3000Tone;
                    payload.resourceType = resType;
                    payload.tone = tone;
                    payload.name = toneName;
                    DragResourceToChain(payload, to, done);
                };

                if (!row.empty())
                {
                    row.push_back(HGap(kCardGap));
                }

                row.push_back(FixedWidth(cardWidth, dragCard));
            }

            row.push_back(Stretch());

            if (!results.empty())
            {
                results.push_back(VGap(kCardGap));
            }

            results.push_back(FixedHeight(height, Row(row)));
        }
    }

    // The row under the results (.tone3000-pagination): how old they are and Refresh at the left,
    // the pages at the right. A phone's comes at the end of them, with the pages alone.
    std::vector<Ptr> pager;

    if (!phone)
    {
        if (b.fetchedAt)
        {
            pager.push_back(ageText(*b.fetchedAt));
            pager.push_back(HGap(10));
        }

        auto refresh = pageButton(Tr("common.refresh"), 72, b.loading, [this] {
            if (mT3)
            {
                BrowseTone3000(mT3->page, true);
            }
        });
        refresh->Tooltip(Tr("tone3000.fetchTheseResultsFromTone3000"));
        pager.push_back(refresh);
    }

    pager.push_back(Stretch());
    pager.push_back(pageButton(Tr("common.previous"), 76, b.loading || b.page <= 1, [this] {
        if (mT3)
        {
            BrowseTone3000(mT3->page - 1, false);
        }
    }));
    pager.push_back(HGap(10));
    auto label = std::make_shared<Text>(
        mTheme, Tr("common.pageOf", {{"page", b.page}, {"total", std::max(b.page, b.totalPages)}}), 11.0f);
    label->Colour(mTheme.TextSecondary().opacity(b.loading ? 0.6f : 1.0f));
    pager.push_back(Middle(label));
    pager.push_back(HGap(10));
    pager.push_back(pageButton(Tr("common.next"), 60, b.loading || b.page >= b.totalPages, [this] {
        if (mT3)
        {
            BrowseTone3000(mT3->page + 1, false);
        }
    }));

    if (phone && !b.tones.empty())
    {
        label->Fixed(true);
        pager.push_back(Stretch());
        results.push_back(VGap(10));
        results.push_back(FixedHeight(30, Row(pager)));
    }

    results.push_back(VGap(8));
    // A Preview, an Install, a heart or a finished import rebuilds the page where it was.
    Ptr resultsView = AnchoredVScroll(Pad(0, 0, 14, 0, Col(results)), b.resultsScroll);

    if (sideCategories)
    {
        categories.push_back(std::make_shared<el::element>());
        column.push_back(Row({FixedWidth(168, Col(categories)), HGap(12), resultsView}));
    }
    else
    {
        if (!categories.empty())
        {
            float chipsWidth = 0.0f;

            for (const auto& category : Tone3000Categories())
            {
                chipsWidth += CategoryButton(mTheme, category.label, false, true).Width() + 6.0f;
            }

            column.push_back(
                FixedHeight(metrics::Hit(28.0f, 36.0f),
                            MakeScroller(FixedWidth(chipsWidth, Row(categories)), el::no_vscroll | el::no_scrollbars)));
            column.push_back(VGap(10));
        }

        column.push_back(resultsView);
    }

    if (!phone)
    {
        column.push_back(VGap(10));
        column.push_back(FixedHeight(30, Row(pager)));
        column.push_back(VGap(12));
    }

    return paged();
}
} // namespace nanoq::ui
