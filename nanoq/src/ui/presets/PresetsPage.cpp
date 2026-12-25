// The preset chooser's parts (PresetChooser.cpp puts them together): the folder column, with
// Recents, Favourites, All and the user's folders as a tree with their counts; and the presets,
// filtered and ordered as the web UI's library (uiclient::FilterPresets), a line each. A tap loads
// a preset, asking first when there are unsaved changes; its "..." shows its details, files it,
// adds it to the setlist or the Multi-Rig, or deletes it. Every edit is an engine command, answered
// with the new state.

#include "ui/presets/PresetRow.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/ControlSkin.h"
#include "uiclient/FeatureFlags.h"

#include "ui/UiText.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/ToneSharing.h"

#include <algorithm>
#include <cctype>
#include <cstdlib>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

void Shell::LoadWithConfirm(const std::string& presetId)
{
    if (presetId == mState.activePresetId)
    {
        ShowPage(Page::Chain);
        return;
    }

    KeepChangesThen([this, presetId] {
        mLoadingPresetId = presetId;
        mSession.Commands().LoadPreset(presetId);
        ShowPage(Page::Chain);
        RebuildPresetChooser();
    });
}

void Shell::PreviewToneWithConfirm(const guitarfx::uiclient::tones::Tone& item, std::string sceneId,
                                   std::function<void(bool ok)> onReady)
{
    // One preview taking the place of another loses nothing: the preset playing was kept for it.
    if (!mSession.Tones().PreviewItemId().empty())
    {
        mSession.Tones().Preview(item, std::move(sceneId), std::move(onReady));
        return;
    }

    KeepChangesThen([this, item, sceneId = std::move(sceneId), onReady = std::move(onReady)]() mutable {
        mSession.Tones().Preview(item, std::move(sceneId), std::move(onReady));
    });
}

void Shell::StepPresetWithConfirm(int direction)
{
    KeepChangesThen([this, direction] { mSession.Commands().StepPreset(direction); });
}

void Shell::SelectSetlistSlot(int index)
{
    const auto* setlist = ActiveSetlist(mState);

    if (setlist == nullptr || index < 0 || index >= static_cast<int>(setlist->presetIds.size()))
    {
        return;
    }

    const auto& presetId = setlist->presetIds[static_cast<std::size_t>(index)];
    const auto select = [this, index] { mSession.Commands().SetSetlistCursor(index); };

    // A slot holding the preset playing moves the cursor only: nothing is lost.
    if (presetId.empty() || presetId == mState.activePresetId)
    {
        select();
        return;
    }

    KeepChangesThen(select);
}

void Shell::DeleteWithConfirm(const std::string& presetId)
{
    const auto* summary = mState.FindPresetSummary(presetId);
    const std::string name = summary != nullptr ? summary->name : std::string();
    OpenConfirm(
        Tr("common.deletePreset"),
        Tr("presets.deleteItCannotBeUndone", {{"name", (name.empty() ? std::string(Tr("presets.thisPreset")) : name)}}),
        Tr("common.delete"), [this, presetId, name] {
            const bool wasActive = presetId == mState.activePresetId;
            mSession.Commands().DeletePreset(presetId);
            ShowToast(Tr("presets.presetDeleted"), name, false);

            // The one playing went with it: load the first one left, as Soundshed Guitar does.
            if (wasActive)
            {
                for (const auto& p : mState.presetList)
                {
                    if (p.id != presetId)
                    {
                        mSession.Commands().LoadPreset(p.id);
                        break;
                    }
                }
            }
        });
}

void Shell::PostMenu(const std::string& title, std::vector<MenuItem> items)
{
    // A menu opened from another menu's item: once that menu has closed.
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), title, items = std::move(items)]() mutable {
        if (alive.lock())
        {
            OpenMenu(title, std::move(items));
        }
    });
}

void Shell::PostPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                       std::function<void(const std::string&)> onSubmit)
{
    PostPrompt(title, initial, confirmLabel, PromptOptions{}, std::move(onSubmit));
}

void Shell::PostPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                       PromptOptions options, std::function<void(const std::string&)> onSubmit)
{
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), title, initial, confirmLabel,
                          options = std::move(options), onSubmit = std::move(onSubmit)] {
        if (alive.lock())
        {
            OpenPrompt(title, initial, confirmLabel, options, onSubmit);
        }
    });
}

void Shell::OpenPresetRowMenu(const PresetSummary& preset, el::rect anchor)
{
    const std::string id = preset.id;
    const std::string name = preset.name;
    auto& commands = mSession.Commands();
    std::vector<MenuItem> items;
    items.push_back({Tr("common.details"), false, false, [this, id] {
                         mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), id] {
                             if (alive.lock())
                             {
                                 OpenLocalPresetDetail(id);
                             }
                         });
                     }});
    items.push_back({Tr("presets.moveToFolder"), false, false, [this, id, name] {
                         const auto flat = FlattenPresetFolders(mState.presetFolders);
                         std::vector<MenuItem> rows;
                         rows.push_back({Tr("common.noFolder"), false, false,
                                         [this, id] { mSession.Commands().MovePresetToFolder(id, kPresetFolderAll); }});

                         for (const auto& [f, depth] : flat)
                         {
                             const bool here =
                                 std::find(f->presetIds.begin(), f->presetIds.end(), id) != f->presetIds.end();
                             rows.push_back({std::string(static_cast<std::size_t>(depth) * 2, ' ') + f->name, here,
                                             false, [this, id, folderId = f->id] {
                                                 mSession.Commands().MovePresetToFolder(id, folderId);
                                             }});
                         }

                         PostMenu(Tr("presets.move", {{"name", name}}), std::move(rows));
                     }});

    for (const auto& s : mState.setlists)
    {
        if (s.id == mState.activeSetlistId)
        {
            items.push_back({Tr("presets.addTo", {{"name", s.name}}), false, false,
                             [&commands, id] { commands.AddSetlistSlot({}, id); }});
        }
    }

    // Multi-Rig: played alongside the presets already in the mix, or taken out of it.
    if (IsFeatureEnabled(mState, Feature::MultiRig))
    {
        const auto& inMix = mState.mixer.activePresetIds;

        if (std::find(inMix.begin(), inMix.end(), id) == inMix.end())
        {
            items.push_back(
                {Tr("presets.addToMultiRig"), false, false, [&commands, id] { commands.AddActivePreset(id); }});
        }
        else if (inMix.size() > 1) // the only one playing is no mix to leave
        {
            items.push_back({Tr("presets.removeFromMultiRig"), false, false, [this, id] { RemoveRig(id); }});
        }
    }

    if (preset.source == "user")
    {
        items.push_back({Tr("common.delete3"), false, false, [this, id] { DeleteWithConfirm(id); }});
    }

    OpenDropdown(anchor, std::move(items), 200.0f);
}

void Shell::OpenNewFolderPrompt(const std::string& parentId)
{
    PostPrompt(Tr("presets.newFolder"), "", Tr("presets.create"), [this, parentId](const std::string& entered) {
        mSession.Commands().CreatePresetFolder(entered, parentId);
    });
}

void Shell::OpenFolderMenu(const std::string& folderId, el::rect anchor)
{
    const auto* folder = FindPresetFolder(mState.presetFolders, folderId);

    if (folder == nullptr)
    {
        // Recents, Favourites and All Presets are lists, not folders: only a new one can be made.
        OpenDropdown(anchor, {{Tr("common.newFolder"), false, false, [this] { OpenNewFolderPrompt({}); }}}, 180.0f);
        return;
    }

    const std::string name = folder->name;
    std::vector<MenuItem> items;
    items.push_back({Tr("presets.newFolderInside"), false, false, [this, folderId] { OpenNewFolderPrompt(folderId); }});
    items.push_back({Tr("common.renameFolder"), false, false, [this, folderId, name] {
                         PostPrompt(Tr("common.renameFolder"), name, Tr("common.rename"),
                                    [this, folderId](const std::string& entered) {
                                        mSession.Commands().RenamePresetFolder(folderId, entered);
                                    });
                     }});
    items.push_back(
        {Tr("presets.moveInto"), false, false, [this, folderId, name] {
             const auto flat = FlattenPresetFolders(mState.presetFolders);
             std::vector<MenuItem> rows;
             rows.push_back({Tr("presets.theTopLevel"), false, false,
                             [this, folderId] { mSession.Commands().MovePresetFolder(folderId, {}); }});
             // Not into itself or a folder inside it: the engine refuses those anyway.
             const auto* self = FindPresetFolder(mState.presetFolders, folderId);

             for (const auto& [f, depth] : flat)
             {
                 if (f->id == folderId || (self != nullptr && FindPresetFolder(self->children, f->id) != nullptr))
                 {
                     continue;
                 }

                 rows.push_back(
                     {std::string(static_cast<std::size_t>(depth) * 2, ' ') + f->name, false, false,
                      [this, folderId, target = f->id] { mSession.Commands().MovePresetFolder(folderId, target); }});
             }

             PostMenu(Tr("presets.move", {{"name", name}}), std::move(rows));
         }});

    if (IsFeatureEnabled(mState, guitarfx::uiclient::Feature::ToneSharing))
    {
        items.push_back({Tr("common.createPack3"), false, false, [this, folderId] { OpenFolderPackFlow(folderId); }});
    }

    items.push_back({Tr("common.deleteFolder"), false, false, [this, folderId, name] {
                         mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), folderId, name] {
                             if (alive.lock())
                             {
                                 OpenConfirm(Tr("common.deleteFolder"),
                                             Tr("presets.deleteAndTheFoldersIn", {{"name", name}}), Tr("common.delete"),
                                             [this, folderId] {
                                                 mQuery.folderId = kPresetFolderAll;
                                                 mSession.Commands().DeletePresetFolder(folderId);
                                             });
                             }
                         });
                     }});
    OpenDropdown(anchor, std::move(items), 200.0f);
}

void Shell::SelectPresetBrowserFolder(const std::string& folderId)
{
    mQuery.folderId = folderId;
    mShowMultiRigs = false;
    mSession.Commands().SelectPresetFolder(folderId);
    Mark(kPage);
    RebuildPresetChooser();
}

Ptr Shell::BuildFolderColumn()
{
    // The virtual folders first, then the user's as a plain tree indented 12 px a level, as the
    // web's (.preset-folder-item), each with how many presets it lists, and New folder at the foot.
    // What can be done to a folder is in its "...", also on a right click or a hold.
    // Each takes a preset or another folder dragged onto it, and a folder of the user's can be
    // dragged onto another (presets/drag.ts, folderDrag.ts).
    std::vector<Ptr> rows;
    std::vector<std::string> parents; // the folder at each depth above the one being added
    const auto add = [&](const std::string& id, const std::string& label, std::size_t count, int depth, bool editable) {
        const bool chosen = mQuery.folderId == id && !mShowMultiRigs;
        auto row = std::make_shared<PresetFolderRow>(mTheme, label, std::to_string(count), chosen);
        row->onClick = [this, id] { SelectPresetBrowserFolder(id); };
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
            drag.fromChooser = true;
            content = LibraryDragSource(std::move(drag), content);
        }

        parents.resize(static_cast<std::size_t>(depth));
        DropSpot spot;
        spot.kind = DropSpot::Kind::Folder;
        spot.id = id;
        spot.depth = depth;
        spot.parentId = depth > 0 ? parents.back() : std::string();
        spot.inChooser = true;
        parents.push_back(id);
        auto line = FixedHeight(PresetFolderRow::Height(),
                                DropTarget(std::move(spot), Pad(static_cast<float>(depth) * 12.0f, 0, 0, 0, content)));
        rows.push_back(chosen && mChooserReveal ? std::make_shared<RevealedRow>(std::move(line)) : std::move(line));
    };
    const auto listed = [this](const std::string& folderId) {
        PresetQuery q;
        q.folderId = folderId;
        q.source = ActivePresetSourceFilter(mState);
        return FilterPresets(mState, q).size();
    };
    add(kPresetFolderRecents, Tr("common.recents"), listed(kPresetFolderRecents), 0, false);
    add(kPresetFolderFavorites, Tr("common.favourites"), listed(kPresetFolderFavorites), 0, false);
    add(kPresetFolderAll, Tr("common.allPresets"), listed(kPresetFolderAll), 0, false);

    for (const auto& [f, depth] : FlattenPresetFolders(mState.presetFolders))
    {
        add(f->id, f->name, listed(f->id), depth, true);
    }

    auto create = std::make_shared<PresetFolderRow>(mTheme, std::string("+ ") + Tr("presets.newFolder"), "", false);
    create->onClick = [this] { OpenNewFolderPrompt({}); };
    rows.push_back(VGap(4));
    rows.push_back(FixedHeight(PresetFolderRow::Height(), create));
    return AnchoredVScroll(Pad(0, 0, 8, 0, Col(rows)), mChooserFolderScroll);
}

Ptr Shell::BuildPresetListContent()
{
    if (mShowMultiRigs)
    {
        return BuildMultiRigList();
    }

    mQuery.tags = mPresetTags;
    mQuery.source = ActivePresetSourceFilter(mState);
    const auto presets = FilterPresets(mState, mQuery);
    const auto folders = PresetFolderPaths(mState.presetFolders);
    std::vector<Ptr> rows;

    for (const auto& p : presets)
    {
        const auto folder = folders.find(p.id);
        auto row = BuildPresetRow(p, folder != folders.end() ? folder->second : std::string(), rows.size() % 2 == 1);
        const bool reveal = mChooserReveal && p.id == mState.activePresetId;
        rows.push_back(reveal ? std::make_shared<RevealedRow>(std::move(row)) : std::move(row));
    }

    if (rows.empty())
    {
        // As the web's (.preset-list-empty): an empty library offers Tone Sharing's presets.
        const bool libraryEmpty = mState.presetList.empty();
        auto none = std::make_shared<Text>(
            mTheme, libraryEmpty ? Tr("app.noPresetsAvailableYet") : Tr("app.noPresetsMatchYourCurrent"), 14.0f);
        none->Colour(mTheme.TextMuted());
        rows.push_back(FixedHeight(32, PadXY(12, 0, none)));

        if (libraryEmpty && IsFeatureEnabled(mState, Feature::ToneSharing))
        {
            auto browse = std::make_shared<Button>(
                mTheme, Tr("app.browseToneSharing"),
                [this] {
                    CloseOverlay();
                    OpenTonesCommunity(TonesTab::Presets);
                },
                Button::Style::Primary);
            rows.push_back(FixedHeight(36, PadXY(12, 0, Row({browse, Stretch()}))));
        }
    }

    return AnchoredVScroll(Pad(0, 0, 10, 0, Col(rows)), mChooserListScroll);
}

void Shell::RebuildPresetList()
{
    // Typing in the search box: only the list changes, so the box keeps its focus.
    if (!mPresetListSlot)
    {
        return;
    }

    Fill(*mPresetListSlot, BuildPresetListContent());
    mSession.View().layout();
    mSession.View().refresh();
}
} // namespace nanoq::ui
