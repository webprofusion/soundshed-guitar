/**
 * LocalIndexQueryTests.cpp — storage::LocalResourceIndex::QueryEntries, the search behind the
 * folder views: paging, each sort, library membership and favourites, the copies of one file,
 * and the text match against the way it was made before the search moved into SQL.
 */

#include <algorithm>
#include <cstdint>
#include <iostream>
#include <string>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "LocalIndexTestSupport.h"
#include "storage/LocalResourceIndex.h"

using namespace guitarfx;
using test::Expect;
using test::FillSyntheticIndex;
using test::LowerAscii;
using test::PrimaryOf;
using test::RowKeys;
using TempDir = test::IndexTempDir;

namespace
{
/// Every page of `query`, `pageSize` rows at a time, checking what each page says of itself.
bool ReadAllPages(const storage::LocalResourceIndex& index, storage::LocalIndexQuery query, int pageSize,
                  std::vector<std::string>& keys, std::int64_t& total)
{
    query.limit = pageSize;
    query.offset = 0;
    total = -1;

    for (;;)
    {
        const auto page = index.QueryEntries(query);

        if (total >= 0 && page.total != total)
        {
            return Expect(false, "total changed between pages");
        }

        total = page.total;

        if (!Expect(page.offset == query.offset, "page reports the wrong offset"))
        {
            return false;
        }

        const auto pageKeys = RowKeys(page);
        keys.insert(keys.end(), pageKeys.begin(), pageKeys.end());
        const bool expectMore = query.offset + static_cast<std::int64_t>(page.rows.size()) < total;

        if (!Expect(page.hasMore == expectMore, "hasMore is wrong at offset " + std::to_string(query.offset)))
        {
            return false;
        }

        if (!page.hasMore)
        {
            return true;
        }

        if (!Expect(static_cast<int>(page.rows.size()) == pageSize, "a page before the last is short"))
        {
            return false;
        }

        query.offset += pageSize;
    }
}

bool TestQueryPagingAndSorting()
{
    TempDir tmp;
    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(tmp.path / "local-index.db", err), "Open failed: " + err))
    {
        return false;
    }

    const int count = 1237;
    FillSyntheticIndex(index, count);

    bool ok = true;
    using Sort = storage::LocalIndexSort;

    for (const auto sort : {Sort::Name, Sort::Modified, Sort::Size})
    {
        for (const bool descending : {false, true})
        {
            storage::LocalIndexQuery query;
            query.sort = sort;
            query.descending = descending;
            query.limit = 0;
            const auto all = index.QueryEntries(query);
            const std::string label = std::string(sort == Sort::Name   ? "name"
                                                  : sort == Sort::Size ? "size"
                                                                       : "modified") +
                                      (descending ? " descending" : " ascending");

            ok &= Expect(all.total == count && static_cast<int>(all.rows.size()) == count && !all.hasMore &&
                             all.offset == 0,
                         "unpaged " + label + " did not return everything");

            for (std::size_t i = 1; i < all.rows.size() && ok; ++i)
            {
                const auto& a = all.rows[i - 1];
                const auto& b = all.rows[i];
                const auto nameA = LowerAscii(a.entry.displayName);
                const auto nameB = LowerAscii(b.entry.displayName);
                bool inOrder = true;

                if (sort == Sort::Name)
                {
                    inOrder = descending ? nameA >= nameB : nameA <= nameB;
                }
                else
                {
                    const auto keyA = sort == Sort::Size ? PrimaryOf(a).sizeBytes : PrimaryOf(a).mtimeNs;
                    const auto keyB = sort == Sort::Size ? PrimaryOf(b).sizeBytes : PrimaryOf(b).mtimeNs;
                    // Equal keys stay in name order whichever way the sort runs.
                    inOrder = keyA == keyB ? nameA <= nameB : descending ? keyA > keyB : keyA < keyB;
                }

                ok &= Expect(inOrder, label + " is out of order at row " + std::to_string(i));
            }

            // Pages laid end to end are the unpaged result: nothing skipped, repeated or moved.
            std::vector<std::string> paged;
            std::int64_t total = 0;
            ok &= ReadAllPages(index, query, 100, paged, total);
            ok &= Expect(total == count && paged == RowKeys(all), "paged " + label + " differs from the unpaged order");
        }
    }

    // The same query twice gives the same order, ties included.
    storage::LocalIndexQuery byName;
    byName.limit = 0;
    ok &=
        Expect(RowKeys(index.QueryEntries(byName)) == RowKeys(index.QueryEntries(byName)), "name order is not stable");

    // Past the end: no rows, and still the whole count.
    storage::LocalIndexQuery past;
    past.offset = 5000;
    past.limit = 100;
    const auto beyond = index.QueryEntries(past);
    ok &= Expect(beyond.rows.empty() && beyond.total == count && !beyond.hasMore && beyond.offset == 5000,
                 "a page past the end is wrong");

    // Filters apply before the cut: a page of IRs is counted against every IR.
    storage::LocalIndexQuery irs;
    irs.resourceType = "ir";
    irs.limit = 50;
    const auto irPage = index.QueryEntries(irs);
    ok &= Expect(irPage.total == (count + 4) / 5 && irPage.rows.size() == 50 && irPage.hasMore,
                 "type filter total is wrong");

    storage::LocalIndexQuery folder;
    folder.folderPrefix = "X:/Index/Folder2";
    folder.limit = 10;
    const auto folderPage = index.QueryEntries(folder);
    ok &= Expect(folderPage.total == (count + 1) / 4 && folderPage.rows.size() == 10, "folder filter total is wrong");

    // The old call is the first page in name order.
    const auto legacy = index.SearchEntries({}, {}, {}, {}, false, {}, 100);
    byName.limit = 100;
    const auto firstPage = index.QueryEntries(byName);
    ok &= Expect(legacy.size() == 100 && firstPage.rows.size() == 100, "SearchEntries page size is wrong");

    for (std::size_t i = 0; i < legacy.size() && i < firstPage.rows.size(); ++i)
    {
        ok &= Expect(legacy[i].id == firstPage.rows[i].entry.id, "SearchEntries and QueryEntries disagree");
    }

    // An entry whose last location is gone has nothing to show: it is not listed and not counted,
    // by the plain listing (which otherwise never reads the locations) as by a sorted one.
    const auto orphaned = firstPage.rows.front();
    ok &= Expect(index.RemoveLocation(PrimaryOf(orphaned).normalizedPath), "RemoveLocation failed");

    for (const auto sort : {Sort::Name, Sort::Size})
    {
        storage::LocalIndexQuery query;
        query.sort = sort;
        std::vector<std::string> paged;
        std::int64_t total = 0;
        ok &= ReadAllPages(index, query, 250, paged, total);
        ok &= Expect(total == count - 1 && static_cast<int>(paged.size()) == count - 1 &&
                         std::none_of(paged.begin(), paged.end(),
                                      [&](const std::string& key) { return key.starts_with(orphaned.entry.id + "|"); }),
                     "an entry without a location is still listed");
    }

    index.Close();
    return ok;
}

bool TestQueryLibraryAndFavorites()
{
    TempDir tmp;
    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(tmp.path / "local-index.db", err), "Open failed: " + err))
    {
        return false;
    }

    const int count = 600;
    FillSyntheticIndex(index, count);

    storage::LocalIndexQuery everything;
    everything.limit = 0;
    const auto all = index.QueryEntries(everything);

    // Every 6th file is in the library by its path, every 10th of the rest by its content, and
    // every 4th of those in the library is starred.
    storage::LocalIndexLibraryLookup library;
    std::int64_t expectedIn = 0;
    std::int64_t expectedFavorites = 0;
    std::int64_t largestNotIn = 0;

    for (std::size_t i = 0; i < all.rows.size(); ++i)
    {
        const auto& row = all.rows[i];
        const std::string libraryId = "lib-" + std::to_string(i);

        if (i % 6 == 0)
        {
            library.idByPath.emplace(PrimaryOf(row).normalizedPath, libraryId);
        }
        else if (i % 10 == 0)
        {
            library.idByContentHash.emplace(row.entry.contentHash, libraryId);
        }
        else
        {
            largestNotIn = std::max(largestNotIn, PrimaryOf(row).sizeBytes);
            continue;
        }

        ++expectedIn;

        if (expectedIn % 4 == 0)
        {
            library.favoriteIds.insert(libraryId);
            ++expectedFavorites;
        }
    }

    bool ok = true;
    using Filter = storage::LocalIndexLibraryFilter;
    storage::LocalIndexQuery query;
    query.libraryLookup = &library;
    query.limit = 0;

    query.library = Filter::InLibrary;
    const auto in = index.QueryEntries(query);
    ok &= Expect(in.total == expectedIn && static_cast<std::int64_t>(in.rows.size()) == expectedIn,
                 "library: in count is wrong");

    for (const auto& row : in.rows)
    {
        const bool byPath = library.idByPath.contains(PrimaryOf(row).normalizedPath);
        ok &= Expect(!row.libraryId.empty() && row.libraryMatchedByHash == !byPath,
                     "library: in row lacks its library entry");
    }

    query.library = Filter::NotInLibrary;
    const auto notIn = index.QueryEntries(query);
    ok &= Expect(notIn.total == count - expectedIn, "library: notIn count is wrong");

    for (const auto& row : notIn.rows)
    {
        ok &= Expect(row.libraryId.empty(), "library: notIn returned a file that is in the library");
    }

    query.library = Filter::Any;
    query.favoritesOnly = true;
    const auto favorites = index.QueryEntries(query);
    ok &= Expect(favorites.total == expectedFavorites && expectedFavorites > 0, "favourites count is wrong");

    for (const auto& row : favorites.rows)
    {
        ok &= Expect(library.favoriteIds.contains(row.libraryId), "favourites returned a file that is not starred");
    }

    // Before starring any non-library entry, every favourite is in the library.
    query.library = Filter::InLibrary;
    ok &= Expect(index.QueryEntries(query).total == expectedFavorites, "favourites within the library differ");
    query.library = Filter::NotInLibrary;
    ok &= Expect(index.QueryEntries(query).total == 0, "unexpected favourite outside the library");

    // Starring an unimported indexed entry by its indexEntryId (`idx:<contentHash>`) makes it
    // appear under favoritesOnly for both Any and NotInLibrary (used by top-level All + ★).
    const std::string unimportedFavId = notIn.rows.front().entry.id;
    library.favoriteIds.insert(unimportedFavId);
    query.library = Filter::NotInLibrary;
    const auto notInFavs = index.QueryEntries(query);
    ok &= Expect(notInFavs.total == 1 && notInFavs.rows.front().entry.id == unimportedFavId, "notIn idx fav");
    query.library = Filter::Any;
    ok &= Expect(index.QueryEntries(query).total == expectedFavorites + 1, "Any idx + lib favs");
    query.library = Filter::InLibrary;
    ok &= Expect(index.QueryEntries(query).total == expectedFavorites, "InLibrary excludes idx-only favs");
    library.favoriteIds.erase(unimportedFavId);

    // The bug this replaces: the largest file not in the library is on the first page, however
    // far down the name order it is, and the count is of every such file.
    storage::LocalIndexQuery largest;
    largest.libraryLookup = &library;
    largest.library = Filter::NotInLibrary;
    largest.sort = storage::LocalIndexSort::Size;
    largest.descending = true;
    largest.limit = 20;
    const auto top = index.QueryEntries(largest);
    ok &= Expect(top.total == count - expectedIn && top.rows.size() == 20 && top.hasMore &&
                     PrimaryOf(top.rows.front()).sizeBytes == largestNotIn,
                 "notIn sorted by size does not start with the largest file");

    std::vector<std::string> paged;
    std::int64_t total = 0;
    largest.limit = 0;
    const auto unpaged = RowKeys(index.QueryEntries(largest));
    ok &= ReadAllPages(index, largest, 64, paged, total);
    ok &= Expect(paged == unpaged && total == count - expectedIn, "paged notIn by size differs from the unpaged order");

    // Without a library to ask, nothing is in it.
    storage::LocalIndexQuery noLibrary;
    noLibrary.library = Filter::InLibrary;
    ok &= Expect(index.QueryEntries(noLibrary).total == 0, "library: in without a lookup returned rows");

    index.Close();
    return ok;
}

bool TestQueryContentHashListsEveryLocation()
{
    TempDir tmp;
    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(tmp.path / "local-index.db", err), "Open failed: " + err))
    {
        return false;
    }

    const std::string hash = "nam-content-v1:copies";
    const auto add = [&](const std::string& contentHash, const std::string& rootId, const std::string& path,
                         std::int64_t size) {
        storage::IndexedFileUpsert item;
        item.contentHash = contentHash;
        item.resourceType = "nam";
        item.rootId = rootId;
        item.displayPath = path;
        item.fileName = path.substr(path.find_last_of('/') + 1);
        item.defaultDisplayName = "Copied Amp";
        item.sizeBytes = size;
        index.UpsertFile(item);
    };
    add(hash, "here", "X:/Here/B/copy-b.nam", 222);
    add(hash, "here", "X:/Here/A/copy-a.nam", 111);
    add(hash, "unplugged", "Y:/Stick/copy.nam", 333);
    add(hash, "gone", "X:/Gone/copy.nam", 444);
    add("nam-content-v1:other", "here", "X:/Here/A/other.nam", 555);
    index.MarkRootOffline("unplugged");
    index.MarkUnseenUnderRootMissing("gone", {});

    bool ok = true;
    storage::LocalIndexLibraryLookup library;
    library.idByPath.emplace(storage::NormalizeIndexPath(std::string("X:/Here/A/copy-a.nam")), "lib-a");

    storage::LocalIndexQuery query;
    query.contentHash = hash;
    query.libraryLookup = &library;
    const auto copies = index.QueryEntries(query);
    ok &= Expect(copies.total == 4 && copies.rows.size() == 4 && !copies.hasMore,
                 "expected one row for each of 4 locations");

    // Present copies first by path, then the one on the unplugged drive, then the missing one.
    struct Copy
    {
        std::string path;
        std::string status;
        std::int64_t size;
    };

    const std::vector<Copy> expected = {
        {"X:/Here/A/copy-a.nam", "present", 111},
        {"X:/Here/B/copy-b.nam", "present", 222},
        {"Y:/Stick/copy.nam", "offline", 333},
        {"X:/Gone/copy.nam", "missing", 444},
    };

    for (std::size_t i = 0; i < copies.rows.size() && i < expected.size(); ++i)
    {
        const auto& row = copies.rows[i];
        const auto& loc = PrimaryOf(row);
        ok &= Expect(row.entry.contentHash == hash && row.entry.locations.size() == 4 && row.presentCount == 2 &&
                         loc.displayPath == expected[i].path && loc.status == expected[i].status &&
                         loc.sizeBytes == expected[i].size,
                     "copy row " + std::to_string(i) + " is not its own location");
    }

    // Membership is each location's own: this one's path is in the library, that one's is not.
    if (copies.rows.size() == 4)
    {
        ok &= Expect(copies.rows[0].libraryId == "lib-a" && !copies.rows[0].libraryMatchedByHash,
                     "the copy in the library is not matched by its path");
        ok &= Expect(copies.rows[1].libraryId.empty(), "a copy outside the library has a library id");
    }

    // The "idx:" id names the same entry.
    query.contentHash = storage::MakeLocalIndexId(hash);
    ok &= Expect(index.QueryEntries(query).total == 4, "contentHash given as an index id found nothing");

    query.statusFilter = "missing";
    const auto missing = index.QueryEntries(query);
    ok &= Expect(missing.total == 1 && missing.rows.size() == 1 &&
                     PrimaryOf(missing.rows[0]).displayPath == "X:/Gone/copy.nam",
                 "status with contentHash should keep only the locations in that state");

    query.statusFilter.clear();
    query.folderPrefix = "X:/Here";
    ok &=
        Expect(index.QueryEntries(query).total == 2, "folder with contentHash should keep only the locations under it");

    // Non-hash query: folderPrefix and statusFilter must match the same location.
    storage::LocalIndexQuery combined;
    combined.folderPrefix = "X:/Here";
    combined.statusFilter = "missing";
    ok &= Expect(index.QueryEntries(combined).total == 0, "present copy in X:/Here must not match missing in X:/Gone");
    combined.folderPrefix = "X:/Gone";
    combined.statusFilter = "present";
    ok &= Expect(index.QueryEntries(combined).total == 0, "missing copy in X:/Gone must not return present in X:/Here");
    combined.statusFilter = "missing";
    const auto goneMissing = index.QueryEntries(combined);
    ok &= Expect(goneMissing.total == 1 && PrimaryOf(goneMissing.rows[0]).displayPath == "X:/Gone/copy.nam",
                 "missing copy in X:/Gone matches both folder and status");

    query.folderPrefix.clear();
    query.library = storage::LocalIndexLibraryFilter::NotInLibrary;
    ok &= Expect(index.QueryEntries(query).total == 3, "library: notIn with contentHash should drop the copy in it");

    query.library = storage::LocalIndexLibraryFilter::Any;
    query.sort = storage::LocalIndexSort::Size;
    query.descending = true;
    query.limit = 3;
    const auto bySize = index.QueryEntries(query);
    ok &= Expect(bySize.total == 4 && bySize.rows.size() == 3 && bySize.hasMore &&
                     PrimaryOf(bySize.rows[0]).sizeBytes == 444,
                 "copies sorted by size are wrong");

    query = {};
    query.contentHash = "nam-content-v1:nothing";
    ok &= Expect(index.QueryEntries(query).total == 0, "an unknown content hash returned rows");

    // Without contentHash the entry is one row, about its first present location.
    query = {};
    query.duplicatesOnly = true;
    const auto duplicates = index.QueryEntries(query);
    ok &= Expect(duplicates.total == 1 && duplicates.rows.size() == 1 && duplicates.rows[0].presentCount == 2 &&
                     PrimaryOf(duplicates.rows[0]).displayPath == "X:/Here/A/copy-a.nam",
                 "duplicatesOnly should return the copied entry once");

    // A status picks the location in that state as the one the row is about.
    query = {};
    query.statusFilter = "offline";
    const auto offline = index.QueryEntries(query);
    ok &= Expect(offline.total == 1 && offline.rows.size() == 1 &&
                     PrimaryOf(offline.rows[0]).displayPath == "Y:/Stick/copy.nam",
                 "status: offline should be about the offline location");

    // And a folder picks the location under it.
    query = {};
    query.folderPrefix = "X:/Here/B";
    const auto inFolder = index.QueryEntries(query);
    ok &= Expect(inFolder.total == 1 && inFolder.rows.size() == 1 &&
                     PrimaryOf(inFolder.rows[0]).displayPath == "X:/Here/B/copy-b.nam",
                 "a folder query should be about the location in that folder");

    index.Close();
    return ok;
}

/// The text match as it was made before the search moved into SQL: every entry loaded in full
/// and its fields joined into one lower-case string.
std::vector<std::string> ReferenceTextSearch(const storage::LocalResourceIndex& index,
                                             const std::vector<std::string>& idsInOrder, const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    const std::string wanted = first == std::string::npos
                                   ? std::string()
                                   : LowerAscii(text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1));
    std::vector<std::string> out;

    for (const auto& id : idsInOrder)
    {
        const auto entry = index.FindById(id);

        if (!entry)
        {
            continue;
        }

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

        for (const auto* meta : {&entry->fileMetadata, &entry->externalMetadata})
        {
            for (const auto& [key, val] : meta->items())
            {
                if (val.is_string())
                {
                    hay += ' ';
                    hay += val.get<std::string>();
                }
            }
        }

        if (wanted.empty() || LowerAscii(hay).find(wanted) != std::string::npos)
        {
            out.push_back(id);
        }
    }

    return out;
}

bool TestTextSearchMatchesAsBefore()
{
    TempDir tmp;
    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(tmp.path / "local-index.db", err), "Open failed: " + err))
    {
        return false;
    }

    FillSyntheticIndex(index, 300);

    // Entries whose text is awkward to find in what is stored: quotes, backslashes, LIKE
    // wildcards, text outside ASCII, nested and non-string metadata, tags, a second location.
    const auto add = [&](const std::string& hashSuffix, const std::string& name, const std::string& path,
                         nlohmann::json fileMetadata) {
        storage::IndexedFileUpsert item;
        item.contentHash = "nam-content-v1:" + hashSuffix;
        item.resourceType = "nam";
        item.rootId = "root-a";
        item.displayPath = path;
        item.fileName = path.substr(path.find_last_of('/') + 1);
        item.defaultDisplayName = name;
        item.sizeBytes = 10;
        item.fileMetadata = std::move(fileMetadata);
        return index.UpsertFile(item);
    };
    add("quoted", "Panel \"Jumped\"", "X:/Odd/100%_gain.nam",
        {{"modeledBy", "O'Neil \\ Sons"}, {"note", "line one\nline two"}, {"gain", 7}});
    add("accented", "Se\xC3\xB1or Crunch", "X:/Odd/Amp\xC3\xA8re/se\xC3\xB1or.nam",
        {{"gearModel", "\xC3\x9C"
                       "bergain"},
         {"nested", {{"hidden", "buriedvalue"}}},
         {"list", {"listedvalue"}}});
    const auto tagged = add("tagged", "Tagged Amp", "X:/Odd/tagged.nam", nlohmann::json::object());
    add("tagged", "Tagged Amp", "X:/Odd/Elsewhere/second-copy.nam", nlohmann::json::object());
    index.UpdateUserMetadata(tagged, "Tagged Amp", "Boutique", {"Hi Gain", "British"}, nlohmann::json::object());
    index.UpdateExternalMetadata("nam-content-v1:accented",
                                 {{"toneTitle", "Vintage Stack"}, {"creatorName", "Somebody"}});

    storage::LocalIndexQuery everything;
    everything.limit = 0;
    std::vector<std::string> idsInOrder;

    for (const auto& row : index.QueryEntries(everything).rows)
    {
        idsInOrder.push_back(row.entry.id);
    }

    const std::vector<std::string> searches = {
        "amp",
        "AMP 1",
        "amp 12",
        "maker3",
        "Maker3 crunch",
        "clean",
        "crunch",
        "file00042",
        "folder2/file",
        "x:/index",
        "gearmake",
        "tonetype",
        "toneType",
        "nam",
        ".wav",
        "jumped",
        "\"jumped\"",
        "panel \"jum",
        "o'neil",
        "\\ sons",
        "o'neil \\",
        "line one",
        "one\nline",
        "100%",
        "100%_",
        "0%_g",
        "_gain",
        "%",
        "_",
        "se\xC3\xB1or",
        "SE\xC3\xB1OR",
        "amp\xC3\xA8re",
        "bergain",
        "\xC3\x9C"
        "bergain",
        "buriedvalue",
        "listedvalue",
        "hidden",
        "7",
        "hi gain",
        "british",
        "boutique",
        "amp boutique",
        "boutique hi",
        "gain british",
        "second-copy",
        "tagged.nam x:/odd/elsewhere",
        "vintage stack",
        "somebody vintage",
        "crunch somebody",
        "  amp 3  ",
        "zzz-not-there",
        "{",
        "\":\"",
        ",",
        "a",
        "e",
        "amp 1 nam",
        "tagged amp boutique hi gain british tagged.nam",
    };

    bool ok = true;
    std::size_t withMatches = 0;

    for (const auto& search : searches)
    {
        storage::LocalIndexQuery query;
        query.text = search;
        query.limit = 0;
        std::vector<std::string> got;
        const auto result = index.QueryEntries(query);

        for (const auto& row : result.rows)
        {
            got.push_back(row.entry.id);
        }

        const auto wanted = ReferenceTextSearch(index, idsInOrder, search);
        withMatches += wanted.empty() ? 0 : 1;
        ok &= Expect(got == wanted && result.total == static_cast<std::int64_t>(wanted.size()),
                     "text search \"" + search + "\" found " + std::to_string(got.size()) + ", expected " +
                         std::to_string(wanted.size()));
    }

    ok &= Expect(withMatches > searches.size() / 2, "most of the test searches should match something");

    // Tags are compared whatever their case and spacing, all of them required.
    storage::LocalIndexQuery byTags;
    byTags.requiredTags = {"hi  gain", "BRITISH"};
    ok &= Expect(index.QueryEntries(byTags).total == 1, "tag filter should ignore case and spacing");
    byTags.requiredTags = {"british", "missing-tag"};
    ok &= Expect(index.QueryEntries(byTags).total == 0, "every tag asked for is required");
    const auto tagCounts = index.GetTagCounts({}, {});
    ok &= Expect(tagCounts.size() == 2 && tagCounts[0].second == 1, "tag counts are wrong");
    ok &= Expect(index.GetTagCounts("X:/Odd", "nam").size() == 2 && index.GetTagCounts("X:/Index", {}).empty() &&
                     index.GetTagCounts({}, "ir").empty(),
                 "tag counts by folder or type are wrong");

    index.Close();
    return ok;
}
} // namespace

/// A folder of identical files under different names must not list one name over and over.
bool TestDisplayNameForLocation()
{
    using guitarfx::storage::DisplayNameForLocation;
    guitarfx::storage::LocalIndexEntry entry;
    entry.displayName = "Bass_Amp_A";

    for (const char* name : {"Bass_Amp_A.nam", "Bass_Amp_B.nam", "Bass_Amp_C.nam"})
    {
        guitarfx::storage::LocalIndexLocation location;
        location.fileName = name;
        location.normalizedPath = std::string("d:/amps/") + name;
        entry.locations.push_back(location);
    }

    bool ok = Expect(DisplayNameForLocation(entry, entry.locations[0]) == "Bass_Amp_A",
                     "the copy the name came from keeps it");
    ok &= Expect(DisplayNameForLocation(entry, entry.locations[1]) == "Bass_Amp_B",
                 "another copy shows its own file name");
    ok &= Expect(DisplayNameForLocation(entry, entry.locations[2]) == "Bass_Amp_C", "and so does the third");

    // A name no copy's file carries was typed by the user or read from the file: every copy shows it.
    entry.displayName = "My bass amp";
    ok &= Expect(DisplayNameForLocation(entry, entry.locations[1]) == "My bass amp",
                 "a given name is shown for every copy");

    entry.displayName.clear();
    ok &= Expect(DisplayNameForLocation(entry, entry.locations[1]).empty(), "no name stays no name");
    return ok;
}

bool TestFolderPrefixWildcards()
{
    TempDir tmp;
    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(tmp.path / "local-index.db", err), "open index for wildcard test: " + err))
    {
        return false;
    }

    auto put = [&](const std::string& hash, const std::string& path, const std::string& tag) {
        storage::IndexedFileUpsert item;
        item.contentHash = hash;
        item.resourceType = "nam";
        item.rootId = "r";
        item.displayPath = path;
        item.fileName = tag + ".nam";
        item.defaultDisplayName = tag;
        const std::string id = index.UpsertFile(item);
        index.UpdateEntryTags(id, {tag});
    };

    put("nam-content-v1:u", "X:/My_Amps/u.nam", "under");
    put("nam-content-v1:d", "X:/My-Amps/d.nam", "dash");
    put("nam-content-v1:p", "X:/100%_Gain/p.nam", "pct");
    put("nam-content-v1:x", "X:/100X_Gain/x.nam", "other");

    const auto inUnder = index.GetEntriesInFolder("X:/My_Amps");
    const auto tagsUnder = index.GetTagCounts("X:/My_Amps", "nam");
    const auto tagsPct = index.GetTagCounts("X:/100%_Gain", "nam");
    const bool ok = Expect(inUnder.size() == 1 && inUnder[0].displayName == "under", "GetEntriesInFolder escapes _") &&
                    Expect(tagsUnder.size() == 1 && tagsUnder[0].first == "under", "GetTagCounts escapes _") &&
                    Expect(tagsPct.size() == 1 && tagsPct[0].first == "pct", "GetTagCounts escapes %");
    index.Close();
    return ok;
}

int main()
{
    const std::vector<std::pair<const char*, bool (*)()>> tests = {
        {"TestDisplayNameForLocation", TestDisplayNameForLocation},
        {"TestFolderPrefixWildcards", TestFolderPrefixWildcards},
        {"TestQueryPagingAndSorting", TestQueryPagingAndSorting},
        {"TestQueryLibraryAndFavorites", TestQueryLibraryAndFavorites},
        {"TestQueryContentHashListsEveryLocation", TestQueryContentHashListsEveryLocation},
        {"TestTextSearchMatchesAsBefore", TestTextSearchMatchesAsBefore},
    };

    int failures = 0;

    for (const auto& [name, run] : tests)
    {
        std::cout << name << "...\n" << std::flush;

        if (!run())
        {
            ++failures;
        }
    }

    if (failures == 0)
    {
        std::cout << "LocalIndexQueryTests: ALL PASSED\n" << std::flush;
    }

    return failures;
}
