// Consolidated Library + Folders list rendering and stepping for the Effect Resource Picker
// dialog (ResourceBrowserLibrary.h).

#include "ui/library/ResourceBrowserLibrary.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <cctype>
#include <unordered_set>

namespace nanoq::ui
{
using namespace resource_browser;
using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;
namespace mi = guitarfx::uiclient::models_irs;
namespace t3 = guitarfx::uiclient::tone3000;

namespace
{
constexpr float kFolderRowHeight = 36.0f;
constexpr float kFileRowHeight = 48.0f;
constexpr float kFolderRowGap = 2.0f;
constexpr std::size_t kFolderOverscan = 6;

std::string Lowered(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
}
} // namespace

std::vector<const LibraryResource*> PickerLibraryPane::FilteredLibraryEntries(std::size_t* totalOut) const
{
    std::vector<const LibraryResource*> result;
    const auto it = s.mState.resources.find(mResourceType);

    if (it == s.mState.resources.end())
    {
        if (totalOut != nullptr)
        {
            *totalOut = 0;
        }

        return result;
    }

    const std::set<std::string> preferred =
        mSelectedId.empty() ? std::set<std::string>{} : std::set<std::string>{mSelectedId};
    const auto dedup = DeduplicateResources(it->second, preferred);

    if (totalOut != nullptr)
    {
        *totalOut = dedup.deduped.size();
    }

    std::unordered_set<std::string> keepIds;
    keepIds.reserve(dedup.deduped.size());

    for (const auto* r : dedup.deduped)
    {
        keepIds.insert(r->id);
    }

    const auto filtered = lm::Filtered(s.mState, EffectiveFilter());
    result.reserve(filtered.size());

    for (const auto& item : filtered)
    {
        if (item.resource != nullptr && item.type == mResourceType && keepIds.count(item.resource->id) > 0)
        {
            result.push_back(item.resource);
        }
    }

    return result;
}

void PickerLibraryPane::RebuildFiles()
{
    mListedFiles.clear();
    mDirs.clear();
    mFilesError.clear();

    if (IndexView())
    {
        mFilesPath.clear();

        for (const auto& f : mPages.files)
        {
            if (f.resourceType == mResourceType)
            {
                mListedFiles.push_back(f);
            }
        }

        mShown = static_cast<std::size_t>(std::max(0, mPages.total));
        mTotal = mShown;
        return;
    }

    const auto& listing = s.mState.resourceFolder;
    mFilesPath = listing.path;
    mFilesError = listing.error;

    if (!mFilesError.empty())
    {
        mShown = mTotal = 0;
        return;
    }

    mDirs = listing.dirs;
    std::vector<File> files;

    for (const auto& f : listing.files)
    {
        if (f.resourceType == mResourceType)
        {
            files.push_back(f);
        }
    }

    mi::SortFolderFiles(files, mFilter.sort);
    mListedFiles = std::move(files);
    mShown = mListedFiles.size();
    mTotal = mListedFiles.size();
}

Ptr PickerLibraryPane::BuildList()
{
    if (IsAllSource())
    {
        return VScroll(Pad(0, 0, 10, 0, BuildAllList()));
    }

    if (!IsFolderSource())
    {
        mFolderList.reset();
        return VScroll(Pad(0, 0, 10, 0, BuildLibraryList()));
    }

    return VScroll(Pad(0, 0, 10, 0, BuildFoldersList()));
}

Ptr PickerLibraryPane::BuildAllList()
{
    mAllSteps.clear();
    const auto message = [this](const std::string& text, el::color colour) -> Ptr {
        mFolderList.reset();
        auto t = std::make_shared<Text>(s.mTheme, text, 12.0f);
        t->Colour(colour).Alignment(Text::Align::Centre);
        return FixedHeight(60, t);
    };

    std::vector<Item> libItems;

    if (mFolderStatus != "notInLibrary" && mFolderStatus != "offline")
    {
        if (const auto it = s.mState.resources.find(mResourceType); it != s.mState.resources.end())
        {
            const std::set<std::string> preferred =
                mSelectedId.empty() ? std::set<std::string>{} : std::set<std::string>{mSelectedId};
            const auto dedup = DeduplicateResources(it->second, preferred);
            std::unordered_set<std::string> keepIds;
            keepIds.reserve(dedup.deduped.size());

            for (const auto* r : dedup.deduped)
            {
                keepIds.insert(r->id);
            }

            Filter libFilter = EffectiveFilter();
            libFilter.architecture = "all";
            libFilter.source = "all";
            libFilter.creator = "all";
            libFilter.usage = mFolderStatus == "missing" ? "missing" : "all";

            for (const auto& item : lm::Filtered(s.mState, libFilter))
            {
                if (item.resource != nullptr && item.type == mResourceType && keepIds.count(item.resource->id) > 0)
                {
                    libItems.push_back(item);
                }
            }
        }
    }

    const bool wantsIndex = IndexView();
    const bool loadingIndex = wantsIndex && (!mPages.answered || (mPages.loading && mPages.files.empty()));
    const std::vector<File> emptyFiles;
    const auto& idxFiles = wantsIndex ? mListedFiles : emptyFiles;
    const int idxTotal = wantsIndex ? mPages.total : 0;
    const bool idxHasMore = wantsIndex && mPages.hasMore;
    const auto merged = mi::MergeAllItems(libItems, idxFiles, idxTotal, idxHasMore, mFilter.sort);

    mShown = merged.shown;
    const auto aggTotal = static_cast<std::size_t>(std::max(0, mi::AggregatedTotalCount(s.mState, mResourceType)));
    mTotal = std::max(aggTotal, mShown);

    if (merged.order.empty())
    {
        if (loadingIndex)
        {
            return message(Tr("common.loading"), s.mTheme.TextMuted());
        }

        return message(AnythingFiltered()
                           ? Tr("library.noMatchTheCurrentFilters",
                                {{"resourceType", (mResourceType == "ir" ? Tr("common.irs") : "models")}})
                           : Tr("library.nothingInYourLibraryYet"),
                       s.mTheme.TextMuted());
    }

    const float listWidth = ListWidth();
    const bool tone3000On = !mPickOnly && IsFeatureEnabled(s.mState, Feature::OnlineTones);
    const auto https = [](std::string url) {
        return url.rfind("http://", 0) == 0 || url.rfind("https://", 0) == 0 ? url : std::string();
    };

    std::vector<std::string> thumbIds;
    std::vector<VirtualRow> rows;
    rows.reserve(merged.order.size() + 1);

    for (const auto& ref : merged.order)
    {
        if (ref.isLibrary)
        {
            const auto* r = libItems[ref.index].resource;
            const std::string id = r->id;
            thumbIds.push_back(id);

            if (!r->fileMissing)
            {
                mAllSteps.push_back({false, id, {}});
            }

            const bool expanded = mExpandedId == id;
            rows.push_back(
                {expanded ? -1.0f : kFileRowHeight, [this, id, listWidth, tone3000On]() -> Ptr {
                     const auto* entry = s.mState.FindLibraryResource(mResourceType, id);

                     if (entry == nullptr)
                     {
                         return VGap(kFileRowHeight);
                     }

                     RowSpec spec;
                     spec.type = mResourceType;
                     spec.entry = entry;
                     spec.pick = true;
                     spec.selected = entry->id == mSelectedId && mSelectedPath.empty();
                     spec.picture = [this, id] { return mCb.thumbnailFor ? mCb.thumbnailFor(id) : nullptr; };
                     spec.onClick = [this, id] {
                         mSelectedId = id;
                         mSelectedPath.clear();

                         if (mCb.onPreview)
                         {
                             mCb.onPreview(id, {}, false);
                         }

                         Refresh(kToolbar | kList);
                     };
                     spec.onListen = spec.onClick;
                     spec.onConfirm = [this, id] {
                         mSelectedId = id;
                         mSelectedPath.clear();

                         if (mCb.onConfirm)
                         {
                             mCb.onConfirm(id, {}, false);
                         }
                     };
                     spec.onDetails = [this, id] {
                         mExpandedId = mExpandedId == id ? std::string() : id;
                         mExpandedPath.clear();
                         Refresh(kList);
                     };
                     auto row = s.MakeResourceRow(spec);

                     if (mExpandedId != id)
                     {
                         return row;
                     }

                     std::function<void()> openTone;

                     if (const auto tone = tone3000On ? t3::SourceToneOf(*entry) : std::nullopt)
                     {
                         openTone = [this, tone = *tone, arch = MetaText(entry->metadata, "architectureVersion")] {
                             if (mCb.onOpenSource)
                             {
                                 mCb.onOpenSource(tone, arch);
                             }
                         };
                     }

                     Shell::DetailsHooks hooks;
                     hooks.onOpenTone = openTone;
                     hooks.redraw = [weak = weak_from_this()] {
                         // A lookup's reply can land after the dialog closed and took this pane with it.
                         if (const auto self = weak.lock(); self && self->mOpen)
                         {
                             self->Refresh(kList);
                         }
                     };
                     hooks.onMatched = [weak = weak_from_this()](const std::string& resourceId,
                                                                 const std::string& toneId) {
                         if (const auto self = weak.lock(); self && self->mOpen)
                         {
                             self->RevealLibraryEntry(resourceId, "tone:" + toneId);
                         }
                     };
                     auto panel = s.LibraryDetailsPanel(mResourceType, id, std::max(220.0f, listWidth), hooks);
                     return Col({row, panel});
                 }});
        }
        else if (ref.index < idxFiles.size())
        {
            const File file = idxFiles[ref.index];
            const bool available = file.indexStatus != "missing" && file.indexStatus != "offline";

            if (available)
            {
                mAllSteps.push_back({true, {}, file.path});
            }

            const bool expanded = mExpandedPath == file.path;
            rows.push_back({expanded ? -1.0f : kFileRowHeight, [this, file, listWidth, https]() -> Ptr {
                                const auto details = s.mSession.FolderLookup().DetailsFor(file);
                                const auto* entry = mi::LibraryEntryOf(s.mState, file);
                                const auto libraryId = entry != nullptr ? entry->id : std::string();

                                RowSpec spec;
                                spec.type = file.resourceType;
                                spec.file = &file;
                                spec.entry = entry;
                                spec.pick = true;
                                spec.showFolder = true;
                                spec.selected = !mSelectedPath.empty() &&
                                                ComparablePath(file.path) == ComparablePath(mSelectedPath);
                                const auto tonePicture =
                                    details != nullptr ? https(MetaText(*details, "imageUrl")) : std::string();
                                spec.picture = [this, libraryId, tonePicture]() -> std::shared_ptr<artist::image> {
                                    if (!libraryId.empty())
                                    {
                                        if (auto img = mCb.thumbnailFor ? mCb.thumbnailFor(libraryId) : nullptr)
                                        {
                                            return img;
                                        }
                                    }

                                    return tonePicture.empty() ? nullptr : s.RemoteImage(tonePicture);
                                };
                                spec.onClick = [this, path = file.path, libraryId] {
                                    mSelectedId = libraryId;
                                    mSelectedPath = path;

                                    if (mCb.onPreview)
                                    {
                                        mCb.onPreview(libraryId, path, true);
                                    }

                                    Refresh(kToolbar | kList);
                                };
                                spec.onListen = spec.onClick;
                                spec.onConfirm = [this, path = file.path, libraryId] {
                                    mSelectedId = libraryId;
                                    mSelectedPath = path;

                                    if (mCb.onConfirm)
                                    {
                                        mCb.onConfirm(libraryId, path, true);
                                    }
                                };
                                spec.onDetails = [this, path = file.path] {
                                    mExpandedPath = mExpandedPath == path ? std::string() : path;
                                    mExpandedId.clear();
                                    Refresh(kList);
                                };
                                spec.onAdd = [this, file](bool favourite) {
                                    if (favourite)
                                    {
                                        s.mPendingResourceStars.insert(mi::ComparablePath(file.path));
                                    }

                                    SaveFolderFile(file, std::nullopt, std::nullopt, std::nullopt, false);
                                    Refresh(kList);
                                };
                                spec.onChanged = [this] { EnsureData(true); };
                                auto row = s.MakeResourceRow(spec);

                                if (mExpandedPath != file.path)
                                {
                                    return row;
                                }

                                Shell::DetailsHooks hooks;
                                hooks.redraw = [weak = weak_from_this()] {
                                    // A lookup's reply can land after the dialog closed and took this pane with it.
                                    if (const auto self = weak.lock(); self && self->mOpen)
                                    {
                                        self->Refresh(kList);
                                    }
                                };
                                auto panel =
                                    s.FolderFileDetailsPanel(file, details, std::max(220.0f, listWidth), hooks);
                                return Col({row, panel});
                            }});
        }
    }

    if (merged.hasMore)
    {
        rows.push_back({40.0f, [this]() -> Ptr {
                            auto more = std::make_shared<Button>(
                                s.mTheme,
                                mPages.loading
                                    ? std::string(Tr("common.loading"))
                                    : mi::ShowMoreLabel(mPages.files.size(), static_cast<std::size_t>(mPages.total)),
                                [this] {
                                    if (const auto reqId = mPages.More(); !reqId.empty())
                                    {
                                        s.mSession.Commands().QueryLocalIndex(
                                            mi::IndexRequest(mAsked, reqId, static_cast<int>(mPages.files.size())));
                                        Refresh(kList);
                                    }
                                },
                                Button::Style::Flat);
                            more->Enabled(!mPages.loading).TextSize(11.5f);
                            return Pad(0, 4, 0, 4, Row({Stretch(), Middle(more), Stretch()}));
                        }});
    }

    if (mCb.thumbnails != nullptr && !thumbIds.empty())
    {
        mCb.thumbnails->Request(mResourceType, thumbIds);
    }

    for (std::size_t i = 0; i + 1 < rows.size(); ++i)
    {
        auto& row = rows[i];
        row.height = row.height < 0.0f ? row.height : row.height + kFolderRowGap;
        row.make = [make = std::move(row.make)] { return Pad(0, 0, 0, kFolderRowGap, make()); };
    }

    auto list = std::make_shared<VirtualList>(std::make_shared<VirtualRows>(std::move(rows)), kFolderOverscan);
    const std::string key =
        "all\n" + mFilter.query + "\n" + mFilter.category + "\n" + mFilter.sort + "\n" + mFolderStatus;

    if (const auto old = mFolderList.lock(); old && mFolderListKey == key)
    {
        list->StartAt(old->Scrolled());
    }

    mFolderList = list;
    mFolderListKey = key;
    return list;
}

Ptr PickerLibraryPane::BuildLibraryList()
{
    std::size_t totalCount = 0;
    const auto entries = FilteredLibraryEntries(&totalCount);
    mShown = entries.size();
    mTotal = totalCount;

    std::vector<std::string> ids;
    ids.reserve(entries.size());

    for (const auto* r : entries)
    {
        ids.push_back(r->id);
    }

    if (mCb.thumbnails != nullptr)
    {
        mCb.thumbnails->Request(mResourceType, ids);
    }

    const auto rowFor = [this](const LibraryResource* r, const std::string& packTitle) {
        RowSpec spec;
        spec.type = mResourceType;
        spec.entry = r;
        spec.pick = true;
        spec.selected = r->id == mSelectedId || (!mSelectedPath.empty() && r->filePath == mSelectedPath);
        spec.groupMember = !packTitle.empty();
        spec.packTitle = packTitle;
        spec.picture = [this, id = r->id] { return mCb.thumbnailFor ? mCb.thumbnailFor(id) : nullptr; };
        spec.onClick = [this, id = r->id] {
            mSelectedId = id;
            mSelectedPath.clear();

            if (mCb.onPreview)
            {
                mCb.onPreview(id, {}, false);
            }

            Refresh(kToolbar | kList);
        };
        spec.onListen = spec.onClick;
        spec.onConfirm = [this, id = r->id] {
            mSelectedId = id;
            mSelectedPath.clear();

            if (mCb.onConfirm)
            {
                mCb.onConfirm(id, {}, false);
            }
        };
        spec.onDetails = [this, id = r->id] {
            mExpandedId = mExpandedId == id ? std::string() : id;
            Refresh(kList);
        };
        auto row = s.MakeResourceRow(spec);

        if (spec.selected)
        {
            mSelectedRow = row;
        }

        return row;
    };

    const float listWidth = ListWidth();
    const bool tone3000On = !mPickOnly && IsFeatureEnabled(s.mState, Feature::OnlineTones);
    const auto withDetails = [this, listWidth, tone3000On](Ptr row, const LibraryResource* r, bool groupMember) -> Ptr {
        if (mExpandedId != r->id)
        {
            return row;
        }

        std::function<void()> openTone;

        if (const auto tone = tone3000On ? t3::SourceToneOf(*r) : std::nullopt)
        {
            openTone = [this, tone = *tone, arch = MetaText(r->metadata, "architectureVersion")] {
                if (mCb.onOpenSource)
                {
                    mCb.onOpenSource(tone, arch);
                }
            };
        }

        Shell::DetailsHooks hooks;
        hooks.onOpenTone = openTone;
        hooks.redraw = [weak = weak_from_this()] {
            // A lookup's reply can land after the dialog closed and took this pane with it.
            if (const auto self = weak.lock(); self && self->mOpen)
            {
                self->Refresh(kList);
            }
        };
        hooks.onMatched = [weak = weak_from_this()](const std::string& resourceId, const std::string& toneId) {
            if (const auto self = weak.lock(); self && self->mOpen)
            {
                self->RevealLibraryEntry(resourceId, "tone:" + toneId);
            }
        };
        const float indent = groupMember ? ResourceRow::kGroupIndent : 0.0f;
        const float width = std::max(220.0f, listWidth - 2.0f * indent);
        auto panel = s.LibraryDetailsPanel(mResourceType, r->id, width, hooks);
        return Col({row, indent > 0.0f ? Pad(indent, 0, indent, 0, panel) : panel});
    };

    std::vector<Ptr> rows;

    if (IsPackGroupingEnabled(s.mState))
    {
        for (const auto& entry : GroupLibraryByPack(s.mState, entries))
        {
            if (!entry.pack)
            {
                const auto* r = entry.items.front();
                rows.push_back(withDetails(rowFor(r, {}), r, false));
                continue;
            }

            const auto key = entry.pack->key;
            const bool holdsSelected = std::any_of(entry.items.begin(), entry.items.end(),
                                                   [this](const LibraryResource* r) { return r->id == mSelectedId; });
            const auto toggled = mOpenPacks.find(key);
            const bool open = toggled != mOpenPacks.end()
                                  ? toggled->second
                                  : (holdsSelected || !mFilter.query.empty() || EffectiveFilter().favoritesOnly);

            std::vector<std::string> members, creators;

            for (const auto* r : entry.items)
            {
                members.push_back(r->id);
                creators.push_back(CreatorOf(r->metadata));
            }

            auto head = std::make_shared<BrowserRow>(s.mTheme, s.mIcons, entry.pack->title,
                                                     GroupMetaLine(creators, entry.items.size(), mResourceType));
            head->note = open ? "\xE2\x96\xB4" : "\xE2\x96\xBE";
            head->picture = [this, members]() -> std::shared_ptr<artist::image> {
                for (const auto& id : members)
                {
                    if (auto image = mCb.thumbnailFor ? mCb.thumbnailFor(id) : nullptr)
                    {
                        return image;
                    }
                }

                return nullptr;
            };
            head->pictureSlot = true;
            head->onClick = [this, key, open] {
                mOpenPacks[key] = !open;

                if (open)
                {
                    mOpenPackSections.erase(key);
                }

                Refresh(kList);
            };
            rows.push_back(head);

            if (open)
            {
                const auto secIt = mOpenPackSections.find(key);
                const std::string section = secIt != mOpenPackSections.end() ? secIt->second : "models";
                auto sections = std::make_shared<Segmented>(
                    s.mTheme, std::vector<std::string>{Tr("common.models"), Tr("common.details")});
                sections->Select(section == "details" ? 1 : 0);
                sections->onSelect = [this, key](int index) {
                    mOpenPackSections[key] = index == 1 ? "details" : "models";
                    Refresh(kList);
                };

                if (s.LowPage())
                {
                    // On its pack's row, which has the width for it where the list has no height.
                    rows.back() = Over(Row({Stretch(std::make_shared<NoHit>()),
                                            Middle(FixedHeight(30, FixedWidth(170, sections))), HGap(40)}),
                                       rows.back());
                }
                else
                {
                    rows.push_back(Pad(ResourceRow::kGroupIndent, 4, ResourceRow::kGroupIndent, 4,
                                       FixedHeight(30, Row({FixedWidth(170, sections), Stretch()}))));
                }

                if (section == "details")
                {
                    std::function<void()> openTone;

                    if (tone3000On)
                    {
                        for (const auto* r : entry.items)
                        {
                            if (const auto tone = t3::SourceToneOf(*r))
                            {
                                openTone = [this, tone = *tone, arch = MetaText(r->metadata, "architectureVersion")] {
                                    if (mCb.onOpenSource)
                                    {
                                        mCb.onOpenSource(tone, arch);
                                    }
                                };
                                break;
                            }
                        }
                    }

                    rows.push_back(s.LibraryPackDetailsPanel(mResourceType, members, listWidth, openTone));
                }
                else
                {
                    for (const auto* r : entry.items)
                    {
                        rows.push_back(withDetails(rowFor(r, entry.pack->title), r, true));
                    }
                }
            }
        }
    }
    else
    {
        for (const auto* r : entries)
        {
            rows.push_back(withDetails(rowFor(r, {}), r, false));
        }
    }

    if (rows.empty())
    {
        auto none = std::make_shared<Text>(
            s.mTheme,
            !AnythingFiltered() ? Tr("library.nothingInYourLibraryYet")
                                : Tr("library.noMatchTheCurrentFilters",
                                     {{"resourceType", (mResourceType == "ir" ? Tr("common.irs") : "models")}}),
            12.0f);
        none->Colour(s.mTheme.TextMuted()).Alignment(Text::Align::Centre);
        rows.push_back(FixedHeight(60, none));
    }

    return Col(rows);
}

Ptr PickerLibraryPane::BuildFoldersList()
{
    const auto message = [this](const std::string& text, el::color colour) -> Ptr {
        mFolderList.reset();
        auto t = std::make_shared<Text>(s.mTheme, text, 12.0f);
        t->Colour(colour).Alignment(Text::Align::Centre);
        return FixedHeight(60, t);
    };

    const bool indexed = IndexView();

    if (!indexed)
    {
        if (!Root())
        {
            return message(Tr("library.addAFolderOfModels"), s.mTheme.TextMuted());
        }

        if (!mFilesError.empty())
        {
            return message(mFilesError, s.mTheme.Error());
        }

        if (mFilesPath.empty())
        {
            return message(Tr("common.loading"), s.mTheme.TextMuted());
        }
    }
    else if (mPages.loading && mPages.files.empty())
    {
        return message(Tr("common.loading"), s.mTheme.TextMuted());
    }

    std::vector<VirtualRow> rows;
    std::vector<std::string> inLibrary;
    const auto& lookup = s.mSession.FolderLookup();
    const float listWidth = ListWidth();

    const auto https = [](std::string url) {
        return url.rfind("http://", 0) == 0 || url.rfind("https://", 0) == 0 ? url : std::string();
    };
    const auto libraryIdOf = [this](const File& f) -> std::string {
        const auto* entry = mi::LibraryEntryOf(s.mState, f);
        return entry != nullptr ? entry->id : std::string();
    };

    // Subfolders first when browsing a directory.
    if (!indexed)
    {
        const auto needle = Lowered(mFilter.query);
        const auto lastChildIt = mLastVisitedChildByParent.find(ComparablePath(mFilesPath));
        const std::string lastVisited =
            lastChildIt != mLastVisitedChildByParent.end() ? lastChildIt->second : std::string();

        for (const auto& dir : mDirs)
        {
            if (!needle.empty() && Lowered(dir.name).find(needle) == std::string::npos)
            {
                continue;
            }

            const bool visited = !lastVisited.empty() && ComparablePath(dir.path) == lastVisited;
            rows.push_back({kFolderRowHeight, [this, dir, visited]() -> Ptr {
                                auto row = std::make_shared<BrowserRow>(s.mTheme, s.mIcons, dir.name, std::string());
                                row->icon = "ui-folder";
                                row->selected = visited;
                                row->onClick = [this, path = dir.path] { OpenFolder(path, false); };
                                return row;
                            }});
        }
    }

    const auto makeFileRow = [this, listWidth, https, libraryIdOf](const File& file, bool groupMember) -> Ptr {
        const auto details = s.mSession.FolderLookup().DetailsFor(file);
        const auto* entry = mi::LibraryEntryOf(s.mState, file);
        const auto libraryId = entry != nullptr ? entry->id : std::string();

        RowSpec spec;
        spec.type = file.resourceType;
        spec.file = &file;
        spec.entry = entry;
        spec.pick = true;
        spec.groupMember = groupMember;
        spec.selected = (!mSelectedPath.empty() && ComparablePath(file.path) == ComparablePath(mSelectedPath)) ||
                        (!libraryId.empty() && libraryId == mSelectedId);
        const auto tonePicture = details != nullptr ? https(MetaText(*details, "imageUrl")) : std::string();
        spec.picture = [this, libraryId, tonePicture]() -> std::shared_ptr<artist::image> {
            if (!libraryId.empty())
            {
                if (auto img = mCb.thumbnailFor ? mCb.thumbnailFor(libraryId) : nullptr)
                {
                    return img;
                }
            }

            return tonePicture.empty() ? nullptr : s.RemoteImage(tonePicture);
        };
        spec.onClick = [this, path = file.path, libraryId] {
            mSelectedId = libraryId;
            mSelectedPath = path;

            if (mCb.onPreview)
            {
                mCb.onPreview(libraryId, path, true);
            }

            Refresh(kToolbar | kList);
        };
        spec.onListen = spec.onClick;
        spec.onConfirm = [this, path = file.path, libraryId] {
            mSelectedId = libraryId;
            mSelectedPath = path;

            if (mCb.onConfirm)
            {
                mCb.onConfirm(libraryId, path, true);
            }
        };
        spec.onDetails = [this, path = file.path] {
            mExpandedPath = mExpandedPath == path ? std::string() : path;
            Refresh(kList);
        };
        spec.onAdd = [this, file](bool favourite) {
            if (favourite)
            {
                s.mPendingResourceStars.insert(mi::ComparablePath(file.path));
            }

            SaveFolderFile(file, std::nullopt, std::nullopt, std::nullopt, false);
            Refresh(kList);
        };
        spec.onChanged = [this] { EnsureData(true); };
        auto row = s.MakeResourceRow(spec);

        if (mExpandedPath != file.path)
        {
            return row;
        }

        Shell::DetailsHooks hooks;
        hooks.redraw = [weak = weak_from_this()] {
            // A lookup's reply can land after the dialog closed and took this pane with it.
            if (const auto self = weak.lock(); self && self->mOpen)
            {
                self->Refresh(kList);
            }
        };
        const float indent = groupMember ? ResourceRow::kGroupIndent : 0.0f;
        const float width = std::max(220.0f, listWidth - 2.0f * indent);
        auto panel = s.FolderFileDetailsPanel(file, details, width, hooks);
        return Col({row, indent > 0.0f ? Pad(indent, 0, indent, 0, panel) : panel});
    };

    const auto makeFileShared = std::make_shared<decltype(makeFileRow)>(makeFileRow);
    const auto addFile = [&rows, &inLibrary, this, makeFileShared, libraryIdOf](const File& file, bool member) {
        if (const auto id = libraryIdOf(file); !id.empty())
        {
            inLibrary.push_back(id);
        }

        rows.push_back({mExpandedPath == file.path ? -1.0f : kFileRowHeight,
                        [makeFileShared, file, member] { return (*makeFileShared)(file, member); }});
    };

    if (indexed)
    {
        for (const auto& file : mListedFiles)
        {
            addFile(file, false);
        }

        if (mPages.hasMore)
        {
            rows.push_back({40.0f, [this]() -> Ptr {
                                auto more = std::make_shared<Button>(
                                    s.mTheme,
                                    mPages.loading ? std::string(Tr("common.loading"))
                                                   : mi::ShowMoreLabel(mPages.files.size(),
                                                                       static_cast<std::size_t>(mPages.total)),
                                    [this] {
                                        if (const auto reqId = mPages.More(); !reqId.empty())
                                        {
                                            s.mSession.Commands().QueryLocalIndex(
                                                mi::IndexRequest(mAsked, reqId, static_cast<int>(mPages.files.size())));
                                            Refresh(kList);
                                        }
                                    },
                                    Button::Style::Flat);
                                more->Enabled(!mPages.loading).TextSize(11.5f);
                                return Pad(0, 4, 0, 4, Row({Stretch(), Middle(more), Stretch()}));
                            }});
        }
    }
    else
    {
        std::vector<const File*> filePtrs;
        filePtrs.reserve(mListedFiles.size());

        for (const auto& f : mListedFiles)
        {
            filePtrs.push_back(&f);
        }

        const auto grouped = GroupFolderFiles(filePtrs, [&lookup](const File& f) { return lookup.DetailsFor(f); });

        for (const auto& item : grouped.items)
        {
            if (item.file != nullptr)
            {
                addFile(*item.file, false);
                continue;
            }

            const auto& group = grouped.groups[item.group];
            const bool holdsSelected =
                !mSelectedPath.empty() && std::any_of(group.files.begin(), group.files.end(), [this](const File* f) {
                    return ComparablePath(f->path) == ComparablePath(mSelectedPath);
                });
            const auto toggled = mOpenPacks.find(group.key);
            const bool open = toggled != mOpenPacks.end() ? toggled->second : (holdsSelected || !mFilter.query.empty());

            std::vector<std::string> names, memberIds;

            for (const auto* f : group.files)
            {
                const auto id = libraryIdOf(*f);
                const auto* entry = id.empty() ? nullptr : s.mState.FindLibraryResource(f->resourceType, id);
                names.push_back(entry != nullptr ? entry->name : std::string());

                if (!id.empty())
                {
                    memberIds.push_back(id);
                }
            }

            auto title = group.title.empty() ? SharedTonePrefix(names) : group.title;

            if (title.empty())
            {
                title = group.files.front()->name;
            }

            auto category = MetaText(group.metadata, "tone3000Category");

            if (category.empty())
            {
                category = MetaText(group.metadata, "gear");
            }

            const auto line = GroupMetaLine({FolderGroupCreator(group.metadata)}, group.files.size(), mResourceType);
            rows.push_back({kFileRowHeight,
                            [this, title, open, memberIds, key = group.key,
                             detail = category.empty() ? line : category + " \xC2\xB7 " + line,
                             tonePicture = https(MetaText(group.metadata, "imageUrl"))]() -> Ptr {
                                auto head = std::make_shared<BrowserRow>(s.mTheme, s.mIcons, title, detail);
                                head->note = open ? "\xE2\x96\xB4" : "\xE2\x96\xBE";
                                head->pictureSlot = true;
                                head->picture = [this, memberIds, tonePicture]() -> std::shared_ptr<artist::image> {
                                    for (const auto& id : memberIds)
                                    {
                                        if (auto image = mCb.thumbnailFor ? mCb.thumbnailFor(id) : nullptr)
                                        {
                                            return image;
                                        }
                                    }

                                    return tonePicture.empty() ? nullptr : s.RemoteImage(tonePicture);
                                };
                                head->onClick = [this, key, open] {
                                    mOpenPacks[key] = !open;
                                    Refresh(kList);
                                };
                                return head;
                            }});

            if (open)
            {
                for (const auto* f : group.files)
                {
                    addFile(*f, true);
                }
            }
        }
    }

    if (mCb.thumbnails != nullptr && !inLibrary.empty())
    {
        mCb.thumbnails->Request(mResourceType, inLibrary);
    }

    if (rows.empty())
    {
        const bool hasRoots = !mi::SavedFolders(s.mState.appSettings).empty();
        return message(AnythingFiltered()
                           ? Tr("library.nothingMatchesClearTheSearch")
                           : (hasRoots ? Tr("library.noModelsOrIrsHere") : Tr("library.addAFolderOnTheLeft")),
                       s.mTheme.TextMuted());
    }

    for (std::size_t i = 0; i + 1 < rows.size(); ++i)
    {
        auto& row = rows[i];
        row.height = row.height < 0.0f ? row.height : row.height + kFolderRowGap;
        row.make = [make = std::move(row.make)] { return Pad(0, 0, 0, kFolderRowGap, make()); };
    }

    auto list = std::make_shared<VirtualList>(std::make_shared<VirtualRows>(std::move(rows)), kFolderOverscan);
    const std::string key = (indexed ? "idx:" : mFilesPath) + "\n" + mFilter.query + "\n" + mFilter.category;

    if (const auto old = mFolderList.lock(); old && mFolderListKey == key)
    {
        list->StartAt(old->Scrolled());
    }
    else if (mRestoreScroll && !indexed && !mFilesPath.empty())
    {
        if (const auto it = mFolderScrollPositions.find(ComparablePath(mFilesPath));
            it != mFolderScrollPositions.end() && it->second > 0.0f)
        {
            list->StartAt(it->second);
        }

        mRestoreScroll = false;
    }
    else
    {
        mRestoreScroll = false;
    }

    mFolderList = list;
    mFolderListKey = key;
    return list;
}

bool PickerLibraryPane::CanStep(int) const
{
    if (IsAllSource())
    {
        const bool selectedShown = std::any_of(mAllSteps.begin(), mAllSteps.end(), [this](const AllStepItem& item) {
            return item.isFolder
                       ? (!mSelectedPath.empty() && ComparablePath(item.path) == ComparablePath(mSelectedPath))
                       : (!mSelectedId.empty() && mSelectedPath.empty() && item.id == mSelectedId);
        });
        return !mAllSteps.empty() && !(selectedShown && mAllSteps.size() < 2);
    }

    if (!IsFolderSource())
    {
        const auto order = NavigationOrder(s.mState, FilteredLibraryEntries());
        const bool selectedShown =
            std::any_of(order.begin(), order.end(), [this](const LibraryResource* r) { return r->id == mSelectedId; });
        return !order.empty() && !(selectedShown && order.size() < 2);
    }

    const bool selectedShown = std::any_of(mListedFiles.begin(), mListedFiles.end(), [this](const File& f) {
        return !mSelectedPath.empty() && ComparablePath(f.path) == ComparablePath(mSelectedPath);
    });
    return !mListedFiles.empty() && !(selectedShown && mListedFiles.size() < 2);
}

void PickerLibraryPane::StepSelection(int delta)
{
    const int dir = delta >= 0 ? 1 : -1;

    if (IsAllSource())
    {
        if (mAllSteps.empty())
        {
            return;
        }

        const auto at = std::find_if(mAllSteps.begin(), mAllSteps.end(), [this](const AllStepItem& item) {
            return item.isFolder
                       ? (!mSelectedPath.empty() && ComparablePath(item.path) == ComparablePath(mSelectedPath))
                       : (!mSelectedId.empty() && mSelectedPath.empty() && item.id == mSelectedId);
        });
        const int count = static_cast<int>(mAllSteps.size());

        if (at != mAllSteps.end() && count < 2)
        {
            return;
        }

        const int idx = at == mAllSteps.end()
                            ? (dir > 0 ? 0 : count - 1)
                            : ((static_cast<int>(at - mAllSteps.begin()) + dir) % count + count) % count;
        const auto& step = mAllSteps[static_cast<std::size_t>(idx)];

        if (step.isFolder)
        {
            mSelectedId.clear();
            mSelectedPath = step.path;

            if (mCb.onPreview)
            {
                mCb.onPreview({}, step.path, true);
            }
        }
        else
        {
            mSelectedId = step.id;
            mSelectedPath.clear();

            if (mCb.onPreview)
            {
                mCb.onPreview(step.id, {}, false);
            }
        }

        Refresh(kToolbar | kList);
        return;
    }

    if (!IsFolderSource())
    {
        const auto order = NavigationOrder(s.mState, FilteredLibraryEntries());

        if (order.empty())
        {
            return;
        }

        const auto at =
            std::find_if(order.begin(), order.end(), [this](const LibraryResource* r) { return r->id == mSelectedId; });
        const int count = static_cast<int>(order.size());

        if (at != order.end() && count < 2)
        {
            return;
        }

        const int idx = at == order.end() ? (dir > 0 ? 0 : count - 1)
                                          : ((static_cast<int>(at - order.begin()) + dir) % count + count) % count;
        mSelectedId = order[static_cast<std::size_t>(idx)]->id;
        mSelectedPath.clear();

        if (mCb.onPreview)
        {
            mCb.onPreview(mSelectedId, {}, false);
        }

        Refresh(kToolbar | kList);
        return;
    }

    if (mListedFiles.empty())
    {
        return;
    }

    const auto at = std::find_if(mListedFiles.begin(), mListedFiles.end(), [this](const File& f) {
        return (!mSelectedPath.empty() && ComparablePath(f.path) == ComparablePath(mSelectedPath)) ||
               (!mSelectedId.empty() && f.inLibrary && f.libraryId == mSelectedId);
    });
    const int count = static_cast<int>(mListedFiles.size());

    if (at != mListedFiles.end() && count < 2)
    {
        return;
    }

    const int idx = at == mListedFiles.end()
                        ? (dir > 0 ? 0 : count - 1)
                        : ((static_cast<int>(at - mListedFiles.begin()) + dir) % count + count) % count;
    const auto& file = mListedFiles[static_cast<std::size_t>(idx)];
    const auto* entry = mi::LibraryEntryOf(s.mState, file);
    mSelectedId = entry != nullptr ? entry->id : std::string();
    mSelectedPath = file.path;

    if (mCb.onPreview)
    {
        mCb.onPreview(mSelectedId, mSelectedPath, true);
    }

    Refresh(kToolbar | kList);
}
} // namespace nanoq::ui
