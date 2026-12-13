#include "storage/LocalResourceIndex.h"

#include "storage/LocalResourceIndexInternal.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

#include <sqlite3.h>

#include <algorithm>
#include <cctype>
#include <chrono>

namespace guitarfx::storage
{
using namespace index_detail;

namespace
{
std::int64_t NowEpochSeconds()
{
    return std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch())
        .count();
}
} // namespace

bool IsLocalIndexId(std::string_view id)
{
    const std::string_view prefix(kLocalIndexIdPrefix);
    return id.size() > prefix.size() && id.substr(0, prefix.size()) == prefix;
}

std::string MakeLocalIndexId(std::string_view contentHash)
{
    return std::string(kLocalIndexIdPrefix) + std::string(contentHash);
}

std::string DisplayNameForLocation(const LocalIndexEntry& entry, const LocalIndexLocation& location)
{
    const auto stem = [](const std::string& fileName) {
        const auto dot = fileName.find_last_of('.');
        return dot == std::string::npos || dot == 0 ? fileName : fileName.substr(0, dot);
    };

    const auto own = stem(location.fileName);

    if (entry.displayName.empty() || entry.displayName == own)
    {
        return entry.displayName;
    }

    for (const auto& other : entry.locations)
    {
        if (other.normalizedPath != location.normalizedPath && stem(other.fileName) == entry.displayName)
        {
            return own;
        }
    }

    return entry.displayName;
}

std::string ExtractHashFromLocalIndexId(std::string_view id)
{
    const std::string_view prefix(kLocalIndexIdPrefix);

    if (IsLocalIndexId(id))
    {
        return std::string(id.substr(prefix.size()));
    }

    return std::string(id);
}

std::string NormalizeIndexPath(const std::string& path)
{
    std::string out = path;
    std::replace(out.begin(), out.end(), '\\', '/');

    while (out.size() > 1 && out.back() == '/')
    {
        out.pop_back();
    }

    std::transform(out.begin(), out.end(), out.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return out;
}

std::string NormalizeIndexPath(const std::filesystem::path& path)
{
    return NormalizeIndexPath(util::PathToUtf8(path));
}

LocalResourceIndex::LocalResourceIndex() = default;

LocalResourceIndex::~LocalResourceIndex()
{
    Close();
}

bool LocalResourceIndex::Open(const std::filesystem::path& dbPath, std::string& error)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb != nullptr)
    {
        sqlite3_close(mDb);
        mDb = nullptr;
    }

    // SQLITE_OMIT_AUTOINIT is set in the build, so initialize explicitly.
    if (const int initRc = sqlite3_initialize(); initRc != SQLITE_OK)
    {
        error = "sqlite3_initialize failed (" + std::to_string(initRc) + ")";
        return false;
    }

    std::error_code ec;

    if (dbPath.has_parent_path())
    {
        std::filesystem::create_directories(dbPath.parent_path(), ec);
    }

    const std::string utf8Path = util::PathToUtf8(dbPath);
    const int rc = sqlite3_open_v2(utf8Path.c_str(), &mDb,
                                   SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX, nullptr);

    if (rc != SQLITE_OK || mDb == nullptr)
    {
        error = mDb != nullptr ? sqlite3_errmsg(mDb) : "sqlite3_open_v2 failed";

        if (mDb != nullptr)
        {
            sqlite3_close(mDb);
            mDb = nullptr;
        }

        return false;
    }

    if (!InitSchema(error))
    {
        sqlite3_close(mDb);
        mDb = nullptr;
        return false;
    }

    return true;
}

void LocalResourceIndex::Close()
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb != nullptr)
    {
        sqlite3_close(mDb);
        mDb = nullptr;
    }
}

bool LocalResourceIndex::IsOpen() const
{
    std::lock_guard<std::mutex> lock(mMutex);
    return mDb != nullptr;
}

bool LocalResourceIndex::InitSchema(std::string& error)
{
    static constexpr const char* kSchemaSql = R"SQL(
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS index_entries (
    id                      TEXT PRIMARY KEY,
    content_hash            TEXT NOT NULL UNIQUE,
    resource_type           TEXT NOT NULL,
    display_name            TEXT NOT NULL DEFAULT '',
    category                TEXT NOT NULL DEFAULT '',
    tags_json               TEXT NOT NULL DEFAULT '[]',
    file_metadata_json      TEXT NOT NULL DEFAULT '{}',
    external_metadata_json  TEXT NOT NULL DEFAULT '{}',
    user_metadata_json      TEXT NOT NULL DEFAULT '{}',
    first_seen_at           INTEGER NOT NULL DEFAULT 0,
    updated_at              INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_entries_type ON index_entries(resource_type);
-- The folder views list by name: this is everything a listing reads of an entry, in that order.
CREATE INDEX IF NOT EXISTS idx_entries_name ON index_entries(display_name COLLATE NOCASE, resource_type, id);

CREATE TABLE IF NOT EXISTS index_locations (
    normalized_path TEXT PRIMARY KEY,
    entry_id        TEXT NOT NULL REFERENCES index_entries(id) ON DELETE CASCADE,
    root_id         TEXT NOT NULL DEFAULT '',
    display_path    TEXT NOT NULL,
    file_name       TEXT NOT NULL,
    size_bytes      INTEGER NOT NULL DEFAULT 0,
    mtime_ns        INTEGER NOT NULL DEFAULT 0,
    status          TEXT NOT NULL DEFAULT 'present',
    last_seen_at    INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_locations_entry  ON index_locations(entry_id);
CREATE INDEX IF NOT EXISTS idx_locations_root   ON index_locations(root_id);
CREATE INDEX IF NOT EXISTS idx_locations_status ON index_locations(status);
)SQL";

    char* errMsg = nullptr;
    const int rc = sqlite3_exec(mDb, kSchemaSql, nullptr, nullptr, &errMsg);

    if (rc != SQLITE_OK)
    {
        error = errMsg != nullptr ? errMsg : sqlite3_errmsg(mDb);

        if (errMsg != nullptr)
        {
            sqlite3_free(errMsg);
        }

        return false;
    }

#if defined(_WIN32) || defined(__GLIBCXX__)
    // Earlier builds cast `file_time_type::time_since_epoch()` directly to nanoseconds. On Windows
    // (`file_clock` uses the 1601 FILETIME epoch) that overflows signed 64-bit integers and wraps
    // negative (`filetime_ns - 2^64`), and on libstdc++ (`file_clock` uses 2174) it is negative by
    // 6,437,664,000 s. Convert stored values to Unix-epoch nanoseconds in place so existing rows
    // match `FileTimeToUnixNs` without re-hashing and sort accurately against Library timestamps.
    #ifdef _WIN32
    static constexpr const char* kMigrateMtimeSql =
        "UPDATE index_locations SET mtime_ns = mtime_ns + 6802270473709551616 "
        "WHERE mtime_ns < -1000000000000000000;";
    #else
    static constexpr const char* kMigrateMtimeSql =
        "UPDATE index_locations SET mtime_ns = mtime_ns + 6437664000000000000 "
        "WHERE mtime_ns < -1000000000000000000;";
    #endif

    if (sqlite3_exec(mDb, kMigrateMtimeSql, nullptr, nullptr, &errMsg) != SQLITE_OK)
    {
        error = errMsg != nullptr ? errMsg : sqlite3_errmsg(mDb);

        if (errMsg != nullptr)
        {
            sqlite3_free(errMsg);
        }

        return false;
    }

#endif

    return true;
}

std::optional<LocationFastCheck> LocalResourceIndex::GetLocationFastCheck(const std::string& normalizedPath) const
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || normalizedPath.empty())
    {
        return std::nullopt;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "SELECT entry_id, root_id, size_bytes, mtime_ns, status FROM index_locations WHERE normalized_path = ?1;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return std::nullopt;
    }

    sqlite3_bind_text(stmt, 1, normalizedPath.c_str(), static_cast<int>(normalizedPath.size()), SQLITE_TRANSIENT);

    std::optional<LocationFastCheck> result;

    if (sqlite3_step(stmt) == SQLITE_ROW)
    {
        LocationFastCheck check;
        check.entryId = ColumnText(stmt, 0);
        check.rootId = ColumnText(stmt, 1);
        check.sizeBytes = sqlite3_column_int64(stmt, 2);
        check.mtimeNs = sqlite3_column_int64(stmt, 3);
        check.status = ColumnText(stmt, 4);
        result = std::move(check);
    }

    sqlite3_finalize(stmt);
    return result;
}

std::unordered_map<std::string, LocationFastCheck> LocalResourceIndex::GetLocationFastChecksForRoot(
    const std::string& rootId) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::unordered_map<std::string, LocationFastCheck> result;

    if (mDb == nullptr || rootId.empty())
    {
        return result;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "SELECT normalized_path, entry_id, size_bytes, mtime_ns, status FROM index_locations WHERE root_id = ?1;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return result;
    }

    sqlite3_bind_text(stmt, 1, rootId.c_str(), static_cast<int>(rootId.size()), SQLITE_TRANSIENT);

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        LocationFastCheck check;
        check.entryId = ColumnText(stmt, 1);
        check.rootId = rootId;
        check.sizeBytes = sqlite3_column_int64(stmt, 2);
        check.mtimeNs = sqlite3_column_int64(stmt, 3);
        check.status = ColumnText(stmt, 4);
        result.emplace(ColumnText(stmt, 0), std::move(check));
    }

    sqlite3_finalize(stmt);
    return result;
}

bool LocalResourceIndex::TouchLocationPresent(const std::string& normalizedPath, const std::string& rootId,
                                              std::int64_t seenAt)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || normalizedPath.empty())
    {
        return false;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "UPDATE index_locations SET status = 'present', root_id = ?2, last_seen_at = ?3 WHERE normalized_path = ?1;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return false;
    }

    sqlite3_bind_text(stmt, 1, normalizedPath.c_str(), static_cast<int>(normalizedPath.size()), SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, rootId.c_str(), static_cast<int>(rootId.size()), SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 3, seenAt);
    const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
    sqlite3_finalize(stmt);
    return ok;
}

std::string LocalResourceIndex::UpsertFile(const IndexedFileUpsert& item)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || item.contentHash.empty() || item.displayPath.empty())
    {
        return {};
    }

    const std::string entryId = MakeLocalIndexId(item.contentHash);
    const std::string normPath = NormalizeIndexPath(item.displayPath);
    const std::int64_t now = NowEpochSeconds();
    const std::string fileMetaStr =
        SafeDump(item.fileMetadata.is_object() ? item.fileMetadata : nlohmann::json::object());

    // Insert or update entry: preserve existing user display_name/category/tags/external_metadata.
    {
        sqlite3_stmt* stmt = nullptr;
        static constexpr const char* kEntrySql = R"SQL(
INSERT INTO index_entries (
    id, content_hash, resource_type, display_name, file_metadata_json, first_seen_at, updated_at
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
ON CONFLICT(content_hash) DO UPDATE SET
    file_metadata_json = CASE WHEN excluded.file_metadata_json != '{}' THEN excluded.file_metadata_json ELSE index_entries.file_metadata_json END,
    display_name = CASE WHEN index_entries.display_name = '' THEN excluded.display_name ELSE index_entries.display_name END,
    updated_at = excluded.updated_at;
)SQL";

        if (sqlite3_prepare_v2(mDb, kEntrySql, -1, &stmt, nullptr) != SQLITE_OK)
        {
            return {};
        }

        sqlite3_bind_text(stmt, 1, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 2, item.contentHash.c_str(), static_cast<int>(item.contentHash.size()),
                          SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 3, item.resourceType.c_str(), static_cast<int>(item.resourceType.size()),
                          SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 4, item.defaultDisplayName.c_str(), static_cast<int>(item.defaultDisplayName.size()),
                          SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 5, fileMetaStr.c_str(), static_cast<int>(fileMetaStr.size()), SQLITE_TRANSIENT);
        sqlite3_bind_int64(stmt, 6, now);
        const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
        sqlite3_finalize(stmt);

        if (!ok)
        {
            return {};
        }
    }

    // Upsert location as present.
    {
        sqlite3_stmt* stmt = nullptr;
        static constexpr const char* kLocSql = R"SQL(
INSERT INTO index_locations (
    normalized_path, entry_id, root_id, display_path, file_name, size_bytes, mtime_ns, status, last_seen_at
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'present', ?8)
ON CONFLICT(normalized_path) DO UPDATE SET
    entry_id = excluded.entry_id,
    root_id = excluded.root_id,
    display_path = excluded.display_path,
    file_name = excluded.file_name,
    size_bytes = excluded.size_bytes,
    mtime_ns = excluded.mtime_ns,
    status = 'present',
    last_seen_at = excluded.last_seen_at;
)SQL";

        if (sqlite3_prepare_v2(mDb, kLocSql, -1, &stmt, nullptr) != SQLITE_OK)
        {
            return {};
        }

        sqlite3_bind_text(stmt, 1, normPath.c_str(), static_cast<int>(normPath.size()), SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 2, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 3, item.rootId.c_str(), static_cast<int>(item.rootId.size()), SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 4, item.displayPath.c_str(), static_cast<int>(item.displayPath.size()),
                          SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 5, item.fileName.c_str(), static_cast<int>(item.fileName.size()), SQLITE_TRANSIENT);
        sqlite3_bind_int64(stmt, 6, item.sizeBytes);
        sqlite3_bind_int64(stmt, 7, item.mtimeNs);
        sqlite3_bind_int64(stmt, 8, now);
        const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
        sqlite3_finalize(stmt);

        if (!ok)
        {
            return {};
        }
    }

    return entryId;
}

int LocalResourceIndex::MarkRootOffline(const std::string& rootId)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || rootId.empty())
    {
        return 0;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "UPDATE index_locations SET status = 'offline' WHERE root_id = ?1 AND status = 'present';";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return 0;
    }

    sqlite3_bind_text(stmt, 1, rootId.c_str(), static_cast<int>(rootId.size()), SQLITE_TRANSIENT);
    const int marked = sqlite3_step(stmt) == SQLITE_DONE ? sqlite3_changes(mDb) : 0;
    sqlite3_finalize(stmt);
    return marked;
}

int LocalResourceIndex::MarkUnseenUnderRootMissing(const std::string& rootId,
                                                   const std::set<std::string>& seenNormalizedPaths)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || rootId.empty())
    {
        return 0;
    }

    std::vector<std::string> toMarkMissing;
    {
        sqlite3_stmt* stmt = nullptr;
        static constexpr const char* kSel =
            "SELECT normalized_path FROM index_locations WHERE root_id = ?1 AND status != 'missing';";

        if (sqlite3_prepare_v2(mDb, kSel, -1, &stmt, nullptr) != SQLITE_OK)
        {
            return 0;
        }

        sqlite3_bind_text(stmt, 1, rootId.c_str(), static_cast<int>(rootId.size()), SQLITE_TRANSIENT);

        while (sqlite3_step(stmt) == SQLITE_ROW)
        {
            std::string p = ColumnText(stmt, 0);

            if (seenNormalizedPaths.find(p) == seenNormalizedPaths.end())
            {
                toMarkMissing.push_back(std::move(p));
            }
        }

        sqlite3_finalize(stmt);
    }

    if (toMarkMissing.empty())
    {
        return 0;
    }

    sqlite3_exec(mDb, "BEGIN IMMEDIATE;", nullptr, nullptr, nullptr);
    sqlite3_stmt* upd = nullptr;
    static constexpr const char* kUpd = "UPDATE index_locations SET status = 'missing' WHERE normalized_path = ?1;";
    int count = 0;

    if (sqlite3_prepare_v2(mDb, kUpd, -1, &upd, nullptr) == SQLITE_OK)
    {
        for (const auto& p : toMarkMissing)
        {
            sqlite3_reset(upd);
            sqlite3_clear_bindings(upd);
            sqlite3_bind_text(upd, 1, p.c_str(), static_cast<int>(p.size()), SQLITE_TRANSIENT);

            if (sqlite3_step(upd) == SQLITE_DONE)
            {
                ++count;
            }
        }

        sqlite3_finalize(upd);
    }

    sqlite3_exec(mDb, "COMMIT;", nullptr, nullptr, nullptr);
    return count;
}

bool LocalResourceIndex::UpdateExternalMetadata(const std::string& contentHash, const nlohmann::json& externalMetadata)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || contentHash.empty() || !externalMetadata.is_object())
    {
        return false;
    }

    const std::string metaStr = SafeDump(externalMetadata);
    const std::int64_t now = NowEpochSeconds();
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "UPDATE index_entries SET external_metadata_json = ?1, updated_at = ?2 WHERE content_hash = ?3;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return false;
    }

    sqlite3_bind_text(stmt, 1, metaStr.c_str(), static_cast<int>(metaStr.size()), SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 2, now);
    sqlite3_bind_text(stmt, 3, contentHash.c_str(), static_cast<int>(contentHash.size()), SQLITE_TRANSIENT);
    const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
    sqlite3_finalize(stmt);
    return ok;
}

bool LocalResourceIndex::UpdateUserMetadata(const std::string& entryId, const std::string& displayName,
                                            const std::string& category, const std::vector<std::string>& tags,
                                            const nlohmann::json& userMetadata)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || entryId.empty())
    {
        return false;
    }

    const std::string tagsStr = SafeDump(nlohmann::json(tags));
    const std::string userStr = SafeDump(userMetadata.is_object() ? userMetadata : nlohmann::json::object());
    const std::int64_t now = NowEpochSeconds();
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "UPDATE index_entries SET display_name = ?1, category = ?2, tags_json = ?3, user_metadata_json = ?4, updated_at = ?5 WHERE id = ?6;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return false;
    }

    sqlite3_bind_text(stmt, 1, displayName.c_str(), static_cast<int>(displayName.size()), SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, category.c_str(), static_cast<int>(category.size()), SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 3, tagsStr.c_str(), static_cast<int>(tagsStr.size()), SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 4, userStr.c_str(), static_cast<int>(userStr.size()), SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 5, now);
    sqlite3_bind_text(stmt, 6, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);
    const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
    sqlite3_finalize(stmt);
    return ok;
}

bool LocalResourceIndex::UpdateEntryTags(const std::string& entryId, const std::vector<std::string>& tags)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || entryId.empty())
    {
        return false;
    }

    const std::string tagsStr = SafeDump(nlohmann::json(tags));
    const std::int64_t now = NowEpochSeconds();
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql = "UPDATE index_entries SET tags_json = ?1, updated_at = ?2 WHERE id = ?3;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return false;
    }

    sqlite3_bind_text(stmt, 1, tagsStr.c_str(), static_cast<int>(tagsStr.size()), SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 2, now);
    sqlite3_bind_text(stmt, 3, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);
    const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
    sqlite3_finalize(stmt);
    return ok;
}

int LocalResourceIndex::RenameOrDeleteTag(const std::string& oldTag, const std::string& newTag)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr)
    {
        return 0;
    }

    const std::string targetNorm = NormalizeTagStr(oldTag);

    if (targetNorm.empty())
    {
        return 0;
    }

    const std::string replacement = TrimStr(newTag);
    const std::string repNorm = NormalizeTagStr(replacement);

    sqlite3_stmt* sel = nullptr;
    static constexpr const char* kSel = "SELECT id, tags_json FROM index_entries WHERE tags_json != '[]';";

    if (sqlite3_prepare_v2(mDb, kSel, -1, &sel, nullptr) != SQLITE_OK)
    {
        return 0;
    }

    std::vector<std::pair<std::string, std::string>> updates;

    while (sqlite3_step(sel) == SQLITE_ROW)
    {
        const std::string id = ColumnText(sel, 0);
        const auto current = ParseStringArray(ColumnText(sel, 1));
        std::vector<std::string> next;
        std::set<std::string> seen;
        bool changed = false;

        for (const auto& raw : current)
        {
            const std::string trimmed = TrimStr(raw);

            if (trimmed.empty())
            {
                continue;
            }

            const std::string norm = NormalizeTagStr(trimmed);

            if (norm == targetNorm)
            {
                changed = true;

                if (!replacement.empty() && seen.insert(repNorm).second)
                {
                    next.push_back(replacement);
                }

                continue;
            }

            if (seen.insert(norm).second)
            {
                next.push_back(trimmed);
            }
        }

        if (changed)
        {
            updates.emplace_back(id, SafeDump(nlohmann::json(next)));
        }
    }

    sqlite3_finalize(sel);

    if (updates.empty())
    {
        return 0;
    }

    const std::int64_t now = NowEpochSeconds();
    sqlite3_exec(mDb, "BEGIN IMMEDIATE;", nullptr, nullptr, nullptr);
    sqlite3_stmt* upd = nullptr;
    static constexpr const char* kUpd = "UPDATE index_entries SET tags_json = ?1, updated_at = ?2 WHERE id = ?3;";
    int count = 0;

    if (sqlite3_prepare_v2(mDb, kUpd, -1, &upd, nullptr) == SQLITE_OK)
    {
        for (const auto& [id, tagsStr] : updates)
        {
            sqlite3_reset(upd);
            sqlite3_clear_bindings(upd);
            sqlite3_bind_text(upd, 1, tagsStr.c_str(), static_cast<int>(tagsStr.size()), SQLITE_TRANSIENT);
            sqlite3_bind_int64(upd, 2, now);
            sqlite3_bind_text(upd, 3, id.c_str(), static_cast<int>(id.size()), SQLITE_TRANSIENT);

            if (sqlite3_step(upd) == SQLITE_DONE)
            {
                ++count;
            }
        }

        sqlite3_finalize(upd);
    }

    sqlite3_exec(mDb, "COMMIT;", nullptr, nullptr, nullptr);
    return count;
}

bool LocalResourceIndex::RemoveEntry(const std::string& entryId)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || entryId.empty())
    {
        return false;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql = "DELETE FROM index_entries WHERE id = ?1;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return false;
    }

    sqlite3_bind_text(stmt, 1, entryId.c_str(), static_cast<int>(entryId.size()), SQLITE_TRANSIENT);
    const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
    sqlite3_finalize(stmt);
    return ok;
}

bool LocalResourceIndex::RemoveLocation(const std::string& normalizedPath)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr || normalizedPath.empty())
    {
        return false;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql = "DELETE FROM index_locations WHERE normalized_path = ?1;";

    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return false;
    }

    sqlite3_bind_text(stmt, 1, normalizedPath.c_str(), static_cast<int>(normalizedPath.size()), SQLITE_TRANSIENT);
    const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
    sqlite3_finalize(stmt);
    return ok;
}

int LocalResourceIndex::RemoveMissingLocations()
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mDb == nullptr)
    {
        return 0;
    }

    sqlite3_exec(mDb, "BEGIN IMMEDIATE;", nullptr, nullptr, nullptr);
    int removed = 0;
    {
        sqlite3_stmt* delLoc = nullptr;

        if (sqlite3_prepare_v2(mDb, "DELETE FROM index_locations WHERE status = 'missing';", -1, &delLoc, nullptr) ==
            SQLITE_OK)
        {
            if (sqlite3_step(delLoc) == SQLITE_DONE)
            {
                removed = sqlite3_changes(mDb);
            }

            sqlite3_finalize(delLoc);
        }
    }
    sqlite3_exec(mDb, "DELETE FROM index_entries WHERE id NOT IN (SELECT DISTINCT entry_id FROM index_locations);",
                 nullptr, nullptr, nullptr);
    sqlite3_exec(mDb, "COMMIT;", nullptr, nullptr, nullptr);
    return removed;
}
} // namespace guitarfx::storage
