/**
 * PluginControllerStomps.cpp - Stomp pads: every effect of one kind in the chain playing, switched
 * together. The performance page's pads and the `stomp.<id>` automation targets both end here.
 */

#include "PluginController.h"

#include "controller/ControlSurfaceQueue.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "i18n/Strings.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cctype>
#include <iterator>
#include <string>
#include <string_view>

namespace guitarfx
{
namespace
{
using uiclient::shared::kStompGroups;

static_assert(kStompGroups.size() <= ControlSurfaceQueue::StompSwitches::kMaxStomps);

/// The stomp that switches effects of `category`, as its place in kStompGroups, or -1.
int StompForCategory(std::string category)
{
    std::transform(category.begin(), category.end(), category.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

    for (std::size_t i = 0; i < kStompGroups.size() && !category.empty(); ++i)
    {
        // A list of words, a space between them.
        std::string_view words = kStompGroups[i].categories;

        while (!words.empty())
        {
            const auto end = std::min(words.find(' '), words.size());

            if (words.substr(0, end) == category)
            {
                return static_cast<int>(i);
            }

            words.remove_prefix(std::min(end + 1, words.size()));
        }
    }

    return -1;
}
} // namespace

void PluginController::RegisterAutomationStomps()
{
    std::vector<AutomationSlotTable::StompTarget> targets;
    std::transform(kStompGroups.begin(), kStompGroups.end(), std::back_inserter(targets), [](const auto& group) {
        return AutomationSlotTable::StompTarget{group.id, std::string(group.name) + " Stomp"};
    });

    mAutomationSlots.RegisterStomps(
        targets, [this](int index) { return (mStompsOn.load(std::memory_order_relaxed) & (1U << index)) != 0; },
        [this](int index, bool on) {
            // Parked first: SyncAutomationStomps only overwrites the bits while nothing is parked.
            mControlSurface->RequestStomp(index, on);

            if (on)
            {
                mStompsOn.fetch_or(1U << index, std::memory_order_relaxed);
            }
            else
            {
                mStompsOn.fetch_and(~(1U << index), std::memory_order_relaxed);
            }
        });
}

int PluginController::StompOf(const GraphNode& node)
{
    const auto generation = EffectRegistry::Instance().GetGeneration();

    if (mStompOfTypeGeneration != generation)
    {
        mStompOfTypeGeneration = generation;
        mStompOfType.clear();
    }

    const auto [it, added] = mStompOfType.try_emplace(node.type);
    auto& known = it->second;

    if (added)
    {
        const auto type = EffectRegistry::Instance().Resolve(node.type);
        const auto info = EffectRegistry::Instance().GetTypeInfo(type);
        // A Neural FX effect holds a pedal's capture, though its type is filed with the amps.
        known.isNeuralFx = type == EffectGuids::kFxNam;
        known.stomp = StompForCategory(known.isNeuralFx ? "fx" : info ? info->category : "");
    }

    return node.category.empty() || known.isNeuralFx ? known.stomp : StompForCategory(node.category);
}

void PluginController::SyncAutomationStomps()
{
    if (!mAutomationSlots.HasStompSlots())
    {
        return;
    }

    auto before = mStompsOn.load(std::memory_order_relaxed);

    // A switch that is parked is not in the chain yet, and the bits already say how it will be.
    if (mControlSurface->HasPending())
    {
        return;
    }

    std::uint32_t on = 0;

    if (mActivePreset)
    {
        const auto* scene = FindPresetScene(*mActivePreset, GetResolvedActiveSceneId());

        for (const auto& node : (scene ? scene->graph : mActivePreset->graph).nodes)
        {
            if (const int stomp = node.enabled ? StompOf(node) : -1; stomp >= 0)
            {
                on |= 1U << stomp;
            }
        }
    }

    // Left alone if a press came in meanwhile: the next call sees it applied.
    if (!mStompsOn.compare_exchange_strong(before, on, std::memory_order_relaxed) || mStompsStored == on)
    {
        return;
    }

    mStompsStored = on;
    std::lock_guard<std::mutex> lock(mDSPMutex);
    mAutomationSlots.StoreStompValues();
}

void PluginController::SwitchStompFromAutomation(int index, bool enabled)
{
    auto* graph = ResolveEditTarget();

    if (!graph || index < 0 || index >= static_cast<int>(kStompGroups.size()))
    {
        return;
    }

    std::vector<std::string> nodeIds;

    for (const auto& node : graph->nodes)
    {
        if (StompOf(node) == index)
        {
            nodeIds.push_back(node.id);
        }
    }

    // As with a mapped bypass (FoldAutomationNodeChanges), what a pedal switches is not an edit, so
    // the unsaved-changes baseline follows it.
    const auto switched = SwitchStompNodes(mActivePresetId, kStompGroups[index].id, nodeIds, enabled);

    if (switched.empty() || !mActivePresetBaselinePreset || mActivePresetBaselineId != mActivePresetId)
    {
        return;
    }

    const auto follow = [&](SignalGraph& baseline) {
        for (const auto& id : switched)
        {
            if (auto* node = baseline.FindNode(id))
            {
                node->enabled = enabled;
            }
        }
    };
    follow(mActivePresetBaselinePreset->graph);

    if (auto* scene = FindPresetScene(*mActivePresetBaselinePreset, GetResolvedActiveSceneId()))
    {
        follow(scene->graph);
    }

    mActivePresetBaselineStale = true;
}

void PluginController::HandleSwitchStompRequest(const nlohmann::json& payload)
{
    std::vector<std::string> nodeIds;

    if (const auto ids = payload.find("nodeIds"); ids != payload.end() && ids->is_array())
    {
        for (const auto& id : *ids)
        {
            if (id.is_string())
            {
                nodeIds.push_back(id.get<std::string>());
            }
        }
    }

    (void)SwitchStompNodes(payload.value("presetId", mActivePresetId), payload.value("stomp", std::string{}), nodeIds,
                           payload.value("enabled", true));
}

std::vector<std::string> PluginController::SwitchStompNodes(const std::string& forPresetId, const std::string& stomp,
                                                            const std::vector<std::string>& nodeIds, bool enabled)
{
    const std::string presetId = forPresetId.empty() ? "p1" : forPresetId;
    auto* graph = ResolveEditTarget();

    if (!graph)
    {
        return {};
    }

    std::vector<GraphNode*> nodes;

    for (const auto& id : nodeIds)
    {
        if (auto* node = graph->FindNode(id))
        {
            nodes.push_back(node);
        }
    }

    if (mStompMemoryPresetId != presetId)
    {
        mStompMemoryPresetId = presetId;
        mStompMemory.clear();
    }

    auto& remembered = mStompMemory[GetResolvedActiveSceneId() + "/" + stomp];

    if (enabled)
    {
        const auto wasOn = [&remembered](const GraphNode* node) {
            return std::find(remembered.begin(), remembered.end(), node->id) != remembered.end();
        };

        if (std::any_of(nodes.begin(), nodes.end(), wasOn))
        {
            std::erase_if(nodes, [&wasOn](const GraphNode* node) { return !wasOn(node); });
        }
    }

    std::erase_if(nodes, [enabled](const GraphNode* node) { return node->enabled == enabled; });

    if (nodes.empty())
    {
        return {};
    }

    if (!enabled)
    {
        remembered.clear();
    }

    std::vector<std::string> switched;
    std::vector<std::string> types;

    for (auto* node : nodes)
    {
        node->enabled = enabled;
        switched.push_back(node->id);
        types.push_back(EffectRegistry::Instance().Resolve(node->type));

        if (!enabled)
        {
            remembered.push_back(node->id);
        }
    }

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);

        for (std::size_t i = 0; i < switched.size(); ++i)
        {
            mPresetMixer.SetNodeEnabled(presetId, switched[i], enabled);
            mAutomationSlots.ReflectNodeBypassEditLocked(presetId, switched[i], types[i], enabled);
        }
    }

    SyncActivePresetSceneGraph();
    MirrorActivePresetJson();
    mPendingPresetStateBroadcast = true;
    return switched;
}
} // namespace guitarfx
