// What can be done to a preset or a folder of the library, from its "..." in the chooser and in
// Tones > Your Presets: load it (asking first when there are unsaved changes), show its details,
// file it, add it to the setlist or the Multi-Rig, delete it. Every edit is an engine command,
// answered with the new state.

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

void Shell::LoadWithConfirm(const std::string& presetId, bool showChain)
{
    if (presetId == mState.activePresetId)
    {
        if (showChain)
        {
            ShowPage(Page::Chain);
        }

        return;
    }

    // Shown as loading only once the load is on its way: Cancel leaves the row as it was.
    KeepChangesThen([this, presetId, showChain] {
        mLoadingPresetId = presetId;
        mSession.Commands().LoadPreset(presetId);

        if (showChain)
        {
            ShowPage(Page::Chain);
        }

        Mark(kPage);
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
    KeepChangesThen([this, direction] { mSession.Commands().StepPreset(direction, ShownPresets()); });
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

    if (IsFeatureEnabled(mState, guitarfx::uiclient::Feature::OnlineTones))
    {
        items.push_back({Tr("common.createPack3"), false, false, [this, folderId] { OpenFolderPackFlow(folderId); }});
    }

    items.push_back({Tr("common.deleteFolder"), false, false, [this, folderId, name] {
                         mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), folderId, name] {
                             if (alive.lock())
                             {
                                 OpenConfirm(Tr("common.deleteFolder"),
                                             Tr("presets.deleteAndTheFoldersIn", {{"name", name}}), Tr("common.delete"),
                                             [this, folderId] { mSession.Commands().DeletePresetFolder(folderId); });
                             }
                         });
                     }});
    OpenDropdown(anchor, std::move(items), 200.0f);
}
} // namespace nanoq::ui
