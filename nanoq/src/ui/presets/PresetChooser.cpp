// The preset chooser, as the web UI's preset library popover (preset-library-popover.html,
// presets/popover.ts, presets/library.ts): a card hanging under the preset selector, over the
// chain, with the Presets and Multi-Rig tabs, the search, Export and a close cross; the tag chips;
// the folders at the left, each with its own "..." (PresetsPage.cpp), and the presets at the right,
// a line each (PresetRow.h). It stays open while presets are tried, and follows the library as it
// changes.
//
// On a short window (ShortChooser) the folders are a drop-down beside the tag chips, with the
// chosen one's "..." next to it. The web UI keeps its folder column at every height.

#include "ui/dialogs/DialogChrome.h"
#include "ui/presets/PresetRow.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/TonesBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
/// The chooser's short-window arrangement (BuildPresetChooser): the compact frame on a short
/// window (800x480, 640x400; not 960x600), as the web UI's data-compact-short.
bool ShortChooser(el::point view, bool wide)
{
    return !wide && view.y <= metrics::kCompactShortMaxHeight;
}
} // namespace

void Shell::OpenPresetChooser(el::rect anchor)
{
    // A second tap on the selector closes it.
    if (mChooserOpen)
    {
        CloseOverlay();
        return;
    }

    CloseOverlay();
    mLoadingPresetId.clear(); // a load asked for last time and then cancelled is not loading

    // It opens on the folder the engine keeps, chosen here, last time or in another editor, as the
    // web UI's does, and on the preset playing (revealActivePresetInChooser): when that folder does
    // not list it, the first folder it is in, else All Presets.
    mQuery.folderId = mState.activePresetFolderId;

    if (!mState.activePresetId.empty())
    {
        mQuery.tags = mPresetTags;
        mQuery.source = ActivePresetSourceFilter(mState);
        const auto shown = FilterPresets(mState, mQuery);
        const auto& active = mState.activePresetId;

        if (std::none_of(shown.begin(), shown.end(), [&active](const PresetSummary& p) { return p.id == active; }))
        {
            std::string folderId = kPresetFolderAll;

            for (const auto& [f, depth] : FlattenPresetFolders(mState.presetFolders))
            {
                if (std::find(f->presetIds.begin(), f->presetIds.end(), active) != f->presetIds.end())
                {
                    folderId = f->id;
                    break;
                }
            }

            mQuery.folderId = folderId;
            mShowMultiRigs = false;
            mSession.Commands().SelectPresetFolder(folderId);
        }
    }

    mChooserSlot = MakeSlot();
    mChooserReveal = true;
    Fill(*mChooserSlot, BuildPresetChooser());

    // Under the selector, centred on it, as wide as the web UI's and down to the footer.
    const auto view = ViewSize();
    const float width = std::min(760.0f, view.x - 24.0f);
    const float centre =
        std::clamp((anchor.left + anchor.right) * 0.5f, 12.0f + width * 0.5f, view.x - 12.0f - width * 0.5f);
    const float footer = mWide ? metrics::kWideFooterHeight : metrics::FooterHeight();
    const float height = std::max(260.0f, view.y - anchor.bottom - footer - 14.0f);
    // Its face covers what is under it from a drag (PresetDrag.h).
    DropSpot cover;
    cover.inChooser = true;
    ShowPopover(DropTarget(std::move(cover), Pad(14, 12, 14, 12, mChooserSlot)),
                el::rect{centre - width * 0.5f, anchor.top, centre + width * 0.5f, anchor.bottom}, width, height);
    mChooserOpen = true;
    mOnOverlayClosed = [this] {
        mChooserOpen = false;
        mChooserSlot.reset();
        mPresetListSlot.reset();
    };

    // It follows the library, settings (source filter), the preset playing and the mix.
    for (const auto topic : {Topic::PresetLibrary, Topic::Session, Topic::ActivePreset, Topic::Mixer})
    {
        mInstrumentSubs.push_back(mSession.Client().Subscribe(topic, [this] { RebuildPresetChooser(); }));
    }

    // The preset playing and its folder are brought into view by this first layout, as the web's
    // revealActivePresetInChooser does (scrollIntoView, block "nearest"). Built again after it, the
    // lists stay where they are.
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
        if (!alive.lock() || !mChooserOpen)
        {
            return;
        }

        mSession.View().layout();
        mChooserReveal = false;
        mSession.View().refresh();
    });
}

void Shell::RebuildPresetChooser()
{
    // Once the event that brought the change is done: a tap on something inside it (a tab, a
    // chip) would otherwise free what was tapped while its click is still running.
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
        if (alive.lock() && mChooserOpen && mChooserSlot)
        {
            Fill(*mChooserSlot, BuildPresetChooser());
            mSession.View().layout();
            mSession.View().refresh();
        }
    });
}

Ptr Shell::BuildPresetChooser()
{
    const bool multiRig = IsFeatureEnabled(mState, Feature::MultiRig);

    if (!multiRig)
    {
        mShowMultiRigs = false;
    }

    // A short window (800x480, 640x400) puts the list first: the folders are a drop-down beside
    // the tag chips.
    const bool shortScreen = ShortChooser(ViewSize(), mWide);
    const PresetSourceFilter sourceFilter = ActivePresetSourceFilter(mState);

    // ── The header (.preset-library-header): tabs, search, All/User/Factory, Export, close ──
    std::vector<Ptr> header;

    if (multiRig)
    {
        const auto tab = [this, shortScreen](const char* label, bool rigs) {
            const bool chosen = mShowMultiRigs == rigs;
            auto b = std::make_shared<Button>(
                mTheme, label,
                [this, rigs] {
                    mShowMultiRigs = rigs;

                    if (rigs)
                    {
                        mSession.Commands().GetCompositePresetList();
                    }

                    RebuildPresetChooser();
                },
                chosen ? Button::Style::Primary : Button::Style::Plain);
            b->MinWidth(shortScreen ? 72 : 84);
            return b;
        };
        header.push_back(tab(Tr("common.presets"), false));
        header.push_back(HGap(6));
        header.push_back(tab(Tr("common.multiRig"), true));
        header.push_back(HGap(12));
    }

    if (!mSearchBox)
    {
        // Made once and kept: the chooser is rebuilt as the library changes, and a search box
        // made afresh each time would lose what is typed in it, and its focus.
        auto [element, box] = el::input_box(Tr("common.searchPresets"), Font(Weight::Regular), 1.0f);
        mSearchBox = box;
        mSearchElement = el::share(std::move(element));
        mSearchBox->on_text = [this](std::string_view text) {
            mQuery.text = std::string(text);
            RebuildPresetList();
        };
    }

    header.push_back(shortScreen ? WidthRange(120.0f, el::full_extent, mSearchElement) : mSearchElement);

    if (!mShowMultiRigs)
    {
        header.push_back(HGap(8));
        const auto sourceBtn = [this, sourceFilter](const char* label, float width, PresetSourceFilter value) {
            auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            b->Size(width, 30).Label(label, 11.0f).Lit(sourceFilter == value);
            b->AccessName(std::string(Tr("common.filterPresets")) + label);
            b->onClick = [this, value] {
                if (ActivePresetSourceFilter(mState) != value)
                {
                    mSession.Commands().SetSetting(kPresetSourceFilterSetting,
                                                   std::string(PresetSourceFilterValue(value)));
                    RebuildPresetChooser();
                }
            };
            return Middle(b);
        };
        header.push_back(sourceBtn(Tr("common.all"), 34.0f, PresetSourceFilter::All));
        header.push_back(HGap(2));
        header.push_back(sourceBtn(Tr("common.user"), 42.0f, PresetSourceFilter::User));
        header.push_back(HGap(2));
        header.push_back(sourceBtn(Tr("common.factory"), 54.0f, PresetSourceFilter::Factory));
    }

    header.push_back(HGap(10));

    // Export (.preset-library-export-btn): the folder on show, or every preset; named after what
    // it exports, and off when there is nothing (updatePresetFolderExportButtons).
    std::vector<std::string> exportIds;
    {
        PresetQuery q;
        q.folderId = mQuery.folderId;
        q.source = sourceFilter;

        for (const auto& p : FilterPresets(mState, q))
        {
            exportIds.push_back(p.id);
        }
    }
    const auto* exportFolder = FindPresetFolder(mState.presetFolders, mQuery.folderId);
    const bool exportAll = mQuery.folderId.empty() || mQuery.folderId == kPresetFolderAll;
    const std::string exportName = exportAll                                   ? std::string(Tr("common.allPresets"))
                                   : mQuery.folderId == kPresetFolderFavorites ? std::string(Tr("common.favourites"))
                                   : mQuery.folderId == kPresetFolderRecents   ? std::string(Tr("common.recents"))
                                   : exportFolder != nullptr                   ? exportFolder->name
                                                                               : std::string(Tr("common.folder"));
    const std::string exportCount = std::to_string(exportIds.size());
    const std::string exportTitle =
        !exportIds.empty() ? (exportAll ? Tr("presets.exportAllPresets", {{"count", exportCount}})
                                        : Tr("presets.export", {{"folderName", exportName}, {"count", exportCount}}))
                           : (exportAll ? std::string(Tr("presets.noPresetsToExport"))
                                        : Tr("presets.noPresetsIn", {{"folderName", exportName}}));
    auto exportButton = std::make_shared<IconButton>(mTheme, mIcons, "ui-upload", IconButton::Look::Boxed);
    exportButton->Size(32, 30).IconSize(15).Disabled(exportIds.empty());
    exportButton->AccessName(exportTitle);
    exportButton->Tooltip(exportTitle);
    exportButton->onClick = [this, exportIds, exportName, exportAll] {
        if (!exportIds.empty())
        {
            mSession.Commands().ExportPresetArchive(
                exportIds, exportAll ? std::string(Tr("common.presets")) : exportName, mQuery.folderId, true);
        }
    };
    header.push_back(Middle(exportButton));
    header.push_back(HGap(6));
    auto close = std::make_shared<CloseCross>(mTheme);
    close->onClick = [this] { CloseOverlay(); };
    header.push_back(Middle(close));

    std::vector<Ptr> column{FixedHeight(36, Row(header)), VGap(8)};

    // ── The tag chips (.preset-tag-filter-bar): each finds something in the folder on show ──
    PresetQuery inFolder;
    inFolder.folderId = mQuery.folderId;
    inFolder.source = ActivePresetSourceFilter(mState);
    const auto tags = OfferedPresetTags(FilterPresets(mState, inFolder), mPresetTags);
    const auto tagChips = [this, &tags] {
        std::vector<Ptr> chips;

        for (const auto& tag : tags)
        {
            const bool on = std::find(mPresetTags.begin(), mPresetTags.end(), tag) != mPresetTags.end();
            auto chip = std::make_shared<Button>(
                mTheme, tag,
                [this, tag, on] {
                    if (on)
                    {
                        mPresetTags.erase(std::remove(mPresetTags.begin(), mPresetTags.end(), tag), mPresetTags.end());
                    }
                    else
                    {
                        mPresetTags.push_back(tag);
                    }

                    RebuildPresetChooser();
                },
                Button::Style::Flat);
            chip->Selected(on).TextSize(11.0f);

            if (!chips.empty())
            {
                chips.push_back(HGap(2));
            }

            chips.push_back(chip);
        }

        return chips;
    };

    if (mShowMultiRigs)
    {
        // In the list's slot, so the search refills it as it does the presets.
        mPresetListSlot = MakeSlot();
        Fill(*mPresetListSlot, BuildPresetListContent());
        column.push_back(mPresetListSlot);
    }
    else if (shortScreen)
    {
        // The folder on show as a drop-down, the folder tools behind "...", then the chips.
        const auto* current = FindPresetFolder(mState.presetFolders, mQuery.folderId);
        const std::string folderLabel = current != nullptr                        ? current->name
                                        : mQuery.folderId == kPresetFolderRecents ? std::string(Tr("common.recents"))
                                        : mQuery.folderId == kPresetFolderFavorites
                                            ? std::string(Tr("common.favourites"))
                                            : std::string(Tr("common.allPresets"));
        auto folders = std::make_shared<PickerField>(mTheme, mIcons);
        folders->AccessName(Tr("common.folder"));
        folders->Set(folderLabel);
        folders->onClick = [this, f = folders.get()] {
            // The folder tree, as the side list shows it: the three lists, then the folders.
            // Counted as the side list counts: what a virtual one lists, a folder's own presets.
            const auto listed = [this](const std::string& folderId) {
                PresetQuery q;
                q.folderId = folderId;
                q.source = ActivePresetSourceFilter(mState);
                return FilterPresets(mState, q).size();
            };
            std::vector<MenuItem> items;
            const auto add = [&](const std::string& id, const std::string& label, std::size_t count, int depth) {
                items.push_back({std::string(static_cast<std::size_t>(depth) * 3, ' ') + label + "  (" +
                                     std::to_string(count) + ")",
                                 mQuery.folderId == id, false, [this, id] { SelectPresetBrowserFolder(id); }});
            };
            add(kPresetFolderRecents, Tr("common.recents"), listed(kPresetFolderRecents), 0);
            add(kPresetFolderFavorites, Tr("common.favourites"), listed(kPresetFolderFavorites), 0);
            add(kPresetFolderAll, Tr("common.allPresets"), listed(kPresetFolderAll), 0);
            const auto flat = FlattenPresetFolders(mState.presetFolders);

            if (!flat.empty())
            {
                items.push_back({Tr("common.folders"), false, true, {}});
            }

            for (const auto& [folder, depth] : flat)
            {
                add(folder->id, folder->name, listed(folder->id), depth);
            }

            OpenDropdown(f->Bounds(), std::move(items), std::max(220.0f, f->Bounds().width()));
        };
        auto more = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        more->Size(32, 30).Label("\xE2\x80\xA6", 14.0f);
        more->AccessName(Tr("presets.folderTools"));
        // What can be done to the folder on show; to a list that is not one, only a new folder.
        more->onClick = [this, m = more.get(), id = current != nullptr ? current->id : std::string()] {
            OpenFolderMenu(id, m->Bounds());
        };
        column.push_back(
            FixedHeight(32, Row({FixedWidth(170, folders), HGap(6), Middle(more), HGap(8), HScroll(Row(tagChips()))})));
        column.push_back(VGap(6));
        mPresetListSlot = MakeSlot();
        Fill(*mPresetListSlot, BuildPresetListContent());
        column.push_back(mPresetListSlot);
        return Col(column);
    }
    else
    {
        // The chips wrap onto as many lines as they need (.preset-tag-filter-bar is flex-wrap),
        // measured against the popover's inside.
        const float chipsWidth = std::min(760.0f, ViewSize().x - 24.0f) - 28.0f;
        const auto chipFont = Font(Weight::Medium).size(11.0f);
        std::vector<Ptr> line;
        float lineWidth = 0.0f;
        const auto endLine = [&] {
            if (!line.empty())
            {
                line.push_back(Stretch());
                column.push_back(FixedHeight(30, Row(line)));
                column.push_back(VGap(4));
                line.clear();
                lineWidth = 0.0f;
            }
        };

        std::size_t tagIndex = 0;

        for (const auto& chip : tagChips())
        {
            // tagChips() puts a gap between chips, a chip per tag in order; the lines take their own.
            if (dynamic_cast<const Button*>(chip.get()) == nullptr || tagIndex >= tags.size())
            {
                continue;
            }

            const float w = MeasureTextWidth(tags[tagIndex++], chipFont) + 2.0f * metrics::kPad;

            if (lineWidth > 0.0f && lineWidth + 4.0f + w > chipsWidth)
            {
                endLine();
            }

            if (lineWidth > 0.0f)
            {
                line.push_back(HGap(4));
                lineWidth += 4.0f;
            }

            line.push_back(chip);
            lineWidth += w;
        }

        endLine();
        column.push_back(VGap(4));

        mPresetListSlot = MakeSlot();
        Fill(*mPresetListSlot, BuildPresetListContent());
        column.push_back(Row({FixedWidth(220, BuildFolderColumn()), HGap(14), mPresetListSlot}));
    }

    return Col(column);
}

Ptr Shell::BuildPresetRow(const PresetSummary& p, const std::string& folder, bool striped)
{
    // The folder it is in, without those above: the preset's details show the whole path.
    const auto last = folder.rfind(" > ");

    // The one asked for until it is the one playing (.preset-item.loading).
    if (!mLoadingPresetId.empty() && mLoadingPresetId == mState.activePresetId)
    {
        mLoadingPresetId.clear();
    }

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

    row->onClick = [this, id = p.id] { LoadWithConfirm(id); };
    row->onFavourite = [this, id = p.id, favourite] { mSession.Commands().SetPresetFavorite(id, !favourite); };
    row->onMore = [this, p](el::rect anchor) { OpenPresetRowMenu(p, anchor); };
    row->onMenu = [this, p](el::point at) { OpenPresetRowMenu(p, el::rect{at.x, at.y, at.x + 1.0f, at.y + 1.0f}); };

    // Dragged onto a folder, the setlist or a pad (presets/drag.ts).
    LibraryDrag drag;
    drag.id = p.id;
    drag.name = p.name;
    drag.fromChooser = true;
    return LibraryDragSource(std::move(drag), row);
}
} // namespace nanoq::ui
