// Tones > Models & IRs (ModelsIrsPage.h): the toolbar and its menus, the count, the chips row and
// a folder source's path. One grammar for every source: search, Kind, the heart, Tags, Sort,
// Filters and the tools menu.

#include "config/AppConfig.generated.h"
#include "ui/library/ModelsIrsPage.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <cctype>

namespace nanoq::ui
{
using namespace resource_browser;
using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;
namespace mi = guitarfx::uiclient::models_irs;

namespace
{
std::string Lowered(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
}

/// The sorts, as the Sort list and its button name them.
struct SortChoice
{
    const char* label;
    const char* value;
    bool libraryOnly;
};

const auto& Sorts()
{
    static const SortChoice kSorts[] = {{Tr("common.nameAZ"), "name", false},
                                        {Tr("library.newestFirst"), "recent", false},
                                        {Tr("library.largestFirst"), "size", false},
                                        {Tr("common.creator"), "creator", true},
                                        {Tr("library.inUseFirst"), "used", true}};
    return kSorts;
}

std::string StatusLabel(const std::string& status)
{
    return status == "used"           ? Tr("common.inUse2")
           : status == "unused"       ? Tr("common.unused")
           : status == "missing"      ? Tr("library.fileNotFound")
           : status == "inLibrary"    ? Tr("common.inLibrary")
           : status == "notInLibrary" ? Tr("library.notInLibrary")
           : status == "offline"      ? Tr("library.driveNotConnected")
                                      : std::string();
}

std::string SourceName(const std::string& source)
{
    return source == "built-in"   ? Tr("library.builtIn")
           : source == "local"    ? Tr("library.local")
           : source == "tone3000" ? "Tone3000"
           : source == "imported" ? Tr("common.imported2")
                                  : source;
}
} // namespace

// ── The toolbar ──

Ptr ModelsIrsPage::SourceButton()
{
    // The compact layout's rail: one button naming the source, at the start of the toolbar.
    return s.ToolSelect(
        SourceLabel(), true, [this](el::rect anchor) { OpenSourceMenu(anchor); }, 0, Tr("common.source"));
}

Ptr ModelsIrsPage::BuildToolbar()
{
    const auto& theme = s.mTheme;
    const bool library = LibrarySource();

    if (!mSearchBox)
    {
        auto [element, box] = el::input_box(Tr("library.searchModelsAndIrs"), Font(Weight::Regular), 1.0f);
        mSearchBox = box;
        mSearchElement = el::share(std::move(element));

        if (!mFilter.query.empty())
        {
            mSearchBox->set_text(mFilter.query);
        }

        mSearchBox->on_text = [this](std::string_view typed) { SetSearch(std::string(typed)); };
    }

    auto search = Over(PadXY(10, 0, Middle(mSearchElement)), el::share(Surface(theme.Input(), theme.Border(), 6.0f)));
    std::vector<Ptr> tools;
    const auto add = [&tools](Ptr tool) {
        if (!tools.empty())
        {
            tools.push_back(HGap(6));
        }

        tools.push_back(Middle(std::move(tool)));
    };
    const bool kindSet = mFilter.type != "all" || mFilter.category != "all";
    add(s.ToolSelect(
        mi::KindButtonLabel(mFilter.type, mFilter.category), kindSet, [this](el::rect anchor) { OpenKindMenu(anchor); },
        0, Tr("common.kind")));

    // Implied on Favourites, where it is not shown.
    if (mSource != Source::Favourites)
    {
        auto heart = std::make_shared<IconButton>(
            theme, s.mIcons, mFilter.favoritesOnly ? "ui-heart-filled" : "ui-heart", IconButton::Look::Boxed);
        heart->Size(30, 26).Lit(mFilter.favoritesOnly);
        heart->Tooltip(mFilter.favoritesOnly ? Tr("library.showingFavouritesOnly") : Tr("common.favouritesOnly"));
        heart->AccessName(Tr("common.favouritesOnly"));
        heart->onClick = [this] {
            mFilter.favoritesOnly = !mFilter.favoritesOnly;
            ViewChanged();
        };
        add(heart);
    }

    add(s.ToolSelect(
        Tr("common.tags"), !mFilter.tags.empty(), [this](el::rect anchor) { OpenTagsPanel(anchor); },
        static_cast<int>(mFilter.tags.size())));

    std::string sortLabel = Sorts()[0].label;

    for (const auto& sort : Sorts())
    {
        if (mFilter.sort == sort.value && (library || !sort.libraryOnly))
        {
            sortLabel = sort.label;
        }
    }

    add(s.ToolSelect(sortLabel, false, [this](el::rect anchor) { OpenSortMenu(anchor); }, 0, Tr("common.sort")));
    add(s.ToolSelect(
        Tr("common.filters"), FiltersSet() > 0, [this](el::rect anchor) { OpenFiltersMenu(anchor); }, FiltersSet()));
    auto more = std::make_shared<IconButton>(theme, s.mIcons, "ui-more", IconButton::Look::Boxed);
    more->Size(30, 26);
    more->Tooltip(Tr("common.tools"));
    more->AccessName(Tr("common.tools"));
    more->onClick = [this, button = more.get()] { OpenToolsMenu(button->Bounds()); };
    add(more);

    const Ptr source = s.mWide ? Ptr() : SourceButton();

    auto count = Middle(mCountSlot);

    // One row where it fits; else the search over the controls.
    if (MainWidth() >= (s.mWide ? 640.0f : 760.0f))
    {
        std::vector<Ptr> row;

        if (source)
        {
            row.push_back(Middle(source));
            row.push_back(HGap(8));
        }

        row.push_back(Stretch(search, 1.0));
        row.push_back(HGap(8));
        row.insert(row.end(), tools.begin(), tools.end());
        row.push_back(HGap(12));
        row.push_back(count);
        return FixedHeight(32, Row(row));
    }

    std::vector<Ptr> top;

    if (source)
    {
        top.push_back(Middle(source));
        top.push_back(HGap(8));
    }

    top.push_back(Stretch(search, 1.0));
    top.push_back(HGap(10));
    top.push_back(count);
    tools.push_back(Stretch());
    return Col({FixedHeight(32, Row(top)), VGap(6), FixedHeight(30, Row(tools))});
}

Ptr ModelsIrsPage::BuildCount()
{
    std::string text;

    if (!LibrarySource() && !AllSource() && IndexView())
    {
        // The engine's total, whatever part of it has been fetched.
        text = mPages.answered ? mi::Grouped(mPages.total > 0 ? mPages.total : static_cast<int>(mPages.files.size()))
                               : std::string();
    }
    else
    {
        text = mi::CountLabel(mShown, mTotal);
    }

    auto count = std::make_shared<Text>(s.mTheme, text, 11.0f, Weight::Medium);
    count->Colour(s.mTheme.TextSecondary());
    count->Fixed(true);
    return count;
}

int ModelsIrsPage::FiltersSet() const
{
    if (LibrarySource())
    {
        return (mFilter.type != "ir" && mFilter.architecture != "all" ? 1 : 0) + (mFilter.source != "all" ? 1 : 0) +
               (mFilter.usage != "all" ? 1 : 0);
    }

    return mFolderStatus.empty() ? 0 : 1;
}

bool ModelsIrsPage::AnythingFiltered() const
{
    return !mFilter.query.empty() || mFilter.type != "all" || mFilter.category != "all" || mFilter.favoritesOnly ||
           !mFilter.tags.empty() || !mCopiesKey.empty() ||
           (LibrarySource() ? (mFilter.creator != "all" || FiltersSet() > 0) : !mFolderStatus.empty());
}

void ModelsIrsPage::ClearChips()
{
    mFilter.tags.clear();
    mFilter.creator = "all";
    mFilter.usage = "all";
    mFilter.architecture = "all";
    mFilter.source = "all";
    mFolderStatus.clear();
    mCopiesKey.clear();
    mCopiesName.clear();
}

void ModelsIrsPage::ResetFilters()
{
    const auto sort = mFilter.sort;
    mFilter = Filter{};
    mFilter.sort = sort;
    mFolderStatus.clear();
    mCopiesKey.clear();
    mCopiesName.clear();

    if (mSearchBox)
    {
        mSearchBox->set_text("");
    }

    ViewChanged(kAll);
}

// ── Kind, Sort, Filters ──

void ModelsIrsPage::OpenKindMenu(el::rect anchor)
{
    const auto options = mi::AggregatedKindOptions(s.mState);
    std::vector<MenuItem> items;

    for (const auto& option : options)
    {
        const bool chosen = option.category == "all"
                                ? (mFilter.category == "all" && mFilter.type == option.type)
                                : (mFilter.category != "all" && mi::SameCategory(mFilter.category, option.category));
        std::string label = (option.indent ? "      " : "") + option.label + " (" + mi::Grouped(option.count) + ")";

        items.push_back({label, chosen, false, [this, option] {
                             mFilter.type = option.type;
                             mFilter.category = option.category;

                             if (option.type == "ir")
                             {
                                 mFilter.architecture = "all";
                             }

                             ViewChanged();
                         }});
    }

    s.OpenDropdown(anchor, std::move(items), 200.0f);
}

void ModelsIrsPage::OpenSortMenu(el::rect anchor)
{
    const bool library = LibrarySource();
    std::vector<MenuItem> items;
    bool any = false;

    for (const auto& sort : Sorts())
    {
        any = any || (mFilter.sort == sort.value && (library || !sort.libraryOnly));
    }

    for (const auto& sort : Sorts())
    {
        if (sort.libraryOnly && !library)
        {
            continue;
        }

        const bool chosen = any ? mFilter.sort == sort.value : std::string(sort.value) == "name";
        items.push_back({sort.label, chosen, false, [this, value = std::string(sort.value)] {
                             mFilter.sort = value;
                             ViewChanged();
                         }});
    }

    s.OpenDropdown(anchor, std::move(items), 170.0f);
}

void ModelsIrsPage::OpenFiltersMenu(el::rect anchor)
{
    const bool library = LibrarySource();
    const auto choice = [this](const std::string& label, bool chosen, std::function<void()> set) {
        return MenuItem{label, chosen, false, [this, set = std::move(set)] {
                            set();
                            ViewChanged();
                        }};
    };
    std::vector<MenuItem> first, second, third;

    if (library)
    {
        if (mFilter.type != "ir")
        {
            first.push_back({Tr("common.architecture"), false, true, {}});

            for (const auto& [label, value] :
                 {std::pair{Tr("common.any"), "all"}, std::pair{"A1", "A1"}, std::pair{"A2", "A2"}})
            {
                first.push_back(choice(label, mFilter.architecture == value,
                                       [this, value = std::string(value)] { mFilter.architecture = value; }));
            }
        }

        first.push_back({Tr("common.status"), false, true, {}});

        for (const auto& [label, value] :
             {std::pair{Tr("common.any"), "all"}, std::pair{Tr("common.inUse2"), "used"},
              std::pair{Tr("common.unused"), "unused"}, std::pair{Tr("library.fileNotFound"), "missing"}})
        {
            first.push_back(
                choice(label, mFilter.usage == value, [this, value = std::string(value)] { mFilter.usage = value; }));
        }

        second.push_back({Tr("common.source"), false, true, {}});

        for (const char* value : {"all", "built-in", "local", "tone3000", "imported"})
        {
            second.push_back(choice(std::string(value) == "all" ? std::string(Tr("common.any")) : SourceName(value),
                                    mFilter.source == value,
                                    [this, value = std::string(value)] { mFilter.source = value; }));
        }

        const bool grouped = IsPackGroupingEnabled(s.mState);
        third.push_back({Tr("library.view2"), false, true, {}});
        MenuItem packs{Tr("common.groupPacks"), grouped, false, [this, grouped] {
                           // One setting, the slot dialog's too.
                           s.mSession.Commands().SetSetting(guitarfx::settings::kResourcesLibraryGroupPacks, !grouped);
                       }};
        packs.tooltip = Tr("library.showTheModelsOfA");
        third.push_back(std::move(packs));
    }
    else
    {
        first.push_back({Tr("common.status"), false, true, {}});

        for (const auto& [label, value] :
             {std::pair{Tr("common.any"), ""}, std::pair{Tr("common.inLibrary"), "inLibrary"},
              std::pair{Tr("library.notInLibrary"), "notInLibrary"}})
        {
            first.push_back(
                choice(label, mFolderStatus == value, [this, value = std::string(value)] { mFolderStatus = value; }));
        }
    }

    third.push_back({Tr("common.filters"), false, true, {}});

    if (library)
    {
        MenuItem save{Tr("library.saveTheseFilters2"), false, false, [this] { SaveFilters(); }};
        save.disabled = !lm::IsFilterActive(EffectiveFilter());
        save.tooltip = save.disabled ? Tr("library.nothingIsFiltered") : Tr("library.keepThisSearchAndThese");
        third.push_back(std::move(save));
    }

    MenuItem reset{Tr("common.reset"), false, false, [this] { ResetFilters(); }};
    reset.disabled = !AnythingFiltered();
    third.push_back(std::move(reset));

    // Side by side where there is room; one list (which scrolls) where there is not.
    if (library && s.ViewSize().x >= 560.0f)
    {
        s.OpenDropdownColumns(el::rect{anchor.right - 3.0f * 150.0f - 20.0f, anchor.top, anchor.right, anchor.bottom},
                              {std::move(first), std::move(second), std::move(third)}, 150.0f);
        return;
    }

    first.insert(first.end(), second.begin(), second.end());
    first.insert(first.end(), third.begin(), third.end());
    s.OpenDropdown(anchor, std::move(first), 190.0f);
}

void ModelsIrsPage::SaveFilters()
{
    const auto filter = EffectiveFilter();
    Shell::PromptOptions options;
    options.message = Tr("library.keptOnTheLeft", {{"filter", lm::DescribeFilter(filter)}});
    options.placeholder = Tr("common.name");
    s.PostPrompt(Tr("library.saveTheseFilters"), mSource == Source::SavedFilter ? mSavedName : std::string(),
                 Tr("common.save"), options, [this, filter](const std::string& entered) {
                     const auto name = lm::SavedFilterName(entered);

                     if (name.empty())
                     {
                         return;
                     }

                     auto filters =
                         lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));
                     filters = lm::WithSavedFilter(std::move(filters), name, filter);
                     s.mSession.Commands().SetSetting(lm::kSavedFiltersSetting, lm::SavedFiltersJson(filters));
                     // Shown as that filter once the setting comes back (SettingsChanged).
                     mFilter = filter;
                     mSource = Source::SavedFilter;
                     mSavedName = name;

                     for (const auto& saved : filters)
                     {
                         // One saved over another of the same name, whatever its capitals, keeps that name.
                         if (Lowered(saved.name) == Lowered(name))
                         {
                             mSavedName = saved.name;
                         }
                     }

                     s.ShowToast(Tr("library.filtersSaved"), mSavedName, false);
                     Refresh(kRail | kToolbar);
                 });
}

// ── Tags ──

std::vector<std::pair<std::string, int>> ModelsIrsPage::TagCounts() const
{
    return mi::AggregatedTagCounts(s.mState);
}

void ModelsIrsPage::OpenTagsPanel(el::rect anchor)
{
    struct Panel
    {
        std::string query;
        SlotPtr list = MakeSlot();
        std::vector<std::pair<std::string, int>> tags;
    };

    auto panel = std::make_shared<Panel>();
    panel->tags = TagCounts();

    // One that is on and no longer counted (nothing listed carries it) can still be taken off.
    for (const auto& tag : mFilter.tags)
    {
        const bool there = std::any_of(panel->tags.begin(), panel->tags.end(),
                                       [&tag](const auto& entry) { return mi::SameTag(entry.first, tag); });

        if (!there)
        {
            panel->tags.push_back({tag, 0});
        }
    }

    std::sort(panel->tags.begin(), panel->tags.end(), [](const auto& a, const auto& b) {
        const auto la = Lowered(a.first);
        const auto lb = Lowered(b.first);
        return la != lb ? la < lb : a.first < b.first;
    });

    const auto fill = [this, panel] {
        std::vector<Ptr> rows;
        const auto needle = Lowered(panel->query);

        for (const auto& [tag, count] : panel->tags)
        {
            if (!needle.empty() && Lowered(tag).find(needle) == std::string::npos)
            {
                continue;
            }

            auto row = std::make_shared<TagPickRow>(s.mTheme, s.mIcons, tag, count);
            row->on = [this, tag = tag] { return mi::HasTag(mFilter.tags, tag); };
            row->onClick = [this, tag = tag] {
                mFilter.tags = mi::ToggledTag(mFilter.tags, tag);
                ViewChanged();
                s.mSession.View().refresh();
            };
            rows.push_back(row);
        }

        if (rows.empty())
        {
            auto none = std::make_shared<Text>(
                s.mTheme, panel->tags.empty() ? Tr("library.noTagsYet2") : Tr("library.noTagMatches"), 11.5f);
            none->Colour(s.mTheme.TextMuted());
            rows.push_back(Pad(10, 8, 10, 8, none));
        }

        Fill(*panel->list, VScroll(Col(rows)));
    };
    fill();
    auto [element, box] = el::input_box(Tr("library.searchTags"), Font(Weight::Regular), 1.0f);
    box->on_text = [this, panel, fill](std::string_view typed) {
        panel->query = std::string(typed);
        fill();
        s.mSession.View().layout();
        s.mSession.View().refresh();
    };
    auto search = Over(PadXY(10, 0, Middle(el::share(std::move(element)))),
                       el::share(Surface(s.mTheme.Input(), s.mTheme.Border(), 6.0f)));
    auto manage = std::make_shared<Button>(
        s.mTheme, Tr("common.manageTags"),
        [this] {
            s.CloseDropdown();
            s.mSession.View().post([this, alive = std::weak_ptr<bool>(s.mAlive)] {
                if (alive.lock())
                {
                    OpenTagManager();
                }
            });
        },
        Button::Style::Flat);
    manage->TextSize(11.5f);
    const float rowHeight = metrics::Hit(28.0f, 40.0f);
    const float listHeight =
        std::clamp(static_cast<float>(std::max<std::size_t>(1, panel->tags.size())) * rowHeight, rowHeight, 260.0f);
    auto rule = FixedHeight(1, Fill(s.mTheme.Border(), std::make_shared<el::element>()));
    auto body = Pad(8, 8, 8, 6,
                    Col({FixedHeight(30, search), VGap(6), FixedHeight(listHeight, panel->list), VGap(4), rule, VGap(4),
                         FixedHeight(28, Row({manage, Stretch()}))}));
    const float width = 250.0f;
    const float height = 8.0f + 30.0f + 6.0f + listHeight + 4.0f + 1.0f + 4.0f + 28.0f + 6.0f;
    s.CloseDropdown();
    s.mDropdown = s.KeyLayer(s.PlacePanel(body, anchor, width, height, false, [this] { s.CloseDropdown(); }));
    s.mSession.View().add(s.mDropdown);
}

// ── The tools menu ──

void ModelsIrsPage::OpenToolsMenu(el::rect anchor)
{
    auto& state = s.mState;
    const bool library = LibrarySource();
    const auto later = [this](std::function<void()> run) {
        return [this, run = std::move(run), alive = std::weak_ptr<bool>(s.mAlive)] {
            s.mSession.View().post([run, alive] {
                if (alive.lock())
                {
                    run();
                }
            });
        };
    };
    std::vector<MenuItem> items;

    if (library || AllSource())
    {
        MenuItem import{Tr("library.importFiles"), false, false, later([this] { ImportFiles(); })};
        import.tooltip = Tr("library.addAModelNamOr");
        items.push_back(std::move(import));
    }

    const auto& index = state.localIndex;

    if (index.maintenanceAvailable || !index.known)
    {
        MenuItem rescan{index.running ? Tr("common.scanning") : Tr("library.rescanFolders"), false, false, [this] {
                            s.mSession.Commands().ReindexLocalFolders();
                            s.mSession.Commands().GetLocalIndexStatus();
                        }};
        rescan.disabled = index.running || !index.known;
        items.push_back(std::move(rescan));
    }
    else
    {
        MenuItem scanned{Tr("library.foldersAreScannedByThe"), false, false, {}};
        scanned.disabled = true;
        items.push_back(std::move(scanned));
    }

    if (IsFeatureEnabled(state, Feature::Tone3000) && !library)
    {
        const auto files = FilesToIdentify();

        if (!files.empty())
        {
            const auto batch = std::min<std::size_t>(files.size(), FolderToneLookup::kBatch);
            const auto totalText = mi::Grouped(static_cast<std::int64_t>(files.size()));
            const std::string label =
                files.size() > batch ? Tr("library.identifyOnTone3000NextOf", {{"batch", batch}, {"count", totalText}})
                                     : Tr("library.identifyOnTone30002", {{"count", totalText}});
            MenuItem identify{label, false, false, later([this] { IdentifyOnTone3000(FilesToIdentify()); })};
            identify.disabled = s.mSession.FolderLookup().Running();
            identify.tooltip = Tr("library.findTheTone3000ModelsThese");
            items.push_back(std::move(identify));
        }
    }

    if (index.missingLocations > 0)
    {
        items.push_back({Tr("library.removeNotFoundEntries", {{"notFound", mi::Grouped(index.missingLocations)}}),
                         false, false, later([this, count = index.missingLocations] {
                             s.OpenConfirm(Tr("library.removeNotFoundEntries2"),
                                           Tr("library.removeTheIndexEntriesWhose", {{"count", mi::Grouped(count)}}),
                                           Tr("common.remove"), [this] {
                                               s.mSession.Commands().RemoveMissingLocalIndexEntries();
                                               s.mSession.Commands().GetLocalIndexStatus();
                                               EnsureData(true);
                                           });
                         })});
    }

    if (LibraryOn() && IsFeatureEnabled(state, Feature::ResourceCleanup))
    {
        const auto stats = lm::CleanupStats(state, "all");

        if (stats.count > 0)
        {
            items.push_back(
                {Tr("library.removeUnused3", {{"count", mi::Grouped(static_cast<std::int64_t>(stats.count))},
                                              {"bytes", FormatBytes(static_cast<std::int64_t>(stats.bytes))}}),
                 false, false, later([this, anchor] { RemoveUnused(anchor); })});
        }
    }

    items.push_back({Tr("common.manageTags"), false, false, later([this] { OpenTagManager(); })});

    if (LibraryOn())
    {
        MenuItem stored{
            Tr("library.storedByTheApp",
               {{"totalBytes", FormatBytes(static_cast<std::int64_t>(state.resourceStorage.appDataTotalBytes))}}),
            false,
            false,
            {}};
        stored.disabled = true;
        items.push_back(std::move(stored));
    }

    s.OpenDropdown(el::rect{anchor.right - 280.0f, anchor.top, anchor.right, anchor.bottom}, std::move(items), 280.0f);
}

// ── The chips row ──

Ptr ModelsIrsPage::BuildChips()
{
    const bool library = LibrarySource();
    std::vector<Ptr> chips;
    const auto add = [this, &chips](const std::string& label, std::function<void()> remove, bool warn = false) {
        auto chip = std::make_shared<FilterChip>(s.mTheme, s.mIcons, label, true, warn);
        chip->Tooltip(Tr("library.removeThisFilter"));
        chip->onClick = [this, remove = std::move(remove)] {
            remove();
            ViewChanged();
        };
        chips.push_back(chip);
        chips.push_back(HGap(6));
    };

    if (!mCopiesKey.empty())
    {
        add(Tr("library.copiesOf", {{"name", mCopiesName}}), [this] {
            mCopiesKey.clear();
            mCopiesName.clear();
        });
    }

    for (const auto& tag : mFilter.tags)
    {
        add(Tr("library.tag", {{"tag", tag}}), [this, tag] { mFilter.tags = mi::ToggledTag(mFilter.tags, tag); });
    }

    if (library)
    {
        if (mFilter.creator != "all")
        {
            add(Tr("library.by", {{"authorUsername", mFilter.creator}}), [this] { mFilter.creator = "all"; });
        }

        if (mFilter.usage != "all")
        {
            add(StatusLabel(mFilter.usage), [this] { mFilter.usage = "all"; });
        }

        if (mFilter.architecture != "all")
        {
            add(mFilter.architecture, [this] { mFilter.architecture = "all"; });
        }

        if (mFilter.source != "all")
        {
            add(SourceName(mFilter.source), [this] { mFilter.source = "all"; });
        }
    }
    else if (!mFolderStatus.empty())
    {
        const bool problem = mFolderStatus == "missing" || mFolderStatus == "offline";
        add(
            mFolderStatus == "missing" ? std::string(Tr("library.notFound")) : StatusLabel(mFolderStatus),
            [this] { mFolderStatus.clear(); }, problem);
    }

    if (chips.empty())
    {
        return VGap(0); // an empty slot must not stretch
    }

    auto clear = std::make_shared<FilterChip>(s.mTheme, s.mIcons, Tr("common.clearAll"), false);
    clear->onClick = [this] {
        ClearChips();
        ViewChanged();
    };
    chips.push_back(clear);
    chips.push_back(Stretch());
    return Pad(0, 6, 0, 0, FixedHeight(metrics::Hit(24.0f, 36.0f) + 2.0f, HScroll(Row(chips))));
}

// ── A folder source's path ──

Ptr ModelsIrsPage::BuildPath()
{
    if (LibrarySource())
    {
        return VGap(0);
    }

    const auto& index = s.mState.localIndex;

    if (AllSource())
    {
        const bool showMissing = index.missingLocations > 0 && mFolderStatus != "missing";
        const bool showOffline = index.offlineLocations > 0 && mFolderStatus != "offline";

        if (!showMissing && !showOffline)
        {
            return VGap(0);
        }
    }

    const auto& theme = s.mTheme;
    std::vector<Ptr> row;

    if (mSource == Source::Folder)
    {
        const auto root = Root();
        const auto crumbs =
            root ? mi::Breadcrumb(mFolderPath, *root) : std::vector<std::pair<std::string, std::string>>{};
        auto up = std::make_shared<IconButton>(theme, s.mIcons, "ui-arrow-up", IconButton::Look::Boxed);
        up->Size(28, 24);
        up->Tooltip(Tr("library.upToTheFolderThis"));
        up->AccessName(Tr("common.up"));

        if (crumbs.size() > 1)
        {
            up->onClick = [this, parent = crumbs[crumbs.size() - 2].second] { OpenFolder(parent, true); };
        }
        else
        {
            up->Disabled(true);
        }

        row.push_back(Middle(up));
        row.push_back(HGap(8));
        std::vector<Ptr> trail;

        for (std::size_t i = 0; i < crumbs.size(); ++i)
        {
            if (i > 0)
            {
                auto separator = std::make_shared<Text>(theme, "\xE2\x80\xBA", 12.0f);
                separator->Colour(theme.TextMuted());
                separator->Fixed(true);
                trail.push_back(Middle(Pad(2, 0, 2, 0, separator)));
            }

            const bool last = i + 1 == crumbs.size();
            auto crumb = std::make_shared<Button>(
                theme, crumbs[i].first,
                [this, path = crumbs[i].second, last] {
                    // The folder shown, clicked, leaves a search of it for its own listing.
                    if (!last || IndexView())
                    {
                        if (last)
                        {
                            ResetFilters();
                        }
                        else
                        {
                            OpenFolder(path, true);
                        }
                    }
                },
                Button::Style::Flat);
            crumb->TextSize(11.5f).FaceHeight(22.0f).Selected(last);
            crumb->Tooltip(crumbs[i].second);
            trail.push_back(Middle(crumb));
        }

        trail.push_back(Stretch());
        row.push_back(Stretch(HScroll(Row(trail)), 1.0));
    }
    else if (AllSource())
    {
        row.push_back(Stretch());
    }
    else
    {
        auto every = std::make_shared<Text>(theme, Tr("library.everyFileInYourSaved"), 11.5f);
        every->Colour(theme.TextMuted());
        row.push_back(Stretch(Middle(every), 1.0));
    }

    // What is wrong, and only then: each shows the index filtered to it.
    const auto problem = [this, &row](const std::string& label, const std::string& status, const std::string& tip) {
        auto chip = std::make_shared<FilterChip>(s.mTheme, s.mIcons, "\xE2\x9A\xA0 " + label, false, true);
        chip->Tooltip(tip);
        chip->onClick = [this, status] {
            mFolderStatus = status;
            mCopiesKey.clear();
            ViewChanged();
        };
        row.push_back(HGap(6));
        row.push_back(Middle(chip));
    };

    if (mSource == Source::AllFolders || AllSource())
    {
        if (index.missingLocations > 0 && mFolderStatus != "missing")
        {
            problem(Tr("library.notFound3", {{"count", mi::Grouped(index.missingLocations)}}), "missing",
                    Tr("library.filesTheIndexKnowsThat"));
        }

        if (index.offlineLocations > 0 && mFolderStatus != "offline")
        {
            problem(Tr("library.driveNotConnected"), "offline", Tr("library.filesOnADriveThat"));
        }
    }
    else if (mUnreachable.count(mRootId) > 0 && mFolderStatus != "offline")
    {
        problem(Tr("library.driveNotConnected"), "offline", Tr("library.thisFolderCannotBeReadShow"));
    }

    return Pad(0, 6, 0, 0, FixedHeight(28, Row(row)));
}
} // namespace nanoq::ui
