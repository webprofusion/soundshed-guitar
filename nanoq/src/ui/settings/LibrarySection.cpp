// Settings > Library, as the web UI's settings-library.html and settings/libraryView.ts: the
// Resource Library manager. Every model and IR in the library, filtered by a search, type and
// creator (and, under More filters, source, view and category), one per row or grouped by the
// Tone3000 tone or pack they came from, with each row's Edit, path and menu, and Remove unused for
// imported entries no preset or blend uses. The section shows while Blend Tools is on, the manager
// while the Resource Library is (uiclient's LibraryManager.h holds the rules).
//
// The search box is kept across rebuilds and refills only the results, so it keeps its focus;
// the other filters rebuild the page.

#include "ui/dialogs/DialogChrome.h"
#include "ui/library/ResourceBrowserParts.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"

#include "dsp/EffectGuids.h"
#include "uiclient/EffectLayouts.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/Tone3000.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
namespace lm = guitarfx::uiclient::library_manager;

namespace
{
/// Rows drawn at once; "Show more" adds as many again.
constexpr std::size_t kRowsPerPage = 120;
} // namespace

Ptr Shell::BuildLibrarySection(float textWidth, bool ownScroll)
{
    // The Tones tab names it, so it has no title of its own: the room goes to the list.
    auto& ui = mLibraryManager;
    std::vector<Ptr> column;
    const auto text = [this](const std::string& value, float size, el::color colour, Weight weight = Weight::Regular) {
        auto t = std::make_shared<Text>(mTheme, value, size, weight);
        t->Colour(colour);
        return t;
    };

    // A drop-down button: its choice sets `target` and rebuilds the page.
    const auto chooser = [this](const std::string& label, float width,
                                std::vector<std::pair<std::string, std::string>> choices, std::string* target) {
        std::string shown = label;

        for (const auto& [name, value] : choices)
        {
            if (*target == value)
            {
                shown = name;
            }
        }

        auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        button->Size(width, 30).Label(shown, 11.0f).Caret(true);
        button->AccessName(label);
        button->onClick = [this, choices, target, b = button.get()] {
            std::vector<MenuItem> items;

            for (const auto& [name, value] : choices)
            {
                items.push_back({name, *target == value, false, [this, target, value] {
                                     *target = value;
                                     mLibraryManager.ResetView(kRowsPerPage);
                                     Mark(kPage);
                                 }});
            }

            OpenDropdown(b->Bounds(), std::move(items), std::max(180.0f, b->Bounds().width()));
        };
        return button;
    };

    // ── The filters ──
    const auto all = lm::AllItems(mState);
    const auto ofType = lm::OfType(all, ui.filter.type);
    std::vector<std::pair<std::string, std::string>> creators{{"All Creators", "all"}};

    for (const auto& c : lm::Creators(ofType))
    {
        creators.emplace_back(c, c);
    }

    if (!ui.searchBox)
    {
        auto [element, box] = el::input_box("Search models and IRs\xE2\x80\xA6", Font(Weight::Regular), 1.0f);
        ui.searchBox = box;
        ui.searchElement = el::share(std::move(element));
        ui.searchBox->on_text = [this](std::string_view typed) {
            mLibraryManager.filter.query = std::string(typed);
            mLibraryManager.ResetView(kRowsPerPage);

            if (mLibraryManager.results)
            {
                Fill(*mLibraryManager.results, BuildLibraryResults(mLibraryManager.textWidth));

                // A search is a filter: it can be saved, and may be one that already is.
                if (mLibraryManager.saved)
                {
                    Fill(*mLibraryManager.saved, BuildSavedFilterRow());
                }

                mSession.View().layout();
                mSession.View().refresh();
            }
        };
    }

    auto search =
        Over(PadXY(10, 0, Middle(ui.searchElement)), el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));
    const bool narrow = textWidth < 740.0f;
    auto type = chooser("Type", 120, {{"All Types", "all"}, {"Amp Models", "nam"}, {"IRs", "ir"}}, &ui.filter.type);
    auto arch = chooser("Architecture", 110, {{"All Arch", "all"}, {"A1", "A1"}, {"A2", "A2"}}, &ui.filter.architecture);
    auto creator = chooser("Creator", 145, creators, &ui.filter.creator);
    auto favToggle = std::make_shared<Button>(
        mTheme, ui.filter.favoritesOnly ? "\xE2\x98\x85 Favourites" : "\xE2\x98\x86 Favourites",
        [this] {
            mLibraryManager.filter.favoritesOnly = !mLibraryManager.filter.favoritesOnly;
            mLibraryManager.ResetView(kRowsPerPage);
            Mark(kPage);
        },
        Button::Style::Flat);
    favToggle->Selected(ui.filter.favoritesOnly).TextSize(11.0f);

    if (narrow)
    {
        column.push_back(FixedHeight(32, search));
        column.push_back(VGap(8));
        column.push_back(FixedHeight(30, Row({type, HGap(6), arch, HGap(6), creator, HGap(6), Middle(favToggle), Stretch()})));
    }
    else
    {
        column.push_back(FixedHeight(
            32, Row({Stretch(search, 1.0), HGap(8), Middle(type), HGap(6), Middle(arch), HGap(6), Middle(creator),
                     HGap(6), Middle(favToggle)})));
    }

    // The saved filters, over the tag chips: a row of its own slot, as the search changes it.
    ui.saved = MakeSlot();
    Fill(*ui.saved, BuildSavedFilterRow());
    column.push_back(ui.saved);

    // Compact, frequency-sorted, category-scoped tag bar + Manage Tags... dialog.
    column.push_back(VGap(6));

    std::vector<lm::Item> categoryScoped;
    for (const auto& item : ofType)
    {
        if (ui.filter.category == "all")
        {
            categoryScoped.push_back(item);
        }
        else
        {
            const std::string cat = item.resource->category.empty() ? std::string("Uncategorized") : item.resource->category;
            if (cat == ui.filter.category)
            {
                categoryScoped.push_back(item);
            }
        }
    }

    const auto& chosen = ui.filter.tags;
    const auto tagCounts = lm::TagCounts(categoryScoped);

    const auto openTagManager = [this] {
        TagManagerAdapter adapter;
        adapter.title = "Manage Library Tags";
        adapter.subtitle = "Rename, merge, or delete tags across your Resource Library (synced with Local Folders).";
        adapter.getTagCounts = [this] {
            const auto allItems = lm::AllItems(mState);
            const auto scopedType = lm::OfType(allItems, mLibraryManager.filter.type);
            std::vector<lm::Item> scoped;
            for (const auto& item : scopedType)
            {
                const std::string cat =
                    item.resource->category.empty() ? std::string("Uncategorized") : item.resource->category;
                if (mLibraryManager.filter.category == "all" || cat == mLibraryManager.filter.category)
                {
                    scoped.push_back(item);
                }
            }
            return lm::TagCounts(scoped);
        };
        adapter.isFilterActive = [this](const std::string& tag) {
            return std::find(mLibraryManager.filter.tags.begin(), mLibraryManager.filter.tags.end(), tag) !=
                   mLibraryManager.filter.tags.end();
        };
        adapter.isBuiltInTag = [this](const std::string& tag) { return lm::IsBuiltInTag(lm::AllItems(mState), tag); };
        adapter.onToggleFilter = [this](const std::string& tag) {
            auto& active = mLibraryManager.filter.tags;
            if (std::find(active.begin(), active.end(), tag) != active.end())
            {
                std::erase(active, tag);
            }
            else
            {
                active.push_back(tag);
            }
            mLibraryManager.ResetView(kRowsPerPage);
            Mark(kPage);
        };
        adapter.onClearFilters = [this] {
            mLibraryManager.filter.tags.clear();
            mLibraryManager.ResetView(kRowsPerPage);
            Mark(kPage);
        };
        adapter.onRenameTag = [this](const std::string& oldTag, const std::string& newTag) {
            mSession.Commands().BatchUpdateLibraryResources(
                {{"renameTag", {{"from", oldTag}, {"to", newTag}}}, {"syncLocalIndex", true}});
            auto& active = mLibraryManager.filter.tags;
            if (std::find(active.begin(), active.end(), oldTag) != active.end())
            {
                std::erase(active, oldTag);
                if (std::find(active.begin(), active.end(), newTag) == active.end())
                {
                    active.push_back(newTag);
                }
            }
            ShowToast("Tag updated", "Renamed \"" + oldTag + "\" \xE2\x86\x92 \"" + newTag + "\".", false);
            Mark(kPage);
        };
        adapter.onDeleteTag = [this](const std::string& tag) {
            mSession.Commands().BatchUpdateLibraryResources({{"deleteTag", tag}, {"syncLocalIndex", true}});
            std::erase(mLibraryManager.filter.tags, tag);
            ShowToast("Tag deleted", "Removed \"" + tag + "\" from library resources.", false);
            Mark(kPage);
        };
        OpenTagManagerDialog(std::move(adapter));
    };

    {
        const auto chip = [this](const std::string& label, bool on, std::function<void()> act,
                                 const std::string& tooltip = {}) {
            auto c = std::make_shared<Button>(
                mTheme, label,
                [this, act] {
                    act();
                    mLibraryManager.ResetView(kRowsPerPage);
                    Mark(kPage);
                },
                Button::Style::Flat);
            c->Selected(on).TextSize(11.0f);
            if (!tooltip.empty())
            {
                c->Tooltip(tooltip);
            }
            return c;
        };

        std::vector<Ptr> chips{chip("All Tags", chosen.empty(), [this] { mLibraryManager.filter.tags.clear(); })};
        constexpr std::size_t kMaxInlineTags = 12;
        std::vector<std::pair<std::string, int>> inlineTags;
        for (const auto& entry : tagCounts)
        {
            if (inlineTags.size() < kMaxInlineTags)
            {
                inlineTags.push_back(entry);
            }
        }
        // Always include active tags even if outside top-12.
        for (const auto& activeTag : chosen)
        {
            const bool already = std::any_of(inlineTags.begin(), inlineTags.end(),
                                             [&activeTag](const auto& e) { return e.first == activeTag; });
            if (!already)
            {
                int cnt = 0;
                for (const auto& e : tagCounts)
                {
                    if (e.first == activeTag)
                    {
                        cnt = e.second;
                        break;
                    }
                }
                inlineTags.emplace_back(activeTag, cnt);
            }
        }

        for (const auto& [tag, count] : inlineTags)
        {
            const bool on = std::find(chosen.begin(), chosen.end(), tag) != chosen.end();
            const std::string label =
                lm::TruncateTagLabel(tag) + (count > 0 ? (" (" + std::to_string(count) + ")") : std::string());
            chips.push_back(HGap(2));
            chips.push_back(chip(
                label, on,
                [this, tag, on] {
                    auto& now = mLibraryManager.filter.tags;
                    if (on)
                    {
                        std::erase(now, tag);
                    }
                    else
                    {
                        now.push_back(tag);
                    }
                },
                tag));
        }

        if (tagCounts.size() > kMaxInlineTags)
        {
            chips.push_back(HGap(4));
            chips.push_back(chip("+" + std::to_string(tagCounts.size() - kMaxInlineTags) + " more\xE2\x80\xA6", false,
                                 openTagManager, "Browse, rename, merge, or delete all tags"));
        }

        if (!chosen.empty())
        {
            chips.push_back(HGap(2));
            chips.push_back(chip("Clear", false, [this] { mLibraryManager.filter.tags.clear(); }));
        }

        if (!tagCounts.empty())
        {
            chips.push_back(HGap(6));
            auto manageBtn = std::make_shared<Button>(mTheme, "Manage Tags\xE2\x80\xA6", openTagManager, Button::Style::Flat);
            manageBtn->TextSize(11.0f);
            manageBtn->Tooltip("Search, rename, merge, or delete tags across your library");
            chips.push_back(manageBtn);
        }

        column.push_back(FixedHeight(28, HScroll(Row(chips))));
    }

    // The Filters & cleanup switch and the storage figure sit on the results' summary row
    // (BuildLibraryResults), so the list starts a row higher.
    const auto cleanupStats = lm::CleanupStats(mState, ui.cleanupScope);

    if (ui.moreFilters)
    {
        std::vector<std::pair<std::string, std::string>> categories{{"All Categories", "all"}};

        for (const auto& c : lm::Categories(ofType))
        {
            categories.emplace_back(c, c);
        }

        std::string view = ui.filter.grouped ? "grouped" : "list";
        auto viewButton = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        viewButton->Size(140, 30).Label(ui.filter.grouped ? "Group by Tone" : "List View", 11.0f).Caret(true);
        viewButton->AccessName("View");
        viewButton->onClick = [this, b = viewButton.get()] {
            std::vector<MenuItem> items;

            for (const bool grouped : {false, true})
            {
                items.push_back({grouped ? "Group by Tone" : "List View", mLibraryManager.filter.grouped == grouped,
                                 false, [this, grouped] {
                                     mLibraryManager.filter.grouped = grouped;
                                     mLibraryManager.ResetView(kRowsPerPage);
                                     Mark(kPage);
                                 }});
            }

            OpenDropdown(b->Bounds(), std::move(items), 180.0f);
        };
        column.push_back(VGap(6));
        column.push_back(FixedHeight(30, Row({chooser("Source", 120,
                                                      {{"All Sources", "all"},
                                                       {"Built-in", "built-in"},
                                                       {"Local", "local"},
                                                       {"Tone3000", "tone3000"},
                                                       {"Imported", "imported"}},
                                                      &ui.filter.source),
                                              HGap(6),
                                              chooser("Status", 115,
                                                      {{"All Status", "all"},
                                                       {"In Use", "used"},
                                                       {"Unused", "unused"},
                                                       {"Missing File", "missing"}},
                                                      &ui.filter.usage),
                                              HGap(6),
                                              chooser("Sort", 130,
                                                      {{"Sort: Name", "name"},
                                                       {"Sort: Recent", "recent"},
                                                       {"Sort: Creator", "creator"},
                                                       {"Sort: In Use", "used"},
                                                       {"Sort: Size", "size"}},
                                                      &ui.filter.sort),
                                              HGap(6), viewButton, HGap(6),
                                              chooser("Category", 145, categories, &ui.filter.category), Stretch()})));

        // Cleanup unused: all unused app-data NAM/IR resources (Tone3000 + Imported).
        if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::ResourceCleanup))
        {
            auto label = text("CLEANUP APP DATA", 11.0f, mTheme.TextSecondary(), Weight::SemiBold);
            const std::string removeLabel =
                cleanupStats.count > 0
                    ? ("Remove unused (" + std::to_string(cleanupStats.count) + " \xC2\xB7 " +
                       resource_browser::FormatBytes(cleanupStats.bytes) + ")")
                    : "Remove unused";
            auto remove = std::make_shared<Button>(
                mTheme, removeLabel,
                [this] {
                    const auto scope = mLibraryManager.cleanupScope;
                    const auto candidates = lm::CleanupCandidates(mState, scope);
                    const auto stats = lm::CleanupStats(mState, scope);

                    if (candidates.empty())
                    {
                        ShowToast("Cleanup", "No unused App Data resources found.", false);
                        return;
                    }

                    const std::string what = scope == "all"   ? "unused resources"
                                             : scope == "nam" ? "unused amp models"
                                                              : "unused IRs";
                    OpenConfirm("Clean Up App Data",
                                "Remove " + std::to_string(candidates.size()) + " " + what + " (" +
                                    resource_browser::FormatBytes(stats.bytes) +
                                    ") stored under Soundshed's App Data (including Tone3000 downloads and imported "
                                    "copies)? Any resource used by a preset or blend is kept, and built-in or external "
                                    "local disk files are never deleted.",
                                "Remove", [this, scope] {
                                    lm::RemoveUnused(mSession.Commands(), scope, lm::CleanupCandidates(mState, scope));
                                });
                },
                Button::Style::Plain);
            remove->TextSize(metrics::kSmallText).Enabled(cleanupStats.count > 0);
            column.push_back(VGap(8));
            column.push_back(FixedHeight(
                30, Row({FixedWidth(130, Middle(label)),
                         Middle(chooser("Cleanup scope", 160,
                                        {{"All types", "all"}, {"Amp models only", "nam"}, {"IRs only", "ir"}},
                                        &ui.cleanupScope)),
                         HGap(8), Middle(FixedHeight(30, remove)), Stretch()})));
        }
    }

    if (!ui.selectedKeys.empty())
    {
        std::vector<lm::Item> selectedItems;
        for (const auto& item : all)
        {
            const std::string key = item.type + ":" + item.resource->id;
            if (ui.selectedKeys.count(key) > 0 && lm::CanEdit(item))
            {
                selectedItems.push_back(item);
            }
        }
        if (!selectedItems.empty())
        {
            auto countLbl = text(std::to_string(selectedItems.size()) + " selected", 11.5f, mTheme.Text(), Weight::SemiBold);
            auto bulkTagBtn = std::make_shared<Button>(
                mTheme, "Add Tag\xE2\x80\xA6",
                [this, selectedItems] {
                    PromptOptions opts;
                    opts.placeholder = "Tag name(s), comma-separated";

                    // What suits the most of the rows ticked.
                    std::vector<lm::TagSuggestionSubject> subjects;
                    for (const auto& item : selectedItems)
                    {
                        subjects.push_back(lm::TagSubjectFor(item));
                    }
                    opts.suggestedTags = lm::SuggestTagsForMany(subjects, lm::KnownTags(mState));
                    PostPrompt("Add tag to " + std::to_string(selectedItems.size()) + " selected resources", "", "Add",
                               opts, [this, selectedItems](const std::string& entered) {
                                   nlohmann::json addTags = nlohmann::json::array();
                                   std::size_t at = 0;
                                   while (at <= entered.size())
                                   {
                                       const auto end = std::min(entered.find(',', at), entered.size());
                                       auto t = entered.substr(at, end - at);
                                       while (!t.empty() && std::isspace(static_cast<unsigned char>(t.front()))) t.erase(t.begin());
                                       while (!t.empty() && std::isspace(static_cast<unsigned char>(t.back()))) t.pop_back();
                                       if (!t.empty()) addTags.push_back(t);
                                       at = end + 1;
                                   }
                                   if (addTags.empty()) return;
                                   nlohmann::json updates = nlohmann::json::array();
                                   for (const auto& item : selectedItems)
                                   {
                                       updates.push_back({{"resourceType", item.type},
                                                          {"resourceId", item.resource->id},
                                                          {"addTags", addTags}});
                                   }
                                   mSession.Commands().BatchUpdateLibraryResources(
                                       {{"updates", std::move(updates)}, {"syncLocalIndex", true}});
                                   ShowToast("Tags added",
                                             "Updated " + std::to_string(selectedItems.size()) + " resources.", false);
                               });
                },
                Button::Style::Flat);
            bulkTagBtn->TextSize(10.5f);

            auto bulkUntagBtn = std::make_shared<Button>(
                mTheme, "Remove Tag\xE2\x80\xA6",
                [this, selectedItems] {
                    PromptOptions opts;
                    opts.placeholder = "Tag name(s) to remove";
                    PostPrompt("Remove tag from " + std::to_string(selectedItems.size()) + " selected resources", "",
                               "Remove", opts, [this, selectedItems](const std::string& entered) {
                                   nlohmann::json removeTags = nlohmann::json::array();
                                   std::size_t at = 0;
                                   while (at <= entered.size())
                                   {
                                       const auto end = std::min(entered.find(',', at), entered.size());
                                       auto t = entered.substr(at, end - at);
                                       while (!t.empty() && std::isspace(static_cast<unsigned char>(t.front()))) t.erase(t.begin());
                                       while (!t.empty() && std::isspace(static_cast<unsigned char>(t.back()))) t.pop_back();
                                       if (!t.empty()) removeTags.push_back(t);
                                       at = end + 1;
                                   }
                                   if (removeTags.empty()) return;
                                   nlohmann::json updates = nlohmann::json::array();
                                   for (const auto& item : selectedItems)
                                   {
                                       updates.push_back({{"resourceType", item.type},
                                                          {"resourceId", item.resource->id},
                                                          {"removeTags", removeTags}});
                                   }
                                   mSession.Commands().BatchUpdateLibraryResources(
                                       {{"updates", std::move(updates)}, {"syncLocalIndex", true}});
                                   ShowToast("Tags removed",
                                             "Updated " + std::to_string(selectedItems.size()) + " resources.", false);
                               });
                },
                Button::Style::Flat);
            bulkUntagBtn->TextSize(10.5f);

            auto bulkCatBtn = std::make_shared<Button>(
                mTheme, "Set Category\xE2\x80\xA6",
                [this, selectedItems] {
                    const bool anyIr = std::any_of(selectedItems.begin(), selectedItems.end(),
                                                   [](const lm::Item& it) { return it.type == "ir"; });
                    PromptOptions opts;
                    opts.placeholder = anyIr ? "cab or reverb (for IRs)" : "Category";
                    PostPrompt("Set category for " + std::to_string(selectedItems.size()) + " selected resources", "",
                               "Apply", opts, [this, selectedItems](const std::string& entered) {
                                   std::string cat = entered;
                                   while (!cat.empty() && std::isspace(static_cast<unsigned char>(cat.front()))) cat.erase(cat.begin());
                                   while (!cat.empty() && std::isspace(static_cast<unsigned char>(cat.back()))) cat.pop_back();
                                   if (cat.empty()) return;
                                   nlohmann::json updates = nlohmann::json::array();
                                   for (const auto& item : selectedItems)
                                   {
                                       updates.push_back({{"resourceType", item.type},
                                                          {"resourceId", item.resource->id},
                                                          {"category", cat}});
                                   }
                                   mSession.Commands().BatchUpdateLibraryResources(
                                       {{"updates", std::move(updates)}, {"syncLocalIndex", true}});
                                   ShowToast("Category updated",
                                             "Updated " + std::to_string(selectedItems.size()) + " resources.", false);
                               });
                },
                Button::Style::Flat);
            bulkCatBtn->TextSize(10.5f);

            auto bulkFavBtn = std::make_shared<Button>(
                mTheme, "\xE2\x98\x85 Favourite",
                [this, selectedItems] {
                    const bool allFav = std::all_of(selectedItems.begin(), selectedItems.end(), [this](const lm::Item& it) {
                        return guitarfx::uiclient::IsResourceFavorite(mState, it.resource->id);
                    });
                    for (const auto& item : selectedItems)
                    {
                        mSession.Commands().SetResourceFavorite(item.resource->id, !allFav);
                    }
                    Mark(kPage);
                },
                Button::Style::Flat);
            bulkFavBtn->TextSize(10.5f);

            auto bulkDelBtn = std::make_shared<Button>(
                mTheme, "Delete Selected",
                [this, selectedItems] {
                    OpenConfirm("Delete Selected",
                                "Delete " + std::to_string(selectedItems.size()) +
                                    " selected resources? Any used by presets or blends will be kept.",
                                "Delete", [this, selectedItems] {
                                    lm::RemoveUnused(mSession.Commands(), "all", selectedItems);
                                    mLibraryManager.selectedKeys.clear();
                                    Mark(kPage);
                                });
                },
                Button::Style::Flat);
            bulkDelBtn->TextSize(10.5f);

            auto bulkClearBtn = std::make_shared<Button>(
                mTheme, "Clear",
                [this] {
                    mLibraryManager.selectedKeys.clear();
                    Mark(kPage);
                },
                Button::Style::Flat);
            bulkClearBtn->TextSize(10.5f);

            column.push_back(VGap(6));
            column.push_back(Rounded(
                mTheme.Elevated(), 6.0f,
                Pad(10, 4, 10, 4,
                    FixedHeight(28, Row({Middle(countLbl), Stretch(), Middle(bulkTagBtn), HGap(4), Middle(bulkUntagBtn),
                                         HGap(4), Middle(bulkCatBtn), HGap(4), Middle(bulkFavBtn), HGap(4),
                                         Middle(bulkDelBtn), HGap(4), Middle(bulkClearBtn)})))));
        }
    }

    column.push_back(VGap(6));

    // ── The results: their own slot, so the search refills them alone. The summary row over
    // them has one too (BuildLibraryResults fills it), and stays put while the list scrolls. ──
    // The list is narrower than the header: the card's padding and the scroll bar's lane come off,
    // or a row's details (laid out to this width) would push the card past the window's edge.
    ui.textWidth = std::max(260.0f, textWidth - 24.0f);
    ui.summary = MakeSlot();
    ui.results = MakeSlot();
    Fill(*ui.results, BuildLibraryResults(ui.textWidth));
    column.push_back(ui.summary);

    if (ownScroll)
    {
        // The filters stay where they are and the list scrolls under them, where it was.
        column.push_back(AnchoredVScroll(Pad(0, 0, 10, 8, ui.results), ui.scroll));
    }
    else
    {
        column.push_back(ui.results);
    }

    return Rounded(mTheme.Card(), 8.0f, Pad(14, 10, 14, 10, Col(column)));
}

Ptr Shell::BuildSavedFilterRow()
{
    const auto saved = lm::ParseSavedFilters(mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));
    const auto& current = mLibraryManager.filter;
    const bool active = lm::IsFilterActive(current);

    if (saved.empty() && !active)
    {
        return VGap(0.0f);
    }

    std::vector<Ptr> cells;
    bool matched = false;

    if (!saved.empty())
    {
        auto label = std::make_shared<Text>(mTheme, "SAVED", 9.5f, Weight::SemiBold);
        label->Colour(mTheme.TextSecondary()).Tracking(0.06f).Fixed(true);
        cells.push_back(Middle(label));
        cells.push_back(HGap(8));
    }

    for (std::size_t i = 0; i < saved.size(); ++i)
    {
        const auto& entry = saved[i];
        const bool on = active && !matched && lm::SameFilter(entry.filter, current);
        matched = matched || on;

        auto apply = std::make_shared<Button>(
            mTheme, entry.name,
            [this, filter = entry.filter, on] {
                // A second click on the one in force lifts it; the sort order stays as it is.
                auto next = filter;

                if (on)
                {
                    next = lm::Filter{};
                    next.sort = mLibraryManager.filter.sort;
                }

                ApplyLibraryFilter(std::move(next));
            },
            Button::Style::Flat);
        apply->Selected(on).TextSize(11.0f);
        apply->Tooltip(lm::DescribeFilter(entry.filter));

        auto remove = std::make_shared<Button>(
            mTheme, "\xC3\x97",
            [this, i, name = entry.name] {
                auto now = lm::ParseSavedFilters(mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));

                if (i < now.size() && now[i].name == name)
                {
                    now.erase(now.begin() + static_cast<std::ptrdiff_t>(i));
                    mSession.Commands().SetSetting(lm::kSavedFiltersSetting, lm::SavedFiltersJson(now));
                    ShowToast("Saved filter deleted", name, false);
                }
            },
            Button::Style::Flat);
        remove->TextSize(11.0f);
        remove->Tooltip("Delete this saved filter");
        remove->AccessName("Delete saved filter " + entry.name);
        cells.push_back(Middle(apply));
        cells.push_back(Middle(remove));
        cells.push_back(HGap(6));
    }

    if (active && !matched)
    {
        auto save = std::make_shared<DashedChip>(mTheme, "+ Save this filter");
        save->Tooltip("Keep this search and its filters under a name");
        save->onClick = [this] {
            const auto current = mLibraryManager.filter;
            PromptOptions opts;
            opts.message = "Name this filter";
            PostPrompt("Save filter", lm::SavedFilterName(lm::DescribeFilter(current)), "Save", opts,
                       [this, current](const std::string& entered) {
                           const auto name = lm::SavedFilterName(entered);

                           if (name.empty())
                           {
                               return;
                           }

                           const auto now = lm::ParseSavedFilters(
                               mState.appSettings.value(lm::kSavedFiltersSetting, nlohmann::json()));
                           mSession.Commands().SetSetting(lm::kSavedFiltersSetting,
                                                          lm::SavedFiltersJson(lm::WithSavedFilter(now, name, current)));
                           ShowToast("Filter saved", name, false);
                       });
        };
        cells.push_back(Middle(save));
    }

    // Drawn past the row's end it is dragged along, with no bar under it.
    auto strip = MakeScroller(Tight(cells), el::no_vscroll | el::no_scrollbars);
    return Pad(0, 6, 0, 0, FixedHeight(26, Expand(strip)));
}

void Shell::ApplyLibraryFilter(lm::Filter filter)
{
    // Posted: the chip clicked is in the row this rebuilds.
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), filter = std::move(filter)]() mutable {
        if (!alive.lock())
        {
            return;
        }

        auto& ui = mLibraryManager;
        filter.grouped = ui.filter.grouped; // how the list is drawn is not part of a saved filter
        ui.filter = std::move(filter);

        if (ui.searchBox)
        {
            ui.searchBox->set_text(ui.filter.query);
        }

        ui.ResetView(kRowsPerPage);
        Mark(kPage); // the selects, where one changed (TonesPageSignature)

        // The search alone rebuilds no page: the list and this row follow it here.
        if (ui.results)
        {
            Fill(*ui.results, BuildLibraryResults(ui.textWidth));
        }

        if (ui.saved)
        {
            Fill(*ui.saved, BuildSavedFilterRow());
        }

        mSession.View().layout();
        mSession.View().refresh();
    });
}

Ptr Shell::BuildLibraryResults(float textWidth)
{
    auto& ui = mLibraryManager;
    const auto all = lm::AllItems(mState);
    const auto filtered = lm::Filtered(mState, ui.filter);
    std::vector<Ptr> rows;
    const auto text = [this](const std::string& value, float size, el::color colour, Weight weight = Weight::Regular) {
        auto t = std::make_shared<Text>(mTheme, value, size, weight);
        t->Colour(colour);
        return t;
    };
    const auto action = [this](const std::string& label, std::function<void(el::rect)> onClick, float width) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        b->Size(width, 26).Label(label, 11.0f);
        b->onClick = [onClick = std::move(onClick), at = b.get()] { onClick(at->Bounds()); };
        return b;
    };
    const auto rule = [this] { return FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())); };

    // The row over the list: select all and the count at the left; the storage figure and the
    // Filters & cleanup switch at the right. It goes to its own slot above the scrolling list.
    const auto putSummary = [&](Ptr selectAll, const std::string& summaryText) {
        int secondaryCount = 0;
        secondaryCount += ui.filter.source != "all" ? 1 : 0;
        secondaryCount += ui.filter.usage != "all" ? 1 : 0;
        secondaryCount += ui.filter.category != "all" ? 1 : 0;
        secondaryCount += ui.filter.sort != "name" ? 1 : 0;

        auto more = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
        more->Size(150, 24).Label(
            std::string(ui.moreFilters ? "\xE2\x96\xBE" : "\xE2\x96\xB8") + " Filters & cleanup" +
                (secondaryCount > 0 ? (" (" + std::to_string(secondaryCount) + ")") : std::string()),
            11.0f);
        more->AccessName("Filters and cleanup");
        more->onClick = [this] {
            mLibraryManager.moreFilters = !mLibraryManager.moreFilters;
            Mark(kPage);
        };

        const auto& storage = mState.resourceStorage;
        const auto unused = lm::CleanupStats(mState, ui.cleanupScope);
        std::string storageLine;

        if (storage.appDataTotalBytes > 0 || unused.count > 0)
        {
            storageLine = "App Data: " + resource_browser::FormatBytes(storage.appDataTotalBytes);

            if (ui.textWidth >= 900.0f && (storage.appDataNamBytes > 0 || storage.appDataIrBytes > 0))
            {
                storageLine += " (NAM " + resource_browser::FormatBytes(storage.appDataNamBytes) + " \xC2\xB7 IR " +
                               resource_browser::FormatBytes(storage.appDataIrBytes) + ")";
            }

            if (unused.count > 0)
            {
                storageLine += " \xC2\xB7 " + std::to_string(unused.count) + " unused (" +
                               resource_browser::FormatBytes(unused.bytes) + ")";
            }
        }

        auto summary = text(summaryText, 11.0f, mTheme.TextSecondary());
        summary->Hug(true);
        std::vector<Ptr> cells{Middle(std::move(selectAll)), HGap(10), Middle(summary), Stretch()};

        if (!storageLine.empty() && ui.textWidth >= 620.0f)
        {
            auto line = text(storageLine, 10.5f, mTheme.TextSecondary());
            line->Hug(true);
            cells.push_back(Middle(line));
            cells.push_back(HGap(8));
        }

        cells.push_back(Middle(more));
        Ptr row = FixedHeight(26, Row(cells));

        if (ui.summary)
        {
            Fill(*ui.summary, row);
            return;
        }

        rows.push_back(row);
    };

    // Collect resources currently active in the loaded preset's signal chain for the ACTIVE badge.
    std::set<std::string> activeChainKeys;
    std::set<std::string> activeChainPaths;
    if (mState.activePreset)
    {
        const auto scanGraph = [&](const guitarfx::SignalGraph& graph) {
            for (const auto& node : graph.nodes)
            {
                for (const auto& ref : node.resources)
                {
                    if (!ref.resourceId.empty())
                    {
                        activeChainKeys.insert(ref.resourceType + ":" + ref.resourceId);
                    }
                    if (!ref.filePath.empty())
                    {
                        activeChainPaths.insert(resource_browser::ComparablePath(guitarfx::util::PathToUtf8(ref.filePath)));
                    }
                }
            }
        };
        scanGraph(mState.activePreset->graph);
    }

    // Engine sends inUse on every LibraryResource in resourceLibrary; fall back to cached resourceUsage.
    const auto inUse = [this](const lm::Item& item) {
        if (item.resource->inUse)
        {
            return true;
        }
        const auto it = mState.resourceUsage.find(item.type + ":" + item.resource->id);
        return it != mState.resourceUsage.end() && it->second.inUse;
    };
    const auto titleRow = [&](const std::string& name, bool activeInChain, bool used, const std::string& usedTitle) {
        // The name is as wide as it reads, so its badges follow it and do not float mid-row.
        auto label = text(name, 12.5f, mTheme.Text(), Weight::SemiBold);
        label->Hug(true);
        std::vector<Ptr> cells{label};

        if (activeInChain)
        {
            auto live = text("ACTIVE", 9.0f, mTheme.Success(), Weight::SemiBold);
            live->Fixed(true);
            cells.push_back(HGap(8));
            cells.push_back(live);
        }

        if (used)
        {
            auto pill = text("IN USE", 9.0f, mTheme.Accent(), Weight::SemiBold);
            pill->Fixed(true);
            cells.push_back(HGap(8));
            cells.push_back(pill);
            (void)usedTitle;
        }

        cells.push_back(Stretch());
        return FixedHeight(18, Row(cells));
    };

    // The rows as drawn, in their order: what the audition bar steps through.
    const auto drawnRows = std::make_shared<std::vector<std::pair<std::string, std::string>>>();
    const auto appendItemRow = [&](const lm::Item& item, bool indented) {
        const auto& r = *item.resource;
        const std::string type = item.type, id = r.id;
        const std::string itemKey = type + ":" + id;
        const bool isFav = guitarfx::uiclient::IsResourceFavorite(mState, id);
        const bool detailsOpen = ui.expandedDetailsKey == itemKey;
        const bool isActiveInChain =
            activeChainKeys.count(itemKey) > 0 ||
            (!r.filePath.empty() && activeChainPaths.count(resource_browser::ComparablePath(r.filePath)) > 0);

        auto favBtn = std::make_shared<Button>(
            mTheme, isFav ? "\xE2\x98\x85" : "\xE2\x98\x86",
            [this, id, isFav] {
                mSession.Commands().SetResourceFavorite(id, !isFav);
                Mark(kPage);
            },
            Button::Style::Flat);
        favBtn->Selected(isFav).TextSize(12.0f);
        favBtn->Tooltip(isFav ? "Remove from favourites" : "Add to favourites");

        auto infoBtn = std::make_shared<Button>(
            mTheme, "i",
            [this, itemKey, detailsOpen] {
                mLibraryManager.expandedDetailsKey = detailsOpen ? std::string() : itemKey;
                Mark(kPage);
            },
            Button::Style::Flat);
        infoBtn->Selected(detailsOpen).TextSize(11.0f);
        infoBtn->Tooltip(detailsOpen ? "Hide details" : "Show details");

        const bool isSelected = mLibraryManager.selectedKeys.count(itemKey) > 0;
        const std::string displayName = r.name.empty() ? r.id : r.name;

        if (!r.fileMissing)
        {
            drawnRows->emplace_back(type, id);
        }

        auto loadBtn = std::make_shared<Button>(
            mTheme, "\xE2\x96\xB6",
            [this, type, id, displayName, drawnRows] {
                ResourceChainDrag payload;
                payload.kind = ResourceChainDrag::Kind::Library;
                payload.resourceType = type;
                payload.resourceId = id;
                payload.name = displayName;

                // Its neighbours of the same kind among the rows drawn, for the bar's steps.
                AuditionSteps steps;

                for (const auto& [rowType, rowId] : *drawnRows)
                {
                    if (rowType == type)
                    {
                        steps.keys.push_back(rowId);
                    }
                }

                steps.item = [this, type, ids = steps.keys](std::size_t index) -> std::optional<ResourceChainDrag> {
                    const auto* entry = index < ids.size() ? mState.FindLibraryResource(type, ids[index]) : nullptr;

                    if (entry == nullptr)
                    {
                        return std::nullopt;
                    }

                    ResourceChainDrag next;
                    next.kind = ResourceChainDrag::Kind::Library;
                    next.resourceType = type;
                    next.resourceId = entry->id;
                    next.name = entry->name.empty() ? entry->id : entry->name;
                    return next;
                };
                AuditionResource(payload, std::move(steps));
            },
            Button::Style::Flat);
        loadBtn->TextSize(11.0f);
        loadBtn->Tooltip("Listen to it in the first node of the chain that takes one");

        constexpr float actionsWidth = 26.0f + 4.0f + 28.0f + 4.0f + 26.0f + 6.0f + 52.0f + 6.0f + 96.0f + 6.0f + 60.0f;
        std::vector<Ptr> actions{Stretch()};

        // The one action only some rows have comes first, so the others sit in the same columns
        // on every row; a row without play or Edit leaves that column empty.
        if (const auto label = lm::PathActionLabel(item); !label.empty())
        {
            actions.push_back(action(
                label, [this, type, id](el::rect) { mSession.Commands().BrowseLibraryResourcePath(type, id); }, 96.0f));
            actions.push_back(HGap(6));
        }

        if ((type == "nam" || type == "ir") && !r.fileMissing)
        {
            actions.push_back(FixedWidth(26, Middle(loadBtn)));
        }
        else
        {
            // Nothing to load where the file has gone: Set Path first.
            actions.push_back(HGap(26));
        }

        actions.push_back(HGap(4));
        actions.push_back(FixedWidth(28, Middle(favBtn)));
        actions.push_back(HGap(4));
        actions.push_back(FixedWidth(26, Middle(infoBtn)));
        actions.push_back(HGap(6));

        if (lm::CanEdit(item))
        {
            actions.push_back(
                action("Edit", [this, type, id](el::rect at) { EditLibraryResource(type, id, at); }, 52.0f));
        }
        else
        {
            actions.push_back(HGap(52));
        }

        actions.push_back(HGap(6));

        actions.push_back(action(
            "More\xE2\x80\xA6", [this, type, id](el::rect at) { OpenLibraryResourceMenu(type, id, at); }, 60.0f));

        std::vector<Ptr> meta{text(lm::RowMeta(item), 10.5f, mTheme.TextSecondary())};

        if (r.fileMissing)
        {
            auto missing = text("Missing File", 10.5f, mTheme.Error(), Weight::SemiBold);
            missing->Fixed(true);
            meta.insert(meta.begin(), HGap(8));
            meta.insert(meta.begin(), missing);
        }

        rows.push_back(rule());
        rows.push_back(VGap(5));
        std::vector<Ptr> rowCells;
        if (indented)
        {
            rowCells.push_back(HGap(20.0f));
        }
        if (lm::CanEdit(item))
        {
            auto checkBtn = std::make_shared<Button>(
                mTheme, isSelected ? "\xE2\x98\x91" : "\xE2\x98\x90",
                [this, itemKey, isSelected] {
                    if (isSelected)
                    {
                        mLibraryManager.selectedKeys.erase(itemKey);
                    }
                    else
                    {
                        mLibraryManager.selectedKeys.insert(itemKey);
                    }
                    Mark(kPage);
                },
                Button::Style::Flat);
            checkBtn->Selected(isSelected).TextSize(12.0f);
            checkBtn->Tooltip(isSelected ? "Deselect" : "Select for bulk action");
            rowCells.push_back(FixedWidth(24, Middle(checkBtn)));
            rowCells.push_back(HGap(4));
        }
        // Two lines a row, so more of them show; the path is in the details (i), and on the row
        // only where the file is missing, as that is what Set Path is about.
        std::vector<Ptr> lines{titleRow(displayName, isActiveInChain, inUse(item), "Used by preset"), VGap(2),
                               FixedHeight(16, Row(meta))};

        if (r.fileMissing && !r.filePath.empty())
        {
            lines.push_back(FixedHeight(15, text(r.filePath, 10.0f, mTheme.TextMuted())));
        }

        rowCells.push_back(Stretch(Col(lines), 1.0));
        rowCells.push_back(HGap(8));
        rowCells.push_back(FixedWidth(actionsWidth, Middle(Row(actions))));
        auto itemRow = Row(rowCells);
        if (type == "nam" || type == "ir")
        {
            const std::string dragName = r.name.empty() ? r.id : r.name;
            auto drag = std::make_shared<DragSource>(itemRow);
            drag->onDrag = [this, type, id, dragName](el::point to, bool done) {
                ResourceChainDrag payload;
                payload.kind = ResourceChainDrag::Kind::Library;
                payload.resourceType = type;
                payload.resourceId = id;
                payload.name = dragName;
                DragResourceToChain(payload, to, done);
            };
            rows.push_back(drag);
        }
        else
        {
            rows.push_back(itemRow);
        }

        // The one being listened to is marked, and in view after a step to it.
        if (IsAuditioned(id, {}))
        {
            rows.back() = std::make_shared<MarkedRow>(rows.back(), mTheme.Accent(), mTheme.Border(),
                                                      std::exchange(mAuditionReveal, false), kAuditionFootPad);
        }

        if (detailsOpen)
        {
            std::function<void()> onOpenTone;
            if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::Tone3000))
            {
                if (const auto tone = guitarfx::uiclient::tone3000::SourceToneOf(r))
                {
                    onOpenTone = [this, tone = *tone] {
                        mTonesSection = TonesSection::Tone3000;
                        ShowPage(Page::Tones);
                        OpenTone3000TonePage(tone);
                    };
                }
            }
            auto detailsPanel = LibraryDetailsPanel(
                type, id, std::max(260.0f, textWidth - (indented ? 28.0f : 8.0f)), std::move(onOpenTone),
                [this] { RefreshLibraryResults(); },
                [this](const std::string&, const std::string& toneId) {
                    mLibraryManager.expandedGroups.insert("tone:" + toneId);
                    Mark(kPage);
                });
            rows.push_back(VGap(4));
            rows.push_back(Pad(indented ? 24.0f : 4.0f, 0.0f, 4.0f, 4.0f, std::move(detailsPanel)));
        }

        rows.push_back(VGap(5));
    };

    // Select all toggle beside summary.
    std::vector<std::string> editableFilteredKeys;
    for (const auto& item : filtered)
    {
        if (lm::CanEdit(item))
        {
            editableFilteredKeys.push_back(item.type + ":" + item.resource->id);
        }
    }
    const bool allFilteredSelected =
        !editableFilteredKeys.empty() &&
        std::all_of(editableFilteredKeys.begin(), editableFilteredKeys.end(),
                    [&ui](const std::string& k) { return ui.selectedKeys.count(k) > 0; });
    auto selectAllBtn = std::make_shared<Button>(
        mTheme, allFilteredSelected ? "\xE2\x98\x91 Deselect all" : "\xE2\x98\x90 Select all",
        [this, editableFilteredKeys, allFilteredSelected] {
            if (allFilteredSelected)
            {
                for (const auto& k : editableFilteredKeys)
                {
                    mLibraryManager.selectedKeys.erase(k);
                }
            }
            else
            {
                for (const auto& k : editableFilteredKeys)
                {
                    mLibraryManager.selectedKeys.insert(k);
                }
            }
            Mark(kPage);
        },
        Button::Style::Flat);
    selectAllBtn->TextSize(10.5f).Enabled(!editableFilteredKeys.empty());

    if (ui.filter.grouped)
    {
        const auto entries = lm::GroupByPack(mState, filtered, ui.filter.sort);
        putSummary(selectAllBtn, lm::Summary(filtered.size(), all.size(), false));

        if (entries.empty())
        {
            rows.push_back(FixedHeight(
                40, Middle(text("No resources match the current filters.", 11.5f, mTheme.TextMuted()))));
        }

        std::size_t shown = 0;

        for (const auto& entry : entries)
        {
            if (shown++ >= ui.shownRows)
            {
                break;
            }

            if (!entry.isPack)
            {
                if (!entry.items.empty())
                {
                    appendItemRow(entry.items.front(), false);
                }
                continue;
            }

            std::size_t used = 0;
            std::vector<std::string> editablePackKeys;
            std::vector<std::string> memberIds;
            for (const auto& item : entry.items)
            {
                used += inUse(item) ? 1 : 0;
                memberIds.push_back(item.resource->id);
                if (lm::CanEdit(item))
                {
                    editablePackKeys.push_back(item.type + ":" + item.resource->id);
                }
            }

            const bool expanded = ui.expandedGroups.count(entry.packKey) > 0 || !ui.filter.query.empty();
            const bool packAllChecked =
                !editablePackKeys.empty() &&
                std::all_of(editablePackKeys.begin(), editablePackKeys.end(),
                            [&ui](const std::string& k) { return ui.selectedKeys.count(k) > 0; });

            auto toggleBtn = std::make_shared<Button>(
                mTheme, expanded ? "\xE2\x96\xBE" : "\xE2\x96\xB8",
                [this, gid = entry.packKey, expanded] {
                    if (expanded)
                    {
                        mLibraryManager.expandedGroups.erase(gid);
                    }
                    else
                    {
                        mLibraryManager.expandedGroups.insert(gid);
                    }
                    Mark(kPage);
                },
                Button::Style::Flat);
            toggleBtn->TextSize(12.0f);

            const std::string unit = entry.resourceType == "ir"    ? (entry.items.size() == 1 ? "IR" : "IRs")
                                     : entry.resourceType == "nam" ? (entry.items.size() == 1 ? "model" : "models")
                                                                   : "resources";
            std::string packMeta = std::to_string(entry.items.size()) + " " + unit;
            if (!entry.creator.empty())
            {
                packMeta += " \xC2\xB7 by " + entry.creator;
            }

            std::vector<lm::Item> items = entry.items;
            const std::string groupTitle = entry.title;
            auto remove = action(
                "Delete Unused",
                [this, items, groupTitle](el::rect) {
                    OpenConfirm("Delete Pack Unused",
                                "Delete unused resources from \"" + groupTitle +
                                    "\"? Any used by a preset or blend are kept.",
                                "Delete", [this, items] { lm::RemoveUnused(mSession.Commands(), "all", items); });
                },
                104.0f);

            std::vector<Ptr> headCells;
            if (!editablePackKeys.empty())
            {
                auto packCheck = std::make_shared<Button>(
                    mTheme, packAllChecked ? "\xE2\x98\x91" : "\xE2\x98\x90",
                    [this, editablePackKeys, packAllChecked] {
                        for (const auto& k : editablePackKeys)
                        {
                            if (packAllChecked)
                                mLibraryManager.selectedKeys.erase(k);
                            else
                                mLibraryManager.selectedKeys.insert(k);
                        }
                        Mark(kPage);
                    },
                    Button::Style::Flat);
                packCheck->Selected(packAllChecked).TextSize(12.0f);
                packCheck->Tooltip("Select all editable items in this pack");
                headCells.push_back(FixedWidth(24, Middle(packCheck)));
                headCells.push_back(HGap(2));
            }
            headCells.push_back(FixedWidth(24, Middle(toggleBtn)));
            headCells.push_back(HGap(4));
            headCells.push_back(
                Stretch(Col({titleRow(entry.title, false, used > 0, std::to_string(used) + " used"), VGap(2),
                             FixedHeight(16, text(packMeta, 10.5f, mTheme.TextSecondary()))}),
                        1.0));
            headCells.push_back(HGap(8));
            headCells.push_back(FixedWidth(104, Middle(remove)));

            rows.push_back(rule());
            rows.push_back(VGap(6));
            rows.push_back(Row(std::move(headCells)));
            rows.push_back(VGap(5));

            if (expanded)
            {
                const int activeTab = ui.packTabs.count(entry.packKey) ? ui.packTabs[entry.packKey] : 0;
                auto modelsTab = std::make_shared<Button>(
                    mTheme, "Models (" + std::to_string(entry.items.size()) + ")",
                    [this, gid = entry.packKey] {
                        mLibraryManager.packTabs[gid] = 0;
                        Mark(kPage);
                    },
                    Button::Style::Flat);
                modelsTab->Selected(activeTab == 0).TextSize(10.5f);
                auto detailsTab = std::make_shared<Button>(
                    mTheme, "Details",
                    [this, gid = entry.packKey] {
                        mLibraryManager.packTabs[gid] = 1;
                        Mark(kPage);
                    },
                    Button::Style::Flat);
                detailsTab->Selected(activeTab == 1).TextSize(10.5f);
                rows.push_back(
                    Pad(24, 0, 0, 4, FixedHeight(24, Row({Middle(modelsTab), HGap(4), Middle(detailsTab), Stretch()}))));

                if (activeTab == 1)
                {
                    const std::string firstType = entry.items.empty() ? "nam" : entry.items.front().type;
                    std::function<void()> onOpenTone;
                    if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::Tone3000))
                    {
                        for (const auto& m : entry.items)
                        {
                            if (const auto tone = guitarfx::uiclient::tone3000::SourceToneOf(*m.resource))
                            {
                                onOpenTone = [this, tone = *tone] {
                                    mTonesSection = TonesSection::Tone3000;
                                    ShowPage(Page::Tones);
                                    OpenTone3000TonePage(tone);
                                };
                                break;
                            }
                        }
                    }
                    rows.push_back(LibraryPackDetailsPanel(firstType, memberIds, std::max(260.0f, textWidth - 24.0f),
                                                           std::move(onOpenTone)));
                }
                else
                {
                    for (const auto& member : entry.items)
                    {
                        appendItemRow(member, true);
                    }
                }
            }
        }

        if (entries.size() > ui.shownRows)
        {
            rows.push_back(FixedHeight(30, Row({action(
                                                    "Show more",
                                                    [this](el::rect) { ShowMoreLibraryRows(kRowsPerPage); },
                                                    100.0f),
                                                Stretch()})));
        }

        // The audition bar lies over the foot of the list: its last rows scroll clear of it.
        if (mAudition)
        {
            rows.push_back(VGap(kAuditionFootPad));
        }

        return Col(rows);
    }

    putSummary(selectAllBtn, lm::Summary(filtered.size(), all.size(), false));

    if (filtered.empty())
    {
        rows.push_back(
            FixedHeight(40, Middle(text("No resources match the current filters.", 11.5f, mTheme.TextMuted()))));
    }

    std::size_t shown = 0;

    for (const auto& item : filtered)
    {
        if (shown++ >= ui.shownRows)
        {
            break;
        }

        appendItemRow(item, false);
    }

    if (filtered.size() > ui.shownRows)
    {
        rows.push_back(FixedHeight(30, Row({action(
                                                "Show more",
                                                [this](el::rect) { ShowMoreLibraryRows(kRowsPerPage); },
                                                100.0f),
                                            Stretch()})));
    }

    if (mAudition)
    {
        rows.push_back(VGap(kAuditionFootPad));
    }

    (void)textWidth;
    return Col(rows);
}

void Shell::ShowMoreLibraryRows(std::size_t more)
{
    auto& ui = mLibraryManager;
    ui.shownRows += more;

    // The list is about to be longer: the rows in view stay where they are.
    if (const auto anchor = ui.scroll.lock())
    {
        anchor->Hold();
    }

    if (ui.results)
    {
        Fill(*ui.results, BuildLibraryResults(ui.textWidth));
        mSession.View().layout();
        mSession.View().refresh();
        return;
    }

    Mark(kPage);
}

void Shell::RefreshLibraryResults()
{
    if (mLibraryManager.refillPosted || !mLibraryManager.results)
    {
        return;
    }

    mLibraryManager.refillPosted = true;
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
        if (!alive.lock())
        {
            return;
        }

        mLibraryManager.refillPosted = false;

        if (((mPage == Page::Tones && mTonesSection == TonesSection::Resources) ||
             (mPage == Page::Settings && mSettingsSection == SettingsSection::Library)) &&
            mLibraryManager.results)
        {
            // Rows may have come or gone (an import, a delete): the ones in view stay put.
            if (const auto anchor = mLibraryManager.scroll.lock())
            {
                anchor->Hold();
            }

            Fill(*mLibraryManager.results, BuildLibraryResults(mLibraryManager.textWidth));
            mSession.View().layout();
            mSession.View().refresh();
        }
    });
}

namespace
{
std::string LowercaseCopy(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

bool ContainsInsensitive(const std::string& haystack, const std::string& needleLower)
{
    return needleLower.empty() || LowercaseCopy(haystack).find(needleLower) != std::string::npos;
}

template <typename Fn>
bool AnyNodeInState(const guitarfx::uiclient::ClientState& state, Fn&& pred)
{
    const auto checkGraph = [&pred](const guitarfx::SignalGraph& graph) {
        return std::any_of(graph.nodes.begin(), graph.nodes.end(), pred);
    };

    if (state.activePreset)
    {
        if (checkGraph(state.activePreset->graph))
        {
            return true;
        }

        for (const auto& scene : state.activePreset->scenes)
        {
            if (checkGraph(scene.graph))
            {
                return true;
            }
        }
    }

    return checkGraph(state.globalChain.preChainGraph) || checkGraph(state.globalChain.postChainGraph);
}

bool IsCompositeInUse(const guitarfx::uiclient::ClientState& state, const std::string& compositeId)
{
    const std::string prefixed = "composite:" + compositeId;
    const auto matches = [&](const std::string& type) { return type == compositeId || type == prefixed; };

    if (AnyNodeInState(state, [&](const guitarfx::GraphNode& node) { return matches(node.type); }))
    {
        return true;
    }

    for (const auto& other : state.composites)
    {
        if (other.id == compositeId)
        {
            continue;
        }

        if (std::any_of(other.innerEffectTypes.begin(), other.innerEffectTypes.end(), matches))
        {
            return true;
        }
    }

    return false;
}

bool IsBlendInUse(const guitarfx::uiclient::ClientState& state, const std::string& blendId)
{
    const auto nodeUsesBlend = [&](const guitarfx::GraphNode& node) {
        if (node.type != guitarfx::EffectGuids::kAmpNamBlend && node.type != "amp_nam_blend")
        {
            return false;
        }

        const auto it = node.config.find("blendId");
        return it != node.config.end() && it->second == blendId;
    };

    if (AnyNodeInState(state, nodeUsesBlend))
    {
        return true;
    }

    for (const auto& comp : state.composites)
    {
        if (std::find(comp.innerBlendIds.begin(), comp.innerBlendIds.end(), blendId) != comp.innerBlendIds.end())
        {
            return true;
        }
    }

    return false;
}

bool IsLayoutInUse(const guitarfx::uiclient::ClientState& state, const guitarfx::uiclient::LayoutLibraryEntry& entry)
{
    const auto rules = guitarfx::uiclient::ParseLayoutPreferenceRules(state.appSettings);

    for (const auto& rule : rules)
    {
        if (rule.layoutId == entry.layoutId)
        {
            return true;
        }
    }

    if (entry.isDefault)
    {
        const auto& effectType = entry.layout.effectType;
        const auto& blendId = entry.layout.blendId;
        const auto nodeUsesLayout = [&](const guitarfx::GraphNode& node) {
            if (node.type != effectType)
            {
                return false;
            }

            if (!blendId.empty())
            {
                const auto it = node.config.find("blendId");
                if (it == node.config.end() || it->second != blendId)
                {
                    return false;
                }
            }

            return true;
        };

        if (AnyNodeInState(state, nodeUsesLayout))
        {
            return true;
        }
    }

    return false;
}
} // namespace

Ptr Shell::BuildLibraryAdvancedSection(float textWidth)
{
    using guitarfx::uiclient::Feature;
    using guitarfx::uiclient::IsFeatureEnabled;

    auto& ui = mLibraryManager;
    std::vector<Ptr> column;

    // Only show sub-tabs whose feature flag is enabled, matching the web UI's settings/features.ts.
    struct SubTab
    {
        int id; // 0 = composites, 1 = blends, 2 = layouts
        std::string label;
    };

    std::vector<SubTab> tabs;

    if (IsFeatureEnabled(mState, Feature::CompositeEffects))
    {
        tabs.push_back({0, "Composite Effects"});
    }

    if (IsFeatureEnabled(mState, Feature::BlendTools))
    {
        tabs.push_back({1, "Blends"});
    }

    if (IsFeatureEnabled(mState, Feature::EffectLayouts))
    {
        tabs.push_back({2, "Effect Layouts"});
    }

    if (tabs.empty())
    {
        auto empty = std::make_shared<Text>(
            mTheme, "Enable Composite Effects, Blend Tools, or Effect Layout Editor in Features to manage them here.",
            11.5f);
        empty->Colour(mTheme.TextMuted());
        return Rounded(mTheme.Card(), 8.0f, Pad(16, 14, 16, 14, FixedHeight(36, Middle(empty))));
    }

    int selectedIdx = 0;

    for (std::size_t i = 0; i < tabs.size(); ++i)
    {
        if (tabs[i].id == mLibraryAdvancedTab)
        {
            selectedIdx = static_cast<int>(i);
            break;
        }
    }

    mLibraryAdvancedTab = tabs[static_cast<std::size_t>(selectedIdx)].id;

    std::vector<std::string> tabLabels;
    for (const auto& t : tabs)
    {
        tabLabels.push_back(t.label);
    }

    auto switcher = std::make_shared<Segmented>(mTheme, std::move(tabLabels), 130.0f);
    switcher->Select(selectedIdx);
    switcher->onSelect = [this, tabs](int index) {
        if (index >= 0 && static_cast<std::size_t>(index) < tabs.size())
        {
            mLibraryAdvancedTab = tabs[static_cast<std::size_t>(index)].id;
            mLibraryManager.advancedQuery.clear();

            if (mLibraryManager.advancedSearchBox)
            {
                mLibraryManager.advancedSearchBox->set_text("");
            }

            Mark(kPage);
        }
    };
    column.push_back(FixedHeight(30, Row({FixedWidth(static_cast<float>(tabs.size()) * 132.0f, switcher), Stretch()})));
    column.push_back(VGap(12));

    if (!ui.advancedSearchBox)
    {
        auto [element, box] = el::input_box("Search\xE2\x80\xA6", Font(Weight::Regular), 1.0f);
        ui.advancedSearchBox = box;
        ui.advancedSearchElement = el::share(std::move(element));
        ui.advancedSearchBox->on_text = [this](std::string_view typed) {
            mLibraryManager.advancedQuery = std::string(typed);

            if (mLibraryManager.advancedResults)
            {
                Fill(*mLibraryManager.advancedResults, BuildLibraryAdvancedResults(mLibraryManager.textWidth));
                mSession.View().layout();
                mSession.View().refresh();
            }
        };
        ui.advancedSearchBox->on_enter = [this](std::string_view typed) {
            mLibraryManager.advancedQuery = std::string(typed);

            if (mLibraryManager.advancedResults)
            {
                Fill(*mLibraryManager.advancedResults, BuildLibraryAdvancedResults(mLibraryManager.textWidth));
                mSession.View().layout();
                mSession.View().refresh();
            }

            return true;
        };
    }

    auto search = Over(PadXY(10, 0, Middle(ui.advancedSearchElement)),
                       el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));

    if (mLibraryAdvancedTab == 0)
    {
        auto newBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        newBtn->Size(118, 32).Label("+ New Composite", 11.5f);
        newBtn->onClick = [this] { StartNewComposite(); };

        auto fromChainBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        fromChainBtn->Size(124, 32).Label("Save Preset As…", 11.5f);
        fromChainBtn->Tooltip("Save the current preset's signal chain as a composite effect");
        fromChainBtn->onClick = [this] { SaveCurrentPresetAsComposite(); };

        column.push_back(FixedHeight(32, Row({Stretch(search, 1.0), HGap(8), newBtn, HGap(6), fromChainBtn})));
    }
    else
    {
        column.push_back(FixedHeight(32, search));
    }

    column.push_back(VGap(10));

    ui.textWidth = textWidth;
    ui.advancedResults = MakeSlot();
    Fill(*ui.advancedResults, BuildLibraryAdvancedResults(textWidth));
    column.push_back(ui.advancedResults);

    return Rounded(mTheme.Card(), 8.0f, Pad(16, 14, 16, 14, Col(column)));
}

Ptr Shell::BuildLibraryAdvancedResults(float textWidth)
{
    auto& ui = mLibraryManager;
    const std::string queryLower = LowercaseCopy(ui.advancedQuery);
    std::vector<Ptr> rows;
    const auto text = [this](const std::string& value, float size, el::color colour, Weight weight = Weight::Regular) {
        auto t = std::make_shared<Text>(mTheme, value, size, weight);
        t->Colour(colour);
        return t;
    };
    const auto rule = [this] { return FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())); };
    const auto titleRow = [&](const std::string& name, bool used) {
        std::vector<Ptr> cells{text(name, 12.5f, mTheme.Text(), Weight::SemiBold)};

        if (used)
        {
            auto pill = text("IN USE", 9.0f, mTheme.Accent(), Weight::SemiBold);
            pill->Fixed(true);
            cells.push_back(HGap(8));
            cells.push_back(pill);
        }

        cells.push_back(Stretch());
        return FixedHeight(18, Row(cells));
    };
    const auto deleteButton = [this](bool used, std::function<void()> onConfirm) {
        auto del = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        del->Size(68, 26).Label("Delete", 11.0f).Disabled(used);
        del->Tooltip(used ? "In use — remove from presets or signal chain before deleting" : "Delete");
        del->onClick = std::move(onConfirm);
        return del;
    };

    const auto nameLess = [](const std::string& a, const std::string& b) {
        return LowercaseCopy(a) < LowercaseCopy(b);
    };

    if (mLibraryAdvancedTab == 0)
    {
        // Composite Effects
        std::vector<const guitarfx::uiclient::CompositeSummary*> filtered;

        for (const auto& c : mState.composites)
        {
            if (ContainsInsensitive(c.name + " " + c.category + " " + c.description, queryLower))
            {
                filtered.push_back(&c);
            }
        }

        std::sort(filtered.begin(), filtered.end(), [&](const auto* a, const auto* b) {
            const std::string& na = a->name.empty() ? a->id : a->name;
            const std::string& nb = b->name.empty() ? b->id : b->name;
            if (LowercaseCopy(na) != LowercaseCopy(nb))
                return nameLess(na, nb);
            return a->id < b->id;
        });

        if (filtered.empty())
        {
            rows.push_back(FixedHeight(
                44, Middle(text(queryLower.empty() ? "No composite effects defined yet. Click + New Composite or save any preset as a composite."
                                                   : "No composite effects match your search.",
                                11.5f, mTheme.TextMuted()))));
        }

        for (const auto* c : filtered)
        {
            const bool used = IsCompositeInUse(mState, c->id);
            const std::size_t resCount = c->definition.exposedResources.size();
            std::string meta = (c->category.empty() ? std::string("custom") : c->category) + " \xC2\xB7 " +
                               std::to_string(c->effectCount) + " effects \xC2\xB7 " + std::to_string(c->paramCount) +
                               " params" +
                               (resCount > 0 ? (" \xC2\xB7 " + std::to_string(resCount) + " resources") : std::string());
            std::vector<Ptr> info{titleRow(c->name, used), FixedHeight(16, text(meta, 11.0f, mTheme.TextSecondary()))};

            if (!c->description.empty())
            {
                info.push_back(FixedHeight(16, text(c->description, 10.5f, mTheme.TextMuted())));
            }

            const std::string id = c->id;
            const std::string name = c->name;
            auto editBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            editBtn->Size(56, 26).Label("Edit", 11.0f);
            editBtn->onClick = [this, id] { OpenCompositeForEdit(id); };

            auto cloneBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            cloneBtn->Size(60, 26).Label("Clone", 11.0f);
            cloneBtn->onClick = [this, id] { CloneComposite(id); };

            auto del = deleteButton(used, [this, id, name] {
                OpenConfirm("Delete Composite Effect", "Delete \"" + name + "\"? This cannot be undone.", "Delete",
                            [this, id] { mSession.Commands().DeleteCompositeDefinition(id); });
            });
            rows.push_back(Pad(0, 6, 0, 6,
                               Row({Stretch(Col(info), 1.0), HGap(8), Middle(editBtn), HGap(6), Middle(cloneBtn),
                                    HGap(6), Middle(del)})));
            rows.push_back(rule());
        }
    }
    else if (mLibraryAdvancedTab == 1)
    {
        // Blends
        std::vector<const guitarfx::uiclient::BlendSummary*> filtered;

        for (const auto& b : mState.blends)
        {
            if (ContainsInsensitive(b.name + " " + b.category + " " + b.toneGroupTitle, queryLower))
            {
                filtered.push_back(&b);
            }
        }

        std::sort(filtered.begin(), filtered.end(), [&](const auto* a, const auto* b) {
            const std::string& na = a->name.empty() ? a->id : a->name;
            const std::string& nb = b->name.empty() ? b->id : b->name;
            if (LowercaseCopy(na) != LowercaseCopy(nb))
                return nameLess(na, nb);
            return a->id < b->id;
        });

        if (filtered.empty())
        {
            rows.push_back(FixedHeight(
                44, Middle(text(queryLower.empty() ? "No blends defined yet." : "No blends match your search.", 11.5f,
                                mTheme.TextMuted()))));
        }

        for (const auto* b : filtered)
        {
            const bool used = IsBlendInUse(mState, b->id);
            std::string meta = (b->factory ? std::string("Factory \xC2\xB7 ") : std::string()) +
                               (b->category.empty() ? std::string("amp") : b->category) + " \xC2\xB7 " +
                               std::to_string(b->modelCount) + " models \xC2\xB7 " +
                               std::to_string(b->parameters.size()) + " params \xC2\xB7 " + b->blendMode;
            std::vector<Ptr> info{titleRow(b->name.empty() ? b->id : b->name, used),
                                  FixedHeight(16, text(meta, 11.0f, mTheme.TextSecondary()))};

            if (!b->toneGroupTitle.empty())
            {
                info.push_back(FixedHeight(16, text(b->toneGroupTitle, 10.5f, mTheme.TextMuted())));
            }

            std::vector<Ptr> rowCells{Stretch(Col(info), 1.0)};

            if (!b->factory)
            {
                const std::string id = b->id;
                const std::string name = b->name.empty() ? b->id : b->name;
                auto del = deleteButton(used, [this, id, name] {
                    OpenConfirm("Delete Blend", "Delete blend \"" + name + "\"? This cannot be undone.", "Delete",
                                [this, id] { mSession.Commands().DeleteBlendDefinition(id); });
                });
                rowCells.push_back(HGap(12));
                rowCells.push_back(Middle(del));
            }

            rows.push_back(Pad(0, 6, 0, 6, Row(rowCells)));
            rows.push_back(rule());
        }
    }
    else
    {
        // Effect Layouts
        std::vector<const guitarfx::uiclient::LayoutLibraryEntry*> filtered;

        for (const auto& [key, entries] : mState.layouts.library.byEffectType)
        {
            for (const auto& entry : entries)
            {
                const auto& l = entry.layout;
                const auto* info = mState.FindEffectType(l.effectType);
                const std::string effectName = info != nullptr ? info->name : l.effectType;

                if (ContainsInsensitive(key + " " + l.name + " " + l.effectType + " " + effectName, queryLower))
                {
                    filtered.push_back(&entry);
                }
            }
        }

        std::sort(filtered.begin(), filtered.end(), [&](const auto* a, const auto* b) {
            const std::string na = a->layout.name.empty() ? std::string("(Unnamed)") : a->layout.name;
            const std::string nb = b->layout.name.empty() ? std::string("(Unnamed)") : b->layout.name;
            if (LowercaseCopy(na) != LowercaseCopy(nb))
                return nameLess(na, nb);
            return a->layoutId < b->layoutId;
        });

        if (filtered.empty())
        {
            rows.push_back(FixedHeight(
                44, Middle(text(queryLower.empty() ? "No effect layouts defined yet."
                                                   : "No layouts match your search.",
                                11.5f, mTheme.TextMuted()))));
        }

        for (const auto* entry : filtered)
        {
            const auto& l = entry->layout;
            const auto* info = mState.FindEffectType(l.effectType);
            const std::string effectName = info != nullptr ? info->name : l.effectType;
            const std::string layoutName = l.name.empty() ? std::string("(Unnamed)") : l.name;
            const bool used = IsLayoutInUse(mState, *entry);
            char dims[48];
            std::snprintf(dims, sizeof(dims), "%d\xC3\x97%d", static_cast<int>(std::round(l.dimensions.width)),
                          static_cast<int>(std::round(l.dimensions.height)));
            std::string meta = effectName + (l.blendId.empty() ? std::string() : " \xE2\x80\x94 blend: " + l.blendId) +
                               " \xC2\xB7 " + std::to_string(l.controls.size()) + " controls \xC2\xB7 " + dims +
                               (entry->isDefault ? " \xC2\xB7 Default" : "") +
                               (entry->isFactory ? " \xC2\xB7 Factory" : "");
            std::vector<Ptr> col{titleRow(layoutName, used),
                                 FixedHeight(16, text(meta, 11.0f, mTheme.TextSecondary()))};

            std::vector<Ptr> rowCells{Stretch(Col(col), 1.0)};

            if (!entry->isFactory)
            {
                const std::string effectType = l.effectType;
                const std::string blendId = l.blendId;
                const std::string layoutId = entry->layoutId;
                auto del = deleteButton(used, [this, effectType, blendId, layoutId, layoutName] {
                    OpenConfirm("Delete Layout", "Delete layout \"" + layoutName + "\"? This cannot be undone.",
                                "Delete", [this, effectType, blendId, layoutId] {
                                    mSession.Commands().DeleteEffectLayout(effectType, blendId, layoutId);
                                });
                });
                rowCells.push_back(HGap(12));
                rowCells.push_back(Middle(del));
            }

            rows.push_back(Pad(0, 6, 0, 6, Row(rowCells)));
            rows.push_back(rule());
        }
    }

    (void)textWidth;
    return Col(rows);
}

// ── Preset-Backed Composite Effect Editor ────────────────────────────────────

namespace
{
std::string FormatCompactDouble(double v)
{
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%.4g", v);
    return buf;
}

std::string JoinTags(const std::vector<std::string>& tags)
{
    std::string out;
    for (std::size_t i = 0; i < tags.size(); ++i)
    {
        if (i > 0) out += ", ";
        out += tags[i];
    }
    return out;
}

std::vector<std::string> SplitTags(const std::string& raw)
{
    std::vector<std::string> out;
    std::size_t pos = 0;
    while (pos < raw.size())
    {
        const std::size_t comma = raw.find(',', pos);
        std::string part = raw.substr(pos, comma == std::string::npos ? std::string::npos : comma - pos);
        const auto first = part.find_first_not_of(" \t\r\n");
        if (first != std::string::npos)
        {
            const auto last = part.find_last_not_of(" \t\r\n");
            out.push_back(part.substr(first, last - first + 1));
        }
        if (comma == std::string::npos) break;
        pos = comma + 1;
    }
    return out;
}
} // namespace

void Shell::StartNewComposite()
{
    mCompositeEditorTab = 0;
    mSession.Commands().NewComposite();
    ShowPage(Page::Chain);
    Mark(kPage | kChain);
}

void Shell::OpenCompositeForEdit(const std::string& id)
{
    mCompositeEditorTab = 0;
    mSession.Commands().OpenCompositeForEdit(id);
    ShowPage(Page::Chain);
    Mark(kPage | kChain);
}

void Shell::CloneComposite(const std::string& id)
{
    mCompositeEditorTab = 0;
    mSession.Commands().CloneComposite(id);
    ShowPage(Page::Chain);
    Mark(kPage | kChain);
}

void Shell::SaveCurrentPresetAsComposite()
{
    if (!mState.activePreset)
    {
        ShowToast("No active preset", "Load or build a signal chain first.", true);
        return;
    }

    const auto& srcGraph =
        !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph : mState.activePreset->graph;
    int effectCount = 0;
    for (const auto& n : srcGraph.nodes)
    {
        if (n.type != guitarfx::kNodeTypeInput && n.type != guitarfx::kNodeTypeOutput) ++effectCount;
    }

    if (effectCount == 0)
    {
        ShowToast("Signal chain is empty", "Add at least one effect before saving as a composite.", true);
        return;
    }

    guitarfx::CompositeEffectDefinition meta;
    const bool alreadyComp = mState.activePreset->composite.has_value();
    meta.id = alreadyComp ? mState.activePreset->id : std::string();
    meta.name = alreadyComp ? mState.activePreset->name
                            : (mState.activePreset->name.empty() ? "New Composite Effect"
                                                                 : (mState.activePreset->name + " Composite"));
    meta.category = alreadyComp ? mState.activePreset->composite->effectCategory : "channel";
    meta.description = mState.activePreset->description;
    meta.author = mState.activePreset->author;
    meta.tags = mState.activePreset->tags;
    if (alreadyComp)
    {
        meta.exposedParams = mState.activePreset->composite->exposedParams;
        meta.exposedResources = mState.activePreset->composite->exposedResources;
    }

    mCompositeEditorTab = 1;
    mSession.Commands().SaveActiveAsComposite(meta, !alreadyComp);
    OpenCompositeEditorSettings();
    ShowToast("Saved as Composite Effect", meta.name, false);
}

void Shell::SaveActiveCompositePreset(bool saveAsNew)
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        return;
    }

    const auto& preset = *mState.activePreset;
    const auto& spec = *preset.composite;

    std::set<std::string> seenParams;
    for (const auto& ep : spec.exposedParams)
    {
        if (ep.paramId.empty())
        {
            ShowToast("Cannot save composite", "Every exposed parameter needs a Param ID.", true);
            return;
        }
        if (!seenParams.insert(ep.paramId).second)
        {
            ShowToast("Cannot save composite", "Duplicate exposed parameter ID: " + ep.paramId, true);
            return;
        }
    }

    std::set<std::string> seenRes;
    for (const auto& er : spec.exposedResources)
    {
        if (er.resourceId.empty())
        {
            ShowToast("Cannot save composite", "Every exposed resource needs a Resource ID.", true);
            return;
        }
        if (!seenRes.insert(er.resourceId).second)
        {
            ShowToast("Cannot save composite", "Duplicate exposed resource ID: " + er.resourceId, true);
            return;
        }
    }

    guitarfx::CompositeEffectDefinition meta;
    meta.id = saveAsNew ? std::string() : preset.id;
    meta.name = preset.name.empty() ? "Untitled" : preset.name;
    meta.category = spec.effectCategory.empty() ? "channel" : spec.effectCategory;
    meta.description = preset.description;
    meta.author = preset.author;
    meta.tags = preset.tags;
    meta.exposedParams = spec.exposedParams;
    meta.exposedResources = spec.exposedResources;

    mSession.Commands().SaveActiveAsComposite(meta, saveAsNew);
    ShowToast("Composite saved", meta.name, false);
}

void Shell::OpenCompositeEditorSettings()
{
    mCompositeEditorTab = 1;
    ShowPage(Page::Effect);
    Mark(kPage | kChain);
}

Ptr Shell::BuildMainEffectView()
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        mCompositeEditorTab = 0;
        return BuildEffectPage();
    }

    if (mCompositeEditorTab == 1)
    {
        const float width = std::max(520.0f, ViewSize().x - (mWide ? 110.0f : 48.0f));
        return Dressed(
            mTheme, mTheme.Background(), &Backdrops::main,
            VScroll(Pad(20, 14, 20, 14,
                        Rounded(mTheme.Card(), 8.0f, Pad(16, 14, 16, 14, BuildCompositeEditorView(width - 72.0f))))));
    }

    return BuildEffectPage();
}

void Shell::OpenCompositeLayoutDesigner()
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        return;
    }

    const std::string& id = mState.activePreset->id;
    const bool inLibrary =
        std::any_of(mState.composites.begin(), mState.composites.end(), [&](const auto& c) { return c.id == id; });

    if (!inLibrary)
    {
        ShowToast("Save composite first",
                  "Save the composite so its exposed controls are registered, then design its layout.", true);
        return;
    }

    const std::string effectType = "composite:" + id;
    const auto entries = guitarfx::uiclient::AvailableLayoutEntries(mState.layouts.library, effectType, {});
    const guitarfx::uiclient::LayoutLibraryEntry* chosen = nullptr;

    for (const auto* e : entries)
    {
        if (e->isDefault)
        {
            chosen = e;
            break;
        }
    }

    if (chosen == nullptr && !entries.empty())
    {
        chosen = entries.front();
    }

    if (chosen != nullptr)
    {
        OpenLayoutEditorForEffectType(effectType, LayoutEditorStart::Edit, chosen->layoutId);
    }
    else
    {
        OpenLayoutEditorForEffectType(effectType, LayoutEditorStart::New);
    }
}

Ptr Shell::BuildCompositeEditorView(float textWidth)
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        return VGap(0);
    }

    const auto& preset = *mState.activePreset;
    const auto& spec = *preset.composite;
    const auto& graph = !preset.scenes.empty() ? preset.scenes.front().graph : preset.graph;

    const auto text = [this](const std::string& value, float size, el::color colour, Weight weight = Weight::Regular) {
        auto t = std::make_shared<Text>(mTheme, value, size, weight);
        t->Colour(colour);
        return t;
    };
    const auto rule = [this] { return FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())); };
    const auto fieldRow = [&](const std::string& label, const std::string& value, const std::string& placeholder,
                              std::function<void(el::rect)> onClick) {
        auto lbl = FixedWidth(92, Middle(text(label, 11.5f, mTheme.TextSecondary())));
        auto btn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        btn->Size(std::max(180.0f, textWidth - 130.0f), 26).Label(value.empty() ? placeholder : value, 11.5f);
        btn->onClick = [btnPtr = btn.get(), cb = std::move(onClick)] { cb(btnPtr->Bounds()); };
        return FixedHeight(30, Row({lbl, HGap(8), Middle(btn), Stretch()}));
    };

    std::vector<Ptr> col;

    auto heading = text("Composite: " + preset.name, 13.5f, mTheme.Text(), Weight::SemiBold);
    auto layoutBtn = std::make_shared<IconButton>(mTheme, mIcons, "layout", IconButton::Look::Boxed);
    layoutBtn->Size(82, 26).Label("Design", 11.0f);
    layoutBtn->Tooltip("Design a custom layout for this composite");
    layoutBtn->onClick = [this] { OpenCompositeLayoutDesigner(); };

    col.push_back(FixedHeight(32, Row({Middle(heading), Stretch(), Middle(layoutBtn)})));
    col.push_back(VGap(8));
    col.push_back(rule());
    col.push_back(VGap(10));

    col.push_back(fieldRow("Name", preset.name, "Composite name", [this](el::rect) {
        if (!mState.activePreset || !mState.activePreset->composite) return;
        OpenPrompt("Composite Name", mState.activePreset->name, "Set", {.placeholder = "Effect name"},
                   [this](const std::string& val) {
                       if (mState.activePreset && mState.activePreset->composite && !val.empty())
                       {
                           mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, val);
                       }
                   });
    }));

    static const std::vector<std::pair<std::string, std::string>> kCategories{
        {"channel", "Channel Strip"}, {"amp", "Amplifier"},       {"cab", "Cabinet"},
        {"dynamics", "Dynamics"},     {"eq", "Equalizer"},        {"modulation", "Modulation"},
        {"delay", "Delay"},           {"reverb", "Reverb"},       {"utility", "Utility"}};
    std::string catLabel = spec.effectCategory.empty() ? "Channel Strip" : spec.effectCategory;
    for (const auto& [k, lbl] : kCategories)
    {
        if (k == spec.effectCategory) catLabel = lbl;
    }
    col.push_back(fieldRow("FX Category", catLabel, "Category", [this](el::rect anchor) {
        std::vector<MenuItem> items;
        for (const auto& [k, lbl] : kCategories)
        {
            items.push_back({lbl, mState.activePreset && mState.activePreset->composite &&
                                      mState.activePreset->composite->effectCategory == k,
                             false, [this, k] {
                                 if (mState.activePreset && mState.activePreset->composite)
                                 {
                                     auto next = *mState.activePreset->composite;
                                     next.effectCategory = k;
                                     mSession.Commands().UpdateActiveCompositeSpec(next);
                                 }
                             }});
        }
        OpenDropdown(anchor, std::move(items), 160.0f);
    }));

    col.push_back(fieldRow("Description", preset.description, "(Optional description)", [this](el::rect) {
        if (!mState.activePreset || !mState.activePreset->composite) return;
        OpenPrompt("Description", mState.activePreset->description, "Set", {.placeholder = "Description"},
                   [this](const std::string& val) {
                       if (mState.activePreset && mState.activePreset->composite)
                       {
                           mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, {}, val);
                       }
                   });
    }));

    col.push_back(fieldRow("Author", preset.author, "(Optional author)", [this](el::rect) {
        if (!mState.activePreset || !mState.activePreset->composite) return;
        OpenPrompt("Author", mState.activePreset->author, "Set", {.placeholder = "Author name"},
                   [this](const std::string& val) {
                       if (mState.activePreset && mState.activePreset->composite)
                       {
                           mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, {}, {}, val);
                       }
                   });
    }));

    col.push_back(fieldRow("Tags", JoinTags(preset.tags), "(Comma-separated tags)", [this](el::rect) {
        if (!mState.activePreset || !mState.activePreset->composite) return;
        OpenPrompt("Tags", JoinTags(mState.activePreset->tags), "Set", {.placeholder = "tag1, tag2"},
                   [this](const std::string& val) {
                       if (mState.activePreset && mState.activePreset->composite)
                       {
                           auto tags = SplitTags(val);
                           mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, {}, {}, {}, &tags);
                       }
                   });
    }));

    col.push_back(VGap(10));
    col.push_back(rule());
    col.push_back(VGap(10));

    // ── Exposed Parameters ──
    auto epHeader = text("Exposed Parameters (" + std::to_string(spec.exposedParams.size()) + ")", 12.5f,
                         mTheme.Text(), Weight::SemiBold);
    auto addEpBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    addEpBtn->Size(132, 24).Label("+ Expose Parameter", 11.0f);
    addEpBtn->onClick = [this] {
        if (!mState.activePreset || !mState.activePreset->composite) return;
        auto next = *mState.activePreset->composite;
        const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                             : mState.activePreset->graph;
        guitarfx::ExposedParameter ep;
        ep.paramId = "param" + std::to_string(next.exposedParams.size() + 1);
        ep.displayName = "Parameter";
        ep.curve = "linear";
        for (const auto& n : g.nodes)
        {
            if (n.type != guitarfx::kNodeTypeInput && n.type != guitarfx::kNodeTypeOutput)
            {
                ep.nodeId = n.id;
                if (const auto* info = mState.FindEffectType(n.type); info && !info->parameters.empty())
                {
                    const auto& p = info->parameters.front();
                    ep.nodeParamKey = p.key;
                    ep.displayName = p.name;
                    ep.minValue = p.minValue;
                    ep.maxValue = p.maxValue;
                    ep.defaultValue = p.defaultValue;
                    ep.unit = p.unit;
                }
                break;
            }
        }
        next.exposedParams.push_back(std::move(ep));
        mSession.Commands().UpdateActiveCompositeSpec(next);
    };
    col.push_back(FixedHeight(28, Row({Middle(epHeader), Stretch(), Middle(addEpBtn)})));
    col.push_back(VGap(6));

    for (std::size_t idx = 0; idx < spec.exposedParams.size(); ++idx)
    {
        const auto& ep = spec.exposedParams[idx];
        const auto* targetNode = graph.FindNode(ep.nodeId);
        const std::string nodeLabel =
            targetNode != nullptr ? guitarfx::uiclient::NodeDisplayName(mState, *targetNode)
                                  : (ep.nodeId.empty() ? "Select node" : (ep.nodeId + " (missing)"));
        const std::string paramLabel = ep.nodeParamKey.empty() ? "Select param" : ep.nodeParamKey;

        auto idBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        idBtn->Size(84, 24).Label(ep.paramId.empty() ? "id" : ep.paramId, 10.5f);
        idBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size()) return;
            OpenPrompt("Parameter ID", mState.activePreset->composite->exposedParams[idx].paramId, "Set", {},
                       [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedParams.size()) return;
                           auto next = *mState.activePreset->composite;
                           next.exposedParams[idx].paramId = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nameBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nameBtn->Size(96, 24).Label(ep.displayName.empty() ? "Label" : ep.displayName, 10.5f);
        nameBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size()) return;
            OpenPrompt("Display Name", mState.activePreset->composite->exposedParams[idx].displayName, "Set", {},
                       [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedParams.size()) return;
                           auto next = *mState.activePreset->composite;
                           next.exposedParams[idx].displayName = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nodeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nodeBtn->Size(116, 24).Label(nodeLabel, 10.5f);
        nodeBtn->onClick = [this, idx, b = nodeBtn.get()] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size()) return;
            const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                                 : mState.activePreset->graph;
            std::vector<MenuItem> items;
            for (const auto& n : g.nodes)
            {
                if (n.type == guitarfx::kNodeTypeInput || n.type == guitarfx::kNodeTypeOutput) continue;
                const std::string nid = n.id;
                const std::string ntype = n.type;
                items.push_back({guitarfx::uiclient::NodeDisplayName(mState, n) + " (" + nid + ")",
                                 mState.activePreset->composite->exposedParams[idx].nodeId == nid, false,
                                 [this, idx, nid, ntype] {
                                     if (!mState.activePreset || !mState.activePreset->composite ||
                                         idx >= mState.activePreset->composite->exposedParams.size()) return;
                                     auto next = *mState.activePreset->composite;
                                     auto& row = next.exposedParams[idx];
                                     row.nodeId = nid;
                                     if (const auto* info = mState.FindEffectType(ntype); info && !info->parameters.empty())
                                     {
                                         const auto& p = info->parameters.front();
                                         row.nodeParamKey = p.key;
                                         row.displayName = p.name;
                                         row.minValue = p.minValue;
                                         row.maxValue = p.maxValue;
                                         row.defaultValue = p.defaultValue;
                                         row.unit = p.unit;
                                     }
                                     mSession.Commands().UpdateActiveCompositeSpec(next);
                                 }});
            }
            if (!items.empty()) OpenDropdown(b->Bounds(), std::move(items), 200.0f);
        };

        auto paramBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        paramBtn->Size(108, 24).Label(paramLabel, 10.5f);
        paramBtn->onClick = [this, idx, b = paramBtn.get()] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size()) return;
            const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                                 : mState.activePreset->graph;
            const auto* tn = g.FindNode(mState.activePreset->composite->exposedParams[idx].nodeId);
            if (!tn) return;
            std::vector<MenuItem> items;
            if (const auto* info = mState.FindEffectType(tn->type))
            {
                for (const auto& p : info->parameters)
                {
                    items.push_back({p.name + " (" + p.key + ")",
                                     mState.activePreset->composite->exposedParams[idx].nodeParamKey == p.key, false,
                                     [this, idx, p] {
                                         if (!mState.activePreset || !mState.activePreset->composite ||
                                             idx >= mState.activePreset->composite->exposedParams.size()) return;
                                         auto next = *mState.activePreset->composite;
                                         auto& row = next.exposedParams[idx];
                                         row.nodeParamKey = p.key;
                                         row.displayName = p.name;
                                         row.minValue = p.minValue;
                                         row.maxValue = p.maxValue;
                                         row.defaultValue = p.defaultValue;
                                         row.unit = p.unit;
                                         mSession.Commands().UpdateActiveCompositeSpec(next);
                                     }});
                }
            }
            if (!items.empty()) OpenDropdown(b->Bounds(), std::move(items), 200.0f);
        };

        const std::string rangeStr = FormatCompactDouble(ep.minValue) + ".." + FormatCompactDouble(ep.maxValue) +
                                     " [" + FormatCompactDouble(ep.defaultValue) + "]" +
                                     (ep.unit.empty() ? "" : (" " + ep.unit));
        auto rangeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        rangeBtn->Size(116, 24).Label(rangeStr, 10.0f);
        rangeBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size()) return;
            const auto& r = mState.activePreset->composite->exposedParams[idx];
            const std::string initial = FormatCompactDouble(r.minValue) + ", " + FormatCompactDouble(r.maxValue) +
                                        ", " + FormatCompactDouble(r.defaultValue);
            OpenPrompt("Range (min, max, default)", initial, "Set", {.placeholder = "0, 1, 0.5"},
                       [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedParams.size()) return;
                           auto next = *mState.activePreset->composite;
                           auto parts = SplitTags(val);
                           auto& row = next.exposedParams[idx];
                           try
                           {
                               if (parts.size() >= 1) row.minValue = std::stod(parts[0]);
                               if (parts.size() >= 2) row.maxValue = std::stod(parts[1]);
                               if (parts.size() >= 3) row.defaultValue = std::stod(parts[2]);
                           }
                           catch (...)
                           {
                           }
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto curveBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        curveBtn->Size(56, 24).Label(ep.curve.empty() ? "linear" : ep.curve, 10.5f);
        curveBtn->onClick = [this, idx, b = curveBtn.get()] {
            std::vector<MenuItem> items;
            for (const char* c : {"linear", "log", "exp"})
            {
                std::string cs = c;
                items.push_back({cs, mState.activePreset && mState.activePreset->composite &&
                                         idx < mState.activePreset->composite->exposedParams.size() &&
                                         mState.activePreset->composite->exposedParams[idx].curve == cs,
                                 false, [this, idx, cs] {
                                     if (!mState.activePreset || !mState.activePreset->composite ||
                                         idx >= mState.activePreset->composite->exposedParams.size()) return;
                                     auto next = *mState.activePreset->composite;
                                     next.exposedParams[idx].curve = cs;
                                     mSession.Commands().UpdateActiveCompositeSpec(next);
                                 }});
            }
            OpenDropdown(b->Bounds(), std::move(items), 100.0f);
        };

        auto upBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        upBtn->Size(24, 24).Label("\xE2\x86\x91", 11.0f).Disabled(idx == 0);
        upBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite || idx == 0 ||
                idx >= mState.activePreset->composite->exposedParams.size()) return;
            auto next = *mState.activePreset->composite;
            std::swap(next.exposedParams[idx - 1], next.exposedParams[idx]);
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        auto downBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        downBtn->Size(24, 24).Label("\xE2\x86\x93", 11.0f).Disabled(idx + 1 >= spec.exposedParams.size());
        downBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx + 1 >= mState.activePreset->composite->exposedParams.size()) return;
            auto next = *mState.activePreset->composite;
            std::swap(next.exposedParams[idx], next.exposedParams[idx + 1]);
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        auto rmBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        rmBtn->Size(24, 24).Label("\xC3\x97", 12.0f);
        rmBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size()) return;
            auto next = *mState.activePreset->composite;
            next.exposedParams.erase(next.exposedParams.begin() + static_cast<std::ptrdiff_t>(idx));
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        col.push_back(FixedHeight(28, Row({Middle(idBtn), HGap(4), Middle(nameBtn), HGap(4), Middle(nodeBtn), HGap(4),
                                           Middle(paramBtn), HGap(4), Middle(rangeBtn), HGap(4), Middle(curveBtn),
                                           Stretch(), Middle(upBtn), HGap(2), Middle(downBtn), HGap(4), Middle(rmBtn)})));
        col.push_back(VGap(4));
    }

    col.push_back(VGap(8));
    col.push_back(rule());
    col.push_back(VGap(8));

    // ── Exposed Resources ──
    auto erHeader = text("Exposed Resources (" + std::to_string(spec.exposedResources.size()) + ")", 12.5f,
                         mTheme.Text(), Weight::SemiBold);
    auto addErBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    addErBtn->Size(132, 24).Label("+ Expose Resource", 11.0f);
    addErBtn->onClick = [this] {
        if (!mState.activePreset || !mState.activePreset->composite) return;
        auto next = *mState.activePreset->composite;
        const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                             : mState.activePreset->graph;
        guitarfx::ExposedResource er;
        er.resourceId = "resource" + std::to_string(next.exposedResources.size() + 1);
        er.displayName = "Resource";
        er.resourceType = "nam";
        er.resourceIndex = 0;
        er.allowBrowseFile = true;
        for (const auto& n : g.nodes)
        {
            if (n.type == guitarfx::kNodeTypeInput || n.type == guitarfx::kNodeTypeOutput) continue;
            const auto* info = mState.FindEffectType(n.type);
            const std::string rt =
                info && !info->resourceType.empty()
                    ? info->resourceType
                    : (!n.resources.empty() ? n.resources.front().resourceType : std::string());
            if (!rt.empty() && rt != "plugin")
            {
                er.nodeId = n.id;
                er.resourceType = rt;
                er.displayName = rt == "nam" ? "Amp Model" : (rt == "ir" ? "Cabinet IR" : "Resource");
                break;
            }
        }
        next.exposedResources.push_back(std::move(er));
        mSession.Commands().UpdateActiveCompositeSpec(next);
    };
    col.push_back(FixedHeight(28, Row({Middle(erHeader), Stretch(), Middle(addErBtn)})));
    col.push_back(VGap(6));

    for (std::size_t idx = 0; idx < spec.exposedResources.size(); ++idx)
    {
        const auto& er = spec.exposedResources[idx];
        const auto* targetNode = graph.FindNode(er.nodeId);
        const std::string nodeLabel =
            targetNode != nullptr ? guitarfx::uiclient::NodeDisplayName(mState, *targetNode)
                                  : (er.nodeId.empty() ? "Select node" : (er.nodeId + " (missing)"));

        auto idBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        idBtn->Size(92, 24).Label(er.resourceId.empty() ? "id" : er.resourceId, 10.5f);
        idBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size()) return;
            OpenPrompt("Resource ID", mState.activePreset->composite->exposedResources[idx].resourceId, "Set", {},
                       [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedResources.size()) return;
                           auto next = *mState.activePreset->composite;
                           next.exposedResources[idx].resourceId = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nameBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nameBtn->Size(108, 24).Label(er.displayName.empty() ? "Label" : er.displayName, 10.5f);
        nameBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size()) return;
            OpenPrompt("Display Name", mState.activePreset->composite->exposedResources[idx].displayName, "Set", {},
                       [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedResources.size()) return;
                           auto next = *mState.activePreset->composite;
                           next.exposedResources[idx].displayName = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nodeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nodeBtn->Size(130, 24).Label(nodeLabel, 10.5f);
        nodeBtn->onClick = [this, idx, b = nodeBtn.get()] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size()) return;
            const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                                 : mState.activePreset->graph;
            std::vector<MenuItem> items;
            for (const auto& n : g.nodes)
            {
                if (n.type == guitarfx::kNodeTypeInput || n.type == guitarfx::kNodeTypeOutput) continue;
                const auto* info = mState.FindEffectType(n.type);
                const std::string rt =
                    info && !info->resourceType.empty()
                        ? info->resourceType
                        : (!n.resources.empty() ? n.resources.front().resourceType : std::string());
                if (rt.empty() || rt == "plugin") continue;
                const std::string nid = n.id;
                items.push_back({guitarfx::uiclient::NodeDisplayName(mState, n) + " (" + rt + ")",
                                 mState.activePreset->composite->exposedResources[idx].nodeId == nid, false,
                                 [this, idx, nid, rt] {
                                     if (!mState.activePreset || !mState.activePreset->composite ||
                                         idx >= mState.activePreset->composite->exposedResources.size()) return;
                                     auto next = *mState.activePreset->composite;
                                     next.exposedResources[idx].nodeId = nid;
                                     next.exposedResources[idx].resourceType = rt;
                                     mSession.Commands().UpdateActiveCompositeSpec(next);
                                 }});
            }
            if (!items.empty()) OpenDropdown(b->Bounds(), std::move(items), 200.0f);
        };

        auto slotBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        slotBtn->Size(64, 24).Label("Slot " + std::to_string(er.resourceIndex), 10.5f);
        slotBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size()) return;
            OpenPrompt("Inner Slot Index",
                       std::to_string(mState.activePreset->composite->exposedResources[idx].resourceIndex), "Set", {},
                       [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedResources.size()) return;
                           auto next = *mState.activePreset->composite;
                           try
                           {
                               next.exposedResources[idx].resourceIndex = std::max(0, std::stoi(val));
                           }
                           catch (...)
                           {
                           }
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto browseBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        browseBtn->Size(64, 24).Label("Browse", 10.5f).Lit(er.allowBrowseFile);
        browseBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size()) return;
            auto next = *mState.activePreset->composite;
            next.exposedResources[idx].allowBrowseFile = !next.exposedResources[idx].allowBrowseFile;
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        auto rmBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        rmBtn->Size(24, 24).Label("\xC3\x97", 12.0f);
        rmBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size()) return;
            auto next = *mState.activePreset->composite;
            next.exposedResources.erase(next.exposedResources.begin() + static_cast<std::ptrdiff_t>(idx));
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        col.push_back(FixedHeight(28, Row({Middle(idBtn), HGap(4), Middle(nameBtn), HGap(4), Middle(nodeBtn), HGap(4),
                                           Middle(slotBtn), HGap(4), Middle(browseBtn), Stretch(), Middle(rmBtn)})));
        col.push_back(VGap(4));
    }

    return Col(std::move(col));
}
} // namespace nanoq::ui
