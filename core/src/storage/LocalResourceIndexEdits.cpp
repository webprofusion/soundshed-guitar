/**
 * LocalResourceIndexEdits.cpp - what the user and the online look-ups add to an indexed file: its
 * name, category, tags and metadata.
 */

#include "storage/LocalResourceIndex.h"

#include "storage/LocalResourceIndexInternal.h"

#include <sqlite3.h>

#include <algorithm>
#include <cstdint>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::storage
{
using namespace index_detail;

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
} // namespace guitarfx::storage
