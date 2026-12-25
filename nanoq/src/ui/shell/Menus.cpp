// The shell's menus: the preset menu from the top bar, and the menu on a chain card.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/PresetBrowse.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <chrono>
#include <functional>

namespace nanoq::ui
{
using guitarfx::uiclient::ChainItem;
using guitarfx::uiclient::kInputNodeId;
using guitarfx::uiclient::kOutputNodeId;

std::string Shell::MoveTarget(const std::string& nodeId, int direction) const
{
    if (!mState.activePreset)
    {
        return {};
    }

    if (const auto* node = mState.activePreset->graph.FindNode(nodeId);
        node == nullptr || guitarfx::uiclient::IsBoundaryNode(*node) ||
        guitarfx::uiclient::IsSplitterType(node->type) || guitarfx::uiclient::IsMixerType(node->type))
    {
        return {};
    }

    const auto layout = guitarfx::uiclient::BuildChainLayout(mState.activePreset->graph);

    // A lane is what runs in series: the main row, or one branch of a parallel block. Each
    // slot has an anchor, the node whose output feeds what follows it: a node is its own
    // anchor, a parallel block's is where it joins. "Move after the anchor" is the engine's
    // reorder.
    struct LaneSlot
    {
        std::string anchor;
        std::string nodeId;
    };

    const auto moveIn = [&](const std::vector<LaneSlot>& lane, const std::string& head,
                            bool headIsSplit) -> std::string {
        for (std::size_t i = 0; i < lane.size(); ++i)
        {
            if (lane[i].nodeId != nodeId)
            {
                continue;
            }

            if (direction > 0)
            {
                return i + 1 < lane.size() ? lane[i + 1].anchor : std::string();
            }

            if (i == 0)
            {
                return {};
            }

            if (i >= 2)
            {
                for (std::size_t j = i - 1; j > 0; --j)
                {
                    if (!lane[j - 1].anchor.empty())
                    {
                        return lane[j - 1].anchor;
                    }
                }
            }

            // To the front of a branch would need the splitter's branch edge by port, which
            // the reorder request does not name.
            return headIsSplit ? std::string() : head;
        }

        return {};
    };

    // A row of items (the main row, or a branch) is a lane; a split nested in a branch is a slot
    // of that branch's lane, and its own branches lanes of their own.
    std::function<std::string(const std::vector<ChainItem>&, const std::string&, bool)> search =
        [&](const std::vector<ChainItem>& row, const std::string& head, bool headIsSplit) -> std::string {
        std::vector<LaneSlot> lane;

        for (const auto& item : row)
        {
            if (item.kind == ChainItem::Kind::Node)
            {
                lane.push_back({item.nodeId, item.nodeId});
                continue;
            }

            lane.push_back({item.joinNodeId, {}});

            for (const auto& branch : item.branches)
            {
                if (auto target = search(branch.items, item.splitNodeId, true); !target.empty())
                {
                    return target;
                }
            }
        }

        return moveIn(lane, head, headIsSplit);
    };

    return search(layout.items, kInputNodeId, false);
}

std::string Shell::LastNodeBeforeOutput() const
{
    if (!mState.activePreset)
    {
        return kInputNodeId;
    }

    const auto layout = guitarfx::uiclient::BuildChainLayout(mState.activePreset->graph);

    if (layout.items.empty())
    {
        return kInputNodeId;
    }

    const auto& last = layout.items.back();
    return last.kind == ChainItem::Kind::Node ? last.nodeId : last.joinNodeId;
}

void Shell::OpenNodeMenu(const std::string& nodeId, bool fromEditor)
{
    if (!mState.activePreset)
    {
        return;
    }

    auto& commands = mSession.Commands();
    const auto& graph = mState.activePreset->graph;
    const auto* node = graph.FindNode(nodeId);
    const bool boundary = nodeId == kInputNodeId || nodeId == kOutputNodeId ||
                          (node != nullptr && guitarfx::uiclient::IsBoundaryNode(*node));

    std::vector<MenuItem> items;

    if (boundary)
    {
        const bool isInput = nodeId == kInputNodeId || (node != nullptr && node->type == guitarfx::kNodeTypeInput);

        if (isInput)
        {
            items.push_back(
                {Tr("app.addEffectAtTheStart"), false, false, [this, nodeId] { OpenEffectPicker(nodeId); }});
        }

        if (!items.empty())
        {
            OpenMenu(isInput ? Tr("common.input") : Tr("common.output"), std::move(items));
        }

        return;
    }

    if (node == nullptr)
    {
        return;
    }

    // A splitter or mixer stands for its parallel block.
    if (guitarfx::uiclient::IsSplitterType(node->type) || guitarfx::uiclient::IsMixerType(node->type))
    {
        const auto layout = guitarfx::uiclient::BuildChainLayout(graph);

        if (const auto* item = layout.FindParallel(nodeId))
        {
            if (item->collapsible)
            {
                items.push_back({Tr("effects.backToOneLane"), false, false,
                                 [&commands, splitter = item->splitNodeId] { commands.CollapseSplit(splitter); }});
            }

            if (!item->joinNodeId.empty())
            {
                items.push_back({Tr("app.addEffectAfterTheBlend"), false, false,
                                 [this, join = item->joinNodeId] { OpenEffectPicker(join); }});
            }
        }

        if (guitarfx::uiclient::IsSplitterType(node->type))
        {
            items.insert(items.begin(), {Tr("app.showBranches"), false, false, [this, nodeId] { SelectNode(nodeId); }});
        }
        else
        {
            items.insert(items.begin(),
                         {Tr("app.showBranchLevels"), false, false, [this, nodeId] { SelectNode(nodeId); }});
        }

        OpenMenu(Tr("app.parallelLanes"), std::move(items));
        return;
    }

    const auto name = guitarfx::uiclient::NodeDisplayName(mState, *node);

    if (!fromEditor)
    {
        items.push_back({Tr("app.showControls"), false, false, [this, nodeId] { SelectNode(nodeId); }});
    }

    items.push_back({node->enabled ? Tr("app.turnOff") : Tr("app.turnOn"), false, false,
                     [&commands, nodeId, bypass = node->enabled] { commands.SetNodeBypassed(nodeId, bypass); }});

    if (!MoveTarget(nodeId, -1).empty())
    {
        items.push_back({Tr("common.moveEarlier"), false, false, [this, nodeId] {
                             if (const auto t = MoveTarget(nodeId, -1); !t.empty())
                             {
                                 mSession.Commands().MoveNode(nodeId, t);
                             }
                         }});
    }

    if (!MoveTarget(nodeId, 1).empty())
    {
        items.push_back({Tr("common.moveLater"), false, false, [this, nodeId] {
                             if (const auto t = MoveTarget(nodeId, 1); !t.empty())
                             {
                                 mSession.Commands().MoveNode(nodeId, t);
                             }
                         }});
    }

    if (node->type.rfind("composite:", 0) == 0 &&
        guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::CompositeEffects))
    {
        const std::string compId = node->type.substr(std::string("composite:").size());
        items.push_back({Tr("app.editComposite"), false, false, [this, compId] { OpenCompositeForEdit(compId); }});
    }

    items.push_back({Tr("app.replaceWith"), false, false, [this, nodeId] { OpenEffectPicker({}, nodeId); }});
    items.push_back({Tr("common.rename2"), false, false, [this, nodeId] { RenameNodeWithPrompt(nodeId); }});

    if (!node->title.empty())
    {
        items.push_back(
            {Tr("app.useTheAutomaticName"), false, false, [&commands, nodeId] { commands.RenameNode(nodeId, {}); }});
    }

    items.push_back({Tr("app.addEffectAfter"), false, false, [this, nodeId] { OpenEffectPicker(nodeId); }});
    items.push_back({Tr("app.remove"), false, false, [this, nodeId, name] {
                         OpenConfirm(Tr("common.removeEffect"), Tr("app.removeFromThisPreset", {{"name", name}}),
                                     Tr("common.remove"), [this, nodeId] {
                                         if (mSelectedNode == nodeId)
                                         {
                                             mSelectedNode.clear();
                                         }

                                         mSession.Commands().RemoveNode(nodeId);
                                     });
                     }});

    OpenMenu(name, std::move(items));
}

void Shell::SaveActivePreset(bool asNew)
{
    if (!mState.activePreset)
    {
        return;
    }

    if (mState.activePreset->composite.has_value())
    {
        SaveActiveCompositePreset(asNew);
        return;
    }

    // A factory preset is never overwritten: saving it saves a copy, as the web UI does.
    if (!asNew && !guitarfx::uiclient::SavesActivePresetAsCopy(mState))
    {
        mSession.Commands().SavePreset();
        return;
    }

    OpenPresetDetails(true);
}

void Shell::OpenAddMenu(el::rect anchor)
{
    const bool isComp = mState.activePreset && mState.activePreset->composite.has_value();
    std::vector<MenuItem> items{
        {Tr("common.addFx"), false, false, [this] { OpenEffectPicker(LastNodeBeforeOutput()); }},
    };

    if (!isComp)
    {
        items.push_back({Tr("app.addScene"), false, false, [this] { mSession.Commands().AddScene(); }});

        if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::CompositeEffects))
        {
            items.push_back(
                {Tr("presets.createCompositeEffect"), false, false, [this] { SaveCurrentPresetAsComposite(); }});
        }
    }

    const el::rect left{anchor.right - 205.0f, anchor.top - 8.0f, anchor.right, anchor.top - 8.0f};
    OpenDropdown(left, std::move(items), 200.0f, true);
}

void Shell::OpenPresetMenu(el::rect anchor)
{
    auto& commands = mSession.Commands();
    const bool havePreset = mState.activePreset.has_value();
    // What the web UI's toolbar allows (presets/toolbar.ts canModifyPreset).
    const bool canModify = havePreset && guitarfx::uiclient::CanModifyActivePreset(mState);
    const std::string presetId = mState.activePresetId;
    const std::string presetName = havePreset ? mState.activePreset->name : std::string();

    // Every command for a preset that has no button of its own on the bar, in the web UI's order
    // (preset-toolbar-row.html) and groups. What cannot be done now stays in its place, greyed.
    std::vector<MenuItem> items;
    const auto add = [&items](const std::string& label, bool enabled, std::function<void()> onChoose,
                              const std::string& tooltip = {}) {
        MenuItem item{label, false, false, std::move(onChoose)};
        item.disabled = !enabled;
        item.tooltip = tooltip;
        items.push_back(std::move(item));
    };
    const auto rule = [&items] { items.push_back({"", false, true, {}}); };

    // Goes on to a small menu of its own, in this one's place: an empty preset, or a basic chain.
    add(
        Tr("common.newPreset"), true, [this, anchor] { OpenNewPresetMenu(anchor); },
        Tr("presets.chooseANewPresetConfiguration"));
    add(Tr("common.saveAs"), havePreset, [this] { SaveActivePreset(true); }, Tr("presets.saveThisPresetAsA"));
    add(
        Tr("presets.editPresetDetails"), canModify, [this] { EditActivePreset(); },
        canModify ? "" : Tr("presets.saveAsToEditFactory"));
    rule();
    add(Tr("presets.loadRandomPreset"), true, [this] { LoadRandomPreset(); });
    add(Tr("app.backToPreviousPreset"), mPresetTrail.CanGoBack(), [this] { StepPresetTrail(-1); });
    add(Tr("app.forwardToNextPreset"), mPresetTrail.CanGoForward(), [this] { StepPresetTrail(1); });
    rule();
    add(Tr("presets.publishToToneSharing"), havePreset, [this] { OpenPublishPresetFlow(); });

    if (havePreset && !mState.activePreset->composite.has_value() &&
        guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::CompositeEffects))
    {
        add(Tr("presets.createCompositeEffect"), true, [this] { SaveCurrentPresetAsComposite(); });
    }

    // The web UI's Export preset: a .soundshed.preset through a save dialog.
    add(Tr("presets.exportPreset"), havePreset, [&commands, presetId, presetName] {
        commands.ExportPresetArchive({presetId}, presetName.empty() ? presetId : presetName);
    });

    // A preset archive opened for this session only (presets/toolbar.ts): written out whole, or
    // closed to bring the normal library back.
    const bool session = mState.presetArchiveSession.has_value();

    if (session)
    {
        const auto count = mState.presetList.size();
        add(
            Tr("presets.exportArchiveSession"), count > 0, [&commands] { commands.ExportPresetArchiveSession(); },
            Tr("presets.exportArchiveSessionPresets", {{"count", count}}));
    }

    add(Tr("presets.importPreset"), true, [this] { ImportPresetArchive({}); }, Tr("presets.importAPresetFile"));

    if (session)
    {
        add(
            Tr("presets.exitArchiveSession"), true,
            [this, &commands] { KeepChangesThen([&commands] { commands.EndPresetArchiveSession(); }); },
            Tr("presets.exitArchiveSessionAndRestore"));
    }

    rule();
    add(
        Tr("common.deletePreset"), canModify, [this, presetId] { DeleteWithConfirm(presetId); },
        canModify ? "" : Tr("presets.cannotDeleteFactoryPresets"));
    items.back().tint = canModify ? Theme::ArgbOf(mTheme.Error()) : 0;

    OpenDropdown(anchor, std::move(items), 220.0f);
}

void Shell::ImportPresetArchive(const std::string& path)
{
    // As the web UI's Import Preset: the engine reads the archive (picking it first when there is
    // no path), installs its presets in a folder named after it, and answers under this id.
    const auto now =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();
    const std::string requestId = "zip-" + std::to_string(now);
    mSession.Commands().ImportPresetArchiveFile(requestId, path);

    // Told once it is in; a failure is the engine's own error notice.
    mImportWatch = mSession.Client().Subscribe(guitarfx::uiclient::Topic::Tones, [this, requestId] {
        const auto it = mState.toneInstalls.find(requestId);

        if (it == mState.toneInstalls.end() || it->second.status == guitarfx::uiclient::ToneInstall::Status::Installing)
        {
            return;
        }

        if (it->second.status == guitarfx::uiclient::ToneInstall::Status::Installed)
        {
            const auto count = it->second.presetIds.size();
            ShowToast(Tr("common.presetImported"), Tr("tones.presetsAdded", {{"count", count}}), false);
        }

        // Not from inside the callback that holds it.
        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
            if (alive.lock())
            {
                mImportWatch = {};
            }
        });
    });
}

void Shell::OfferPresetArchiveDrop(const std::string& path)
{
    // Into the library, or opened as a session of the archive's presets alone, which leaves the
    // library as it is (presets/archive.ts handleDroppedPresetPack).
    const std::string title = guitarfx::util::PathToUtf8(guitarfx::util::PathFromUtf8(path).filename());
    const float width = std::min(460.0f, std::max(240.0f, ViewSize().x - 48.0f));
    const std::string question = Tr("presets.importPackIntoYourLibrary", {{"title", title}});
    auto body = std::make_shared<Paragraph>(mTheme, question, width - 40.0f, metrics::kTextSize);
    body->Colour(mTheme.ModalTextSecondary());
    const auto session = [this, path, title] {
        CloseOverlay();
        KeepChangesThen([this, path, title] {
            if (mSession.Commands().StartPresetArchiveSession(path))
            {
                ShowToast(Tr("presets.loadingPresetArchiveSession"), title, false);
            }
            else
            {
                ShowToast(Tr("presets.presetArchiveSessionFailed"), Tr("app.couldNotRead", {{"title", title}}), true);
            }
        });
    };
    const auto import = [this, path] {
        CloseOverlay();
        ImportPresetArchive(path);
    };
    ShowDialog({.title = Tr("presets.presetPackDrop"),
                .body = Col({body, Stretch()}),
                .actions = {DialogButton(
                                Tr("common.cancel"), [this] { CloseOverlay(); }, false),
                            DialogButton(Tr("presets.openWithoutImporting"), session, false),
                            DialogButton(Tr("common.import2"), import, true)},
                .width = width,
                .height = kDialogHeaderHeight + kDialogFooterHeight + 36.0f + std::max(50.0f, body->Height()),
                .description = question});
}
} // namespace nanoq::ui
