// Tones > Models & IRs (ModelsIrsPage.h): the list. Library entries (flat, or under their packs'
// headers), a folder's subfolders and files, or the index a page at a time; the empty and loading
// states; and what a row's click, tick, play and details do.
//
// The rows are made as they scroll into view (VirtualList.h), each from what it is called (a
// library id, a file kept by the list), so making the list again is cheap however long it is.

#include "ui/library/ModelsIrsPage.h"

#include "uiclient/FeatureFlags.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/Tone3000.h"

#include <algorithm>
#include <utility>

namespace nanoq::ui
{
using namespace resource_browser;
using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;
namespace mi = guitarfx::uiclient::models_irs;

namespace
{
constexpr float kDetailsEstimate = 220.0f; // a details panel, until it is measured
constexpr float kMessageHeight = 150.0f;

std::string CountOf(std::size_t count, const std::string& type)
{
    const auto number = mi::Grouped(static_cast<std::int64_t>(count));

    if (type == "ir")
    {
        return number + (count == 1 ? " IR" : " IRs");
    }

    if (type == "nam")
    {
        return number + (count == 1 ? " model" : " models");
    }

    return number + (count == 1 ? " item" : " items");
}
} // namespace

float ModelsIrsPage::ListWidth() const
{
    return MainWidth() - 14.0f; // the scroll bar's room
}

void ModelsIrsPage::Push(std::vector<VirtualRow>& rows, float height, std::function<el::element_ptr()> make)
{
    rows.push_back({height, std::move(make)});
    mListHeight += height < 0.0f ? kDetailsEstimate : height;
}

void ModelsIrsPage::Note(Listed listed)
{
    listed.top = mListHeight;
    mListedAt[listed.key] = mListed.size();
    mListed.push_back(std::move(listed));
}

std::string ModelsIrsPage::ListKey() const
{
    std::string key = std::to_string(static_cast<int>(mSource)) + "|" + mSavedName + "|" + mRootId + "|" +
                      (LibrarySource() ? std::string() : mi::ComparablePath(mFolderPath)) + "|" +
                      (IndexView() ? "i" : "d") + "|" + mFilter.query + "|" + mFilter.type + "|" + mFilter.category +
                      "|" + mFilter.creator + "|" + mFilter.source + "|" + mFilter.architecture + "|" + mFilter.usage +
                      "|" + mFilter.sort + "|" + (mFilter.favoritesOnly ? "f" : "") + "|" + mFolderStatus + "|" +
                      mCopiesKey + "|" + (IsPackGroupingEnabled(s.mState) ? "g" : "");

    for (const auto& tag : mFilter.tags)
    {
        key += "|" + tag;
    }

    return key;
}

Ptr ModelsIrsPage::BuildList()
{
    mListed.clear();
    mListedAt.clear();
    mListHeight = 0.0f;
    mChain = mi::ActiveChainUse(s.mState);
    std::vector<VirtualRow> rows;

    if (AllSource())
    {
        AddAllRows(rows);
    }
    else if (LibrarySource())
    {
        AddLibraryRows(rows);
    }
    else if (IndexView())
    {
        AddIndexRows(rows);
    }
    else
    {
        AddFolderRows(rows);
    }

    // What is ticked, highlighted or open is kept to the rows listed: nothing unseen is acted on.
    std::vector<std::string> keys;
    keys.reserve(mListed.size());

    for (const auto& listed : mListed)
    {
        keys.push_back(listed.key);
    }

    mi::PruneSelection(mSelected, keys);

    for (auto* kept : {&mAnchor, &mHighlight, &mDetails})
    {
        if (!kept->empty() && mListedAt.count(*kept) == 0)
        {
            kept->clear();
        }
    }

    // The row being listened to, brought into view after a step to it.
    std::optional<std::pair<float, float>> reveal;

    if (std::exchange(s.mAuditionReveal, false))
    {
        for (const auto& listed : mListed)
        {
            if (s.IsAuditioned(listed.id, listed.file ? listed.file->path : std::string()))
            {
                reveal = std::pair(listed.top, listed.top + ResourceRow::kHeight + Shell::kAuditionFootPad);
                break;
            }
        }
    }

    // The audition bar lies over the foot of the list: its last rows scroll clear of it.
    mFootPad = static_cast<bool>(s.mAudition);

    if (mFootPad)
    {
        rows.push_back({Shell::kAuditionFootPad, [] { return VGap(Shell::kAuditionFootPad); }});
    }

    auto list = std::make_shared<VirtualList>(std::make_shared<VirtualRows>(std::move(rows)));
    auto key = ListKey();

    if (reveal)
    {
        list->Reveal(reveal->first, reveal->second);
    }

    // The same view made again (a row starred, opened, added; a page more) stays where it was
    // scrolled; another folder, search or filter starts at its top, and a folder gone back up to
    // where it was left.
    const bool directory = mSource == Source::Folder && !IndexView();

    if (mRestoreScroll && directory && mi::ComparablePath(mFilesPath) == mi::ComparablePath(mFolderPath))
    {
        if (const auto at = mScrollByFolder.find(mi::ComparablePath(mFolderPath)); at != mScrollByFolder.end())
        {
            list->StartAt(at->second);
        }

        mRestoreScroll = false;
    }
    else if (mList && key == mListKey)
    {
        list->StartAt(mList->Scrolled());
    }

    mListKey = std::move(key);
    mList = list;
    return VScroll(list);
}

// ── What a row does ──

void ModelsIrsPage::FillSpec(RowSpec& spec, const std::string& key)
{
    spec.ticked = [this, key] { return mSelected.count(key) > 0; };
    spec.highlighted = [this, key] { return mHighlight == key; };
    spec.onTick = [this, key](bool range) { Tick(key, range); };
    spec.onClick = [this, key] {
        mHighlight = key;
        s.mSession.View().refresh();
    };
    spec.onListen = [this, key] { Listen(key); };
    spec.onDetails = [this, key] { ToggleDetails(key); };
    spec.onInUse = [this, key] { ToggleDetailsUsedBy(key); };
    spec.onTag = [this](const std::string& tag) {
        if (!mi::HasTag(mFilter.tags, tag))
        {
            mFilter.tags.push_back(tag);
            ViewChanged();
        }
    };
    spec.onCopies = [this](const std::string& contentKey, const std::string& name) {
        if (contentKey.empty())
        {
            return;
        }

        mCopiesKey = contentKey;
        mCopiesName = name;
        ViewChanged();
    };
    // Its menu changed what a folder or the index lists: asked for again.
    spec.onChanged = [this] {
        EnsureData(true);
        s.mSession.Commands().GetLocalIndexStatus();
    };
}

Ptr ModelsIrsPage::WithDrag(Ptr row, const std::string& key, bool available)
{
    // Onto the chain, which is on this page only in the full layout.
    if (!s.mWide || !available)
    {
        return row;
    }

    auto drag = std::make_shared<DragSource>(std::move(row));
    drag->onDrag = [this, key](el::point to, bool done) {
        if (const auto payload = PayloadFor(key))
        {
            s.DragResourceToChain(*payload, to, done);
        }
    };
    return drag;
}

std::shared_ptr<artist::image> ModelsIrsPage::Thumbnail(const std::string& type, const std::string& id) const
{
    const auto* picture = mThumbnails ? mThumbnails->Find(type, id) : nullptr;

    if (picture == nullptr)
    {
        return nullptr;
    }

    return !picture->path.empty() ? CachedThumbnail(picture->path) : s.RemoteImage(picture->fetchUrl);
}

std::optional<Shell::ResourceChainDrag> ModelsIrsPage::PayloadFor(const std::string& key) const
{
    const auto* row = Find(key);

    if (row == nullptr)
    {
        return std::nullopt;
    }

    Shell::ResourceChainDrag payload;
    payload.resourceType = row->type;

    if (!row->file)
    {
        const auto* entry = s.mState.FindLibraryResource(row->type, row->id);

        if (entry == nullptr)
        {
            return std::nullopt;
        }

        payload.kind = Shell::ResourceChainDrag::Kind::Library;
        payload.resourceId = entry->id;
        payload.name = entry->name.empty() ? entry->id : entry->name;
        return payload;
    }

    // A file: by its library entry when it has one, else from where it lies (it is added to the
    // library only when what is heard is kept).
    const auto& file = *row->file;
    const auto* entry = mi::LibraryEntryOf(s.mState, file);
    const auto* tone = s.mSession.FolderLookup().DetailsFor(file);
    payload.kind = Shell::ResourceChainDrag::Kind::FolderFile;
    payload.name = mi::ListedName(file);
    payload.resourceId = entry != nullptr ? entry->id : std::string();
    payload.filePath = file.path;
    payload.category = Shell::FolderImportCategory(file);
    payload.tags = FolderFileTags(file, entry);

    if (tone != nullptr && tone->is_object())
    {
        payload.metadata = *tone;
    }
    else if (file.externalMetadata.is_object() && file.externalMetadata.contains("toneId"))
    {
        payload.metadata = file.externalMetadata;
    }
    else if (file.metadata.is_object())
    {
        payload.metadata = file.metadata;
    }

    if (!payload.metadata.contains("provider"))
    {
        payload.metadata["provider"] = "local";
    }

    return payload;
}

void ModelsIrsPage::Listen(const std::string& key)
{
    const auto* row = Find(key);
    const auto payload = PayloadFor(key);

    if (row == nullptr || !row->available || !payload)
    {
        return;
    }

    mHighlight = key;
    // Its neighbours of the same type in the list, for the audition bar's steps.
    Shell::AuditionSteps steps;
    auto keys = std::make_shared<std::vector<std::string>>();

    for (const auto& listed : mListed)
    {
        if (listed.type == row->type && listed.available)
        {
            steps.keys.push_back(listed.file ? listed.file->path : listed.id);
            keys->push_back(listed.key);
        }
    }

    steps.item = [this, keys](std::size_t index) -> std::optional<Shell::ResourceChainDrag> {
        return index < keys->size() ? PayloadFor((*keys)[index]) : std::nullopt;
    };
    s.AuditionResource(*payload, std::move(steps));
}

void ModelsIrsPage::Tick(const std::string& key, bool range)
{
    if (range && !mAnchor.empty() && mAnchor != key)
    {
        std::vector<std::string> keys;
        keys.reserve(mListed.size());

        for (const auto& listed : mListed)
        {
            keys.push_back(listed.key);
        }

        for (auto& between : mi::RangeBetween(keys, mAnchor, key))
        {
            mSelected.insert(std::move(between));
        }
    }
    else if (mSelected.erase(key) == 0)
    {
        mSelected.insert(key);
    }

    mAnchor = key;
    // The rows read what is ticked as they draw: only the bar under the list is made again.
    Refresh(kBulk);
}

void ModelsIrsPage::ToggleDetails(const std::string& key)
{
    if (mDetails == key)
    {
        mDetails.clear();
        s.mDetailsTabUsedByKey.clear();
    }
    else
    {
        mDetails = key;
        s.mDetailsTabUsedByKey.clear();
    }

    Refresh(kList);
}

void ModelsIrsPage::ToggleDetailsUsedBy(const std::string& key)
{
    if (mDetails == key && s.mDetailsTabUsedByKey == key)
    {
        mDetails.clear();
        s.mDetailsTabUsedByKey.clear();
    }
    else
    {
        mDetails = key;
        s.mDetailsTabUsedByKey = key;
    }

    Refresh(kList);
}

// ── Rows ──

void ModelsIrsPage::AddMessage(std::vector<VirtualRow>& rows, const std::string& title, const std::string& hint,
                               const std::string& action, std::function<void()> onAction)
{
    Push(rows, kMessageHeight, [this, title, hint, action, onAction = std::move(onAction)]() -> Ptr {
        std::vector<Ptr> column{s.EmptyState(title, hint, 96.0f)};

        if (!action.empty() && onAction)
        {
            auto button = std::make_shared<Button>(s.mTheme, action, onAction, Button::Style::Plain);
            button->TextSize(11.5f);
            column.push_back(FixedHeight(30, Row({Stretch(), button, Stretch()})));
        }

        return Col(column);
    });
}

void ModelsIrsPage::AddDetailsRow(std::vector<VirtualRow>& rows, const Listed& listed, bool groupMember)
{
    Push(rows, -1.0f,
         [this, key = listed.key, type = listed.type, id = listed.id, file = listed.file, groupMember]() -> Ptr {
             Shell::DetailsHooks hooks;
             hooks.redraw = [this] { Refresh(kList); };
             hooks.onEditTags = [this, key] { OpenTagsDialog({key}); };
             hooks.usageTab = true;
             const float indent = groupMember ? ResourceRow::kGroupIndent : 0.0f;
             const float width = std::max(220.0f, ListWidth() - 2.0f * indent);
             const auto wrap = [indent](Ptr panel) -> Ptr {
                 return indent > 0.0f ? Pad(indent, 0, indent, 0, panel) : panel;
             };

             if (file)
             {
                 return wrap(
                     s.FolderFileDetailsPanel(*file, s.mSession.FolderLookup().DetailsFor(*file), width, hooks));
             }

             const auto* entry = s.mState.FindLibraryResource(type, id);

             if (entry == nullptr)
             {
                 return VGap(0);
             }

             // Its tone opens on the Tone 3000 tab, where that tab is.
             if (IsFeatureEnabled(s.mState, Feature::Tone3000))
             {
                 if (const auto tone = tone3000::SourceToneOf(*entry))
                 {
                     hooks.onOpenTone = [this, tone = *tone] {
                         s.mTonesSection = Shell::TonesSection::Tone3000;
                         s.ShowPage(Page::Tones);
                         s.OpenTone3000TonePage(tone);
                     };
                 }
             }

             hooks.onMatched = [this](const std::string&, const std::string&) { Refresh(kList | kRail); };
             return wrap(s.LibraryDetailsPanel(type, id, width, hooks));
         });
}

void ModelsIrsPage::AddEntryRow(std::vector<VirtualRow>& rows, const Item& item, int copies,
                                const std::string& packTitle)
{
    const auto type = item.type;
    const auto id = item.resource->id;
    const auto key = "lib:" + type + ":" + id;
    const bool inChain = mChain.Has(type, id, item.resource->filePath);
    Listed listed{key, type, id, nullptr, 0.0f, !item.resource->fileMissing};
    Note(listed);
    Push(rows, ResourceRow::kHeight, [this, key, type, id, copies, packTitle, inChain]() -> Ptr {
        const auto* entry = s.mState.FindLibraryResource(type, id);

        if (entry == nullptr)
        {
            return VGap(ResourceRow::kHeight); // gone since the list was made; it is made again
        }

        RowSpec spec;
        spec.type = type;
        spec.entry = entry;
        spec.inChain = inChain;
        spec.copies = copies;
        spec.groupMember = !packTitle.empty();
        spec.packTitle = packTitle;
        spec.picture = [this, type, id] { return Thumbnail(type, id); };
        FillSpec(spec, key);
        spec.onCreator = [this](const std::string& creator) {
            if (LibrarySource())
            {
                mFilter.creator = creator;
                ViewChanged();
            }
            else
            {
                if (mSearchBox)
                {
                    mSearchBox->set_text(creator);
                }

                SetSearch(creator);
            }
        };
        return WithDrag(s.MakeResourceRow(spec), key, !entry->fileMissing);
    });

    if (mDetails == key)
    {
        AddDetailsRow(rows, listed, !packTitle.empty());
    }
}

void ModelsIrsPage::AddFileRow(std::vector<VirtualRow>& rows, std::shared_ptr<const File> file, bool showFolder)
{
    const auto* entry = mi::LibraryEntryOf(s.mState, *file);
    const auto key = "file:" + file->path;
    const bool available = file->indexStatus != "missing" && file->indexStatus != "offline";
    const bool inChain = mChain.Has(file->resourceType, entry != nullptr ? entry->id : std::string(), file->path);
    Listed listed{key, file->resourceType, entry != nullptr ? entry->id : std::string(), file, 0.0f, available};
    Note(listed);
    Push(rows, ResourceRow::kHeight, [this, key, file, showFolder, inChain, available]() -> Ptr {
        const auto* now = mi::LibraryEntryOf(s.mState, *file);
        const auto* tone = s.mSession.FolderLookup().DetailsFor(*file);
        RowSpec spec;
        spec.type = file->resourceType;
        spec.entry = now;
        spec.file = file.get();
        spec.toneDetails = tone;
        spec.inChain = inChain;
        spec.showFolder = showFolder;
        FillSpec(spec, key);

        // Its library entry's picture, else the tone it was identified as.
        std::string remote;

        for (const auto* details : {tone, &file->externalMetadata})
        {
            if (remote.empty() && details != nullptr && details->is_object())
            {
                const auto url = details->find("imageUrl");
                remote = url != details->end() && url->is_string() ? url->get<std::string>() : std::string();
            }
        }

        spec.picture = [this, type = file->resourceType, id = now != nullptr ? now->id : std::string(), remote] {
            auto image = id.empty() ? nullptr : Thumbnail(type, id);
            return image || remote.empty() ? image : s.RemoteImage(remote);
        };
        return WithDrag(s.MakeResourceRow(spec), key, available);
    });

    if (mDetails == key)
    {
        AddDetailsRow(rows, listed);
    }
}

void ModelsIrsPage::OpenPackMenu(const std::string& title, std::vector<std::pair<std::string, std::string>> unused,
                                 el::rect anchor)
{
    std::vector<MenuItem> items;
    const auto count = unused.size();
    items.push_back({"Delete unused (" + mi::Grouped(static_cast<std::int64_t>(count)) + ")\xE2\x80\xA6", false, false,
                     [this, title, unused = std::move(unused), count] {
                         s.mSession.View().post([this, title, unused, count, alive = std::weak_ptr<bool>(s.mAlive)] {
                             if (!alive.lock())
                             {
                                 return;
                             }

                             s.OpenConfirm("Delete unused",
                                           "Delete the " + mi::Grouped(static_cast<std::int64_t>(count)) + " of \"" +
                                               title + "\" that no preset or blend uses? The rest are kept.",
                                           "Delete", [this, unused] {
                                               s.mSession.Commands().CleanupResourceLibrary("all", unused, true);
                                           });
                         });
                     }});
    s.OpenDropdown(anchor, std::move(items), 200.0f);
}

void ModelsIrsPage::AddAllRows(std::vector<VirtualRow>& rows)
{
    const auto allLib = mi::LibraryItems(s.mState);
    std::vector<Item> libItems;

    if (mFolderStatus != "notInLibrary" && mFolderStatus != "offline")
    {
        if (!mCopiesKey.empty())
        {
            libItems = mi::CopiesOf(allLib, mCopiesKey);
        }
        else
        {
            Filter libFilter = EffectiveFilter();
            libFilter.architecture = "all";
            libFilter.source = "all";
            libFilter.creator = "all";
            libFilter.usage = mFolderStatus == "missing" ? "missing" : "all";
            libItems = mi::ModelsAndIrs(lm::Filtered(s.mState, libFilter));
        }
    }

    const bool wantsIndex = IndexView();
    const bool loadingIndex = wantsIndex && (!mPages.answered || (mPages.loading && mPages.files.empty()));
    const auto& idxFiles = wantsIndex ? mPages.files : std::vector<File>{};
    const int idxTotal = wantsIndex ? mPages.total : 0;
    const bool idxHasMore = wantsIndex && mPages.hasMore;
    const auto merged = mi::MergeAllItems(libItems, idxFiles, idxTotal, idxHasMore, mFilter.sort);

    mShown = merged.shown;
    const auto aggTotal = static_cast<std::size_t>(std::max(0, mi::AggregatedTotalCount(s.mState)));
    mTotal = std::max(aggTotal, mShown);

    if (merged.order.empty())
    {
        if (loadingIndex)
        {
            AddMessage(rows, "Loading\xE2\x80\xA6", "Searching your library and folders.");
        }
        else if (AnythingFiltered())
        {
            AddMessage(rows, "Nothing matches", {}, "Clear filters", [this] { ResetFilters(); });
        }
        else
        {
            AddMessage(rows, "Nothing in your library yet",
                       s.mWide ? "Add a folder on the left, or import files from the \xE2\x8B\xAF menu."
                               : "Add a folder, or import files from the \xE2\x8B\xAF menu.",
                       "Import files\xE2\x80\xA6", [this] { ImportFiles(); });
        }

        return;
    }

    std::map<std::string, std::vector<std::string>> thumbIds;

    for (const auto& ref : merged.order)
    {
        if (ref.isLibrary)
        {
            const auto& item = libItems[ref.index];
            thumbIds[item.type].push_back(item.resource->id);
        }
    }

    for (const auto& [type, list] : thumbIds)
    {
        mThumbnails->Request(type, list);
    }

    const auto copies = mi::CopyCounts(allLib);
    const auto copiesOf = [&copies](const lm::Item& item) {
        const auto at = copies.find(mi::ContentKey(*item.resource));
        return at == copies.end() ? 0 : at->second;
    };

    for (const auto& ref : merged.order)
    {
        if (ref.isLibrary)
        {
            AddEntryRow(rows, libItems[ref.index], copiesOf(libItems[ref.index]), {});
        }
        else if (ref.index < mFiles.size())
        {
            AddFileRow(rows, mFiles[ref.index], true);
        }
    }

    if (merged.hasMore)
    {
        Push(rows, 40.0f, [this]() -> Ptr {
            auto more = std::make_shared<Button>(
                s.mTheme,
                mPages.loading ? std::string("Loading\xE2\x80\xA6")
                               : mi::ShowMoreLabel(mPages.files.size(), static_cast<std::size_t>(mPages.total)),
                [this] {
                    if (const auto id = mPages.More(); !id.empty())
                    {
                        s.mSession.Commands().QueryLocalIndex(
                            mi::IndexRequest(mAsked, id, static_cast<int>(mPages.files.size())));
                        Refresh(kList);
                    }
                },
                Button::Style::Flat);
            more->Enabled(!mPages.loading).TextSize(11.5f);
            return Pad(0, 4, 0, 4, Row({Stretch(), Middle(more), Stretch()}));
        });
    }
}

void ModelsIrsPage::AddLibraryRows(std::vector<VirtualRow>& rows)
{
    const auto all = mi::LibraryItems(s.mState);
    const auto items = mCopiesKey.empty() ? mi::ModelsAndIrs(lm::Filtered(s.mState, EffectiveFilter()))
                                          : mi::CopiesOf(all, mCopiesKey);
    mTotal = all.size();
    mShown = items.size();

    if (all.empty())
    {
        AddMessage(rows, "Nothing in your library yet",
                   s.mWide ? "Add a folder on the left, or import files from the \xE2\x8B\xAF menu."
                           : "Add a folder, or import files from the \xE2\x8B\xAF menu.",
                   "Import files\xE2\x80\xA6", [this] { ImportFiles(); });
        return;
    }

    if (items.empty())
    {
        AddMessage(rows, "Nothing matches",
                   mSource == Source::Favourites && !AnythingFiltered() ? "Star a model or an IR to keep it here."
                                                                        : std::string(),
                   AnythingFiltered() ? "Clear filters" : std::string(), [this] { ResetFilters(); });
        return;
    }

    // The tone pictures of what is listed (those not asked for yet).
    std::map<std::string, std::vector<std::string>> ids;

    for (const auto& item : items)
    {
        ids[item.type].push_back(item.resource->id);
    }

    for (const auto& [type, list] : ids)
    {
        mThumbnails->Request(type, list);
    }

    const auto copies = mi::CopyCounts(all);
    const auto copiesOf = [&copies](const lm::Item& item) {
        const auto at = copies.find(mi::ContentKey(*item.resource));
        return at == copies.end() ? 0 : at->second;
    };

    if (!mCopiesKey.empty() || !IsPackGroupingEnabled(s.mState))
    {
        for (const auto& item : items)
        {
            AddEntryRow(rows, item, copiesOf(item), {});
        }

        return;
    }

    // What a pack's "Delete unused" would take: its members the cleanup may remove.
    std::set<std::string> removable;

    for (const auto& item : lm::CleanupCandidates(s.mState, "all"))
    {
        removable.insert(item.type + ":" + item.resource->id);
    }

    for (const auto& entry : lm::GroupByPack(s.mState, items, mFilter.sort))
    {
        if (!entry.isPack)
        {
            if (!entry.items.empty())
            {
                AddEntryRow(rows, entry.items.front(), copiesOf(entry.items.front()), {});
            }

            continue;
        }

        // A search opens every pack it found something in.
        const bool open = mOpenPacks.count(entry.packKey) > 0 || !mFilter.query.empty();
        std::vector<std::pair<std::string, std::string>> unused;
        std::size_t used = 0;

        for (const auto& item : entry.items)
        {
            const auto usage = s.mState.resourceUsage.find(item.type + ":" + item.resource->id);
            used += item.resource->inUse || (usage != s.mState.resourceUsage.end() && usage->second.inUse) ? 1 : 0;

            if (removable.count(item.type + ":" + item.resource->id) > 0)
            {
                unused.emplace_back(item.type, item.resource->id);
            }
        }

        std::string meta = CountOf(entry.items.size(), entry.resourceType);
        meta += entry.creator.empty() ? std::string() : " \xC2\xB7 by " + entry.creator;
        meta += used == 0 ? std::string() : " \xC2\xB7 " + mi::Grouped(static_cast<std::int64_t>(used)) + " in use";
        const auto first = entry.items.front();
        Push(rows, PackHeader::kHeight,
             [this, packKey = entry.packKey, title = entry.title, meta, open, type = first.type,
              id = first.resource->id, unused]() -> Ptr {
                 auto header = std::make_shared<PackHeader>(s.mTheme, s.mIcons, title, meta, open);
                 header->picture = [this, type, id] { return Thumbnail(type, id); };
                 header->onClick = [this, packKey] {
                     // A search holds every pack open: the click then has nothing to change.
                     if (mOpenPacks.erase(packKey) == 0)
                     {
                         mOpenPacks.insert(packKey);
                     }
                     else
                     {
                         mOpenPackSections.erase(packKey);
                     }

                     Refresh(kList);
                 };

                 // Its menu, only when it has something to offer.
                 if (!unused.empty())
                 {
                     header->onMenu = [this, title, unused](el::rect at) { OpenPackMenu(title, unused, at); };
                 }

                 return header;
             });

        if (open)
        {
            const bool tone3000On = IsFeatureEnabled(s.mState, Feature::Tone3000);
            bool hasNam = false;
            bool hasIr = false;
            bool hasDetails = false;
            std::vector<std::pair<std::string, std::string>> members;
            members.reserve(entry.items.size());
            std::optional<guitarfx::uiclient::tone3000::Tone> sourceTone;

            for (const auto& item : entry.items)
            {
                hasNam = hasNam || item.type == "nam";
                hasIr = hasIr || item.type == "ir";
                members.emplace_back(item.type, item.resource->id);
                const auto& r = *item.resource;

                if (tone3000On && !sourceTone)
                {
                    sourceTone = tone3000::SourceToneOf(r);
                }

                if (!hasDetails)
                {
                    const auto hasMeta = [&r](const char* k) {
                        return !resource_browser::MetaText(r.metadata, k).empty();
                    };
                    hasDetails = sourceTone.has_value() || hasMeta("toneId") || hasMeta("imageUrl") ||
                                 hasMeta("tone3000Url") || !resource_browser::CreatorOf(r.metadata).empty() ||
                                 hasMeta("gear") || hasMeta("tone3000Category") || hasMeta("platform") ||
                                 !r.category.empty() || !ResourceTags(r).empty() ||
                                 r.description.find_first_not_of(" \t\r\n") != std::string::npos;
                }
            }

            std::string section = "models";

            if (hasDetails)
            {
                const auto secIt = mOpenPackSections.find(entry.packKey);
                section = secIt != mOpenPackSections.end() ? secIt->second : "models";
                const std::string modelsLabel = (hasNam && hasIr) ? "Models & IRs" : (hasIr ? "IRs" : "Models");
                Push(rows, 36.0f, [this, packKey = entry.packKey, section, modelsLabel]() -> Ptr {
                    auto sections =
                        std::make_shared<Segmented>(s.mTheme, std::vector<std::string>{modelsLabel, "Details"});
                    sections->Select(section == "details" ? 1 : 0);
                    sections->onSelect = [this, packKey](int index) {
                        mOpenPackSections[packKey] = index == 1 ? "details" : "models";
                        Refresh(kList);
                    };
                    return Pad(ResourceRow::kGroupIndent, 3, ResourceRow::kGroupIndent, 3,
                               FixedHeight(30, Row({FixedWidth(186, sections), Stretch()})));
                });
            }

            if (hasDetails && section == "details")
            {
                Push(rows, -1.0f, [this, members = std::move(members), sourceTone]() -> Ptr {
                    std::function<void()> openTone;

                    if (sourceTone)
                    {
                        openTone = [this, tone = *sourceTone] {
                            s.mTonesSection = Shell::TonesSection::Tone3000;
                            s.ShowPage(Page::Tones);
                            s.OpenTone3000TonePage(tone);
                        };
                    }

                    return s.LibraryPackDetailsPanel(members, ListWidth(), std::move(openTone),
                                                     ResourceRow::kGroupIndent);
                });
            }
            else
            {
                for (const auto& item : entry.items)
                {
                    AddEntryRow(rows, item, copiesOf(item), entry.title);
                }
            }
        }
    }
}

void ModelsIrsPage::AddFolderRows(std::vector<VirtualRow>& rows)
{
    mShown = mTotal = 0;
    const bool held = !mFolderPath.empty() && mi::ComparablePath(mFilesPath) == mi::ComparablePath(mFolderPath);

    if (!held)
    {
        AddMessage(rows, "Loading\xE2\x80\xA6", "Reading this folder.");
        return;
    }

    if (!mFilesError.empty())
    {
        AddMessage(rows, "This folder cannot be read",
                   "If it is on a drive that is not connected, connect it and try again.", "Try again", [this] {
                       EnsureData(true);
                       Refresh(kList);
                   });
        return;
    }

    for (const auto& dir : mDirs)
    {
        Push(rows, ResourceRow::kHeight, [this, dir]() -> Ptr {
            auto row = std::make_shared<ResourceRow>(s.mTheme, s.mIcons, dir.name);
            row->icon = "ui-folder";
            row->kind = "Folder";
            row->tickSpace = true;
            row->onClick = [this, path = dir.path] { OpenFolder(path, false); };
            return row;
        });
    }

    mTotal = mFiles.size();
    std::map<std::string, std::vector<std::string>> ids;

    for (const auto& file : mFiles)
    {
        if (mFilter.type != "all" && file->resourceType != mFilter.type)
        {
            continue;
        }

        if (const auto* entry = mi::LibraryEntryOf(s.mState, *file))
        {
            ids[file->resourceType].push_back(entry->id);
        }

        AddFileRow(rows, file, false);
        ++mShown;
    }

    for (const auto& [type, list] : ids)
    {
        mThumbnails->Request(type, list);
    }

    if (mDirs.empty() && mFiles.empty())
    {
        AddMessage(rows, "Nothing here", "This folder holds no models or IRs.");
    }
    else if (mDirs.empty() && mShown == 0)
    {
        AddMessage(rows, "Nothing matches", {}, "Clear filters", [this] { ResetFilters(); });
    }

    if (mFilesTruncated)
    {
        Push(rows, 36.0f, [this]() -> Ptr {
            auto more = std::make_shared<Text>(
                s.mTheme, "This folder holds more files than are listed here. Search to find the rest.", 11.0f);
            more->Colour(s.mTheme.TextMuted());
            return Pad(12, 8, 12, 8, more);
        });
    }
}

void ModelsIrsPage::AddIndexRows(std::vector<VirtualRow>& rows)
{
    mShown = mFiles.size();
    mTotal = static_cast<std::size_t>(std::max(mPages.total, 0));

    if (mFiles.empty())
    {
        if (!mPages.answered)
        {
            AddMessage(rows, "Loading\xE2\x80\xA6", "Looking through your folders.");
        }
        else if (AnythingFiltered())
        {
            AddMessage(rows, "Nothing matches", {}, "Clear filters", [this] { ResetFilters(); });
        }
        else if (mi::SavedFolders(s.mState.appSettings).empty())
        {
            AddMessage(rows, "No folders yet", "Add a folder to list the models and IRs it holds.",
                       "Add folder\xE2\x80\xA6", [this] { AddFolder(); });
        }
        else if (s.mState.localIndex.maintenanceAvailable)
        {
            AddMessage(rows, s.mState.localIndex.running ? "Scanning\xE2\x80\xA6" : "Nothing indexed yet",
                       "Your folders are listed here once they have been scanned.",
                       s.mState.localIndex.running ? std::string() : std::string("Rescan folders"), [this] {
                           s.mSession.Commands().ReindexLocalFolders();
                           s.mSession.Commands().GetLocalIndexStatus();
                       });
        }
        else
        {
            AddMessage(rows, "Nothing indexed yet", "Folders are scanned by the standalone app.");
        }

        return;
    }

    std::map<std::string, std::vector<std::string>> ids;

    for (const auto& file : mFiles)
    {
        if (const auto* entry = mi::LibraryEntryOf(s.mState, *file))
        {
            ids[file->resourceType].push_back(entry->id);
        }

        // Which folder it lies in is said: the list is of many.
        AddFileRow(rows, file, true);
    }

    for (const auto& [type, list] : ids)
    {
        mThumbnails->Request(type, list);
    }

    // The next page, asked for from its row: the engine holds the rest.
    if (mPages.hasMore)
    {
        const auto label = mPages.loading ? std::string("Loading\xE2\x80\xA6")
                                          : mi::ShowMoreLabel(mFiles.size(), static_cast<std::size_t>(mPages.total));
        Push(rows, 44.0f, [this, label, loading = mPages.loading]() -> Ptr {
            auto more = std::make_shared<Button>(
                s.mTheme, label,
                [this] {
                    const auto id = mPages.More();

                    if (!id.empty())
                    {
                        s.mSession.Commands().QueryLocalIndex(
                            mi::IndexRequest(mAsked, id, static_cast<int>(mPages.files.size())));
                        Refresh(kList);
                    }
                },
                Button::Style::Plain);
            more->TextSize(11.5f).Enabled(!loading);
            return Pad(0, 6, 0, 6, Row({Stretch(), more, Stretch()}));
        });
    }
}
} // namespace nanoq::ui
