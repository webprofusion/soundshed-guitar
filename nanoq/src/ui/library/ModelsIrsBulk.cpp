// Tones > Models & IRs (ModelsIrsPage.h): the bar docked under the list while rows are ticked, the
// one tags dialog (pills and suggestions), and the tools the ⋯ menu opens: import, identify on
// Tone3000, remove unused and the tag manager.

#include "ui/library/ModelsIrsPage.h"

#include "uiclient/FeatureFlags.h"
#include "uiclient/ResourceIndex.h"
#include "util/PathEncoding.h"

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
std::string Plural(std::size_t count, const char* one, const char* many)
{
    return mi::Grouped(static_cast<std::int64_t>(count)) + " " + (count == 1 ? one : many);
}
} // namespace

std::vector<const ModelsIrsPage::Listed*> ModelsIrsPage::SelectedRows() const
{
    std::vector<const Listed*> rows;

    // In the order listed, and only what is listed.
    for (const auto& listed : mListed)
    {
        if (mSelected.count(listed.key) > 0)
        {
            rows.push_back(&listed);
        }
    }

    return rows;
}

// ── The bulk bar ──

Ptr ModelsIrsPage::BuildBulk()
{
    mBulkShown = !mSelected.empty();

    if (mSelected.empty())
    {
        return VGap(0); // an empty slot must not stretch
    }

    const auto& theme = s.mTheme;
    const auto selected = SelectedRows();
    const bool library = LibrarySource();
    std::size_t entries = 0, editable = 0, libEditable = 0, notAdded = 0, toIdentify = 0;
    bool allStarred = true;

    for (const auto* row : selected)
    {
        if (!row->id.empty())
        {
            ++entries;
            const auto* entry = s.mState.FindLibraryResource(row->type, row->id);
            const bool canEdit = entry != nullptr && lm::CanEdit({entry, row->type});
            editable += canEdit ? 1 : 0;
            libEditable += (!row->file && canEdit) ? 1 : 0;
            allStarred = allStarred && IsResourceFavorite(s.mState, row->id);
        }
        else if (row->file && row->available)
        {
            ++notAdded;
            allStarred = false;
        }

        if (row->file && row->available && s.mSession.FolderLookup().NeedsLookup(*row->file))
        {
            ++toIdentify;
        }
    }

    std::vector<Ptr> row;
    auto count =
        std::make_shared<Text>(theme, Plural(selected.size(), "selected", "selected"), 11.5f, Weight::SemiBold);
    count->Fixed(true);
    row.push_back(Middle(count));
    const auto action = [this, &row](const std::string& label, std::function<void()> run, const std::string& tip = {}) {
        auto button = std::make_shared<Button>(s.mTheme, label, std::move(run), Button::Style::Flat);
        button->TextSize(11.5f).FaceHeight(24.0f);

        if (!tip.empty())
        {
            button->Tooltip(tip);
        }

        row.push_back(HGap(4));
        row.push_back(Middle(button));
        return button;
    };

    if (selected.size() < mListed.size())
    {
        action("Select all " + mi::Grouped(static_cast<std::int64_t>(mListed.size())), [this] {
            for (const auto& listed : mListed)
            {
                mSelected.insert(listed.key);
            }

            Refresh(kBulk);
            s.mSession.View().refresh();
        });
    }

    if (editable + notAdded > 0 ||
        std::any_of(selected.begin(), selected.end(), [](const Listed* r) { return static_cast<bool>(r->file); }))
    {
        action("Tags\xE2\x80\xA6", [this] {
            std::vector<std::string> keys;

            for (const auto* listed : SelectedRows())
            {
                keys.push_back(listed->key);
            }

            OpenTagsDialog(std::move(keys));
        });
    }

    if ((library || AllSource()) && libEditable > 0)
    {
        action("Set category\xE2\x80\xA6", [this] { SetCategoryOfSelection(); });
    }

    if (entries + notAdded > 0)
    {
        action(
            allStarred ? "\xE2\x98\x85 Unfavourite" : "\xE2\x98\x85 Favourite", [this] { FavouriteSelection(); },
            notAdded > 0 ? "Files not in your library yet are added to it" : std::string());
    }

    if (notAdded > 0)
    {
        action("Add to library (" + mi::Grouped(static_cast<std::int64_t>(notAdded)) + ")",
               [this] { AddSelectionToLibrary(); });
    }

    if (toIdentify > 0 && IsFeatureEnabled(s.mState, Feature::Tone3000))
    {
        const auto batch = std::min<std::size_t>(toIdentify, FolderToneLookup::kBatch);
        auto identify = action(
            toIdentify > batch ? "Identify on Tone3000 (" + std::to_string(batch) + " of " +
                                     mi::Grouped(static_cast<std::int64_t>(toIdentify)) + ")"
                               : "Identify on Tone3000 (" + std::to_string(batch) + ")",
            [this] {
                std::vector<File> files;

                for (const auto* listed : SelectedRows())
                {
                    if (listed->file && listed->available)
                    {
                        files.push_back(*listed->file);
                    }
                }

                IdentifyOnTone3000(std::move(files));
            },
            "Find the Tone3000 models these files are, by their content");
        identify->Enabled(!s.mSession.FolderLookup().Running());
    }

    if ((library || AllSource()) && libEditable > 0)
    {
        action("Delete\xE2\x80\xA6", [this] { DeleteSelection(); });
    }

    row.push_back(Stretch());
    action("Clear", [this] {
        mSelected.clear();
        mAnchor.clear();
        Refresh(kBulk);
        s.mSession.View().refresh();
    });

    // Docked under the list, part of the layout: it neither floats over rows nor moves them.
    return Pad(0, 6, 0, 0,
               Over(PadXY(12, 0, FixedHeight(36, HScroll(Row(row)))),
                    el::share(Surface(theme.Elevated(), theme.Accent().opacity(0.45f), 8.0f))));
}

void ModelsIrsPage::SetCategoryOfSelection()
{
    std::vector<std::pair<std::string, std::string>> entries;
    bool anyIr = false;

    for (const auto* row : SelectedRows())
    {
        const auto* entry =
            (!row->file && !row->id.empty()) ? s.mState.FindLibraryResource(row->type, row->id) : nullptr;

        if (entry != nullptr && lm::CanEdit({entry, row->type}))
        {
            entries.emplace_back(row->type, row->id);
            anyIr = anyIr || row->type == "ir";
        }
    }

    if (entries.empty())
    {
        return;
    }

    Shell::PromptOptions options;
    options.placeholder = anyIr ? "cab or reverb (for IRs)" : "Category";
    s.PostPrompt("Set category for " + Plural(entries.size(), "entry", "entries"), "", "Apply", options,
                 [this, entries](const std::string& entered) {
                     const auto first = entered.find_first_not_of(" \t\r\n");

                     if (first == std::string::npos)
                     {
                         return;
                     }

                     const auto category = entered.substr(first, entered.find_last_not_of(" \t\r\n") - first + 1);
                     auto updates = nlohmann::json::array();

                     for (const auto& [type, id] : entries)
                     {
                         updates.push_back({{"resourceType", type}, {"resourceId", id}, {"category", category}});
                     }

                     s.mSession.Commands().BatchUpdateLibraryResources(
                         {{"updates", std::move(updates)}, {"syncLocalIndex", true}});
                     s.ShowToast("Category set", Plural(entries.size(), "entry", "entries"), false);
                 });
}

void ModelsIrsPage::FavouriteSelection()
{
    const auto selected = SelectedRows();
    bool allStarred = true;

    for (const auto* row : selected)
    {
        allStarred = allStarred && !row->id.empty() && IsResourceFavorite(s.mState, row->id);
    }

    std::size_t added = 0;

    for (const auto* row : selected)
    {
        if (!row->id.empty())
        {
            if (IsResourceFavorite(s.mState, row->id) == allStarred)
            {
                s.mSession.Commands().SetResourceFavorite(row->id, !allStarred);
            }
        }
        else if (row->file && row->available)
        {
            // Starred once its entry arrives.
            s.AddFolderFileToLibrary(*row->file, s.mSession.FolderLookup().DetailsFor(*row->file), true, true);
            ++added;
        }
    }

    if (added > 0)
    {
        s.ShowToast("Added to your library and favourites", Plural(added, "file", "files"), false);
    }
}

void ModelsIrsPage::AddSelectionToLibrary()
{
    std::size_t added = 0;

    for (const auto* row : SelectedRows())
    {
        if (row->id.empty() && row->file && row->available)
        {
            s.AddFolderFileToLibrary(*row->file, s.mSession.FolderLookup().DetailsFor(*row->file), false, true);
            ++added;
        }
    }

    if (added > 0)
    {
        s.ShowToast("Added to library", Plural(added, "file", "files"), false);
    }
}

void ModelsIrsPage::DeleteSelection()
{
    std::vector<std::pair<std::string, std::string>> entries;
    std::string name;

    for (const auto* row : SelectedRows())
    {
        const auto* entry =
            (!row->file && !row->id.empty()) ? s.mState.FindLibraryResource(row->type, row->id) : nullptr;

        if (entry != nullptr && lm::CanEdit({entry, row->type}))
        {
            entries.emplace_back(row->type, row->id);
            name = entry->name.empty() ? entry->id : entry->name;
        }
    }

    // Asks first, with the count; what the engine removed and skipped is shown when it answers.
    s.ConfirmDeleteLibraryEntries(std::move(entries), name, {});
}

void ModelsIrsPage::RemoveUnused(el::rect)
{
    const auto stats = lm::CleanupStats(s.mState, "all");

    if (stats.count == 0)
    {
        s.ShowToast("Nothing to remove", "Everything the app stores is in use.", false);
        return;
    }

    s.OpenConfirm("Remove unused",
                  "Remove the " + Plural(stats.count, "model or IR", "models and IRs") + " (" +
                      FormatBytes(static_cast<std::int64_t>(stats.bytes)) +
                      ") that no preset or blend uses? Only what the app stores itself is removed: files in your own "
                      "folders are not touched.",
                  "Remove",
                  [this] { lm::RemoveUnused(s.mSession.Commands(), "all", lm::CleanupCandidates(s.mState, "all")); });
}

// ── Tags ──

void ModelsIrsPage::ApplyTags(const std::vector<std::string>& keys, const std::vector<std::string>& add,
                              const std::vector<std::string>& remove)
{
    if (add.empty() && remove.empty())
    {
        return;
    }

    auto libraryAdd = nlohmann::json::array(), libraryRemove = nlohmann::json::array();
    auto indexAdd = nlohmann::json::array(), indexRemove = nlohmann::json::array();
    std::size_t changed = 0;

    for (const auto& key : keys)
    {
        const auto* row = Find(key);

        if (row == nullptr)
        {
            continue; // no longer listed: not acted on
        }

        const auto* entry = row->id.empty() ? nullptr : s.mState.FindLibraryResource(row->type, row->id);

        if (entry != nullptr && !lm::CanEdit({entry, row->type}))
        {
            continue;
        }

        // A tag is taken off as the item spells it, whatever its capitals.
        const auto carried = entry != nullptr
                                 ? ResourceTags(*entry)
                                 : (row->file ? FolderFileTags(*row->file, nullptr) : std::vector<std::string>());
        std::vector<std::string> spelled;

        for (const auto& tag : carried)
        {
            if (mi::HasTag(remove, tag))
            {
                spelled.push_back(tag);
            }
        }

        if (entry != nullptr)
        {
            if (!add.empty())
            {
                libraryAdd.push_back({{"resourceType", row->type}, {"resourceId", row->id}, {"addTags", add}});
            }

            if (!spelled.empty())
            {
                libraryRemove.push_back(
                    {{"resourceType", row->type}, {"resourceId", row->id}, {"removeTags", spelled}});
            }
        }
        else if (row->file)
        {
            const nlohmann::json base = {{"entryId", row->file->indexEntryId},
                                         {"filePath", row->file->path},
                                         {"resourceType", row->file->resourceType}};

            if (!add.empty())
            {
                auto update = base;
                update["addTags"] = add;
                indexAdd.push_back(std::move(update));
            }

            if (!spelled.empty())
            {
                auto update = base;
                update["removeTags"] = spelled;
                indexRemove.push_back(std::move(update));
            }
        }

        ++changed;
    }

    auto& commands = s.mSession.Commands();

    for (auto* updates : {&libraryRemove, &libraryAdd})
    {
        if (!updates->empty())
        {
            commands.BatchUpdateLibraryResources({{"updates", *updates}, {"syncLocalIndex", true}});
        }
    }

    for (auto* updates : {&indexRemove, &indexAdd})
    {
        if (!updates->empty())
        {
            commands.BatchUpdateLocalIndexEntries({{"updates", *updates}, {"syncResourceLibrary", true}});
        }
    }

    if (changed > 0)
    {
        s.ShowToast("Tags updated", Plural(changed, "item", "items"), false);
    }

    // What a folder or the index lists carries the tags: asked for again.
    if (!LibrarySource())
    {
        EnsureData(true);
    }
}

void ModelsIrsPage::OpenTagsDialog(std::vector<std::string> keys)
{
    struct Dialog
    {
        std::vector<std::string> keys;
        std::vector<std::vector<std::string>> carried; // each item's tags, as the dialog opened
        std::vector<std::string> add, remove;          // what Apply will do
        SlotPtr pills = MakeSlot();
        std::shared_ptr<el::basic_input_box> box;
        std::function<void()> fill;
    };

    auto dialog = std::make_shared<Dialog>();
    std::vector<lm::TagSuggestionSubject> subjects;
    std::string onlyName;
    std::size_t builtIn = 0;

    for (const auto& key : keys)
    {
        const auto* row = Find(key);

        if (row == nullptr)
        {
            continue;
        }

        const auto* entry = row->id.empty() ? nullptr : s.mState.FindLibraryResource(row->type, row->id);

        if (entry != nullptr)
        {
            if (!lm::CanEdit({entry, row->type}))
            {
                ++builtIn;
                continue;
            }

            dialog->carried.push_back(ResourceTags(*entry));
            subjects.push_back(lm::TagSubjectFor({entry, row->type}));
            onlyName = entry->name.empty() ? entry->id : entry->name;
        }
        else if (row->file)
        {
            lm::TagSuggestionSubject subject;
            subject.name = mi::ListedName(*row->file);
            subject.folder = mi::FolderName(mi::ParentFolder(row->file->path));
            subject.tags = FolderFileTags(*row->file, nullptr);
            dialog->carried.push_back(subject.tags);
            onlyName = subject.name;
            subjects.push_back(std::move(subject));
        }
        else
        {
            continue;
        }

        dialog->keys.push_back(key);
    }

    if (dialog->keys.empty())
    {
        s.ShowToast("Built-in", "Built-in models and IRs cannot be tagged.", false);
        return;
    }

    const float width = 460.0f, inner = width - 40.0f;
    const std::size_t total = dialog->keys.size();
    std::weak_ptr<Dialog> weak = dialog;
    // A change made from inside the pills is drawn once the click has returned.
    const auto change = [this, weak](std::function<void(Dialog&)> edit) {
        s.mSession.View().post([this, weak, edit = std::move(edit), alive = std::weak_ptr<bool>(s.mAlive)] {
            const auto d = weak.lock();

            if (!alive.lock() || !d)
            {
                return;
            }

            edit(*d);
            d->fill();
            s.mSession.View().layout();
            s.mSession.View().refresh();
        });
    };
    const auto addTags = [](Dialog& d, const std::vector<std::string>& tags) {
        for (const auto& tag : tags)
        {
            std::erase_if(d.remove, [&tag](const std::string& t) { return mi::SameTag(t, tag); });
            const bool onAll = std::all_of(d.carried.begin(), d.carried.end(),
                                           [&tag](const auto& carried) { return mi::HasTag(carried, tag); });

            if (!onAll && !mi::HasTag(d.add, tag))
            {
                d.add.push_back(tag);
            }
        }
    };
    dialog->fill = [this, weak, change, addTags, inner, total] {
        const auto d = weak.lock();

        if (!d)
        {
            return;
        }

        struct Shown
        {
            std::string tag;
            int count;
            bool partial;
        };

        std::vector<Shown> shown;

        for (const auto& tag : mi::SelectionTags(d->carried))
        {
            if (!mi::HasTag(d->remove, tag.tag))
            {
                shown.push_back({tag.tag, tag.count, !tag.onAll && !mi::HasTag(d->add, tag.tag)});
            }
        }

        for (const auto& tag : d->add)
        {
            const bool there =
                std::any_of(shown.begin(), shown.end(), [&tag](const Shown& one) { return mi::SameTag(one.tag, tag); });

            if (!there)
            {
                shown.push_back({tag, static_cast<int>(total), false});
            }
        }

        std::sort(shown.begin(), shown.end(), [](const Shown& a, const Shown& b) {
            const auto la = Lower(a.tag);
            const auto lb = Lower(b.tag);
            return la != lb ? la < lb : a.tag < b.tag;
        });

        // The pills flow onto as many lines as they need.
        std::vector<Ptr> lines, line;
        float used = 0.0f;
        const auto wrap = [&lines, &line, &used] {
            if (!line.empty())
            {
                line.push_back(Stretch());
                lines.push_back(Row(line));
                lines.push_back(VGap(6));
                line.clear();
                used = 0.0f;
            }
        };

        for (const auto& one : shown)
        {
            auto pill = std::make_shared<TagPill>(s.mTheme, s.mIcons, one.tag, one.partial);
            pill->partialTooltip =
                "On " + std::to_string(one.count) + " of " + std::to_string(total) + ". Click to put it on all.";
            pill->onRemove = [change, tag = one.tag] {
                change([tag](Dialog& d) {
                    std::erase_if(d.add, [&tag](const std::string& t) { return mi::SameTag(t, tag); });

                    if (!mi::HasTag(d.remove, tag))
                    {
                        d.remove.push_back(tag);
                    }
                });
            };

            if (one.partial)
            {
                pill->onClick = [change, addTags, tag = one.tag] {
                    change([addTags, tag](Dialog& d) { addTags(d, {tag}); });
                };
            }

            const float w = pill->Width();

            if (used > 0.0f && used + w > inner)
            {
                wrap();
            }

            line.push_back(pill);
            line.push_back(HGap(6));
            used += w + 6.0f;
        }

        wrap();

        if (lines.empty())
        {
            auto none = std::make_shared<Text>(s.mTheme, "No tags yet.", 11.5f);
            none->Colour(s.mTheme.TextMuted());
            lines.push_back(none);
        }

        Fill(*d->pills, VScroll(Col(lines)));
    };
    dialog->fill();

    auto [element, box] = el::input_box("Add a tag\xE2\x80\xA6", Font(Weight::Regular), 1.0f);
    dialog->box = box;
    const auto addTyped = [change, addTags, weak] {
        const auto d = weak.lock();

        if (!d)
        {
            return;
        }

        const auto tags = mi::ParseTagList(d->box->get_utf8());

        if (tags.empty())
        {
            return;
        }

        d->box->set_text("");
        change([addTags, tags](Dialog& into) { addTags(into, tags); });
    };
    box->on_enter = [addTyped](std::string_view) {
        addTyped();
        return true;
    };
    auto field = Over(PadXY(10, 0, Middle(el::share(std::move(element)))),
                      el::share(Surface(s.mTheme.Input(), s.mTheme.Border(), 6.0f)));
    auto addButton = std::make_shared<Button>(s.mTheme, "Add", addTyped, Button::Style::Plain);
    addButton->TextSize(11.5f);

    std::vector<Ptr> column;
    const auto label = [this](const std::string& text) {
        auto line = std::make_shared<Text>(s.mTheme, text, 10.5f, Weight::SemiBold);
        line->Colour(s.mTheme.TextSecondary());
        return Ptr(FixedHeight(18, line));
    };
    column.push_back(label(total == 1 ? "Its tags" : "On the selection"));
    column.push_back(VGap(4));
    column.push_back(FixedHeight(96, dialog->pills));
    column.push_back(VGap(10));
    column.push_back(label("Add"));
    column.push_back(VGap(4));
    column.push_back(FixedHeight(32, Row({Stretch(field, 1.0), HGap(8), Middle(addButton)})));
    float height = 18.0f + 4.0f + 96.0f + 10.0f + 18.0f + 4.0f + 32.0f;

    // What these could carry and do not: a click adds one.
    auto suggestions = subjects.size() == 1 && total == 1 && Find(dialog->keys.front()) != nullptr &&
                               !Find(dialog->keys.front())->id.empty()
                           ? lm::SuggestTagsForItem(s.mState,
                                                    {s.mState.FindLibraryResource(Find(dialog->keys.front())->type,
                                                                                  Find(dialog->keys.front())->id),
                                                     Find(dialog->keys.front())->type},
                                                    subjects.front().name, subjects.front().tags)
                           : lm::SuggestTagsForMany(subjects, lm::KnownTags(s.mState));

    if (!suggestions.empty())
    {
        auto suggested = MakeSuggestedTags(
            s.mTheme, s.mSession.View(), std::move(suggestions), inner, s.mTheme.TextSecondary(),
            [change, addTags](const std::string& tag) { change([addTags, tag](Dialog& d) { addTags(d, {tag}); }); });
        column.push_back(VGap(6));
        column.push_back(FixedHeight(suggested.height, suggested.slot));
        height += 6.0f + suggested.height;
    }

    if (builtIn > 0)
    {
        auto left = std::make_shared<Text>(
            s.mTheme,
            Plural(builtIn, "built-in entry is", "built-in entries are") + " left out: they cannot be tagged.", 10.5f);
        left->Colour(s.mTheme.TextMuted());
        column.push_back(VGap(6));
        column.push_back(FixedHeight(16, left));
        height += 22.0f;
    }

    auto apply = s.DialogButton(
        "Apply",
        [this, dialog] {
            // What was typed and not added yet is added too.
            auto add = dialog->add;
            auto remove = dialog->remove;

            for (const auto& tag : mi::ParseTagList(dialog->box->get_utf8()))
            {
                std::erase_if(remove, [&tag](const std::string& r) { return mi::SameTag(r, tag); });

                if (!mi::HasTag(add, tag))
                {
                    add.push_back(tag);
                }
            }

            const auto keys = dialog->keys;
            s.CloseOverlay();
            ApplyTags(keys, add, remove);
        },
        true);
    auto cancel = s.DialogButton("Cancel", [this] { s.CloseOverlay(); }, false);
    DialogParts parts;
    parts.title = total == 1 ? "Tags: " + onlyName : "Tags for " + Plural(total, "item", "items");
    parts.body = Col(column);
    parts.actions = {cancel, apply};
    parts.width = width;
    parts.height = height + 36.0f + 110.0f; // the body's padding, the header and the footer
    s.ShowDialog(std::move(parts));
}

void ModelsIrsPage::OpenTagManager()
{
    Shell::TagManagerAdapter adapter;
    adapter.title = "Manage tags";
    adapter.subtitle = "The tags across your library and folders";
    adapter.getTagCounts = [this] { return TagCounts(); };
    adapter.isFilterActive = [this](const std::string& tag) { return mi::HasTag(mFilter.tags, tag); };
    adapter.isBuiltInTag = [this](const std::string& tag) { return lm::IsBuiltInTag(mi::LibraryItems(s.mState), tag); };
    adapter.onToggleFilter = [this](const std::string& tag) {
        mFilter.tags = mi::ToggledTag(mFilter.tags, tag);
        ViewChanged();
    };
    adapter.onClearFilters = [this] {
        mFilter.tags.clear();
        ViewChanged();
    };
    // A tag is the same tag in the library and on the files: both are told.
    adapter.onRenameTag = [this](const std::string& from, const std::string& to) {
        const nlohmann::json rename = {{"from", from}, {"to", to}};
        s.mSession.Commands().BatchUpdateLibraryResources({{"renameTag", rename}, {"syncLocalIndex", true}});
        s.mSession.Commands().BatchUpdateLocalIndexEntries({{"renameTag", rename}, {"syncResourceLibrary", true}});

        if (mi::HasTag(mFilter.tags, from))
        {
            mFilter.tags = mi::ToggledTag(mFilter.tags, from);
            mFilter.tags = mi::HasTag(mFilter.tags, to) ? mFilter.tags : mi::ToggledTag(mFilter.tags, to);
        }

        s.ShowToast("Tag renamed", "\"" + from + "\" is now \"" + to + "\".", false);
        EnsureData(true);
        ViewChanged();
    };
    adapter.onDeleteTag = [this](const std::string& tag) {
        s.mSession.Commands().BatchUpdateLibraryResources({{"deleteTag", tag}, {"syncLocalIndex", true}});
        s.mSession.Commands().BatchUpdateLocalIndexEntries({{"deleteTag", tag}, {"syncResourceLibrary", true}});

        if (mi::HasTag(mFilter.tags, tag))
        {
            mFilter.tags = mi::ToggledTag(mFilter.tags, tag);
        }

        s.ShowToast("Tag deleted", "\"" + tag + "\" was taken off everything that carried it.", false);
        EnsureData(true);
        ViewChanged();
    };
    s.OpenTagManagerDialog(std::move(adapter));
}

// ── Tools ──

void ModelsIrsPage::ImportFiles()
{
    FileDialogRequest request;
    request.type = guitarfx::BrowseFileType::Any;
    request.title = "Import a model (.nam) or an IR (.wav)";
    request.done = [this, alive = std::weak_ptr<bool>(s.mAlive)](const guitarfx::BrowseFileResult& result) {
        if (!alive.lock() || !result.success)
        {
            return;
        }

        const auto path = guitarfx::util::PathToUtf8(result.path);
        auto extension = guitarfx::util::PathToUtf8(result.path.extension());
        std::transform(extension.begin(), extension.end(), extension.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        const std::string type = extension == ".nam" ? "nam" : (extension == ".wav" ? "ir" : "");

        if (type.empty())
        {
            s.ShowToast("Not a model or an IR", "Choose a .nam model or a .wav impulse response.", true);
            return;
        }

        // An IR is filed as a cab, which is what lets a cab slot offer it; a model's category is
        // left for its owner to give.
        const auto name = guitarfx::util::PathToUtf8(result.path.stem());
        s.mSession.Commands().SaveLocalLibraryResource(type, path, name, {{"provider", "local"}}, {}, -1,
                                                       type == "ir" ? std::string("cab") : std::string(), {});
        s.ShowToast("Added to library", name, false);
    };
    s.OpenFilePicker(std::move(request));
}

std::vector<ModelsIrsPage::File> ModelsIrsPage::FilesToIdentify() const
{
    std::vector<File> files;
    const auto& lookup = s.mSession.FolderLookup();

    // The files of the list as it stands, in its order.
    for (const auto& listed : mListed)
    {
        if (listed.file && listed.available && lookup.NeedsLookup(*listed.file))
        {
            files.push_back(*listed.file);
        }
    }

    return files;
}

void ModelsIrsPage::IdentifyOnTone3000(std::vector<File> files)
{
    auto& lookup = s.mSession.FolderLookup();

    if (files.empty() || lookup.Running())
    {
        return;
    }

    const auto alive = std::weak_ptr<bool>(s.mAlive);
    lookup.Start(
        files,
        [this, alive] {
            if (alive.lock())
            {
                Refresh(kList);
            }
        },
        [this, alive](const FolderToneLookup::Summary& summary) {
            if (!alive.lock())
            {
                return;
            }

            if (!summary.error.empty())
            {
                s.ShowToast("Could not identify them", summary.error, true);
            }
            else if (summary.looked > 0)
            {
                s.ShowToast(summary.found > 0 ? "Identified " + std::to_string(summary.found) + " of " +
                                                    std::to_string(summary.looked)
                                              : "None of " + std::to_string(summary.looked) + " is on Tone3000",
                            summary.remaining > 0
                                ? mi::Grouped(static_cast<std::int64_t>(summary.remaining)) + " still to look up."
                                : std::string(),
                            false);
            }

            Refresh(kList | kBulk);
        });
    Refresh(kBulk);
}
} // namespace nanoq::ui
