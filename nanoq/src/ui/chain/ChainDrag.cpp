// Dragging in the chain strip: a card moved along the chain, an effect dragged out of the FX
// Library onto it, and model and IR files dropped on it from the desktop.

#include "ui/shell/Shell.h"

#include "ui/chain/ChainWires.h"
#include "ui/input/SystemPreferences.h"

#include "ui/UiText.h"
#include "uiclient/ChainDropRules.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/ExposedResources.h"
#include "uiclient/FxMarks.h"
#include "uiclient/NodeLabels.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <cmath>

namespace nanoq::ui
{
using guitarfx::uiclient::kInputNodeId;
using guitarfx::uiclient::kOutputNodeId;

guitarfx::uiclient::NodeDropTarget Shell::DropTargetAt(el::point to, const std::string& except)
{
    using namespace guitarfx::uiclient;
    NodeDropTarget target;

    if (!mHitMap || !mState.activePreset)
    {
        return target;
    }

    auto& hits = *mHitMap;
    const auto& graph = mState.activePreset->graph;
    const auto* dragged = except.empty() ? nullptr : hits.FindCard(except);

    // What is under the pointer: another card, else a cable (a band round its line, as it is
    // thin). The output takes the card before it (its cable in), never a place after it.
    for (const auto& card : hits.cards)
    {
        if (card.nodeId == except || !card.bounds.includes(to))
        {
            continue;
        }

        const auto incoming = IncomingEdges(graph, card.nodeId);

        if (card.nodeId == kOutputNodeId || graph.FindNode(card.nodeId) == nullptr ||
            graph.FindNode(card.nodeId)->type == guitarfx::kNodeTypeOutput)
        {
            if (incoming.size() == 1)
            {
                target.kind = NodeDropTarget::Kind::Edge;
                target.edge = incoming.front();
            }

            break;
        }

        target.kind = NodeDropTarget::Kind::Node;
        target.nodeId = card.nodeId;
        target.incoming = incoming;

        if (dragged != nullptr)
        {
            const float cardMidY = (card.bounds.top + card.bounds.bottom) * 0.5f;
            const float dragMidY = (dragged->bounds.top + dragged->bounds.bottom) * 0.5f;
            const float rowTol = std::min(card.bounds.height(), dragged->bounds.height()) * 0.5f;
            const bool sameRow = std::abs(cardMidY - dragMidY) <= rowTol;
            target.isLeftOfDragged =
                sameRow ? (card.bounds.left + card.bounds.right) < (dragged->bounds.left + dragged->bounds.right)
                        : cardMidY < dragMidY;
        }
        else
        {
            target.isLeftOfDragged = false;
        }

        break;
    }

    if (target.kind == NodeDropTarget::Kind::None)
    {
        for (const auto& cable : hits.cables)
        {
            if (cable.bounds.inset(-2.0f, cable.bounds.height() * 0.5f - 18.0f).includes(to))
            {
                target.kind = NodeDropTarget::Kind::Edge;
                target.edge = cable.edge;
                break;
            }
        }
    }

    return target;
}

void Shell::DragCard(const std::string& nodeId, el::point from, el::point to, bool done)
{
    using namespace guitarfx::uiclient;

    if (!mHitMap || !mState.activePreset)
    {
        return;
    }

    auto& hits = *mHitMap;
    const auto& graph = mState.activePreset->graph;
    const auto* dragged = hits.FindCard(nodeId);
    const auto target = DropTargetAt(to, nodeId);

    // Let go over another line of a wrapped chain: a card there spans the pointer's height but
    // not the dragged card's.
    bool anotherLine = false;

    if (dragged != nullptr && (to.y < dragged->bounds.top || to.y > dragged->bounds.bottom))
    {
        for (const auto& card : hits.cards)
        {
            if (to.y >= card.bounds.top && to.y <= card.bounds.bottom)
            {
                anotherLine = true;
                break;
            }
        }
    }

    const auto action = ResolveNodeDrop(nodeId, target, to.x - from.x, to.y - from.y, anotherLine);

    // While dragging, light where it would land.
    hits.hoverNode.clear();
    hits.hoverEdge.reset();

    if (!done)
    {
        if (action.kind == NodeDropAction::Kind::ReorderAfterNode)
        {
            hits.hoverNode = action.targetNodeId;
        }
        else if (action.kind == NodeDropAction::Kind::ReorderToEdge)
        {
            hits.hoverEdge = action.edge;
        }

        mSession.View().refresh();
        return;
    }

    auto& commands = mSession.Commands();

    switch (action.kind)
    {
    case NodeDropAction::Kind::ReorderAfterNode:
        commands.MoveNode(nodeId, action.targetNodeId);
        break;
    case NodeDropAction::Kind::ReorderToEdge:
        commands.MoveNodeToEdge(nodeId, action.edge);
        break;
    case NodeDropAction::Kind::ToggleBypass:

        if (const auto* node = graph.FindNode(nodeId))
        {
            commands.SetNodeBypassed(nodeId, node->enabled);
        }

        break;
    case NodeDropAction::Kind::None:
        break;
    }

    if (action.kind != NodeDropAction::Kind::None)
    {
        NoteChainEdit();
    }

    mSession.View().refresh();
}

void Shell::DragLibraryEffect(const guitarfx::uiclient::FxLibraryItem& item, el::point to, bool done)
{
    using namespace guitarfx::uiclient;

    // Its name follows the pointer until it is let go.
    if (!done)
    {
        if (!mDragGhost)
        {
            mDragGhost = std::make_shared<DragGhost>(mTheme, item.name);
            mSession.View().add(mDragGhost);
        }

        std::static_pointer_cast<DragGhost>(mDragGhost)->MoveTo(to);
    }
    else if (mDragGhost)
    {
        RemoveLayer(std::move(mDragGhost));
        mDragGhost.reset();
    }

    // Over a card it goes after that card; over a cable, onto it (the output's card means its
    // cable in).
    const auto target = DropTargetAt(to, {});

    if (mHitMap)
    {
        mHitMap->hoverNode.clear();
        mHitMap->hoverEdge.reset();

        if (!done && target.kind == NodeDropTarget::Kind::Node)
        {
            mHitMap->hoverNode = target.nodeId;
        }
        else if (!done && target.kind == NodeDropTarget::Kind::Edge)
        {
            mHitMap->hoverEdge = target.edge;
        }
    }

    if (done && target.kind != NodeDropTarget::Kind::None)
    {
        CloseOverlay();
        RecordFxRecent(mSession.Commands(), mState, item.Key());
        ExpectAddedNode();

        if (target.kind == NodeDropTarget::Kind::Node)
        {
            mSession.Commands().AddNode(item.type, target.nodeId, item.options);
        }
        else
        {
            mSession.Commands().AddNodeOnEdge(item.type, target.edge, item.options);
        }
    }

    mSession.View().refresh();
}

namespace
{
/// The files in a drop, as paths (Elements hands them over as file:// lines).
std::vector<std::string> DroppedPaths(const el::drop_info& info)
{
    std::vector<std::string> paths;
    const auto it = info.data.find("text/uri-list");

    if (it == info.data.end() || !std::holds_alternative<std::string>(it->second))
    {
        return paths;
    }

    std::istringstream lines(std::get<std::string>(it->second));

    for (std::string line; std::getline(lines, line);)
    {
        if (!line.empty() && line.back() == '\r')
        {
            line.pop_back();
        }

        if (line.rfind("file://", 0) == 0)
        {
            line = line.substr(7);
        }

        if (!line.empty())
        {
            paths.push_back(line);
        }
    }

    return paths;
}

/// "nam" for a model, "ir" for an impulse response, else empty.
std::string ResourceTypeOfFile(const std::string& path)
{
    const auto ext = Lower(guitarfx::util::PathToUtf8(guitarfx::util::PathFromUtf8(path).extension()));

    if (ext == ".nam")
    {
        return "nam";
    }

    if (ext == ".wav")
    {
        return "ir";
    }

    return {};
}
} // namespace

std::optional<Shell::ResourceDropSlot> Shell::ResourceDropSlotForNode(const std::string& nodeId,
                                                                      const std::string& resourceType) const
{
    if (resourceType.empty() || !mState.activePreset)
    {
        return std::nullopt;
    }

    const auto* node = mState.activePreset->graph.FindNode(nodeId);

    if (node == nullptr || node->type == guitarfx::kNodeTypeInput || node->type == guitarfx::kNodeTypeOutput)
    {
        return std::nullopt;
    }

    const auto exposed = guitarfx::uiclient::NodeExposedResources(mState, *node);
    const bool isComposite = node->type.rfind("composite:", 0) == 0;

    for (std::size_t i = 0; i < exposed.size(); ++i)
    {
        if (exposed[i].resourceType == resourceType)
        {
            const int index = isComposite ? static_cast<int>(i) : exposed[i].resourceIndex;
            return ResourceDropSlot{index, exposed[i].resourceId};
        }
    }

    const auto* type = mState.FindEffectType(node->type);

    if (type != nullptr && type->resourceType == resourceType)
    {
        return ResourceDropSlot{0, {}};
    }

    return std::nullopt;
}

bool Shell::ChainVisible() const
{
    return (PlayStageShown() && !ChainCollapsed()) || (!Split() && mPage == Page::Chain);
}

void Shell::ShowResourceDropStrip(const std::string& resourceType)
{
    if (mResourceDropStripOpen || ChainVisible() || !mState.activePreset || !mDropStripSlot || resourceType.empty())
    {
        return;
    }

    mDropStripShownAt = UiSession::Now();
    mResourceDropStripOpen = true;
    mDropStripAnimating = !ReducedMotion();
    Fill(*mDropStripSlot, BuildResourceDropStrip(resourceType));

    if (*mAlive)
    {
        mSession.View().layout(*mDropStripSlot);
        mSession.View().refresh();
    }
}

void Shell::HideResourceDropStrip()
{
    if (!mResourceDropStripOpen && !mDropStripHitMap)
    {
        return;
    }

    mResourceDropStripOpen = false;
    mDropStripAnimating = false;
    mDropStripHitMap.reset();

    if (mDropStripSlot)
    {
        Fill(*mDropStripSlot, std::make_shared<NoHit>());

        if (*mAlive)
        {
            mSession.View().layout(*mDropStripSlot);
            mSession.View().refresh();
        }
    }
}

void Shell::DragResourceToChain(const ResourceChainDrag& drag, el::point to, bool done)
{
    if (!*mAlive || drag.resourceType.empty())
    {
        return;
    }

    if (!done)
    {
        if (!mResourceDropStripOpen && !ChainVisible() && mState.activePreset)
        {
            ShowResourceDropStrip(drag.resourceType);
        }

        if (!mDragGhost)
        {
            const std::string badge = drag.resourceType == "ir" ? Tr("common.ir") : "NAM";
            mDragGhost = std::make_shared<DragGhost>(mTheme, drag.name, badge);
            mSession.View().add(mDragGhost);
        }

        std::static_pointer_cast<DragGhost>(mDragGhost)->MoveTo(to);
    }
    else if (mDragGhost)
    {
        RemoveLayer(std::move(mDragGhost));
        mDragGhost.reset();
    }

    std::string hitNode;
    std::optional<ResourceDropSlot> hitSlot;
    auto activeHits = mDropStripHitMap ? mDropStripHitMap : mHitMap;

    if (activeHits)
    {
        activeHits->compatibleNodes.clear();
        activeHits->hoverNode.clear();
        activeHits->hoverEdge.reset();

        if (!done && mState.activePreset)
        {
            for (const auto& node : mState.activePreset->graph.nodes)
            {
                if (ResourceDropSlotForNode(node.id, drag.resourceType).has_value())
                {
                    activeHits->compatibleNodes.push_back(node.id);
                }
            }
        }

        for (const auto& card : activeHits->cards)
        {
            const auto slot = ResourceDropSlotForNode(card.nodeId, drag.resourceType);

            if (!slot)
            {
                continue;
            }

            if (card.bounds.includes(to))
            {
                hitNode = card.nodeId;
                hitSlot = slot;
            }
        }

        if (!done && !hitNode.empty())
        {
            activeHits->hoverNode = hitNode;
        }
    }

    if (done)
    {
        HideResourceDropStrip();
    }

    if (*mAlive)
    {
        mSession.View().refresh();
    }

    if (!done || hitNode.empty() || !hitSlot)
    {
        return;
    }

    const std::string activePresetId = mState.activePreset ? mState.activePreset->id : std::string();
    const auto alive = std::weak_ptr<bool>(mAlive);
    const auto applyId = [this, activePresetId, hitNode, resourceType = drag.resourceType,
                          slot = *hitSlot](const std::string& id) {
        if (!mState.activePreset || (!activePresetId.empty() && mState.activePreset->id != activePresetId) ||
            mState.activePreset->graph.FindNode(hitNode) == nullptr)
        {
            return false;
        }

        mSession.Commands().SetNodeResource(hitNode, resourceType, id, slot.resourceIndex);
        NoteChainEdit();
        Mark(kChain | kPage);
        return true;
    };

    switch (drag.kind)
    {
    case ResourceChainDrag::Kind::Library:

        if (!drag.resourceId.empty())
        {
            applyId(drag.resourceId);
        }

        break;

    case ResourceChainDrag::Kind::FolderFile:

        if (!drag.resourceId.empty())
        {
            applyId(drag.resourceId);
        }
        else if (!drag.filePath.empty())
        {
            // A folder file not in the library yet auditions in the dropped slot with Keep/Revert
            // and is added to the library only when kept (item 22).
            AuditionResource(drag, {}, std::pair{hitNode, *hitSlot});
        }

        break;

    case ResourceChainDrag::Kind::Tone3000Model: {
        const std::string existingId = !drag.resourceId.empty() ? drag.resourceId : ("tone3000:" + drag.model.id);

        if (mState.FindLibraryResource(drag.resourceType, existingId) != nullptr)
        {
            applyId(existingId);
            break;
        }

        ShowToast(Tr("common.tone3000"), Tr("common.importing2", {{"name", drag.name}}), false);
        const std::string cat =
            drag.resourceType == "ir" ? (drag.tone.gear == "space" ? "reverb" : "cab") : drag.tone.gear;
        mSession.Tones().ImportTone3000(
            drag.tone, drag.model, drag.resourceType, cat,
            [this, alive, applyId, name = drag.name](const std::string& id, const std::string& error) {
                if (alive.expired())
                {
                    return;
                }

                if (!error.empty() || id.empty())
                {
                    ShowToast(Tr("common.tone3000"),
                              error.empty() ? (Tr("library.couldNotImport", {{"name", name}})) : error, true);
                    return;
                }

                if (applyId(id))
                {
                    ShowToast(Tr("common.tone3000"), Tr("library.loadedIntoSignalChain", {{"name", name}}), false);
                }
            });
        break;
    }

    case ResourceChainDrag::Kind::Tone3000Tone: {
        ShowToast(Tr("common.tone3000"), Tr("common.loading3", {{"name", drag.name}}), false);
        const auto tone = drag.tone;
        const auto resourceType = drag.resourceType;
        const auto name = drag.name;
        mSession.Tones().Tone3000Models(
            tone.id, [this, alive, tone, resourceType, name, applyId](
                         const std::vector<guitarfx::uiclient::tone3000::Model>& models, const std::string& error) {
                if (alive.expired())
                {
                    return;
                }

                if (!error.empty() || models.empty())
                {
                    ShowToast(Tr("common.tone3000"),
                              error.empty() ? (Tr("library.noModelsFoundFor", {{"name", name}})) : error, true);
                    return;
                }

                const guitarfx::uiclient::tone3000::Model* chosen = &models.front();

                for (const auto& m : models)
                {
                    if (mState.FindLibraryResource(resourceType, "tone3000:" + m.id) != nullptr)
                    {
                        chosen = &m;
                        break;
                    }
                }

                const std::string existingId = "tone3000:" + chosen->id;

                if (mState.FindLibraryResource(resourceType, existingId) != nullptr)
                {
                    if (applyId(existingId))
                    {
                        ShowToast(Tr("common.tone3000"),
                                  Tr("library.loadedIntoSignalChain",
                                     {{"name", (chosen->name.empty() ? name : chosen->name)}}),
                                  false);
                    }

                    return;
                }

                const std::string cat = resourceType == "ir" ? (tone.gear == "space" ? "reverb" : "cab") : tone.gear;
                const std::string chosenName = chosen->name.empty() ? name : chosen->name;
                mSession.Tones().ImportTone3000(
                    tone, *chosen, resourceType, cat,
                    [this, alive, applyId, chosenName](const std::string& id, const std::string& importErr) {
                        if (alive.expired())
                        {
                            return;
                        }

                        if (!importErr.empty() || id.empty())
                        {
                            ShowToast(Tr("common.tone3000"),
                                      importErr.empty() ? (Tr("library.couldNotImport", {{"name", chosenName}}))
                                                        : importErr,
                                      true);
                            return;
                        }

                        if (applyId(id))
                        {
                            ShowToast(Tr("common.tone3000"),
                                      Tr("library.loadedIntoSignalChain", {{"name", chosenName}}), false);
                        }
                    });
            });
        break;
    }
    }
}

std::optional<std::pair<std::string, Shell::ResourceDropSlot>> Shell::FindResourceLoadTarget(
    const std::string& resourceType) const
{
    if (!mState.activePreset || resourceType.empty())
    {
        return std::nullopt;
    }

    std::vector<std::string> candidateIds;

    if (!mSelectedNode.empty())
    {
        candidateIds.push_back(mSelectedNode);
    }

    for (const auto& node : mState.activePreset->graph.nodes)
    {
        if (node.id != mSelectedNode)
        {
            candidateIds.push_back(node.id);
        }
    }

    for (const auto& nid : candidateIds)
    {
        if (auto slot = ResourceDropSlotForNode(nid, resourceType))
        {
            return std::make_pair(nid, *slot);
        }
    }

    return std::nullopt;
}

void Shell::QuickLoadResourceToChain(const ResourceChainDrag& drag)
{
    if (!mState.activePreset || drag.resourceType.empty())
    {
        return;
    }

    std::string hitNode;
    std::optional<ResourceDropSlot> hitSlot;

    if (const auto target = FindResourceLoadTarget(drag.resourceType))
    {
        hitNode = target->first;
        hitSlot = target->second;
    }

    if (hitNode.empty() || !hitSlot)
    {
        const std::string needed =
            drag.resourceType == "ir" ? Tr("effects.irCabinetOrIrReverb") : Tr("effects.namAmpOrNamPedal");
        ShowToast(Tr("effects.noCompatibleNode"), Tr("effects.addANodeToThe", {{"needed", needed}}), false);
        return;
    }

    const auto applyId = [this, hitNode, resourceType = drag.resourceType, slot = *hitSlot,
                          name = drag.name](const std::string& id) {
        mSession.Commands().SetNodeResource(hitNode, resourceType, id, slot.resourceIndex);
        NoteChainEdit();
        Mark(kChain | kPage);
        ShowToast(Tr("effects.loadedIntoSignalChain"), name, false);
    };

    if (drag.kind == ResourceChainDrag::Kind::Library)
    {
        if (!drag.resourceId.empty())
        {
            applyId(drag.resourceId);
        }

        return;
    }

    if (drag.kind == ResourceChainDrag::Kind::FolderFile)
    {
        if (!drag.resourceId.empty())
        {
            applyId(drag.resourceId);
        }
        else if (!drag.filePath.empty())
        {
            // A file not in the library is listened to in the node it was dropped on, as its play
            // button would: kept or put back from the bar, and added to the library only when kept.
            const auto selected = std::exchange(mSelectedNode, hitNode);
            AuditionResource(drag);
            mSelectedNode = selected;
        }

        return;
    }
}

std::string Shell::FileDropTarget(const std::string& resourceType, el::point where) const
{
    if (resourceType.empty() || !mState.activePreset)
    {
        return {};
    }

    const auto takes = [&](const std::string& nodeId) {
        return ResourceDropSlotForNode(nodeId, resourceType).has_value();
    };

    // The card under the pointer, else the effect whose editor is showing.
    if (mHitMap)
    {
        for (const auto& card : mHitMap->cards)
        {
            if (card.bounds.includes(where))
            {
                return takes(card.nodeId) ? card.nodeId : std::string();
            }
        }
    }

    if (PlayShown() && !mSelectedNode.empty() && takes(mSelectedNode))
    {
        return mSelectedNode;
    }

    return {};
}

void Shell::TrackFileDrop(const el::drop_info& info, bool leaving)
{
    const auto paths = leaving ? std::vector<std::string>{} : DroppedPaths(info);
    TrackPracticeDrop(paths, leaving);

    if (!mHitMap)
    {
        return;
    }

    std::string target;

    if (!paths.empty())
    {
        target = FileDropTarget(ResourceTypeOfFile(paths.front()), info.where);
    }

    if (target != mHitMap->hoverNode)
    {
        mHitMap->hoverNode = target;
        mSession.View().refresh();
    }
}

bool Shell::DropFiles(const el::drop_info& info)
{
    TrackPracticeDrop({}, true);

    if (mHitMap && !mHitMap->hoverNode.empty())
    {
        mHitMap->hoverNode.clear();
        mSession.View().refresh();
    }

    const auto paths = DroppedPaths(info);

    if (paths.empty())
    {
        return false;
    }

    if (DropPracticeTrack(paths) || DropRiffAudio(paths))
    {
        return true;
    }

    const auto& path = paths.front();

    // A preset archive, wherever it lands, is imported or opened for this session only, as the
    // user chooses (presets/archive.ts findDroppedPresetPackCandidate, handleDroppedPresetPack).
    {
        const std::string lower = Lower(path);

        for (const std::string suffix : {".soundshed.preset", ".soundshed.presets"})
        {
            if (lower.size() > suffix.size() && lower.compare(lower.size() - suffix.size(), suffix.size(), suffix) == 0)
            {
                OfferPresetArchiveDrop(path);
                return true;
            }
        }
    }

    const auto resourceType = ResourceTypeOfFile(path);
    const auto nodeId = FileDropTarget(resourceType, info.where);

    if (nodeId.empty())
    {
        if (!resourceType.empty())
        {
            ShowToast(Tr("effects.dropItOnAModel"),
                      Tr("effects.aGoesIntoAnEffect",
                         {{"resourceType", std::string(resourceType == "nam" ? "model" : Tr("common.ir"))}}),
                      false);
        }

        return !resourceType.empty();
    }

    // Into the library where it is, and into that effect's matching resource slot.
    const auto slot = ResourceDropSlotForNode(nodeId, resourceType);
    const int slotIndex = slot ? slot->resourceIndex : 0;
    const auto name = guitarfx::util::PathToUtf8(guitarfx::util::PathFromUtf8(path).stem());
    mSession.Commands().SaveLocalLibraryResource(resourceType, path, name, nlohmann::json::object(), nodeId, slotIndex);
    NoteChainEdit();
    return true;
}
} // namespace nanoq::ui
