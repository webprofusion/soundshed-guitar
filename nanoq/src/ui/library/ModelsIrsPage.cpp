// Tones > Models & IRs (ModelsIrsPage.h): the page's frame, its rail and its sources, what it asks
// the engine for, and the keyboard's place in the list.

#include "ui/library/ModelsIrsPage.h"
#include "config/AppConfig.generated.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <string_view>
#include <utility>

namespace nanoq::ui
{
using namespace resource_browser;
using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;
namespace mi = guitarfx::uiclient::models_irs;

namespace
{
constexpr float kRailWidth = 196.0f;
constexpr float kRailGap = 14.0f;
/// Where the page was left, as the web page writes it too: "library:all", "library:favourites",
/// "library:saved:<name>", "folders:all", "folders:root:<folder id>" or "collections:<which>".
constexpr const char* kSourceSetting = guitarfx::settings::kResourcesModelsIrsSource;
constexpr std::string_view kSavedSourcePrefix = "library:saved:";
constexpr std::string_view kRootSourcePrefix = "folders:root:";
constexpr std::pair<std::string_view, LibraryCollection> kCollectionSources[] = {
    {"collections:composites", LibraryCollection::Composites},
    {"collections:blends", LibraryCollection::Blends},
    {"collections:layouts", LibraryCollection::Layouts},
};
} // namespace

ModelsIrsPage::ModelsIrsPage(Shell& shell) : s(shell)
{
    mSource = LibraryOn() ? Source::Library : Source::AllFolders;
}

ModelsIrsPage::~ModelsIrsPage()
{
    if (mStarted)
    {
        s.mSession.Tones().RemoveListener(mToneListener);
    }
}

bool ModelsIrsPage::LibraryOn() const
{
    return IsFeatureEnabled(s.mState, Feature::ResourceLibrary);
}

bool ModelsIrsPage::AllSource() const
{
    return mSource == Source::All;
}

bool ModelsIrsPage::LibrarySource() const
{
    return mSource == Source::Library || mSource == Source::Favourites || mSource == Source::SavedFilter;
}

bool ModelsIrsPage::IndexView() const
{
    if (LibrarySource())
    {
        return false;
    }

    if (AllSource())
    {
        return mFolderStatus != "inLibrary";
    }

    return mSource == Source::AllFolders || !mFilter.query.empty() || mFilter.category != "all" ||
           !mFilter.tags.empty() || !mFolderStatus.empty() || mFilter.favoritesOnly || !mCopiesKey.empty();
}

bool ModelsIrsPage::ShowsCollection() const
{
    return mSource == Source::Collection;
}

bool ModelsIrsPage::Showing() const
{
    return mBuilt && !ShowsCollection() && s.mPage == Page::Tones && s.mTonesSection == Shell::TonesSection::ModelsIrs;
}

std::optional<ModelsIrsPage::SavedFolder> ModelsIrsPage::Root() const
{
    for (auto& folder : mi::SavedFolders(s.mState.appSettings))
    {
        if (folder.id == mRootId)
        {
            return folder;
        }
    }

    return std::nullopt;
}

ModelsIrsPage::Filter ModelsIrsPage::EffectiveFilter() const
{
    auto filter = mFilter;
    filter.favoritesOnly = filter.favoritesOnly || mSource == Source::Favourites;
    return filter;
}

mi::IndexQuery ModelsIrsPage::WantedQuery() const
{
    mi::IndexQuery query;

    // A file's copies are wherever they lie: no folder, and no other filter, keeps one back.
    if (!mCopiesKey.empty())
    {
        query.contentHash = mCopiesKey;
        query.excludeInLibrary = AllSource();
        return query;
    }

    query.folderPath = mSource == Source::Folder ? mFolderPath : std::string();
    query.query = mFilter.query;
    query.type = mFilter.type;
    query.category = mFilter.category;
    query.status = mFolderStatus;
    query.tags = mFilter.tags;
    query.favourites = mFilter.favoritesOnly;
    query.excludeInLibrary = AllSource();
    query.sort = mFilter.sort == "recent" || mFilter.sort == "size" ? mFilter.sort : std::string("name");
    return query;
}

std::size_t ModelsIrsPage::IndexStamp() const
{
    const auto& index = s.mState.localIndex;
    std::size_t stamp = index.known ? 1 : 0;

    for (const auto part :
         {static_cast<std::int64_t>(index.running), static_cast<std::int64_t>(index.maintenanceAvailable),
          index.totalEntries, index.presentLocations, index.missingLocations, index.offlineLocations,
          static_cast<std::int64_t>(index.facets.categories.size()),
          static_cast<std::int64_t>(mi::AggregatedTotalCount(s.mState))})
    {
        stamp = stamp * 1099511628211ull ^ std::hash<std::int64_t>{}(part);
    }

    return stamp;
}

std::size_t ModelsIrsPage::IndexCountsStamp() const
{
    const auto& index = s.mState.localIndex;
    std::size_t stamp = 14695981039346656037ull;

    for (const auto part : {index.totalEntries, index.presentLocations, index.missingLocations, index.offlineLocations})
    {
        stamp = stamp * 1099511628211ull ^ std::hash<std::int64_t>{}(part);
    }

    return stamp;
}

float ModelsIrsPage::MainWidth() const
{
    const float padX = s.mWide ? 24.0f : 10.0f;
    return std::max(280.0f, s.StageWidth() - 2.0f * padX - (s.mWide ? kRailWidth + kRailGap : 0.0f));
}

std::string ModelsIrsPage::Signature(const Shell& shell)
{
    // What the whole page is laid out again for. Its content refills its own regions.
    return std::to_string(static_cast<int>(shell.StageWidth())) + (shell.mWide ? "w" : "n") +
           (IsFeatureEnabled(shell.mState, Feature::ResourceLibrary) ? "L" : "") +
           (IsFeatureEnabled(shell.mState, Feature::Tone3000) ? "T" : "") +
           (IsFeatureEnabled(shell.mState, Feature::ResourceCleanup) ? "C" : "") + "|" +
           std::to_string(shell.Collections().size()) +
           (shell.mModelsIrs && shell.mModelsIrs->ShowsCollection()
                ? "c" + std::to_string(static_cast<int>(shell.mModelsIrs->mCollection))
                : std::string());
}

void ModelsIrsPage::Start()
{
    if (mStarted)
    {
        return;
    }

    mStarted = true;
    auto& client = s.mSession.Client();
    mThumbnails = std::make_unique<ResourceThumbnailFetcher>(client, s.mSession.Tones());
    // The engine saying which tone pictures the rows show: what it lacks is fetched, and the
    // rows draw again (each reads its picture as it draws).
    mSubscriptions.push_back(client.Subscribe(Topic::Thumbnails, [this] {
        mThumbnails->Update();

        if (Showing())
        {
            s.mSession.View().refresh();
        }
    }));
    mToneListener = s.mSession.Tones().AddListener([this] {
        if (Showing())
        {
            mThumbnails->Update();
            s.mSession.View().refresh();
        }
    });
    s.mSession.Commands().GetLocalIndexStatus();
    s.mSession.Client().Send("requestResourceLibrary");

    RestoreSource();

    // It opens on the saved folder last used, when there is no library to open on.
    if (!LibraryOn() && mRememberedSource.empty())
    {
        const auto active = s.mState.appSettings.value(kActiveRootSetting, nlohmann::json());

        if (active.is_string())
        {
            for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
            {
                if (folder.id == active.get<std::string>())
                {
                    mSource = Source::Folder;
                    mRootId = folder.id;
                    mFolderPath = folder.path;
                }
            }
        }
    }
}

std::string ModelsIrsPage::SourceKey() const
{
    switch (mSource)
    {
    case Source::All:
        return "all";
    case Source::Favourites:
        return "library:favourites";
    case Source::SavedFilter:
        return std::string(kSavedSourcePrefix) + mSavedName;
    case Source::AllFolders:
        return "folders:all";
    case Source::Folder:
        return std::string(kRootSourcePrefix) + mRootId;
    case Source::Collection:

        for (const auto& [name, collection] : kCollectionSources)
        {
            if (collection == mCollection)
            {
                return std::string(name);
            }
        }

        [[fallthrough]];
    default:
        return "library:all";
    }
}

void ModelsIrsPage::RestoreSource()
{
    const auto left = s.mState.appSettings.value(kSourceSetting, nlohmann::json());

    if (!left.is_string())
    {
        return;
    }

    const auto key = left.get<std::string>();
    mRememberedSource = key;

    for (const auto& [name, collection] : kCollectionSources)
    {
        if (key == name)
        {
            mSource = Source::Collection;
            mCollection = collection;
            return;
        }
    }

    if (key == "all")
    {
        if (LibraryOn())
        {
            mSource = Source::All;
        }
    }
    else if (key == "folders:all")
    {
        mSource = Source::AllFolders;
    }
    else if (key.rfind(kRootSourcePrefix, 0) == 0)
    {
        for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
        {
            if (folder.id == key.substr(kRootSourcePrefix.size()))
            {
                mSource = Source::Folder;
                mRootId = folder.id;
                mFolderPath = folder.path;
            }
        }
    }
    else if (!LibraryOn())
    {
        return;
    }
    else if (key == "library:favourites")
    {
        mSource = Source::Favourites;
    }
    else if (key.rfind(kSavedSourcePrefix, 0) == 0)
    {
        for (const auto& saved :
             lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json())))
        {
            if (saved.name == key.substr(kSavedSourcePrefix.size()))
            {
                mSource = Source::SavedFilter;
                mSavedName = saved.name;
                mFilter = saved.filter;
            }
        }
    }
}

void ModelsIrsPage::RememberSource()
{
    if (auto key = SourceKey(); key != mRememberedSource)
    {
        s.mSession.Commands().SetSetting(kSourceSetting, key);
        mRememberedSource = std::move(key);
    }
}

void ModelsIrsPage::Validate()
{
    if ((LibrarySource() || AllSource()) && !LibraryOn())
    {
        mSource = Source::AllFolders;
    }

    // A collection whose feature has been switched off.
    if (const auto on = s.Collections(); ShowsCollection() && std::none_of(on.begin(), on.end(), [this](const auto& c) {
                                             return c.first == mCollection;
                                         }))
    {
        mSource = LibraryOn() ? Source::Library : Source::AllFolders;
    }

    if (mSource == Source::SavedFilter)
    {
        const auto saved =
            lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));
        const bool there =
            std::any_of(saved.begin(), saved.end(), [this](const lm::SavedFilter& f) { return f.name == mSavedName; });

        if (!there)
        {
            mSource = Source::Library;
            mSavedName.clear();
        }
    }

    if (mSource == Source::Folder && !Root())
    {
        mSource = LibraryOn() ? Source::Library : Source::AllFolders;
        mRootId.clear();
        mFolderPath.clear();
    }
}

void ModelsIrsPage::Open(bool folders)
{
    Start();

    if (!ShowsCollection() && folders == !LibrarySource())
    {
        return;
    }

    if (!folders && LibraryOn())
    {
        mSource = Source::Library;
    }
    else if (folders)
    {
        // The folder last shown, else every folder.
        const auto saved = mi::SavedFolders(s.mState.appSettings);
        const auto at = std::find_if(saved.begin(), saved.end(),
                                     [this](const SavedFolder& folder) { return folder.id == mRootId; });

        if (at != saved.end())
        {
            mSource = Source::Folder;
            mFolderPath = mFolderPath.empty() ? at->path : mFolderPath;
        }
        else
        {
            mSource = Source::AllFolders;
        }
    }

    mCopiesKey.clear();
    mSelected.clear();
    RememberSource();
}

Ptr ModelsIrsPage::Build()
{
    Start();
    Validate();
    mRailSlot = MakeSlot();
    mToolbarSlot = MakeSlot();
    mCountSlot = MakeSlot();
    mChipsSlot = MakeSlot();
    mPathSlot = MakeSlot();
    mListSlot = MakeSlot();
    mBulkSlot = MakeSlot();
    mBuilt = true;
    mPosted = 0;
    mIndexStamp = IndexStamp();
    mIndexCountsStamp = IndexCountsStamp();
    mIndexKnown = s.mState.localIndex.known;
    mScanning = s.mState.localIndex.running;
    EnsureData(false);
    FillNow(kAll, false);

    // Each region stretches across: none is of a fixed width, which would narrow the column.
    auto main = Col({mToolbarSlot, mChipsSlot, mPathSlot, VGap(6), mListSlot, mBulkSlot});

    if (ShowsCollection())
    {
        main = s.BuildCollection(mCollection, s.mWide ? Ptr() : SourceButton());
    }

    const float padX = s.mWide ? 24.0f : 10.0f;

    if (!s.mWide)
    {
        // The compact layout: the rail is a drop-down at the start of the toolbar.
        return Pad(padX, 8, padX, 6, main);
    }

    return Pad(padX, 10, padX, 8, Row({FixedWidth(kRailWidth, mRailSlot), HGap(kRailGap), Stretch(main, 1.0)}));
}

void ModelsIrsPage::Refresh(unsigned parts)
{
    if (!mBuilt || parts == 0)
    {
        return;
    }

    const bool waiting = mPosted != 0;
    mPosted |= parts;

    if (waiting)
    {
        return; // one refill for the burst
    }

    // Posted: what asked may be a click inside the region to be made again.
    s.mSession.View().post([this, alive = std::weak_ptr<bool>(s.mAlive)] {
        if (!alive.lock())
        {
            return;
        }

        const auto parts = std::exchange(mPosted, 0u);

        if (Showing())
        {
            FillNow(parts, true);
        }
    });
}

void ModelsIrsPage::FillNow(unsigned parts, bool relayout)
{
    // The list first: it says how many it shows, and keeps the selection to its rows.
    if (parts & kList)
    {
        const auto selected = mSelected.size();
        Fill(*mListSlot, BuildList());

        if (mSelected.size() != selected || (mBulkShown != !mSelected.empty()))
        {
            parts |= kBulk;
        }

        parts |= kCount;
    }

    if (parts & kRail)
    {
        Fill(*mRailSlot, s.mWide ? BuildRail() : VGap(0));
    }

    if (parts & kToolbar)
    {
        Fill(*mToolbarSlot, BuildToolbar());
    }

    if (parts & (kCount | kToolbar))
    {
        Fill(*mCountSlot, BuildCount());
    }

    if (parts & kChips)
    {
        Fill(*mChipsSlot, BuildChips());
    }

    if (parts & kPath)
    {
        Fill(*mPathSlot, BuildPath());
    }

    if (parts & kBulk)
    {
        Fill(*mBulkSlot, BuildBulk());
    }

    if (relayout)
    {
        s.mSession.View().layout();
        s.mSession.View().refresh();
    }
}

// ── The rail ──

Ptr ModelsIrsPage::BuildRail()
{
    std::vector<Ptr> column;
    const auto heading = [this](const char* text) {
        auto title = std::make_shared<Text>(s.mTheme, text, 9.5f, Weight::SemiBold);
        title->Colour(s.mTheme.TextMuted());
        title->AccessHeading(3);
        return Ptr(FixedHeight(26, Pad(10, 10, 0, 2, title)));
    };

    if (LibraryOn())
    {
        const auto all = mi::LibraryItems(s.mState);
        const auto favourites = std::count_if(all.begin(), all.end(), [this](const lm::Item& item) {
            return IsLibraryResourceFavorite(s.mState, *item.resource);
        });
        auto combined =
            std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.all"),
                                        mi::Grouped(mi::AggregatedTotalCount(s.mState)), mSource == Source::All);
        combined->Tooltip(Tr("library.everythingInYourLibraryAnd"));
        combined->onClick = [this] { SetSource(Source::All); };
        column.push_back(combined);
        column.push_back(heading(TrUpper("common.library")));
        auto everything =
            std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.allLibrary"),
                                        mi::Grouped(static_cast<std::int64_t>(all.size())), mSource == Source::Library);
        everything->onClick = [this] { SetSource(Source::Library); };
        column.push_back(everything);
        auto starred = std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.favourites"),
                                                   mi::Grouped(static_cast<std::int64_t>(favourites)),
                                                   mSource == Source::Favourites);
        starred->onClick = [this] { SetSource(Source::Favourites); };
        column.push_back(starred);

        for (const auto& saved :
             lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json())))
        {
            auto entry = std::make_shared<RailEntry>(s.mTheme, s.mIcons, saved.name, std::string(),
                                                     mSource == Source::SavedFilter && mSavedName == saved.name);
            entry->Tooltip(lm::DescribeFilter(saved.filter));
            entry->onClick = [this, name = saved.name] { SetSource(Source::SavedFilter, name); };
            entry->sideIcon = "ui-close";
            entry->sideTooltip = Tr("library.deleteThisSavedFilter");
            entry->onSide = [this, name = saved.name](el::rect) {
                s.OpenConfirm(Tr("library.deleteSavedFilter"), Tr("library.deleteTheSavedFilter", {{"name", name}}),
                              Tr("common.delete"), [this, name] {
                                  auto filters = lm::ParseSavedFilters(
                                      s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));
                                  std::erase_if(filters, [&name](const lm::SavedFilter& f) { return f.name == name; });
                                  s.mSession.Commands().SetSetting(lm::kSavedFiltersSetting,
                                                                   lm::SavedFiltersJson(filters));
                              });
            };
            column.push_back(entry);
        }
    }

    // What is made of the models and effects: composites, blends and layouts.
    if (const auto collections = s.Collections(); !collections.empty())
    {
        column.push_back(heading(TrUpper("settings.collections")));

        for (const auto& [collection, label] : collections)
        {
            auto entry = std::make_shared<RailEntry>(s.mTheme, s.mIcons, label, std::string(),
                                                     ShowsCollection() && mCollection == collection);
            entry->onClick = [this, which = collection] { OpenCollection(which); };
            column.push_back(entry);
        }
    }

    column.push_back(heading(TrUpper("common.folders")));
    const auto& index = s.mState.localIndex;
    auto everywhere = std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.allFolders"),
                                                  index.known ? mi::Grouped(index.totalEntries) : std::string(),
                                                  mSource == Source::AllFolders);
    everywhere->Tooltip(Tr("library.everyFileTheSavedFolders"));
    everywhere->onClick = [this] { SetSource(Source::AllFolders); };
    column.push_back(everywhere);

    for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
    {
        auto entry = std::make_shared<RailEntry>(s.mTheme, s.mIcons, folder.label, std::string(),
                                                 mSource == Source::Folder && mRootId == folder.id);
        entry->warn = mUnreachable.count(folder.id) > 0;
        entry->Tooltip(folder.path);
        entry->onClick = [this, id = folder.id] { SetSource(Source::Folder, id); };
        entry->sideIcon = "ui-more";
        entry->sideTooltip = Tr("common.more3");
        entry->onSide = [this, folder](el::rect at) { OpenFolderMenu(folder, at); };
        entry->onMenu = [this, folder](el::point at) {
            OpenFolderMenu(folder, el::rect{at.x, at.y, at.x + 1, at.y + 1});
        };
        column.push_back(entry);
    }

    auto add = std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.addFolder"), std::string(), false);
    add->leadIcon = "ui-folder-add";
    add->onClick = [this] { AddFolder(); };
    column.push_back(add);
    column.push_back(VGap(8));
    return VScroll(Col(column));
}

std::string ModelsIrsPage::SourceLabel() const
{
    switch (mSource)
    {
    case Source::All:
        return Tr("common.all");
    case Source::Library:
        return Tr("common.library");
    case Source::Favourites:
        return Tr("common.favourites");
    case Source::SavedFilter:
        return mSavedName;
    case Source::AllFolders:
        return Tr("common.allFolders");
    case Source::Collection:

        for (const auto& [collection, label] : s.Collections())
        {
            if (collection == mCollection)
            {
                return label;
            }
        }

        return Tr("settings.collections");
    default:

        if (const auto root = Root())
        {
            return root->label;
        }

        return Tr("common.folder");
    }
}

void ModelsIrsPage::OpenSourceMenu(el::rect anchor)
{
    // The rail as a list, at the compact size.
    std::vector<MenuItem> items;

    if (LibraryOn())
    {
        const auto all = mi::LibraryItems(s.mState);
        const auto favourites = std::count_if(all.begin(), all.end(), [this](const lm::Item& item) {
            return IsLibraryResourceFavorite(s.mState, *item.resource);
        });
        items.push_back({Tr("library.all", {{"state", mi::Grouped(mi::AggregatedTotalCount(s.mState))}}),
                         mSource == Source::All, false, [this] { SetSource(Source::All); }});
        items.push_back({Tr("common.library"), false, true, {}});
        items.push_back({Tr("library.allLibrary", {{"count", mi::Grouped(static_cast<std::int64_t>(all.size()))}}),
                         mSource == Source::Library, false, [this] { SetSource(Source::Library); }});
        items.push_back({Tr("common.favourites2", {{"count", mi::Grouped(static_cast<std::int64_t>(favourites))}}),
                         mSource == Source::Favourites, false, [this] { SetSource(Source::Favourites); }});

        for (const auto& saved :
             lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json())))
        {
            items.push_back({saved.name, mSource == Source::SavedFilter && mSavedName == saved.name, false,
                             [this, name = saved.name] { SetSource(Source::SavedFilter, name); }});
        }
    }

    if (const auto collections = s.Collections(); !collections.empty())
    {
        items.push_back({Tr("settings.collections"), false, true, {}});

        for (const auto& [collection, label] : collections)
        {
            items.push_back({label, ShowsCollection() && mCollection == collection, false,
                             [this, which = collection] { OpenCollection(which); }});
        }
    }

    items.push_back({Tr("common.folders"), false, true, {}});
    const auto& index = s.mState.localIndex;
    items.push_back({index.known ? Tr("common.allFolders2", {{"totalEntries", mi::Grouped(index.totalEntries)}})
                                 : std::string(Tr("common.allFolders")),
                     mSource == Source::AllFolders, false, [this] { SetSource(Source::AllFolders); }});

    for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
    {
        const bool away = mUnreachable.count(folder.id) > 0;
        MenuItem item{folder.label, mSource == Source::Folder && mRootId == folder.id, false,
                      [this, id = folder.id] { SetSource(Source::Folder, id); }};
        item.subtitle = away ? Tr("library.driveNotConnected") : std::string();
        item.tooltip = folder.path;
        items.push_back(std::move(item));
    }

    MenuItem add{Tr("common.addFolder"), false, false, [this] { AddFolder(); }};
    add.icon = "ui-folder-add";
    items.push_back(std::move(add));

    // What the rail's small buttons do, for the source shown.
    if (mSource == Source::Folder)
    {
        if (const auto root = Root())
        {
            items.push_back({root->label, false, true, {}});
            items.push_back({Tr("common.rescan"), false, false, [this] {
                                 s.mSession.Commands().ReindexLocalFolders();
                                 EnsureData(true);
                             }});
            items.back().disabled = !s.mState.localIndex.maintenanceAvailable;
            items.push_back({Tr("library.showInFileManager"), false, false,
                             [this, path = root->path] { s.mSession.Commands().RevealFileInFolder(path); }});
            items.push_back({Tr("library.removeFromList"), false, false, [this, folder = *root] {
                                 s.mSession.View().post([this, folder, alive = std::weak_ptr<bool>(s.mAlive)] {
                                     if (alive.lock())
                                     {
                                         OpenFolderMenu(folder, {});
                                     }
                                 });
                             }});
        }
    }
    else if (mSource == Source::SavedFilter)
    {
        items.push_back({mSavedName, false, true, {}});
        items.push_back(
            {Tr("library.deleteThisSavedFilter2"), false, false, [this, name = mSavedName] {
                 s.mSession.View().post([this, name, alive = std::weak_ptr<bool>(s.mAlive)] {
                     if (!alive.lock())
                     {
                         return;
                     }

                     s.OpenConfirm(
                         Tr("library.deleteSavedFilter"), Tr("library.deleteTheSavedFilter", {{"name", name}}),
                         Tr("common.delete"), [this, name] {
                             auto filters = lm::ParseSavedFilters(
                                 s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));
                             std::erase_if(filters, [&name](const lm::SavedFilter& f) { return f.name == name; });
                             s.mSession.Commands().SetSetting(lm::kSavedFiltersSetting, lm::SavedFiltersJson(filters));
                         });
                 });
             }});
    }

    s.OpenDropdown(anchor, std::move(items), 240.0f);
}

void ModelsIrsPage::OpenFolderMenu(const SavedFolder& folder, el::rect anchor)
{
    const auto remove = [this, folder] {
        s.OpenConfirm(Tr("library.removeFromList2"), Tr("library.removeFromYourFoldersIts", {{"label", folder.label}}),
                      Tr("common.remove"), [this, folder] {
                          auto folders = mi::SavedFolders(s.mState.appSettings);
                          std::erase_if(folders, [&folder](const SavedFolder& f) { return f.id == folder.id; });
                          auto& commands = s.mSession.Commands();
                          commands.SetSetting(kRootsSetting, mi::SavedFoldersJson(folders));

                          // A slot that opened on it, or was left in it, no longer does.
                          for (const char* key : {guitarfx::settings::kResourcesFolderBrowserDefaultLocationByContext,
                                                  guitarfx::settings::kResourcesFolderBrowserLastLocationByContext})
                          {
                              const auto it = s.mState.appSettings.find(key);

                              if (it == s.mState.appSettings.end() || !it->is_object())
                              {
                                  continue;
                              }

                              auto kept = nlohmann::json::object();

                              for (const auto& [context, location] : it->items())
                              {
                                  if (!location.is_object() || location.value("rootId", std::string()) != folder.id)
                                  {
                                      kept[context] = location;
                                  }
                              }

                              if (kept.size() != it->size())
                              {
                                  commands.SetSetting(key, kept);
                              }
                          }

                          mUnreachable.erase(folder.id);
                          mFolderByRoot.erase(folder.id);

                          if (mSource == Source::Folder && mRootId == folder.id)
                          {
                              SetSource(Source::AllFolders);
                          }
                      });
    };

    // From the compact source list the choice was made already: straight to the question.
    if (anchor.width() <= 0.0f && anchor.height() <= 0.0f)
    {
        remove();
        return;
    }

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
    MenuItem rescan{Tr("common.rescan"), false, false, [this, id = folder.id] {
                        s.mSession.Commands().ReindexLocalFolders();

                        if (mSource == Source::Folder && mRootId == id)
                        {
                            EnsureData(true);
                        }
                    }};

    if (!s.mState.localIndex.maintenanceAvailable)
    {
        rescan.disabled = true;
        rescan.tooltip = Tr("library.foldersAreScannedByThe");
    }

    items.push_back(std::move(rescan));
    items.push_back({Tr("library.showInFileManager"), false, false,
                     [this, path = folder.path] { s.mSession.Commands().RevealFileInFolder(path); }});
    items.push_back({Tr("library.removeFromList"), false, false, later(remove)});
    s.OpenDropdown(anchor, std::move(items), 200.0f);
}

void ModelsIrsPage::AddFolder()
{
    // The folder picked comes back as a Topic::ResourceFolders change (FoldersChanged).
    s.mSession.Commands().BrowseResourceFolder();
}

// ── Sources and what they ask for ──

void ModelsIrsPage::OpenCollection(LibraryCollection collection)
{
    Start();
    mCollection = collection;
    SetSource(Source::Collection);
    s.Mark(Shell::kPage);
}

void ModelsIrsPage::SetSource(Source source, const std::string& id)
{
    const bool wasSaved = mSource == Source::SavedFilter;

    if (ShowsCollection() && source != Source::Collection)
    {
        s.Mark(Shell::kPage); // its list and tools take the collection's place
    }

    if (mList && mSource == Source::Folder && !IndexView() && !mFolderPath.empty())
    {
        mScrollByFolder[mi::ComparablePath(mFolderPath)] = mList->Scrolled();
    }

    mSource = source;
    mCopiesKey.clear();
    mCopiesName.clear();
    mDetails.clear();
    mHighlight.clear();
    mAnchor.clear();

    switch (source)
    {
    case Source::SavedFilter:
        mSavedName = id;

        for (const auto& saved :
             lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json())))
        {
            if (saved.name == id)
            {
                const auto sort = mFilter.sort;
                mFilter = saved.filter;
                mFilter.sort = saved.filter.sort.empty() ? sort : saved.filter.sort;
            }
        }

        break;
    case Source::Folder: {
        mRootId = id;
        const auto root = Root();
        const auto left = mFolderByRoot.find(id);
        mFolderPath = root ? (left != mFolderByRoot.end() && mi::IsPathWithin(left->second, root->path) ? left->second
                                                                                                        : root->path)
                           : std::string();
        mRestoreScroll = true;
        s.mSession.Commands().SetSetting(kActiveRootSetting, id);
        break;
    }
    default:

        // Leaving a saved filter for the whole library or All takes its filter off.
        if (wasSaved && (source == Source::Library || source == Source::All))
        {
            const auto sort = mFilter.sort;
            mFilter = Filter{};
            mFilter.sort = sort;
        }

        break;
    }

    if (!LibrarySource())
    {
        // A status of the other kind of source means nothing here.
        mFolderStatus = mFolderStatus == "missing" || mFolderStatus == "offline" ? std::string() : mFolderStatus;
    }

    if (mSearchBox && mSearchBox->get_utf8() != mFilter.query)
    {
        mSearchBox->set_text(mFilter.query);
    }

    ViewChanged(kAll);
}

void ModelsIrsPage::OpenFolder(const std::string& path, bool restoreScroll)
{
    if (mList && !IndexView() && !mFolderPath.empty())
    {
        mScrollByFolder[mi::ComparablePath(mFolderPath)] = mList->Scrolled();
    }

    mFolderPath = path;
    mFolderByRoot[mRootId] = path;
    mRestoreScroll = restoreScroll;
    mDetails.clear();
    mHighlight.clear();
    mAnchor.clear();
    ViewChanged();
}

void ModelsIrsPage::SetSearch(const std::string& text)
{
    if (text == mFilter.query)
    {
        return;
    }

    mFilter.query = text;
    // Not the toolbar: the box being typed in keeps its focus.
    ViewChanged(kCount | kChips | kList);
}

void ModelsIrsPage::ViewChanged(unsigned parts)
{
    // A saved filter changed by hand is no longer that filter.
    if (mSource == Source::SavedFilter)
    {
        bool same = false;

        for (const auto& saved :
             lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json())))
        {
            same = same || (saved.name == mSavedName && lm::SameFilter(saved.filter, mFilter));
        }

        if (!same)
        {
            mSource = Source::Library;
            mSavedName.clear();
            parts |= kRail | (s.mWide ? 0u : kToolbar);
        }
    }

    RememberSource();
    EnsureData(false);
    Refresh(parts);
}

void ModelsIrsPage::EnsureData(bool force)
{
    if (ShowsCollection())
    {
        return; // the shell's state holds them
    }

    if (LibrarySource())
    {
        return;
    }

    if (IndexView())
    {
        const auto wanted = WantedQuery();

        if (force || !mAskedOnce || !(wanted == mAsked))
        {
            // Another folder's rows, or another file's copies, are not shown while this is fetched.
            if (!mAskedOnce || wanted.folderPath != mAsked.folderPath || wanted.contentHash != mAsked.contentHash)
            {
                mPages.files.clear();
                mPages.total = 0;
                mPages.hasMore = false;
            }

            RebuildFiles();
            mAsked = wanted;
            mAskedOnce = true;
            const auto id = mPages.Begin();
            s.mSession.Commands().QueryLocalIndex(mi::IndexRequest(mAsked, id, 0));
        }

        return;
    }

    // A directory: listed when it is not the one held, and asked for once.
    mAskedOnce = false;

    if (AllSource())
    {
        mPages = {};
        RebuildFiles();
        return;
    }

    if (mFolderPath.empty())
    {
        return;
    }

    const bool held = mi::ComparablePath(mFilesPath) == mi::ComparablePath(mFolderPath) &&
                      mi::ComparablePath(s.mState.resourceFolder.path) == mi::ComparablePath(mFolderPath);

    if (force || (!held && mListingAsked != mFolderPath))
    {
        mListingAsked = mFolderPath;
        s.mSession.Commands().ListResourceFolder(mFolderPath);
    }
    else if (held)
    {
        RebuildFiles(); // the sort or the kind may have changed
    }
}

void ModelsIrsPage::RebuildFiles()
{
    mFiles.clear();

    if (IndexView())
    {
        mDirs.clear();
        mFiles.reserve(mPages.files.size());

        for (const auto& file : mPages.files)
        {
            mFiles.push_back(std::make_shared<const File>(file));
        }

        return;
    }

    const auto& listing = s.mState.resourceFolder;

    if (mi::ComparablePath(listing.path) != mi::ComparablePath(mFolderPath))
    {
        // The state's listing is another folder's now (a slot's dialog browsed): what is held of
        // this one is shown until it is asked for again.
        mFilesPath.clear();
        mDirs.clear();
        return;
    }

    mFilesPath = listing.path;
    mFilesError = listing.error;
    mFilesTruncated = listing.truncated;
    mDirs = listing.dirs;
    auto files = listing.files;
    mi::SortFolderFiles(files, mFilter.sort);
    mFiles.reserve(files.size());

    for (auto& file : files)
    {
        mFiles.push_back(std::make_shared<const File>(std::move(file)));
    }
}

void ModelsIrsPage::LibraryChanged()
{
    if (AllSource() && IndexView())
    {
        EnsureData(true);
    }

    // The rail's counts, the count and the rows all follow what the library holds; the menus
    // work their figures out as they open.
    Refresh(kRail | kCount | kList | kBulk);
}

void ModelsIrsPage::SettingsChanged()
{
    const auto source = mSource;
    Validate();

    // A list the engine filters by the stars is asked for again.
    if (IndexView() && (mAsked.favourites || AllSource()))
    {
        EnsureData(true);
    }
    else if (AllSource())
    {
        EnsureData(false);
    }

    Refresh(kRail | kList | kCount | (source != mSource ? kAll : 0u));
}

void ModelsIrsPage::ChainChanged()
{
    Refresh(kList);
}

void ModelsIrsPage::RedrawRows()
{
    if (!Showing())
    {
        return;
    }

    // The list ends clear of the audition bar while it is up, and the row stepped to is brought
    // into view: both are the list's to make.
    if (mFootPad != static_cast<bool>(s.mAudition) || s.mAuditionReveal)
    {
        Refresh(kList);
        return;
    }

    s.mSession.View().refresh();
}

void ModelsIrsPage::FoldersChanged()
{
    auto& state = s.mState;

    // A folder picked with Add folder…: saved, and shown.
    if (!state.pickedResourceFolder.empty())
    {
        const auto picked = std::exchange(state.pickedResourceFolder, std::string());
        auto folders = mi::SavedFolders(state.appSettings);
        bool added = false;
        const auto id = mi::AddSavedFolder(folders, picked, &added);

        if (added)
        {
            s.mSession.Commands().SetSetting(kRootsSetting, mi::SavedFoldersJson(folders));

            if (state.localIndex.maintenanceAvailable)
            {
                s.mSession.Commands().ReindexLocalFolders();
            }
        }

        // The setting arrives a moment later: the source is set now, and found then.
        mSource = Source::Folder;
        mRootId = id;
        mFolderPath = picked;
        mFolderByRoot[id] = picked;
        mCopiesKey.clear();
        mSelected.clear();
        s.mSession.Commands().SetSetting(kActiveRootSetting, id);
        EnsureData(true);
        Refresh(kAll);
        return;
    }

    if (LibrarySource())
    {
        // Only the rail's count of indexed files is of the folders; mark any cached index query
        // stale if entries changed while away so switching back to All or Folders re-queries.
        if (const auto stamp = IndexStamp(); stamp != mIndexStamp)
        {
            const bool ended = mScanning && !state.localIndex.running;
            const auto countsStamp = IndexCountsStamp();
            const bool countsChanged = mIndexKnown && !state.localIndex.running && countsStamp != mIndexCountsStamp;
            mScanning = state.localIndex.running;
            mIndexStamp = stamp;
            mIndexCountsStamp = countsStamp;
            mIndexKnown = state.localIndex.known;

            if (ended || countsChanged)
            {
                mAskedOnce = false;
            }

            Refresh(kRail);
        }

        return;
    }

    unsigned parts = 0;

    if (IndexView())
    {
        if (mPages.Accept(state.localIndexResults))
        {
            RebuildFiles();
            parts |= kList | kCount;
        }
    }
    else
    {
        const auto& listing = state.resourceFolder;

        if (!mFolderPath.empty() && mi::ComparablePath(listing.path) == mi::ComparablePath(mFolderPath))
        {
            // The listing asked for, or more of the one shown (its files' metadata comes after it
            // in batches): counted rather than compared, as it comes often.
            std::size_t stamp = listing.files.size() * 31 + listing.dirs.size() + (listing.error.empty() ? 0 : 7);

            for (const auto& file : listing.files)
            {
                stamp = stamp * 31 + (file.metadata.empty() ? 0 : 1) + (file.inLibrary ? 2 : 0) + file.tags.size() * 4;
            }

            const bool awaited = mListingAsked == mFolderPath;

            if (awaited || stamp != mListingStamp)
            {
                mListingStamp = stamp;
                mListingAsked.clear();
                RebuildFiles();
                parts |= kList | kCount | kPath;

                // A saved folder that cannot be read at its top: its drive is away.
                if (const auto root = Root())
                {
                    const bool atTop = mi::ComparablePath(root->path) == mi::ComparablePath(mFolderPath);
                    const bool was = mUnreachable.count(root->id) > 0;
                    const bool is = atTop ? !listing.error.empty() : was;

                    if (was != is)
                    {
                        is ? (void)mUnreachable.insert(root->id) : (void)mUnreachable.erase(root->id);
                        parts |= kRail;
                    }
                }
            }
        }
    }

    // The index's own figures: the rail's count, the path row's problem chips. A scan that
    // ended or changed counts may have found files: what is shown is asked for again.
    if (const auto stamp = IndexStamp(); stamp != mIndexStamp)
    {
        const bool ended = mScanning && !state.localIndex.running;
        const auto countsStamp = IndexCountsStamp();
        const bool countsChanged = mIndexKnown && !state.localIndex.running && countsStamp != mIndexCountsStamp;
        mScanning = state.localIndex.running;
        mIndexStamp = stamp;
        mIndexCountsStamp = countsStamp;
        mIndexKnown = state.localIndex.known;
        parts |= kRail | kPath;

        if (ended || countsChanged)
        {
            EnsureData(true);
        }
    }

    Refresh(parts);
}

// ── The keyboard's place ──

const ModelsIrsPage::Listed* ModelsIrsPage::Find(const std::string& key) const
{
    const auto at = mListedAt.find(key);
    return at == mListedAt.end() ? nullptr : &mListed[at->second];
}

void ModelsIrsPage::Reveal(const std::string& key)
{
    const auto* row = Find(key);

    if (row == nullptr || !mList)
    {
        return;
    }

    mList->Reveal(row->top, row->top + ResourceRow::kHeight);
    s.mSession.View().layout();
    s.mSession.View().refresh();
}

bool ModelsIrsPage::Key(const el::key_info& k)
{
    using el::key_code;

    if (!Showing() || mListed.empty() || (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super)) != 0)
    {
        return false;
    }

    if (k.key == key_code::up || k.key == key_code::down)
    {
        const auto at = mListedAt.find(mHighlight);
        std::size_t next = 0;

        if (at != mListedAt.end())
        {
            next = k.key == key_code::down ? std::min(at->second + 1, mListed.size() - 1)
                                           : (at->second == 0 ? 0 : at->second - 1);
        }
        else if (k.key == key_code::up)
        {
            next = mListed.size() - 1;
        }

        mHighlight = mListed[next].key;
        Reveal(mHighlight);
        return true;
    }

    if (mHighlight.empty() || Find(mHighlight) == nullptr || k.action == el::key_action::repeat)
    {
        return false;
    }

    if (k.key == key_code::enter || k.key == key_code::kp_enter)
    {
        Listen(mHighlight);
        return true;
    }

    if (k.key == key_code::space)
    {
        Tick(mHighlight, (k.modifiers & el::mod_shift) != 0);
        s.mSession.View().refresh();
        return true;
    }

    return false;
}
} // namespace nanoq::ui
