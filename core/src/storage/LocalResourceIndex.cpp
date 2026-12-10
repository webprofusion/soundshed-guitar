#include "storage/LocalResourceIndex.h"

#include "util/FileSystem.h"
#include "util/PathEncoding.h"

#include <sqlite3.h>

#include <algorithm>
#include <cctype>
#include <chrono>

namespace guitarfx::storage
{
namespace
{
std::int64_t NowEpochSeconds()
{
    return std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch())
        .count();
}

std::string ColumnText(sqlite3_stmt* stmt, int col)
{
    const unsigned char* text = sqlite3_column_text(stmt, col);
    const int bytes = sqlite3_column_bytes(stmt, col);
    return text != nullptr && bytes > 0 ? std::string(reinterpret_cast<const char*>(text), static_cast<std::size_t>(bytes))
                                        : std::string();
}

nlohmann::json ParseJsonObject(const std::string& raw)
{
    if (raw.empty())
    {
        return nlohmann::json::object();
    }
    auto parsed = nlohmann::json::parse(raw, nullptr, false);
    return parsed.is_object() ? std::move(parsed) : nlohmann::json::object();
}

std::vector<std::string> ParseStringArray(const std::string& raw)
{
    std::vector<std::string> out;
    if (raw.empty())
    {
        return out;
    }
    auto parsed = nlohmann::json::parse(raw, nullptr, false);
    if (!parsed.is_array())
    {
        return out;
    }
    for (const auto& v : parsed)
    {
        if (v.is_string())
        {
            auto s = v.get<std::string>();
            if (!s.empty())
            {
                out.push_back(std::move(s));
            }
        }
    }
    return out;
}

std::string SafeDump(const nlohmann::json& j)
{
    return j.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace);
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
    const int rc = sqlite3_open_v2(utf8Path.c_str(), &mDb, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX, nullptr);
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
        "SELECT entry_id, size_bytes, mtime_ns, status FROM index_locations WHERE normalized_path = ?1;";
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
        check.sizeBytes = sqlite3_column_int64(stmt, 1);
        check.mtimeNs = sqlite3_column_int64(stmt, 2);
        check.status = ColumnText(stmt, 3);
        result = std::move(check);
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
    const std::string fileMetaStr = SafeDump(item.fileMetadata.is_object() ? item.fileMetadata : nlohmann::json::object());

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
        sqlite3_bind_text(stmt, 2, item.contentHash.c_str(), static_cast<int>(item.contentHash.size()), SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 3, item.resourceType.c_str(), static_cast<int>(item.resourceType.size()), SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 4, item.defaultDisplayName.c_str(), static_cast<int>(item.defaultDisplayName.size()), SQLITE_TRANSIENT);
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
        sqlite3_bind_text(stmt, 4, item.displayPath.c_str(), static_cast<int>(item.displayPath.size()), SQLITE_TRANSIENT);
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

bool LocalResourceIndex::MarkRootOffline(const std::string& rootId)
{
    std::lock_guard<std::mutex> lock(mMutex);
    if (mDb == nullptr || rootId.empty())
    {
        return false;
    }

    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "UPDATE index_locations SET status = 'offline' WHERE root_id = ?1 AND status = 'present';";
    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return false;
    }
    sqlite3_bind_text(stmt, 1, rootId.c_str(), static_cast<int>(rootId.size()), SQLITE_TRANSIENT);
    const bool ok = sqlite3_step(stmt) == SQLITE_DONE;
    sqlite3_finalize(stmt);
    return ok;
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
    static constexpr const char* kUpd =
        "UPDATE index_locations SET status = 'missing' WHERE normalized_path = ?1;";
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

std::vector<LocalIndexEntry> LocalResourceIndex::GetEntriesInFolder(const std::string& folderPath) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::vector<LocalIndexEntry> out;
    if (mDb == nullptr || folderPath.empty())
    {
        return out;
    }
    const std::string prefix = NormalizeIndexPath(folderPath) + "/";
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "SELECT DISTINCT entry_id, normalized_path FROM index_locations WHERE normalized_path LIKE ?1;";
    if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }
    const std::string pattern = prefix + "%";
    sqlite3_bind_text(stmt, 1, pattern.c_str(), static_cast<int>(pattern.size()), SQLITE_TRANSIENT);
    std::set<std::string> ids;
    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const std::string id = ColumnText(stmt, 0);
        const std::string norm = ColumnText(stmt, 1);
        // Direct child only: no further '/' after prefix.
        if (norm.size() > prefix.size() && norm.find('/', prefix.size()) == std::string::npos)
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
                                                             const std::string& statusFilter,
                                                             bool duplicatesOnly) const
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
                ++present;
            else if (loc.status == "offline")
                ++offline;
            else
                ++missing;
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

namespace
{
std::string LowerAsciiStr(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

std::string NormalizeTagStr(const std::string& raw)
{
    std::string out;
    bool inSpace = false;
    for (const char c : raw)
    {
        if (std::isspace(static_cast<unsigned char>(c)))
        {
            inSpace = true;
            continue;
        }
        if (inSpace && !out.empty())
        {
            out += ' ';
        }
        inSpace = false;
        out += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }
    return out;
}

std::string TrimStr(const std::string& raw)
{
    const auto first = raw.find_first_not_of(" \t\r\n");
    if (first == std::string::npos)
    {
        return {};
    }
    return raw.substr(first, raw.find_last_not_of(" \t\r\n") - first + 1);
}

bool LocationMatchesPrefix(const std::string& normLocPath, const std::string& normPrefix)
{
    if (normPrefix.empty())
    {
        return true;
    }
    return normLocPath == normPrefix ||
           (normLocPath.size() > normPrefix.size() && normLocPath.rfind(normPrefix, 0) == 0 &&
            normLocPath[normPrefix.size()] == '/');
}

void AppendJsonStrings(const nlohmann::json& obj, std::string& out)
{
    if (!obj.is_object())
    {
        return;
    }
    for (const auto& [key, val] : obj.items())
    {
        if (val.is_string())
        {
            out += ' ';
            out += val.get<std::string>();
        }
    }
}
} // namespace

std::vector<LocalIndexEntry> LocalResourceIndex::SearchEntries(const std::string& folderPrefix,
                                                               const std::string& query,
                                                               const std::string& resourceType,
                                                               const std::string& statusFilter,
                                                               bool duplicatesOnly,
                                                               const std::vector<std::string>& requiredTags,
                                                               int limit) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    std::vector<LocalIndexEntry> out;
    if (mDb == nullptr)
    {
        return out;
    }

    const std::string normPrefix = folderPrefix.empty() ? std::string() : NormalizeIndexPath(folderPrefix);
    const std::string qLower = LowerAsciiStr(TrimStr(query));
    std::vector<std::string> wantedTags;
    for (const auto& t : requiredTags)
    {
        const auto nt = NormalizeTagStr(t);
        if (!nt.empty())
        {
            wantedTags.push_back(nt);
        }
    }

    sqlite3_stmt* stmt = nullptr;
    std::string sql = "SELECT id FROM index_entries";
    if (!resourceType.empty() && resourceType != "all")
    {
        sql += " WHERE resource_type = ?1";
    }
    sql += " ORDER BY display_name COLLATE NOCASE ASC;";
    if (sqlite3_prepare_v2(mDb, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }
    if (!resourceType.empty() && resourceType != "all")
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
        if (limit > 0 && static_cast<int>(out.size()) >= limit)
        {
            break;
        }
        auto entry = LoadEntryLocked(id);
        if (!entry)
        {
            continue;
        }

        int present = 0;
        int offline = 0;
        int missing = 0;
        bool inPrefix = normPrefix.empty();
        for (const auto& loc : entry->locations)
        {
            if (loc.status == "present")
                ++present;
            else if (loc.status == "offline")
                ++offline;
            else
                ++missing;

            if (!inPrefix && LocationMatchesPrefix(loc.normalizedPath, normPrefix))
            {
                inPrefix = true;
            }
        }
        if (!inPrefix)
        {
            continue;
        }
        if (duplicatesOnly && present < 2)
        {
            continue;
        }
        if (statusFilter == "present" && present == 0)
        {
            continue;
        }
        if (statusFilter == "offline" && offline == 0)
        {
            continue;
        }
        if (statusFilter == "missing" && missing == 0)
        {
            continue;
        }

        if (!wantedTags.empty())
        {
            std::vector<std::string> entryTags;
            for (const auto& t : entry->tags)
            {
                entryTags.push_back(NormalizeTagStr(t));
            }
            bool allMatch = true;
            for (const auto& wanted : wantedTags)
            {
                if (std::find(entryTags.begin(), entryTags.end(), wanted) == entryTags.end())
                {
                    allMatch = false;
                    break;
                }
            }
            if (!allMatch)
            {
                continue;
            }
        }

        if (!qLower.empty())
        {
            std::string hay = entry->displayName + " " + entry->category;
            for (const auto& t : entry->tags)
            {
                hay += ' ';
                hay += t;
            }
            for (const auto& loc : entry->locations)
            {
                hay += ' ';
                hay += loc.fileName;
                hay += ' ';
                hay += loc.displayPath;
            }
            AppendJsonStrings(entry->fileMetadata, hay);
            AppendJsonStrings(entry->externalMetadata, hay);
            if (LowerAsciiStr(hay).find(qLower) == std::string::npos)
            {
                continue;
            }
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
    sqlite3_stmt* stmt = nullptr;
    std::string sql = "SELECT DISTINCT e.id, e.tags_json FROM index_entries e";
    if (!normPrefix.empty())
    {
        sql += " JOIN index_locations l ON l.entry_id = e.id WHERE l.normalized_path LIKE ?1";
        if (!resourceType.empty() && resourceType != "all")
        {
            sql += " AND e.resource_type = ?2";
        }
    }
    else if (!resourceType.empty() && resourceType != "all")
    {
        sql += " WHERE e.resource_type = ?1";
    }
    sql += ";";

    if (sqlite3_prepare_v2(mDb, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return out;
    }
    std::string prefixPattern;
    if (!normPrefix.empty())
    {
        prefixPattern = normPrefix + "/%";
        sqlite3_bind_text(stmt, 1, prefixPattern.c_str(), static_cast<int>(prefixPattern.size()), SQLITE_TRANSIENT);
        if (!resourceType.empty() && resourceType != "all")
        {
            sqlite3_bind_text(stmt, 2, resourceType.c_str(), static_cast<int>(resourceType.size()), SQLITE_TRANSIENT);
        }
    }
    else if (!resourceType.empty() && resourceType != "all")
    {
        sqlite3_bind_text(stmt, 1, resourceType.c_str(), static_cast<int>(resourceType.size()), SQLITE_TRANSIENT);
    }

    std::map<std::string, std::pair<std::string, int>> counts;
    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const auto tags = ParseStringArray(ColumnText(stmt, 1));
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
    sqlite3_exec(
        mDb, "DELETE FROM index_entries WHERE id NOT IN (SELECT DISTINCT entry_id FROM index_locations);", nullptr,
        nullptr, nullptr);
    sqlite3_exec(mDb, "COMMIT;", nullptr, nullptr, nullptr);
    return removed;
}
} // namespace guitarfx::storage
