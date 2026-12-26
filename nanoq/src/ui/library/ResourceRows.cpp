// The one row a model or an IR is listed as (ResourceRow.h), filled in for the Models & IRs page
// and for a slot's resource dialog, and what its actions and its menu do: listen, favourite,
// details, and the menu's Edit, Add to library, Show in folder, Copy path, Delete and Remove from
// index. uiclient/ModelsIrs.h holds what a row says.

#include "ui/library/ModelsIrsWidgets.h"
#include "ui/library/ResourceRow.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <cctype>
#include <memory>
#include <string_view>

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

std::string TrimmedText(std::string_view text)
{
    const auto first = text.find_first_not_of(" \t");
    return first == std::string_view::npos ? std::string()
                                           : std::string(text.substr(first, text.find_last_not_of(" \t") - first + 1));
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
    std::function<void()> onDetails;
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

Ptr Shell::TagFilterButton(TagFilter filter)
{
    const int on = static_cast<int>(filter.chosen().size());
    return ToolSelect(
        Tr("common.tags"), on > 0,
        [this, filter = std::move(filter)](el::rect anchor) { OpenTagFilter(anchor, filter); }, on,
        Tr("library.filterByTag"));
}

void Shell::OpenTagFilter(el::rect anchor, TagFilter filter)
{
    struct Panel
    {
        TagFilter filter;
        std::string query;
        SlotPtr list = MakeSlot();
        std::weak_ptr<el::port_base> scroll;
        std::vector<std::pair<std::string, int>> tags;

        [[nodiscard]] bool Same(const std::string& a, const std::string& b) const
        {
            return filter.exact ? a == b : mi::SameTag(a, b);
        }

        [[nodiscard]] std::vector<std::pair<std::string, int>> Offered() const
        {
            auto offered = filter.tags();

            for (const auto& tag : filter.chosen())
            {
                if (std::none_of(offered.begin(), offered.end(),
                                 [&](const auto& entry) { return Same(entry.first, tag); }))
                {
                    offered.emplace_back(tag, 0);
                }
            }

            std::stable_sort(offered.begin(), offered.end(),
                             [](const auto& a, const auto& b) { return CompareNamesNaturally(a.first, b.first) < 0; });
            return offered;
        }
    };

    auto panel = std::make_shared<Panel>();
    panel->filter = std::move(filter);
    panel->tags = panel->Offered();
    // The rows hold the panel weakly, as it holds them; the search box keeps it.
    auto fill = std::make_shared<std::function<void()>>();
    *fill = [this, weak = std::weak_ptr<Panel>(panel), again = std::weak_ptr<std::function<void()>>(fill)] {
        const auto panel = weak.lock();

        if (!panel)
        {
            return;
        }

        std::vector<Ptr> rows;

        for (const auto& [tag, count] : panel->tags)
        {
            if (!panel->query.empty() && !ContainsIgnoreCase(tag, panel->query))
            {
                continue;
            }

            auto row = std::make_shared<TagPickRow>(mTheme, mIcons, tag, count);
            row->on = [weak, tag = tag] {
                const auto panel = weak.lock();
                const auto chosen = panel ? panel->filter.chosen() : std::vector<std::string>();
                return std::any_of(chosen.begin(), chosen.end(),
                                   [&](const std::string& on) { return panel->Same(on, tag); });
            };
            row->onClick = [this, weak, again, tag = tag] {
                if (const auto panel = weak.lock())
                {
                    panel->filter.toggle(tag);
                }

                // What is offered can change with what is on. Once the click is done, as it replaces the row.
                mSession.View().post([this, weak, again, alive = std::weak_ptr<bool>(mAlive)] {
                    const auto panel = weak.lock();
                    const auto refill = again.lock();

                    if (!alive.lock() || !panel || !refill)
                    {
                        return;
                    }

                    if (auto offered = panel->Offered(); offered != panel->tags)
                    {
                        panel->tags = std::move(offered);
                        (*refill)();
                        mSession.View().layout();
                    }

                    mSession.View().refresh();
                });
            };
            rows.push_back(row);
        }

        if (rows.empty())
        {
            auto none = std::make_shared<Text>(
                mTheme, panel->tags.empty() ? Tr("library.noTagsYet") : Tr("library.noTagMatches"), 11.5f);
            none->Colour(mTheme.TextMuted());
            rows.push_back(Pad(10, 8, 10, 8, none));
        }

        Fill(*panel->list, KeptVScroll(Col(std::move(rows)), panel->scroll));
    };
    (*fill)();

    auto [element, box] = el::input_box(Tr("library.findATag"), Font(Weight::Regular), 1.0f);
    box->on_text = [this, panel, fill](std::string_view typed) {
        panel->query = TrimmedText(typed);
        panel->scroll.reset();
        (*fill)();
        mSession.View().layout();
        mSession.View().refresh();
    };
    auto search = Over(PadXY(10, 0, Middle(el::share(std::move(element)))),
                       el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));
    const float rowHeight = metrics::Hit(28.0f, 40.0f);
    const auto rows = std::max({std::size_t{1}, panel->tags.size(), panel->filter.rows});
    const float listHeight = std::clamp(static_cast<float>(rows) * rowHeight, rowHeight, 260.0f);
    std::vector<Ptr> body{FixedHeight(30, search), VGap(6), FixedHeight(listHeight, panel->list)};
    float height = 8.0f + 30.0f + 6.0f + listHeight + 8.0f;

    if (panel->filter.manage)
    {
        auto manage = std::make_shared<Button>(
            mTheme, Tr("common.manageTags"),
            [this, run = panel->filter.manage] {
                CloseDropdown();
                mSession.View().post([run, alive = std::weak_ptr<bool>(mAlive)] {
                    if (alive.lock())
                    {
                        run();
                    }
                });
            },
            Button::Style::Flat);
        manage->TextSize(11.5f);
        body.push_back(VGap(4));
        body.push_back(FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())));
        body.push_back(VGap(4));
        body.push_back(FixedHeight(28, Row({manage, Stretch()})));
        height += 4.0f + 1.0f + 4.0f + 28.0f;
    }

    CloseDropdown();
    mDropdown = KeyLayer(
        PlacePanel(Pad(8, 8, 8, 8, Col(std::move(body))), anchor, 250.0f, height, false, [this] { CloseDropdown(); }));
    mSession.View().add(mDropdown);
}

Ptr Shell::TagFilterChips(const std::vector<std::string>& chosen, std::function<void(const std::string&)> toggle,
                          std::function<void()> clear)
{
    std::vector<Ptr> chips;

    for (const auto& tag : chosen)
    {
        auto chip = std::make_shared<FilterChip>(mTheme, mIcons, tag, true);
        chip->onClick = [toggle, tag] { toggle(tag); };
        chips.push_back(Middle(chip));
        chips.push_back(HGap(6));
    }

    if (clear)
    {
        auto all = std::make_shared<FilterChip>(mTheme, mIcons, Tr("common.clearAll"), false);
        all->onClick = std::move(clear);
        chips.push_back(Middle(all));
    }

    chips.push_back(Stretch());
    return Row(std::move(chips));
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
    target->onDetails = spec.onDetails;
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

    if (target->onDetails)
    {
        items.push_back({Tr("common.details"), false, false, later(target->onDetails)});
    }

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
        items.push_back({Tr("common.delete3"), false, false, later([this, target] {
                             ConfirmDeleteLibraryEntries({{target->type, target->id}}, target->pick);
                         })});
    }

    // An index entry whose file is gone can be forgotten; one whose drive is merely away cannot.
    if (file != nullptr && file->indexStatus == "missing" && !file->indexEntryId.empty())
    {
        items.push_back({Tr("library.removeFromIndex"), false, false, later([this, target, changed] {
                             const auto remove = [this, target, changed] {
                                 mSession.Commands().RemoveLocalIndexEntry(target->file->indexEntryId);
                                 changed();
                             };
                             OpenConfirm(Tr("library.removeFromIndex2"),
                                         Tr("library.removeFromTheIndex", {{"name", target->name}}) + " " +
                                             Tr("library.itsTagsAndItsTone3000"),
                                         Tr("common.remove"), remove, Tr("common.cancel"), {}, target->pick);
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
    target->onDetails = spec.onDetails;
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
    row->fullName = title != target->name ? target->name : std::string();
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

    // ── Actions: add (a folder file), then the same three everywhere ──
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
        now.onDetails = target->onDetails;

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
