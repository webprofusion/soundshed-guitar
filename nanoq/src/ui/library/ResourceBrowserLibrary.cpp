// Consolidated Library + Folders pane for the Effect Resource Picker dialog
// (ResourceBrowserLibrary.h): rail, unified toolbar, aggregated Category/Tags selectors,
// chips row, folder path/default controls, and source/folder state management.

#include "ui/library/ResourceBrowserLibrary.h"
#include "config/AppConfig.generated.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <cctype>
#include <string_view>

namespace nanoq::ui
{
using namespace resource_browser;
using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;
namespace mi = guitarfx::uiclient::models_irs;

namespace
{
constexpr float kPickerRailWidth = 180.0f;
constexpr float kPickerRailGap = 12.0f;
constexpr std::string_view kSavedPrefix = "library:saved:";
constexpr std::string_view kRootPrefix = "folders:root:";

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

std::string Lowered(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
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

PickerLibraryPane::PickerLibraryPane(Shell& shell, Config config)
    : s(shell), mNodeId(std::move(config.nodeId)), mResourceType(std::move(config.resourceType)),
      mResourceIndex(config.resourceIndex), mRole(std::move(config.role)),
      mCategoryHint(std::move(config.categoryHint)), mPickOnly(config.pickOnly), mDialogWidth(config.dialogWidth),
      mCb(std::move(config.callbacks)), mSelectedId(std::move(config.selectedId)),
      mSelectedPath(std::move(config.selectedPath)), mOpenPacks(std::move(config.memory.openPacks)),
      mSessionFolderRootId(std::move(config.memory.sessionFolderRootId)),
      mSessionFolderPath(std::move(config.memory.sessionFolderPath)),
      mFolderScrollPositions(std::move(config.memory.folderScrollPositions)),
      mLastVisitedChildByParent(std::move(config.memory.lastVisitedChildByParent))
{
    mFilter.type = mResourceType;
    mFilter.query = config.memory.query;
    mFilter.architecture =
        (mResourceType == "nam" && !config.memory.arch.empty()) ? config.memory.arch : std::string("all");
    mFilter.creator = config.memory.creator.empty() ? std::string("all") : config.memory.creator;
    mFilter.source = config.memory.source.empty() ? std::string("all") : config.memory.source;
    mFilter.usage = config.memory.usage.empty() ? std::string("all") : config.memory.usage;
    mFilter.sort = config.memory.sort.empty() ? std::string("name") : config.memory.sort;
    mFilter.favoritesOnly = config.memory.favouritesOnly;
    mFilter.tags = config.memory.tags;
    mFolderStatus = config.memory.folderStatus;

    // Resolve initial source from memory.
    const auto& key = config.memory.sourceKey;

    if (!mPickOnly && key == "all" && LibraryOn())
    {
        mSource = Source::All;
    }
    else if (!mPickOnly && key == "folders:all")
    {
        mSource = Source::AllFolders;
    }
    else if (!mPickOnly && key.rfind(kRootPrefix, 0) == 0)
    {
        const auto wanted = key.substr(kRootPrefix.size());

        for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
        {
            if (folder.id == wanted)
            {
                mSource = Source::Folder;
                mRootId = folder.id;
                break;
            }
        }
    }
    else if (key == "library:favourites")
    {
        mSource = Source::Favourites;
    }
    else if (key.rfind(kSavedPrefix, 0) == 0)
    {
        const auto wanted = key.substr(kSavedPrefix.size());

        for (const auto& saved : ScopedSavedFilters())
        {
            if (Lowered(saved.name) == Lowered(wanted))
            {
                mSource = Source::SavedFilter;
                mSavedName = saved.name;
                break;
            }
        }
    }

    if (!LibraryOn() && !mPickOnly && !IsFolderSource())
    {
        const auto folders = mi::SavedFolders(s.mState.appSettings);
        mSource = folders.empty() ? Source::AllFolders : Source::Folder;

        if (!folders.empty())
        {
            mRootId = folders.front().id;
        }
    }

    InitializeFromConfig();
}

void PickerLibraryPane::InitializeFromConfig()
{
    // Initial slot category hint (applied in Library mode; cleared when switching to Folders
    // unless explicitly chosen by the user so raw uncategorized disk folders list cleanly).
    const auto available = LibraryCategories(s.mState, mResourceType);
    const auto hint = !mCategoryHint.empty()  ? mCategoryHint
                      : mResourceType == "ir" ? std::string(mRole.gear == "space" ? "reverb" : "cab")
                                              : mRole.gear;
    std::string resolvedCat = ResolveLibraryCategoryFromHint(hint, available).value_or(std::string());
    const auto* chosen = mSelectedId.empty() ? nullptr : s.mState.FindLibraryResource(mResourceType, mSelectedId);
    const std::string chosenCat = chosen == nullptr
                                      ? std::string()
                                      : (chosen->category.empty() ? std::string("Uncategorized") : chosen->category);

    if (chosen != nullptr && !resolvedCat.empty() && !mi::SameCategory(resolvedCat, chosenCat))
    {
        const bool held = std::any_of(available.begin(), available.end(),
                                      [&chosenCat](const std::string& c) { return mi::SameCategory(c, chosenCat); });
        resolvedCat = held ? chosenCat : std::string();
    }

    if (!resolvedCat.empty() && !IsFolderSource() && !IsAllSource())
    {
        mFilter.category = resolvedCat;
        mCategoryFromSlotHint = true;
    }
    else
    {
        mFilter.category = "all";
        mCategoryFromSlotHint = false;
    }

    // Resolve initial folder location for this slot: session -> default -> persisted -> active -> first.
    const auto folders = mi::SavedFolders(s.mState.appSettings);
    const auto tryLocation = [&](const std::string& candRootId, const std::string& candPath) -> bool {
        if (candRootId.empty())
        {
            return false;
        }

        for (const auto& folder : folders)
        {
            if (folder.id == candRootId)
            {
                if (mRootId.empty())
                {
                    mRootId = folder.id;
                }

                if (folder.id == mRootId)
                {
                    mFolderPath = IsPathWithinRoot(candPath, folder.path) ? candPath : folder.path;
                    mFolderByRoot[folder.id] = mFolderPath;
                    return true;
                }
            }
        }

        return false;
    };

    bool found = tryLocation(mSessionFolderRootId, mSessionFolderPath);

    if (!found)
    {
        if (const auto def = DefaultLocationForRole())
        {
            found = tryLocation(def->first, def->second);
        }
    }

    if (!found)
    {
        if (const auto it = s.mState.appSettings.find(kLastLocationsSetting);
            it != s.mState.appSettings.end() && it->is_object())
        {
            const auto roleKey = RoleContextKey(mRole.context);
            const nlohmann::json* last = nullptr;

            if (it->contains(mRole.context) && (*it)[mRole.context].is_object())
            {
                last = &(*it)[mRole.context];
            }
            else if (it->contains(roleKey) && (*it)[roleKey].is_object())
            {
                last = &(*it)[roleKey];
            }

            if (last != nullptr)
            {
                found = tryLocation(last->value("rootId", std::string()), last->value("path", std::string()));
            }
        }
    }

    if (!found)
    {
        found = tryLocation(s.mState.appSettings.value(kActiveRootSetting, std::string()), std::string());
    }

    if (!found && !folders.empty())
    {
        if (mRootId.empty())
        {
            mRootId = folders.front().id;
        }

        if (const auto root = Root())
        {
            mFolderPath = root->path;
            mFolderByRoot[root->id] = mFolderPath;
        }
    }

    mIndexStamp = IndexStamp();
    mIndexCountsStamp = IndexCountsStamp();
    mIndexKnown = s.mState.localIndex.known;
    mScanning = s.mState.localIndex.running;
    s.mSession.Commands().GetLocalIndexStatus();
    s.mSession.Client().Send("requestResourceLibrary");

    if (IsFolderSource())
    {
        mRestoreScroll = true;
    }
}

bool PickerLibraryPane::LibraryOn() const
{
    return mPickOnly || IsFeatureEnabled(s.mState, Feature::ResourceLibrary);
}

bool PickerLibraryPane::IsAllSource() const
{
    return !mPickOnly && mSource == Source::All;
}

bool PickerLibraryPane::IsFolderSource() const
{
    return !mPickOnly && (mSource == Source::AllFolders || mSource == Source::Folder);
}

bool PickerLibraryPane::ShowRail() const
{
    return !mPickOnly && mDialogWidth >= 680.0f;
}

bool PickerLibraryPane::IndexView() const
{
    if (IsAllSource())
    {
        return mFolderStatus != "inLibrary";
    }

    if (!IsFolderSource())
    {
        return false;
    }

    return mSource == Source::AllFolders || !mFilter.query.empty() || mFilter.category != "all" ||
           !mFilter.tags.empty() || !mFolderStatus.empty() || mFilter.favoritesOnly;
}

std::string PickerLibraryPane::SourceKey() const
{
    switch (mSource)
    {
    case Source::All:
        return "all";
    case Source::Favourites:
        return "library:favourites";
    case Source::SavedFilter:
        return std::string(kSavedPrefix) + mSavedName;
    case Source::AllFolders:
        return "folders:all";
    case Source::Folder:
        return std::string(kRootPrefix) + mRootId;
    default:
        return "library:all";
    }
}

std::optional<PickerLibraryPane::SavedFolder> PickerLibraryPane::Root() const
{
    for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
    {
        if (folder.id == mRootId)
        {
            return folder;
        }
    }

    return std::nullopt;
}

std::optional<std::pair<std::string, std::string>> PickerLibraryPane::DefaultLocationForRole() const
{
    const auto defaults = s.mState.appSettings.find(kDefaultLocationsSetting);

    if (defaults == s.mState.appSettings.end() || !defaults->is_object())
    {
        return std::nullopt;
    }

    const auto roleKey = RoleContextKey(mRole.context);

    if (!defaults->contains(roleKey) || !(*defaults)[roleKey].is_object())
    {
        return std::nullopt;
    }

    const auto& entry = (*defaults)[roleKey];
    const auto defRootId = entry.value("rootId", std::string());
    const auto defPath = entry.value("path", std::string());

    for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
    {
        if (folder.id == defRootId)
        {
            return std::make_pair(folder.id, IsPathWithinRoot(defPath, folder.path) ? defPath : folder.path);
        }
    }

    return std::nullopt;
}

std::vector<lm::SavedFilter> PickerLibraryPane::ScopedSavedFilters() const
{
    std::vector<lm::SavedFilter> out;

    for (const auto& saved :
         lm::ParseSavedFilters(s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json())))
    {
        if (saved.filter.type == "all" || saved.filter.type == mResourceType)
        {
            out.push_back(saved);
        }
    }

    return out;
}

PickerLibraryPane::Filter PickerLibraryPane::EffectiveFilter() const
{
    auto filter = mFilter;
    filter.type = mResourceType;
    filter.favoritesOnly = filter.favoritesOnly || mSource == Source::Favourites;
    return filter;
}

mi::IndexQuery PickerLibraryPane::WantedQuery() const
{
    mi::IndexQuery query;
    query.folderPath = mSource == Source::Folder ? mFolderPath : std::string();
    query.query = mFilter.query;
    query.type = mResourceType;
    query.category = mFilter.category;
    query.status = mFolderStatus;
    query.tags = mFilter.tags;
    query.favourites = mFilter.favoritesOnly;
    query.excludeInLibrary = IsAllSource();
    query.sort = mFilter.sort == "recent" || mFilter.sort == "size" ? mFilter.sort : std::string("name");
    return query;
}

float PickerLibraryPane::MainWidth() const
{
    const float inner = std::max(280.0f, mDialogWidth - 32.0f);
    return ShowRail() ? std::max(260.0f, inner - kPickerRailWidth - kPickerRailGap) : inner;
}

float PickerLibraryPane::ListWidth() const
{
    return std::max(240.0f, MainWidth() - 10.0f);
}

std::string PickerLibraryPane::SourceLabel() const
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
    default:

        if (const auto root = Root())
        {
            return root->label;
        }

        return Tr("common.folders");
    }
}

std::size_t PickerLibraryPane::IndexStamp() const
{
    const auto& index = s.mState.localIndex;
    std::size_t stamp = index.known ? 1 : 0;

    for (const auto part :
         {static_cast<std::int64_t>(index.running), static_cast<std::int64_t>(index.maintenanceAvailable),
          index.totalEntries, index.presentLocations, index.missingLocations, index.offlineLocations,
          static_cast<std::int64_t>(index.facets.categories.size()),
          static_cast<std::int64_t>(index.facets.tagCounts.size())})
    {
        stamp = stamp * 1099511628211ull ^ std::hash<std::int64_t>{}(part);
    }

    return stamp;
}

std::size_t PickerLibraryPane::IndexCountsStamp() const
{
    const auto& index = s.mState.localIndex;
    std::size_t stamp = 14695981039346656037ull;

    for (const auto part : {index.totalEntries, index.presentLocations, index.missingLocations, index.offlineLocations})
    {
        stamp = stamp * 1099511628211ull ^ std::hash<std::int64_t>{}(part);
    }

    return stamp;
}

Ptr PickerLibraryPane::Build()
{
    EnsureData(true);
    FillNow(kAll, false);

    auto main = Col({mToolbarSlot, mChipsSlot, mPathSlot, VGap(6), Stretch(mListSlot, 1.0)});

    if (!ShowRail())
    {
        return main;
    }

    auto divider = FixedWidth(1, Fill(s.mTheme.ModalRule(), std::make_shared<el::element>()));
    return Row({FixedWidth(kPickerRailWidth, mRailSlot), HGap(kPickerRailGap * 0.5f), divider,
                HGap(kPickerRailGap * 0.5f), Stretch(main, 1.0)});
}

void PickerLibraryPane::Close()
{
    SaveCurrentFolderScroll();
    mOpen = false;
    mCb = {};
}

void PickerLibraryPane::Refresh(unsigned parts)
{
    if (!mOpen)
    {
        return;
    }

    const bool first = mPosted == 0;
    mPosted |= parts;

    if (!first)
    {
        return;
    }

    s.mSession.View().post([weak = weak_from_this(), alive = std::weak_ptr<bool>(s.mAlive)] {
        if (const auto self = weak.lock(); self && alive.lock() && self->mOpen)
        {
            const unsigned todo = self->mPosted;
            self->mPosted = 0;
            self->FillNow(todo, true);
        }
    });
}

void PickerLibraryPane::FillNow(unsigned parts, bool relayout)
{
    if (parts & kRail)
    {
        Fill(*mRailSlot, ShowRail() ? BuildRail() : std::make_shared<el::element>());
    }

    if (parts & kList)
    {
        Fill(*mListSlot, BuildList());
    }

    if (parts & kCount)
    {
        Fill(*mCountSlot, BuildCount());
    }

    if (parts & kToolbar)
    {
        Fill(*mToolbarSlot, BuildToolbar());
    }

    if (parts & kChips)
    {
        Fill(*mChipsSlot, BuildChips());
    }

    if (parts & kPath)
    {
        Fill(*mPathSlot, BuildPath());
    }

    if (relayout)
    {
        s.mSession.View().layout();
        s.mSession.View().refresh();
    }
}

void PickerLibraryPane::ViewChanged(unsigned parts)
{
    EnsureData(false);
    Refresh(parts);
}

void PickerLibraryPane::EnsureData(bool force)
{
    if (!IsFolderSource() && !IsAllSource())
    {
        return;
    }

    if (IndexView())
    {
        const auto query = WantedQuery();

        if (force || !mAskedOnce || !(query == mAsked))
        {
            mAsked = query;
            mAskedOnce = true;
            const auto requestId = mPages.Begin();
            s.mSession.Commands().QueryLocalIndex(mi::IndexRequest(query, requestId, 0));
        }

        return;
    }

    if (IsAllSource())
    {
        mAskedOnce = false;
        mPages = {};
        mListedFiles.clear();
        return;
    }

    const auto root = Root();

    if (!root)
    {
        return;
    }

    if (mFolderPath.empty() || !IsPathWithinRoot(mFolderPath, root->path))
    {
        mFolderPath = root->path;
    }

    if (force || mListingAsked != mFolderPath)
    {
        mListingAsked = mFolderPath;
        s.mSession.Commands().ListResourceFolder(mFolderPath);
    }
}

void PickerLibraryPane::SetSource(Source source, const std::string& id)
{
    if (mPickOnly && (source == Source::All || source == Source::AllFolders || source == Source::Folder))
    {
        return;
    }

    if (IsFolderSource() && !IndexView())
    {
        SaveCurrentFolderScroll();
    }

    const bool wasSaved = mSource == Source::SavedFilter;
    const bool wasNonLibrary = IsFolderSource() || IsAllSource();
    mSource = source;

    if (source == Source::SavedFilter)
    {
        mSavedName = id;

        for (const auto& saved : ScopedSavedFilters())
        {
            if (saved.name == id)
            {
                mFilter = saved.filter;
                mFilter.type = mResourceType;
                mCategoryFromSlotHint = false;
                break;
            }
        }
    }
    else
    {
        if (wasSaved)
        {
            const auto sort = mFilter.sort;
            mFilter = Filter{};
            mFilter.type = mResourceType;
            mFilter.sort = sort;
            mCategoryFromSlotHint = false;
        }

        if (source == Source::Folder)
        {
            mRootId = id;

            if (const auto root = Root())
            {
                const auto it = mFolderByRoot.find(root->id);

                if (it != mFolderByRoot.end() && IsPathWithinRoot(it->second, root->path))
                {
                    mFolderPath = it->second;
                }
                else
                {
                    const auto def = DefaultLocationForRole();
                    mFolderPath = (def && def->first == root->id && IsPathWithinRoot(def->second, root->path))
                                      ? def->second
                                      : root->path;
                }

                mFolderByRoot[root->id] = mFolderPath;
                s.mSession.Commands().SetSetting(kActiveRootSetting, root->id);
                RememberFolderLocation(mFolderPath);
            }
        }
    }

    if ((IsFolderSource() || IsAllSource()) && !wasNonLibrary && mCategoryFromSlotHint)
    {
        mFilter.category = "all";
        mCategoryFromSlotHint = false;
    }

    if (mSearchBox)
    {
        mSearchBox->set_text(mFilter.query);
    }

    mExpandedId.clear();
    mExpandedPath.clear();
    EnsureData(true);
    Refresh(kAll);
}

void PickerLibraryPane::OpenFolder(const std::string& path, bool restoreScroll)
{
    if (!restoreScroll)
    {
        SaveCurrentFolderScroll();
    }

    mRestoreScroll = restoreScroll;
    mFolderPath = path;

    if (!mRootId.empty())
    {
        mFolderByRoot[mRootId] = path;
    }

    mFilter.query.clear();
    mFilter.category = "all";
    mFilter.tags.clear();
    mFilter.favoritesOnly = false;
    mFolderStatus.clear();
    mCategoryFromSlotHint = false;

    if (mSearchBox)
    {
        mSearchBox->set_text("");
    }

    mExpandedPath.clear();
    RememberFolderLocation(path);
    mListingAsked = path;
    s.mSession.Commands().ListResourceFolder(path);
    Refresh(kAll);
}

void PickerLibraryPane::RememberFolderLocation(const std::string& path)
{
    if (mRootId.empty() || path.empty())
    {
        return;
    }

    mSessionFolderRootId = mRootId;
    mSessionFolderPath = path;
    auto locations = s.mState.appSettings.value(kLastLocationsSetting, nlohmann::json::object());

    if (!locations.is_object())
    {
        locations = nlohmann::json::object();
    }

    locations[mRole.context] = {{"rootId", mRootId}, {"path", path}};
    s.mSession.Commands().SetSetting(kLastLocationsSetting, locations);
}

void PickerLibraryPane::SaveCurrentFolderScroll()
{
    if (!mFilesPath.empty())
    {
        if (const auto old = mFolderList.lock())
        {
            mFolderScrollPositions[ComparablePath(mFilesPath)] = old->Scrolled();
        }
    }
}

void PickerLibraryPane::SetSearch(const std::string& text)
{
    if (mFilter.query == text)
    {
        return;
    }

    mFilter.query = text;
    ViewChanged(kCount | kChips | kPath | kList);
}

int PickerLibraryPane::FiltersSet() const
{
    if (!IsFolderSource() && !IsAllSource())
    {
        return (mResourceType != "ir" && mFilter.architecture != "all" ? 1 : 0) + (mFilter.source != "all" ? 1 : 0) +
               (mFilter.usage != "all" ? 1 : 0);
    }

    return mFolderStatus.empty() ? 0 : 1;
}

bool PickerLibraryPane::AnythingFiltered() const
{
    return !mFilter.query.empty() || mFilter.category != "all" || mFilter.favoritesOnly || !mFilter.tags.empty() ||
           ((!IsFolderSource() && !IsAllSource()) ? (mFilter.creator != "all" || FiltersSet() > 0)
                                                  : !mFolderStatus.empty());
}

void PickerLibraryPane::ClearChips()
{
    mFilter.tags.clear();
    mFilter.creator = "all";
    mFilter.usage = "all";
    mFilter.architecture = "all";
    mFilter.source = "all";
    mFolderStatus.clear();
}

void PickerLibraryPane::ResetFilters()
{
    const auto sort = mFilter.sort;
    mFilter = Filter{};
    mFilter.type = mResourceType;
    mFilter.sort = sort;
    mCategoryFromSlotHint = false;
    mFolderStatus.clear();

    if (mSearchBox)
    {
        mSearchBox->set_text("");
    }

    ViewChanged(kAll);
}

std::string PickerLibraryPane::FolderImportCategory() const
{
    if (mResourceType == "ir")
    {
        return std::string(mRole.gear == "space" ? "reverb" : "cab");
    }

    if (!mRole.gear.empty() && mRole.gear != "full-rig")
    {
        return mRole.gear;
    }

    return s.mState.resourceFolder.name.empty() ? std::string(Tr("common.folder")) : s.mState.resourceFolder.name;
}

void PickerLibraryPane::SaveFolderFile(const File& file, const std::optional<std::string>& name,
                                       const std::optional<std::string>& category,
                                       const std::optional<std::vector<std::string>>& tags, bool load)
{
    std::string sourceFolder = mFolderPath.empty() ? s.mState.resourceFolder.path : mFolderPath;

    if (const auto root = Root(); root && !root->path.empty())
    {
        sourceFolder = root->path;
    }

    const auto saved = BuildFolderImport(file, s.mSession.FolderLookup().DetailsFor(file), FolderImportCategory(),
                                         sourceFolder, name, category, tags);
    s.mSession.Commands().SaveLocalLibraryResource(file.resourceType, file.path, saved.name, saved.metadata,
                                                   load ? mNodeId : std::string(), load ? mResourceIndex : -1,
                                                   saved.category, saved.tags);
}

void PickerLibraryPane::ConfirmFolderFile(const std::string& filePath)
{
    if (filePath.empty())
    {
        return;
    }

    const auto matchPath = ComparablePath(filePath);
    const auto confirmFile = [this](const File& file) {
        if (const auto* entry = mi::LibraryEntryOf(s.mState, file))
        {
            s.mSession.Commands().SetNodeResource(mNodeId, mResourceType, entry->id, mResourceIndex);
        }
        else
        {
            SaveFolderFile(file, std::nullopt, std::nullopt, std::nullopt, true);
        }
    };

    for (const auto& f : mListedFiles)
    {
        if (ComparablePath(f.path) == matchPath)
        {
            confirmFile(f);
            return;
        }
    }

    for (const auto& f : s.mState.resourceFolder.files)
    {
        if (ComparablePath(f.path) == matchPath)
        {
            confirmFile(f);
            return;
        }
    }
}

void PickerLibraryPane::SyncSelection(const std::string& resourceId, const std::string& filePath)
{
    mSelectedId = resourceId;
    mSelectedPath = filePath;
    Refresh(kToolbar | kList);
}

void PickerLibraryPane::RevealLibraryEntry(const std::string& resourceId, const std::string& packKey)
{
    if (IsFolderSource())
    {
        mSource = Source::Library;
    }

    if (!packKey.empty())
    {
        mOpenPacks[packKey] = true;
        mOpenPackSections[packKey] = "models";
    }

    mSelectedId = resourceId;
    mExpandedId = resourceId;
    mPendingRevealId = resourceId;
    Refresh(kAll);
    ScrollSelectedIntoView();
}

void PickerLibraryPane::ResetFiltersIfEntryHidden(const std::string& resourceId)
{
    if (IsFolderSource())
    {
        mSource = Source::Library;
    }

    const auto entries = FilteredLibraryEntries();
    const bool visible = std::any_of(entries.begin(), entries.end(),
                                     [&resourceId](const LibraryResource* r) { return r->id == resourceId; });

    if (!visible)
    {
        mFilter.query.clear();
        mFilter.favoritesOnly = false;
        mFilter.tags.clear();
        mFilter.category = "all";
        mCategoryFromSlotHint = false;

        if (mSearchBox)
        {
            mSearchBox->set_text("");
        }
    }

    Refresh(kAll);
}

void PickerLibraryPane::ScrollSelectedIntoView()
{
    s.mSession.View().post([weak = weak_from_this(), alive = std::weak_ptr<bool>(s.mAlive)] {
        const auto self = weak.lock();

        if (!self || !alive.lock() || !self->mOpen || self->IsFolderSource())
        {
            return;
        }

        if (const auto row = self->mSelectedRow.lock())
        {
            self->s.mSession.View().layout();
            self->s.mSession.View().in_context_do(
                *row, [](const el::context& ctx) { el::scrollable::find(ctx).scroll_into_view(ctx.bounds); });
            self->s.mSession.View().refresh();
        }
    });
}

void PickerLibraryPane::HandleFolderPicked(const std::string& path)
{
    if (path.empty() || mPickOnly)
    {
        return;
    }

    auto folders = mi::SavedFolders(s.mState.appSettings);
    bool added = false;
    const auto id = mi::AddSavedFolder(folders, path, &added);

    if (added)
    {
        s.mSession.Commands().SetSetting(kRootsSetting, mi::SavedFoldersJson(folders));
    }

    mSource = Source::Folder;
    mRootId = id;
    mFolderPath = path;
    mFolderByRoot[id] = path;
    s.mSession.Commands().SetSetting(kActiveRootSetting, id);
    RememberFolderLocation(path);
    OpenFolder(path, false);
}

void PickerLibraryPane::OnFoldersChanged()
{
    unsigned parts = 0;
    const auto stamp = IndexStamp();

    if (stamp != mIndexStamp)
    {
        const bool finished = mScanning && !s.mState.localIndex.running;
        const auto countsStamp = IndexCountsStamp();
        const bool countsChanged = mIndexKnown && !s.mState.localIndex.running && countsStamp != mIndexCountsStamp;
        mIndexStamp = stamp;
        mIndexCountsStamp = countsStamp;
        mIndexKnown = s.mState.localIndex.known;
        mScanning = s.mState.localIndex.running;
        parts |= kRail | kToolbar | kPath;

        if (finished || countsChanged)
        {
            if (IsFolderSource() || IsAllSource())
            {
                EnsureData(true);
            }
            else
            {
                mAskedOnce = false;
            }
        }
    }

    if ((IsFolderSource() || IsAllSource()) && IndexView())
    {
        if (mPages.Accept(s.mState.localIndexResults))
        {
            RebuildFiles();
            parts |= kCount | kList;
        }
    }
    else if (IsFolderSource())
    {
        const auto& listing = s.mState.resourceFolder;

        if (!mFolderPath.empty() &&
            (ComparablePath(listing.path) == ComparablePath(mFolderPath) || !listing.error.empty()))
        {
            std::size_t listingStamp =
                listing.files.size() * 31 + listing.dirs.size() + (listing.error.empty() ? 0 : 7);

            for (const auto& file : listing.files)
            {
                listingStamp = listingStamp * 31 + (file.metadata.empty() ? 0 : 1) + (file.inLibrary ? 2 : 0) +
                               file.tags.size() * 4;
            }

            const bool awaited = mListingAsked == mFolderPath;

            if (awaited || listingStamp != mListingStamp)
            {
                mListingStamp = listingStamp;
                mListingAsked.clear();

                if (!listing.error.empty() && !mRootId.empty())
                {
                    mUnreachable.insert(mRootId);
                }
                else if (!mRootId.empty())
                {
                    mUnreachable.erase(mRootId);
                }

                RebuildFiles();
                parts |= kRail | kToolbar | kCount | kPath | kList;
            }
        }
    }

    if (parts != 0)
    {
        Refresh(parts);
    }
}

void PickerLibraryPane::OnLibraryChanged()
{
    if (IsFolderSource())
    {
        RebuildFiles();
    }
    else if (IsAllSource() && IndexView())
    {
        EnsureData(true);
    }

    Refresh(kRail | kToolbar | kCount | kList);

    if (!mPendingRevealId.empty() && mSelectedId == mPendingRevealId)
    {
        mPendingRevealId.clear();
        ScrollSelectedIntoView();
    }
}

void PickerLibraryPane::OnSettingsChanged()
{
    if (mSource == Source::Folder && !Root())
    {
        mSource = LibraryOn() ? Source::Library : Source::AllFolders;
        mRootId.clear();
        mFolderPath.clear();
    }
    else if (mSource == Source::SavedFilter)
    {
        const auto saved = ScopedSavedFilters();

        if (std::none_of(saved.begin(), saved.end(), [this](const lm::SavedFilter& f) { return f.name == mSavedName; }))
        {
            mSource = Source::Library;
            mSavedName.clear();
        }
    }

    if ((IsFolderSource() || IsAllSource()) && IndexView() && (mAsked.favourites || IsAllSource()))
    {
        EnsureData(true);
    }

    Refresh(kAll);
}

PickerLibraryMemorySnapshot PickerLibraryPane::CaptureMemory() const
{
    PickerLibraryMemorySnapshot out;
    out.sourceKey = SourceKey();
    out.query = mFilter.query;
    out.category = mFilter.category == "all" ? std::string() : mFilter.category;
    out.arch = mFilter.architecture == "all" ? std::string() : mFilter.architecture;
    out.creator = mFilter.creator == "all" ? std::string() : mFilter.creator;
    out.source = mFilter.source;
    out.usage = mFilter.usage;
    out.sort = mFilter.sort;
    out.folderStatus = mFolderStatus;
    out.tags = mFilter.tags;
    out.favouritesOnly = mFilter.favoritesOnly;
    out.openPacks = mOpenPacks;
    out.sessionFolderRootId = mSessionFolderRootId;
    out.sessionFolderPath = mSessionFolderPath;
    out.folderScrollPositions = mFolderScrollPositions;
    out.lastVisitedChildByParent = mLastVisitedChildByParent;
    return out;
}

// ── Rail & Toolbar ─────────────────────────────────────────────────────────────

Ptr PickerLibraryPane::BuildRail()
{
    std::vector<Ptr> column;
    const auto heading = [this](const char* text) {
        auto title = std::make_shared<Text>(s.mTheme, text, 9.5f, Weight::SemiBold);
        title->Colour(s.mTheme.TextMuted());
        title->AccessHeading(3);
        return Ptr(FixedHeight(24, Pad(8, 8, 0, 2, title)));
    };

    if (LibraryOn())
    {
        std::size_t libCount = 0;
        std::size_t favCount = 0;

        if (const auto it = s.mState.resources.find(mResourceType); it != s.mState.resources.end())
        {
            const std::set<std::string> preferred =
                mSelectedId.empty() ? std::set<std::string>{} : std::set<std::string>{mSelectedId};
            const auto dedup = DeduplicateResources(it->second, preferred);
            libCount = dedup.deduped.size();

            for (const auto* r : dedup.deduped)
            {
                if (IsLibraryResourceFavorite(s.mState, *r))
                {
                    ++favCount;
                }
            }
        }

        if (!mPickOnly)
        {
            auto combined = std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.all"),
                                                        mi::Grouped(mi::AggregatedTotalCount(s.mState, mResourceType)),
                                                        mSource == Source::All);
            combined->Tooltip(Tr("library.everythingInYourLibraryAnd"));
            combined->onClick = [this] { SetSource(Source::All); };
            column.push_back(combined);
        }

        column.push_back(heading(TrUpper("common.library")));
        auto all =
            std::make_shared<RailEntry>(s.mTheme, s.mIcons, mPickOnly ? Tr("common.all") : Tr("common.allLibrary"),
                                        mi::Grouped(static_cast<std::int64_t>(libCount)), mSource == Source::Library);
        all->onClick = [this] { SetSource(Source::Library); };
        column.push_back(all);

        auto favs = std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.favourites"),
                                                mi::Grouped(static_cast<std::int64_t>(favCount)),
                                                mSource == Source::Favourites);
        favs->onClick = [this] { SetSource(Source::Favourites); };
        column.push_back(favs);

        for (const auto& saved : ScopedSavedFilters())
        {
            auto entry = std::make_shared<RailEntry>(s.mTheme, s.mIcons, saved.name, std::string(),
                                                     mSource == Source::SavedFilter && mSavedName == saved.name);
            entry->Tooltip(lm::DescribeFilter(saved.filter));
            entry->onClick = [this, name = saved.name] { SetSource(Source::SavedFilter, name); };
            entry->sideIcon = "ui-close";
            entry->sideTooltip = Tr("library.deleteThisSavedFilter");
            entry->onSide = [this, name = saved.name](el::rect anchor) {
                s.OpenDropdown(
                    anchor,
                    {{Tr("library.deleteTheSavedFilter", {{"name", name}}), false, true, {}},
                     {Tr("common.delete"), false, false,
                      [this, name] {
                          auto filters = lm::ParseSavedFilters(
                              s.mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));
                          std::erase_if(filters, [&name](const lm::SavedFilter& f) { return f.name == name; });
                          s.mSession.Commands().SetSetting(lm::kSavedFiltersSetting, lm::SavedFiltersJson(filters));
                      }},
                     {Tr("common.cancel"), false, false, [] {}}},
                    240.0f);
            };
            column.push_back(entry);
        }

        if (!mPickOnly && mCb.onBrowseFile)
        {
            auto addFile = std::make_shared<RailEntry>(s.mTheme, s.mIcons, Tr("common.addFile"), std::string(), false);
            addFile->leadIcon = "ui-plus";
            addFile->Tooltip(Tr("library.loadASingleFileFrom"));
            addFile->onClick = [this] {
                if (mCb.onBrowseFile)
                {
                    mCb.onBrowseFile();
                }
            };
            column.push_back(addFile);
        }
    }

    if (!mPickOnly)
    {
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
        add->onClick = [this] { s.mSession.Commands().BrowseResourceFolder(); };
        column.push_back(add);
    }

    column.push_back(VGap(6));
    return VScroll(Col(column));
}

Ptr PickerLibraryPane::BuildToolbar()
{
    const auto& theme = s.mTheme;
    const bool library = !IsFolderSource() && !IsAllSource();

    if (!mSearchBox)
    {
        auto [element, box] = el::input_box(mResourceType == "ir" ? Tr("library.searchIrs") : Tr("common.searchModels"),
                                            Font(Weight::Regular), 1.0f);
        mSearchBox = box;
        mSearchElement = el::share(std::move(element));

        if (!mFilter.query.empty())
        {
            mSearchBox->set_text(mFilter.query);
        }

        mSearchBox->on_text = [this](std::string_view typed) { SetSearch(std::string(typed)); };
        mSearchBox->on_enter = [this](std::string_view typed) {
            SetSearch(std::string(typed));
            return true;
        };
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

    const bool catSet = mFilter.category != "all";
    const std::string catLabel = catSet ? mi::KindLabel(mFilter.category) : std::string(Tr("library.allCategories"));
    add(s.ToolSelect(catLabel, catSet, [this](el::rect anchor) { OpenKindMenu(anchor); }, 0, Tr("common.category")));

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

    // Prev / Next stepping through the current list.
    auto prev = std::make_shared<IconButton>(theme, s.mIcons, "ui-prev", IconButton::Look::Boxed);
    prev->Size(28, 26).IconSize(13).Disabled(!CanStep(-1));
    prev->Tooltip(Tr("common.previous"));
    prev->onClick = [this] { StepSelection(-1); };
    add(prev);

    auto next = std::make_shared<IconButton>(theme, s.mIcons, "ui-next", IconButton::Look::Boxed);
    next->Size(28, 26).IconSize(13).Disabled(!CanStep(1));
    next->Tooltip(Tr("common.next"));
    next->onClick = [this] { StepSelection(1); };
    add(next);

    auto more = std::make_shared<IconButton>(theme, s.mIcons, "ui-more", IconButton::Look::Boxed);
    more->Size(28, 26);
    more->Tooltip(Tr("common.tools"));
    more->AccessName(Tr("common.tools"));
    more->onClick = [this, btn = more.get()] { OpenToolsMenu(btn->Bounds()); };
    add(more);

    Ptr sourceBtn;

    if (!ShowRail() && !mPickOnly)
    {
        sourceBtn = s.ToolSelect(
            SourceLabel(), true, [this](el::rect anchor) { OpenSourceMenu(anchor); }, 0, Tr("common.source"));
    }

    auto count = Middle(mCountSlot);
    std::vector<Ptr> top;

    if (sourceBtn)
    {
        top.push_back(Middle(sourceBtn));
        top.push_back(HGap(8));
    }

    top.push_back(Stretch(search, 1.0));
    top.push_back(HGap(8));
    top.push_back(count);
    tools.push_back(Stretch());
    return Col({FixedHeight(30, Row(top)), VGap(6), FixedHeight(28, Row(tools))});
}

Ptr PickerLibraryPane::BuildCount()
{
    std::string text;

    if (IsFolderSource() && IndexView())
    {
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

Ptr PickerLibraryPane::BuildChips()
{
    const bool library = !IsFolderSource() && !IsAllSource();
    std::vector<Ptr> chips;
    const auto add = [this, &chips](const std::string& label, std::function<void()> remove, bool warn = false) {
        auto chip = std::make_shared<FilterChip>(s.mTheme, s.mIcons, label, true, warn);
        chip->Tooltip(Tr("library.removeThisFilter"));
        chip->onClick = [this, remove = std::move(remove)] {
            remove();
            ViewChanged();
        };

        if (!chips.empty())
        {
            chips.push_back(HGap(6));
        }

        chips.push_back(Middle(chip));
    };

    for (const auto& tag : mFilter.tags)
    {
        add(Tr("library.tag", {{"tag", tag}}), [this, tag] { mFilter.tags = mi::ToggledTag(mFilter.tags, tag); });
    }

    if (library && mFilter.creator != "all")
    {
        add(Tr("library.by", {{"authorUsername", mFilter.creator}}), [this] { mFilter.creator = "all"; });
    }

    if (library && mResourceType != "ir" && mFilter.architecture != "all")
    {
        add(mFilter.architecture, [this] { mFilter.architecture = "all"; });
    }

    if (library && mFilter.source != "all")
    {
        add(SourceName(mFilter.source), [this] { mFilter.source = "all"; });
    }

    if (library && mFilter.usage != "all")
    {
        add(StatusLabel(mFilter.usage), [this] { mFilter.usage = "all"; });
    }

    if (!library && !mFolderStatus.empty())
    {
        add(
            StatusLabel(mFolderStatus), [this] { mFolderStatus.clear(); },
            mFolderStatus == "missing" || mFolderStatus == "offline");
    }

    if (chips.empty())
    {
        return FixedHeight(0, std::make_shared<el::element>());
    }

    auto clear = std::make_shared<FilterChip>(s.mTheme, s.mIcons, Tr("common.clearAll"), false);
    clear->onClick = [this] {
        ClearChips();
        ViewChanged();
    };
    chips.push_back(HGap(6));
    chips.push_back(Middle(clear));
    chips.push_back(Stretch());
    return Pad(0, 6, 0, 0, FixedHeight(26, HScroll(Row(chips))));
}

Ptr PickerLibraryPane::BuildPath()
{
    if (!IsFolderSource() && !IsAllSource())
    {
        return FixedHeight(0, std::make_shared<el::element>());
    }

    const auto root = Root();
    const auto& index = s.mState.localIndex;
    const bool hasProblems = index.missingLocations > 0 || index.offlineLocations > 0;

    if (!root && !hasProblems)
    {
        return FixedHeight(0, std::make_shared<el::element>());
    }

    std::vector<Ptr> row;

    if (root)
    {
        const std::string here = mFolderPath.empty() ? root->path : mFolderPath;
        const bool atRoot = ComparablePath(here) == ComparablePath(root->path);
        const auto parent = mi::ParentFolder(here);

        auto up = std::make_shared<IconButton>(s.mTheme, s.mIcons, "ui-arrow-up", IconButton::Look::Boxed);
        up->Size(26, 26).IconSize(13).Disabled(atRoot || parent.empty() || !IsPathWithinRoot(parent, root->path));
        up->Tooltip(Tr("library.upOneFolder"));
        up->onClick = [this, parent, here] {
            if (!parent.empty() && !here.empty())
            {
                mLastVisitedChildByParent[ComparablePath(parent)] = ComparablePath(here);
            }

            OpenFolder(parent, true);
        };
        row.push_back(Middle(up));

        const auto defaultLoc = DefaultLocationForRole();
        const auto roleKey = RoleContextKey(mRole.context);
        const auto roleLabel = RoleLabel(mRole.context);
        const bool isCurrentDefault =
            defaultLoc && !here.empty() && ComparablePath(defaultLoc->second) == ComparablePath(here);

        if (defaultLoc && !isCurrentDefault)
        {
            auto goDef = std::make_shared<IconButton>(s.mTheme, s.mIcons, "ui-home", IconButton::Look::Boxed);
            goDef->Size(26, 26).IconSize(13);
            goDef->Tooltip(
                Tr("library.goToDefaultFolderFor", {{"roleLabel", roleLabel}, {"path", defaultLoc->second}}));
            goDef->onClick = [this, defRootId = defaultLoc->first, defPath = defaultLoc->second] {
                mSource = Source::Folder;
                mRootId = defRootId;
                s.mSession.Commands().SetSetting(kActiveRootSetting, defRootId);
                OpenFolder(defPath, false);
            };
            row.push_back(HGap(4));
            row.push_back(Middle(goDef));
        }

        auto setDef = std::make_shared<IconButton>(s.mTheme, s.mIcons, isCurrentDefault ? "ui-star-filled" : "ui-star",
                                                   IconButton::Look::Boxed);
        setDef->Size(26, 26).IconSize(13).Lit(isCurrentDefault);
        setDef->Tooltip(isCurrentDefault ? Tr("library.defaultFolderForClickTo", {{"roleLabel", roleLabel}})
                                         : Tr("library.setAsDefaultFolderFor", {{"roleLabel", roleLabel}}));
        setDef->onClick = [this, roleKey, isCurrentDefault, rootId = root->id, here] {
            auto defaults = s.mState.appSettings.value(kDefaultLocationsSetting, nlohmann::json::object());

            if (!defaults.is_object())
            {
                defaults = nlohmann::json::object();
            }

            if (isCurrentDefault)
            {
                defaults.erase(roleKey);
            }
            else
            {
                defaults[roleKey] = {{"rootId", rootId}, {"path", here}};
            }

            s.mSession.Commands().SetSetting(kDefaultLocationsSetting, defaults);
            Refresh(kPath);
        };
        row.push_back(HGap(4));
        row.push_back(Middle(setDef));
        row.push_back(HGap(8));

        const auto crumbs = mi::Breadcrumb(here, *root);
        std::vector<Ptr> crumbRow;

        for (std::size_t i = 0; i < crumbs.size(); ++i)
        {
            if (i > 0)
            {
                auto sep = std::make_shared<Text>(s.mTheme, "/", 11.0f);
                sep->Colour(s.mTheme.TextMuted()).Fixed(true);
                crumbRow.push_back(HGap(4));
                crumbRow.push_back(Middle(sep));
                crumbRow.push_back(HGap(4));
            }

            const bool last = i + 1 == crumbs.size();
            auto step = std::make_shared<Button>(
                s.mTheme, crumbs[i].first, [this, p = crumbs[i].second] { OpenFolder(p, false); }, Button::Style::Flat);
            step->TextSize(11.0f).Selected(last);
            crumbRow.push_back(Middle(step));
        }

        crumbRow.push_back(Stretch());
        row.push_back(Stretch(HScroll(Row(crumbRow)), 1.0));
    }
    else
    {
        row.push_back(Stretch());
    }

    if (index.missingLocations > 0)
    {
        auto warn = std::make_shared<FilterChip>(
            s.mTheme, s.mIcons, Tr("library.notFound2", {{"missingLocations", mi::Grouped(index.missingLocations)}}),
            false, true);
        warn->onClick = [this] {
            mFolderStatus = mFolderStatus == "missing" ? std::string() : std::string("missing");
            ViewChanged();
        };
        row.push_back(HGap(6));
        row.push_back(Middle(warn));
    }

    if (index.offlineLocations > 0)
    {
        auto warn = std::make_shared<FilterChip>(s.mTheme, s.mIcons, "\xE2\x9A\xA0 Drive not connected", false, true);
        warn->onClick = [this] {
            mFolderStatus = mFolderStatus == "offline" ? std::string() : std::string("offline");
            ViewChanged();
        };
        row.push_back(HGap(6));
        row.push_back(Middle(warn));
    }

    return Pad(0, 6, 0, 0, FixedHeight(28, Row(row)));
}

// ── Menus & Popovers ───────────────────────────────────────────────────────────

void PickerLibraryPane::OpenSourceMenu(el::rect anchor)
{
    std::vector<MenuItem> items;

    if (LibraryOn())
    {
        if (!mPickOnly)
        {
            items.push_back(
                {Tr("library.all", {{"state", mi::Grouped(mi::AggregatedTotalCount(s.mState, mResourceType))}}),
                 mSource == Source::All, false, [this] { SetSource(Source::All); }});
        }

        items.push_back({Tr("common.library"), false, true, {}});
        items.push_back({mPickOnly ? Tr("common.all") : Tr("common.allLibrary"), mSource == Source::Library, false,
                         [this] { SetSource(Source::Library); }});
        items.push_back(
            {Tr("common.favourites"), mSource == Source::Favourites, false, [this] { SetSource(Source::Favourites); }});

        for (const auto& saved : ScopedSavedFilters())
        {
            items.push_back({saved.name, mSource == Source::SavedFilter && mSavedName == saved.name, false,
                             [this, name = saved.name] { SetSource(Source::SavedFilter, name); }});
        }

        if (!mPickOnly && mCb.onBrowseFile)
        {
            MenuItem addFile{Tr("common.addFile"), false, false, [this] {
                                 if (mCb.onBrowseFile)
                                 {
                                     mCb.onBrowseFile();
                                 }
                             }};
            addFile.icon = "ui-plus";
            addFile.tooltip = Tr("library.loadASingleFileFrom");
            items.push_back(std::move(addFile));
        }
    }

    if (!mPickOnly)
    {
        items.push_back({Tr("common.folders"), false, true, {}});
        const auto& index = s.mState.localIndex;
        items.push_back({index.known ? Tr("common.allFolders2", {{"totalEntries", mi::Grouped(index.totalEntries)}})
                                     : std::string(Tr("common.allFolders")),
                         mSource == Source::AllFolders, false, [this] { SetSource(Source::AllFolders); }});

        for (const auto& folder : mi::SavedFolders(s.mState.appSettings))
        {
            MenuItem item{folder.label, mSource == Source::Folder && mRootId == folder.id, false,
                          [this, id = folder.id] { SetSource(Source::Folder, id); }};
            item.tooltip = folder.path;
            items.push_back(std::move(item));
        }

        MenuItem add{Tr("common.addFolder"), false, false, [this] { s.mSession.Commands().BrowseResourceFolder(); }};
        add.icon = "ui-folder-add";
        items.push_back(std::move(add));
    }

    s.OpenDropdown(anchor, std::move(items), 230.0f);
}

void PickerLibraryPane::OpenFolderMenu(const SavedFolder& folder, el::rect anchor)
{
    const auto remove = [this, folder] {
        auto kept = mi::SavedFolders(s.mState.appSettings);
        std::erase_if(kept, [&folder](const SavedFolder& f) { return f.id == folder.id; });
        s.mSession.Commands().SetSetting(kRootsSetting, mi::SavedFoldersJson(kept));
        const auto pruneByRoot = [this, &folder](const char* key) {
            auto mapJson = s.mState.appSettings.value(key, nlohmann::json::object());

            if (!mapJson.is_object())
            {
                return;
            }

            nlohmann::json pruned = nlohmann::json::object();
            bool changed = false;

            for (const auto& [k, v] : mapJson.items())
            {
                if (v.is_object() && v.value("rootId", "") == folder.id)
                {
                    changed = true;
                    continue;
                }

                pruned[k] = v;
            }

            if (changed)
            {
                s.mSession.Commands().SetSetting(key, pruned);
            }
        };
        pruneByRoot(kLastLocationsSetting);
        pruneByRoot(kDefaultLocationsSetting);

        if (mSessionFolderRootId == folder.id)
        {
            mSessionFolderRootId.clear();
            mSessionFolderPath.clear();
        }

        if (mRootId == folder.id)
        {
            mRootId.clear();
            mFolderPath.clear();
            mSource = LibraryOn() ? Source::Library : Source::AllFolders;
        }

        Refresh(kAll);
    };

    std::vector<MenuItem> items;
    MenuItem rescan{Tr("common.rescan"), false, false, [this] {
                        s.mSession.Commands().ReindexLocalFolders();
                        EnsureData(true);
                    }};
    rescan.disabled = !s.mState.localIndex.maintenanceAvailable;
    items.push_back(std::move(rescan));
    items.push_back({Tr("library.showInFileManager"), false, false,
                     [this, path = folder.path] { s.mSession.Commands().RevealFileInFolder(path); }});
    // Asked in a drop-down: a confirm dialog would take the picker's place.
    const auto confirm = [this, folder, anchor, remove] {
        s.OpenDropdown(anchor,
                       {{Tr("library.removeFromList2"), false, true, {}},
                        {Tr("library.removeFromYourFoldersIts", {{"label", folder.label}}),
                         false,
                         false,
                         {},
                         {},
                         {},
                         0,
                         {},
                         false,
                         true},
                        {Tr("common.remove"), false, false, remove},
                        {Tr("common.cancel"), false, false, [] {}}},
                       320.0f);
    };
    items.push_back({Tr("library.removeFromList"), false, false, [this, confirm] {
                         s.mSession.View().post(
                             [confirm, weak = weak_from_this(), alive = std::weak_ptr<bool>(s.mAlive)] {
                                 if (const auto self = weak.lock(); self && alive.lock() && self->mOpen)
                                 {
                                     confirm();
                                 }
                             });
                     }});
    s.OpenDropdown(anchor, std::move(items), 210.0f);
}

void PickerLibraryPane::OpenKindMenu(el::rect anchor)
{
    const auto options = mi::AggregatedKindOptions(s.mState, mResourceType);
    std::vector<MenuItem> items;

    for (const auto& option : options)
    {
        const bool chosen = option.category == "all"
                                ? (mFilter.category == "all")
                                : (mFilter.category != "all" && mi::SameCategory(mFilter.category, option.category));
        const std::string label = option.label + " (" + mi::Grouped(option.count) + ")";
        items.push_back({label, chosen, false, [this, cat = option.category] {
                             mFilter.category = cat;
                             mCategoryFromSlotHint = false;
                             ViewChanged();
                         }});
    }

    s.OpenDropdown(anchor, std::move(items), 210.0f);
}

void PickerLibraryPane::OpenTagsPanel(el::rect anchor)
{
    struct Panel
    {
        std::string query;
        SlotPtr list = MakeSlot();
        std::vector<std::pair<std::string, int>> tags;
    };

    auto panel = std::make_shared<Panel>();
    panel->tags = mi::AggregatedTagCounts(s.mState, mResourceType);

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
            s.mSession.View().post([weak = weak_from_this(), alive = std::weak_ptr<bool>(s.mAlive)] {
                if (const auto self = weak.lock(); self && alive.lock() && self->mOpen)
                {
                    self->OpenTagManager();
                }
            });
        },
        Button::Style::Flat);
    manage->TextSize(11.5f);

    const float rowHeight = metrics::Hit(28.0f, 40.0f);
    const float listHeight =
        std::clamp(static_cast<float>(std::max<std::size_t>(1, panel->tags.size())) * rowHeight, rowHeight, 240.0f);
    auto rule = FixedHeight(1, Fill(s.mTheme.Border(), std::make_shared<el::element>()));
    auto body = Pad(8, 8, 8, 6,
                    Col({FixedHeight(30, search), VGap(6), FixedHeight(listHeight, panel->list), VGap(4), rule, VGap(4),
                         FixedHeight(28, Row({manage, Stretch()}))}));
    const float height = 8.0f + 30.0f + 6.0f + listHeight + 4.0f + 1.0f + 4.0f + 28.0f + 6.0f;
    s.CloseDropdown();
    s.mDropdown = s.KeyLayer(s.PlacePanel(body, anchor, 250.0f, height, false, [this] { s.CloseDropdown(); }));
    s.mSession.View().add(s.mDropdown);
}

void PickerLibraryPane::OpenTagManager()
{
    Shell::TagManagerAdapter adapter;
    adapter.title = Tr("library.manageTags");
    adapter.subtitle = Tr("library.renameMergeOrDeleteTags");
    adapter.getTagCounts = [this] { return mi::AggregatedTagCounts(s.mState, mResourceType); };
    adapter.isFilterActive = [this](const std::string& tag) { return mi::HasTag(mFilter.tags, tag); };
    adapter.isBuiltInTag = [this](const std::string& tag) { return lm::IsBuiltInTag(lm::AllItems(s.mState), tag); };
    adapter.onToggleFilter = [this](const std::string& tag) {
        mFilter.tags = mi::ToggledTag(mFilter.tags, tag);
        ViewChanged();
    };
    adapter.onClearFilters = [this] {
        mFilter.tags.clear();
        ViewChanged();
    };
    adapter.onRenameTag = [this](const std::string& oldTag, const std::string& newTag) {
        s.mSession.Commands().BatchUpdateLibraryResources(
            {{"renameTag", {{"from", oldTag}, {"to", newTag}}}, {"syncLocalIndex", true}});

        if (mi::HasTag(mFilter.tags, oldTag))
        {
            mFilter.tags = mi::ToggledTag(mFilter.tags, oldTag);

            if (!mi::HasTag(mFilter.tags, newTag))
            {
                mFilter.tags.push_back(newTag);
            }
        }

        s.ShowToast(Tr("library.tagUpdated"), Tr("library.renamed", {{"oldTag", oldTag}, {"newTag", newTag}}), false);
        ViewChanged();
    };
    adapter.onDeleteTag = [this](const std::string& tag) {
        s.mSession.Commands().BatchUpdateLibraryResources({{"deleteTag", tag}, {"syncLocalIndex", true}});

        if (mi::HasTag(mFilter.tags, tag))
        {
            mFilter.tags = mi::ToggledTag(mFilter.tags, tag);
        }

        s.ShowToast(Tr("library.tagDeleted"), Tr("library.removed3", {{"tag", tag}}), false);
        ViewChanged();
    };
    s.OpenTagManagerDialog(std::move(adapter));
}

void PickerLibraryPane::OpenSortMenu(el::rect anchor)
{
    const bool library = !IsFolderSource() && !IsAllSource();
    std::vector<MenuItem> items;

    for (const auto& sort : Sorts())
    {
        if (sort.libraryOnly && !library)
        {
            continue;
        }

        items.push_back({sort.label, mFilter.sort == sort.value, false, [this, value = std::string(sort.value)] {
                             mFilter.sort = value;
                             ViewChanged();
                         }});
    }

    s.OpenDropdown(anchor, std::move(items), 170.0f);
}

void PickerLibraryPane::OpenFiltersMenu(el::rect anchor)
{
    const bool library = !IsFolderSource() && !IsAllSource();
    const auto choice = [this](const std::string& label, bool chosen, std::function<void()> set) {
        return MenuItem{label, chosen, false, [this, set = std::move(set)] {
                            set();
                            ViewChanged();
                        }};
    };

    std::vector<MenuItem> first, second, third;

    if (library)
    {
        if (mResourceType != "ir")
        {
            first.push_back({Tr("common.architecture"), false, true, {}});

            for (const auto& [label, value] :
                 {std::pair{Tr("common.any"), "all"}, std::pair{"A1", "A1"}, std::pair{"A2", "A2"}})
            {
                first.push_back(choice(label, mFilter.architecture == value,
                                       [this, v = std::string(value)] { mFilter.architecture = v; }));
            }
        }

        first.push_back({Tr("common.status"), false, true, {}});

        for (const auto& [label, value] :
             {std::pair{Tr("common.any"), "all"}, std::pair{Tr("common.inUse2"), "used"},
              std::pair{Tr("common.unused"), "unused"}, std::pair{Tr("library.fileNotFound"), "missing"}})
        {
            first.push_back(
                choice(label, mFilter.usage == value, [this, v = std::string(value)] { mFilter.usage = v; }));
        }

        second.push_back({Tr("common.source"), false, true, {}});

        for (const char* value : {"all", "built-in", "local", "tone3000", "imported"})
        {
            second.push_back(choice(std::string(value) == "all" ? std::string(Tr("common.any")) : SourceName(value),
                                    mFilter.source == value, [this, v = std::string(value)] { mFilter.source = v; }));
        }

        const bool grouped = IsPackGroupingEnabled(s.mState);
        third.push_back({Tr("library.view2"), false, true, {}});
        third.push_back({Tr("common.groupPacks"), grouped, false, [this, grouped] {
                             s.mSession.Commands().SetSetting(guitarfx::settings::kResourcesLibraryGroupPacks,
                                                              !grouped);
                         }});
    }
    else
    {
        first.push_back({Tr("common.status"), false, true, {}});

        for (const auto& [label, value] :
             {std::pair{Tr("common.any"), ""}, std::pair{Tr("common.inLibrary"), "inLibrary"},
              std::pair{Tr("library.notInLibrary"), "notInLibrary"}})
        {
            first.push_back(
                choice(label, mFolderStatus == value, [this, v = std::string(value)] { mFolderStatus = v; }));
        }
    }

    third.push_back({Tr("common.filters"), false, true, {}});
    MenuItem reset{Tr("common.reset"), false, false, [this] { ResetFilters(); }};
    reset.disabled = !AnythingFiltered();
    third.push_back(std::move(reset));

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

void PickerLibraryPane::OpenToolsMenu(el::rect anchor)
{
    std::vector<MenuItem> items;
    const auto& index = s.mState.localIndex;

    if (!mPickOnly)
    {
        if (index.maintenanceAvailable || !index.known)
        {
            MenuItem rescan{index.running ? Tr("common.scanning") : Tr("library.rescanFolders"), false, false, [this] {
                                s.mSession.Commands().ReindexLocalFolders();
                                s.mSession.Commands().GetLocalIndexStatus();
                            }};
            rescan.disabled = index.running || !index.known;
            items.push_back(std::move(rescan));
        }

        if (IsFeatureEnabled(s.mState, Feature::Tone3000) && (IsFolderSource() || IsAllSource()))
        {
            const auto& lookup = s.mSession.FolderLookup();
            std::size_t pending = 0;

            for (const auto& f : mListedFiles)
            {
                pending += lookup.NeedsLookup(f) ? 1 : 0;
            }

            if (pending > 0 || lookup.Running())
            {
                const auto batch = std::min<std::size_t>(pending, FolderToneLookup::kBatch);
                const std::string label =
                    lookup.Running()
                        ? Tr("common.identifying")
                        : (pending > batch
                               ? Tr("library.identifyOnTone3000NextOf",
                                    {{"batch", batch}, {"count", mi::Grouped(static_cast<std::int64_t>(pending))}})
                               : Tr("library.identifyOnTone30002",
                                    {{"count", mi::Grouped(static_cast<std::int64_t>(pending))}}));
                MenuItem identify{label, false, false, [this] { IdentifyListedOnTone3000(); }};
                identify.disabled = lookup.Running();
                items.push_back(std::move(identify));
            }
        }
    }

    items.push_back({Tr("common.manageTags"), false, false, [this] {
                         s.mSession.View().post([weak = weak_from_this(), alive = std::weak_ptr<bool>(s.mAlive)] {
                             if (const auto self = weak.lock(); self && alive.lock() && self->mOpen)
                             {
                                 self->OpenTagManager();
                             }
                         });
                     }});
    s.OpenDropdown(el::rect{anchor.right - 260.0f, anchor.top, anchor.right, anchor.bottom}, std::move(items), 260.0f);
}

void PickerLibraryPane::IdentifyListedOnTone3000()
{
    auto& lookup = s.mSession.FolderLookup();

    if (lookup.Running() || mListedFiles.empty())
    {
        return;
    }

    const auto changed = [weak = weak_from_this(), alive = std::weak_ptr<bool>(s.mAlive)] {
        if (const auto self = weak.lock(); self && alive.lock() && self->mOpen)
        {
            self->Refresh(kList);
        }
    };
    lookup.Start(mListedFiles, changed,
                 // The Shell, not this pane: the dialog, and the pane with it, may be gone by the end.
                 [&s = s, changed, alive = std::weak_ptr<bool>(s.mAlive)](const FolderToneLookup::Summary& summary) {
                     if (!alive.lock())
                     {
                         return;
                     }

                     changed();

                     if (!summary.error.empty())
                     {
                         s.ShowToast(Tr("library.couldNotIdentifyThem"), summary.error, true);
                         return;
                     }

                     if (summary.looked == 0)
                     {
                         return;
                     }

                     s.ShowToast(summary.found > 0 ? Tr("library.identifiedOf",
                                                        {{"found", summary.found}, {"looked", summary.looked}})
                                                   : Tr("library.noneOfIsOnTone3000", {{"looked", summary.looked}}),
                                 summary.remaining > 0 ? Tr("library.stillToLookUp", {{"remaining", summary.remaining}})
                                                       : std::string(),
                                 false);
                 });
}
} // namespace nanoq::ui
