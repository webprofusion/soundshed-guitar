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

#include <chrono>
#include <cstdint>
#include <filesystem>
#include <map>
#include <mutex>
#include <nlohmann/json.hpp>
#include <optional>
#include <set>
#include <string>
#include <unordered_map>
#include <unordered_set>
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

/// Converts a filesystem timestamp to Unix-epoch nanoseconds without overflowing signed 64-bit
/// integers (`_File_time_clock` uses the 1601 FILETIME epoch on MSVC and 2174 on libstdc++).
[[nodiscard]] inline std::int64_t FileTimeToUnixNs(std::filesystem::file_time_type ftime)
{
#if defined(_MSC_VER)
    using FileTicks = std::chrono::duration<std::int64_t, std::ratio<1, 10000000>>;
    constexpr std::int64_t kWindowsToUnixEpochTicks = 116444736000000000LL;
    const auto ticks = std::chrono::duration_cast<FileTicks>(ftime.time_since_epoch()).count();
    return (ticks - kWindowsToUnixEpochTicks) * 100LL;
#elif defined(__GLIBCXX__)
    return std::chrono::duration_cast<std::chrono::nanoseconds>(
               std::filesystem::file_time_type::clock::to_sys(ftime).time_since_epoch())
        .count();
#else
    return std::chrono::duration_cast<std::chrono::nanoseconds>(ftime.time_since_epoch()).count();
#endif
}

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

/// The name a row for one location of `entry` shows. An entry keeps one display name for every
/// copy of its content, and by default that is the file name of whichever copy was scanned
/// first. A copy with another file name shows its own, so a folder of identical files under
/// different names does not list one name over and over. A name the user typed, or one read
/// from the file's metadata, matches no copy's file name and is shown for all of them.
[[nodiscard]] std::string DisplayNameForLocation(const LocalIndexEntry& entry, const LocalIndexLocation& location);

struct LocationFastCheck
{
    std::string entryId;
    std::string rootId;
    std::int64_t sizeBytes = 0;
    std::int64_t mtimeNs = 0;
    std::string status;
};

/// Summary of locations removed when pruning folders that are no longer configured.
/// Relocation maps are populated before deleting the removed rows so callers can
/// auto-heal library resources, presets, and active chains to the remaining copy.
struct LocalIndexPruneResult
{
    int removedLocations = 0;
    int removedEntries = 0;
    /// Normalized path of each removed location -> display path of a remaining present copy.
    std::unordered_map<std::string, std::string> relocationsByNormalizedPath;
    /// Content hash of entries that lost a location -> display path of a remaining present copy.
    std::unordered_map<std::string, std::string> relocationsByContentHash;
    /// Normalized paths of all locations removed by this prune (whether or not a copy remained).
    std::unordered_set<std::string> removedNormalizedPaths;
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

/// One library entry's facet-relevant facts (category and effective tags), used to aggregate
/// Kind/Tag facets across ResourceLibrary and LocalResourceIndex without double counting, and to
/// let index queries match categories and tags set on a file's library entry.
struct LocalIndexLibraryEntryInfo
{
    std::string id;
    std::string resourceType; // "nam" | "ir"
    std::string category;
    std::vector<std::string> tags;
};

/// What the caller knows of the resource library, for telling which indexed files are in it.
struct LocalIndexLibraryLookup
{
    /// Normalised file path (`NormalizeIndexPath`) -> library id.
    std::unordered_map<std::string, std::string> idByPath;
    /// Content hash -> library id.
    std::unordered_map<std::string, std::string> idByContentHash;
    /// Library ids the user has starred.
    std::unordered_set<std::string> favoriteIds;
    /// All "nam" and "ir" library entries, for aggregated facets and category/tag matching.
    std::vector<LocalIndexLibraryEntryInfo> entries;
    /// Library id -> index in `entries`.
    std::unordered_map<std::string, std::size_t> entryIndexById;
};

struct LocalIndexCategoryCount
{
    std::string resourceType; // "nam" | "ir"
    std::string category;
    int count = 0;
};

/// Aggregated Kind and Tag counts across the ResourceLibrary and LocalResourceIndex, with entries
/// present in both counted once and their category/tags merged.
struct LocalIndexFacets
{
    std::vector<LocalIndexCategoryCount> categories;
    std::vector<std::pair<std::string, int>> tagCounts;
    std::vector<std::pair<std::string, int>> namTagCounts;
    std::vector<std::pair<std::string, int>> irTagCounts;
};

enum class LocalIndexLibraryFilter
{
    Any,
    InLibrary,
    NotInLibrary
};

enum class LocalIndexSort
{
    Name,     ///< Display name, ignoring ASCII case.
    Modified, ///< The file's modification time.
    Size      ///< The file's size.
};

/// One search of the index (`LocalResourceIndex::QueryEntries`). Every filter is applied to every
/// entry before the result is sorted, counted and cut to a page.
struct LocalIndexQuery
{
    /// Limits results to entries with a location at or under this path (empty = everywhere).
    std::string folderPrefix;
    /// Matches display name, category, tags, file names, paths and file/external metadata.
    std::string text;
    /// "nam" | "ir"; empty or "all" for both.
    std::string resourceType;
    /// Category / kind filter (e.g. "amp", "Amps", "cab", "reverb", custom); empty or "all" for any.
    std::string category;
    /// "present" | "offline" | "missing": entries with a location in that state. Empty for any.
    std::string statusFilter;
    /// Only entries present at two or more locations.
    bool duplicatesOnly = false;
    /// Tags an entry must all carry (compared ignoring case and spacing).
    std::vector<std::string> requiredTags;
    /// Only this entry, as one row for each of its locations (present, offline and missing).
    /// `folderPrefix`, `statusFilter` and the library filters then apply to each location.
    std::string contentHash;
    LocalIndexLibraryFilter library = LocalIndexLibraryFilter::Any;
    /// Only files whose index entry id (`idx:<contentHash>`) or library entry is a favourite.
    bool favoritesOnly = false;
    /// Needed by `library` and `favoritesOnly`, and fills each row's `libraryId`. May be null.
    const LocalIndexLibraryLookup* libraryLookup = nullptr;
    LocalIndexSort sort = LocalIndexSort::Name;
    bool descending = false;
    /// Rows to skip, and the most to return (0 or less for no limit).
    std::int64_t offset = 0;
    int limit = 500;
};

struct LocalIndexQueryRow
{
    /// The entry with every location it has, the ones on disk first, then by path.
    LocalIndexEntry entry;
    /// Index into `entry.locations` of the location this row is about: the first one that fits the
    /// query's folder and status, or the first of all when none does.
    std::size_t primaryLocation = 0;
    /// How many of the entry's locations are present.
    int presentCount = 0;
    /// The library entry for this file, by path first and then by content hash; empty when none.
    std::string libraryId;
    /// True when `libraryId` was found by content hash and not by this location's path.
    bool libraryMatchedByHash = false;
};

struct LocalIndexQueryResult
{
    std::vector<LocalIndexQueryRow> rows;
    /// Matches before paging.
    std::int64_t total = 0;
    /// The offset the rows start at.
    std::int64_t offset = 0;
    bool hasMore = false;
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
    /// `GetLocationFastCheck` for every location filed under `rootId`, keyed by normalised path,
    /// in one statement: what a scan of that root compares the files it finds against.
    [[nodiscard]] std::unordered_map<std::string, LocationFastCheck> GetLocationFastChecksForRoot(
        const std::string& rootId) const;
    bool TouchLocationPresent(const std::string& normalizedPath, const std::string& rootId, std::int64_t seenAt);
    /// Upserts the content entry (preserving user tags/name/externalMetadata if already present)
    /// and registers/updates `displayPath` as a present location. Returns the stable entry ID.
    std::string UpsertFile(const IndexedFileUpsert& item);

    /// Marks present locations under `rootId` as `offline` (for unplugged removable drives / NAS).
    /// Returns how many it marked: none when the root was already offline.
    int MarkRootOffline(const std::string& rootId);
    /// After a complete scan of a mounted `rootId`, marks any previously present/offline
    /// locations under `rootId` not in `seenNormalizedPaths` as `missing`.
    int MarkUnseenUnderRootMissing(const std::string& rootId, const std::set<std::string>& seenNormalizedPaths);
    /// Removes locations that no longer belong to any configured root (neither `root_id` in
    /// `activeRootIds` nor `normalized_path` under any `activeRootPaths`) and deletes entries
    /// left with zero locations. Populates relocation maps for any removed location whose
    /// content still exists at a remaining present location.
    LocalIndexPruneResult PruneLocationsOutsideRoots(const std::unordered_set<std::string>& activeRootIds,
                                                     const std::vector<std::filesystem::path>& activeRootPaths);

    // Move-tolerant resolution for presets & missing library entries
    [[nodiscard]] std::optional<std::filesystem::path> ResolvePresentPathByIdOrHash(std::string_view idOrHash) const;

    // Queries
    [[nodiscard]] std::optional<LocalIndexEntry> FindById(const std::string& entryId) const;
    [[nodiscard]] std::optional<LocalIndexEntry> FindByContentHash(const std::string& contentHash) const;
    [[nodiscard]] std::optional<LocalIndexEntry> FindByPath(const std::string& path) const;
    /// Returns present locations matching `fileName` (case-insensitive) and optional `resourceType`,
    /// ordered most-recently-seen first. Used to auto-heal missing legacy references lacking `contentHash`.
    [[nodiscard]] std::vector<LocalIndexLocation> FindPresentLocationsByFileName(
        const std::string& fileName, const std::string& resourceType = {}) const;
    /// Returns all entries with at least one location directly inside `folderPath` (non-recursive).
    [[nodiscard]] std::vector<LocalIndexEntry> GetEntriesInFolder(const std::string& folderPath) const;
    /// Returns all entries matching optional filters (`resourceType`, `status`, `duplicatesOnly`).
    [[nodiscard]] std::vector<LocalIndexEntry> ListEntries(const std::string& resourceType = {},
                                                           const std::string& statusFilter = {},
                                                           bool duplicatesOnly = false) const;
    /// Recursive content-aware search across indexed locations: filtered, sorted, counted and
    /// then cut to the page asked for. Costs a fixed number of statements however large the index
    /// is, and reads metadata only for the page it returns (a text search also reads it for the
    /// entries that might match). Entries are in name order, then in the order they were indexed.
    [[nodiscard]] LocalIndexQueryResult QueryEntries(const LocalIndexQuery& query) const;
    /// `QueryEntries` for the first `limit` entries in name order, without paging or the library.
    /// `folderPrefix` limits results to locations under that path (empty = all saved roots).
    /// `query` matches display name, file name, path, category, tags, and file/external metadata.
    /// `statusFilter` may be "", "present", "offline", "missing".
    [[nodiscard]] std::vector<LocalIndexEntry> SearchEntries(
        const std::string& folderPrefix = {}, const std::string& query = {}, const std::string& resourceType = {},
        const std::string& statusFilter = {}, bool duplicatesOnly = false,
        const std::vector<std::string>& requiredTags = {}, int limit = 500) const;
    /// Returns tag -> count pairs across indexed entries under `folderPrefix` (empty = all),
    /// sorted by count descending then tag name ascending.
    [[nodiscard]] std::vector<std::pair<std::string, int>> GetTagCounts(const std::string& folderPrefix = {},
                                                                        const std::string& resourceType = {}) const;
    /// Returns aggregated category and tag counts across `library` and every indexed entry,
    /// deduplicating entries that appear in both by content hash or normalised path.
    [[nodiscard]] LocalIndexFacets GetAggregatedFacets(const LocalIndexLibraryLookup& library) const;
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
