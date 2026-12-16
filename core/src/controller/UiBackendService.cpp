#include "controller/UiBackendService.h"
#include "config/AppConfig.generated.h"

#include "MessageHandlerRegistry.h"
#include "automation/AutomationSlotTable.h"
#include "controller/PracticeToolService.h"
#include "controller/internal/ResourceTagSupport.h"
#include "presets/PresetInspect.h"
#include "presets/PresetStorage.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cctype>
#include <map>
#include <random>
#include <set>
#include <unordered_map>
#include <unordered_set>

namespace guitarfx
{
namespace
{
constexpr const char* kSavedFiltersSettingKey = settings::kResourcesSavedFilters;
constexpr const char* kPracticeProjectsSettingKey = settings::kPracticeToolProjects;
constexpr const char* kPracticeLoopsSettingKey = settings::kPracticeToolLoops;
constexpr const char* kScaleProgressionsSettingKey = settings::kScaleGuideProgressions;
constexpr int kBackendMaxCustomSlots = 16;
constexpr int kBackendMaxPresetSlots = 16;
constexpr int kMaxPracticeProjects = 200;
constexpr int kMaxPracticeLinks = 30;

std::optional<LibraryResource> FindResourceById(const ResourceLibrary& lib, const std::string& id)
{
    for (const char* t : {"nam", "ir", "wasm"})
    {
        if (auto res = lib.LookupResource(t, id))
        {
            return res;
        }
    }

    for (const auto& res : lib.GetAllResources())
    {
        if (res.id == id)
        {
            return res;
        }
    }

    return std::nullopt;
}

std::string MakeUniqueId(const std::string& prefix)
{
    const auto nowMs =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();
    static thread_local std::mt19937_64 rng{std::random_device{}()};
    const auto suffix = static_cast<unsigned long long>(rng() & 0xFFFFFFULL);
    return prefix + "-" + std::to_string(nowMs) + "-" + std::to_string(suffix);
}

std::string CanonicalTagGroupKey(const std::string& tag)
{
    std::string out;

    for (const char c : tag)
    {
        if (std::isalnum(static_cast<unsigned char>(c)))
        {
            out += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        }
    }

    if (out.size() > 3 && out.back() == 's' && out[out.size() - 2] != 's')
    {
        out.pop_back();
    }

    return out;
}

bool AllowsPresetMappingAddress(const std::string& address)
{
    return address.rfind("node.", 0) == 0 || address == "global.inputGain" || address == "global.outputGain" ||
           address == "global.outputVolume" || address == "global.noiseGate.threshold";
}

std::string NextAvailableSlotId(const nlohmann::json& slots, const std::string& prefix, int limit)
{
    std::unordered_set<std::string> used;

    if (slots.is_array())
    {
        for (const auto& s : slots)
        {
            if (s.is_object())
            {
                used.insert(s.value("slotId", ""));
            }
        }
    }

    for (int i = 1; i <= limit * 4; ++i)
    {
        const std::string candidate = prefix + "." + std::to_string(i);

        if (!used.contains(candidate))
        {
            return candidate;
        }
    }

    return prefix + "." + MakeUniqueId("s");
}
} // namespace

UiBackendService::UiBackendService(Callbacks callbacks) : mCallbacks(std::move(callbacks))
{
}

void UiBackendService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("validatePreset", [this](const nlohmann::json& msg) { HandleValidatePreset(msg); });
    registry.Register("cleanupPreset", [this](const nlohmann::json& msg) { HandleCleanupPreset(msg); });
    registry.Register("duplicatePreset", [this](const nlohmann::json& msg) { HandleDuplicatePreset(msg); });
    registry.Register("getResourceTagFacets", [this](const nlohmann::json& msg) { HandleGetResourceTagFacets(msg); });
    registry.Register("saveResourceFilter", [this](const nlohmann::json& msg) { HandleSaveResourceFilter(msg); });
    registry.Register("deleteResourceFilter", [this](const nlohmann::json& msg) { HandleDeleteResourceFilter(msg); });
    registry.Register("deleteResourceGroup", [this](const nlohmann::json& msg) { HandleDeleteResourceGroup(msg); });
    registry.Register("armControlMidiLearn", [this](const nlohmann::json& msg) { HandleArmControlMidiLearn(msg); });
    registry.Register("clearControlMidiLearn", [this](const nlohmann::json& msg) { HandleClearControlMidiLearn(msg); });
    registry.Register("practiceProjectAction", [this](const nlohmann::json& msg) { HandlePracticeProjectAction(msg); });
    registry.Register("scaleGuideProgressionAction",
                      [this](const nlohmann::json& msg) { HandleScaleGuideProgressionAction(msg); });
}

void UiBackendService::HandleValidatePreset(const nlohmann::json& msg)
{
    nlohmann::json presetJson;

    if (msg.contains("preset") && msg["preset"].is_object())
    {
        presetJson = msg["preset"];
    }
    else if (mCallbacks.getActivePreset)
    {
        if (const auto active = mCallbacks.getActivePreset())
        {
            presetJson = InspectablePresetJson(*active);
        }
    }

    const auto errors = ValidatePresetJson(presetJson);
    nlohmann::json reply{
        {"type", "presetValidationResult"},
        {"valid", errors.empty()},
        {"errors", errors},
        {"json", presetJson},
    };

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendService::HandleCleanupPreset(const nlohmann::json& msg)
{
    nlohmann::json presetJson;

    if (msg.contains("preset") && msg["preset"].is_object())
    {
        presetJson = msg["preset"];
    }
    else if (mCallbacks.getActivePreset)
    {
        if (const auto active = mCallbacks.getActivePreset())
        {
            presetJson = InspectablePresetJson(*active);
        }
    }

    const auto cleanup = CleanupPresetJson(presetJson);
    const auto report = CleanupReport(cleanup);
    nlohmann::json reply{
        {"type", "presetCleanupResult"},
        {"cleaned", cleanup.cleaned},
        {"removedKeys", cleanup.removedKeys},
        {"normalizedAliases", cleanup.normalizedAliases},
        {"removedGlobalEq", cleanup.removedGlobalEq},
        {"report", report},
    };

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendService::HandleDuplicatePreset(const nlohmann::json& msg)
{
    const std::string sourceId = msg.value("presetId", "");

    if (sourceId.empty() || !mCallbacks.loadPresetById || !mCallbacks.saveNewPreset)
    {
        if (mCallbacks.reportError)
        {
            mCallbacks.reportError(Tr("engine.duplicatePresetFailed"), Tr("presets.missingPresetId"));
        }

        return;
    }

    auto presetOpt = mCallbacks.loadPresetById(sourceId);

    if (!presetOpt)
    {
        if (mCallbacks.reportError)
        {
            mCallbacks.reportError(Tr("engine.duplicatePresetFailed"),
                                   Tr("engine.presetNotFound2", {{"value", sourceId}}));
        }

        return;
    }

    Preset copy = std::move(*presetOpt);
    copy.id = MakeUniqueId("preset");
    const std::string requestedName = controller_detail::TrimWhitespace(msg.value("name", ""));
    copy.name = requestedName.empty() ? (copy.name + " (Copy)") : requestedName;
    const std::string folderId = msg.value("folderId", "");

    if (!mCallbacks.saveNewPreset(copy, folderId))
    {
        if (mCallbacks.reportError)
        {
            mCallbacks.reportError(Tr("engine.duplicatePresetFailed"), Tr("engine.couldNotSaveDuplicatedPreset"));
        }

        return;
    }

    if (mCallbacks.broadcastPresetsAndFolders)
    {
        mCallbacks.broadcastPresetsAndFolders();
    }

    nlohmann::json reply{
        {"type", "presetDuplicated"}, {"sourcePresetId", sourceId}, {"presetId", copy.id},
        {"name", copy.name},          {"folderId", folderId},
    };

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendService::HandleGetResourceTagFacets(const nlohmann::json& msg)
{
    if (!mCallbacks.getResourceLibrary)
    {
        return;
    }

    auto& lib = mCallbacks.getResourceLibrary();
    std::map<std::string, std::pair<std::string, int>> tagStats; // norm -> (display, count)
    const auto addCount = [&](const std::string& raw, int delta) {
        const auto trimmed = controller_detail::TrimWhitespace(raw);
        const auto norm = controller_detail::NormalizeTagKey(trimmed);

        if (norm.empty())
        {
            return;
        }

        auto& slot = tagStats[norm];

        if (slot.first.empty() || delta > slot.second)
        {
            slot.first = trimmed;
        }

        slot.second += delta;
    };

    const std::string filterType = msg.is_object() ? msg.value("resourceType", "") : std::string{};

    if (mCallbacks.getLocalResourceIndex)
    {
        auto& idx = mCallbacks.getLocalResourceIndex();

        if (idx.IsOpen())
        {
            storage::LocalIndexLibraryLookup lookup;

            for (const auto& res : lib.GetAllResources())
            {
                if (!filterType.empty() && filterType != "all" && res.type != filterType)
                {
                    continue;
                }

                const std::size_t idxPos = lookup.entries.size();
                storage::LocalIndexLibraryEntryInfo le;
                le.id = res.id;
                le.resourceType = res.type;
                le.category = res.category;
                le.tags = controller_detail::CollectEffectiveTags(res);
                lookup.entryIndexById[res.id] = idxPos;
                lookup.entries.push_back(std::move(le));

                if (const auto it = res.metadata.find("contentHash"); it != res.metadata.end() && !it->second.empty())
                {
                    lookup.idByContentHash[it->second] = res.id;
                }

                if (!res.filePath.empty())
                {
                    lookup.idByPath[storage::NormalizeIndexPath(res.filePath)] = res.id;
                }
            }

            const auto facets = idx.GetAggregatedFacets(lookup);
            const auto& pairs = filterType == "nam"  ? facets.namTagCounts
                                : filterType == "ir" ? facets.irTagCounts
                                                     : facets.tagCounts;

            for (const auto& [tag, count] : pairs)
            {
                addCount(tag, count);
            }
        }
    }

    if (tagStats.empty())
    {
        for (const auto& res : lib.GetAllResources())
        {
            if (!filterType.empty() && filterType != "all" && res.type != filterType)
            {
                continue;
            }

            for (const auto& tag : controller_detail::CollectEffectiveTags(res))
            {
                addCount(tag, 1);
            }
        }
    }

    std::vector<std::pair<std::string, int>> sorted;
    sorted.reserve(tagStats.size());

    for (const auto& [_, entry] : tagStats)
    {
        sorted.push_back(entry);
    }

    std::sort(sorted.begin(), sorted.end(), [](const auto& a, const auto& b) {
        if (a.second != b.second)
        {
            return a.second > b.second;
        }

        return controller_detail::NormalizeTagKey(a.first) < controller_detail::NormalizeTagKey(b.first);
    });

    // Near-duplicate tag merge suggestions (differing only in separators, case, or trailing 's').
    std::map<std::string, std::vector<std::pair<std::string, int>>> groups;

    for (const auto& item : sorted)
    {
        const auto key = CanonicalTagGroupKey(item.first);

        if (!key.empty())
        {
            groups[key].push_back(item);
        }
    }

    nlohmann::json tagsJson = nlohmann::json::array();

    for (const auto& [tag, count] : sorted)
    {
        tagsJson.push_back({{"tag", tag}, {"count", count}});
    }

    nlohmann::json mergesJson = nlohmann::json::array();

    for (const auto& [_, variants] : groups)
    {
        if (variants.size() < 2)
        {
            continue;
        }

        nlohmann::json varsJson = nlohmann::json::array();

        for (const auto& [tag, count] : variants)
        {
            varsJson.push_back({{"tag", tag}, {"count", count}});
        }

        mergesJson.push_back({{"canonical", variants.front().first}, {"variants", std::move(varsJson)}});
    }

    nlohmann::json reply{
        {"type", "resourceTagFacets"},
        {"resourceType", filterType},
        {"tags", std::move(tagsJson)},
        {"mergeSuggestions", std::move(mergesJson)},
    };

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendService::HandleSaveResourceFilter(const nlohmann::json& msg)
{
    if (!mCallbacks.readSetting || !mCallbacks.writeSetting)
    {
        return;
    }

    const nlohmann::json filterObj = msg.contains("filter") && msg["filter"].is_object() ? msg["filter"] : msg;
    const std::string name = controller_detail::TrimWhitespace(filterObj.value("name", ""));

    if (name.empty())
    {
        return;
    }

    std::string id = controller_detail::TrimWhitespace(filterObj.value("id", ""));

    if (id.empty())
    {
        id = MakeUniqueId("rf");
    }

    nlohmann::json entry = filterObj;
    entry["id"] = id;
    entry["name"] = name;
    entry.erase("type");
    entry.erase("requestId");

    nlohmann::json list = nlohmann::json::array();

    if (const auto existing = mCallbacks.readSetting(kSavedFiltersSettingKey); existing && existing->is_array())
    {
        list = *existing;
    }

    bool replaced = false;

    for (auto& item : list)
    {
        if (item.is_object() && item.value("id", "") == id)
        {
            item = entry;
            replaced = true;
            break;
        }
    }

    if (!replaced)
    {
        list.push_back(entry);
    }

    mCallbacks.writeSetting(kSavedFiltersSettingKey, list);
}

void UiBackendService::HandleDeleteResourceFilter(const nlohmann::json& msg)
{
    if (!mCallbacks.readSetting || !mCallbacks.writeSetting)
    {
        return;
    }

    const std::string id = controller_detail::TrimWhitespace(msg.value("id", ""));

    if (id.empty())
    {
        return;
    }

    const auto existing = mCallbacks.readSetting(kSavedFiltersSettingKey);

    if (!existing || !existing->is_array())
    {
        return;
    }

    nlohmann::json next = nlohmann::json::array();

    for (const auto& item : *existing)
    {
        if (!item.is_object() || item.value("id", "") != id)
        {
            next.push_back(item);
        }
    }

    mCallbacks.writeSetting(kSavedFiltersSettingKey, next);
}

void UiBackendService::HandleDeleteResourceGroup(const nlohmann::json& msg)
{
    if (!mCallbacks.getResourceLibrary || !mCallbacks.removeResourceById)
    {
        return;
    }

    std::vector<std::string> candidateIds;

    if (msg.contains("resourceIds") && msg["resourceIds"].is_array())
    {
        for (const auto& v : msg["resourceIds"])
        {
            if (v.is_string() && !v.get<std::string>().empty())
            {
                candidateIds.push_back(v.get<std::string>());
            }
        }
    }

    const std::string toneId = controller_detail::TrimWhitespace(msg.value("toneId", ""));

    if (candidateIds.empty() && !toneId.empty())
    {
        for (const auto& res : mCallbacks.getResourceLibrary().GetAllResources())
        {
            const auto it = res.metadata.find("toneId");

            if (it != res.metadata.end() && it->second == toneId)
            {
                candidateIds.push_back(res.id);
            }
        }
    }

    int deletedCount = 0;
    std::vector<std::string> skippedNames;

    for (const auto& id : candidateIds)
    {
        const bool inUse = mCallbacks.isResourceInUse && mCallbacks.isResourceInUse(id);

        if (inUse)
        {
            if (const auto res = FindResourceById(mCallbacks.getResourceLibrary(), id))
            {
                skippedNames.push_back(res->name.empty() ? id : res->name);
            }
            else
            {
                skippedNames.push_back(id);
            }

            continue;
        }

        if (mCallbacks.removeResourceById(id))
        {
            ++deletedCount;
        }
    }

    if (deletedCount > 0 && mCallbacks.broadcastResourceLibrary)
    {
        mCallbacks.broadcastResourceLibrary();
    }

    nlohmann::json reply{
        {"type", "resourceGroupDeleted"},
        {"deletedCount", deletedCount},
        {"skippedInUseCount", static_cast<int>(skippedNames.size())},
        {"skippedNames", skippedNames},
    };

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}
} // namespace guitarfx
