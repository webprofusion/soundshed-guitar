/**
 * LocalResourceIndexQuery.cpp — the index's reads other than the search itself (see
 * LocalResourceIndexSearch.cpp): where a file is now, a folder's entries, tag counts,
 * cross-references and totals, one entry by id, hash or path, and a search's page of entries.
 */

#include "storage/LocalResourceIndex.h"

#include "storage/LocalResourceIndexInternal.h"
#include "util/PathEncoding.h"

#include <sqlite3.h>

#include <algorithm>
#include <unordered_map>
#include <unordered_set>

namespace guitarfx::storage
{
using namespace index_detail;

std::optional<std::filesystem::path> LocalResourceIndex::ResolvePresentPathByIdOrHash(std::string_view idOrHash) const
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || idOrHash.empty())
    {
        return std::nullopt;
    }

    const std::string hash = ExtractHashFromLocalIndexId(idOrHash);
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql = R"SQL(
SELECT l.display_path
FROM index_locations l
JOIN index_entries e ON e.id = l.entry_id
WHERE (e.id = ?1 OR e.content_hash = ?2)
ORDER BY CASE l.status WHEN 'present' THEN 0 WHEN 'offline' THEN 1 ELSE 2 END, l.last_seen_at DESC;
)SQL";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return std::nullopt;
    }

    const std::string idStr(idOrHash);
    sqlite3_bind_text(stmt, 1, idStr.c_str(), static_cast<int>(idStr.size()), SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, hash.c_str(), static_cast<int>(hash.size()), SQLITE_TRANSIENT);

    std::optional<std::filesystem::path> resolved;

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const std::filesystem::path candidate = util::PathFromUtf8(ColumnText(stmt, 0));
        std::error_code ec;

        if (!candidate.empty() && std::filesystem::exists(candidate, ec) && !ec)
        {
            resolved = candidate;
            break;
        }
    }

    sqlite3_finalize(stmt);
    return resolved;
}

std::vector<LocalIndexLocation> LocalResourceIndex::FindPresentLocationsByFileName(
    const std::string& fileName, const std::string& resourceType) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::vector<LocalIndexLocation> out;

    if (mDb == nullptr || fileName.empty())
    {
        return out;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql = R"SQL(
SELECT l.normalized_path, l.entry_id, l.root_id, l.display_path, l.file_name,
       l.size_bytes, l.mtime_ns, l.status, l.last_seen_at
FROM index_locations l
JOIN index_entries e ON e.id = l.entry_id
WHERE l.status = 'present'
  AND l.file_name = ?1 COLLATE NOCASE
  AND (?2 = '' OR e.resource_type = ?2)
ORDER BY l.last_seen_at DESC, l.normalized_path ASC;
)SQL";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }

    sqlite3_bind_text(stmt, 1, fileName.c_str(), static_cast<int>(fileName.size()), SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, resourceType.c_str(), static_cast<int>(resourceType.size()), SQLITE_TRANSIENT);

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        LocalIndexLocation loc;
        loc.normalizedPath = ColumnText(stmt, 0);
        loc.entryId = ColumnText(stmt, 1);
        loc.rootId = ColumnText(stmt, 2);
        loc.displayPath = ColumnText(stmt, 3);
        loc.fileName = ColumnText(stmt, 4);
        loc.sizeBytes = sqlite3_column_int64(stmt, 5);
        loc.mtimeNs = sqlite3_column_int64(stmt, 6);
        loc.status = ColumnText(stmt, 7);
        loc.lastSeenAt = sqlite3_column_int64(stmt, 8);
        out.push_back(std::move(loc));
    }

    sqlite3_finalize(stmt);
    return out;
}

std::vector<LocalIndexEntry> LocalResourceIndex::GetEntriesInFolder(const std::string& folderPath) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::vector<LocalIndexEntry> out;

    if (mDb == nullptr || folderPath.empty())
    {
        return out;
    }

    const std::string normFolder = NormalizeIndexPath(folderPath);
    const std::string prefix = normFolder == "/" ? "/" : normFolder + "/";
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "SELECT DISTINCT entry_id, normalized_path FROM index_locations WHERE normalized_path LIKE ?1 ESCAPE '\\';";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }

    const std::string pattern = EscapeSqlLike(prefix) + "%";
    sqlite3_bind_text(stmt, 1, pattern.c_str(), static_cast<int>(pattern.size()), SQLITE_TRANSIENT);
    std::set<std::string> ids;

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const std::string id = ColumnText(stmt, 0);
        const std::string norm = ColumnText(stmt, 1);

        // Direct child only: starts with prefix and has no further '/' after it.
        if (norm.size() > prefix.size() && norm.rfind(prefix, 0) == 0 &&
            norm.find('/', prefix.size()) == std::string::npos)
        {
            ids.insert(id);
        }
    }

    sqlite3_finalize(stmt);

    for (const auto& id : ids)
    {
        if (auto entry = LoadEntryLocked(id))
        {
            out.push_back(std::move(*entry));
        }
    }

    return out;
}

std::vector<LocalIndexEntry> LocalResourceIndex::ListEntries(const std::string& resourceType,
                                                             const std::string& statusFilter, bool duplicatesOnly) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::vector<LocalIndexEntry> out;

    if (mDb == nullptr)
    {
        return out;
    }

    sqlite3_stmt* stmt = nullptr;
    std::string sql = "SELECT id FROM index_entries";

    if (!resourceType.empty())
    {
        sql += " WHERE resource_type = ?1";
    }

    sql += " ORDER BY display_name COLLATE NOCASE ASC;";

    if (sqlite3_prepare_v2(mDb, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }

    if (!resourceType.empty())
    {
        sqlite3_bind_text(stmt, 1, resourceType.c_str(), static_cast<int>(resourceType.size()), SQLITE_TRANSIENT);
    }

    std::vector<std::string> ids;

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        ids.push_back(ColumnText(stmt, 0));
    }

    sqlite3_finalize(stmt);

    for (const auto& id : ids)
    {
        auto entry = LoadEntryLocked(id);

        if (!entry)
        {
            continue;
        }

        int present = 0;
        int offline = 0;
        int missing = 0;

        for (const auto& loc : entry->locations)
        {
            if (loc.status == "present")
            {
                ++present;
            }
            else if (loc.status == "offline")
            {
                ++offline;
            }
            else
            {
                ++missing;
            }
        }

        if (duplicatesOnly && present < 2)
        {
            continue;
        }

        if (statusFilter == "present" && present == 0)
        {
            continue;
        }

        if (statusFilter == "offline" && (present > 0 || offline == 0))
        {
            continue;
        }

        if (statusFilter == "missing" && (present > 0 || offline > 0 || missing == 0))
        {
            continue;
        }

        out.push_back(std::move(*entry));
    }

    return out;
}

std::vector<std::pair<std::string, int>> LocalResourceIndex::GetTagCounts(const std::string& folderPrefix,
                                                                          const std::string& resourceType) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::vector<std::pair<std::string, int>> out;

    if (mDb == nullptr)
    {
        return out;
    }

    const std::string normPrefix = folderPrefix.empty() ? std::string() : NormalizeIndexPath(folderPrefix);
    const bool byType = !resourceType.empty() && resourceType != "all";

    // Only entries that carry tags are read. An entry is counted once however many of its
    // locations sit under the prefix.
    sqlite3_stmt* stmt = nullptr;
    std::string sql = "SELECT e.tags_json FROM index_entries e WHERE e.tags_json != '[]'";

    if (byType)
    {
        sql += " AND e.resource_type = ?1";
    }

    if (!normPrefix.empty())
    {
        sql += " AND e.id IN (SELECT l.entry_id FROM index_locations l WHERE l.normalized_path LIKE ?2 ESCAPE '\\')";
    }

    sql += ";";

    if (sqlite3_prepare_v2(mDb, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }

    if (byType)
    {
        BindText(stmt, 1, resourceType);
    }

    if (!normPrefix.empty())
    {
        const std::string prefix = normPrefix == "/" ? "/" : normPrefix + "/";
        BindText(stmt, 2, EscapeSqlLike(prefix) + "%");
    }

    std::map<std::string, std::pair<std::string, int>> counts;

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const auto tags = ParseStringArray(ColumnText(stmt, 0));
        std::set<std::string> seenNorm;

        for (const auto& t : tags)
        {
            const std::string trimmed = TrimStr(t);
            const std::string norm = NormalizeTagStr(trimmed);

            if (norm.empty() || !seenNorm.insert(norm).second)
            {
                continue;
            }

            auto& slot = counts[norm];

            if (slot.first.empty())
            {
                slot.first = trimmed;
            }

            ++slot.second;
        }
    }

    sqlite3_finalize(stmt);

    out.reserve(counts.size());

    for (auto& [norm, pair] : counts)
    {
        out.emplace_back(std::move(pair.first), pair.second);
    }

    std::sort(out.begin(), out.end(), [](const auto& a, const auto& b) {
        if (a.second != b.second)
        {
            return a.second > b.second;
        }

        return LowerAsciiStr(a.first) < LowerAsciiStr(b.first);
    });
    return out;
}

std::map<std::string, ContentHashCrossRef> LocalResourceIndex::GetContentHashCrossRefs() const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::map<std::string, ContentHashCrossRef> out;

    if (mDb == nullptr)
    {
        return out;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql = R"SQL(
SELECT e.content_hash, e.id, e.external_metadata_json, l.status, l.display_path
FROM index_entries e
LEFT JOIN index_locations l ON l.entry_id = e.id;
)SQL";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const std::string hash = ColumnText(stmt, 0);
        auto& ref = out[hash];

        if (ref.entryId.empty())
        {
            ref.entryId = ColumnText(stmt, 1);
            ref.externalMetadata = ParseJsonObject(ColumnText(stmt, 2));
        }

        const std::string status = ColumnText(stmt, 3);
        const std::string path = ColumnText(stmt, 4);

        if (status == "present")
        {
            ++ref.presentCount;

            if (ref.firstPresentPath.empty())
            {
                ref.firstPresentPath = path;
            }
        }
        else if (status == "offline")
        {
            ++ref.offlineCount;
        }
        else if (!status.empty())
        {
            ++ref.missingCount;
        }
    }

    sqlite3_finalize(stmt);
    return out;
}

LocalIndexStats LocalResourceIndex::GetStats() const
{
    std::lock_guard<std::mutex> lock(mMutex);
    LocalIndexStats stats;

    if (mDb == nullptr)
    {
        return stats;
    }

    auto scalar = [this](const char* sql) -> std::int64_t {
        sqlite3_stmt* stmt = nullptr;
        std::int64_t val = 0;

        if (sqlite3_prepare_v2(mDb, sql, -1, &stmt, nullptr) == SQLITE_OK)
        {
            if (sqlite3_step(stmt) == SQLITE_ROW)
            {
                val = sqlite3_column_int64(stmt, 0);
            }

            sqlite3_finalize(stmt);
        }

        return val;
    };

    stats.totalEntries = scalar("SELECT COUNT(*) FROM index_entries;");
    stats.presentLocations = scalar("SELECT COUNT(*) FROM index_locations WHERE status = 'present';");
    stats.offlineLocations = scalar("SELECT COUNT(*) FROM index_locations WHERE status = 'offline';");
    stats.missingLocations = scalar("SELECT COUNT(*) FROM index_locations WHERE status = 'missing';");
    stats.duplicateEntries = scalar(
        "SELECT COUNT(*) FROM (SELECT entry_id FROM index_locations WHERE status = 'present' GROUP BY entry_id HAVING COUNT(*) > 1);");
    return stats;
}

std::vector<LocalIndexLocation> LocalResourceIndex::LoadLocationsLocked(const std::string& entryId) const
{
    std::vector<LocalIndexLocation> out;
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "SELECT normalized_path, entry_id, root_id, display_path, file_name, size_bytes, mtime_ns, status, last_seen_at "
        "FROM index_locations WHERE entry_id = ?1 ORDER BY CASE status WHEN 'present' THEN 0 WHEN 'offline' THEN 1 ELSE 2 END, display_path ASC;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }

    sqlite3_bind_text(stmt, 1, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        LocalIndexLocation loc;
        loc.normalizedPath = ColumnText(stmt, 0);
        loc.entryId = ColumnText(stmt, 1);
        loc.rootId = ColumnText(stmt, 2);
        loc.displayPath = ColumnText(stmt, 3);
        loc.fileName = ColumnText(stmt, 4);
        loc.sizeBytes = sqlite3_column_int64(stmt, 5);
        loc.mtimeNs = sqlite3_column_int64(stmt, 6);
        loc.status = ColumnText(stmt, 7);
        loc.lastSeenAt = sqlite3_column_int64(stmt, 8);
        out.push_back(std::move(loc));
    }

    sqlite3_finalize(stmt);
    return out;
}

std::optional<LocalIndexEntry> LocalResourceIndex::LoadEntryLocked(const std::string& entryId) const
{
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "SELECT id, content_hash, resource_type, display_name, category, tags_json, file_metadata_json, "
        "external_metadata_json, user_metadata_json, first_seen_at, updated_at FROM index_entries WHERE id = ?1;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return std::nullopt;
    }

    sqlite3_bind_text(stmt, 1, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);

    std::optional<LocalIndexEntry> result;

    if (sqlite3_step(stmt) == SQLITE_ROW)
    {
        LocalIndexEntry e;
        e.id = ColumnText(stmt, 0);
        e.contentHash = ColumnText(stmt, 1);
        e.resourceType = ColumnText(stmt, 2);
        e.displayName = ColumnText(stmt, 3);
        e.category = ColumnText(stmt, 4);
        e.tags = ParseStringArray(ColumnText(stmt, 5));
        e.fileMetadata = ParseJsonObject(ColumnText(stmt, 6));
        e.externalMetadata = ParseJsonObject(ColumnText(stmt, 7));
        e.userMetadata = ParseJsonObject(ColumnText(stmt, 8));
        e.firstSeenAt = sqlite3_column_int64(stmt, 9);
        e.updatedAt = sqlite3_column_int64(stmt, 10);
        e.locations = LoadLocationsLocked(e.id);
        result = std::move(e);
    }

    sqlite3_finalize(stmt);
    return result;
}

std::optional<LocalIndexEntry> LocalResourceIndex::FindById(const std::string& entryId) const
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || entryId.empty())
    {
        return std::nullopt;
    }

    return LoadEntryLocked(entryId);
}

std::optional<LocalIndexEntry> LocalResourceIndex::FindByContentHash(const std::string& contentHash) const
{
    return FindById(MakeLocalIndexId(contentHash));
}

std::optional<LocalIndexEntry> LocalResourceIndex::FindByPath(const std::string& path) const
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || path.empty())
    {
        return std::nullopt;
    }

    const std::string norm = NormalizeIndexPath(path);
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql = "SELECT entry_id FROM index_locations WHERE normalized_path = ?1;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return std::nullopt;
    }

    sqlite3_bind_text(stmt, 1, norm.c_str(), static_cast<int>(norm.size()), SQLITE_TRANSIENT);
    std::string entryId;

    if (sqlite3_step(stmt) == SQLITE_ROW)
    {
        entryId = ColumnText(stmt, 0);
    }

    sqlite3_finalize(stmt);
    return entryId.empty() ? std::nullopt : LoadEntryLocked(entryId);
}

namespace
{
/// A page of more rows than this is read by scanning the tables, not through an IN list.
constexpr std::size_t kMaxInListRows = 2000;
} // namespace

std::unordered_map<std::int64_t, LocalIndexEntry> index_detail::ReadEntriesByRowId(
    sqlite3* db, const std::vector<std::int64_t>& rowIds)
{
    std::unordered_map<std::int64_t, LocalIndexEntry> entries;

    if (rowIds.empty())
    {
        return entries;
    }

    const bool useInList = rowIds.size() <= kMaxInListRows;
    std::string inList;
    std::unordered_set<std::int64_t> wanted;

    if (useInList)
    {
        inList = "(";

        for (const auto rowId : rowIds)
        {
            inList += std::to_string(rowId);
            inList += ',';
        }

        inList.back() = ')';
    }
    else
    {
        wanted.insert(rowIds.begin(), rowIds.end());
    }

    std::string sql = "SELECT rowid, id, content_hash, resource_type, display_name, category, tags_json, "
                      "file_metadata_json, external_metadata_json, user_metadata_json, first_seen_at, updated_at "
                      "FROM index_entries";

    if (useInList)
    {
        sql += " WHERE rowid IN " + inList;
    }

    sql += ";";
    sqlite3_stmt* stmt = nullptr;

    if (sqlite3_prepare_v2(db, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return entries;
    }

    entries.reserve(rowIds.size());

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const std::int64_t rowId = sqlite3_column_int64(stmt, 0);

        if (!useInList && !wanted.contains(rowId))
        {
            continue;
        }

        LocalIndexEntry entry;
        entry.id = ColumnText(stmt, 1);
        entry.contentHash = ColumnText(stmt, 2);
        entry.resourceType = ColumnText(stmt, 3);
        entry.displayName = ColumnText(stmt, 4);
        entry.category = ColumnText(stmt, 5);
        entry.tags = ParseStringArray(ColumnText(stmt, 6));
        entry.fileMetadata = ParseJsonObject(ColumnText(stmt, 7));
        entry.externalMetadata = ParseJsonObject(ColumnText(stmt, 8));
        entry.userMetadata = ParseJsonObject(ColumnText(stmt, 9));
        entry.firstSeenAt = sqlite3_column_int64(stmt, 10);
        entry.updatedAt = sqlite3_column_int64(stmt, 11);
        entries.emplace(rowId, std::move(entry));
    }

    sqlite3_finalize(stmt);

    std::unordered_map<std::string_view, LocalIndexEntry*> byId;
    byId.reserve(entries.size());

    for (auto& [rowId, entry] : entries)
    {
        byId.emplace(entry.id, &entry);
    }

    sql = "SELECT normalized_path, entry_id, root_id, display_path, file_name, size_bytes, mtime_ns, status, "
          "last_seen_at FROM index_locations";

    if (useInList)
    {
        sql += " WHERE entry_id IN (SELECT id FROM index_entries WHERE rowid IN " + inList + ")";
    }

    sql += ";";

    if (sqlite3_prepare_v2(db, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return entries;
    }

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const auto found = byId.find(ColumnView(stmt, 1));

        if (found == byId.end())
        {
            continue;
        }

        LocalIndexLocation loc;
        loc.normalizedPath = ColumnText(stmt, 0);
        loc.entryId = ColumnText(stmt, 1);
        loc.rootId = ColumnText(stmt, 2);
        loc.displayPath = ColumnText(stmt, 3);
        loc.fileName = ColumnText(stmt, 4);
        loc.sizeBytes = sqlite3_column_int64(stmt, 5);
        loc.mtimeNs = sqlite3_column_int64(stmt, 6);
        loc.status = ColumnText(stmt, 7);
        loc.lastSeenAt = sqlite3_column_int64(stmt, 8);
        found->second->locations.push_back(std::move(loc));
    }

    sqlite3_finalize(stmt);

    for (auto& [rowId, entry] : entries)
    {
        std::sort(entry.locations.begin(), entry.locations.end(),
                  [](const LocalIndexLocation& a, const LocalIndexLocation& b) {
                      const int rankA = LocationStatusRank(a.status);
                      const int rankB = LocationStatusRank(b.status);
                      return rankA != rankB ? rankA < rankB : a.displayPath < b.displayPath;
                  });
    }

    return entries;
}
} // namespace guitarfx::storage
