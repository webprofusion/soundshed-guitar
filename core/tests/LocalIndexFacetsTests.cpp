/**
 * LocalIndexFacetsTests.cpp — verifies LocalResourceIndex::GetAggregatedFacets (deduplicated union
 * of ResourceLibrary + LocalResourceIndex) and category/library-tag filtering in QueryEntries.
 */

#include "helpers/LocalIndexTestSupport.h"
#include "storage/LocalResourceIndex.h"

#include <algorithm>
#include <iostream>
#include <string>
#include <vector>

using namespace guitarfx;
using namespace guitarfx::test;

namespace
{
bool Expect(bool cond, const std::string& msg)
{
    if (!cond)
    {
        std::cerr << "FAIL: " << msg << "\n";
        return false;
    }

    return true;
}

bool TestAggregatedFacetsAndCategoryFilter()
{
    IndexTempDir dir;
    storage::LocalResourceIndex index;
    std::string error;

    if (!Expect(index.Open(dir.path / "local-index.db", error), "open index: " + error))
    {
        return false;
    }

    auto addFile = [&](const std::string& hash, const std::string& type, const std::string& path,
                       const std::string& name, const std::string& category, const std::vector<std::string>& tags) {
        storage::IndexedFileUpsert item;
        item.contentHash = hash;
        item.resourceType = type;
        item.rootId = "r1";
        item.displayPath = path;
        item.fileName = name;
        item.defaultDisplayName = name;
        const std::string id = index.UpsertFile(item);

        if (!category.empty() || !tags.empty())
        {
            index.UpdateUserMetadata(id, name, category, tags, nlohmann::json::object());
        }
    };

    // 1. Shared between Library and Folders (matched by content hash): Library has category "Amps"
    //    and tag "clean"; Index has empty category and tag "bright". Should count ONCE with both tags.
    addFile("nam-content-v1:shared", "nam", "D:/Caps/shared.nam", "SharedAmp", "", {"bright"});
    // 2. Folder-only NAM with category "pedal" and tag "overdrive".
    addFile("nam-content-v1:folder-pedal", "nam", "D:/Caps/ts9.nam", "TS9", "pedal", {"overdrive"});
    // 3. Folder-only uncategorized NAM.
    addFile("nam-content-v1:folder-raw", "nam", "D:/Caps/raw.nam", "RawAmp", "", {});
    // 4. Folder-only IR with category "Cabinet IR" and tag "4x12".
    addFile("ir-content-v1:folder-cab", "ir", "D:/Caps/v30.wav", "V30", "Cabinet IR", {"4x12"});

    storage::LocalIndexLibraryLookup lookup;
    // Library item 0: matches "shared" by content hash.
    lookup.idByContentHash["nam-content-v1:shared"] = "lib-shared";
    lookup.entryIndexById["lib-shared"] = 0;
    lookup.entries.push_back({"lib-shared", "nam", "Amps", {"clean"}});
    // Library item 1: library-only IR ("reverb", tag "hall").
    lookup.entryIndexById["lib-rev"] = 1;
    lookup.entries.push_back({"lib-rev", "ir", "reverb", {"hall"}});

    const auto facets = index.GetAggregatedFacets(lookup);
    int totalNam = 0;
    int totalIr = 0;
    int ampsCount = 0;
    int pedalCount = 0;
    int cabCount = 0;
    int revCount = 0;

    for (const auto& c : facets.categories)
    {
        if (c.resourceType == "nam")
        {
            totalNam += c.count;
        }
        else if (c.resourceType == "ir")
        {
            totalIr += c.count;
        }

        if (c.category == "Amps")
        {
            ampsCount += c.count;
        }
        else if (c.category == "pedal")
        {
            pedalCount += c.count;
        }
        else if (c.category == "Cabinet IR")
        {
            cabCount += c.count;
        }
        else if (c.category == "reverb")
        {
            revCount += c.count;
        }
    }

    auto tagCount = [](const std::vector<std::pair<std::string, int>>& list, const std::string& tag) {
        for (const auto& [k, v] : list)
        {
            if (k == tag)
            {
                return v;
            }
        }

        return 0;
    };

    bool ok = true;
    ok &= Expect(totalNam == 3, "deduped NAM total is 3 (shared counted once)");
    ok &= Expect(totalIr == 2, "deduped IR total is 2 (1 folder + 1 library)");
    ok &=
        Expect(ampsCount == 1 && pedalCount == 1 && cabCount == 1 && revCount == 1, "aggregated category counts match");
    ok &= Expect(tagCount(facets.tagCounts, "clean") == 1 && tagCount(facets.tagCounts, "bright") == 1 &&
                     tagCount(facets.tagCounts, "overdrive") == 1 && tagCount(facets.tagCounts, "4x12") == 1 &&
                     tagCount(facets.tagCounts, "hall") == 1,
                 "aggregated tagCounts merges library and folder tags");
    ok &= Expect(facets.namTagCounts.size() == 3 && facets.irTagCounts.size() == 2,
                 "type-scoped aggregated tagCounts split nam and ir tags");

    // Category filter in QueryEntries: "amp" matches shared entry via inherited library category "Amps".
    storage::LocalIndexQuery qAmps;
    qAmps.resourceType = "nam";
    qAmps.category = "amp";
    qAmps.libraryLookup = &lookup;
    const auto rAmps = index.QueryEntries(qAmps);
    ok &= Expect(rAmps.total == 1 && rAmps.rows.size() == 1 && rAmps.rows[0].entry.displayName == "SharedAmp",
                 "category filter matches inherited library category");

    // Category filter spelling equivalence: "cab" matches index category "Cabinet IR".
    storage::LocalIndexQuery qCab;
    qCab.resourceType = "ir";
    qCab.category = "cab";
    qCab.libraryLookup = &lookup;
    const auto rCab = index.QueryEntries(qCab);
    ok &= Expect(rCab.total == 1 && rCab.rows.size() == 1 && rCab.rows[0].entry.displayName == "V30",
                 "category filter normalises cab == Cabinet IR");

    // Combined tag filter: shared entry has "bright" in index and "clean" in library.
    storage::LocalIndexQuery qTags;
    qTags.requiredTags = {"bright", "clean"};
    qTags.libraryLookup = &lookup;
    const auto rTags = index.QueryEntries(qTags);
    ok &= Expect(rTags.total == 1 && rTags.rows.size() == 1 && rTags.rows[0].entry.displayName == "SharedAmp",
                 "tag filter merges index tags with library tags");

    index.Close();
    return ok;
}
} // namespace

int main()
{
    if (!TestAggregatedFacetsAndCategoryFilter())
    {
        return 1;
    }

    std::cout << "LocalIndexFacetsTests: ALL PASSED\n";
    return 0;
}
