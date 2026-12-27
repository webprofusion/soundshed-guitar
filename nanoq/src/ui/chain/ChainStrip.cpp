// The chain strip: the active preset's signal chain drawn as the web UI draws it
// (core/ui/ts/signalPath.ts, css/signal-path/): the input, each effect as a card with its icon,
// the output, cables between them with a + on each to insert an effect there, and parallel
// branches stacked between a split and the mixer that joins them. When the chain is wider than
// the window it wraps onto more lines, joined by a cable that runs back under each line
// (signalPath/chainRow.ts), instead of scrolling sideways.
//
// A tap selects a card; the power button in its corner (shown on hover, and while it is off)
// bypasses it; a double tap opens the effect picker to replace it; a right click opens its menu.

#include "ui/shell/Shell.h"

#include "ui/chain/ChainWires.h"
#include "ui/input/SystemPreferences.h"
#include "ui/shell/FrameParts.h"

#include "ui/UiText.h"
#include "ui/widgets/Scaled.h"
#include "uiclient/ChainDropRules.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/EffectLayouts.h"
#include "uiclient/ExposedResources.h"
#include "uiclient/FxMarks.h"
#include "uiclient/NodeLabels.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <utility>
#include <map>
#include <sstream>
#include <variant>

namespace nanoq::ui
{
using guitarfx::uiclient::ChainItem;
using guitarfx::uiclient::kInputNodeId;

namespace
{
/// A card's signal light from the telemetry feed: `levels` is its node's reading, or null for the
/// input and output, which have their own.
NodeCard::Light CardLight(const guitarfx::uiclient::ClientState& state, const NodeCard& card,
                          const std::string& levelsKey)
{
    const auto lightFor = [](const guitarfx::uiclient::LevelReading& reading) {
        if (reading.clipped)
        {
            return NodeCard::Light::Clip;
        }

        if (reading.channelCount > 0 && reading.peakDb > -60.0)
        {
            return NodeCard::Light::Live;
        }

        return NodeCard::Light::Idle;
    };
    const auto& telemetry = state.telemetry;

    if (card.BoundaryKind() == NodeCard::Boundary::Input)
    {
        return lightFor(telemetry.input);
    }

    if (card.BoundaryKind() == NodeCard::Boundary::Output)
    {
        return lightFor(telemetry.output);
    }

    if (!card.Enabled())
    {
        return NodeCard::Light::None;
    }

    const auto it = telemetry.nodes.find(levelsKey);
    return it != telemetry.nodes.end() ? lightFor(it->second) : NodeCard::Light::Idle;
}
} // namespace

using guitarfx::uiclient::kOutputNodeId;

namespace
{
/// One unit the chain wraps by: a cable and what it leads into (as chainRow.ts's segments).
struct Segment
{
    std::vector<Ptr> parts;
    float width = 0.0f;
    float height = 0.0f; // past the row's own, for a parallel block
    float cards = 0.0f;  // its tallest box (a card, or a parallel block's), which the lines space by
    std::string last;    // its last node: a wrap after it carries that node's signal
};

/// A node class's accent on the chain (css/signal-path/nodes.css, .signal-node.amp and the rest):
/// not the library's category colours, which are brighter.
el::color NodeAccent(const std::string& nodeClass)
{
    static const std::map<std::string, std::uint32_t> kAccents{
        {"amp", 0xf0a24c},        {"cab", 0xaeb9d0},   {"eq", 0x61b4d6},     {"dynamics", 0xcf7575},
        {"modulation", 0x8c79db}, {"delay", 0x64c2aa}, {"reverb", 0x7fa4ee}, {"utility", 0x97a1b4}};
    const auto it = kAccents.find(nodeClass);
    return Theme::Argb(0xff000000u | (it != kAccents.end() ? it->second : 0x97a1b4u));
}
} // namespace

std::string Shell::ChainSignature() const
{
    if (!mState.activePreset)
    {
        return {};
    }

    // The width decides where lines wrap, so a resize past a break redraws; the stage's height
    // (the looper strip's coming and going too) whether the chain scrolls, and the split its cap.
    std::string s = mSelectedNode + "|" + mState.activePresetId + "|" + mState.activeSceneId + "|" +
                    std::to_string(static_cast<int>(ViewSize().x / 16.0f)) + "x" +
                    std::to_string(static_cast<int>(StageHeight() / 24.0f)) + "z" + std::to_string(ChainZoom()) +
                    (Split() ? "s" : "t") + (mWide ? "w" : "") +
                    (mPage == Page::Pads ? "p" : ""); // which leaves the pads more room

    for (const auto& node : mState.activePreset->graph.nodes)
    {
        s += "|" + node.id + ":" + node.type + ":" + (node.enabled ? "1" : "0") + ":" +
             guitarfx::uiclient::NodeDisplayName(mState, node) + ":" +
             guitarfx::uiclient::NodeArchitectureBadge(mState, node);

        // The card's avatar comes from its layout's picture, which can arrive after the chain.
        if (const auto* layout = guitarfx::uiclient::ResolveLayoutForNode(mState, node))
        {
            s += ":L" + layout->layoutId + "#" + std::to_string(layout->thumbnailDataUrl.size());
        }
    }

    s += "|fx" + std::to_string(mState.customEffects.size());

    for (const auto& edge : mState.activePreset->graph.edges)
    {
        s += "|" + edge.from + ">" + edge.to + "#" + std::to_string(edge.fromPort);
    }

    for (const auto& missing : mState.missingNodeResources)
    {
        s += "|!" + missing;
    }

    return s + "|" + MixerSignature() + (IconChain() ? "|icons" : "") +
           (mState.activePreset->composite.has_value()
                ? ("|comp:" + std::to_string(mCompositeEditorTab) + ":" + mState.activePreset->name)
                : "");
}

bool Shell::IconChain() const
{
    // Tiles are chosen by dragging the bar under a split chain; staged, the chain is cards.
    if (!Split())
    {
        return false;
    }

    if (mChainIcons >= 0)
    {
        return mChainIcons == 1;
    }

    // The compact split chose tiles itself, the cards not fitting (BuildChain).
    if (mSplit && mChainAutoIcons)
    {
        return true;
    }

    const auto height = mState.uiSettings.find("signalPathHeight");
    return height != mState.uiSettings.end() && height->is_number() &&
           height->get<double>() <= frame::kSignalPathTilesUpTo;
}

Ptr Shell::BuildChain(bool dropStrip, const std::shared_ptr<chain::HitMap>& dropHits)
{
    using namespace guitarfx::uiclient;

    auto activeHits = dropStrip ? dropHits : std::make_shared<chain::HitMap>();

    if (!dropStrip)
    {
        mHitMap = activeHits;
    }

    if (!mState.activePreset || !activeHits)
    {
        return VGap(0);
    }

    const bool isCompositePreset = !dropStrip && mState.activePreset->composite.has_value();

    if (!dropStrip && !isCompositePreset && mMixTab && MultiRigShown())
    {
        if (mWide || PlayStageShown())
        {
            mChainAreaHeight = 260.0f * SceneZoom() + SceneRowHeight();
        }

        return Zoomed(BuildInlineMixer(), SceneZoom());
    }

    Ptr compositeBanner;

    if (isCompositePreset)
    {
        const std::string displayName =
            mState.activePreset->name.empty() ? std::string(Tr("common.composite3")) : mState.activePreset->name;
        auto label = std::make_shared<Text>(mTheme, TrUpper("common.compositeEffect"), 11.0f, Weight::SemiBold);
        label->Colour(mTheme.Accent());
        auto title = std::make_shared<Text>(mTheme, displayName, 12.0f, Weight::SemiBold);
        title->Colour(mTheme.Text());

        auto chainTabBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        chainTabBtn->Size(88, 24).Label(Tr("common.signalChain"), 11.0f).Lit(mCompositeEditorTab == 0);
        chainTabBtn->Tooltip(Tr("effects.editTheCompositeEffectsInner"));
        chainTabBtn->onClick = [this] {
            mCompositeEditorTab = 0;
            ShowPage(Page::Chain);
            Mark(kChain | kPage);
        };

        auto propsTabBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        propsTabBtn->Size(82, 24).Label(Tr("common.properties"), 11.0f).Lit(mCompositeEditorTab == 1);
        propsTabBtn->Tooltip(Tr("effects.editCompositePropertiesExposedParameters"));
        propsTabBtn->onClick = [this] {
            mCompositeEditorTab = 1;
            ShowPage(Page::Effect);
            Mark(kChain | kPage);
        };

        auto saveBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        saveBtn->Size(60, 24).Label(Tr("common.save"), 11.0f);
        saveBtn->Tooltip(Tr("common.saveComposite"));
        saveBtn->onClick = [this] { SaveActiveCompositePreset(false); };

        auto saveAsBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        saveAsBtn->Size(68, 24).Label(Tr("common.saveAs"), 11.0f);
        saveAsBtn->Tooltip(Tr("app.saveAsNewComposite"));
        saveAsBtn->onClick = [this] { SaveActiveCompositePreset(true); };

        auto cancelBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        cancelBtn->Size(62, 24).Label(Tr("common.cancel"), 11.0f);
        cancelBtn->Tooltip(Tr("app.discardUnsavedChangesAndExit"));
        cancelBtn->onClick = [this] {
            KeepChangesThen([this] {
                mCompositeEditorTab = 0;
                mSession.Commands().CancelCompositeEdit();
                ShowPage(Page::Chain);
                Mark(kChain | kPage);
            });
        };

        compositeBanner = FixedHeight(
            32, Fill(mTheme.Card(), Pad(12, 4, 12, 4,
                                        Row({Middle(label), HGap(6), Middle(title), HGap(10), Middle(chainTabBtn),
                                             HGap(4), Middle(propsTabBtn), Stretch(), Middle(saveBtn), HGap(6),
                                             Middle(saveAsBtn), HGap(6), Middle(cancelBtn)}))));
    }

    const float zoom = dropStrip ? 1.0f : ChainZoom();
    const float bannerHeight = compositeBanner ? 32.0f * SceneZoom() : 0.0f;
    // Drawn smaller, the cards' text still comes out at its own size.
    const float textHold = 1.0f / std::min(1.0f, zoom);

    // Each build starts from the cards and turns to tiles again only if they still do not fit.
    if (!dropStrip && !std::exchange(mChainAutoPass, false))
    {
        mChainAutoIcons = false;
    }

    const auto& graph = mState.activePreset->graph;
    const auto layout = BuildChainLayout(graph);
    const bool icons = IconChain();
    const float rowHeight = icons ? kIconRowHeight : kCardHeight;

    // The input and output are nodes of the graph (their trim is edited like a parameter); a
    // graph that lacks one still gets its card, under the layout's own id.
    auto boundaryId = [&graph](bool input) {
        for (const auto& node : graph.nodes)
        {
            if (node.type == (input ? guitarfx::kNodeTypeInput : guitarfx::kNodeTypeOutput) ||
                node.id == (input ? kInputNodeId : kOutputNodeId))
            {
                return node.id;
            }
        }

        return std::string(input ? kInputNodeId : kOutputNodeId);
    };
    const auto inputId = boundaryId(true);
    const auto outputId = boundaryId(false);

    auto isMissing = [this](const std::string& nodeId) {
        return std::find(mState.missingNodeResources.begin(), mState.missingNodeResources.end(), nodeId) !=
               mState.missingNodeResources.end();
    };
    // Each card's height (with artwork it stands taller), for the space between wrapped lines.
    std::map<std::string, float> cardHeights;

    // A card for a node of the graph; its width is returned too, for the wrap.
    auto makeCard = [this, &graph, &isMissing, &inputId, &outputId, &cardHeights, icons, dropStrip, textHold,
                     &activeHits](const std::string& nodeId, float& width) -> Ptr {
        NodeCard::Look look;
        look.textHold = textHold;
        const auto* node = graph.FindNode(nodeId);
        const bool input =
            nodeId == inputId || (node != nullptr && IsBoundaryNode(*node) && node->type == guitarfx::kNodeTypeInput);
        const bool output =
            nodeId == outputId || (node != nullptr && IsBoundaryNode(*node) && node->type == guitarfx::kNodeTypeOutput);

        if (input || output)
        {
            look.name = input ? Tr("common.input") : Tr("common.output");
            // The web UI's (chainRow.ts renderBoundaryNode): guitar.svg, and for its speaker glyph
            // output.svg (a cone and one wave), in --node-input and --node-output.
            look.icon = input ? "guitar" : "ui-out-speaker";
            look.tint = input ? el::rgba(104, 168, 104, 255) : el::rgba(104, 136, 168, 255);
            look.width = kBoundaryWidth * textHold;
            look.canBypass = false;
            look.boundary = input ? NodeCard::Boundary::Input : NodeCard::Boundary::Output;
        }
        else if (node != nullptr)
        {
            const auto* type = mState.FindEffectType(node->type);
            const auto category = NodeCategory(mState, *node);
            look.name = NodeDisplayName(mState, *node);
            look.detail = type != nullptr ? type->name : std::string();

            // Renamed, a model or IR node names what it plays under the user's name (signalPath.ts).
            if (!node->title.empty() && type != nullptr && type->requiresResource)
            {
                if (auto resource = NodeResourceName(mState, *node); !resource.empty())
                {
                    look.detail = std::move(resource);
                }
            }

            if (look.detail == look.name)
            {
                look.detail.clear();
            }

            look.badge = NodeArchitectureBadge(mState, *node);
            look.icon = mPresentation.IconFor(node->type, category);
            look.tint = NodeAccent(mPresentation.NodeClass(category));
            look.enabled = node->enabled;
            look.missing = isMissing(nodeId);
            look.canBypass = !IsMixerType(node->type) && !IsSplitterType(node->type);

            // The picture over the card's top edge (signalPath.ts): its layout's thumbnail, else its
            // Custom Effect's, else the equipment picture wherever the effect has one
            // (getEffectVisualizationEquipmentImage).
            if (const auto avatar = guitarfx::uiclient::NodeAvatarDataUrl(mState, *node); !avatar.empty())
            {
                const auto bytes = guitarfx::uiclient::ImageDataUrlBytes(avatar);
                look.thumbnail =
                    mRemoteImages.Find("thumb:" + std::to_string(std::hash<std::string>{}(avatar)), &bytes);
            }

            if (!look.thumbnail)
            {
                if (const auto image = mPresentation.EquipmentImage(node->type, category); !image.empty())
                {
                    look.thumbnail = mImages.Find(image);
                }
            }

            look.canRemove = true;

            look.width = CardWidthFor(look.name, look.detail, textHold);
        }
        else
        {
            width = 0.0f;
            return HGap(0);
        }

        if (icons)
        {
            look.iconOnly = true;
            look.width = kIconCardSize;
        }

        look.selected = !dropStrip && nodeId == mSelectedNode;

        if (dropStrip)
        {
            look.canBypass = false;
            look.canRemove = false;
        }

        width = look.width;
        const bool canBypass = look.canBypass;
        // Its tooltip, as the web's title: "name · type · badge".
        std::string tip = look.name;

        for (const auto* part : {&look.detail, &look.badge})
        {
            if (!part->empty())
            {
                tip += " \xC2\xB7 " + *part;
            }
        }

        auto card = std::make_shared<NodeCard>(mTheme, mIcons, std::move(look));
        cardHeights[nodeId] = card->CardHeight();
        // Every card is somewhere to drop; effects can be dragged, the input and output stay put.
        card->Draggable(activeHits, nodeId);

        if (dropStrip)
        {
            return activeHits->IsCompatible(nodeId) ? Ptr(card) : Fade(0.4f, card);
        }

        card->Tooltip(std::move(tip));
        card->onSelect = [this, nodeId] {
            SelectNode(nodeId);
            mChainFocused = true;
        };
        card->onMenu = [this, nodeId] { OpenNodeMenu(nodeId); };
        card->onPowerMenu = [this, nodeId](el::point at) {
            if (const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr)
            {
                OpenNodeBypassMidiMenu(*n, at);
            }
        };

        // Splitters and mixers stay put, as on the web (isProtectedSignalPathNode).
        if (card->BoundaryKind() == NodeCard::Boundary::None && canBypass)
        {
            card->onMove = [this, nodeId](int step) {
                if (const auto target = MoveTarget(nodeId, step); !target.empty())
                {
                    mSession.Commands().MoveNode(nodeId, target);
                }
            };
            card->onDrag = [this, nodeId](el::point from, el::point to, bool done) {
                DragCard(nodeId, from, to, done);
            };
        }

        if (canBypass)
        {
            card->onToggle = [this, nodeId] {
                if (const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr)
                {
                    mSession.Commands().SetNodeBypassed(nodeId, n->enabled);
                }
            };
            card->onReplace = [this, nodeId] { OpenEffectPicker({}, nodeId); };
        }

        // Posted: removing rebuilds the strip, which would free the card in its own click.
        card->onRemove = [this, nodeId] {
            mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), nodeId] {
                if (alive.lock())
                {
                    RemoveChainNode(nodeId);
                }
            });
        };

        // Its light follows the telemetry feed.
        mLive.Feed(card, [this, key = mState.activePresetId + "::" + nodeId](NodeCard& c) {
            return c.SetLight(CardLight(mState, c, key));
        });
        return card;
    };

    // A cable's +: inserts on the cable's own edge of the graph, as the web UI's connectors do,
    // which is the only way into a parallel branch; after `from` when no edge is found.
    auto plus = [this, &graph](const std::string& from, const std::string& to,
                               int fromPort = -1) -> std::function<void(el::rect)> {
        for (const auto& edge : graph.edges)
        {
            if (edge.from == from && edge.to == to && (fromPort < 0 || edge.fromPort == fromPort))
            {
                return [this, edge](el::rect at) { OpenEffectPickerOnEdge(edge, at); };
            }
        }

        return [this, from](el::rect at) { OpenEffectPicker(from, {}, at); };
    };
    // A cable with its +, which knows its edge of the graph so a dragged card can land on it.
    auto cable = [this, &graph, &plus, rowHeight, dropStrip, &activeHits](
                     const std::string& from, const std::string& to, int fromPort = -1, bool stretch = false) {
        auto connector = std::make_shared<Connector>(
            mTheme, dropStrip ? std::function<void(el::rect)>{} : plus(from, to, fromPort), stretch);
        connector->RowHeight(rowHeight);

        if (dropStrip)
        {
            return connector;
        }

        for (const auto& edge : graph.edges)
        {
            if (edge.from == from && edge.to == to && (fromPort < 0 || edge.fromPort == fromPort))
            {
                connector->Edge(activeHits, edge);
                break;
            }
        }

        // Lit with the signal; the pulses move one spacing every 0.4 s, as the web UI's animation
        // does, and hold still under reduced motion (its prefers-reduced-motion rule).
        mLive.Feed(connector, [this, source = connector->Source()](Connector& c) {
            const bool live = !source.empty() && mSignalFlow.IsLive(source);
            const double phase = ReducedMotion() ? 0.0 : std::fmod(UiSession::Now() / 0.4, 1.0);
            return c.SetFlow(live, static_cast<float>(phase));
        });
        return connector;
    };

    // ── A parallel block (parallel.css): the splitter's card, the split's routes, a lane per
    // branch in a dashed box, the join's routes. A lane runs as the main row does, in its
    // branch's colour, so a split nested in a branch is a block inside that lane, and the lane
    // is as tall as its branches ──
    struct Block
    {
        std::vector<Ptr> parts;
        float width = 0.0f;
        float height = 0.0f;
    };

    std::function<Block(const ChainItem&, bool)> parallelBlock;

    const auto laneOf = [&](const ChainItem& item, const ChainBranch& branch, int branchIndex) {
        Block lane;
        lane.height = rowHeight;
        std::string after = item.splitNodeId;
        const auto colour = BranchColour(branchIndex);

        // The first cable is the splitter's edge for this branch, picked out by its port.
        const auto into = [&](const std::string& to, bool stretch = false) {
            auto connector =
                after == item.splitNodeId ? cable(after, to, branch.port, stretch) : cable(after, to, -1, stretch);
            connector->Tint(colour);
            return connector;
        };

        for (std::size_t idx = 0; idx < branch.items.size(); ++idx)
        {
            const auto& step = branch.items[idx];

            if (step.kind == ChainItem::Kind::Node)
            {
                lane.parts.push_back(into(step.nodeId));
                float w = 0.0f;
                lane.parts.push_back(makeCard(step.nodeId, w));
                lane.width += kConnectorWidth + w;
                after = step.nodeId;
                continue;
            }

            lane.parts.push_back(into(step.splitNodeId));
            const bool hasJoin = idx + 1 < branch.items.size() && branch.items[idx + 1].kind == ChainItem::Kind::Node &&
                                 branch.items[idx + 1].nodeId == step.joinNodeId;
            auto nested = parallelBlock(step, hasJoin);
            lane.parts.insert(lane.parts.end(), nested.parts.begin(), nested.parts.end());
            lane.width += kConnectorWidth + nested.width;
            lane.height = std::max(lane.height, nested.height);

            if (hasJoin)
            {
                after = step.joinNodeId;
                ++idx;
            }
            else
            {
                after = step.splitNodeId;
            }
        }

        // The branch runs on to the join, with a + to add at its end (or into it, empty).
        lane.parts.push_back(into(item.joinNodeId, true));
        lane.width += kConnectorWidth;
        return lane;
    };

    parallelBlock = [&](const ChainItem& item, bool includeJoin) {
        const int laneCount = static_cast<int>(std::max<std::size_t>(1, item.branches.size()));
        std::vector<Ptr> lanes;
        std::vector<float> laneHeights;
        float lanesWidth = 0.0f;
        int branchIndex = 0;

        for (const auto& branch : item.branches)
        {
            auto lane = laneOf(item, branch, branchIndex);
            lanesWidth = std::max(lanesWidth, std::max(lane.width, 2.0f * kConnectorWidth));

            if (!lanes.empty())
            {
                lanes.push_back(VGap(kLaneGap));
            }

            // Each branch a tinted row, its cables 8 px in from its ends.
            const float height = lane.height + 2.0f * kBranchPadY;
            lanes.push_back(
                FixedHeight(height, Over(Pad(kBranchPadX, kBranchPadY, kBranchPadX, kBranchPadY, Row(lane.parts)),
                                         std::make_shared<BranchRow>(branchIndex))));
            laneHeights.push_back(height);
            ++branchIndex;
        }

        // The box round the branches, 4 px off each rail.
        constexpr float kBoxInsetX = kBranchBoxPadX + 1.0f, kBoxInsetY = kBranchBoxPadY + 1.0f;
        const float boxWidth = lanesWidth + 2.0f * kBranchPadX + 2.0f * kBoxInsetX;
        const float boxOuterWidth = boxWidth + 2.0f * kBranchBoxMargin;
        auto box = Pad(kBranchBoxMargin, 0.0f, kBranchBoxMargin, 0.0f,
                       FixedWidth(boxWidth, Over(Pad(kBoxInsetX, kBoxInsetY, kBoxInsetX, kBoxInsetY, Col(lanes)),
                                                 std::make_shared<BranchBox>(mTheme))));

        // The splitter and join mixer sit over the routes layer so the branch lines sprout cleanly
        // from above/below the splitter card and merge into the mixer card (parallel.css).
        float splitWidth = 0.0f;
        auto splitter = makeCard(item.splitNodeId, splitWidth);
        float mixerWidth = 0.0f;
        Ptr mixer;

        if (includeJoin)
        {
            mixer = makeCard(item.joinNodeId, mixerWidth);
        }

        std::vector<Ptr> fg{splitter, HGap(kRailWidth), box, HGap(kRailWidth)};

        if (mixer)
        {
            fg.push_back(mixer);
        }

        const float cardHeight = icons ? kIconCardSize : kPlainCardHeight;
        const float tuck = icons ? 12.0f : 16.0f;

        Block block;
        block.width = splitWidth + kRailWidth + boxOuterWidth + kRailWidth + mixerWidth;
        block.height = static_cast<float>(laneCount - 1) * kLaneGap + 2.0f * kBoxInsetY;

        for (const float h : laneHeights)
        {
            block.height += h;
        }

        auto routes = std::make_shared<ParallelRoutes>(splitWidth, mixerWidth, boxOuterWidth, cardHeight, tuck,
                                                       std::move(laneHeights));
        block.parts = {FixedWidth(block.width, Over(Row(fg), std::move(routes)))};

        return block;
    };

    // ── The segments: the input, then each cable with what it leads into ──
    std::vector<Segment> segments;
    {
        Segment input;
        input.parts.push_back(makeCard(inputId, input.width));
        input.cards = cardHeights[inputId];
        input.last = inputId;
        segments.push_back(std::move(input));
    }

    std::string previous = inputId;

    for (std::size_t idx = 0; idx < layout.items.size(); ++idx)
    {
        const auto& item = layout.items[idx];
        Segment segment;
        segment.parts.push_back(cable(previous, item.kind == ChainItem::Kind::Node ? item.nodeId : item.splitNodeId));
        segment.width = kConnectorWidth;

        if (item.kind == ChainItem::Kind::Node)
        {
            float w = 0.0f;
            segment.parts.push_back(makeCard(item.nodeId, w));
            segment.width += w;
            segment.cards = cardHeights[item.nodeId];
            segment.last = item.nodeId;
            previous = item.nodeId;
            segments.push_back(std::move(segment));
            continue;
        }

        // A parallel block: the splitter, each branch as a lane, the routes, and the mixer that
        // joins them, kept on one line (chainRow.ts's segments).
        const bool hasJoin = idx + 1 < layout.items.size() && layout.items[idx + 1].kind == ChainItem::Kind::Node &&
                             layout.items[idx + 1].nodeId == item.joinNodeId;
        auto block = parallelBlock(item, hasJoin);
        segment.parts.insert(segment.parts.end(), block.parts.begin(), block.parts.end());
        segment.width += block.width;
        segment.height = block.height;
        segment.cards = block.height;

        if (hasJoin)
        {
            segment.cards = std::max(segment.cards, cardHeights[item.joinNodeId]);
            segment.last = item.joinNodeId;
            previous = item.joinNodeId;
            ++idx;
        }
        else
        {
            segment.last = item.splitNodeId;
            previous = item.splitNodeId;
        }

        segments.push_back(std::move(segment));
    }

    {
        Segment output;
        output.parts.push_back(cable(previous, outputId));
        float w = 0.0f;
        output.parts.push_back(makeCard(outputId, w));
        output.width = kConnectorWidth + w;
        output.cards = cardHeights[outputId];
        output.last = outputId;
        segments.push_back(std::move(output));
    }

    // ── Lines: as many segments as fit the width, never fewer than one; one line, scrolling
    // sideways, with the wrap switched off ──
    const float viewWidth = StageWidth() / zoom;
    // Touch sizes (when the + is not in the scene row): keep the last node clear of the 40 px +
    // floated at the bottom right (touch.css).
    const float touchRightPad = (!dropStrip && metrics::Touch() && !AddInSceneRow()) ? 48.0f : 0.0f;
    const float room =
        mWrapChain ? std::max(200.0f, viewWidth - 2.0f * kSidePad - 2.0f * kWireEndWidth - touchRightPad) : 1e9f;

    struct Line
    {
        std::vector<const Segment*> segments;
        float width = 0.0f;
        float height = 0.0f;
        float cards = 0.0f; // the tallest box on it
    };

    std::vector<Line> lines(1);

    for (const auto& segment : segments)
    {
        if (!lines.back().segments.empty() && lines.back().width + segment.width > room)
        {
            lines.emplace_back();
        }

        auto& line = lines.back();
        line.segments.push_back(&segment);
        line.width += segment.width;
        line.height = std::max({line.height, segment.height, rowHeight});
        line.cards = std::max(line.cards, segment.cards);
    }

    // Wrapped lines sit 28 px apart, 16 with the chain dragged short (wrap.css row-gap), from the
    // foot of one line's tallest box to the top of the next's; a card's artwork stands over the
    // gap as the web UI's does. Each card is centred in its row, so the rows' own room above and
    // below their tallest boxes counts towards it. The cable crosses halfway between the boxes
    // (chainRow.ts routePath's yGap).
    const float lineGap = icons ? 16.0f : 28.0f;
    const auto slack = [](const Line& line) { return std::max(0.0f, (line.height - line.cards) * 0.5f); };
    const auto routeHeight = [&lines, &slack, lineGap](std::size_t i) {
        return std::max(kRouteHeight, lineGap - slack(lines[i]) - slack(lines[i + 1]));
    };

    // The lines are centred as one block, as the web UI centres the chain in its stage; each line
    // starts at the same place, with room for the cable in on the left.
    float widest = 0.0f;

    for (const auto& line : lines)
    {
        widest = std::max(widest, line.width);
    }

    const float indent = std::max(kSidePad, (viewWidth - widest - 2.0f * kWireEndWidth) * 0.5f);

    std::vector<Ptr> rows;
    float total = 0.0f;

    // A wrap's route lights with the signal its line hands on, as the cables do (wrap.css).
    const auto lit = [this, dropStrip](const auto& route, const std::string& source) {
        if (!dropStrip)
        {
            mLive.Feed(route, [this, source](auto& r) {
                return r.SetLive(!source.empty() && mSignalFlow.IsLive(source), UiSession::Now(), ReducedMotion());
            });
        }

        return route;
    };

    for (std::size_t i = 0; i < lines.size(); ++i)
    {
        const auto& line = lines[i];
        const bool first = i == 0, last = i + 1 == lines.size();
        const auto& handedOn = line.segments.back()->last;
        std::vector<Ptr> row{HGap(indent)};
        row.push_back(first ? HGap(kWireEndWidth)
                            : std::static_pointer_cast<el::element>(
                                  lit(std::make_shared<WireEnd>(mTheme, false), lines[i - 1].segments.back()->last)));

        for (const auto* segment : line.segments)
        {
            for (const auto& part : segment->parts)
            {
                row.push_back(part);
            }
        }

        if (!last)
        {
            row.push_back(lit(std::make_shared<WireEnd>(mTheme, true), handedOn));
        }

        row.push_back(Stretch());
        rows.push_back(FixedHeight(line.height, Row(row)));
        total += line.height;

        if (!last)
        {
            const float from = indent + kWireEndWidth + line.width + kWireEndWidth * 0.5f;
            const float to = indent + kWireEndWidth * 0.5f;
            const float h = routeHeight(i);
            const float cross = std::clamp(lineGap * 0.5f - slack(line), 0.0f, h);
            rows.push_back(lit(std::make_shared<ReturnRoute>(mTheme, from, to, h, cross), handedOn));
            total += h;
        }
    }

    const float padTop = icons ? kChainIconPadTop : kChainFullPadTop;
    const float padBottom = icons ? kChainIconPadBottom : kChainFullPadBottom;
    const float padY = padTop + padBottom;
    // Unwrapped horizontal scroll: when the chain overflows, leave room past the Output card so it
    // can scroll clear of the floated + at the bottom right.
    const float hScrollExtra = (!dropStrip && metrics::Touch() && !AddInSceneRow() &&
                                2.0f * kSidePad + 2.0f * kWireEndWidth + widest > viewWidth)
                                   ? 48.0f
                                   : 0.0f;

    if (dropStrip)
    {
        const float wanted = total + padY;
        const float floor = rowHeight + padY;
        const float budget = mWide ? ViewSize().y * 0.5f : StageHeight() * 0.55f;
        const float most = std::max(floor, std::min(budget, std::max(floor, StageHeight() - 48.0f)));
        const float area = std::min(wanted, most);

        if (!mWrapChain)
        {
            const float lineWidth = 2.0f * indent + 2.0f * kWireEndWidth + widest;
            return FixedHeight(area, HScroll(Pad(0, padTop, 0, padBottom, FixedWidth(lineWidth, Col(rows)))));
        }

        if (wanted > area)
        {
            return FixedHeight(area, VScroll(Pad(0, padTop, 0, padBottom, Col(rows))));
        }

        return FixedHeight(area, Pad(0, padTop, 0, padBottom, Col(rows)));
    }

    // A touch screen's round + floats over the bottom right of the chain (.signal-path-add-menu)
    // without taking a vertical row of its own; the compact split puts it in the scene row instead.
    // With a mouse the + on every connector and the one after the scenes do both of its things.
    const auto withFloatingAdd = [this, &compositeBanner, bannerHeight, zoom](Ptr content) -> Ptr {
        Ptr wrapped = content;

        if (metrics::Touch() && !AddInSceneRow())
        {
            auto add = std::make_shared<RoundAdd>(mTheme, 24.0f);
            add->onClick = [this, a = add.get()] { OpenAddMenu(a->Bounds()); };
            const float hit = metrics::Hit(24.0f, metrics::kTouchFloor);
            auto overlay = Col({std::make_shared<NoHit>(),
                                FixedHeight(hit, Row({Stretch(std::make_shared<NoHit>()), add, HGap(4)})), VGap(4)});
            wrapped = Over(std::move(overlay), std::move(content));
        }

        if (compositeBanner)
        {
            return Col({FixedHeight(bannerHeight, Zoomed(compositeBanner, SceneZoom())),
                        Stretch(Zoomed(std::move(wrapped), zoom), 1.0)});
        }

        return Zoomed(std::move(wrapped), zoom);
    };

    // The block sits under the scene chips with the add button floated at its bottom right; it
    // scrolls when taller than its share, and sideways when the wrap is off.
    if (Split())
    {
        // The split stage's chain is as tall as its lines, up to half the window (45% of the
        // stage in the compact split), so the editor under it keeps the rest; past that it
        // scrolls (signalPath/layout.ts SIGNAL_PATH_WRAP_MAX_SHARE, SIGNAL_PATH_SPLIT_MAX_SHARE).
        const float wanted = total + padY;
        // Unless the bar under it was dragged (mChainAreaLimit), up to that share;
        // never less than a line, nor so much that the editor has no room.
        // As tiles it is as tall as its lines again: the drag that made them only chose them.
        float limit = mChainAreaLimit / zoom;
        const float stage = StageHeight() / zoom;

        if (icons)
        {
            limit = 0.0f;
        }

        const float floor = rowHeight + padY;
        // Dragged, it leaves the stage 146 px for the rest (the full layout's window less 360 px,
        // as it was, with the bars taken out, so it holds for the compact frame's too).
        float most = limit > 0.0f ? std::clamp(limit, floor, std::max(floor, stage - 146.0f / zoom))
                                  : std::max(floor, mWide ? ViewSize().y * 0.5f / zoom : stage * 0.45f);

        // The pads never scroll, so the chain leaves them room to be pressed: their bar, and a row
        // each of pads, stomps and scenes (signalPath/layout.ts PERFORMANCE_PAGE_MIN_HEIGHT), under
        // the scenes, the composite's banner and the bar between.
        if (mPage == Page::Pads)
        {
            const float over = SceneRowHeight() + bannerHeight + 10.0f;
            most = std::max(floor, std::min(most, stage - (196.0f + over) / zoom));
        }

        // The compact split makes room rather than falling back to Chain and Effect taking turns:
        // cards that need more lines than their share, or a short stage, give way to tiles. Not
        // when the bar was dragged to choose (mChainIcons), which is the user's.
        if (mSplit && !icons && mChainIcons < 0 &&
            (StageHeight() < metrics::kSplitCardsMinStage || (mWrapChain && wanted > most)))
        {
            mChainAutoIcons = true;
            mChainAutoPass = true;
            return BuildChain();
        }

        // Dragged, the chain gets that room whatever it holds (centred in it, or scrolling).
        const float area = limit > 0.0f ? most : std::min(wanted, most);
        mChainAreaHeight = area * zoom + bannerHeight + SceneRowHeight(); // the scenes (and rig tabs)
        const auto centred = [area](Ptr block, float height) -> Ptr {
            if (height >= area)
            {
                return FixedHeight(area, block);
            }

            return FixedHeight(area, Col({std::make_shared<el::element>(), FixedHeight(height, block),
                                          std::make_shared<el::element>()}));
        };

        if (!mWrapChain)
        {
            const float lineWidth = 2.0f * indent + 2.0f * kWireEndWidth + widest + hScrollExtra;
            return withFloatingAdd(centred(
                KeptHScroll(Pad(0, padTop, 0, padBottom, FixedWidth(lineWidth, Col(rows))), mChainHScroll), wanted));
        }

        if (wanted > area)
        {
            return withFloatingAdd(
                FixedHeight(area, KeptVScroll(Pad(0, padTop, 0, padBottom, Col(rows)), mChainVScroll)));
        }

        return withFloatingAdd(centred(Pad(0, padTop, 0, padBottom, Col(rows)), wanted));
    }

    // Staged: the stage less the scene chips (and rig tabs); the add button floats over it.
    const float stageHeight = (StageHeight() - SceneRowHeight()) / zoom;

    if (!mWrapChain)
    {
        const float lineWidth = 2.0f * indent + 2.0f * kWireEndWidth + widest + hScrollExtra;
        auto block = FixedWidth(lineWidth, Col(rows));
        return withFloatingAdd(
            Col({std::make_shared<el::element>(),
                 FixedHeight(total + padY, KeptHScroll(Pad(0, padTop, 0, padBottom, block), mChainHScroll)),
                 std::make_shared<el::element>()}));
    }

    if (total + padY > stageHeight)
    {
        return withFloatingAdd(KeptVScroll(Pad(0, padTop, 0, padBottom, Col(rows)), mChainVScroll));
    }

    return withFloatingAdd(
        Col({std::make_shared<el::element>(), FixedHeight(total, Col(rows)), std::make_shared<el::element>()}));
}

Ptr Shell::BuildReadOnlyChain(const guitarfx::SignalGraph& graph, bool showMissingBadges,
                              const std::map<std::string, std::string>& resourceNames,
                              const std::map<std::string, std::string>& blendNames)
{
    using namespace guitarfx::uiclient;

    const auto layout = BuildChainLayout(graph);
    constexpr float kRowHeight = kCardHeight;

    auto boundaryId = [&graph](bool input) {
        for (const auto& node : graph.nodes)
        {
            if (node.type == (input ? guitarfx::kNodeTypeInput : guitarfx::kNodeTypeOutput) ||
                node.id == (input ? kInputNodeId : kOutputNodeId))
            {
                return node.id;
            }
        }

        return std::string(input ? kInputNodeId : kOutputNodeId);
    };
    const auto inputId = boundaryId(true);
    const auto outputId = boundaryId(false);

    auto resolveResourceLabel = [&](const guitarfx::GraphNode& node) -> std::string {
        auto local = NodeResourceName(mState, node);
        std::string rawId;

        if (!node.resources.empty() && !node.resources.front().resourceId.empty())
        {
            rawId = node.resources.front().resourceId;
        }

        if (!rawId.empty() && (local.empty() || local == rawId))
        {
            if (const auto it = resourceNames.find(rawId); it != resourceNames.end() && !it->second.empty())
            {
                return it->second;
            }
        }

        return local;
    };

    auto makeCard = [&](const std::string& nodeId, float& width) -> Ptr {
        NodeCard::Look look;
        const auto* node = graph.FindNode(nodeId);
        const bool input =
            nodeId == inputId || (node != nullptr && IsBoundaryNode(*node) && node->type == guitarfx::kNodeTypeInput);
        const bool output =
            nodeId == outputId || (node != nullptr && IsBoundaryNode(*node) && node->type == guitarfx::kNodeTypeOutput);

        if (input || output)
        {
            look.name = input ? Tr("common.input") : Tr("common.output");
            look.icon = input ? "guitar" : "ui-out-speaker";
            look.tint = input ? el::rgba(104, 168, 104, 255) : el::rgba(104, 136, 168, 255);
            look.width = kBoundaryWidth;
            look.canBypass = false;
            look.canRemove = false;
            look.boundary = input ? NodeCard::Boundary::Input : NodeCard::Boundary::Output;
        }
        else if (node != nullptr)
        {
            const auto* type = mState.FindEffectType(node->type);
            const auto category = NodeCategory(mState, *node);
            const auto resourceTitle =
                (type != nullptr && type->requiresResource) ? resolveResourceLabel(*node) : std::string{};
            std::string blendName;

            if (const auto it = node->config.find("blendId"); it != node->config.end() && !it->second.empty())
            {
                if (const auto bit = blendNames.find(it->second); bit != blendNames.end())
                {
                    blendName = bit->second;
                }
            }

            if (!node->title.empty())
            {
                look.name = node->title;
            }
            else if (!resourceTitle.empty())
            {
                look.name = resourceTitle;
            }
            else if (!blendName.empty())
            {
                look.name = blendName;
            }
            else
            {
                look.name = NodeDisplayName(mState, *node);
            }

            look.detail = type != nullptr ? type->name : std::string();

            if (!node->title.empty() && !resourceTitle.empty())
            {
                look.detail = resourceTitle;
            }

            if (look.detail == look.name)
            {
                look.detail.clear();
            }

            look.badge = NodeArchitectureBadge(mState, *node);
            look.icon = mPresentation.IconFor(node->type, category);
            look.tint = NodeAccent(mPresentation.NodeClass(category));
            look.enabled = node->enabled;
            look.canBypass = false;
            look.canRemove = false;

            if (showMissingBadges && type != nullptr && type->requiresResource && !node->resources.empty())
            {
                const auto& ref = node->resources.front();
                const auto rType = ref.resourceType.empty() ? type->resourceType : ref.resourceType;

                if (!ref.resourceId.empty())
                {
                    bool found = false;

                    if (const auto it = mState.resources.find(rType); it != mState.resources.end())
                    {
                        for (const auto& entry : it->second)
                        {
                            if (entry.id == ref.resourceId && !entry.fileMissing)
                            {
                                found = true;
                                break;
                            }
                        }
                    }

                    if (!found)
                    {
                        look.missing = true;
                    }
                }
            }

            if (const auto avatar = guitarfx::uiclient::NodeAvatarDataUrl(mState, *node); !avatar.empty())
            {
                const auto bytes = guitarfx::uiclient::ImageDataUrlBytes(avatar);
                look.thumbnail =
                    mRemoteImages.Find("thumb:" + std::to_string(std::hash<std::string>{}(avatar)), &bytes);
            }

            if (!look.thumbnail)
            {
                if (const auto image = mPresentation.EquipmentImage(node->type, category); !image.empty())
                {
                    look.thumbnail = mImages.Find(image);
                }
            }

            look.width = CardWidthFor(look.name, look.detail);
        }
        else
        {
            width = 0.0f;
            return HGap(0);
        }

        width = look.width;
        std::string tip = look.name;

        for (const auto* part : {&look.detail, &look.badge})
        {
            if (!part->empty())
            {
                tip += " \xC2\xB7 " + *part;
            }
        }

        auto card = std::make_shared<NodeCard>(mTheme, mIcons, std::move(look));
        card->Tooltip(std::move(tip));
        return card;
    };

    auto cable = [&](bool stretch = false, std::optional<el::color> tint = std::nullopt) {
        auto connector = std::make_shared<Connector>(mTheme, std::function<void(el::rect)>{}, stretch);
        connector->RowHeight(kRowHeight);

        if (tint)
        {
            connector->Tint(*tint);
        }

        return connector;
    };

    struct Block
    {
        std::vector<Ptr> parts;
        float width = 0.0f;
        float height = 0.0f;
    };

    std::function<Block(const ChainItem&, bool)> parallelBlock;
    parallelBlock = [&](const ChainItem& item, bool includeJoin) {
        const int laneCount = static_cast<int>(std::max<std::size_t>(1, item.branches.size()));
        std::vector<Ptr> lanes;
        std::vector<float> laneHeights;
        float lanesWidth = 0.0f;
        int branchIndex = 0;

        for (const auto& branch : item.branches)
        {
            Block lane;
            lane.height = kRowHeight;
            const auto colour = BranchColour(branchIndex);

            for (std::size_t idx = 0; idx < branch.items.size(); ++idx)
            {
                const auto& step = branch.items[idx];
                lane.parts.push_back(cable(false, colour));

                if (step.kind == ChainItem::Kind::Node)
                {
                    float w = 0.0f;
                    lane.parts.push_back(makeCard(step.nodeId, w));
                    lane.width += kConnectorWidth + w;
                }
                else
                {
                    const bool hasJoin = idx + 1 < branch.items.size() &&
                                         branch.items[idx + 1].kind == ChainItem::Kind::Node &&
                                         branch.items[idx + 1].nodeId == step.joinNodeId;
                    auto nested = parallelBlock(step, hasJoin);
                    lane.parts.insert(lane.parts.end(), nested.parts.begin(), nested.parts.end());
                    lane.width += kConnectorWidth + nested.width;
                    lane.height = std::max(lane.height, nested.height);

                    if (hasJoin)
                    {
                        ++idx;
                    }
                }
            }

            lane.parts.push_back(cable(true, colour));
            lane.width += kConnectorWidth;
            lanesWidth = std::max(lanesWidth, std::max(lane.width, 2.0f * kConnectorWidth));

            if (!lanes.empty())
            {
                lanes.push_back(VGap(kLaneGap));
            }

            const float height = lane.height + 2.0f * kBranchPadY;
            lanes.push_back(
                FixedHeight(height, Over(Pad(kBranchPadX, kBranchPadY, kBranchPadX, kBranchPadY, Row(lane.parts)),
                                         std::make_shared<BranchRow>(branchIndex))));
            laneHeights.push_back(height);
            ++branchIndex;
        }

        constexpr float kBoxInsetX = kBranchBoxPadX + 1.0f, kBoxInsetY = kBranchBoxPadY + 1.0f;
        const float boxWidth = lanesWidth + 2.0f * kBranchPadX + 2.0f * kBoxInsetX;
        const float boxOuterWidth = boxWidth + 2.0f * kBranchBoxMargin;
        auto box = Pad(kBranchBoxMargin, 0.0f, kBranchBoxMargin, 0.0f,
                       FixedWidth(boxWidth, Over(Pad(kBoxInsetX, kBoxInsetY, kBoxInsetX, kBoxInsetY, Col(lanes)),
                                                 std::make_shared<BranchBox>(mTheme))));

        float splitWidth = 0.0f;
        auto splitter = makeCard(item.splitNodeId, splitWidth);
        float mixerWidth = 0.0f;
        Ptr mixer;

        if (includeJoin)
        {
            mixer = makeCard(item.joinNodeId, mixerWidth);
        }

        std::vector<Ptr> fg{splitter, HGap(kRailWidth), box, HGap(kRailWidth)};

        if (mixer)
        {
            fg.push_back(mixer);
        }

        auto routes = std::make_shared<ParallelRoutes>(splitWidth, mixerWidth, boxOuterWidth, kPlainCardHeight, 16.0f,
                                                       laneHeights);

        Block block;
        block.width = splitWidth + kRailWidth + boxOuterWidth + kRailWidth + mixerWidth;
        block.parts = {FixedWidth(block.width, Over(Row(fg), std::move(routes)))};
        block.height = static_cast<float>(laneCount - 1) * kLaneGap + 2.0f * kBoxInsetY;

        for (const float h : laneHeights)
        {
            block.height += h;
        }

        return block;
    };

    std::vector<Ptr> rowParts;
    float totalWidth = 0.0f;
    float totalHeight = kRowHeight;

    float inputW = 0.0f;
    rowParts.push_back(makeCard(inputId, inputW));
    totalWidth += inputW;

    for (std::size_t idx = 0; idx < layout.items.size(); ++idx)
    {
        const auto& item = layout.items[idx];
        rowParts.push_back(cable(false));
        totalWidth += kConnectorWidth;

        if (item.kind == ChainItem::Kind::Node)
        {
            float w = 0.0f;
            rowParts.push_back(makeCard(item.nodeId, w));
            totalWidth += w;
        }
        else
        {
            const bool hasJoin = idx + 1 < layout.items.size() && layout.items[idx + 1].kind == ChainItem::Kind::Node &&
                                 layout.items[idx + 1].nodeId == item.joinNodeId;
            auto block = parallelBlock(item, hasJoin);
            rowParts.insert(rowParts.end(), block.parts.begin(), block.parts.end());
            totalWidth += block.width;
            totalHeight = std::max(totalHeight, block.height);

            if (hasJoin)
            {
                ++idx;
            }
        }
    }

    rowParts.push_back(cable(false));
    totalWidth += kConnectorWidth;
    float outputW = 0.0f;
    rowParts.push_back(makeCard(outputId, outputW));
    totalWidth += outputW;

    const float padX = 16.0f;
    const float padTop = 22.0f;
    const float padBottom = 14.0f;
    auto inner = Pad(padX, padTop, padX, padBottom, FixedWidth(totalWidth, FixedHeight(totalHeight, Row(rowParts))));
    const float boxHeight = totalHeight + padTop + padBottom + 10.0f;
    return FixedHeight(boxHeight, Over(HScroll(inner), el::share(Surface(mTheme.Panel(), mTheme.ModalRule(), 10.0f))));
}

namespace
{
/// Soft cast shadow below the floating drop strip (resource-slots.css's box-shadow).
class DropStripShadow final : public el::element
{
  public:
    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        auto state = cnv.new_state();
        artist::canvas::linear_gradient shadow{b.top_left(), b.bottom_left()};
        shadow.add_color_stop(0.0f, el::rgba(0, 0, 0, 105));
        shadow.add_color_stop(0.45f, el::rgba(0, 0, 0, 36));
        shadow.add_color_stop(1.0f, el::rgba(0, 0, 0, 0));
        cnv.fill_style(shadow);
        cnv.fill_rect(b);
    }

    el::element* hit_test(const el::context&, el::point, bool, bool) override
    {
        return nullptr;
    }
};

/// Non-interactive floating wrapper with the web UI's 140 ms ease-out slide-in
/// (@keyframes resource-drop-strip-in: opacity 0 -> 1, translateY -8px -> 0).
class DropStripLayer final : public el::proxy_base
{
  public:
    DropStripLayer(Ptr subject, double shownAt, bool reducedMotion)
        : mSubject(std::move(subject)), mShownAt(shownAt), mReducedMotion(reducedMotion)
    {
    }

    el::element& subject() override
    {
        return *mSubject;
    }

    const el::element& subject() const override
    {
        return *mSubject;
    }

    el::element* hit_test(const el::context&, el::point, bool, bool) override
    {
        return nullptr;
    }

    bool wants_focus() const override
    {
        return false;
    }

    bool wants_control() const override
    {
        return false;
    }

    void draw(const el::context& ctx) override
    {
        if (mReducedMotion)
        {
            proxy_base::draw(ctx);
            return;
        }

        const double elapsed = std::max(0.0, UiSession::Now() - mShownAt);
        const float t = static_cast<float>(std::clamp(elapsed / 0.14, 0.0, 1.0));

        if (t >= 0.999f)
        {
            proxy_base::draw(ctx);
            return;
        }

        const float eased = 1.0f - (1.0f - t) * (1.0f - t);
        auto& cnv = ctx.canvas;
        auto state = cnv.new_state();
        cnv.translate(0.0f, -8.0f * (1.0f - eased));
        auto group = cnv.new_group(eased);
        proxy_base::draw(ctx);
    }

  private:
    Ptr mSubject;
    double mShownAt = 0.0;
    bool mReducedMotion = false;
};
} // namespace

Ptr Shell::BuildResourceDropStrip(const std::string& resourceType)
{
    if (!mState.activePreset || resourceType.empty())
    {
        return std::make_shared<NoHit>();
    }

    mDropStripHitMap = std::make_shared<chain::HitMap>();

    for (const auto& node : mState.activePreset->graph.nodes)
    {
        if (ResourceDropSlotForNode(node.id, resourceType).has_value())
        {
            mDropStripHitMap->compatibleNodes.push_back(node.id);
        }
    }

    const bool hasTarget = !mDropStripHitMap->compatibleNodes.empty();
    const bool isIr = resourceType == "ir";
    const std::string hintText = hasTarget
                                     ? Tr(isIr ? "library.dropToLoadThisIr" : "library.dropToLoadThisModel")
                                     : Tr(isIr ? "library.nothingHereTakesAnIr" : "library.nothingHereTakesAModel");
    const el::color edgeColour = hasTarget ? mTheme.Accent() : mTheme.Warning();

    auto hint = std::make_shared<Text>(mTheme, Upper(hintText), 10.0f, Weight::SemiBold);
    hint->Colour(edgeColour).Tracking(0.06f);
    auto hintRow = FixedHeight(18, Pad(12, 4, 12, 0, hint));

    auto chain = BuildChain(true, mDropStripHitMap);
    auto bar = Over(Col({hintRow, chain}), std::make_shared<StageBackdrop>(mTheme));
    auto strip = Col({std::move(bar), FixedHeight(2, Fill(edgeColour, std::make_shared<el::element>())),
                      FixedHeight(14, std::make_shared<DropStripShadow>())});
    auto animated = std::make_shared<DropStripLayer>(std::move(strip), mDropStripShownAt, ReducedMotion());
    return Col({std::move(animated), std::make_shared<NoHit>()});
}
} // namespace nanoq::ui
