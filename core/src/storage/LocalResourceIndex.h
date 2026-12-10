#pragma once

/**
 * LocalResourceIndex.h — semi-permanent SQLite index for Local Folders (.nam / IR files).
 *
 * Uses a dedicated SQLite database (`local-index.db` alongside `soundshed.db`) with
 * relational indexed columns (`content_hash`, `normalized_path`, `root_id`, `status`)
 * paired with flexible JSON columns (`tags_json`, `file_metadata_json`,
 * `external_metadata_json`, `user_metadata_json`).
 *
 * Design guarantees:
 *  - Content identity by `content_hash` (`nam-content-v1:...` / `ir-content-v1:...`),
 *    so moving or renaming a file and reindexing reconciles it to the same entry.
 *  - Semi-permanent: missing files and unplugged removable drives never delete entries;
 *    entries are only removed by explicit manual user action (`RemoveEntry`).
 *  - Fast-skip reindexing via `(normalized_path, size_bytes, mtime_ns)`.
 *  - Cross-referencing with ResourceLibrary and duplicate detection by `content_hash`.
 */

#include <cstdint>
#include <filesystem>
#include <map>
#include <mutex>
#include <nlohmann/json.hpp>
#include <optional>
#include <set>
#include <string>
#include <vector>

struct sqlite3;

namespace guitarfx::storage
{
inline constexpr const char* kLocalIndexIdPrefix = "idx:";

[[nodiscard]] bool IsLocalIndexId(std::string_view id);
[[nodiscard]] std::string MakeLocalIndexId(std::string_view contentHash);
[[nodiscard]] std::string ExtractHashFromLocalIndexId(std::string_view id);
[[nodiscard]] std::string NormalizeIndexPath(const std::string& path);
[[nodiscard]] std::string NormalizeIndexPath(const std::filesystem::path& path);

struct LocalIndexLocation
{
    std::string normalizedPath;
    std::string entryId;
    std::string rootId;
    std::string displayPath;
    std::string fileName;
    std::int64_t sizeBytes = 0;
    std::int64_t mtimeNs = 0;
    std::string status = "present"; // "present" | "offline" | "missing"
    std::int64_t lastSeenAt = 0;
};

struct LocalIndexEntry
{
    std::string id; // "idx:<contentHash>"
    std::string contentHash;
    std::string resourceType; // "nam" | "ir"
    std::string displayName;
    std::string category;
    std::vector<std::string> tags;
    nlohmann::json fileMetadata = nlohmann::json::object();
    nlohmann::json externalMetadata = nlohmann::json::object();
    nlohmann::json userMetadata = nlohmann::json::object();
    std::int64_t firstSeenAt = 0;
    std::int64_t updatedAt = 0;
    std::vector<LocalIndexLocation> locations;
};

struct LocationFastCheck
{
    std::string entryId;
    std::int64_t sizeBytes = 0;
    std::int64_t mtimeNs = 0;
    std::string status;
};

struct IndexedFileUpsert
{
    std::string contentHash;
    std::string resourceType;
    std::string rootId;
    std::string displayPath;
    std::string fileName;
    std::string defaultDisplayName;
    std::int64_t sizeBytes = 0;
    std::int64_t mtimeNs = 0;
    nlohmann::json fileMetadata = nlohmann::json::object();
};

struct LocalIndexStats
{
    std::int64_t totalEntries = 0;
    std::int64_t presentLocations = 0;
    std::int64_t offlineLocations = 0;
    std::int64_t missingLocations = 0;
    std::int64_t duplicateEntries = 0;
};

struct ContentHashCrossRef
{
    std::string entryId;
    int presentCount = 0;
    int offlineCount = 0;
    int missingCount = 0;
    std::string firstPresentPath;
    nlohmann::json externalMetadata = nlohmann::json::object();
};

class LocalResourceIndex
{
  public:
    LocalResourceIndex();
    ~LocalResourceIndex();

    LocalResourceIndex(const LocalResourceIndex&) = delete;
    LocalResourceIndex& operator=(const LocalResourceIndex&) = delete;

    bool Open(const std::filesystem::path& dbPath, std::string& error);
    void Close();
    [[nodiscard]] bool IsOpen() const;

    // Fast-path scanning helpers
    [[nodiscard]] std::optional<LocationFastCheck> GetLocationFastCheck(const std::string& normalizedPath) const;
    bool TouchLocationPresent(const std::string& normalizedPath, const std::string& rootId, std::int64_t seenAt);
    /// Upserts the content entry (preserving user tags/name/externalMetadata if already present)
    /// and registers/updates `displayPath` as a present location. Returns the stable entry ID.
    std::string UpsertFile(const IndexedFileUpsert& item);

    /// Marks present locations under `rootId` as `offline` (for unplugged removable drives / NAS).
    bool MarkRootOffline(const std::string& rootId);
    /// After a complete scan of a mounted `rootId`, marks any previously present/offline
    /// locations under `rootId` not in `seenNormalizedPaths` as `missing`.
    int MarkUnseenUnderRootMissing(const std::string& rootId, const std::set<std::string>& seenNormalizedPaths);

    // Move-tolerant resolution for presets & missing library entries
    [[nodiscard]] std::optional<std::filesystem::path> ResolvePresentPathByIdOrHash(std::string_view idOrHash) const;

    // Queries
    [[nodiscard]] std::optional<LocalIndexEntry> FindById(const std::string& entryId) const;
    [[nodiscard]] std::optional<LocalIndexEntry> FindByContentHash(const std::string& contentHash) const;
    [[nodiscard]] std::optional<LocalIndexEntry> FindByPath(const std::string& path) const;
    /// Returns all entries with at least one location directly inside `folderPath` (non-recursive).
    [[nodiscard]] std::vector<LocalIndexEntry> GetEntriesInFolder(const std::string& folderPath) const;
    /// Returns all entries matching optional filters (`resourceType`, `status`, `duplicatesOnly`).
    [[nodiscard]] std::vector<LocalIndexEntry> ListEntries(const std::string& resourceType = {},
                                                           const std::string& statusFilter = {},
                                                           bool duplicatesOnly = false) const;
    /// Recursive content-aware search across indexed locations.
    /// `folderPrefix` limits results to locations under that path (empty = all saved roots).
    /// `query` matches display name, file name, path, category, tags, and file/external metadata.
    /// `statusFilter` may be "", "present", "offline", "missing".
    [[nodiscard]] std::vector<LocalIndexEntry> SearchEntries(const std::string& folderPrefix = {},
                                                             const std::string& query = {},
                                                             const std::string& resourceType = {},
                                                             const std::string& statusFilter = {},
                                                             bool duplicatesOnly = false,
                                                             const std::vector<std::string>& requiredTags = {},
                                                             int limit = 500) const;
    /// Returns tag -> count pairs across indexed entries under `folderPrefix` (empty = all),
    /// sorted by count descending then tag name ascending.
    [[nodiscard]] std::vector<std::pair<std::string, int>> GetTagCounts(const std::string& folderPrefix = {},
                                                                        const std::string& resourceType = {}) const;
    /// Map of contentHash -> cross-reference summary (present/offline/missing counts & Tone3000 metadata).
    [[nodiscard]] std::map<std::string, ContentHashCrossRef> GetContentHashCrossRefs() const;
    [[nodiscard]] LocalIndexStats GetStats() const;

    // Metadata mutations (persisted semi-permanently)
    bool UpdateExternalMetadata(const std::string& contentHash, const nlohmann::json& externalMetadata);
    bool UpdateUserMetadata(const std::string& entryId, const std::string& displayName, const std::string& category,
                            const std::vector<std::string>& tags, const nlohmann::json& userMetadata);
    /// Updates only the tags of an entry (keeping displayName/category/userMetadata intact).
    bool UpdateEntryTags(const std::string& entryId, const std::vector<std::string>& tags);
    /// Renames `oldTag` to `newTag` (case-insensitive match, deduplicated) across all indexed
    /// entries, or deletes `oldTag` when `newTag` is empty. Returns updated entry count.
    int RenameOrDeleteTag(const std::string& oldTag, const std::string& newTag);

    // Explicit manual removal only
    bool RemoveEntry(const std::string& entryId);
    bool RemoveLocation(const std::string& normalizedPath);
    /// Removes all locations marked `missing` and deletes entries left with zero locations.
    /// Returns the number of missing locations removed.
    int RemoveMissingLocations();

  private:
    bool InitSchema(std::string& error);
    [[nodiscard]] std::optional<LocalIndexEntry> LoadEntryLocked(const std::string& entryId) const;
    [[nodiscard]] std::vector<LocalIndexLocation> LoadLocationsLocked(const std::string& entryId) const;

    mutable std::mutex mMutex;
    sqlite3* mDb = nullptr;
};
} // namespace guitarfx::storage
