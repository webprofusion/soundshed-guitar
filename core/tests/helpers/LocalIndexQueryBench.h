#pragma once

// The timing half of LocalIndexQueryMessageTests: the searches the folder views make, against a
// copy of a real index.

#include <algorithm>
#include <chrono>
#include <cstddef>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <string>
#include <utility>
#include <vector>

#include "LocalIndexTestSupport.h"
#include "storage/LocalResourceIndex.h"
#include "util/PathEncoding.h"

namespace guitarfx::test
{
/// The middle and the fastest of a bench's runs. The fastest is the one a busy machine disturbs
/// least, so it is the number to compare between two builds.
struct Timing
{
    double median = 0.0;
    double best = 0.0;
};

inline std::ostream& operator<<(std::ostream& out, const Timing& timing)
{
    return out << timing.median << " ms (best " << timing.best << ")";
}

inline Timing Summarise(std::vector<double> ms)
{
    std::sort(ms.begin(), ms.end());
    return {ms[ms.size() / 2], ms.front()};
}

/// What a bench searches for. The defaults are words most model collections contain; `--word`,
/// `--phrase` and `--folder` name ones that suit the index being timed.
struct BenchOptions
{
    std::filesystem::path idsDir;
    std::string word = "crunch";
    std::string phrase = "clean boost";
    std::string folder;
};

/// `--bench-query <local-index.db> [--ids <dir>] [--word <w>] [--phrase <two words>]
/// [--folder <path>]`: times the searches the folder views make against a copy of a real index,
/// and writes each result's ids to the `--ids` folder so two builds can be compared. Run it on a
/// copy: opening an index can create its tables and its WAL.
inline int RunQueryBench(const std::filesystem::path& dbPath, const BenchOptions& options)
{
    const std::filesystem::path& outDir = options.idsDir;
    storage::LocalResourceIndex index;
    std::string err;

    if (!index.Open(dbPath, err))
    {
        std::cerr << "Open failed: " << err << "\n";
        return 1;
    }

    const auto timed = [](const std::function<std::size_t()>& fn, std::size_t& rows) {
        std::vector<double> ms;

        for (int i = 0; i < 15; ++i)
        {
            const auto t0 = std::chrono::steady_clock::now();
            rows = fn();
            const auto t1 = std::chrono::steady_clock::now();
            ms.push_back(std::chrono::duration<double, std::milli>(t1 - t0).count());
        }

        return Summarise(std::move(ms));
    };

    // The calls as they were before paging: the first `limit` entries in name order.
    const auto legacy = [&](const std::string& name, const std::string& prefix, const std::string& text,
                            const std::string& type, const std::string& status, bool duplicates,
                            const std::vector<std::string>& tags, int limit) {
        std::vector<storage::LocalIndexEntry> last;
        std::size_t rows = 0;
        const Timing ms = timed(
            [&] {
                last = index.SearchEntries(prefix, text, type, status, duplicates, tags, limit);
                return last.size();
            },
            rows);
        std::cout << name << ": " << ms << ", rows " << rows << "\n" << std::flush;

        if (!outDir.empty())
        {
            std::ofstream out(outDir / (name + ".txt"));

            for (const auto& e : last)
            {
                out << e.id << "\n";
            }
        }
    };
    legacy("unfiltered-500", {}, {}, "all", {}, false, {}, 500);
    legacy("unfiltered-2000", {}, {}, "all", {}, false, {}, 2000);
    legacy("unfiltered-all", {}, {}, "all", {}, false, {}, 1000000);
    legacy("duplicates-500", {}, {}, "all", {}, true, {}, 500);
    legacy("duplicates-all", {}, {}, "all", {}, true, {}, 1000000);
    legacy("query-word-500", {}, options.word, "all", {}, false, {}, 500);
    legacy("query-word-all", {}, options.word, "all", {}, false, {}, 1000000);
    legacy("query-phrase-all", {}, options.phrase, "all", {}, false, {}, 1000000);
    legacy("query-name-all", {}, "name", "all", {}, false, {}, 1000000);
    legacy("query-wavenet-all", {}, "wavenet", "all", {}, false, {}, 1000000);
    legacy("query-nomatch", {}, "zzzqqqnotthere", "all", {}, false, {}, 500);
    legacy("missing-500", {}, {}, "all", "missing", false, {}, 500);
    legacy("ir-all", {}, {}, "ir", {}, false, {}, 1000000);
    legacy("folder-all", options.folder, {}, "all", {}, false, {}, 1000000);
    legacy("tag-nomatch", {}, {}, "all", {}, false, {"british"}, 500);

    // A library to filter on: every 7th file by path, every 11th by content, a few starred.
    storage::LocalIndexLibraryLookup library;
    std::string duplicatedHash;
    {
        storage::LocalIndexQuery everything;
        everything.limit = 0;
        const auto all = index.QueryEntries(everything);

        for (std::size_t i = 0; i < all.rows.size(); ++i)
        {
            const auto& row = all.rows[i];
            const std::string id = "lib-" + std::to_string(i);

            if (i % 7 == 0)
            {
                library.idByPath.emplace(row.entry.locations[row.primaryLocation].normalizedPath, id);
            }
            else if (i % 11 == 0)
            {
                library.idByContentHash.emplace(row.entry.contentHash, id);
            }

            if (i % 77 == 0)
            {
                library.favoriteIds.insert(id);
            }

            if (duplicatedHash.empty() && row.entry.locations.size() > 1)
            {
                duplicatedHash = row.entry.contentHash;
            }
        }
    }

    const auto paged = [&](const std::string& name, storage::LocalIndexQuery query) {
        query.libraryLookup = &library;
        storage::LocalIndexQueryResult last;
        std::size_t rows = 0;
        const Timing ms = timed(
            [&] {
                last = index.QueryEntries(query);
                return last.rows.size();
            },
            rows);
        std::cout << name << ": " << ms << ", rows " << rows << " of " << last.total << " from " << last.offset
                  << (last.hasMore ? ", more" : "") << "\n"
                  << std::flush;
    };
    using Filter = storage::LocalIndexLibraryFilter;
    using Sort = storage::LocalIndexSort;
    storage::LocalIndexQuery q;
    q.limit = 200;
    paged("page-1-of-200", q);
    q.offset = 20000;
    paged("page-at-20000", q);
    q = {};
    q.limit = 200;
    q.duplicatesOnly = true;
    paged("duplicates-page", q);
    q.duplicatesOnly = false;
    q.text = options.word;
    paged("query-word-page", q);
    q.text = "wavenet";
    paged("query-wavenet-page", q);
    q.text.clear();
    q.library = Filter::NotInLibrary;
    q.sort = Sort::Size;
    q.descending = true;
    paged("notIn-by-size-page", q);
    q.offset = 15000;
    paged("notIn-by-size-at-15000", q);
    q.offset = 0;
    q.library = Filter::InLibrary;
    q.sort = Sort::Modified;
    paged("in-by-modified-page", q);
    q.library = Filter::Any;
    q.favoritesOnly = true;
    paged("favorites-page", q);
    q = {};
    q.limit = 200;
    q.folderPrefix = options.folder;
    paged("folder-page", q);
    q = {};
    q.contentHash = duplicatedHash;
    paged("copies-of-one-file", q);

    std::size_t tags = 0;
    const Timing tagMs = timed([&] { return index.GetTagCounts({}, "all").size(); }, tags);
    std::cout << "tagCounts-all: " << tagMs << ", tags " << tags << "\n";
    index.Close();
    return 0;
}
} // namespace guitarfx::test
