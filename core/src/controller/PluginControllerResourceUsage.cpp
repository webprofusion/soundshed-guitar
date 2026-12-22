/**
 * PluginControllerResourceUsage.cpp - What uses a library resource, and deleting the ones nothing
 * does.
 *
 * Deleting a resource is gated on nothing still referencing it: no preset, effect preset, blend,
 * composite, custom effect or global chain. The usage index answers that without reading every
 * preset from disk on each query.
 */

#include "PluginController.h"

#include "controller/internal/BlendSupport.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/PresetArchiveSupport.h"
#include "i18n/Strings.h"
#include "presets/PresetStorage.h"
#include "resources/ResourceLibrary.h"
#include "util/LongPath.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <filesystem>
#include <functional>
#include <optional>
#include <string>
#include <unordered_set>
#include <utility>
#include <vector>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
/// Calls fn(ref) for each library reference the graph's nodes hold.
template <typename Fn> void ForEachLibraryRef(const SignalGraph& graph, Fn&& fn)
{
    for (const auto& node : graph.nodes)
    {
        for (const auto& ref : node.resources)
        {
            if (ref.IsLibraryRef())
            {
                fn(ref);
            }
        }
    }
}

/// The same across every graph the preset carries, scenes included.
template <typename Fn> void ForEachLibraryRef(const Preset& preset, Fn&& fn)
{
    ForEachPresetGraph(preset, [&](const SignalGraph& graph) { ForEachLibraryRef(graph, fn); });
}

std::string ResourceKey(const std::string& type, const std::string& id)
{
    return type + ":" + id;
}

std::string NameOrId(const std::string& name, const std::string& id, const char* fallback)
{
    return !name.empty() ? name : !id.empty() ? id : fallback;
}

/// How a refusal words a kind of use: "Used by <label>: <name>".
std::string ResourceUseLabel(const std::string& kind)
{
    if (kind == "effectPreset")
    {
        return Tr("engine.useEffectPreset");
    }

    if (kind == "customEffect")
    {
        return Tr("engine.useCustomEffect");
    }

    if (kind == "globalChain")
    {
        return Tr("engine.useGlobalChain");
    }

    if (kind == "blend")
    {
        return Tr("engine.useBlend");
    }

    return kind == "preset" ? Tr("toneSharing.presetLower") : kind;
}

/// What uses a resource, as a delete refusal and a usage answer both report it. presetName and
/// blendName were the only fields before the other kinds were checked, and older UIs read them.
void AddResourceUseFields(nlohmann::json& msg, const std::string& kind, const std::string& name)
{
    msg["detail"] = Tr("engine.usedBy", {{"kind", ResourceUseLabel(kind)}, {"name", name}});
    msg["usageKind"] = kind;
    msg["usageName"] = name;

    if (kind == "preset")
    {
        msg["presetName"] = name;
    }
    else if (kind == "blend")
    {
        msg["blendName"] = name;
    }
}
} // namespace

void PluginController::HandleDeleteLibraryResourceRequest(const nlohmann::json& payload)
{
    const std::string resourceType = payload.value("resourceType", "");
    const std::string resourceId = payload.value("resourceId", "");

    if (resourceType.empty() || resourceId.empty())
    {
        SendMessageToUI(nlohmann::json{{"type", "resourceDeleteFailed"},
                                       {"message", Tr("library.resourceDeleteFailed")},
                                       {"detail", Tr("engine.missingResourceId")}}
                            .dump());
        return;
    }

    // Exactly this id. LookupResource falls back to fuzzy matches (the part after "__", or any id
    // ending "__<suffix>"), so a second delete of an id already gone found another resource,
    // checked the gone one's uses, and deleted the other's file, leaving its entry pointing at
    // nothing.
    const auto resourceOpt = mResourceLibrary.LookupResource(resourceType, resourceId);

    if (!resourceOpt || resourceOpt->id != resourceId)
    {
        SendMessageToUI(nlohmann::json{{"type", "resourceDeleteFailed"},
                                       {"message", Tr("library.resourceDeleteFailed")},
                                       {"detail", Tr("engine.resourceNotFound")}}
                            .dump());
        return;
    }

    // Stored presets and effect presets are read fresh rather than from the usage index: the
    // file cannot come back, and the index can miss what another instance saved moments ago.
    if (const auto use = FindFirstResourceUse(resourceType, resourceId, StoredUseSource::Fresh))
    {
        nlohmann::json msg = {{"type", "resourceDeleteFailed"},
                              {"message", Tr("engine.resourceIsInUse")},
                              {"resourceType", resourceType},
                              {"id", resourceId}};
        AddResourceUseFields(msg, use->kind, use->name);
        SendMessageToUI(msg.dump());
        return;
    }

    const auto settingsResourcesDir = GetEffectiveSettingsDirectory() / "resources" / "content";
    const auto isUnderDirectory = [](const std::filesystem::path& candidate, const std::filesystem::path& base) {
        std::error_code ec;
        auto nc = std::filesystem::weakly_canonical(candidate, ec);

        if (ec)
        {
            return false;
        }

        auto nb = std::filesystem::weakly_canonical(base, ec);

        if (ec)
        {
            return false;
        }

        auto bi = nb.begin();
        auto ci = nc.begin();

        for (; bi != nb.end(); ++bi, ++ci)
        {
            if (ci == nc.end() || *bi != *ci)
            {
                return false;
            }
        }

        return true;
    };

    const std::filesystem::path resourcePath = resourceOpt->filePath;
    const bool shouldDeleteFile = !resourcePath.empty() && isUnderDirectory(resourcePath, settingsResourcesDir);

    if (shouldDeleteFile)
    {
        std::error_code ec;
        std::filesystem::remove(util::LongPathSafe(resourcePath), ec);

        if (ec)
        {
            SendMessageToUI(nlohmann::json{
                {"type", "resourceDeleteFailed"},
                {"message", Tr("library.resourceDeleteFailed")},
                {"detail", Tr("engine.failedToDeleteStoredFile", {{"resourcePath", util::PathToUtf8(resourcePath)}})}}
                                .dump());
            return;
        }
    }

    RemoveUserLibraryResource(resourceType, resourceId);
    BroadcastState();
    TouchSharedSyncState({"resourceLibrary"});

    SendMessageToUI(
        nlohmann::json{{"type", "resourceRemoved"}, {"resourceType", resourceType}, {"id", resourceId}}.dump());
}

std::optional<PluginController::ResourceUse> PluginController::FindFirstResourceUse(const std::string& resourceType,
                                                                                    const std::string& resourceId,
                                                                                    StoredUseSource storedUses) const
{
    const std::string wanted = ResourceKey(resourceType, resourceId);
    std::optional<ResourceUse> first;

    ForEachResourceUse(storedUses, [&](const std::string& key, const ResourceUse& use) {
        if (!first && key == wanted)
        {
            first = use;
        }
    });

    return first;
}

void PluginController::EnsureResourceUsageDiskIndex() const
{
    if (mResourceUsageDiskIndexValid)
    {
        return;
    }

    mResourceUsageDiskIndex.clear();

    ForEachStoredResourceUse([this](const std::string& key, const ResourceUse& use) {
        auto& list = mResourceUsageDiskIndex[key];
        const bool exists = std::any_of(list.begin(), list.end(), [&](const ResourceUse& existing) {
            return existing.kind == use.kind && existing.id == use.id && existing.name == use.name;
        });

        if (!exists)
        {
            list.push_back(use);
        }
    });

    mResourceUsageDiskIndexValid = true;
}

void PluginController::InvalidateResourceUsageIndex()
{
    mResourceUsageDiskIndexValid = false;
    mResourceUsageDiskIndex.clear();
}

void PluginController::ForEachStoredPreset(const std::function<void(const Preset&)>& visit) const
{
    for (const auto& preset : LoadAllUserPresets())
    {
        visit(preset);
    }

    const auto factoryDir = ResolveFactoryPresetDirectory(mHost, mResourceRoot);

    if (std::filesystem::exists(factoryDir))
    {
        for (const auto& preset : PresetStorage::LoadAllFromDirectory(factoryDir))
        {
            visit(preset);
        }
    }

    for (const auto& [_, preset] : mFactoryArchivePresets)
    {
        visit(preset);
    }
}

void PluginController::ForEachStoredResourceUse(
    const std::function<void(const std::string& key, const ResourceUse& use)>& visit) const
{
    ForEachStoredPreset([&](const Preset& preset) {
        const ResourceUse use{"preset", NameOrId(preset.name, preset.id, "Unnamed preset"), preset.id, {}};
        ForEachLibraryRef(preset,
                          [&](const ResourceRef& ref) { visit(ResourceKey(ref.resourceType, ref.resourceId), use); });
    });

    ForEachEffectPresetResourceRef([&](const ResourceRef& ref, const std::string& presetName,
                                       const std::string& presetId, const std::string& effectType) {
        if (ref.IsLibraryRef())
        {
            visit(ResourceKey(ref.resourceType, ref.resourceId),
                  ResourceUse{"effectPreset", presetName, presetId, effectType});
        }
    });
}

void PluginController::ForEachResourceUse(
    StoredUseSource storedUses, const std::function<void(const std::string& key, const ResourceUse& use)>& visit) const
{
    const auto visitGraph = [&](const SignalGraph& graph, const ResourceUse& use) {
        ForEachLibraryRef(graph,
                          [&](const ResourceRef& ref) { visit(ResourceKey(ref.resourceType, ref.resourceId), use); });
    };
    const auto visitPreset = [&](const Preset& preset) {
        const ResourceUse use{"preset", NameOrId(preset.name, preset.id, "Unnamed preset"), preset.id, {}};
        ForEachLibraryRef(preset,
                          [&](const ResourceRef& ref) { visit(ResourceKey(ref.resourceType, ref.resourceId), use); });
    };

    if (mActivePreset)
    {
        visitPreset(*mActivePreset);
    }

    // A Multi-Rig slot can be playing a preset that was never saved, or has since been deleted.
    for (const auto& [_, presetJson] : mMixerPresetJsonCache)
    {
        if (const auto preset = PresetStorage::DeserializeFromJson(presetJson))
        {
            visitPreset(*preset);
        }
    }

    if (storedUses == StoredUseSource::Fresh)
    {
        ForEachStoredResourceUse(visit);
    }
    else
    {
        EnsureResourceUsageDiskIndex();

        for (const auto& [key, uses] : mResourceUsageDiskIndex)
        {
            for (const auto& use : uses)
            {
                visit(key, use);
            }
        }
    }

    // Presets name a blend node's blend, not its models.
    if (mBlendLibrary.is_array())
    {
        for (const auto& blend : mBlendLibrary)
        {
            const std::string blendId = blend.value("id", "");
            const ResourceUse use{"blend", NameOrId(blend.value("name", ""), blendId, "Unnamed blend"), blendId, {}};

            for (const auto& modelId : CollectBlendModelIds(blend))
            {
                visit(ResourceKey("nam", modelId), use);
            }
        }
    }

    for (const auto& definition : mCompositeLibrary.GetAllDefinitions())
    {
        visitGraph(definition.innerGraph,
                   {"composite", NameOrId(definition.name, definition.id, "Unnamed composite"), definition.id, {}});
    }

    for (const auto& entry : mCustomEffectLibrary.GetAllEntries())
    {
        if (!entry.moduleResourceType.empty() && !entry.moduleResourceId.empty())
        {
            visit(ResourceKey(entry.moduleResourceType, entry.moduleResourceId),
                  {"customEffect", NameOrId(entry.name, entry.id, "Unnamed custom effect"), entry.id, {}});
        }
    }

    const auto& globalChain = mPresetMixer.GetGlobalChainConfig();
    visitGraph(globalChain.preChainGraph, {"globalChain", "pre-chain", "pre-chain", {}});
    visitGraph(globalChain.postChainGraph, {"globalChain", "post-chain", "post-chain", {}});
}

std::unordered_set<std::string> PluginController::CollectResourceKeysInUse() const
{
    std::unordered_set<std::string> keys;
    ForEachResourceUse(StoredUseSource::Fresh, [&](const std::string& key, const ResourceUse&) { keys.insert(key); });
    return keys;
}

void PluginController::HandleQueryResourceUsageRequest(const nlohmann::json& payload)
{
    const std::string resourceType = payload.value("resourceType", "");
    const std::string resourceId = payload.value("resourceId", "");

    if (resourceType.empty() || resourceId.empty())
    {
        SendMessageToUI(nlohmann::json{
            {"type", "resourceUsageInfo"}, {"resourceType", resourceType}, {"id", resourceId}, {"inUse", false}}
                            .dump());
        return;
    }

    // Collect all deduplicated uses from the usage index (plus live in-memory state).
    const std::string wanted = ResourceKey(resourceType, resourceId);
    std::vector<ResourceUse> uses;
    ForEachResourceUse(StoredUseSource::UsageIndex, [&](const std::string& key, const ResourceUse& use) {
        if (key != wanted)
        {
            return;
        }

        const bool seen = std::any_of(uses.begin(), uses.end(), [&](const ResourceUse& existing) {
            return existing.kind == use.kind && existing.id == use.id && existing.name == use.name;
        });

        if (!seen)
        {
            uses.push_back(use);
        }
    });

    nlohmann::json usesJson = nlohmann::json::array();

    for (const auto& u : uses)
    {
        nlohmann::json item = {{"kind", u.kind}, {"id", u.id}, {"name", u.name}};

        if (!u.effectType.empty())
        {
            item["effectType"] = u.effectType;
        }

        usesJson.push_back(std::move(item));
    }

    nlohmann::json msg = {{"type", "resourceUsageInfo"},
                          {"resourceType", resourceType},
                          {"id", resourceId},
                          {"inUse", !uses.empty()},
                          {"presetName", ""},
                          {"blendName", ""},
                          {"usageKind", ""},
                          {"usageName", ""},
                          {"detail", ""},
                          {"uses", std::move(usesJson)}};

    if (!uses.empty())
    {
        AddResourceUseFields(msg, uses.front().kind, uses.front().name);
    }

    SendMessageToUI(msg.dump());
}

void PluginController::HandleCleanupResourceLibraryRequest(const nlohmann::json& payload)
{
    const nlohmann::json resources = payload.value("resources", nlohmann::json::array());
    const std::string scope = payload.value("scope", "all");
    const bool removeFiles = payload.value("removeFiles", true);

    if (!resources.is_array())
    {
        ReportErrorToUI(Tr("engine.cleanupFailed"), Tr("engine.missingResourceList"));
        return;
    }

    const auto resourceFilesDir = ResolveResourcesRoot() / "content";
    const auto usedKeys = CollectResourceKeysInUse();

    auto isScopeMatch = [&](const std::string& type) { return scope == "all" || scope == type; };

    auto isUnderDirectory = [](const std::filesystem::path& candidate, const std::filesystem::path& base) {
        std::error_code ec;
        auto nc = std::filesystem::weakly_canonical(candidate, ec);

        if (ec)
        {
            return false;
        }

        auto nb = std::filesystem::weakly_canonical(base, ec);

        if (ec)
        {
            return false;
        }

        auto bi = nb.begin();
        auto ci = nc.begin();

        for (; bi != nb.end(); ++bi, ++ci)
        {
            if (ci == nc.end() || *bi != *ci)
            {
                return false;
            }
        }

        return true;
    };

    std::size_t removed = 0, skipped = 0, skippedUsed = 0;

    for (const auto& item : resources)
    {
        if (!item.is_object())
        {
            ++skipped;
            continue;
        }

        const std::string t = item.value("type", ""), i = item.value("id", "");

        if (t.empty() || i.empty())
        {
            ++skipped;
            continue;
        }

        if (!isScopeMatch(t))
        {
            continue;
        }

        if (usedKeys.contains(ResourceKey(t, i)))
        {
            ++skippedUsed;
            continue;
        }

        // Exactly this id, as a single delete takes it: a fuzzy match is another resource.
        const auto resourceOpt = mResourceLibrary.LookupResource(t, i);

        if (!resourceOpt || resourceOpt->id != i)
        {
            ++skipped;
            continue;
        }

        // The store is the library's only persistence, so a row there is what makes an entry
        // the user's. One held only in memory, such as a preset archive session's, is not.
        const bool isUserEntry = Store().Has(storage::ItemType::kResource, ResourceLibrary::MakeStoreId(t, i));
        const bool isUserFile =
            !resourceOpt->filePath.empty() && isUnderDirectory(resourceOpt->filePath, resourceFilesDir);

        if (!isUserEntry && !isUserFile)
        {
            ++skipped;
            continue;
        }

        // The file before the entry, as a single delete does: a file that cannot go keeps its
        // entry, rather than being left in the content folder with nothing pointing at it.
        if (removeFiles && isUserFile)
        {
            std::error_code ec;
            std::filesystem::remove(util::LongPathSafe(resourceOpt->filePath), ec);

            if (ec)
            {
                AppendSessionLog("Resource cleanup could not delete " + util::PathToUtf8(resourceOpt->filePath) + ": " +
                                 ec.message());
                ++skipped;
                continue;
            }
        }

        // From the store as well as memory, or it is back at the next start.
        RemoveUserLibraryResource(t, i);
        ++removed;
    }

    if (removed > 0)
    {
        TouchSharedSyncState({"resourceLibrary"});
    }

    BroadcastState();
    nlohmann::json msg;
    msg["type"] = "resourceCleanupResult";
    msg["requested"] = resources.size();
    msg["removed"] = removed;
    msg["skipped"] = skipped;
    msg["skippedUsed"] = skippedUsed;
    SendMessageToUI(msg.dump());
}
} // namespace guitarfx
