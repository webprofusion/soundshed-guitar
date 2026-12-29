// PresetBrowser.cpp - the parts of a list of the library's presets: its search, All / User /
// Factory, New folder, tag filter, folders and rows. The chooser (PresetChooser.cpp) and Tones > Your Presets
// (library/TonesLocal.cpp) are made of them, over one folder, search, tags, source and order, so
// both always show the same. Filtered and ordered by uiclient::FilterPresets, as the web UI's.

#include "ui/dialogs/DialogChrome.h"
#include "ui/presets/PresetRow.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

std::string Shell::PresetFolderShown() const
{
    // One deleted while it was on show falls back to All Presets.
    const auto& id = mState.activePresetFolderId;
    const bool known = id == kPresetFolderFavorites || id == kPresetFolderRecents ||
                       FindPresetFolder(mState.presetFolders, id) != nullptr;
    return known ? id : kPresetFolderAll;
}

PresetQuery Shell::ShownPresets() const
{
    PresetQuery query;
    query.folderId = PresetFolderShown();
    query.text = mPresetSearch;
    query.tags = mPresetTags;
    query.source = ActivePresetSourceFilter(mState);
    query.sort = ActivePresetSort(mState);
    return query;
}

std::size_t Shell::CountPresetsIn(const std::string& folderId) const
{
    PresetQuery query;
    query.folderId = folderId;
    query.source = ActivePresetSourceFilter(mState);
    return FilterPresets(mState, query).size();
}

void Shell::RebuildPresetBrowsers()
{
    if (mChooserOpen)
    {
        RebuildPresetChooser();
    }

    Mark(kPage); // the page shows them too, or its signature leaves it as it is
}

void Shell::RebuildPresetList(PresetBrowser& browser)
{
    // Typing in the search box: only the list changes, so the box keeps its focus.
    if (!browser.list)
    {
        return;
    }

    Fill(*browser.list, BuildPresetListContent(browser));
    mSession.View().layout();
    mSession.View().refresh();
}

Ptr Shell::BuildPresetSearch(PresetBrowser& browser)
{
    if (!browser.searchBox)
    {
        // Made once and kept: the list is rebuilt as the library changes, and a search box made
        // afresh each time would lose what is typed in it, and its focus.
        auto [element, box] = el::input_box(Tr("common.searchPresets"), Font(Weight::Regular), 1.0f);
        browser.searchBox = box;
        browser.searchElement = el::share(std::move(element));
        browser.searchBox->on_text = [this, &browser](std::string_view text) {
            if (text != mPresetSearch)
            {
                mPresetSearch = std::string(text);
                RebuildPresetList(browser);
                Mark(kPage); // with the chooser over it, the page's list follows
            }
        };
        browser.searchBox->on_enter = [](std::string_view) { return true; };
    }

    // What was typed in the other one.
    if (browser.searchBox->get_utf8() != mPresetSearch)
    {
        browser.searchBox->set_text(mPresetSearch);
    }

    return FramedField(mTheme, browser.searchElement);
}

Ptr Shell::BuildPresetSources()
{
    const PresetSourceFilter chosen = ActivePresetSourceFilter(mState);
    const auto button = [this, chosen](const char* label, float width, PresetSourceFilter value) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        b->Size(width, 30).Label(label, 11.0f).Lit(chosen == value);
        b->AccessName(std::string(Tr("common.filterPresets")) + label);
        b->onClick = [this, value] {
            if (ActivePresetSourceFilter(mState) != value)
            {
                mSession.Commands().SetSetting(kPresetSourceFilterSetting, std::string(PresetSourceFilterValue(value)));
                RebuildPresetBrowsers();
            }
        };
        return Middle(b);
    };
    return FixedWidth(kPresetSourcesWidth, Row({button(Tr("common.all"), 34.0f, PresetSourceFilter::All), HGap(2),
                                                button(Tr("common.user"), 42.0f, PresetSourceFilter::User), HGap(2),
                                                button(Tr("common.factory"), 54.0f, PresetSourceFilter::Factory)}));
}

Ptr Shell::BuildPresetOrder()
{
    const auto order = ActivePresetSort(mState);
    const char* const names[] = {Tr("common.nameAZ2"), Tr("common.topRated")};
    auto button = std::make_shared<PickerField>(mTheme, mIcons);
    button->AccessName(Tr("common.sortPresets"));
    button->Set(names[order == PresetSort::Rating ? 1 : 0]);
    button->onClick = [this, b = button.get(), order, names] {
        std::vector<MenuItem> items;

        for (const auto value : {PresetSort::Name, PresetSort::Rating})
        {
            items.push_back({names[value == PresetSort::Rating ? 1 : 0], value == order, false, [this, value] {
                                 mSession.Commands().SetSetting(guitarfx::settings::kPresetsSort,
                                                                std::string(PresetSortValue(value)));
                                 RebuildPresetBrowsers();
                             }});
        }

        OpenDropdown(b->Bounds(), std::move(items), 140.0f);
    };
    return FixedWidth(kPresetOrderWidth, button);
}

void Shell::TogglePresetTag(const std::string& tag)
{
    if (std::erase(mPresetTags, tag) == 0)
    {
        mPresetTags.push_back(tag);
    }

    RebuildPresetBrowsers();
}

Shell::TagFilter Shell::PresetTagFilter()
{
    const auto inFolder = [this] {
        PresetQuery query;
        query.folderId = PresetFolderShown();
        query.source = ActivePresetSourceFilter(mState);
        return FilterPresets(mState, query);
    };
    TagFilter filter;
    filter.tags = [this, inFolder] { return OfferedPresetTags(inFolder(), mPresetTags); };
    filter.chosen = [this] { return mPresetTags; };
    filter.toggle = [this](const std::string& tag) { TogglePresetTag(tag); };
    filter.exact = true;
    filter.rows = OfferedPresetTags(inFolder()).size();
    return filter;
}

Ptr Shell::BuildPresetTags(PresetBrowser& browser)
{
    std::vector<Ptr> row{Middle(TagFilterButton(PresetTagFilter())), HGap(8)};

    if (mPresetTags.empty())
    {
        browser.tagScroll.reset();
        row.push_back(Stretch());
    }
    else
    {
        row.push_back(KeptHScroll(TagFilterChips(
                                      mPresetTags, [this](const std::string& tag) { TogglePresetTag(tag); },
                                      [this] {
                                          mPresetTags.clear();
                                          RebuildPresetBrowsers();
                                      }),
                                  browser.tagScroll));
    }

    return Row(std::move(row));
}

Ptr Shell::BuildNewFolderButton()
{
    // Recents, Favourites and All Presets are lists, not folders: from them it goes at the top.
    const auto* parent = FindPresetFolder(mState.presetFolders, PresetFolderShown());
    const std::string title =
        parent != nullptr ? Tr("presets.newFolderIn", {{"name", parent->name}}) : std::string(Tr("presets.newFolder"));
    auto button = std::make_shared<IconButton>(mTheme, mIcons, "ui-folder-add", IconButton::Look::Boxed);
    button->Size(32, 30).IconSize(15);
    button->AccessName(title);
    button->Tooltip(title);
    button->onClick = [this, b = button.get(), id = parent != nullptr ? parent->id : std::string(), title] {
        OpenNewFolderFlyout(b->Bounds(), id, title);
    };
    return button;
}

void Shell::OpenNewFolderFlyout(el::rect anchor, const std::string& parentId, const std::string& title)
{
    auto heading = std::make_shared<Text>(mTheme, title, 12.0f, Weight::Title);
    heading->Colour(mTheme.ModalText());
    auto [element, box] = el::input_box(Tr("app.folderName"), Font(Weight::Regular), 1.0f);
    const auto create = [this, parentId, weak = std::weak_ptr<el::basic_input_box>(box)] {
        const auto field = weak.lock();
        const std::string typed = field ? field->get_utf8() : std::string();
        const auto first = typed.find_first_not_of(" \t");

        // Only spaces is no name.
        if (first != std::string::npos)
        {
            CloseDropdown();
            mSession.Commands().CreatePresetFolder(typed.substr(first, typed.find_last_not_of(" \t") - first + 1),
                                                   parentId);
        }
    };
    auto confirm = DialogButton(Tr("presets.create"), create, true);
    NeedsName(box, confirm);
    box->on_enter = [create](std::string_view) {
        create();
        return true;
    };
    auto field = FramedField(mTheme, Labelled(title, el::share(std::move(element))));

    CloseDropdown();
    mDropdown = KeyLayer(PlacePanel(
        Pad(10, 8, 10, 10,
            Col({FixedHeight(18, heading), VGap(6), FixedHeight(32, Row({field, HGap(8), Middle(confirm)}))})),
        anchor, 280.0f, 74.0f, false, [this] { CloseDropdown(); }));
    mSession.View().add(mDropdown);
}

Ptr Shell::BuildPresetFilterRow(PresetBrowser& browser)
{
    return FixedHeight(
        metrics::Hit(34.0f, 40.0f),
        Row({Middle(BuildNewFolderButton()), HGap(8), BuildPresetTags(browser), HGap(8), Middle(BuildPresetOrder())}));
}

void Shell::ShowPresetFolder(const std::string& folderId)
{
    // The engine keeps it, for next time and for another editor.
    mShowMultiRigs = false;
    mSession.Commands().SelectPresetFolder(folderId);
    RebuildPresetBrowsers();
}

Ptr Shell::BuildFolderColumn(PresetBrowser& browser)
{
    return AnchoredVScroll(Pad(0, 0, 8, 0, Col(BuildFolderRows(browser))), browser.folderScroll);
}

std::vector<Ptr> Shell::BuildFolderRows(PresetBrowser& browser, std::function<void()> picked)
{
    const bool chooser = &browser == &mChooser;
    const std::string shown = PresetFolderShown();
    // The virtual folders first, then the user's as a plain tree indented 12 px a level, as the
    // web's (.preset-folder-item), each with how many presets it lists, and New folder at the foot.
    // What can be done to a folder is in its "...", also on a right click or a hold.
    // Each takes a preset or another folder dragged onto it, and a folder of the user's can be
    // dragged onto another (presets/drag.ts, folderDrag.ts).
    std::vector<Ptr> rows;
    std::vector<std::string> parents; // the folder at each depth above the one being added
    const auto add = [&](const std::string& id, const std::string& label, std::size_t count, int depth, bool editable) {
        const bool chosen = shown == id;
        auto row = std::make_shared<PresetFolderRow>(mTheme, label, std::to_string(count), chosen);
        row->onClick = [this, id, picked] {
            if (picked)
            {
                picked();
            }

            ShowPresetFolder(id);
        };
        Ptr content = row;

        if (editable)
        {
            row->onMore = [this, id](el::rect anchor) { OpenFolderMenu(id, anchor); };
            row->onMenu = [this, id](el::point at) {
                OpenFolderMenu(id, el::rect{at.x, at.y, at.x + 1.0f, at.y + 1.0f});
            };
            LibraryDrag drag;
            drag.what = LibraryDrag::What::Folder;
            drag.id = id;
            drag.name = label;
            drag.fromChooser = chooser;
            content = LibraryDragSource(std::move(drag), content);
        }

        parents.resize(static_cast<std::size_t>(depth));
        DropSpot spot;
        spot.kind = DropSpot::Kind::Folder;
        spot.id = id;
        spot.depth = depth;
        spot.parentId = depth > 0 ? parents.back() : std::string();
        spot.inChooser = chooser;
        parents.push_back(id);
        auto line = FixedHeight(PresetFolderRow::Height(),
                                DropTarget(std::move(spot), Pad(static_cast<float>(depth) * 12.0f, 0, 0, 0, content)));
        rows.push_back(chosen && chooser && mChooserReveal ? std::make_shared<RevealedRow>(std::move(line))
                                                           : std::move(line));
    };
    add(kPresetFolderRecents, Tr("common.recents"), CountPresetsIn(kPresetFolderRecents), 0, false);
    add(kPresetFolderFavorites, Tr("common.favourites"), CountPresetsIn(kPresetFolderFavorites), 0, false);
    add(kPresetFolderAll, Tr("common.allPresets"), CountPresetsIn(kPresetFolderAll), 0, false);

    for (const auto& [f, depth] : FlattenPresetFolders(mState.presetFolders))
    {
        add(f->id, f->name, CountPresetsIn(f->id), depth, true);
    }

    auto create = std::make_shared<PresetFolderRow>(mTheme, std::string("+ ") + Tr("presets.newFolder"), "", false);
    create->onClick = [this, picked] {
        if (picked)
        {
            picked();
        }

        OpenNewFolderPrompt({});
    };
    rows.push_back(VGap(4));
    rows.push_back(FixedHeight(PresetFolderRow::Height(), create));
    return rows;
}

Ptr Shell::BuildPresetListContent(PresetBrowser& browser)
{
    const bool chooser = &browser == &mChooser;

    if (chooser && mShowMultiRigs)
    {
        return BuildMultiRigList();
    }

    // The one asked for is the one loading until it is the one playing.
    if (!mLoadingPresetId.empty() && mLoadingPresetId == mState.activePresetId)
    {
        mLoadingPresetId.clear();
    }

    const auto presets = FilterPresets(mState, ShownPresets());

    if (presets.empty())
    {
        return BuildNoPresets();
    }

    const auto folders = PresetFolderPaths(mState.presetFolders);
    std::vector<Ptr> rows;

    for (const auto& p : presets)
    {
        const auto folder = folders.find(p.id);
        auto row =
            BuildPresetRow(browser, p, folder != folders.end() ? folder->second : std::string(), rows.size() % 2 == 1);
        const bool reveal = chooser && mChooserReveal && p.id == mState.activePresetId;
        rows.push_back(reveal ? std::make_shared<RevealedRow>(std::move(row)) : std::move(row));
    }

    return AnchoredVScroll(Pad(0, 0, 10, 0, Col(rows)), browser.listScroll);
}

Ptr Shell::BuildNoPresets()
{
    // Why the list is empty, and from an empty library the way to some presets.
    const std::string folder = PresetFolderShown();
    const char* message = CountPresetsIn(folder) > 0         ? Tr("common.noPresetsMatchThisSearch")
                          : folder == kPresetFolderFavorites ? Tr("common.noFavouritesYetUseThe")
                          : folder == kPresetFolderRecents   ? Tr("common.presetsYouLoadWillShow")
                          : folder != kPresetFolderAll       ? Tr("common.thisFolderIsEmpty")
                                                             : Tr("common.noPresetsOnThisMachine");
    auto text = std::make_shared<Text>(mTheme, message, 13.0f);
    text->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
    std::vector<Ptr> column{VGap(28), FixedHeight(20, text)};

    if (mState.presetList.empty() && TonesSectionOn(TonesSection::Community))
    {
        auto browse = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        browse->Size(210, 30).Label(Tr("common.browseCommunityPresets"), 11.0f);
        browse->onClick = [this] {
            CloseOverlay();
            OpenTonesCommunity(TonesTab::Presets);
        };
        column.push_back(VGap(10));
        column.push_back(Row({Stretch(), browse, Stretch()}));
    }

    column.push_back(Stretch());
    return Col(column);
}

Ptr Shell::BuildPresetRow(const PresetBrowser& browser, const PresetSummary& p, const std::string& folder, bool striped)
{
    // The folder it is in, without those above: the preset's details show the whole path.
    const auto last = folder.rfind(" > ");

    const bool favourite = IsPresetFavorite(mState, p.id);
    auto row = std::make_shared<PresetRow>(
        mTheme, mIcons,
        PresetRow::Content{p.name, last == std::string::npos ? folder : folder.substr(last + 3), p.description, p.tags,
                           favourite, p.id == mState.activePresetId, p.id == mLoadingPresetId, striped});

    // Its spinner turns while it loads; the row is rebuilt once it plays.
    if (p.id == mLoadingPresetId)
    {
        mLive.Feed(row, [](PresetRow& r) { return r.Tick(); });
    }

    // From the chooser it goes to the chain; from Tones the page stays, as loading is heard.
    row->onClick = [this, id = p.id, chooser = &browser == &mChooser] { LoadWithConfirm(id, chooser); };
    row->onFavourite = [this, id = p.id, favourite] { mSession.Commands().SetPresetFavorite(id, !favourite); };
    row->onMore = [this, p](el::rect anchor) { OpenPresetRowMenu(p, anchor); };
    row->onMenu = [this, p](el::point at) { OpenPresetRowMenu(p, el::rect{at.x, at.y, at.x + 1.0f, at.y + 1.0f}); };

    // Dragged onto a folder, the setlist or a pad (presets/drag.ts).
    LibraryDrag drag;
    drag.id = p.id;
    drag.name = p.name.empty() ? std::string(Tr("common.untitledPreset2")) : p.name;
    drag.fromChooser = &browser == &mChooser;
    return LibraryDragSource(std::move(drag), row);
}
} // namespace nanoq::ui
