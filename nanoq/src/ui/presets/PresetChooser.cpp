// The preset chooser, as the web UI's preset library popover (preset-library-popover.html,
// presets/popover.ts, presets/library.ts): a card hanging under the preset selector, over the
// chain, with the Presets and Multi-Rig tabs, the search, Export and a close cross; the tag chips;
// the folders at the left, each with its own "...", and the presets at the right, a line each
// (PresetBrowser.cpp has these parts, which Tones > Your Presets is made of too). It stays open while presets are
// tried, and follows the library as it changes.
//
// On a short window (ShortChooser) the folders are a drop-down beside the tag chips, with the
// chosen one's "..." next to it. The web UI keeps its folder column at every height.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"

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
    // A second tap on the selector closes it; one over a page opened from it starts it again.
    if (mChooserOpen && !PageOnTop())
    {
        CloseOverlay();
        return;
    }

    MakeRoom();
    mLoadingPresetId.clear(); // a load asked for last time and then cancelled is not loading

    // It opens on the folder the engine keeps, chosen here, last time or in another editor, as the
    // web UI's does, and on the preset playing (revealActivePresetInChooser): when that folder does
    // not list it, the first folder it is in, else All Presets. A filter may hide it there too: then
    // the folder stays, unless it lists nothing.
    if (!mState.activePresetId.empty())
    {
        const auto& active = mState.activePresetId;
        auto query = ShownPresets();
        const auto shown = FilterPresets(mState, query);
        const auto holdsActive = [&active](const std::vector<PresetSummary>& list) {
            return std::any_of(list.begin(), list.end(), [&active](const PresetSummary& p) { return p.id == active; });
        };

        if (!holdsActive(shown))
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

            mShowMultiRigs = false;
            query.folderId = folderId;

            if (holdsActive(FilterPresets(mState, query)))
            {
                mSession.Commands().SelectPresetFolder(folderId);
            }
            else if (shown.empty())
            {
                mSession.Commands().SelectPresetFolder(kPresetFolderAll);
            }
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
        mChooser.list.reset();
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
    // the tag filter.
    // An upright phone does too, with its header and that bar each on two lines.
    const bool upright = !mWide && PhoneUpright();
    const bool shortScreen = upright || ShortChooser(ViewSize(), mWide);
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

    // With no Multi-Rig there is nothing to search, or to export.
    const bool noRigs = mShowMultiRigs && mState.mixer.compositePresets.empty();
    // The search and the sources, which an upright phone has under the tabs.
    std::vector<Ptr> finds;
    auto& findsIn = upright ? finds : header;

    if (upright)
    {
        header.push_back(Stretch());
    }

    if (noRigs)
    {
        findsIn.push_back(Stretch());
    }
    else
    {
        auto search = BuildPresetSearch(mChooser);
        findsIn.push_back(shortScreen ? WidthRange(120.0f, el::full_extent, std::move(search)) : std::move(search));
    }

    if (!mShowMultiRigs)
    {
        findsIn.push_back(HGap(8));
        findsIn.push_back(BuildPresetSources());
    }

    header.push_back(HGap(10));

    // Export (.preset-library-export-btn): the folder on show, or every preset; named after what
    // it exports, and off when there is nothing (updatePresetFolderExportButtons).
    const std::string shownFolder = PresetFolderShown();
    std::vector<std::string> exportIds;
    {
        PresetQuery q;
        q.folderId = shownFolder;
        q.source = sourceFilter;

        for (const auto& p : FilterPresets(mState, q))
        {
            exportIds.push_back(p.id);
        }
    }
    const auto* exportFolder = FindPresetFolder(mState.presetFolders, shownFolder);
    const bool exportAll = shownFolder == kPresetFolderAll;
    const std::string exportName = exportAll                               ? std::string(Tr("common.allPresets"))
                                   : shownFolder == kPresetFolderFavorites ? std::string(Tr("common.favourites"))
                                   : shownFolder == kPresetFolderRecents   ? std::string(Tr("common.recents"))
                                   : exportFolder != nullptr               ? exportFolder->name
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
    exportButton->onClick = [this, exportIds, exportName, exportAll, shownFolder] {
        if (!exportIds.empty())
        {
            mSession.Commands().ExportPresetArchive(
                exportIds, exportAll ? std::string(Tr("common.presets")) : exportName, shownFolder, true);
        }
    };

    // It exports presets, not Multi-Rigs.
    if (!mShowMultiRigs)
    {
        header.push_back(Middle(exportButton));
        header.push_back(HGap(6));
    }

    auto close = std::make_shared<CloseCross>(mTheme);
    close->onClick = [this] { CloseOverlay(); };
    header.push_back(Middle(close));

    std::vector<Ptr> column{FixedHeight(36, Row(header)), VGap(8)};

    if (upright && !noRigs)
    {
        column.insert(column.end(), {FixedHeight(36, Row(finds)), VGap(8)});
    }

    if (mShowMultiRigs)
    {
        // In the list's slot, so the search refills it as it does the presets.
        mChooser.list = MakeSlot();
        Fill(*mChooser.list, BuildPresetListContent(mChooser));
        column.push_back(mChooser.list);
    }
    else if (shortScreen)
    {
        // The folder on show as a drop-down, the folder tools behind "...", then the chips.
        const auto* current = FindPresetFolder(mState.presetFolders, shownFolder);
        const std::string folderLabel = current != nullptr                      ? current->name
                                        : shownFolder == kPresetFolderRecents   ? std::string(Tr("common.recents"))
                                        : shownFolder == kPresetFolderFavorites ? std::string(Tr("common.favourites"))
                                                                                : std::string(Tr("common.allPresets"));
        auto folders = std::make_shared<PickerField>(mTheme, mIcons);
        folders->AccessName(Tr("common.folder"));
        folders->Set(folderLabel);
        folders->onClick = [this, shownFolder, f = folders.get()] {
            // The folder tree, as the side list shows it: the three lists, then the folders.
            std::vector<MenuItem> items;
            const auto add = [&](const std::string& id, const std::string& label, std::size_t count, int depth) {
                items.push_back({std::string(static_cast<std::size_t>(depth) * 3, ' ') + label + "  (" +
                                     std::to_string(count) + ")",
                                 shownFolder == id, false, [this, id] { ShowPresetFolder(id); }});
            };
            add(kPresetFolderRecents, Tr("common.recents"), CountPresetsIn(kPresetFolderRecents), 0);
            add(kPresetFolderFavorites, Tr("common.favourites"), CountPresetsIn(kPresetFolderFavorites), 0);
            add(kPresetFolderAll, Tr("common.allPresets"), CountPresetsIn(kPresetFolderAll), 0);
            const auto flat = FlattenPresetFolders(mState.presetFolders);

            if (!flat.empty())
            {
                items.push_back({Tr("common.folders"), false, true, {}});
            }

            for (const auto& [folder, depth] : flat)
            {
                add(folder->id, folder->name, CountPresetsIn(folder->id), depth);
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
        std::vector<Ptr> bar{upright ? Ptr(folders) : FixedWidth(170, folders), HGap(6), Middle(more), HGap(6),
                             Middle(BuildNewFolderButton())};

        if (upright)
        {
            column.insert(column.end(), {FixedHeight(32, Row(bar)), VGap(6)});
            bar.clear();
        }
        else
        {
            bar.push_back(HGap(8));
        }

        bar.push_back(BuildPresetTags(mChooser));
        bar.push_back(HGap(8));
        bar.push_back(BuildPresetOrder());
        column.push_back(FixedHeight(32, Row(bar)));
        column.push_back(VGap(6));
        mChooser.list = MakeSlot();
        Fill(*mChooser.list, BuildPresetListContent(mChooser));
        column.push_back(mChooser.list);
        return Col(column);
    }
    else
    {
        column.push_back(BuildPresetFilterRow(mChooser));
        column.push_back(VGap(4));

        mChooser.list = MakeSlot();
        Fill(*mChooser.list, BuildPresetListContent(mChooser));
        column.push_back(Row({FixedWidth(220, BuildFolderColumn(mChooser)), HGap(14), mChooser.list}));
    }

    return Col(column);
}
} // namespace nanoq::ui
