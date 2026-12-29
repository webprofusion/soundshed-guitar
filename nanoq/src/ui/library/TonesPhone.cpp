// The Tones pages in a phone-sized window (shell/PageBar.cpp): one bar over the list. The sections,
// the folders, the filters, the account and how the list is laid out, which have rows and panes of
// their own in a larger window, open from it. As Rune's tones/phone.rs and tones_t3k/phone.rs.

#include "config/AppConfig.generated.h"
#include "ui/library/Tone3000Parts.h"
#include "ui/presets/PresetRow.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/TonesBrowse.h"

#include <algorithm>
#include <utility>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr float kFoldersPanel = 270.0f;
constexpr float kPresetFiltersPanel = 260.0f;
constexpr float kToneFiltersPanel = 300.0f;
constexpr float kPhoneSetlist = 250.0f; // the setlist beside the list
} // namespace

Shell::PageBar Shell::TonesBar()
{
    struct Entry
    {
        std::string name;
        TonesSection section;
    };

    std::vector<Entry> pages;
    std::string shown;

    for (const auto& [name, section] : {std::pair{Tr("common.communityPresets"), TonesSection::Community},
                                        std::pair{Tr("common.yourPresets"), TonesSection::Local},
                                        std::pair{Tr("common.tone3000Caps"), TonesSection::Tone3000},
                                        std::pair{Tr("library.modelsIrs"), TonesSection::ModelsIrs}})
    {
        if (TonesSectionOn(section))
        {
            pages.push_back({name, section});
        }

        if (section == mTonesSection)
        {
            shown = name;
        }
    }

    // The wordmark says whose tones these are on every one of its pages.
    const bool tone3000 = mTonesSection == TonesSection::Tone3000;
    PageBar bar;
    bar.lead.push_back(PageMenu(shown, tone3000 ? "tone3000-logo" : "",
                                tone3000 ? std::string(Tr("common.poweredBy")) + " " + Tr("common.tone3000") : shown,
                                [this, pages = std::move(pages)] {
                                    std::vector<MenuItem> items;

                                    for (const auto& page : pages)
                                    {
                                        items.push_back({page.name, page.section == mTonesSection, false,
                                                         [this, section = page.section] {
                                                             mTonesSection = section;
                                                             Mark(kPage);
                                                         }});
                                    }

                                    return items;
                                }));
    return bar;
}

// ── Community Presets ──

Ptr Shell::BuildTonesCommunityBar(std::vector<Ptr> find)
{
    const std::vector<std::pair<std::string, TonesTab>> tabs{{Tr("common.presets"), TonesTab::Presets},
                                                             {Tr("common.packs"), TonesTab::Packs},
                                                             {Tr("common.installed"), TonesTab::Installed},
                                                             {Tr("common.myContent"), TonesTab::Mine}};
    const auto shown =
        std::find_if(tabs.begin(), tabs.end(), [this](const auto& entry) { return entry.second == mTonesTab; });
    auto bar = TonesBar();
    bar.lead.push_back(BarSelect(
        shown->first,
        [this, tabs](el::rect anchor) {
            std::vector<MenuItem> items;

            for (const auto& [name, tab] : tabs)
            {
                items.push_back({name, tab == mTonesTab, false, [this, tab = tab] { PickTonesTab(tab); }});
            }

            OpenDropdown(anchor, std::move(items), 150.0f);
        },
        shown->first));
    bar.find = std::move(find);
    bar.tail.push_back(BarMore([this] {
        const auto& account = mSession.Tones().Account();
        std::vector<MenuItem> items{
            {Tr("common.refresh"), false, false,
             [this] {
                 LoadTones(false);
                 Mark(kPage);
             }},
            {Tr("common.layout"), false, true, {}},
            {Tr("common.cards"), !mTonesList, false, [this] { LayOutTones(false); }},
            {Tr("common.list"), mTonesList, false, [this] { LayOutTones(true); }},
            {Tr("common.profile"), false, true, {}},
        };

        if (mSession.Tones().HasSession())
        {
            items.push_back({account ? account->Label() : std::string(Tr("common.signedIn")), false, false,
                             [this] { OpenToneAccount(); }});
            items.push_back({Tr("common.publish"), false, false, [this] { OpenPublishPresetFlow(); }});
            items.push_back({Tr("common.createPack"), false, false, [this] { OpenPackFlow(); }});
        }
        else
        {
            items.push_back({Tr("common.signIn"), false, false, [this] { OpenToneAccount(); }});
            MenuItem note;
            note.label = Tr("toneSharing.signInToCreatePacks");
            note.note = true;
            items.push_back(std::move(note));
        }

        return items;
    }));
    return BuildPageBar(std::move(bar));
}

// ── Your Presets ──

Ptr Shell::BuildTonesLocalPhone(Ptr search)
{
    const auto folderId = PresetFolderShown();
    const auto* folder = FindPresetFolder(mState.presetFolders, folderId);
    const std::string folderName = folder != nullptr                    ? folder->name
                                   : folderId == kPresetFolderRecents   ? Tr("common.recents")
                                   : folderId == kPresetFolderFavorites ? Tr("common.favourites")
                                                                        : Tr("common.allPresets");
    const int filters =
        static_cast<int>(mPresetTags.size()) + (ActivePresetSourceFilter(mState) == PresetSourceFilter::All ? 0 : 1);
    auto setlist = BarIcon("ui-pads", Tr("common.setlist"));
    setlist->Tooltip(Tr("tones.showTheSetlistBuilder"));
    setlist->Lit(mPhoneSetlistOpen);
    setlist->onClick = [this] {
        mPhoneSetlistOpen = !mPhoneSetlistOpen;
        Mark(kPage);
    };

    auto bar = TonesBar();
    bar.lead.push_back(BarSelect(
        folderName, [this](el::rect anchor) { OpenPresetFoldersPanel(anchor); }, Tr("common.folders"), 0, 80.0f));
    bar.find = {WidthRange(90.0f, el::full_extent, Middle(FixedHeight(kBarControl, std::move(search)))),
                BarSelect(
                    Tr("common.filter"), [this](el::rect anchor) { OpenPresetFiltersPanel(anchor); },
                    Tr("common.filter"), filters)};
    bar.tail = {setlist};

    mLocal.list = MakeSlot();
    Fill(*mLocal.list, BuildPresetListContent(mLocal));
    Ptr page = Pad(10, 4, 4, 0, mLocal.list);

    if (mPhoneSetlistOpen)
    {
        const auto rule = el::share(Surface(mTheme.Border(), mTheme.Border(), 0.0f));

        if (PhoneUpright())
        {
            const float height = std::min(StageHeight() * 0.4f, 260.0f);
            page = Col({page, FixedHeight(1, rule),
                        FixedHeight(height, Pad(10, 8, 4, 0, BuildTonesSetlist(StageWidth() - 20.0f)))});
        }
        else
        {
            page = Row({page, FixedWidth(1, rule),
                        FixedWidth(kPhoneSetlist, Pad(8, 8, 4, 0, BuildTonesSetlist(kPhoneSetlist - 18.0f)))});
        }
    }

    return Col({BuildPageBar(std::move(bar)), page});
}

void Shell::OpenPresetFoldersPanel(el::rect anchor)
{
    ShowPanel(anchor, kFoldersPanel, [this](float) {
        std::vector<PanelPart> parts;
        auto rows = BuildFolderRows(mLocal, [this] { CloseOverlay(); });
        const float height = static_cast<float>(rows.size() - 1) * PresetFolderRow::Height() + 4.0f;
        parts.push_back({Col(std::move(rows)), height});
        return parts;
    });
}

void Shell::OpenPresetFiltersPanel(el::rect anchor)
{
    ShowPanel(anchor, kPresetFiltersPanel, [this](float width) {
        constexpr PresetSourceFilter kSources[] = {PresetSourceFilter::All, PresetSourceFilter::User,
                                                   PresetSourceFilter::Factory};
        constexpr PresetSort kSorts[] = {PresetSort::Name, PresetSort::Rating};
        const auto indexIn = [](const auto& values, auto value) {
            return static_cast<int>(std::find(std::begin(values), std::end(values), value) - std::begin(values));
        };
        std::vector<PanelPart> parts;
        parts.push_back(
            PanelChoices(width, Tr("common.source"), {Tr("common.all"), Tr("common.user"), Tr("common.factory")},
                         indexIn(kSources, ActivePresetSourceFilter(mState)), [this, kSources](int i) {
                             mSession.Commands().SetSetting(kPresetSourceFilterSetting,
                                                            std::string(PresetSourceFilterValue(kSources[i])));
                             RebuildPresetBrowsers();
                         }));
        parts.push_back(PanelChoices(width, Tr("common.sort"), {Tr("common.nameAZ2"), Tr("common.topRated")},
                                     indexIn(kSorts, ActivePresetSort(mState)), [this, kSorts](int i) {
                                         mSession.Commands().SetSetting(guitarfx::settings::kPresetsSort,
                                                                        std::string(PresetSortValue(kSorts[i])));
                                         RebuildPresetBrowsers();
                                     }));
        parts.push_back(PanelRow(TagFilterButton(PresetTagFilter())));
        return parts;
    });
}

// ── TONE3000 ──

Ptr Shell::BuildTone3000Bar(std::vector<Ptr> find)
{
    const auto& b = *mT3;
    const std::vector<std::string> modes{Tr("tone3000.discover"), Tr("common.search"), Tr("common.byAudio"),
                                         Tr("common.favourites")};
    const auto& shown = modes[static_cast<std::size_t>(b.mode)];
    auto bar = TonesBar();
    bar.lead.push_back(BarSelect(
        shown,
        [this, modes](el::rect anchor) {
            std::vector<MenuItem> items;

            for (std::size_t i = 0; i < modes.size(); ++i)
            {
                const auto mode = static_cast<Tone3000Mode>(i);
                items.push_back({modes[i], mT3->mode == mode, false, [this, mode] { SetTone3000Mode(mode); }});
            }

            OpenDropdown(anchor, std::move(items), 150.0f);
        },
        shown));

    if (!find.empty())
    {
        // Discover shows every kind; a search is always of one, so the button names it.
        std::string filter = Tr("common.filter");

        for (const auto& category : Tone3000Categories())
        {
            if (b.mode == Tone3000Mode::Search && b.creator.empty() && b.category == category.id)
            {
                filter = category.label;
            }
        }

        find.push_back(
            BarSelect(filter, [this](el::rect anchor) { OpenTone3000FiltersPanel(anchor); }, Tr("common.filter")));
        bar.find = std::move(find);
    }

    bar.tail.push_back(BarMore([this] {
        std::vector<MenuItem> items;
        const auto& b = *mT3;
        const bool discover = b.mode == Tone3000Mode::Discover;

        if (!b.Audio())
        {
            MenuItem refresh{Tr("common.refresh"), false, false, [this, discover] {
                                 if (discover)
                                 {
                                     LoadTone3000Discover(true);
                                 }
                                 else
                                 {
                                     BrowseTone3000(mT3->page, true);
                                 }
                             }};
            refresh.disabled = discover ? b.discover.loading : b.loading;
            items.push_back(std::move(refresh));
        }

        items.push_back({Tr("common.visitTone3000"), false, false,
                         [this] { mSession.Commands().OpenUrl(guitarfx::links::kTone3000); }});
        const auto at = !discover         ? b.fetchedAt
                        : b.discover.data ? std::optional(b.discover.data->fetchedAt)
                                          : std::nullopt;

        if (at && !b.Audio())
        {
            MenuItem note;
            note.label =
                Tr("common.updated", {{"when", DescribeTone3000ResultsAge(*at, std::chrono::system_clock::now())}});
            note.note = true;
            items.push_back(std::move(note));
        }

        return items;
    }));
    return BuildPageBar(std::move(bar));
}

void Shell::OpenTone3000FiltersPanel(el::rect anchor)
{
    // The categories and the order. Choosing one searches, as it does elsewhere.
    ShowPanel(anchor, kToneFiltersPanel, [this](float width) {
        const auto search = [this] {
            mT3->pages.clear();
            mT3->mode = Tone3000Mode::Search;
            BrowseTone3000(1, false);
        };
        std::vector<std::string> categories, sorts;
        int category = -1, sort = -1;

        for (const auto& option : Tone3000Categories())
        {
            // A creator's tones are listed whatever their gear.
            category =
                mT3->creator.empty() && mT3->category == option.id ? static_cast<int>(categories.size()) : category;
            categories.push_back(option.label);
        }

        for (const auto& option : Tone3000SortOptions())
        {
            sort = mT3->sort == option.id ? static_cast<int>(sorts.size()) : sort;
            sorts.push_back(option.label);
        }

        std::vector<PanelPart> parts;
        parts.push_back(PanelChoices(width, Tr("common.category"), categories, category, [this, search](int i) {
            mT3->category = Tone3000Categories()[static_cast<std::size_t>(i)].id;
            mT3->creator.clear();
            mT3->creatorLabel.clear();
            search();
        }));
        parts.push_back(PanelChoices(width, Tr("common.sort"), sorts, sort, [this, search](int i) {
            mT3->sort = Tone3000SortOptions()[static_cast<std::size_t>(i)].id;
            search();
        }));
        return parts;
    });
}
} // namespace nanoq::ui
