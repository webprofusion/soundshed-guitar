/**
 * LocalResourceIndexSearch.cpp — LocalResourceIndex::QueryEntries, the search behind the folder
 * views.
 *
 * An index holds tens of thousands of entries, so the search never loads them one at a time. It
 * runs at most five statements however large the index is:
 *   1. the entries that pass what SQL can decide (type, content hash, "has tags", and for a text
 *      search a LIKE over the stored text that no match can fail), in name order. A plain listing
 *      reads this from idx_entries_name alone, without touching the table;
 *   2. the locations, folded into their entries as counts and the one location a row is about.
 *      Skipped when nothing asked depends on where the files are, for the price of a count that
 *      shows every entry still has one;
 *   3. and 4. the page's entries and their locations: the only place metadata is parsed.
 * Folder, status, copies, tags, the exact text match, library membership and the sort are decided
 * in memory over every candidate before the page is cut, so the total and the order are those of
 * the whole result.
 */

#include "storage/LocalResourceIndex.h"

#include "storage/LocalResourceIndexInternal.h"
#include "storage/LocalResourceIndexText.h"

#include <sqlite3.h>

#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

namespace guitarfx::storage
{
using namespace index_detail;

namespace
{
struct LocationBrief
{
    int statusRank = 2;
    std::string status;
    std::string displayPath;
    std::string normalizedPath; // filled only when the query needs it
    std::string fileName;       // filled only for a text match still undecided
    std::int64_t sizeBytes = 0;
    std::int64_t mtimeNs = 0;
};

bool SortsBefore(const LocationBrief& a, const LocationBrief& b)
{
    return a.statusRank != b.statusRank ? a.statusRank < b.statusRank : a.displayPath < b.displayPath;
}

/// What a text search still has to read of an entry whose name did not settle it.
struct PendingText
{
    std::string head; // "<display name> <category>", lower case
    std::string tagsJson;
    std::string fileMetadataJson;
    std::string externalMetadataJson;
    std::vector<LocationBrief> locations;
};

struct Candidate
{
    std::int64_t rowId = 0;
    std::string id;
    int present = 0;
    int offline = 0;
    int missing = 0;
    bool inPrefix = false;
    bool hasPrimary = false;
    bool primaryFits = false; // the primary is under the folder and in the state asked for
    bool categoryMatched = true;
    bool tagsMatched = true;
    std::string category;
    std::string tagsJson;
    LocationBrief primary;
    std::unique_ptr<PendingText> pendingText;
    std::vector<LocationBrief> locations; // content-hash query only: every location
};

struct RowRef
{
    std::size_t candidate = 0;
    int location = -1; // content-hash query: index into Candidate::locations
    std::int64_t sortKey = 0;
};

/// The match as it has always been made: the text anywhere in the entry's name, category, tags,
/// file names, paths and metadata strings, joined by spaces and compared in lower case.
bool MatchesText(const PendingText& pending, const TextSearch& text)
{
    std::string locations;

    for (const auto& loc : pending.locations)
    {
        locations += ' ';
        locations += loc.fileName;
        locations += ' ';
        locations += loc.displayPath;
    }

    locations = LowerAsciiStr(std::move(locations));

    if (locations.find(text.lower) != std::string::npos)
    {
        return true;
    }

    std::string tags;

    if (pending.tagsJson != "[]")
    {
        for (const auto& tag : ParseStringArray(pending.tagsJson))
        {
            tags += ' ';
            tags += tag;
        }
    }

    std::string metadata;
    AppendJsonStrings(pending.fileMetadataJson, metadata);
    AppendJsonStrings(pending.externalMetadataJson, metadata);

    const std::string hay =
        pending.head + LowerAsciiStr(std::move(tags)) + locations + LowerAsciiStr(std::move(metadata));
    return hay.find(text.lower) != std::string::npos;
}

bool HasAllTags(const std::string& tagsJson, const std::vector<std::string>& wanted,
                const std::vector<std::string>* extraTags = nullptr)
{
    std::vector<std::string> have;

    if (!tagsJson.empty() && tagsJson != "[]")
    {
        for (const auto& tag : ParseStringArray(tagsJson))
        {
            have.push_back(NormalizeTagStr(tag));
        }
    }

    if (extraTags != nullptr)
    {
        for (const auto& tag : *extraTags)
        {
            have.push_back(NormalizeTagStr(tag));
        }
    }

    return std::all_of(wanted.begin(), wanted.end(),
                       [&](const std::string& tag) { return std::find(have.begin(), have.end(), tag) != have.end(); });
}

/// The library entry for a file: the one at its path, or else the one with its content.
const std::string* FindLibraryId(const LocalIndexLibraryLookup* lookup, const std::string& normalizedPath,
                                 const std::string& contentHash, bool& matchedByHash)
{
    matchedByHash = false;

    if (lookup == nullptr)
    {
        return nullptr;
    }

    if (const auto byPath = lookup->idByPath.find(normalizedPath); byPath != lookup->idByPath.end())
    {
        return &byPath->second;
    }

    if (contentHash.empty())
    {
        return nullptr;
    }

    if (const auto byHash = lookup->idByContentHash.find(contentHash); byHash != lookup->idByContentHash.end())
    {
        matchedByHash = true;
        return &byHash->second;
    }

    return nullptr;
}

/// `entryId` is the entry's "idx:<content hash>" id.
bool PassesLibraryFilters(const LocalIndexQuery& query, const std::string& normalizedPath, const std::string& entryId,
                          const Candidate& candidate, const std::string& wantedCategoryKey,
                          const std::vector<std::string>& wantedTags)
{
    const bool needCategory = !candidate.categoryMatched;
    const bool needTags = !candidate.tagsMatched;

    if (query.library == LocalIndexLibraryFilter::Any && !query.favoritesOnly && !needCategory && !needTags)
    {
        return true;
    }

    bool matchedByHash = false;
    const std::string* libraryId =
        FindLibraryId(query.libraryLookup, normalizedPath, ExtractHashFromLocalIndexId(entryId), matchedByHash);

    if (query.library == LocalIndexLibraryFilter::InLibrary && libraryId == nullptr)
    {
        return false;
    }

    if (query.library == LocalIndexLibraryFilter::NotInLibrary && libraryId != nullptr)
    {
        return false;
    }

    if (query.favoritesOnly && (query.libraryLookup == nullptr ||
                                (!query.libraryLookup->favoriteIds.contains(entryId) &&
                                 (libraryId == nullptr || !query.libraryLookup->favoriteIds.contains(*libraryId)))))
    {
        return false;
    }

    if (!needCategory && !needTags)
    {
        return true;
    }

    if (libraryId == nullptr || query.libraryLookup == nullptr)
    {
        return false;
    }

    const auto entryIt = query.libraryLookup->entryIndexById.find(*libraryId);

    if (entryIt == query.libraryLookup->entryIndexById.end())
    {
        return false;
    }

    const auto& libEntry = query.libraryLookup->entries[entryIt->second];

    if (needCategory)
    {
        const std::string& effectiveCategory = !libEntry.category.empty() ? libEntry.category : candidate.category;

        if (CanonicalCategoryKey(effectiveCategory) != wantedCategoryKey)
        {
            return false;
        }
    }

    if (needTags && !HasAllTags(candidate.tagsJson, wantedTags, &libEntry.tags))
    {
        return false;
    }

    return true;
}

std::int64_t SortKey(LocalIndexSort sort, const LocationBrief& location)
{
    return sort == LocalIndexSort::Size ? location.sizeBytes : sort == LocalIndexSort::Modified ? location.mtimeNs : 0;
}

/// One snapshot for the statements of a search, so the page read last is the one counted first
/// even while another instance writes to the index.
class ReadTransaction
{
  public:
    explicit ReadTransaction(sqlite3* db)
        : mDb(db), mOpen(sqlite3_exec(db, "BEGIN;", nullptr, nullptr, nullptr) == SQLITE_OK)
    {
    }

    ~ReadTransaction()
    {
        if (mOpen)
        {
            sqlite3_exec(mDb, "COMMIT;", nullptr, nullptr, nullptr);
        }
    }

    ReadTransaction(const ReadTransaction&) = delete;
    ReadTransaction& operator=(const ReadTransaction&) = delete;

  private:
    sqlite3* mDb;
    bool mOpen;
};

/// Whether some entry has no location left: it has nothing to show, and only reading the
/// locations tells which it is. Two counts over indexes, where asking it of each entry in name
/// order would cost more than the listing.
bool HasEntryWithoutLocation(sqlite3* db)
{
    sqlite3_stmt* stmt = nullptr;
    static constexpr const char* kSql =
        "SELECT (SELECT COUNT(*) FROM index_entries) - (SELECT COUNT(DISTINCT entry_id) FROM index_locations);";

    if (sqlite3_prepare_v2(db, kSql, -1, &stmt, nullptr) != SQLITE_OK)
    {
        return true;
    }

    const bool some = sqlite3_step(stmt) != SQLITE_ROW || sqlite3_column_int64(stmt, 0) != 0;
    sqlite3_finalize(stmt);
    return some;
}

/// Statement 1: the entries SQL cannot rule out, in name order.
std::vector<Candidate> ReadCandidates(sqlite3* db, const LocalIndexQuery& query, const TextSearch& text,
                                      const std::vector<std::string>& wantedTags, const std::string& wantedCategoryKey,
                                      bool canInheritLibrary)
{
    std::vector<Candidate> candidates;
    const bool byType = !query.resourceType.empty() && query.resourceType != "all";
    const bool byHash = !query.contentHash.empty();
    const bool hasText = !text.lower.empty();
    const bool hasCategory = !wantedCategoryKey.empty();

    // A search of the text, category or tags reads the table, and is best left to scan it and sort.
    // Anything else needs only what idx_entries_name holds, already in order: the unary plus
    // keeps the planner from going through the type index to the table instead.
    const bool readsTable = hasText || !wantedTags.empty() || hasCategory;
    std::string sql = "SELECT e.rowid, e.id, ";
    sql += (hasText || !wantedTags.empty()) ? "e.tags_json, " : "NULL, ";
    sql += hasText ? "e.display_name, " : "NULL, ";
    sql += (hasText || hasCategory) ? "e.category, " : "NULL, ";
    sql += hasText ? "e.file_metadata_json, e.external_metadata_json" : "NULL, NULL";
    sql += " FROM index_entries e WHERE 1";

    if (byType)
    {
        sql += readsTable ? " AND e.resource_type = ?1" : " AND +e.resource_type = ?1";
    }

    if (byHash)
    {
        sql += " AND e.content_hash = ?2";
    }

    if (!wantedTags.empty() && !canInheritLibrary)
    {
        sql += " AND e.tags_json != '[]'";
    }

    for (std::size_t i = 0; i < text.likePatterns.size(); ++i)
    {
        const std::string like = " LIKE ?" + std::to_string(3 + i) + " ESCAPE '\\'";
        sql += " AND (e.display_name" + like + " OR e.category" + like + " OR e.tags_json" + like +
               " OR e.file_metadata_json" + like + " OR e.external_metadata_json" + like +
               " OR e.id IN (SELECT l.entry_id FROM index_locations l WHERE l.display_path" + like + " OR l.file_name" +
               like + "))";
    }

    sql += readsTable ? " ORDER BY +e.display_name COLLATE NOCASE ASC, e.rowid ASC;"
                      : " ORDER BY e.display_name COLLATE NOCASE ASC, e.rowid ASC;";

    sqlite3_stmt* stmt = nullptr;

    if (sqlite3_prepare_v2(db, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return candidates;
    }

    if (byType)
    {
        BindText(stmt, 1, query.resourceType);
    }

    if (byHash)
    {
        BindText(stmt, 2, ExtractHashFromLocalIndexId(query.contentHash));
    }

    for (std::size_t i = 0; i < text.likePatterns.size(); ++i)
    {
        BindText(stmt, static_cast<int>(3 + i), text.likePatterns[i]);
    }

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        bool tagsMatched = true;
        std::string tagsJson;

        if (!wantedTags.empty())
        {
            tagsJson = ColumnText(stmt, 2);
            tagsMatched = HasAllTags(tagsJson, wantedTags);

            if (!tagsMatched && !canInheritLibrary)
            {
                continue;
            }
        }

        bool categoryMatched = true;
        std::string categoryText;

        if (hasCategory)
        {
            categoryText = ColumnText(stmt, 4);
            categoryMatched = CanonicalCategoryKey(categoryText) == wantedCategoryKey;

            if (!categoryMatched && !canInheritLibrary)
            {
                continue;
            }
        }

        Candidate candidate;
        candidate.rowId = sqlite3_column_int64(stmt, 0);
        candidate.id = ColumnText(stmt, 1);
        candidate.categoryMatched = categoryMatched;
        candidate.tagsMatched = tagsMatched;

        if (!categoryMatched)
        {
            candidate.category = std::move(categoryText);
        }

        if (!tagsMatched && tagsJson != "[]")
        {
            candidate.tagsJson = std::move(tagsJson);
        }

        if (hasText)
        {
            std::string head = ColumnText(stmt, 3);
            head += ' ';
            head += ColumnView(stmt, 4);
            head = LowerAsciiStr(std::move(head));

            // Most matches are on the name, and are settled here without reading anything else.
            if (head.find(text.lower) == std::string::npos)
            {
                candidate.pendingText = std::make_unique<PendingText>();
                candidate.pendingText->head = std::move(head);
                candidate.pendingText->tagsJson = ColumnText(stmt, 2);
                candidate.pendingText->fileMetadataJson = ColumnText(stmt, 5);
                candidate.pendingText->externalMetadataJson = ColumnText(stmt, 6);
            }
        }

        candidates.push_back(std::move(candidate));
    }

    sqlite3_finalize(stmt);
    return candidates;
}

/// Statement 2: each candidate's locations, as counts, whether any is under the folder, and
/// the location its row is about (the first that fits the folder and status, in the order the
/// entry lists them; the first of all when none fits).
void ReadLocations(sqlite3* db, const LocalIndexQuery& query, const std::string& normPrefix, int wantedRank,
                   bool needNormalizedPathForMeta, std::vector<Candidate>& candidates)
{
    const bool byHash = !query.contentHash.empty();
    const bool needNormalizedPath =
        byHash || query.library != LocalIndexLibraryFilter::Any || query.favoritesOnly || needNormalizedPathForMeta;

    std::unordered_map<std::string_view, std::size_t> byId;
    byId.reserve(candidates.size());

    for (std::size_t i = 0; i < candidates.size(); ++i)
    {
        byId.emplace(candidates[i].id, i);
    }

    std::string sql = "SELECT l.entry_id, l.normalized_path, l.display_path, l.file_name, l.size_bytes, l.mtime_ns, "
                      "l.status FROM index_locations l";

    if (byHash)
    {
        sql += " WHERE l.entry_id = ?1";
    }

    sql += ";";
    sqlite3_stmt* stmt = nullptr;

    if (sqlite3_prepare_v2(db, sql.c_str(), -1, &stmt, nullptr) != SQLITE_OK)
    {
        return;
    }

    if (byHash)
    {
        BindText(stmt, 1, candidates.front().id);
    }

    while (sqlite3_step(stmt) == SQLITE_ROW)
    {
        const auto found = byId.find(ColumnView(stmt, 0));

        if (found == byId.end())
        {
            continue;
        }

        Candidate& candidate = candidates[found->second];
        const std::string_view normalizedPath = ColumnView(stmt, 1);
        const std::string_view displayPath = ColumnView(stmt, 2);
        const std::string_view status = ColumnView(stmt, 6);
        const int rank = LocationStatusRank(status);
        ++(rank == 0 ? candidate.present : rank == 1 ? candidate.offline : candidate.missing);

        const bool underPrefix = LocationMatchesPrefix(normalizedPath, normPrefix);
        candidate.inPrefix = candidate.inPrefix || underPrefix;
        const bool fits = underPrefix && (wantedRank < 0 || rank == wantedRank);

        const auto brief = [&](bool withNormalizedPath, bool withFileName) {
            LocationBrief out;
            out.statusRank = rank;
            out.status = status;
            out.displayPath = displayPath;

            if (withNormalizedPath)
            {
                out.normalizedPath = normalizedPath;
            }

            if (withFileName)
            {
                out.fileName = ColumnView(stmt, 3);
            }

            out.sizeBytes = sqlite3_column_int64(stmt, 4);
            out.mtimeNs = sqlite3_column_int64(stmt, 5);
            return out;
        };

        const bool sortsFirst = rank != candidate.primary.statusRank
                                    ? rank < candidate.primary.statusRank
                                    : displayPath < std::string_view(candidate.primary.displayPath);

        if (!candidate.hasPrimary || (fits && !candidate.primaryFits) || (fits == candidate.primaryFits && sortsFirst))
        {
            candidate.primary = brief(needNormalizedPath, false);
            candidate.hasPrimary = true;
            candidate.primaryFits = fits;
        }

        if (candidate.pendingText)
        {
            candidate.pendingText->locations.push_back(brief(false, true));
        }

        if (byHash)
        {
            candidate.locations.push_back(brief(true, false));
        }
    }

    sqlite3_finalize(stmt);

    for (auto& candidate : candidates)
    {
        if (candidate.pendingText)
        {
            std::sort(candidate.pendingText->locations.begin(), candidate.pendingText->locations.end(), SortsBefore);
        }

        std::sort(candidate.locations.begin(), candidate.locations.end(), SortsBefore);
    }
}
} // namespace

LocalIndexQueryResult LocalResourceIndex::QueryEntries(const LocalIndexQuery& query) const
{
    std::lock_guard<std::mutex> lock(mMutex);
    LocalIndexQueryResult result;
    result.offset = std::max<std::int64_t>(0, query.offset);

    if (mDb == nullptr)
    {
        return result;
    }

    const std::string normPrefix = query.folderPrefix.empty() ? std::string() : NormalizeIndexPath(query.folderPrefix);
    const TextSearch text = MakeTextSearch(query.text);
    const bool byHash = !query.contentHash.empty();
    std::vector<std::string> wantedTags;

    for (const auto& tag : query.requiredTags)
    {
        if (auto normalized = NormalizeTagStr(tag); !normalized.empty())
        {
            wantedTags.push_back(std::move(normalized));
        }
    }

    const std::string wantedCategoryKey =
        (!query.category.empty() && query.category != "all") ? CanonicalCategoryKey(query.category) : std::string();
    const bool canInheritLibrary = query.libraryLookup != nullptr && !query.libraryLookup->entryIndexById.empty();
    const bool needMetaFromLibrary = canInheritLibrary && (!wantedCategoryKey.empty() || !wantedTags.empty());

    // What an entry-level status filter asks for, and the same per location for a content-hash
    // query. Any other value filters nothing, as before.
    const int wantedRank = query.statusFilter == "present"   ? 0
                           : query.statusFilter == "offline" ? 1
                           : query.statusFilter == "missing" ? 2
                                                             : -1;
    // A plain listing by name is decided by the entries alone; anything about where the files
    // are, how many there are, or what a text search finds in their paths reads the locations.
    bool needLocations = byHash || !text.lower.empty() || !normPrefix.empty() || wantedRank >= 0 ||
                         query.duplicatesOnly || query.library != LocalIndexLibraryFilter::Any || query.favoritesOnly ||
                         query.sort != LocalIndexSort::Name || needMetaFromLibrary;

    const ReadTransaction snapshot(mDb);
    needLocations = needLocations || HasEntryWithoutLocation(mDb);
    std::vector<Candidate> candidates =
        ReadCandidates(mDb, query, text, wantedTags, wantedCategoryKey, canInheritLibrary);

    if (candidates.empty())
    {
        return result;
    }

    if (needLocations)
    {
        ReadLocations(mDb, query, normPrefix, wantedRank, needMetaFromLibrary, candidates);
    }

    std::vector<RowRef> rows;
    rows.reserve(candidates.size());

    for (std::size_t i = 0; i < candidates.size(); ++i)
    {
        Candidate& candidate = candidates[i];

        // An entry left with no location has nothing to show.
        if (needLocations && (!candidate.hasPrimary || (query.duplicatesOnly && candidate.present < 2)))
        {
            continue;
        }

        if (needLocations && !byHash && (!normPrefix.empty() || wantedRank >= 0) && !candidate.primaryFits)
        {
            continue;
        }

        if (candidate.pendingText)
        {
            const bool matches = MatchesText(*candidate.pendingText, text);
            candidate.pendingText.reset();

            if (!matches)
            {
                continue;
            }
        }

        if (byHash)
        {
            for (std::size_t j = 0; j < candidate.locations.size(); ++j)
            {
                const LocationBrief& location = candidate.locations[j];

                if (LocationMatchesPrefix(location.normalizedPath, normPrefix) &&
                    (wantedRank < 0 || location.statusRank == wantedRank) &&
                    PassesLibraryFilters(query, location.normalizedPath, candidate.id, candidate, wantedCategoryKey,
                                         wantedTags))
                {
                    rows.push_back({i, static_cast<int>(j), SortKey(query.sort, location)});
                }
            }
        }
        else if (PassesLibraryFilters(query, candidate.primary.normalizedPath, candidate.id, candidate,
                                      wantedCategoryKey, wantedTags))
        {
            rows.push_back({i, -1, SortKey(query.sort, candidate.primary)});
        }
    }

    // The rows are in name order. Another sort keeps that order among equal keys.
    if (query.sort == LocalIndexSort::Name)
    {
        if (query.descending)
        {
            std::reverse(rows.begin(), rows.end());
        }
    }
    else
    {
        std::stable_sort(rows.begin(), rows.end(), [descending = query.descending](const RowRef& a, const RowRef& b) {
            return descending ? a.sortKey > b.sortKey : a.sortKey < b.sortKey;
        });
    }

    result.total = static_cast<std::int64_t>(rows.size());
    const std::int64_t first = std::min(result.offset, result.total);
    const std::int64_t count =
        query.limit > 0 ? std::min<std::int64_t>(query.limit, result.total - first) : result.total - first;
    result.hasMore = first + count < result.total;

    std::vector<std::int64_t> rowIds;
    rowIds.reserve(static_cast<std::size_t>(count));

    for (std::int64_t k = first; k < first + count; ++k)
    {
        const std::int64_t rowId = candidates[rows[static_cast<std::size_t>(k)].candidate].rowId;

        if (rowIds.empty() || rowIds.back() != rowId)
        {
            rowIds.push_back(rowId);
        }
    }

    auto entries = ReadEntriesByRowId(mDb, rowIds);

    result.rows.reserve(static_cast<std::size_t>(count));

    for (std::int64_t k = first; k < first + count; ++k)
    {
        const RowRef& ref = rows[static_cast<std::size_t>(k)];
        const Candidate& candidate = candidates[ref.candidate];
        const auto found = entries.find(candidate.rowId);

        if (found == entries.end() || found->second.locations.empty())
        {
            continue;
        }

        LocalIndexQueryRow row;
        // Only a content-hash query lists an entry more than once.
        row.entry = byHash ? found->second : std::move(found->second);
        const auto& locations = row.entry.locations;
        std::size_t primary = locations.size();

        for (std::size_t j = 0; j < locations.size() && primary == locations.size(); ++j)
        {
            const bool isIt = byHash ? locations[j].normalizedPath ==
                                           candidate.locations[static_cast<std::size_t>(ref.location)].normalizedPath
                                     : LocationMatchesPrefix(locations[j].normalizedPath, normPrefix) &&
                                           (wantedRank < 0 || LocationStatusRank(locations[j].status) == wantedRank);

            if (isIt)
            {
                primary = j;
            }
        }

        if (primary == locations.size())
        {
            if (byHash)
            {
                continue;
            }

            primary = 0;
        }

        row.primaryLocation = primary;
        row.presentCount = static_cast<int>(std::count_if(
            locations.begin(), locations.end(), [](const LocalIndexLocation& l) { return l.status == "present"; }));

        if (const std::string* libraryId = FindLibraryId(query.libraryLookup, locations[primary].normalizedPath,
                                                         row.entry.contentHash, row.libraryMatchedByHash))
        {
            row.libraryId = *libraryId;
        }

        result.rows.push_back(std::move(row));
    }

    return result;
}

std::vector<LocalIndexEntry> LocalResourceIndex::SearchEntries(
    const std::string& folderPrefix, const std::string& query, const std::string& resourceType,
    const std::string& statusFilter, bool duplicatesOnly, const std::vector<std::string>& requiredTags, int limit) const
{
    LocalIndexQuery request;
    request.folderPrefix = folderPrefix;
    request.text = query;
    request.resourceType = resourceType;
    request.statusFilter = statusFilter;
    request.duplicatesOnly = duplicatesOnly;
    request.requiredTags = requiredTags;
    request.limit = limit;

    std::vector<LocalIndexEntry> out;
    auto result = QueryEntries(request);
    out.reserve(result.rows.size());

    for (auto& row : result.rows)
    {
        out.push_back(std::move(row.entry));
    }

    return out;
}
} // namespace guitarfx::storage
