// ToneSharingPublishing.cpp - The publishing half of ToneSharing.h: whether a preset is already on
// the service, whether its signal chain is fit to share, and the consent on record.

#include "uiclient/ToneSharing.h"

#include "dsp/EffectGuids.h"
#include "i18n/Strings.h"
#include "presets/PresetTypes.h"
#include "uiclient/ClientState.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/ToneSharingDetail.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cctype>
#include <optional>
#include <queue>
#include <set>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

namespace guitarfx::uiclient::tones
{
using namespace detail;

namespace
{
std::string LowerTrimmed(std::string s)
{
    s = Trimmed(std::move(s));
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

int TitleMatchRank(const std::string& status)
{
    if (status == "approved")
    {
        return 0;
    }

    if (status == "pending_review")
    {
        return 1;
    }

    if (status == "draft")
    {
        return 2;
    }

    if (status == "rejected")
    {
        return 3;
    }

    return 1;
}

std::string NormalizeNamGearCategory(std::string raw)
{
    raw = LowerTrimmed(std::move(raw));

    if (raw.empty())
    {
        return {};
    }

    if (raw == "full-rig" || raw == "full rig" || raw == "fullrig" || raw == "amp+cab" || raw == "amp-cab" ||
        raw == "amp_cab" || raw == "amp and cab" || raw == "rig" || raw == "combo")
    {
        return "full-rig";
    }

    if (raw == "pedal" || raw == "drive" || raw == "overdrive" || raw == "distortion" || raw == "fuzz" ||
        raw == "boost")
    {
        return "pedal";
    }

    if (raw == "preamp")
    {
        return "preamp";
    }

    if (raw == "amp" || raw == "head" || raw == "amplifier")
    {
        return "amp";
    }

    if (raw == "cab" || raw == "cabinet" || raw == "ir" || raw == "speaker")
    {
        return "cab";
    }

    return {};
}

bool IsNamEffectType(const std::string& type)
{
    return type == EffectGuids::kAmpNam || type == EffectGuids::kAmpNamOptimized || type == EffectGuids::kAmpNamBlend ||
           type == EffectGuids::kFxNam;
}

bool IsDriveOrAmpType(const std::string& type)
{
    return type == EffectGuids::kOverdrive || type == EffectGuids::kDistortion ||
           type == EffectGuids::kMultibandDistortion || type == EffectGuids::kFuzz || type == EffectGuids::kAmpBuiltin;
}

const LibraryResource* LookupResource(const ClientState& state, const std::string& type, const std::string& id)
{
    if (id.empty())
    {
        return nullptr;
    }

    const auto it = state.resources.find(type);

    if (it == state.resources.end())
    {
        return nullptr;
    }

    for (const auto& entry : it->second)
    {
        if (entry.id == id)
        {
            return &entry;
        }
    }

    return nullptr;
}

std::string MapString(const std::map<std::string, std::string>& map, const char* key)
{
    const auto it = map.find(key);
    return it != map.end() ? it->second : std::string{};
}

std::string ClassifyNamResource(const GraphNode& node, std::size_t index, const ClientState& state)
{
    if (index >= node.resources.size())
    {
        return {};
    }

    const auto& res = node.resources[index];

    if (res.resourceId.empty() && res.filePath.empty())
    {
        return {};
    }

    const LibraryResource* library = LookupResource(state, "nam", res.resourceId);
    const nlohmann::json emptyMeta = nlohmann::json::object();
    const nlohmann::json& meta = (library && library->metadata.is_object()) ? library->metadata : emptyMeta;

    std::string gearType =
        LowerTrimmed(!Text(meta, "gear_type").empty() ? Text(meta, "gear_type") : MapString(res.source, "gear_type"));

    for (char& ch : gearType)
    {
        if (ch == ' ' || ch == '-')
        {
            ch = '_';
        }
    }

    const std::string providerCategory =
        LowerTrimmed(!Text(meta, "tone3000Category").empty() ? Text(meta, "tone3000Category") : Text(meta, "gear"));

    if (gearType == "studio" || providerCategory == "outboard")
    {
        return "studio";
    }

    const std::string rawCategory =
        library && !library->category.empty()
            ? library->category
            : (!Text(meta, "gear").empty() ? Text(meta, "gear") : MapString(res.source, "category"));
    const std::string category = NormalizeNamGearCategory(rawCategory);

    if (category == "cab")
    {
        return {};
    }

    if (!category.empty())
    {
        return category;
    }

    if (gearType.find("cab") != std::string::npos)
    {
        return "full-rig";
    }

    if (gearType == "pedal")
    {
        return "pedal";
    }

    if (gearType == "preamp")
    {
        return "preamp";
    }

    if (gearType == "amp" || gearType == "pedal_amp")
    {
        return "amp";
    }

    return {};
}

std::vector<std::string> NamClasses(const GraphNode& node, const ClientState& state)
{
    const std::size_t count = std::max<std::size_t>(1, node.resources.size());
    std::vector<std::string> classes;
    classes.reserve(count);

    for (std::size_t i = 0; i < count; ++i)
    {
        classes.push_back(ClassifyNamResource(node, i, state));
    }

    return classes;
}

bool IsCabStageNode(const GraphNode& node, const ClientState& state)
{
    if (node.type == EffectGuids::kCabSimple)
    {
        return true;
    }

    if (node.type == EffectGuids::kCabIr)
    {
        if (node.resources.empty() || (node.resources[0].resourceId.empty() && node.resources[0].filePath.empty()))
        {
            return false;
        }

        const auto& res = node.resources[0];
        const LibraryResource* library = LookupResource(state, "ir", res.resourceId);
        const std::string category =
            LowerTrimmed(library && !library->category.empty() ? library->category : MapString(res.source, "category"));
        return category != "reverb";
    }

    if (IsNamEffectType(node.type))
    {
        const auto classes = NamClasses(node, state);
        return std::find(classes.begin(), classes.end(), "full-rig") != classes.end();
    }

    return false;
}

bool IsGainStageNode(const GraphNode& node, const ClientState& state)
{
    if (IsDriveOrAmpType(node.type))
    {
        return true;
    }

    if (IsNamEffectType(node.type))
    {
        for (const auto& cls : NamClasses(node, state))
        {
            if (cls == "pedal" || cls == "preamp" || cls == "amp" || cls == "full-rig")
            {
                return true;
            }
        }
    }

    return false;
}

std::string DescribeGainStage(const GraphNode& node, const ClientState& state)
{
    if (node.type == EffectGuids::kAmpBuiltin)
    {
        return Tr("effects.anAmp");
    }

    if (IsNamEffectType(node.type))
    {
        const auto classes = NamClasses(node, state);

        if (std::find(classes.begin(), classes.end(), "pedal") != classes.end())
        {
            return Tr("effects.aPedalModel");
        }

        if (std::find(classes.begin(), classes.end(), "full-rig") != classes.end())
        {
            return Tr("effects.aFullRigModel");
        }

        return Tr("effects.anAmpModel");
    }

    return Tr("effects.aDrive");
}

std::string DescribeCabStage(const GraphNode& node)
{
    return IsNamEffectType(node.type) ? Tr("effects.theFullRigModel") : Tr("effects.theCab");
}

std::vector<SignalChainIssue> FindIssuesInGraph(const SignalGraph& graph, const ClientState& state,
                                                const std::string& sceneTitle)
{
    std::unordered_map<std::string, const GraphNode*> nodeById;
    std::unordered_map<std::string, std::vector<std::string>> outgoing;

    for (const auto& node : graph.nodes)
    {
        nodeById[node.id] = &node;
    }

    for (const auto& edge : graph.edges)
    {
        if (!edge.from.empty() && !edge.to.empty())
        {
            outgoing[edge.from].push_back(edge.to);
        }
    }

    std::vector<SignalChainIssue> issues;
    std::unordered_set<std::string> reported;

    for (const auto& cab : graph.nodes)
    {
        if (!IsCabStageNode(cab, state))
        {
            continue;
        }

        std::unordered_set<std::string> visited{cab.id};
        std::queue<std::string> queue;
        queue.push(cab.id);

        while (!queue.empty())
        {
            const std::string current = std::move(queue.front());
            queue.pop();
            const auto outIt = outgoing.find(current);

            if (outIt == outgoing.end())
            {
                continue;
            }

            for (const auto& targetId : outIt->second)
            {
                if (!visited.insert(targetId).second)
                {
                    continue;
                }

                queue.push(targetId);
                const auto nodeIt = nodeById.find(targetId);

                if (nodeIt == nodeById.end() || reported.count(targetId) > 0 ||
                    !IsGainStageNode(*nodeIt->second, state))
                {
                    continue;
                }

                const GraphNode& node = *nodeIt->second;
                reported.insert(node.id);
                const std::string nodeName = NodeDisplayName(state, node);
                const std::string cabNodeName = NodeDisplayName(state, cab);
                const std::string where =
                    sceneTitle.empty() ? std::string{} : (Tr("common.inScene", {{"sceneTitle", sceneTitle}}));

                SignalChainIssue issue;
                issue.nodeId = node.id;
                issue.nodeName = nodeName;
                issue.cabNodeId = cab.id;
                issue.cabNodeName = cabNodeName;
                issue.sceneTitle = sceneTitle;
                issue.message = Tr("effects.isAfterDrivesAndAmps", {{"nodeName", nodeName},
                                                                    {"node", DescribeGainStage(node, state)},
                                                                    {"cab", DescribeCabStage(cab)},
                                                                    {"cabNodeName", cabNodeName},
                                                                    {"where", where}});
                issues.push_back(std::move(issue));
            }
        }
    }

    return issues;
}
} // namespace

std::optional<PublishedItemMatch> FindPublishedItemForPreset(const std::string& presetId, const std::string& presetName,
                                                             const std::vector<Tone>& myItems, bool includeRejected)
{
    if (!presetId.empty())
    {
        for (const auto& item : myItems)
        {
            if (item.sourcePresetId == presetId)
            {
                return PublishedItemMatch{item, PublishedItemMatch::Kind::Preset};
            }
        }
    }

    const std::string wanted = LowerTrimmed(!presetName.empty() ? presetName : presetId);

    if (wanted.empty())
    {
        return std::nullopt;
    }

    std::vector<const Tone*> candidates;

    for (const auto& item : myItems)
    {
        if (!item.sourcePresetId.empty() || LowerTrimmed(item.title) != wanted)
        {
            continue;
        }

        if (!includeRejected && item.moderationStatus == "rejected")
        {
            continue;
        }

        candidates.push_back(&item);
    }

    if (candidates.empty())
    {
        return std::nullopt;
    }

    std::stable_sort(candidates.begin(), candidates.end(), [](const Tone* a, const Tone* b) {
        return TitleMatchRank(a->moderationStatus) < TitleMatchRank(b->moderationStatus);
    });
    return PublishedItemMatch{*candidates.front(), PublishedItemMatch::Kind::Title};
}

std::optional<Tone> FindPackByTitle(const std::string& title, const std::vector<Tone>& myPacks)
{
    const std::string wanted = LowerTrimmed(title);

    if (wanted.empty())
    {
        return std::nullopt;
    }

    for (const auto& pack : myPacks)
    {
        if (LowerTrimmed(pack.title) == wanted)
        {
            return pack;
        }
    }

    return std::nullopt;
}

bool HasPublishableSignalChain(const Preset& preset)
{
    bool hasInput = false;
    bool hasOutput = false;
    bool hasEffect = false;

    for (const auto& node : preset.graph.nodes)
    {
        if (node.type == kNodeTypeInput)
        {
            hasInput = true;
        }
        else if (node.type == kNodeTypeOutput)
        {
            hasOutput = true;
        }
        else
        {
            hasEffect = true;
        }
    }

    return hasInput && hasOutput && hasEffect;
}

std::vector<SignalChainIssue> ValidatePresetSignalChain(const Preset& preset, const ClientState& state)
{
    std::vector<SignalChainIssue> issues;
    std::unordered_set<std::string> seen;

    const auto add = [&](std::vector<SignalChainIssue> found) {
        for (auto& issue : found)
        {
            const std::string key = issue.cabNodeId + ">" + issue.nodeId;

            if (seen.insert(key).second)
            {
                issues.push_back(std::move(issue));
            }
        }
    };

    add(FindIssuesInGraph(preset.graph, state, {}));

    for (const auto& scene : preset.scenes)
    {
        add(FindIssuesInGraph(scene.graph, state, !scene.title.empty() ? scene.title : scene.id));
    }

    return issues;
}

std::string SummarizeSignalChainIssues(const std::vector<SignalChainIssue>& issues)
{
    if (issues.empty())
    {
        return {};
    }

    if (issues.size() == 1)
    {
        return issues[0].message;
    }

    const std::size_t extra = issues.size() - 1;
    return Tr("toneSharing.moreChainProblems", {{"message", issues[0].message}, {"count", extra}});
}

std::optional<LocalPublishConsent> ReadLocalPublishConsent(const nlohmann::json& appSettings)
{
    if (!appSettings.is_object())
    {
        return std::nullopt;
    }

    const auto it = appSettings.find(kPublishConsentSettingKey);

    if (it == appSettings.end() || !it->is_object())
    {
        return std::nullopt;
    }

    LocalPublishConsent out;
    out.version = Integer(*it, "version");
    out.acceptedAt = Text(*it, "acceptedAt");
    out.userId = Text(*it, "userId");

    if (out.acceptedAt.empty() || out.version <= 0)
    {
        return std::nullopt;
    }

    return out;
}

bool IsPresetRepublishBlocked(const nlohmann::json& appSettings, const std::string& presetId)
{
    return !presetId.empty() && !ItemIdForPreset(appSettings, presetId).empty();
}
} // namespace guitarfx::uiclient::tones
