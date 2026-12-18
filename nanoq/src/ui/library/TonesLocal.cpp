// Tones > Your Presets, as the web UI's (tonesPanel/localPresets.ts, tones-local-presets.html,
// css/tones.css): the presets on this machine as a grid of cards, with Recents, Favourites, All
// Presets and the folders down the side (each with its count), and a search, a tag and a sort over
// the grid. It is a second view of the preset library, not a second library: the chooser's filter
// rules (uiclient/PresetBrowse.h), favourites and ratings; what it keeps for itself is where it is
// looking (its folder, search, tag and sort), so browsing here does not move the chooser.
//
// A card loads its preset, anywhere on it but the heart and the stars; its Load button is the same
// for the keyboard. The page stays where it is: loading is heard, not a trip to the chain. A card
// can be dragged too, onto the setlist builder down the right (TonesSetlist.cpp) or a folder.

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/library/ToneCard.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/TonesBrowse.h"

#include <algorithm>
#include <cmath>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr float kFooterHeight = 44.0f;

/// One preset as a card (.tones-local-card): its name and heart, description, folders and tags,
/// then its stars and Load. The one playing is edged in the accent and its button says Loaded;
/// the one loading is dimmed.
class LocalPresetCard final : public Pressable
{
  public:
    struct Content
    {
        std::string id, name, description, folder;
        std::vector<std::string> tags;
        int rating = 0;
        bool favourite = false, active = false, loading = false;
    };

    LocalPresetCard(const Theme& theme, Content content, float width, float height)
        : mTheme(theme), mC(std::move(content)), mWidth(width), mHeight(height)
    {
    }

    std::function<void(int rating)> onRate;
    std::function<void()> onFavourite;
    std::function<void()> onDetails;

    /// How tall a card must be for what it has in `width` (the grid's rows are as tall as their
    /// tallest card, as the web's max-content rows).
    static float HeightFor(const Content& c, float width)
    {
        const float text = width - 24.0f;
        const auto lines = [text](const std::string& s, const el::font_descr& font, float reserve) {
            const float w = MeasureTextWidth(s, font);
            return std::clamp(static_cast<int>(std::ceil(w / std::max(1.0f, text - reserve))), 1, 2);
        };
        float h = 20.0f + static_cast<float>(lines(c.name, TitleFont(), 24.0f)) * 18.0f;

        if (!c.description.empty())
        {
            h += 6.0f + static_cast<float>(lines(c.description, DescriptionFont(), 0.0f)) * 16.0f;
        }

        if (!c.folder.empty())
        {
            h += 6.0f + 14.0f;
        }

        if (!c.tags.empty())
        {
            h += 6.0f + 16.0f;
        }

        return h + kFooterHeight;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::ListItem;
        info.name = NameOr(mC.name.empty() ? std::string(Tr("common.untitledPreset2")) : mC.name);
        info.value =
            std::string(mC.loading ? Tr("library.loading") : (mC.active ? Tr("common.loaded") : "")) +
            (mC.favourite ? Tr("library.favourite2", {{"loading", std::string(mC.active || mC.loading ? ", " : "")}})
                          : std::string()) +
            (mC.rating > 0 ? (mC.active || mC.loading || mC.favourite ? ", " : "") +
                                 Tr("common.starRating", {{"count", mC.rating}})
                           : std::string());
        info.selected = mC.active;
        return info;
    }

    // 0 to 5 rate it, F favourites it, as the heart and the stars do.
    bool key(const el::context& ctx, el::key_info k) override
    {
        if (k.action == el::key_action::press && (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) == 0)
        {
            if (onRate && k.key >= el::key_code::_0 && k.key <= el::key_code::_5)
            {
                onRate(static_cast<int>(k.key) - static_cast<int>(el::key_code::_0));
                return true;
            }

            if (onFavourite && k.key == el::key_code::f)
            {
                onFavourite();
                return true;
            }
        }

        return Pressable::key(ctx, k);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, mHeight}, {mWidth, mHeight}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        constexpr float kRadius = 12.0f;
        const el::rect footer{b.left, b.bottom - kFooterHeight, b.right, b.bottom};

        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(b, kRadius);
            cnv.clip();
            cnv.fill_style(mTheme.Card());
            cnv.fill_rect(b);

            cnv.fill_style(mTheme.Text().opacity(0.03f));
            cnv.fill_rect(footer);
        }

        cnv.fill_style(mTheme.Border().opacity(0.6f));
        cnv.fill_rect(el::rect{b.left, footer.top, b.right, footer.top + 1.0f});

        // The name (two lines at most) and the heart at its right.
        const float x = b.left + 12.0f, w = b.width() - 24.0f;
        float y = b.top + 10.0f;
        const auto heart = HeartRect(b);
        const auto titleFont = TitleFont();

        for (const auto& line : tone_cards::Wrap(
                 cnv, mC.name.empty() ? std::string(Tr("common.untitledPreset2")) : mC.name, titleFont, w - 24.0f, 2))
        {
            FillText(cnv, line, titleFont, mTheme.Ink(), el::rect{x, y, x + w - 24.0f, y + 18.0f}, HAlign::Left);
            y += 18.0f;
        }

        DrawHeart(cnv, heart);

        if (!mC.description.empty())
        {
            y += 6.0f;

            for (const auto& line : tone_cards::Wrap(cnv, mC.description, DescriptionFont(), w, 2))
            {
                FillText(cnv, line, DescriptionFont(), mTheme.TextSecondary(), el::rect{x, y, x + w, y + 16.0f},
                         HAlign::Left);
                y += 16.0f;
            }
        }

        if (!mC.folder.empty())
        {
            y += 6.0f;
            const auto font = Font(Weight::Regular).size(11.0f);
            FillText(cnv, Ellipsize(cnv, mC.folder, font, w), font, mTheme.TextMuted(),
                     el::rect{x, y, x + w, y + 14.0f}, HAlign::Left);
            y += 14.0f;
        }

        if (!mC.tags.empty())
        {
            y += 6.0f;
            const auto font = Font(Weight::Regular).size(9.5f);
            float tx = x;

            for (const auto& tag : mC.tags)
            {
                const float tw = MeasureTextWidth(tag, font) + 12.0f;

                if (tx + tw > x + w)
                {
                    break;
                }

                const el::rect chip{tx, y, tx + tw, y + 16.0f};
                cnv.fill_style(mTheme.Accent().opacity(0.12f));
                cnv.fill_round_rect(chip, 8.0f);
                FillText(cnv, tag, font, mTheme.TextSecondary(), chip, HAlign::Centre);
                tx += tw + 4.0f;
            }
        }

        // The stars and Load.
        for (int i = 0; i < 5; ++i)
        {
            FillStar(cnv, StarRect(b, i),
                     i < mC.rating ? mTheme.Accent() : mTheme.TextMuted().opacity(mHover ? 0.65f : 0.4f));
        }

        const auto details = DetailsRect(b);
        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(details.inset(0.5f, 0.5f), 6.0f);
        FillText(cnv, Tr("common.details"), Font(Weight::SemiBold).size(10.5f), mTheme.TextSecondary(), details,
                 HAlign::Centre);

        const auto load = LoadRect(b);
        const std::string label =
            mC.loading ? Tr("common.loading") : (mC.active ? Tr("common.loaded") : Tr("common.load"));

        if (mC.active)
        {
            cnv.stroke_style(mTheme.Accent());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(load.inset(0.5f, 0.5f), 6.0f);
        }
        else
        {
            cnv.fill_style(mTheme.AccentFill().opacity(mC.loading ? 0.6f : 1.0f));
            cnv.fill_round_rect(load, 6.0f);
        }

        FillText(cnv, label, Font(Weight::SemiBold).size(11.0f), mC.active ? mTheme.Ink() : mTheme.OnAccent(), load,
                 HAlign::Centre);

        // The edge: the theme accent for the one playing, a muted accent under the pointer.
        if (mC.active)
        {
            cnv.stroke_style(mTheme.Accent());
            cnv.line_width(2.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), kRadius);
        }
        else
        {
            cnv.stroke_style(mHover ? mTheme.Accent().opacity(0.55f) : mTheme.Border());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b, kRadius);
        }

        if (mC.loading)
        {
            cnv.fill_style(mTheme.Card().opacity(0.3f));
            cnv.fill_round_rect(b, kRadius);
        }
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state == el::mouse_button::left)
        {
            const auto b = ctx.bounds.inset(0.5f, 0.5f);

            if (HeartRect(b).inset(-4.0f, -4.0f).includes(btn.pos))
            {
                if (!btn.down && onFavourite)
                {
                    onFavourite();
                }

                return true;
            }

            if (DetailsRect(b).inset(-2.0f, -4.0f).includes(btn.pos))
            {
                if (!btn.down && onDetails)
                {
                    onDetails();
                }

                return true;
            }

            for (int i = 0; i < 5; ++i)
            {
                if (StarRect(b, i).inset(-2.0f, -8.0f).includes(btn.pos))
                {
                    // Clicking the rating it has clears it, as in the chooser.
                    if (!btn.down && onRate)
                    {
                        onRate(i + 1 == mC.rating ? 0 : i + 1);
                    }

                    return true;
                }
            }
        }

        return Pressable::click(ctx, btn);
    }

  private:
    static el::font_descr TitleFont()
    {
        return Font(Weight::SemiBold).size(14.0f);
    }

    static el::font_descr DescriptionFont()
    {
        return Font(Weight::Regular).size(12.0f);
    }

    [[nodiscard]] el::rect HeartRect(const el::rect& b) const
    {
        const float top = b.top + 10.0f;
        return el::rect{b.right - 12.0f - 18.0f, top, b.right - 12.0f, top + 18.0f};
    }

    /// The heart (.tones-local-card-fav): filled in the favourite colour when it is one.
    void DrawHeart(el::canvas& cnv, const el::rect& r) const
    {
        const float cx = (r.left + r.right) * 0.5f, s = r.width() * 0.5f;
        const float top = r.top + s * 0.55f;
        cnv.begin_path();
        cnv.move_to(el::point{cx, r.bottom - s * 0.2f});
        cnv.bezier_curve_to(el::point{cx - s * 1.1f, top + s * 0.55f}, el::point{cx - s * 0.75f, r.top - s * 0.05f},
                            el::point{cx, top});
        cnv.bezier_curve_to(el::point{cx + s * 0.75f, r.top - s * 0.05f}, el::point{cx + s * 1.1f, top + s * 0.55f},
                            el::point{cx, r.bottom - s * 0.2f});
        cnv.close_path();

        if (mC.favourite)
        {
            cnv.fill_style(mTheme.PresetFavorite());
            cnv.fill();
        }
        else
        {
            cnv.stroke_style(mHover ? mTheme.PresetFavorite() : mTheme.TextMuted());
            cnv.line_width(1.3f);
            cnv.stroke();
        }
    }

    [[nodiscard]] el::rect StarRect(const el::rect& b, int index) const
    {
        const float left = b.left + 12.0f + static_cast<float>(index) * 16.0f;
        const float mid = b.bottom - kFooterHeight * 0.5f;
        return el::rect{left, mid - 6.5f, left + 13.0f, mid + 6.5f};
    }

    [[nodiscard]] el::rect DetailsRect(const el::rect& b) const
    {
        const auto load = LoadRect(b);
        return el::rect{load.left - 6.0f - 54.0f, load.top, load.left - 6.0f, load.bottom};
    }

    [[nodiscard]] el::rect LoadRect(const el::rect& b) const
    {
        const float mid = b.bottom - kFooterHeight * 0.5f;
        return el::rect{b.right - 12.0f - 68.0f, mid - 13.0f, b.right - 12.0f, mid + 13.0f};
    }

    const Theme& mTheme;
    Content mC;
    float mWidth, mHeight;
};

std::string FolderName(const std::string& id)
{
    if (id == kPresetFolderRecents)
    {
        return Tr("common.recents");
    }

    if (id == kPresetFolderFavorites)
    {
        return Tr("common.favourites");
    }

    return Tr("common.allPresets");
}
} // namespace

std::string Shell::TonesLocalSignature() const
{
    // The typed search is left out: it refills the grid alone (RefillTonesLocalGrid).
    std::string s = mLocalFolder + "|" + mLocalTag + "|" + (mLocalByRating ? "r" : "n") + "|" +
                    PresetSourceFilterValue(ActivePresetSourceFilter(mState)) + "|" + mState.activePresetId + "|" +
                    mLoadingPresetId + "|" + (mWide ? "W" : "") +
                    std::to_string(static_cast<int>(ViewSize().x / 32.0f)) + "|" +
                    std::to_string(mState.presetList.size());

    for (const auto& p : mState.presetList)
    {
        s += "|" + p.id + ":" + p.name + ":" + std::to_string(p.tags.size());
    }

    for (const auto& id : mState.presetFavorites)
    {
        s += "|f" + id;
    }

    s += "|" + mState.presetRatings.dump();
    s += "|" + TonesSetlistSignature();

    for (const auto& id : mState.presetRecents)
    {
        s += "|r" + id;
    }

    for (const auto& [folder, depth] : FlattenPresetFolders(mState.presetFolders))
    {
        s += "|d" + folder->id + ":" + folder->name + ":" + std::to_string(folder->presetIds.size());
    }

    return s;
}

void Shell::RefillTonesLocalGrid()
{
    if (!mLocalGridSlot || mLocalGridWidth <= 0.0f)
    {
        return;
    }

    const bool compact = !mWide;
    const float gap = compact ? 8.0f : 12.0f;
    const float minWidth = compact ? 190.0f : 230.0f;
    const float width = mLocalGridWidth;

    PresetQuery query;
    query.folderId = mLocalFolder;
    query.source = ActivePresetSourceFilter(mState);
    const auto inFolder = FilterPresets(mState, query);
    query.text = mLocalQuery;

    if (!mLocalTag.empty())
    {
        query.tags = {mLocalTag};
    }

    const auto presets = SortLocalPresets(mState, FilterPresets(mState, query),
                                          mLocalByRating ? LocalPresetSort::Rating : LocalPresetSort::Name,
                                          mLocalFolder == kPresetFolderRecents);

    if (mLocalSummarySlot)
    {
        auto summary = std::make_shared<Text>(mTheme, DescribePresetCount(presets.size(), inFolder.size()), 11.0f);
        summary->Colour(mTheme.TextMuted()).Alignment(Text::Align::Right);
        Fill(*mLocalSummarySlot, summary);
    }

    // When the card was clicked: it is the one loading until it is the one playing.
    if (!mLoadingPresetId.empty() && mLoadingPresetId == mState.activePresetId)
    {
        mLoadingPresetId.clear();
    }

    if (presets.empty())
    {
        std::string message;
        std::vector<Ptr> extra;

        if (!inFolder.empty())
        {
            message = Tr("common.noPresetsMatchThisSearch");
        }
        else if (mLocalFolder == kPresetFolderFavorites)
        {
            message = Tr("common.noFavouritesYetUseThe");
        }
        else if (mLocalFolder == kPresetFolderRecents)
        {
            message = Tr("common.presetsYouLoadWillShow");
        }
        else if (mLocalFolder != kPresetFolderAll)
        {
            message = Tr("common.thisFolderIsEmpty");
        }
        else
        {
            message = Tr("common.noPresetsOnThisMachine");

            // The way to some, where tone sharing is on (.tones-local-empty's button).
            if (TonesSectionOn(TonesSection::Community))
            {
                auto browse = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                browse->Size(210, 30).Label(Tr("common.browseCommunityPresets"), 11.0f);
                browse->onClick = [this] {
                    mTonesSection = TonesSection::Community;
                    Mark(kPage);
                };
                extra.push_back(VGap(10));
                extra.push_back(FixedHeight(30, Row({Stretch(), browse, Stretch()})));
            }
        }

        auto text = std::make_shared<Text>(mTheme, message, 12.0f);
        text->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
        std::vector<Ptr> column{VGap(28), FixedHeight(20, text)};
        column.insert(column.end(), extra.begin(), extra.end());
        Fill(*mLocalGridSlot, Col(column));
        return;
    }

    const int columns = std::max(1, static_cast<int>((width + gap) / (minWidth + gap)));
    const float cardWidth = (width - static_cast<float>(columns - 1) * gap) / static_cast<float>(columns);
    std::vector<Ptr> rows;

    for (std::size_t i = 0; i < presets.size(); i += static_cast<std::size_t>(columns))
    {
        std::vector<LocalPresetCard::Content> contents;

        for (std::size_t j = i; j < std::min(presets.size(), i + static_cast<std::size_t>(columns)); ++j)
        {
            const auto& p = presets[j];
            LocalPresetCard::Content c;
            c.id = p.id;
            c.name = p.name;
            c.description = p.description;
            c.folder = PresetFolderPath(mState.presetFolders, p.id);
            c.tags = p.tags;
            c.rating = PresetRating(mState, p.id);
            c.favourite = IsPresetFavorite(mState, p.id);
            c.active = p.id == mState.activePresetId;
            c.loading = p.id == mLoadingPresetId;
            contents.push_back(std::move(c));
        }

        float height = 0.0f;

        for (const auto& c : contents)
        {
            height = std::max(height, LocalPresetCard::HeightFor(c, cardWidth));
        }

        std::vector<Ptr> row;

        for (auto& c : contents)
        {
            const auto id = c.id, name = c.name;
            const bool favourite = c.favourite;
            auto card = std::make_shared<LocalPresetCard>(mTheme, std::move(c), cardWidth, height);
            card->onClick = [this, id, name] {
                // As the chooser's, it asks first when the chain playing has unsaved changes; the
                // page stays put. The card shows "Loading..." only once the load is on its way:
                // Cancel leaves it as it was.
                ConfirmDiscardThen(
                    Tr("common.load2", {{"name", (name.empty() ? std::string(Tr("presets.thisPreset")) : name)}}),
                    [this, id] {
                        if (id != mState.activePresetId)
                        {
                            mLoadingPresetId = id;
                            Mark(kPage);
                        }

                        mSession.Commands().LoadPreset(id);
                    });
            };
            card->onRate = [this, id](int rating) { mSession.Commands().SetPresetRating(id, rating); };
            card->onFavourite = [this, id, favourite] { mSession.Commands().SetPresetFavorite(id, !favourite); };
            card->onDetails = [this, id] { OpenLocalPresetDetail(id); };

            if (!row.empty())
            {
                row.push_back(HGap(gap));
            }

            // Dragged onto the setlist builder's pads, or a folder (presets/drag.ts).
            LibraryDrag drag;
            drag.what = LibraryDrag::What::Preset;
            drag.id = id;
            drag.name = name.empty() ? std::string(Tr("common.untitledPreset2")) : name;
            row.push_back(LibraryDragSource(std::move(drag), card));
        }

        row.push_back(Stretch());

        if (!rows.empty())
        {
            rows.push_back(VGap(gap));
        }

        rows.push_back(FixedHeight(height, Row(row)));
    }

    Fill(*mLocalGridSlot, Col(rows));
}

Ptr Shell::BuildTonesLocal()
{
    // A folder deleted while this looked at it falls back to All Presets.
    if (mLocalFolder != kPresetFolderAll && mLocalFolder != kPresetFolderFavorites &&
        mLocalFolder != kPresetFolderRecents && FindPresetFolder(mState.presetFolders, mLocalFolder) == nullptr)
    {
        mLocalFolder = kPresetFolderAll;
    }

    // The side list: Recents, Favourites, All Presets, then the folders, nested ones stepped in,
    // each with how many presets it holds. Always a vertical treeview, never a horizontal strip.
    SectionNav nav;
    nav.top = 12.0f;
    nav.scrollItems = true;
    nav.alwaysTree = true;
    const PresetSourceFilter sourceFilter = ActivePresetSourceFilter(mState);
    const auto count = [this, sourceFilter](const std::string& folderId) {
        PresetQuery query;
        query.folderId = folderId;
        query.source = sourceFilter;
        return std::to_string(FilterPresets(mState, query).size());
    };
    const auto choose = [this](const std::string& folderId) {
        return [this, folderId] {
            if (mLocalFolder == folderId)
            {
                return;
            }

            mLocalFolder = folderId;
            Mark(kPage);
        };
    };

    for (const auto* id : {kPresetFolderRecents, kPresetFolderFavorites, kPresetFolderAll})
    {
        nav.items.push_back({FolderName(id), mLocalFolder == id, choose(id), count(id), 0});
    }

    for (const auto& [folder, depth] : FlattenPresetFolders(mState.presetFolders))
    {
        nav.items.push_back({folder->name, mLocalFolder == folder->id, choose(folder->id), count(folder->id), depth});
    }

    // The toolbar (.tones-local-toolbar): the search, a tag (only when a preset here has one) and
    // the sort, with the count at the right.
    PresetQuery folderQuery;
    folderQuery.folderId = mLocalFolder;
    folderQuery.source = sourceFilter;
    const auto tags = CollectPresetTags(FilterPresets(mState, folderQuery));

    // A tag no preset in this folder carries any more stops filtering.
    if (!mLocalTag.empty() && std::find(tags.begin(), tags.end(), mLocalTag) == tags.end())
    {
        mLocalTag.clear();
    }

    if (!mLocalSearchBox)
    {
        auto [element, box] = el::input_box(Tr("common.searchPresets"), Font(Weight::Regular), 1.0f);
        mLocalSearchBox = box;
        mLocalSearchElement = el::share(std::move(element));
        mLocalSearchBox->on_text = [this](std::string_view text) {
            mLocalQuery = std::string(text);
            RefillTonesLocalGrid();
            mSession.View().layout();
            mSession.View().refresh();
        };
        mLocalSearchBox->on_enter = [](std::string_view) { return true; };
    }

    // The search keeps its focus while the page is rebuilt round it.
    if (mLocalSearchBox->is_focus())
    {
        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), box = std::weak_ptr(mLocalSearchBox)] {
            const auto field = box.lock();

            if (alive.lock() && field && field == mLocalSearchBox)
            {
                FocusInView(mSession.View(), *field);
            }
        });
    }

    struct ToolbarItem
    {
        Ptr element;
        float minWidth;
        bool stretch = false;
    };

    std::vector<ToolbarItem> toolbarItems;
    toolbarItems.push_back({WidthRange(140.0f, el::full_extent, mLocalSearchElement), 140.0f, true});

    const auto sourceBtn = [this, sourceFilter](const char* label, float width, PresetSourceFilter value) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        b->Size(width, 30).Label(label, 11.0f).Lit(sourceFilter == value);
        b->AccessName(std::string(Tr("common.filterPresets")) + label);
        b->onClick = [this, value] {
            if (ActivePresetSourceFilter(mState) != value)
            {
                mSession.Commands().SetSetting(kPresetSourceFilterSetting, std::string(PresetSourceFilterValue(value)));
                Mark(kPage);
            }
        };
        return b;
    };
    Ptr sourceGroup = FixedWidth(134.0f, Row({sourceBtn(Tr("common.all"), 34.0f, PresetSourceFilter::All), HGap(2),
                                              sourceBtn(Tr("common.user"), 42.0f, PresetSourceFilter::User), HGap(2),
                                              sourceBtn(Tr("common.factory"), 54.0f, PresetSourceFilter::Factory)}));
    toolbarItems.push_back({std::move(sourceGroup), 134.0f});

    if (!tags.empty())
    {
        auto tag = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        tag->Size(130, 30).Label(mLocalTag.empty() ? std::string(Tr("common.allTags")) : mLocalTag, 11.0f).Caret(true);
        tag->AccessName(Tr("common.filterPresetsByTag"));
        tag->onClick = [this, tags, t = tag.get()] {
            std::vector<MenuItem> items{{Tr("common.allTags"), mLocalTag.empty(), false, [this] {
                                             mLocalTag.clear();
                                             Mark(kPage);
                                         }}};

            for (const auto& name : tags)
            {
                items.push_back({name, mLocalTag == name, false, [this, name] {
                                     mLocalTag = name;
                                     Mark(kPage);
                                 }});
            }

            OpenDropdown(t->Bounds(), std::move(items), 170.0f);
        };
        toolbarItems.push_back({std::move(tag), 130.0f});
    }

    auto sort = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    sort->Size(120, 30).Label(mLocalByRating ? Tr("common.topRated") : Tr("common.nameAZ2"), 11.0f).Caret(true);
    sort->AccessName(Tr("common.sortPresets"));
    sort->onClick = [this, s = sort.get()] {
        OpenDropdown(s->Bounds(),
                     {{Tr("common.nameAZ2"), !mLocalByRating, false,
                       [this] {
                           mLocalByRating = false;
                           Mark(kPage);
                       }},
                      {Tr("common.topRated"), mLocalByRating, false,
                       [this] {
                           mLocalByRating = true;
                           Mark(kPage);
                       }}},
                     150.0f);
    };
    toolbarItems.push_back({std::move(sort), 120.0f});

    mLocalSummarySlot = MakeSlot();
    const float summaryWidth = mWide ? 110.0f : 90.0f;
    toolbarItems.push_back({FixedWidth(summaryWidth, mLocalSummarySlot), summaryWidth});

    // The setlist builder's button (.tones-local-setlist-toggle): lit while it shows.
    const bool setlistShown = TonesSetlistShown();
    auto setlistToggle = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    setlistToggle->Size(74, 30).Label(Tr("common.setlist"), 11.0f).Lit(setlistShown);
    setlistToggle->AccessName(Tr("common.setlistBuilder"));
    setlistToggle->onClick = [this, setlistShown] {
        mSession.Commands().SetSetting(guitarfx::settings::kTonesLocalSetlistPanel, !setlistShown);
        Mark(kPage);
    };
    toolbarItems.push_back({std::move(setlistToggle), 74.0f});

    // The folder treeview stays on the left down to 480 px wide (matching SectionNav.cpp); only
    // narrower than that does it stack vertically above the cards.
    float navTotalWidth = 0.0f;

    if (mWide)
    {
        navTotalWidth = 245.0f;
    }
    else if (StageWidth() >= 480.0f)
    {
        nav.sideWidth = StageWidth() >= 760.0f ? 180.0f : 160.0f;
        navTotalWidth = nav.sideWidth + 1.0f;
    }

    const float contentWidth = StageWidth() - navTotalWidth;
    const float padLeft = mWide ? 14.0f : metrics::kPagePad;
    const float available = contentWidth - padLeft - 14.0f;

    // Keep the setlist builder on the right whenever the preset list still has room for cards
    // (at least 230 px + scrollbar gutter) beside a 240-300 px setlist column.
    constexpr float kMinListWidth = 230.0f;
    constexpr float kMinSetlistWidth = 240.0f;
    const float setlistMaxRoom = available - kMinListWidth - 14.0f - 13.0f;
    const bool setlistBeside = setlistShown && setlistMaxRoom >= kMinSetlistWidth;
    const float preferredSetlist = contentWidth >= 900.0f ? 300.0f : 260.0f;
    const float kSetlistWidth = setlistBeside ? std::min(preferredSetlist, setlistMaxRoom) : 0.0f;
    const float mainInnerWidth = std::max(140.0f, available - (setlistBeside ? kSetlistWidth + 13.0f : 0.0f));
    mLocalGridWidth = std::max(120.0f, mainInnerWidth - 14.0f);
    mLocalGridSlot = MakeSlot();
    RefillTonesLocalGrid();

    // Pack the toolbar controls into rows that fit mainInnerWidth (as CSS flex-wrap: wrap), so a
    // narrower main column beside the setlist wraps the toolbar instead of forcing the setlist below.
    std::vector<Ptr> toolbarRows;
    std::vector<Ptr> currentRow;
    float currentRowWidth = 0.0f;
    bool currentRowHasStretch = false;

    const auto flushRow = [&] {
        if (currentRow.empty())
        {
            return;
        }

        if (!currentRowHasStretch)
        {
            currentRow.push_back(Stretch());
        }

        if (!toolbarRows.empty())
        {
            toolbarRows.push_back(VGap(6));
        }

        toolbarRows.push_back(FixedHeight(30, Row(std::move(currentRow))));
        currentRow.clear();
        currentRowWidth = 0.0f;
        currentRowHasStretch = false;
    };

    for (auto& item : toolbarItems)
    {
        const float gap = currentRow.empty() ? 0.0f : 8.0f;

        if (!currentRow.empty() && currentRowWidth + gap + item.minWidth > mainInnerWidth)
        {
            flushRow();
        }

        if (!currentRow.empty())
        {
            currentRow.push_back(HGap(8));
            currentRowWidth += 8.0f;
        }

        currentRow.push_back(std::move(item.element));
        currentRowWidth += item.minWidth;
        currentRowHasStretch = currentRowHasStretch || item.stretch;
    }

    flushRow();

    // A heart, a rating or a load rebuilds the page where it was; another folder, tag or sort
    // starts at the top.
    if (auto key = mLocalFolder + "|" + mLocalTag + "|" + (mLocalByRating ? "r" : "n") + "|" +
                   std::string(PresetSourceFilterValue(ActivePresetSourceFilter(mState)));
        key != mLocalScrollKey)
    {
        mLocalScroll.reset();
        mLocalScrollKey = std::move(key);
    }

    auto grid = AnchoredVScroll(Pad(0, 1, 4, 16, mLocalGridSlot), mLocalScroll);
    const float top = mWide ? 12.0f : metrics::kPagePadTop;
    Ptr body = grid;

    if (setlistShown && !setlistBeside)
    {
        body = Col({grid, VGap(10), FixedHeight(320, BuildTonesSetlist(mLocalGridWidth))});
    }

    std::vector<Ptr> mainCol = std::move(toolbarRows);
    mainCol.push_back(VGap(10));
    mainCol.push_back(std::move(body));
    Ptr main = Pad(padLeft, top, 14, 0, Col(std::move(mainCol)));

    if (setlistBeside)
    {
        // Down the right, a rule between it and the cards (.tones-setlist-builder's border).
        auto rule = el::share(Surface(mTheme.Border(), mTheme.Border(), 0.0f));
        main = Row({main, Pad(0, top, 0, 16, FixedWidth(1, rule)), HGap(12),
                    FixedWidth(kSetlistWidth, Pad(0, top, 14, 0, BuildTonesSetlist(kSetlistWidth - 14.0f)))});
    }

    return WithSectionNav(std::move(nav), main);
}
} // namespace nanoq::ui
