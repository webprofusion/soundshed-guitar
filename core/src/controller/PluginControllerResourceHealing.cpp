/**
 * PluginControllerResourceHealing.cpp — auto-healing library resources, presets,
 * active/mixer chains, effect presets, composites, and global chain references
 * when Local Folder rescans prune removed folders or discover relocated copies.
 */

#include "PluginController.h"

#include "controller/internal/BlendSupport.h"
#include "controller/internal/ResourceTagSupport.h"
#include "models/ContentHash.h"
#include "presets/PresetStorage.h"
#include "presets/PresetTypesJson.h"
#include "resources/ResourceLibrary.h"
#include "storage/LocalResourceIndex.h"
#include "util/FileIO.h"
#include "util/LongPath.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <filesystem>
#include <optional>
#include <string>
#include <unordered_set>
#include <vector>

namespace guitarfx
{
namespace
{
constexpr const char* kEffectPresetsStorageFile = "effect-presets.json";

bool SameNameIgnoreCase(const std::string& a, const std::string& b)
{
    if (a.size() != b.size())
    {
        return false;
    }

    return std::equal(a.begin(), a.end(), b.begin(),
                      [](unsigned char x, unsigned char y) { return std::tolower(x) == std::tolower(y); });
}

bool IsPathUnderDirectory(const std::string& normalizedPath, const std::string& normalizedDir)
{
    if (normalizedPath.empty() || normalizedDir.empty())
    {
        return false;
    }

    if (normalizedPath == normalizedDir)
    {
        return true;
    }

    return normalizedPath.size() > normalizedDir.size() &&
           normalizedPath.compare(0, normalizedDir.size(), normalizedDir) == 0 &&
           normalizedPath[normalizedDir.size()] == '/';
}

bool GraphReferencesAnyLibraryKey(const SignalGraph& graph, const std::unordered_set<std::string>& keys)
{
    if (keys.empty())
    {
        return false;
    }

    for (const auto& node : graph.nodes)
    {
        for (const auto& ref : node.resources)
        {
            if (ref.IsLibraryRef() && keys.count(ref.resourceType + ":" + ref.resourceId) > 0)
            {
                return true;
            }
        }
    }

    return false;
}

bool PresetReferencesAnyLibraryKey(const Preset& preset, const std::unordered_set<std::string>& keys)
{
    bool found = false;
    ForEachPresetGraph(preset, [&](const SignalGraph& graph) {
        if (!found && GraphReferencesAnyLibraryKey(graph, keys))
        {
            found = true;
        }
    });
    return found;
}
} // namespace

void PluginController::HealReferencesFromLocalIndex(const storage::LocalIndexPruneResult& pruned)
{
    if (!LocalIndex().IsOpen())
    {
        return;
    }

    const std::filesystem::path resourcesRoot = ResolveResourcesRoot();
    const std::string normalizedResourcesRoot = storage::NormalizeIndexPath(resourcesRoot);

    const auto acceptTarget = [](const std::filesystem::path& candidate,
                                 const std::string& normCurrent) -> std::optional<std::filesystem::path> {
        if (candidate.empty())
        {
            return std::nullopt;
        }

        const std::string normCandidate = storage::NormalizeIndexPath(candidate);

        if (normCandidate.empty() || normCandidate == normCurrent)
        {
            return std::nullopt;
        }

        if (!util::PathExists(candidate))
        {
            return std::nullopt;
        }

        return candidate;
    };

    const auto resolveHealedPath = [&](const std::filesystem::path& currentPath, const std::string& resourceType,
                                       const std::string& contentHash, const std::string& legacyHash,
                                       const std::string& resourceId,
                                       const std::string& sourceFileName = {}) -> std::optional<std::filesystem::path> {
        const std::string normCurrent = currentPath.empty() ? std::string() : storage::NormalizeIndexPath(currentPath);
        const bool currentExists = !currentPath.empty() && util::PathExists(currentPath);

        // Managed AppData library imports that exist on disk belong to the library, never a removed external root.
        if (currentExists && IsPathUnderDirectory(normCurrent, normalizedResourcesRoot))
        {
            return std::nullopt;
        }

        // 1. Removed-folder relocation by exact previous path (works even if the old file still exists on disk).
        if (!normCurrent.empty())
        {
            if (const auto it = pruned.relocationsByNormalizedPath.find(normCurrent);
                it != pruned.relocationsByNormalizedPath.end())
            {
                if (auto target = acceptTarget(util::PathFromUtf8(it->second), normCurrent))
                {
                    return target;
                }
            }

            if (!contentHash.empty() && pruned.removedNormalizedPaths.count(normCurrent) > 0)
            {
                if (const auto it = pruned.relocationsByContentHash.find(contentHash);
                    it != pruned.relocationsByContentHash.end())
                {
                    if (auto target = acceptTarget(util::PathFromUtf8(it->second), normCurrent))
                    {
                        return target;
                    }
                }
            }
        }

        // 2. Missing file on disk: auto-heal to any remaining present indexed copy of the same content.
        if (!currentPath.empty() && !currentExists)
        {
            if (!contentHash.empty())
            {
                if (const auto it = pruned.relocationsByContentHash.find(contentHash);
                    it != pruned.relocationsByContentHash.end())
                {
                    if (auto target = acceptTarget(util::PathFromUtf8(it->second), normCurrent))
                    {
                        return target;
                    }
                }

                if (auto resolved = LocalIndex().ResolvePresentPathByIdOrHash(contentHash))
                {
                    if (auto target = acceptTarget(*resolved, normCurrent))
                    {
                        return target;
                    }
                }
            }

            if (storage::IsLocalIndexId(resourceId))
            {
                if (auto resolved = LocalIndex().ResolvePresentPathByIdOrHash(resourceId))
                {
                    if (auto target = acceptTarget(*resolved, normCurrent))
                    {
                        return target;
                    }
                }
            }

            if (const auto entry = LocalIndex().FindByPath(util::PathToUtf8(currentPath)))
            {
                if (!entry->contentHash.empty())
                {
                    if (auto resolved = LocalIndex().ResolvePresentPathByIdOrHash(entry->contentHash))
                    {
                        if (auto target = acceptTarget(*resolved, normCurrent))
                        {
                            return target;
                        }
                    }
                }
            }

            // 3. Legacy fallback for missing entries that predate `contentHash` metadata:
            //    match present indexed files by filename (+ resourceType), verified by legacy
            //    file hash when present or by unique (parent folder + filename) when hashless.
            std::string fileName = util::PathToUtf8(currentPath.filename());

            if (fileName.empty())
            {
                fileName = sourceFileName;
            }

            if (!fileName.empty())
            {
                const auto candidates = LocalIndex().FindPresentLocationsByFileName(fileName, resourceType);
                const std::string expectedParent = util::PathToUtf8(currentPath.parent_path().filename());

                if (!legacyHash.empty())
                {
                    std::optional<std::filesystem::path> firstHashMatch;

                    for (const auto& loc : candidates)
                    {
                        auto target = acceptTarget(util::PathFromUtf8(loc.displayPath), normCurrent);

                        if (!target || mHasher.HashFile(*target) != legacyHash)
                        {
                            continue;
                        }

                        if (!expectedParent.empty() &&
                            SameNameIgnoreCase(util::PathToUtf8(target->parent_path().filename()), expectedParent))
                        {
                            return target;
                        }

                        if (!firstHashMatch)
                        {
                            firstHashMatch = std::move(target);
                        }
                    }

                    if (firstHashMatch)
                    {
                        return firstHashMatch;
                    }
                }
                else if (contentHash.empty() && !expectedParent.empty())
                {
                    std::optional<std::filesystem::path> uniqueParentMatch;
                    int matchCount = 0;

                    for (const auto& loc : candidates)
                    {
                        auto target = acceptTarget(util::PathFromUtf8(loc.displayPath), normCurrent);

                        if (!target ||
                            !SameNameIgnoreCase(util::PathToUtf8(target->parent_path().filename()), expectedParent))
                        {
                            continue;
                        }

                        ++matchCount;

                        if (matchCount == 1)
                        {
                            uniqueParentMatch = std::move(target);
                        }
                        else
                        {
                            break;
                        }
                    }

                    if (matchCount == 1 && uniqueParentMatch)
                    {
                        return uniqueParentMatch;
                    }
                }
            }
        }

        return std::nullopt;
    };

    const auto healResourceRef = [&](ResourceRef& ref) -> bool {
        if (ref.filePath.empty())
        {
            return false;
        }

        std::string contentHash;

        if (const auto it = ref.source.find(kContentHashMetadataKey); it != ref.source.end() && !it->second.empty())
        {
            contentHash = it->second;
        }
        else if (const auto metaIt = ref.metadata.find(kContentHashMetadataKey);
                 metaIt != ref.metadata.end() && !metaIt->second.empty())
        {
            contentHash = metaIt->second;
        }

        std::string legacyHash;

        if (const auto it = ref.source.find("hash"); it != ref.source.end() && !it->second.empty())
        {
            legacyHash = it->second;
        }

        if (auto healed = resolveHealedPath(ref.filePath, ref.resourceType, contentHash, legacyHash, ref.resourceId))
        {
            ref.filePath = std::move(*healed);
            return true;
        }

        return false;
    };

    const auto healGraph = [&](SignalGraph& graph) -> bool {
        bool changed = false;

        for (auto& node : graph.nodes)
        {
            for (auto& ref : node.resources)
            {
                if (healResourceRef(ref))
                {
                    changed = true;
                }
            }
        }

        return changed;
    };

    const auto healPreset = [&](Preset& preset) -> bool {
        bool changed = false;
        ForEachPresetGraph(preset, [&](SignalGraph& graph) {
            if (healGraph(graph))
            {
                changed = true;
            }
        });
        return changed;
    };

    int healedResources = 0;
    int healedPresets = 0;
    int healedEffectPresets = 0;
    int healedComposites = 0;
    std::unordered_set<std::string> healedLibraryKeys;

    // 1. Resource library entries ("nam" and "ir").
    for (const auto& res : mResourceLibrary.GetAllResources())
    {
        if (res.filePath.empty() || (res.type != "nam" && res.type != "ir") ||
            controller_detail::IsBuiltInLibraryResource(res))
        {
            continue;
        }

        std::string contentHash;

        if (const auto it = res.metadata.find(kContentHashMetadataKey); it != res.metadata.end())
        {
            contentHash = it->second;
        }

        std::string sourceFileName;

        if (const auto it = res.metadata.find("sourceFileName"); it != res.metadata.end())
        {
            sourceFileName = it->second;
        }

        if (auto healed = resolveHealedPath(res.filePath, res.type, contentHash, res.hash, res.id, sourceFileName))
        {
            LibraryResource updated = res;
            updated.filePath = std::move(*healed);

            if (contentHash.empty())
            {
                if (const auto entry = LocalIndex().FindByPath(util::PathToUtf8(updated.filePath));
                    entry && !entry->contentHash.empty())
                {
                    updated.metadata[kContentHashMetadataKey] = entry->contentHash;
                }
            }

            mResourceLibrary.UpdateResource(updated.type, updated.id, updated);
            ResourceLibrary::PutInStore(Store(), updated, resourcesRoot);
            healedLibraryKeys.insert(updated.type + ":" + updated.id);
            ++healedResources;
        }
    }

    // 2. Stored user presets.
    for (auto preset : LoadAllUserPresets())
    {
        if (healPreset(preset))
        {
            if (SaveUserPreset(preset))
            {
                ++healedPresets;
            }
        }
    }

    // 3. Active preset (keep mActivePresetDirty unchanged; the stored copy healed above).
    bool activeChanged = false;
    bool runningNeedsRebuild = false;

    if (mActivePreset)
    {
        if (healPreset(*mActivePreset))
        {
            activeChanged = true;
            runningNeedsRebuild = true;
        }
        else if (PresetReferencesAnyLibraryKey(*mActivePreset, healedLibraryKeys))
        {
            runningNeedsRebuild = true;
        }
    }

    // 4. Multi-Rig mixer slot caches.
    for (auto& [slotId, presetJson] : mMixerPresetJsonCache)
    {
        if (auto slotPreset = PresetStorage::DeserializeFromJson(presetJson))
        {
            if (healPreset(*slotPreset))
            {
                presetJson = PresetStorage::SerializeToJson(*slotPreset);
                runningNeedsRebuild = true;
            }
            else if (PresetReferencesAnyLibraryKey(*slotPreset, healedLibraryKeys))
            {
                runningNeedsRebuild = true;
            }
        }
    }

    // As for the active preset, a path put right is not an edit of a rig that is not focused.
    for (auto& [slotId, baseline] : mUnfocusedRigBaselines)
    {
        if (baseline.preset && healPreset(*baseline.preset))
        {
            baseline.stale = true;
        }
    }

    // 4b. Blends referencing a healed NAM library entry.
    if (!runningNeedsRebuild && !healedLibraryKeys.empty() && mBlendLibrary.is_array())
    {
        for (const auto& blend : mBlendLibrary)
        {
            for (const auto& modelId : controller_detail::CollectBlendModelIds(blend))
            {
                if (healedLibraryKeys.count("nam:" + modelId) > 0)
                {
                    runningNeedsRebuild = true;
                    break;
                }
            }

            if (runningNeedsRebuild)
            {
                break;
            }
        }
    }

    // 5. User effect presets (effect-presets.json).
    {
        nlohmann::json document = LoadUiStorageJson(kEffectPresetsStorageFile, nlohmann::json::object());

        if (document.is_object() && document.contains("byEffectType") && document["byEffectType"].is_object())
        {
            bool docChanged = false;

            for (auto& [effectType, entries] : document["byEffectType"].items())
            {
                if (!entries.is_array())
                {
                    continue;
                }

                for (auto& entry : entries)
                {
                    if (!entry.is_object() || !entry.contains("resources") || !entry["resources"].is_array())
                    {
                        continue;
                    }

                    bool entryChanged = false;

                    for (auto& resJson : entry["resources"])
                    {
                        ResourceRef ref = DeserializeResourceRef(resJson);

                        if (healResourceRef(ref))
                        {
                            resJson = SerializeResourceRef(ref);
                            entryChanged = true;
                        }
                    }

                    if (entryChanged)
                    {
                        docChanged = true;
                        ++healedEffectPresets;
                    }
                }
            }

            if (docChanged)
            {
                SaveUiStorageJson(kEffectPresetsStorageFile, document);
                BroadcastEffectPresets();
            }
        }
    }

    // 6. User composite definitions.
    {
        const auto userCompositesDir = mFileSystem.ResolveSettingsDirectory() / "composites" / "user";
        std::vector<CompositeEffectDefinition> updatedDefs;

        for (const auto& def : mCompositeLibrary.GetAllDefinitions())
        {
            if (!util::PathExists(userCompositesDir / (def.id + ".json")))
            {
                continue;
            }

            CompositeEffectDefinition copy = def;

            if (healGraph(copy.innerGraph))
            {
                updatedDefs.push_back(std::move(copy));
            }
        }

        for (const auto& def : updatedDefs)
        {
            if (mCompositeLibrary.SaveDefinition(def, userCompositesDir))
            {
                mCompositeLibrary.AddDefinition(def);
                ++healedComposites;
                runningNeedsRebuild = true;
            }
        }
    }

    // 7. Global chain graphs.
    {
        auto globalConfig = mPresetMixer.GetGlobalChainConfig();
        const bool preHealed = healGraph(globalConfig.preChainGraph);
        const bool postHealed = healGraph(globalConfig.postChainGraph);

        if (preHealed || postHealed)
        {
            mPresetMixer.MarkGlobalChainForRebuild();
            mPresetMixer.PrepareGlobalChainSwap(globalConfig);
            {
                std::lock_guard<std::mutex> lock(mDSPMutex);
                mPresetMixer.CommitGlobalChainSwap();
            }
            UpdateHostLatency();
        }
        else if (GraphReferencesAnyLibraryKey(globalConfig.preChainGraph, healedLibraryKeys) ||
                 GraphReferencesAnyLibraryKey(globalConfig.postChainGraph, healedLibraryKeys))
        {
            runningNeedsRebuild = true;
        }
    }

    if (healedResources > 0 || healedPresets > 0 || healedEffectPresets > 0 || healedComposites > 0)
    {
        InvalidateResourceUsageIndex();
    }

    if (healedResources > 0)
    {
        TouchSharedSyncState({"resourceLibrary"});
        SendResourceLibraryToUI(false);
    }

    if (healedPresets > 0)
    {
        TouchSharedSyncState({"presets"});
    }

    if (runningNeedsRebuild)
    {
        RebuildRunningSlotsAndGlobalChain();
    }

    if (healedResources > 0 || healedPresets > 0 || activeChanged || runningNeedsRebuild)
    {
        BroadcastState();
    }

    if (healedResources > 0 || healedPresets > 0 || healedEffectPresets > 0 || healedComposites > 0)
    {
        AppendSessionLog("Auto-healed references from local index: " + std::to_string(healedResources) +
                         " library resource(s), " + std::to_string(healedPresets) + " preset(s), " +
                         std::to_string(healedEffectPresets) + " effect preset(s), " +
                         std::to_string(healedComposites) + " composite(s)");
    }
}
} // namespace guitarfx
