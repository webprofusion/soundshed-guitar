/**
 * PluginControllerLocalIndex.cpp - The local folder index as the UI sees it: searching it, and
 * editing the names, categories and tags it keeps for indexed files.
 *
 * The index itself is storage::LocalResourceIndex, and LocalFolderIndexer keeps it up to date.
 * What is added here is the resource library: a search says which files are already in it and
 * can filter on that, and an edit to an indexed file is copied to its library entry.
 */

#include "PluginController.h"

#include "config/AppConfig.generated.h"
#include "controller/LocalFolderIndexer.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/IrResourceCategory.h"
#include "controller/internal/ResourceTagSupport.h"
#include "models/ContentHash.h"
#include "resources/ResourceLibrary.h"
#include "storage/LocalResourceIndex.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <optional>
#include <string>
#include <unordered_set>
#include <vector>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
/// The library as a search of the index (and aggregated facets) needs it: which files are in it,
/// by path and by content, which entries are starred, and each "nam"/"ir" entry's category & tags.
storage::LocalIndexLibraryLookup BuildLibraryLookup(const ResourceLibrary& library, const nlohmann::json& appSettings)
{
    storage::LocalIndexLibraryLookup lookup;

    for (const auto& [path, id] : library.GetResourcePathIndex())
    {
        lookup.idByPath.emplace(storage::NormalizeIndexPath(path), id);
    }

    for (const auto& [hash, id] : library.GetResourceContentHashIndex())
    {
        if (!hash.empty())
        {
            lookup.idByContentHash.emplace(hash, id);
        }
    }

    for (const auto& res : library.GetAllResources())
    {
        if (res.type != "nam" && res.type != "ir")
        {
            continue;
        }

        const std::size_t idx = lookup.entries.size();
        lookup.entryIndexById.emplace(res.id, idx);
        lookup.entries.push_back({res.id, res.type, res.category, CollectEffectiveTags(res)});
    }

    if (const auto favorites = appSettings.find(settings::kResourcesFavorites);
        favorites != appSettings.end() && favorites->is_array())
    {
        for (const auto& id : *favorites)
        {
            if (id.is_string())
            {
                lookup.favoriteIds.insert(id.get<std::string>());
            }
        }
    }

    return lookup;
}

nlohmann::json TagCountsToJson(const std::vector<std::pair<std::string, int>>& counts)
{
    nlohmann::json arr = nlohmann::json::array();

    for (const auto& [tag, count] : counts)
    {
        arr.push_back(nlohmann::json::array({tag, count}));
    }

    return arr;
}

/// One row of "localIndexResults": the file at the row's location, with what the index knows of
/// the entry it belongs to.
nlohmann::json LocalIndexRowToJson(const storage::LocalIndexQueryRow& row)
{
    const auto& entry = row.entry;
    const auto& primary = entry.locations[row.primaryLocation];

    nlohmann::json file;
    file["name"] = primary.fileName;
    file["path"] = primary.displayPath;
    file["resourceType"] = entry.resourceType;
    file["sizeBytes"] = static_cast<std::uint64_t>(std::max<std::int64_t>(0, primary.sizeBytes));
    file["mtimeNs"] = primary.mtimeNs;
    file["indexEntryId"] = entry.id;
    file["contentHash"] = entry.contentHash;
    file["indexStatus"] = primary.status;

    if (auto shownName = storage::DisplayNameForLocation(entry, primary); !shownName.empty())
    {
        file["displayName"] = std::move(shownName);
    }

    if (!entry.category.empty())
    {
        file["category"] = entry.category;
    }

    if (row.presentCount > 1)
    {
        file["duplicateCount"] = row.presentCount;
    }

    if (primary.status == "missing" && row.presentCount > 0)
    {
        file["movedOrHasOtherCopy"] = true;
    }

    nlohmann::json others = nlohmann::json::array();

    for (std::size_t i = 0; i < entry.locations.size(); ++i)
    {
        if (i != row.primaryLocation)
        {
            others.push_back(entry.locations[i].displayPath);
        }
    }

    if (!others.empty())
    {
        file["otherLocations"] = std::move(others);
    }

    if (entry.externalMetadata.is_object() && !entry.externalMetadata.empty())
    {
        file["externalMetadata"] = entry.externalMetadata;
    }

    if (!entry.tags.empty())
    {
        file["tags"] = entry.tags;
    }

    file["metadata"] = entry.fileMetadata.is_object() ? entry.fileMetadata : nlohmann::json::object();
    file["metadataPending"] = false;
    file["alreadyInLibrary"] = !row.libraryId.empty();

    if (!row.libraryId.empty())
    {
        file["libraryId"] = row.libraryId;

        if (row.libraryMatchedByHash)
        {
            file["libraryCrossRef"] = true;
        }
    }

    return file;
}
} // namespace

void PluginController::HandleQueryLocalIndexRequest(const nlohmann::json& payload)
{
    const std::string requestId = payload.value("requestId", std::string());
    const std::string scope = payload.value("scope", std::string("all"));
    const std::string folderPath = payload.value("folderPath", std::string());
    const std::string libraryFilter = payload.value("library", std::string());
    const std::string sort = payload.value("sort", std::string("name"));

    storage::LocalIndexQuery query;
    query.folderPrefix = (scope == "subfolders" && !folderPath.empty()) ? folderPath : std::string();
    query.text = payload.value("query", std::string());
    query.resourceType = payload.value("resourceType", std::string("all"));
    query.category = payload.value("category", std::string());
    query.statusFilter = payload.value("status", std::string());
    query.duplicatesOnly = payload.value("duplicatesOnly", false);
    query.contentHash = payload.value("contentHash", std::string());
    query.library = libraryFilter == "in"      ? storage::LocalIndexLibraryFilter::InLibrary
                    : libraryFilter == "notIn" ? storage::LocalIndexLibraryFilter::NotInLibrary
                                               : storage::LocalIndexLibraryFilter::Any;
    query.favoritesOnly = payload.value("favorites", false);
    query.sort = sort == "modified" ? storage::LocalIndexSort::Modified
                 : sort == "size"   ? storage::LocalIndexSort::Size
                                    : storage::LocalIndexSort::Name;
    // Names from A; the newest and the largest first. A request can say otherwise.
    const auto descending = payload.find("sortDescending");
    query.descending = descending != payload.end() && descending->is_boolean()
                           ? descending->get<bool>()
                           : query.sort != storage::LocalIndexSort::Name;
    query.offset = std::max<std::int64_t>(0, payload.value("offset", std::int64_t{0}));
    query.limit = std::clamp(payload.value("limit", 500), 1, 2000);

    if (payload.contains("tags") && payload["tags"].is_array())
    {
        for (const auto& t : payload["tags"])
        {
            if (t.is_string() && !t.get<std::string>().empty())
            {
                query.requiredTags.push_back(t.get<std::string>());
            }
        }
    }

    nlohmann::json filesJson = nlohmann::json::array();
    nlohmann::json tagCountsJson = nlohmann::json::array();
    storage::LocalIndexQueryResult result;
    result.offset = query.offset;

    if (LocalIndex().IsOpen())
    {
        // Filtered, sorted and counted over every match in the index before the page is cut:
        // a filter or sort applied by the UI to one page would only ever see that page.
        const auto library = BuildLibraryLookup(mResourceLibrary, mAppSettings);
        query.libraryLookup = &library;
        result = LocalIndex().QueryEntries(query);

        for (const auto& row : result.rows)
        {
            filesJson.push_back(LocalIndexRowToJson(row));
        }

        for (const auto& [tag, count] : LocalIndex().GetTagCounts(query.folderPrefix, query.resourceType))
        {
            tagCountsJson.push_back(nlohmann::json::array({tag, count}));
        }
    }

    nlohmann::json msg{
        {"type", "localIndexResults"},
        {"requestId", requestId},
        {"scope", scope},
        {"folderPath", folderPath},
        {"status", query.statusFilter},
        {"duplicatesOnly", query.duplicatesOnly},
        {"files", std::move(filesJson)},
        {"tagCounts", std::move(tagCountsJson)},
        {"total", result.total},
        {"offset", result.offset},
        {"hasMore", result.hasMore},
    };
    SendMessageToUI(msg.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace));
}

void PluginController::HandleUpdateLocalIndexEntryRequest(const nlohmann::json& payload)
{
    if (!LocalIndex().IsOpen())
    {
        return;
    }

    const std::string entryId = payload.value("entryId", std::string());
    const std::string contentHash = payload.value("contentHash", std::string());
    const std::string filePath = payload.value("filePath", std::string());
    const std::string resourceType = payload.value("resourceType", std::string());

    std::optional<storage::LocalIndexEntry> entry;

    if (!entryId.empty())
    {
        entry = LocalIndex().FindById(entryId);
    }

    if (!entry && !contentHash.empty())
    {
        entry = LocalIndex().FindByContentHash(contentHash);
    }

    if (!entry && !filePath.empty())
    {
        entry = LocalIndex().FindByPath(filePath);
    }

    // If the file hasn't been indexed yet, hash & upsert it on demand so tagging always works.
    if (!entry && !filePath.empty() && (resourceType == "nam" || resourceType == "ir"))
    {
        const auto p = util::PathFromUtf8(filePath);
        std::error_code ec;

        if (std::filesystem::is_regular_file(p, ec) && !ec)
        {
            if (auto computedHash = ContentHashOfFile(resourceType, p); computedHash && !computedHash->empty())
            {
                storage::IndexedFileUpsert upsert;
                upsert.contentHash = *computedHash;
                upsert.resourceType = resourceType;
                upsert.displayPath = filePath;
                upsert.fileName = util::PathToUtf8(p.filename());
                upsert.defaultDisplayName = util::PathToUtf8(p.stem());
                upsert.sizeBytes = static_cast<std::int64_t>(std::filesystem::file_size(p, ec));
                const auto upsertedId = LocalIndex().UpsertFile(upsert);

                if (!upsertedId.empty())
                {
                    entry = LocalIndex().FindById(upsertedId);
                }
            }
        }
    }

    if (!entry)
    {
        return;
    }

    const std::string nextName = payload.contains("name") && payload["name"].is_string()
                                     ? TrimWhitespace(payload["name"].get<std::string>())
                                     : entry->displayName;
    const std::string nextCategory = payload.contains("category") && payload["category"].is_string()
                                         ? TrimWhitespace(payload["category"].get<std::string>())
                                         : entry->category;
    std::vector<std::string> nextTags = entry->tags;

    if (payload.contains("tags") && payload["tags"].is_array())
    {
        nextTags.clear();
        std::unordered_set<std::string> seen;

        for (const auto& t : payload["tags"])
        {
            if (!t.is_string())
            {
                continue;
            }

            const auto trimmed = TrimWhitespace(t.get<std::string>());
            const auto norm = NormalizeTagKey(trimmed);

            if (!norm.empty() && seen.insert(norm).second)
            {
                nextTags.push_back(trimmed);
            }
        }
    }

    LocalIndex().UpdateUserMetadata(entry->id, nextName, nextCategory, nextTags, entry->userMetadata);

    // Sync to any matching ResourceLibrary entries (by content hash or path) so both views agree.
    bool libChanged = false;
    const std::string normFilePath = filePath.empty() ? std::string() : storage::NormalizeIndexPath(filePath);

    for (const auto& res : mResourceLibrary.GetAllResources())
    {
        if (IsBuiltInLibraryResource(res))
        {
            continue;
        }

        const auto chIt = res.metadata.find(kContentHashMetadataKey);
        const bool hashMatch =
            chIt != res.metadata.end() && !entry->contentHash.empty() && chIt->second == entry->contentHash;
        const bool pathMatch =
            !normFilePath.empty() && !res.filePath.empty() && storage::NormalizeIndexPath(res.filePath) == normFilePath;

        if (!hashMatch && !pathMatch)
        {
            continue;
        }

        LibraryResource updated = res;

        if (!nextName.empty())
        {
            updated.name = nextName;
        }

        if (!nextCategory.empty())
        {
            if (updated.type != "ir")
            {
                updated.category = nextCategory;
            }
            else if (auto mapped = MapToIrLibraryCategory(nextCategory))
            {
                updated.category = *mapped;
            }
        }

        updated.tags = nextTags;
        updated.metadata.erase("tags");
        mResourceLibrary.UpdateResource(updated.type, updated.id, updated);
        AppendUserLibraryResource(updated);
        libChanged = true;
    }

    if (libChanged)
    {
        TouchSharedSyncState({"resourceLibrary"});
        SendResourceLibraryToUI(false);
    }

    SendLocalIndexStatusToUI();
}

void PluginController::HandleBatchUpdateLocalIndexEntriesRequest(const nlohmann::json& payload)
{
    if (!LocalIndex().IsOpen())
    {
        return;
    }

    bool libChanged = false;
    const bool hasRenameTag = payload.contains("renameTag") && payload["renameTag"].is_object();
    const bool hasDeleteTag = payload.contains("deleteTag") && payload["deleteTag"].is_string();

    if (hasRenameTag || hasDeleteTag)
    {
        const std::string oldTag = hasRenameTag ? payload["renameTag"].value("from", std::string())
                                                : payload.value("deleteTag", std::string());
        const std::string newTag = hasRenameTag ? payload["renameTag"].value("to", std::string()) : std::string();

        if (!TrimWhitespace(oldTag).empty())
        {
            LocalIndex().RenameOrDeleteTag(oldTag, newTag);

            if (payload.value("syncResourceLibrary", true))
            {
                for (const auto& res : mResourceLibrary.GetAllResources())
                {
                    if (IsBuiltInLibraryResource(res))
                    {
                        continue;
                    }

                    auto tags = CollectEffectiveTags(res);

                    if (ReplaceOrRemoveTag(tags, oldTag, newTag))
                    {
                        LibraryResource updated = res;
                        updated.tags = std::move(tags);
                        updated.metadata.erase("tags");
                        mResourceLibrary.UpdateResource(updated.type, updated.id, updated);
                        AppendUserLibraryResource(updated);
                        libChanged = true;
                    }
                }
            }
        }
    }

    if (payload.contains("updates") && payload["updates"].is_array())
    {
        for (const auto& item : payload["updates"])
        {
            if (!item.is_object())
            {
                continue;
            }

            const std::string entryId = item.value("entryId", std::string());
            const std::string filePath = item.value("filePath", std::string());
            const std::string resourceType = item.value("resourceType", std::string());

            std::optional<storage::LocalIndexEntry> entry;

            if (!entryId.empty())
            {
                entry = LocalIndex().FindById(entryId);
            }

            if (!entry && !filePath.empty())
            {
                entry = LocalIndex().FindByPath(filePath);
            }

            if (!entry && !filePath.empty() && (resourceType == "nam" || resourceType == "ir"))
            {
                const auto p = util::PathFromUtf8(filePath);
                std::error_code ec;

                if (std::filesystem::is_regular_file(p, ec) && !ec)
                {
                    if (auto ch = ContentHashOfFile(resourceType, p); ch && !ch->empty())
                    {
                        storage::IndexedFileUpsert upsert;
                        upsert.contentHash = *ch;
                        upsert.resourceType = resourceType;
                        upsert.displayPath = filePath;
                        upsert.fileName = util::PathToUtf8(p.filename());
                        upsert.defaultDisplayName = util::PathToUtf8(p.stem());
                        upsert.sizeBytes = static_cast<std::int64_t>(std::filesystem::file_size(p, ec));
                        const auto upId = LocalIndex().UpsertFile(upsert);

                        if (!upId.empty())
                        {
                            entry = LocalIndex().FindById(upId);
                        }
                    }
                }
            }

            if (!entry)
            {
                continue;
            }

            auto tags = entry->tags;
            bool changed = false;

            if (item.contains("addTags") && item["addTags"].is_array())
            {
                std::unordered_set<std::string> seen;

                for (const auto& t : tags)
                {
                    seen.insert(NormalizeTagKey(t));
                }

                for (const auto& v : item["addTags"])
                {
                    if (!v.is_string())
                    {
                        continue;
                    }

                    const auto t = TrimWhitespace(v.get<std::string>());
                    const auto norm = NormalizeTagKey(t);

                    if (!norm.empty() && seen.insert(norm).second)
                    {
                        tags.push_back(t);
                        changed = true;
                    }
                }
            }

            if (item.contains("removeTags") && item["removeTags"].is_array())
            {
                for (const auto& v : item["removeTags"])
                {
                    if (!v.is_string())
                    {
                        continue;
                    }

                    if (ReplaceOrRemoveTag(tags, v.get<std::string>(), {}))
                    {
                        changed = true;
                    }
                }
            }

            if (changed)
            {
                LocalIndex().UpdateEntryTags(entry->id, tags);

                for (const auto& res : mResourceLibrary.GetAllResources())
                {
                    if (IsBuiltInLibraryResource(res))
                    {
                        continue;
                    }

                    const auto chIt = res.metadata.find(kContentHashMetadataKey);

                    if (chIt != res.metadata.end() && !entry->contentHash.empty() && chIt->second == entry->contentHash)
                    {
                        LibraryResource updated = res;
                        updated.tags = tags;
                        updated.metadata.erase("tags");
                        mResourceLibrary.UpdateResource(updated.type, updated.id, updated);
                        AppendUserLibraryResource(updated);
                        libChanged = true;
                    }
                }
            }
        }
    }

    if (libChanged)
    {
        TouchSharedSyncState({"resourceLibrary"});
        SendResourceLibraryToUI(false);
    }

    SendLocalIndexStatusToUI();
}

void PluginController::HandleRemoveMissingLocalIndexEntriesRequest()
{
    if (!LocalIndex().IsOpen())
    {
        return;
    }

    const int removed = LocalIndex().RemoveMissingLocations();
    SendLocalIndexStatusToUI(removed);
}

void PluginController::SendLocalIndexStatusToUI(int removedMissing)
{
    auto& index = LocalIndex();
    const auto stats = index.IsOpen() ? index.GetStats() : storage::LocalIndexStats{};
    const auto lookup = BuildLibraryLookup(mResourceLibrary, mAppSettings);
    const auto facets = index.GetAggregatedFacets(lookup);

    nlohmann::json categoriesJson = nlohmann::json::array();

    for (const auto& entry : facets.categories)
    {
        categoriesJson.push_back({
            {"resourceType", entry.resourceType},
            {"category", entry.category},
            {"count", entry.count},
        });
    }

    nlohmann::json msg{
        {"type", "localIndexStatus"},
        {"maintenanceAvailable", mHost.IsStandalone()},
        {"running", mLocalFolderIndexer ? mLocalFolderIndexer->IsRunning() : false},
        {"scanned", 0},
        {"hashed", 0},
        {"skipped", 0},
        {"stats",
         {{"totalEntries", stats.totalEntries},
          {"presentLocations", stats.presentLocations},
          {"offlineLocations", stats.offlineLocations},
          {"missingLocations", stats.missingLocations},
          {"duplicateEntries", stats.duplicateEntries}}},
        {"facets",
         {{"categories", std::move(categoriesJson)},
          {"tagCounts", TagCountsToJson(facets.tagCounts)},
          {"namTagCounts", TagCountsToJson(facets.namTagCounts)},
          {"irTagCounts", TagCountsToJson(facets.irTagCounts)}}},
    };

    if (removedMissing > 0)
    {
        msg["removedMissing"] = removedMissing;
    }

    SendMessageToUI(msg.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace));
}
} // namespace guitarfx
