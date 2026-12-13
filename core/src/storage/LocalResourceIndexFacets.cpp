/**
 * LocalResourceIndexFacets.cpp — aggregated Kind (resourceType + category) and Tag counts across
 * ResourceLibrary and LocalResourceIndex, counting items present in both once with their category
 * and tags merged so Library and Folders views offer the exact same Kind and Tags selectors.
 */

#include "storage/LocalResourceIndex.h"

#include "storage/LocalResourceIndexInternal.h"

#include <sqlite3.h>

#include <algorithm>
#include <map>
#include <set>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

namespace guitarfx::storage
{
using namespace index_detail;

namespace
{
using TagCountMap = std::map<std::string, std::pair<std::string, int>>;

void CountTagsInto(const std::vector<std::string>& tags, TagCountMap& allTags, TagCountMap& typeTags)
{
    std::set<std::string> seenNorm;

    for (const auto& raw : tags)
    {
        const std::string trimmed = TrimStr(raw);
        const std::string norm = NormalizeTagStr(trimmed);

        if (norm.empty() || !seenNorm.insert(norm).second)
        {
            continue;
        }

        auto& allSlot = allTags[norm];

        if (allSlot.first.empty())
        {
            allSlot.first = trimmed;
        }

        ++allSlot.second;

        auto& typeSlot = typeTags[norm];

        if (typeSlot.first.empty())
        {
            typeSlot.first = trimmed;
        }

        ++typeSlot.second;
    }
}

std::vector<std::pair<std::string, int>> SortedTagCounts(TagCountMap& counts)
{
    std::vector<std::pair<std::string, int>> out;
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
} // namespace

LocalIndexFacets LocalResourceIndex::GetAggregatedFacets(const LocalIndexLibraryLookup& library) const
{
    std::lock_guard<std::mutex> lock(mMutex);

    struct MergedLibraryItem
    {
        std::string resourceType;
        std::string category;
        std::vector<std::string> tags;
        std::set<std::string> normTags;
    };

    std::vector<MergedLibraryItem> mergedLibrary;
    mergedLibrary.reserve(library.entries.size());

    for (const auto& entry : library.entries)
    {
        MergedLibraryItem item;
        item.resourceType = entry.resourceType;
        item.category = TrimStr(entry.category);

        for (const auto& raw : entry.tags)
        {
            const std::string trimmed = TrimStr(raw);
            const std::string norm = NormalizeTagStr(trimmed);

            if (!norm.empty() && item.normTags.insert(norm).second)
            {
                item.tags.push_back(trimmed);
            }
        }

        mergedLibrary.push_back(std::move(item));
    }

    std::map<std::pair<std::string, std::string>, int> categoryCounts;
    TagCountMap allTags;
    TagCountMap namTags;
    TagCountMap irTags;

    if (mDb != nullptr)
    {
        std::unordered_map<std::string, std::size_t> entryIdToLibraryIndex;

        if (!library.idByPath.empty())
        {
            sqlite3_stmt* locStmt = nullptr;
            static constexpr const char* kLocSql = "SELECT entry_id, normalized_path FROM index_locations;";

            if (sqlite3_prepare_v2(mDb, kLocSql, -1, &locStmt, nullptr) == SQLITE_OK)
            {
                while (sqlite3_step(locStmt) == SQLITE_ROW)
                {
                    const auto pathIt = library.idByPath.find(ColumnText(locStmt, 1));

                    if (pathIt == library.idByPath.end())
                    {
                        continue;
                    }

                    const auto idxIt = library.entryIndexById.find(pathIt->second);

                    if (idxIt != library.entryIndexById.end())
                    {
                        entryIdToLibraryIndex.emplace(ColumnText(locStmt, 0), idxIt->second);
                    }
                }

                sqlite3_finalize(locStmt);
            }
        }

        sqlite3_stmt* stmt = nullptr;
        static constexpr const char* kSql = "SELECT e.id, e.content_hash, e.resource_type, e.category, e.tags_json "
                                            "FROM index_entries e "
                                            "WHERE e.resource_type IN ('nam', 'ir') "
                                            "  AND EXISTS (SELECT 1 FROM index_locations l WHERE l.entry_id = e.id);";

        if (sqlite3_prepare_v2(mDb, kSql, -1, &stmt, nullptr) == SQLITE_OK)
        {
            while (sqlite3_step(stmt) == SQLITE_ROW)
            {
                const std::string id = ColumnText(stmt, 0);
                const std::string contentHash = ColumnText(stmt, 1);
                const std::string resourceType = ColumnText(stmt, 2);
                const std::string category = TrimStr(ColumnText(stmt, 3));
                const std::string tagsJson = ColumnText(stmt, 4);

                std::size_t matchedLibraryIndex = mergedLibrary.size();

                if (const auto pathIt = entryIdToLibraryIndex.find(id); pathIt != entryIdToLibraryIndex.end())
                {
                    matchedLibraryIndex = pathIt->second;
                }
                else if (!contentHash.empty())
                {
                    if (const auto hashIt = library.idByContentHash.find(contentHash);
                        hashIt != library.idByContentHash.end())
                    {
                        if (const auto idxIt = library.entryIndexById.find(hashIt->second);
                            idxIt != library.entryIndexById.end())
                        {
                            matchedLibraryIndex = idxIt->second;
                        }
                    }
                }

                if (matchedLibraryIndex < mergedLibrary.size())
                {
                    auto& libItem = mergedLibrary[matchedLibraryIndex];

                    if (libItem.category.empty() && !category.empty())
                    {
                        libItem.category = category;
                    }

                    if (!tagsJson.empty() && tagsJson != "[]")
                    {
                        for (const auto& raw : ParseStringArray(tagsJson))
                        {
                            const std::string trimmed = TrimStr(raw);
                            const std::string norm = NormalizeTagStr(trimmed);

                            if (!norm.empty() && libItem.normTags.insert(norm).second)
                            {
                                libItem.tags.push_back(trimmed);
                            }
                        }
                    }

                    continue;
                }

                ++categoryCounts[{resourceType, category}];

                if (!tagsJson.empty() && tagsJson != "[]")
                {
                    CountTagsInto(ParseStringArray(tagsJson), allTags, resourceType == "ir" ? irTags : namTags);
                }
            }

            sqlite3_finalize(stmt);
        }
    }

    for (const auto& item : mergedLibrary)
    {
        if (item.resourceType != "nam" && item.resourceType != "ir")
        {
            continue;
        }

        ++categoryCounts[{item.resourceType, item.category}];
        CountTagsInto(item.tags, allTags, item.resourceType == "ir" ? irTags : namTags);
    }

    LocalIndexFacets out;
    out.categories.reserve(categoryCounts.size());

    for (const auto& [key, count] : categoryCounts)
    {
        out.categories.push_back({key.first, key.second, count});
    }

    out.tagCounts = SortedTagCounts(allTags);
    out.namTagCounts = SortedTagCounts(namTags);
    out.irTagCounts = SortedTagCounts(irTags);
    return out;
}
} // namespace guitarfx::storage
