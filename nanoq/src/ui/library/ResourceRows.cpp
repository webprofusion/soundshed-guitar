// The one row a model or an IR is listed as (ResourceRow.h), filled in for the Models & IRs page
// and for a slot's resource dialog, and what its actions and its menu do: listen, favourite,
// details, and the menu's Edit, Add to library, Show in folder, Copy path, Delete and Remove from
// index. uiclient/ModelsIrs.h holds what a row says.

#include "ui/library/ResourceRow.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <cctype>
#include <memory>

namespace nanoq::ui
{
using namespace resource_browser;
using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;
namespace mi = guitarfx::uiclient::models_irs;

namespace
{
bool ContainsIgnoreCase(const std::string& haystack, const std::string& needle)
{
    if (needle.empty() || haystack.size() < needle.size())
    {
        return false;
    }

    return std::search(haystack.begin(), haystack.end(), needle.begin(), needle.end(),
                       [](unsigned char a, unsigned char b) { return std::tolower(a) == std::tolower(b); }) !=
           haystack.end();
}

/// What a row's actions need once the list's own data may have moved on: the entry is looked up
/// again by id, the file is a copy.
struct RowTarget
{
    std::string type, id, name;
    std::shared_ptr<ResourceFolderListing::File> file;
    std::shared_ptr<nlohmann::json> tone;
    bool pick = false;
    std::function<void()> onChanged;
    std::function<void(bool favourite)> onAdd;
};
} // namespace

Ptr Shell::ToolSelect(const std::string& label, bool chosen, std::function<void(el::rect anchor)> onOpen, int count,
                      const std::string& tooltip)
{
    auto button = std::make_shared<DropButton>(mTheme, mIcons, label, chosen);
    button->count = count;
    button->Tooltip(tooltip);
    button->onClick = [onOpen = std::move(onOpen), b = button.get()] { onOpen(b->Bounds()); };
    return button;
}

std::string Shell::FolderImportCategory(const ResourceFolderListing::File& file)
{
    if (file.resourceType == "ir")
    {
        return "cab";
    }

    if (!file.category.empty())
    {
        return file.category;
    }

    const auto parent = mi::FolderName(mi::ParentFolder(file.path));
    return parent.empty() ? std::string(Tr("common.folder")) : parent;
}

void Shell::AddFolderFileToLibrary(const ResourceFolderListing::File& file, const nlohmann::json* toneDetails,
                                   bool favourite, bool quiet)
{
    const auto name = mi::ListedName(file);
    const auto payload = BuildFolderImport(file, toneDetails, FolderImportCategory(file), mi::ParentFolder(file.path));
    mSession.Commands().SaveLocalLibraryResource(file.resourceType, file.path, name, payload.metadata, {}, -1,
                                                 payload.category, FolderFileTags(file, nullptr));

    if (favourite)
    {
        // Starred once its entry arrives (ResolvePendingResourceStars).
        mPendingResourceStars.insert(mi::ComparablePath(file.path));
    }

    if (!quiet)
    {
        ShowToast(favourite ? Tr("library.addedToYourLibraryAnd") : Tr("library.addedToLibrary"), name, false);
    }
}

void Shell::ResolvePendingResourceStars()
{
    for (auto it = mPendingResourceStars.begin(); it != mPendingResourceStars.end();)
    {
        std::string id;

        for (const char* type : {"nam", "ir"})
        {
            const auto list = mState.resources.find(type);

            if (list == mState.resources.end())
            {
                continue;
            }

            for (const auto& r : list->second)
            {
                if (!r.filePath.empty() && mi::ComparablePath(r.filePath) == *it)
                {
                    id = r.id;
                    break;
                }
            }
        }

        if (id.empty())
        {
            ++it;
            continue;
        }

        mSession.Commands().SetResourceFavorite(id, true);
        it = mPendingResourceStars.erase(it);
    }
}

void Shell::ConfirmDeleteLibraryEntries(std::vector<std::pair<std::string, std::string>> entries,
                                        const std::string& name, el::rect)
{
    if (entries.empty())
    {
        return;
    }

    const bool one = entries.size() == 1;
    const std::string what = one ? "\"" + name + "\"" : Tr("library.entries", {{"count", entries.size()}});
    // The engine leaves alone what a preset or a blend uses, and says how many it removed and
    // skipped (resourceCleanupResult, shown as it arrives).
    OpenConfirm(
        one ? Tr("library.deleteFromTheLibrary3") : Tr("library.deleteFromTheLibrary4", {{"count", entries.size()}}),
        Tr("library.deleteFromYourLibraryAnything", {{"what", what}}), Tr("common.delete"),
        [this, entries = std::move(entries)] { mSession.Commands().CleanupResourceLibrary("all", entries, true); });
}

void Shell::OpenResourceRowMenu(const RowSpec& spec, el::rect anchor)
{
    const auto* entry = spec.entry;
    const auto* file = spec.file;

    if (entry == nullptr && file == nullptr)
    {
        return;
    }

    auto target = std::make_shared<RowTarget>();
    target->type = spec.type;
    target->id = entry != nullptr ? entry->id : std::string();
    target->name = entry != nullptr ? (entry->name.empty() ? entry->id : entry->name) : mi::ListedName(*file);
    target->pick = spec.pick;
    target->onChanged = spec.onChanged;
    target->onAdd = spec.onAdd;
    // Makes its file a library entry: the list's own way where it has one, else the shell's.
    const auto add = [this, target](bool favourite) {
        if (!target->onAdd)
        {
            AddFolderFileToLibrary(*target->file, target->tone.get(), favourite);
            return;
        }

        if (favourite)
        {
            mPendingResourceStars.insert(mi::ComparablePath(target->file->path));
        }

        target->onAdd(favourite);
        ShowToast(favourite ? Tr("library.addedToYourLibraryAnd") : Tr("library.addedToLibrary"), target->name, false);
    };

    if (file != nullptr)
    {
        target->file = std::make_shared<ResourceFolderListing::File>(*file);
    }

    if (spec.toneDetails != nullptr && spec.toneDetails->is_object())
    {
        target->tone = std::make_shared<nlohmann::json>(*spec.toneDetails);
    }

    const bool builtIn = entry != nullptr && !lm::CanEdit({entry, spec.type});
    const bool offline = file != nullptr && file->indexStatus == "offline";
    const bool missing = file != nullptr ? file->indexStatus == "missing" : entry->fileMissing;
    const std::string path = file != nullptr ? file->path : entry->filePath;
    const auto changed = [target] {
        if (target->onChanged)
        {
            target->onChanged();
        }
    };
    // A menu's choice opens what comes next once the menu is gone.
    const auto later = [this](std::function<void()> run) {
        return [this, run = std::move(run), alive = std::weak_ptr<bool>(mAlive)] {
            mSession.View().post([run, alive] {
                if (alive.lock())
                {
                    run();
                }
            });
        };
    };

    std::vector<MenuItem> items;

    if (!builtIn && (entry != nullptr || !(offline || missing)))
    {
        items.push_back(
            {Tr("library.edit2"), false, false, later([this, target, anchor, changed] {
                 if (!target->id.empty())
                 {
                     EditLibraryResource(target->type, target->id, anchor);
                     return;
                 }

                 // A file not in the library: its name, category and tags are the index's.
                 const auto& f = *target->file;
                 const auto tags = FolderFileTags(f, nullptr);
                 OpenResourceEditor(
                     anchor, f.resourceType, target->name, f.category, !f.tags.empty() ? f.tags : tags,
                     [this, target, changed](std::string name, std::string category, std::vector<std::string> newTags) {
                         const auto& edited = *target->file;
                         mSession.Commands().UpdateLocalIndexEntry({
                             {"entryId", edited.indexEntryId},
                             {"filePath", edited.path},
                             {"resourceType", edited.resourceType},
                             {"name", name},
                             {"category", category},
                             {"tags", newTags},
                         });
                         ShowToast(Tr("common.saved"), name.empty() ? edited.name : name, false);
                         changed();
                     },
                     SuggestFolderFileTags(target->name, f.path, tags));
             })});
    }

    if (file != nullptr && entry == nullptr && !offline && !missing)
    {
        items.push_back({Tr("library.addToLibrary"), false, false, [add] { add(false); }});
    }

    if (!path.empty() && !offline && !missing)
    {
        items.push_back(
            {Tr("library.showInFolder"), false, false, [this, path] { mSession.Commands().RevealFileInFolder(path); }});
    }

    if (!path.empty())
    {
        items.push_back({Tr("library.copyPath"), false, false, [this, path] {
                             el::set_clipboard({{"text/plain", path}});
                             ShowToast(Tr("library.pathCopied"), path, false);
                         }});
    }

    if (entry != nullptr && file == nullptr && !builtIn)
    {
        items.push_back({Tr("common.delete3"), false, false, later([this, target, anchor] {
                             if (target->pick)
                             {
                                 // Over the dialog, which a confirm of its own would take the place of.
                                 ConfirmDeleteLibraryResource(target->type, target->id, anchor);
                             }
                             else
                             {
                                 ConfirmDeleteLibraryEntries({{target->type, target->id}}, target->name, anchor);
                             }
                         })});
    }

    // An index entry whose file is gone can be forgotten; one whose drive is merely away cannot.
    if (file != nullptr && file->indexStatus == "missing" && !file->indexEntryId.empty())
    {
        items.push_back({Tr("library.removeFromIndex"), false, false, later([this, target, anchor, changed] {
                             const auto remove = [this, target, changed] {
                                 mSession.Commands().RemoveLocalIndexEntry(target->file->indexEntryId);
                                 changed();
                             };
                             const std::string question = Tr("library.removeFromTheIndex", {{"name", target->name}});
                             const std::string detail = Tr("library.itsTagsAndItsTone3000");

                             if (target->pick)
                             {
                                 OpenDropdown(anchor,
                                              {{question, false, true, {}},
                                               {detail, false, false, {}, {}, {}, 0, {}, false, true},
                                               {Tr("common.remove"), false, false, remove},
                                               {Tr("common.cancel"), false, false, [] {}}},
                                              320.0f);
                             }
                             else
                             {
                                 OpenConfirm(Tr("library.removeFromIndex2"), question + " " + detail,
                                             Tr("common.remove"), remove);
                             }
                         })});
    }

    if (items.empty())
    {
        return;
    }

    OpenDropdown(anchor, std::move(items), 200.0f);
}

std::shared_ptr<ResourceRow> Shell::MakeResourceRow(const RowSpec& spec)
{
    const auto* entry = spec.entry;
    const auto* file = spec.file;
    auto target = std::make_shared<RowTarget>();
    target->type = spec.type;
    target->id = entry != nullptr ? entry->id : std::string();
    target->name = entry != nullptr ? (entry->name.empty() ? entry->id : entry->name)
                                    : (file != nullptr ? mi::ListedName(*file) : std::string());
    target->pick = spec.pick;
    target->onChanged = spec.onChanged;
    target->onAdd = spec.onAdd;
    // Makes its file a library entry: the list's own way where it has one, else the shell's.
    const auto add = [this, target](bool favourite) {
        if (!target->onAdd)
        {
            AddFolderFileToLibrary(*target->file, target->tone.get(), favourite);
            return;
        }

        if (favourite)
        {
            mPendingResourceStars.insert(mi::ComparablePath(target->file->path));
        }

        target->onAdd(favourite);
        ShowToast(favourite ? Tr("library.addedToYourLibraryAnd") : Tr("library.addedToLibrary"), target->name, false);
    };

    if (file != nullptr)
    {
        target->file = std::make_shared<ResourceFolderListing::File>(*file);
    }

    if (spec.toneDetails != nullptr && spec.toneDetails->is_object())
    {
        target->tone = std::make_shared<nlohmann::json>(*spec.toneDetails);
    }

    // Under its pack's header the pack's name is not said again.
    auto title = target->name;

    if (!spec.packTitle.empty())
    {
        title = NameWithinPack(title, LibraryPack{{}, spec.packTitle});
    }

    auto row = std::make_shared<ResourceRow>(mTheme, mIcons, title);
    auto facts = entry != nullptr ? mi::LibraryRowFacts({entry, spec.type})
                                  : (file != nullptr ? mi::FolderRowFacts(*file, nullptr) : mi::RowFacts{});

    if (ContainsIgnoreCase(title, facts.gear))
    {
        facts.gear.clear();
    }

    row->kind = facts.kind;
    row->creator = facts.creator;
    row->rest = facts.Rest();
    row->tags = facts.tags;

    if (spec.showFolder && file != nullptr)
    {
        if (const auto folder = mi::FolderName(mi::ParentFolder(file->path)); !folder.empty())
        {
            row->rest += (row->rest.empty() ? "" : " \xC2\xB7 ") + (Tr("library.in", {{"folderLabel", folder}}));
        }
    }

    row->picture = spec.picture;
    row->ticked = spec.pick ? std::function<bool()>() : spec.ticked;
    row->onTick = spec.pick ? std::function<void(bool)>() : spec.onTick;
    row->highlighted = spec.highlighted;
    row->selected = spec.selected;
    row->groupMember = spec.groupMember;

    const bool offline = file != nullptr && file->indexStatus == "offline";
    const bool missing = file != nullptr ? file->indexStatus == "missing" : (entry != nullptr && entry->fileMissing);
    const bool available = !offline && !missing;
    row->dimmed = !available;
    row->marked = [this, target] {
        return IsAuditioned(target->id, target->file ? target->file->path : std::string());
    };

    // ── State badges ──
    const int copies = file != nullptr ? file->duplicateCount : spec.copies;

    if (copies > 1)
    {
        ResourceRow::Badge badge{
            mi::CopiesLabel(copies),
            spec.onCopies ? ResourceRow::Badge::Tone::Link : ResourceRow::Badge::Tone::Quiet,
            {},
        };

        if (spec.onCopies)
        {
            const auto key = file != nullptr ? file->contentHash : mi::ContentKey(*entry);
            badge.onClick = [onCopies = spec.onCopies, key, name = target->name] { onCopies(key, name); };
        }

        row->badges.push_back(std::move(badge));
    }

    if (file != nullptr)
    {
        if (const auto state = mi::IndexStateLabel(*file); !state.empty())
        {
            row->badges.push_back({state, ResourceRow::Badge::Tone::Warn, {}});
        }
        else if (file->indexEntryId.empty() && file->contentHash.empty() && file->indexStatus.empty())
        {
            row->badges.push_back({Tr("library.notIndexed"),
                                   ResourceRow::Badge::Tone::Quiet,
                                   {},
                                   Tr("library.notIndexedYetRescanFolders")});
        }
    }
    else if (missing)
    {
        row->badges.push_back({Tr("library.notFound"), ResourceRow::Badge::Tone::Warn, {}});
    }

    bool inUse = spec.inChain;

    if (entry != nullptr)
    {
        const auto usage = mState.resourceUsage.find(spec.type + ":" + entry->id);
        inUse = inUse || entry->inUse || (usage != mState.resourceUsage.end() && usage->second.inUse);
    }

    if (inUse)
    {
        const bool clickable = !spec.pick && static_cast<bool>(spec.onInUse);
        row->badges.push_back({Tr("common.inUse2"),
                               clickable ? ResourceRow::Badge::Tone::Link : ResourceRow::Badge::Tone::Quiet,
                               clickable ? spec.onInUse : std::function<void()>(),
                               clickable ? Tr("library.inUseClickToSee") : std::string()});
    }

    // ── Actions: add (a folder file), then the same four everywhere ──
    if (file != nullptr)
    {
        if (entry != nullptr)
        {
            row->actions.push_back({"ui-check", {}, {}, {}, false, Tr("common.inLibrary")});
        }
        else if (available)
        {
            row->actions.push_back({"ui-plus", Tr("library.addToLibrary"), [add](el::rect) { add(false); }});
        }
    }

    ResourceRow::Action listen{
        "ui-play", spec.pick ? Tr("library.listenToItInThisSlot") : Tr("library.listenToItInThe"), {}};
    listen.enabled = available && spec.onListen != nullptr;
    listen.onClick = [onListen = spec.onListen](el::rect) {
        if (onListen)
        {
            onListen();
        }
    };
    row->actions.push_back(std::move(listen));

    const auto star = [this, target, add] {
        // The entry may have arrived since the row was made (a file just added).
        std::string id = target->id;
        const LibraryResource* entry = id.empty() ? nullptr : mState.FindLibraryResource(target->type, id);

        if (entry == nullptr && target->file)
        {
            if (const auto* now = mi::LibraryEntryOf(mState, *target->file))
            {
                entry = now;
                id = now->id;
            }
        }

        std::string idxId;

        if (target->file)
        {
            idxId = FolderFavoriteId(*target->file);
        }
        else if (entry != nullptr)
        {
            const auto hash = MetaText(entry->metadata, "contentHash");

            if (!hash.empty())
            {
                idxId = "idx:" + hash;
            }
        }

        const bool libFav = !id.empty() && IsResourceFavorite(mState, id);
        const bool idxFav = !idxId.empty() && IsResourceFavorite(mState, idxId);

        if (libFav || idxFav)
        {
            if (libFav)
            {
                mSession.Commands().SetResourceFavorite(id, false);
            }

            if (idxFav)
            {
                mSession.Commands().SetResourceFavorite(idxId, false);
            }

            if (target->file)
            {
                ShowToast(Tr("library.removedFromFavourites"), mi::ListedName(*target->file), false);
            }

            return;
        }

        if (!id.empty())
        {
            mSession.Commands().SetResourceFavorite(id, true);

            if (target->file)
            {
                ShowToast(Tr("library.addedToFavourites"), mi::ListedName(*target->file), false);
            }
        }
        else if (!idxId.empty())
        {
            mSession.Commands().SetResourceFavorite(idxId, true);

            if (target->file)
            {
                ShowToast(Tr("library.addedToFavourites"), mi::ListedName(*target->file), false);
            }
        }
        else if (target->file)
        {
            add(true);
        }
    };
    ResourceRow::Action favourite{"ui-heart", Tr("common.favourite"), [star](el::rect) { star(); }};
    favourite.lit = [this, target] {
        if (!target->id.empty())
        {
            if (const auto* entry = mState.FindLibraryResource(target->type, target->id))
            {
                if (IsLibraryResourceFavorite(mState, *entry))
                {
                    return true;
                }
            }
            else if (IsResourceFavorite(mState, target->id))
            {
                return true;
            }
        }

        if (target->file)
        {
            if (IsFolderFileFavorite(mState, *target->file, mi::LibraryEntryOf(mState, *target->file)))
            {
                return true;
            }

            return mPendingResourceStars.count(mi::ComparablePath(target->file->path)) > 0;
        }

        return false;
    };
    favourite.enabled = entry != nullptr || available;
    row->actions.push_back(std::move(favourite));
    row->onStar = star;

    ResourceRow::Action details{"ui-info", Tr("common.details"), [onDetails = spec.onDetails](el::rect) {
                                    if (onDetails)
                                    {
                                        onDetails();
                                    }
                                }};
    details.enabled = spec.onDetails != nullptr;
    row->actions.push_back(std::move(details));

    // The menu, from its button, a right click or the Menu key: the entry is looked up afresh.
    const auto menu = [this, target](el::rect anchor) {
        RowSpec now;
        now.type = target->type;
        now.entry = target->id.empty() ? nullptr : mState.FindLibraryResource(target->type, target->id);
        now.file = target->file.get();
        now.toneDetails = target->tone.get();
        now.pick = target->pick;
        now.onChanged = target->onChanged;
        now.onAdd = target->onAdd;

        if (now.entry == nullptr && now.file != nullptr)
        {
            now.entry = mi::LibraryEntryOf(mState, *now.file);
        }

        if (now.entry != nullptr || now.file != nullptr)
        {
            OpenResourceRowMenu(now, anchor);
        }
    };
    row->actions.push_back({"ui-more", Tr("common.more3"), menu});
    row->onMenu = menu;

    // ── Clicks and keys ──
    row->onClick = spec.onClick;
    row->onDouble = spec.pick ? spec.onConfirm : spec.onDetails;
    row->onActivate = spec.pick ? spec.onConfirm : (available ? spec.onListen : std::function<void()>());

    if (spec.onTag)
    {
        row->onTag = spec.onTag;
    }

    if (spec.onCreator && !facts.creator.empty())
    {
        row->onCreator = [onCreator = spec.onCreator, creator = facts.creator] { onCreator(creator); };
    }

    return row;
}
} // namespace nanoq::ui
