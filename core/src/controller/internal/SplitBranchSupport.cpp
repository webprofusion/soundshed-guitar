#include "controller/internal/SplitBranchSupport.h"

#include "dsp/EffectGuids.h"
#include "dsp/effects/MixerEffect.h"
#include "presets/PresetTypes.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <optional>
#include <set>
#include <vector>

namespace guitarfx::controller_detail
{
static_assert(kMaxSplitBranches == MixerEffect::kMaxInputs, "a split has one branch per mixer input");

namespace
{
/// Deep enough for any split a person builds; it only stops a malformed graph recursing forever.
constexpr int kMaxNestedSplits = 16;
/// Longer than any branch, short enough that a cycle ends the walk.
constexpr int kMaxBranchLength = 500;

const GraphEdge* FirstOutgoingEdge(const SignalGraph& graph, const std::string& nodeId)
{
    const GraphEdge* first = nullptr;

    for (const auto& edge : graph.edges)
    {
        if (edge.from == nodeId && (!first || edge.fromPort < first->fromPort))
        {
            first = &edge;
        }
    }

    return first;
}

std::string FindJoin(const SignalGraph& graph, const std::string& splitterId, int depth)
{
    const GraphNode* splitter = graph.FindNode(splitterId);

    if (!splitter || !IsSplitterNode(*splitter) || depth > kMaxNestedSplits)
    {
        return {};
    }

    std::string join;
    bool anyBranch = false;

    for (const auto& branch : graph.edges)
    {
        if (branch.from != splitterId)
        {
            continue;
        }

        anyBranch = true;
        std::string current = branch.to;
        std::string reached;

        for (int step = 0; step < kMaxBranchLength && !current.empty(); ++step)
        {
            const GraphNode* node = graph.FindNode(current);

            if (!node)
            {
                break;
            }

            if (IsMixerNode(*node))
            {
                reached = current;
                break;
            }

            // A split inside a branch: skip to past its own mixer, or that mixer would read as ours.
            const std::string from = IsSplitterNode(*node) ? FindJoin(graph, current, depth + 1) : current;

            if (from.empty())
            {
                break;
            }

            const GraphEdge* next = FirstOutgoingEdge(graph, from);
            current = next ? next->to : std::string{};
        }

        if (reached.empty() || (!join.empty() && reached != join))
        {
            return {};
        }

        join = reached;
    }

    return anyBranch ? join : std::string{};
}

void ClearMixerInputParams(GraphNode& mixer, int port)
{
    const std::string suffix = std::to_string(port);

    for (const char* prefix : {"level_", "pan_", "delay_", "mute_"})
    {
        mixer.params.erase(prefix + suffix);
    }
}
} // namespace

bool IsSplitterNode(const GraphNode& node)
{
    return node.type == EffectGuids::kSplitter || node.type == "splitter";
}

bool IsMixerNode(const GraphNode& node)
{
    return node.type == EffectGuids::kMixer || node.type == "mixer";
}

std::string FindSplitJoinMixerId(const SignalGraph& graph, const std::string& splitterId)
{
    return FindJoin(graph, splitterId, 0);
}

int CountSplitBranches(const SignalGraph& graph, const std::string& splitterId)
{
    return static_cast<int>(std::count_if(graph.edges.begin(), graph.edges.end(),
                                          [&](const GraphEdge& edge) { return edge.from == splitterId; }));
}

SplitBranchChange SetSplitBranchCount(SignalGraph& graph, const std::string& splitterId, int count)
{
    const GraphNode* splitter = graph.FindNode(splitterId);

    if (!splitter || !IsSplitterNode(*splitter))
    {
        return {false, Tr("engine.thatNodeIsNotA")};
    }

    if (count < kMinSplitBranches || count > kMaxSplitBranches)
    {
        return {false, Tr("engine.aSplitHasToBranches", {{"min", kMinSplitBranches}, {"max", kMaxSplitBranches}})};
    }

    const std::string mixerId = FindSplitJoinMixerId(graph, splitterId);
    GraphNode* mixer = mixerId.empty() ? nullptr : graph.FindNode(mixerId);

    if (!mixer)
    {
        return {false, Tr("engine.theSplitsBranchesDoNot")};
    }

    const int current = CountSplitBranches(graph, splitterId);

    if (count == current)
    {
        return {};
    }

    if (count > current)
    {
        std::set<int> usedInputs;
        int lastBranchPort = -1;

        for (const auto& edge : graph.edges)
        {
            if (edge.to == mixerId)
            {
                usedInputs.insert(edge.toPort);
            }

            if (edge.from == splitterId)
            {
                lastBranchPort = std::max(lastBranchPort, edge.fromPort);
            }
        }

        std::vector<int> freeInputs;

        for (int port = 0; port < MixerEffect::kMaxInputs && static_cast<int>(freeInputs.size()) < count - current;
             ++port)
        {
            if (!usedInputs.contains(port))
            {
                freeInputs.push_back(port);
            }
        }

        if (static_cast<int>(freeInputs.size()) < count - current)
        {
            return {false, Tr("engine.theMixerHasNoFree")};
        }

        for (const int input : freeInputs)
        {
            GraphEdge branch;
            branch.from = splitterId;
            branch.to = mixerId;
            branch.fromPort = ++lastBranchPort;
            branch.toPort = input;
            branch.gain = 1.0;
            graph.edges.push_back(branch);
            // A new branch starts at unity, not at whatever an earlier one on this input was set to.
            ClearMixerInputParams(*mixer, input);
        }

        return {true, {}};
    }

    std::vector<const GraphEdge*> emptyBranches;

    for (const auto& edge : graph.edges)
    {
        if (edge.from == splitterId && edge.to == mixerId)
        {
            emptyBranches.push_back(&edge);
        }
    }

    const auto toRemove = static_cast<std::size_t>(current - count);

    if (emptyBranches.size() < toRemove)
    {
        return {false, Tr("engine.onlyAnEmptyBranchCan")};
    }

    std::sort(emptyBranches.begin(), emptyBranches.end(),
              [](const GraphEdge* a, const GraphEdge* b) { return a->fromPort > b->fromPort; });

    std::vector<GraphEdge> removed;

    for (std::size_t i = 0; i < toRemove; ++i)
    {
        removed.push_back(*emptyBranches[i]);
    }

    graph.edges.erase(std::remove_if(graph.edges.begin(), graph.edges.end(),
                                     [&](const GraphEdge& edge) {
                                         return std::any_of(removed.begin(), removed.end(), [&](const GraphEdge& r) {
                                             return edge.from == r.from && edge.to == r.to &&
                                                    edge.fromPort == r.fromPort && edge.toPort == r.toPort;
                                         });
                                     }),
                      graph.edges.end());

    for (const auto& branch : removed)
    {
        ClearMixerInputParams(*mixer, branch.toPort);
    }

    return {true, {}};
}

SplitBranchChange CollapseSplit(SignalGraph& graph, const std::string& splitterId, const std::string& mixerId)
{
    const GraphNode* splitter = graph.FindNode(splitterId);
    const GraphNode* mixer = graph.FindNode(mixerId);

    if (!splitter || !IsSplitterNode(*splitter) || !mixer || !IsMixerNode(*mixer))
    {
        return {false, Tr("engine.thatIsNotASplit")};
    }

    auto& edges = graph.edges;
    std::optional<std::size_t> splitterIn;
    std::optional<std::size_t> mixerOut;
    std::vector<std::size_t> occupied;
    bool anyBranch = false;

    for (std::size_t i = 0; i < edges.size(); ++i)
    {
        const auto& edge = edges[i];

        if (edge.to == splitterId)
        {
            splitterIn = i;
        }

        if (edge.from == mixerId)
        {
            mixerOut = i;
        }

        if (edge.from == splitterId)
        {
            anyBranch = true;

            if (edge.to != mixerId)
            {
                occupied.push_back(i);
            }
        }
    }

    if (!splitterIn || !mixerOut || !anyBranch)
    {
        return {false, Tr("engine.theSplitIsNotConnected")};
    }

    if (occupied.size() > 1)
    {
        return {false, Tr("engine.moreThanOneBranchHas")};
    }

    if (occupied.empty())
    {
        edges[*splitterIn].to = edges[*mixerOut].to;
        edges[*splitterIn].toPort = edges[*mixerOut].toPort;
        edges[*splitterIn].gain *= edges[*mixerOut].gain;
    }
    else
    {
        const GraphEdge& branch = edges[occupied.front()];

        // The branch's last effect is whichever node feeding the mixer the branch can reach.
        std::set<std::string> reached{branch.to};
        std::vector<std::string> pending{branch.to};

        while (!pending.empty() && reached.size() < static_cast<std::size_t>(kMaxBranchLength))
        {
            const std::string current = pending.back();
            pending.pop_back();

            for (const auto& edge : edges)
            {
                if (edge.from == current && edge.to != mixerId && reached.insert(edge.to).second)
                {
                    pending.push_back(edge.to);
                }
            }
        }

        std::optional<std::size_t> tail;

        for (std::size_t i = 0; i < edges.size(); ++i)
        {
            if (edges[i].to == mixerId && reached.contains(edges[i].from))
            {
                if (tail)
                {
                    return {false, Tr("engine.theSplitIsNotConnected")};
                }

                tail = i;
            }
        }

        if (!tail || reached.contains(splitterId) || reached.contains(mixerId))
        {
            return {false, Tr("engine.theSplitIsNotConnected")};
        }

        const GraphEdge into = edges[*splitterIn];
        const GraphEdge out = edges[*mixerOut];
        edges[*splitterIn].to = branch.to;
        edges[*splitterIn].toPort = branch.toPort;
        edges[*splitterIn].gain = into.gain * branch.gain;
        edges[*tail].to = out.to;
        edges[*tail].toPort = out.toPort;
        edges[*tail].gain *= out.gain;
    }

    edges.erase(std::remove_if(edges.begin(), edges.end(),
                               [&](const GraphEdge& edge) {
                                   return edge.from == splitterId || edge.from == mixerId || edge.to == mixerId;
                               }),
                edges.end());

    graph.nodes.erase(
        std::remove_if(graph.nodes.begin(), graph.nodes.end(),
                       [&](const GraphNode& node) { return node.id == splitterId || node.id == mixerId; }),
        graph.nodes.end());

    return {true, {}};
}
} // namespace guitarfx::controller_detail
