/**
 * LocalResourceIndexPrune.cpp — pruning indexed locations outside currently configured
 * Local Folder roots and computing path relocations to surviving copies.
 */

#include "storage/LocalResourceIndex.h"

#include "storage/LocalResourceIndexInternal.h"

#include <sqlite3.h>

#include <algorithm>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

namespace guitarfx::storage
{
using namespace index_detail;

namespace
{
bool IsNormalizedPathWithinRoot(const std::string& normalizedPath, const std::string& normalizedRoot)
{
    if (normalizedRoot.empty())
    {
        return false;
    }

    if (normalizedRoot == "/")
    {
        return !normalizedPath.empty() && normalizedPath.front() == '/';
    }

    if (normalizedPath == normalizedRoot)
    {
        return true;
    }

    return normalizedPath.size() > normalizedRoot.size() &&
           normalizedPath.compare(0, normalizedRoot.size(), normalizedRoot) == 0 &&
           normalizedPath[normalizedRoot.size()] == '/';
}

std::string FileNameStem(const std::string& fileName)
{
    const auto dot = fileName.find_last_of('.');
    return (dot == std::string::npos || dot == 0) ? fileName : fileName.substr(0, dot);
}

struct LocationRow
{
    std::string normalizedPath;
    std::string entryId;
    std::string contentHash;
    std::string entryDisplayName;
    std::string rootId;
    std::string displayPath;
    std::string fileName;
    std::string status;
    std::int64_t lastSeenAt = 0;
};
} // namespace

LocalIndexPruneResult LocalResourceIndex::PruneLocationsOutsideRoots(
    const std::unordered_set<std::string>& activeRootIds, const std::vector<std::filesystem::path>& activeRootPaths)
{
    std::lock_guard<std::mutex> lock(mMutex);
    LocalIndexPruneResult result;

    if (mDb == nullptr)
    {
        return result;
    }

    std::vector<std::string> normalizedRoots;
    normalizedRoots.reserve(activeRootPaths.size());

    for (const auto& rootPath : activeRootPaths)
    {
        if (auto norm = NormalizeIndexPath(rootPath); !norm.empty())
        {
            normalizedRoots.push_back(std::move(norm));
        }
    }

    const auto belongsToActiveRoot = [&](const LocationRow& loc) {
        if (!loc.rootId.empty() && activeRootIds.count(loc.rootId) > 0)
        {
            return true;
        }

        for (const auto& rootNorm : normalizedRoots)
        {
            if (IsNormalizedPathWithinRoot(loc.normalizedPath, rootNorm))
            {
                return true;
            }
        }

        return false;
    };

    std::vector<LocationRow> toRemove;
    std::unordered_map<std::string, std::vector<LocationRow>> keptByEntry;

    {
        sqlite3_stmt* stmt = nullptr;
        static constexpr const char* kSql = R"SQL(
SELECT l.normalized_path, l.entry_id, e.content_hash, e.display_name,
       l.root_id, l.display_path, l.file_name, l.status, l.last_seen_at
FROM index_locations l
JOIN index_entries e ON e.id = l.entry_id;
)SQL";

        if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
        {
            return result;
        }

        while (sqlite3_step(stmt) == SQLITE_ROW)
        {
            LocationRow row;
            row.normalizedPath = ColumnText(stmt, 0);
            row.entryId = ColumnText(stmt, 1);
            row.contentHash = ColumnText(stmt, 2);
            row.entryDisplayName = ColumnText(stmt, 3);
            row.rootId = ColumnText(stmt, 4);
            row.displayPath = ColumnText(stmt, 5);
            row.fileName = ColumnText(stmt, 6);
            row.status = ColumnText(stmt, 7);
            row.lastSeenAt = sqlite3_column_int64(stmt, 8);

            if (belongsToActiveRoot(row))
            {
                keptByEntry[row.entryId].push_back(std::move(row));
            }
            else
            {
                toRemove.push_back(std::move(row));
            }
        }

        sqlite3_finalize(stmt);
    }

    if (toRemove.empty())
    {
        return result;
    }

    // Pick the best surviving present location per affected entry (matching ResolvePresentPathByIdOrHash order).
    std::unordered_map<std::string, const LocationRow*> bestRemainingPresent;
    std::unordered_map<std::string, std::string> displayNameUpdates;

    for (const auto& removed : toRemove)
    {
        result.removedNormalizedPaths.insert(removed.normalizedPath);
        const auto keptIt = keptByEntry.find(removed.entryId);

        if (keptIt == keptByEntry.end() || keptIt->second.empty())
        {
            continue;
        }

        auto& bestSlot = bestRemainingPresent[removed.entryId];

        if (bestSlot == nullptr)
        {
            for (const auto& candidate : keptIt->second)
            {
                if (candidate.status != "present")
                {
                    continue;
                }

                if (bestSlot == nullptr || candidate.lastSeenAt > bestSlot->lastSeenAt ||
                    (candidate.lastSeenAt == bestSlot->lastSeenAt &&
                     candidate.normalizedPath < bestSlot->normalizedPath))
                {
                    bestSlot = &candidate;
                }
            }
        }

        if (bestSlot != nullptr)
        {
            result.relocationsByNormalizedPath[removed.normalizedPath] = bestSlot->displayPath;

            if (!removed.contentHash.empty())
            {
                result.relocationsByContentHash[removed.contentHash] = bestSlot->displayPath;
            }
        }

        // If the entry's display name was auto-derived from the removed copy's file stem and no
        // remaining copy uses that stem, refresh it to the best remaining copy's stem.
        const std::string removedStem = FileNameStem(removed.fileName);

        if (!removed.entryDisplayName.empty() && removed.entryDisplayName == removedStem &&
            displayNameUpdates.find(removed.entryId) == displayNameUpdates.end())
        {
            const bool stemStillKept =
                std::any_of(keptIt->second.begin(), keptIt->second.end(),
                            [&](const LocationRow& loc) { return FileNameStem(loc.fileName) == removedStem; });

            if (!stemStillKept)
            {
                const LocationRow* chosen = bestSlot != nullptr ? bestSlot : &keptIt->second.front();
                const std::string newStem = FileNameStem(chosen->fileName);

                if (!newStem.empty() && newStem != removed.entryDisplayName)
                {
                    displayNameUpdates.emplace(removed.entryId, newStem);
                }
            }
        }
    }

    sqlite3_exec(mDb, "BEGIN IMMEDIATE;", nullptr, nullptr, nullptr);

    {
        sqlite3_stmt* delLoc = nullptr;
        static constexpr const char* kDelLoc = "DELETE FROM index_locations WHERE normalized_path = ?1;";

        if (sqlite3_prepare_v2(mDb, kDelLoc, -1, &delLoc, nullptr) == SQLITE_OK)
        {
            for (const auto& removed : toRemove)
            {
                sqlite3_reset(delLoc);
                sqlite3_clear_bindings(delLoc);
                sqlite3_bind_text(delLoc, 1, removed.normalizedPath.c_str(),
                                  static_cast<int>(removed.normalizedPath.size()), SQLITE_TRANSIENT);

                if (sqlite3_step(delLoc) == SQLITE_DONE)
                {
                    result.removedLocations += sqlite3_changes(mDb);
                }
            }

            sqlite3_finalize(delLoc);
        }
    }

    if (!displayNameUpdates.empty())
    {
        sqlite3_stmt* updName = nullptr;
        static constexpr const char* kUpdName = "UPDATE index_entries SET display_name = ?1 WHERE id = ?2;";

        if (sqlite3_prepare_v2(mDb, kUpdName, -1, &updName, nullptr) == SQLITE_OK)
        {
            for (const auto& [entryId, newName] : displayNameUpdates)
            {
                sqlite3_reset(updName);
                sqlite3_clear_bindings(updName);
                sqlite3_bind_text(updName, 1, newName.c_str(), static_cast<int>(newName.size()), SQLITE_TRANSIENT);
                sqlite3_bind_text(updName, 2, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);
                sqlite3_step(updName);
            }

            sqlite3_finalize(updName);
        }
    }

    {
        sqlite3_stmt* delOrphans = nullptr;
        static constexpr const char* kDelOrphans =
            "DELETE FROM index_entries WHERE id NOT IN (SELECT DISTINCT entry_id FROM index_locations);";

        if (sqlite3_prepare_v2(mDb, kDelOrphans, -1, &delOrphans, nullptr) == SQLITE_OK)
        {
            if (sqlite3_step(delOrphans) == SQLITE_DONE)
            {
                result.removedEntries = sqlite3_changes(mDb);
            }

            sqlite3_finalize(delOrphans);
        }
    }

    sqlite3_exec(mDb, "COMMIT;", nullptr, nullptr, nullptr);
    return result;
}
} // namespace guitarfx::storage
