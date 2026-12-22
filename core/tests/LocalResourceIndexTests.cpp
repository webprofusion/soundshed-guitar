/**
 * LocalResourceIndexTests.cpp — unit tests for the semi-permanent SQLite Local
 * Resource Index (`storage::LocalResourceIndex`) and `LocalFolderIndexer`. What the
 * engine does with a moved or lost file is in LocalIndexRelinkTests.cpp.
 */

#include <chrono>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "LocalIndexTestSupport.h"
#include "MessageHandlerRegistry.h"
#include "controller/LocalFolderIndexer.h"
#include "storage/LocalResourceIndex.h"
#include "util/PathEncoding.h"

namespace fs = std::filesystem;
using namespace guitarfx;
using test::Expect;
using TempDir = test::IndexTempDir;

namespace
{
bool TestMoveDuplicateOfflineAndSemiPermanent()
{
    TempDir tmp;
    const fs::path dbPath = tmp.path / "local-index.db";
    const fs::path rootDir = tmp.path / "collection";
    const fs::path irOrig = rootDir / "CabA.wav";
    test::WriteSmallWav(irOrig, 12345);

    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(dbPath, err), "Open local-index.db failed: " + err))
    {
        return false;
    }

    LocalFolderIndexer indexer({}, index, true);
    const std::vector<IndexedFolderRoot> roots = {{"root-1", rootDir}};
    indexer.IndexRootsSynchronously(roots);

    auto stats = index.GetStats();

    if (!Expect(stats.totalEntries == 1 && stats.presentLocations == 1, "Expected 1 indexed present entry"))
    {
        return false;
    }

    auto entry = index.FindByPath(util::PathToUtf8(irOrig));

    if (!Expect(entry.has_value() && storage::IsLocalIndexId(entry->id), "Expected FindByPath hit with idx: ID"))
    {
        return false;
    }

    const std::string entryId = entry->id;
    const std::string contentHash = entry->contentHash;

    // Persist external Tone 3000 metadata on this entry.
    const nlohmann::json extMeta = {{"provider", "tone3000"}, {"toneTitle", "Vintage 4x12"}, {"creatorName", "Tester"}};

    if (!Expect(index.UpdateExternalMetadata(contentHash, extMeta), "UpdateExternalMetadata failed"))
    {
        return false;
    }

    // Move + rename the file to a subfolder and reindex.
    const fs::path irMoved = rootDir / "sub" / "CabA_Renamed.wav";
    fs::create_directories(irMoved.parent_path());
    fs::rename(irOrig, irMoved);
    indexer.IndexRootsSynchronously(roots);

    auto resolved = index.ResolvePresentPathByIdOrHash(entryId);

    if (!Expect(resolved.has_value() && storage::NormalizeIndexPath(*resolved) == storage::NormalizeIndexPath(irMoved),
                "Move-tolerant resolve did not follow moved file"))
    {
        return false;
    }

    // Create a duplicate copy of the exact same IR content in another subfolder.
    const fs::path irDup = rootDir / "dups" / "CabA_Copy.wav";
    fs::create_directories(irDup.parent_path());
    fs::copy_file(irMoved, irDup);
    indexer.IndexRootsSynchronously(roots);

    stats = index.GetStats();

    if (!Expect(stats.totalEntries == 1 && stats.duplicateEntries == 1 && stats.presentLocations == 2,
                "Expected 1 duplicate entry with 2 present locations"))
    {
        return false;
    }

    // Simulate an unplugged removable drive: point root-1 at a non-existent folder.
    indexer.IndexRootsSynchronously({{"root-1", tmp.path / "unplugged_drive"}});
    stats = index.GetStats();

    if (!Expect(stats.offlineLocations == 2 && stats.presentLocations == 0,
                "Expected 2 offline locations when root is unmounted"))
    {
        return false;
    }

    // Bring drive back, then delete both files on disk -> marked missing, NOT deleted!
    fs::remove(irMoved);
    fs::remove(irDup);
    indexer.IndexRootsSynchronously(roots);
    stats = index.GetStats();

    if (!Expect(stats.totalEntries == 1 && stats.presentLocations == 0 && stats.missingLocations >= 2,
                "Semi-permanent guarantee failed: missing files must remain in index"))
    {
        return false;
    }

    // Reopen DB and verify external metadata survived!
    index.Close();

    if (!Expect(index.Open(dbPath, err), "Reopen local-index.db failed: " + err))
    {
        return false;
    }

    auto reloaded = index.FindById(entryId);

    if (!Expect(reloaded.has_value() && reloaded->externalMetadata.value("toneTitle", "") == "Vintage 4x12",
                "External metadata did not persist across DB reopen"))
    {
        return false;
    }

    // Explicit manual removal finally deletes the entry.
    if (!Expect(index.RemoveEntry(entryId), "RemoveEntry failed"))
    {
        return false;
    }

    stats = index.GetStats();

    if (!Expect(stats.totalEntries == 0, "Expected 0 entries after manual RemoveEntry"))
    {
        return false;
    }

    return true;
}

bool TestStandaloneOnlyMaintenanceGate()
{
    TempDir tmp;
    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(tmp.path / "local-index.db", err), "Open failed"))
    {
        return false;
    }

    std::vector<nlohmann::json> emitted;
    LocalFolderIndexer pluginIndexer([&](const std::string& raw) { emitted.push_back(nlohmann::json::parse(raw)); },
                                     index,
                                     /*allowBackgroundMaintenance=*/false);

    if (!Expect(!pluginIndexer.IsMaintenanceAllowed(), "Plugin indexer must disable background maintenance"))
    {
        return false;
    }

    MessageHandlerRegistry registry;
    pluginIndexer.RegisterMessageHandlers(registry);
    registry.Dispatch("reindexLocalFolders", nlohmann::json{{"roots", nlohmann::json::array()}});

    if (!Expect(!emitted.empty() && emitted.back().value("type", "") == "localIndexStatus" &&
                    emitted.back().value("maintenanceAvailable", true) == false,
                "Plugin reindexLocalFolders should report maintenanceAvailable=false"))
    {
        return false;
    }

    return true;
}
} // namespace

int main(int argc, char** argv)
{
    if (argc >= 3 && std::string(argv[1]) == "--bench")
    {
        const fs::path benchDir = fs::path("D:/t/local-index-bench");
        std::error_code ec;
        fs::remove_all(benchDir, ec);
        fs::create_directories(benchDir, ec);
        const fs::path dbPath = benchDir / "local-index.db";

        storage::LocalResourceIndex index;
        std::string err;

        if (!index.Open(dbPath, err))
        {
            std::cerr << "Open failed: " << err << "\n";
            return 1;
        }

        std::vector<IndexedFolderRoot> roots;

        for (int i = 2; i < argc; ++i)
        {
            roots.push_back({"bench-" + std::to_string(i - 1), fs::path(argv[i])});
        }

        LocalFolderIndexer indexer({}, index, true);
        const auto t0 = std::chrono::steady_clock::now();
        indexer.IndexRootsSynchronously(roots);
        const auto t1 = std::chrono::steady_clock::now();
        const auto stats1 = index.GetStats();
        const auto coldMs = std::chrono::duration_cast<std::chrono::milliseconds>(t1 - t0).count();

        const auto t2 = std::chrono::steady_clock::now();
        indexer.IndexRootsSynchronously(roots);
        const auto t3 = std::chrono::steady_clock::now();
        const auto warmMs = std::chrono::duration_cast<std::chrono::milliseconds>(t3 - t2).count();

        const auto dbBytes = fs::file_size(dbPath, ec);
        index.Close();
        fs::remove_all(benchDir, ec);

        std::cout << "Benchmark complete:\n"
                  << "  Cold index: " << coldMs << " ms\n"
                  << "  Warm fast-skip reindex: " << warmMs << " ms\n"
                  << "  Unique entries: " << stats1.totalEntries << "\n"
                  << "  Present locations: " << stats1.presentLocations << "\n"
                  << "  Duplicate entries: " << stats1.duplicateEntries << "\n"
                  << "  DB size: " << (dbBytes / 1024) << " KB\n";
        return 0;
    }

    int failures = 0;
    std::cout << "[1] TestMoveDuplicateOfflineAndSemiPermanent...\n" << std::flush;

    if (!TestMoveDuplicateOfflineAndSemiPermanent())
    {
        ++failures;
    }

    std::cout << "[2] TestStandaloneOnlyMaintenanceGate...\n" << std::flush;

    if (!TestStandaloneOnlyMaintenanceGate())
    {
        ++failures;
    }

    std::cout << "[3] TestSearchTagsAndRemoveMissing...\n" << std::flush;
    {
        TempDir tmp;
        const fs::path dbPath = tmp.path / "local-index.db";
        const fs::path rootDir = tmp.path / "rig";
        const fs::path f1 = rootDir / "Amps" / "JCM800.wav";
        const fs::path f2 = rootDir / "Cabs" / "V30.wav";
        const fs::path f2Dup = rootDir / "Backup" / "V30_copy.wav";
        test::WriteSmallWav(f1, 1111);
        test::WriteSmallWav(f2, 2222);
        test::WriteSmallWav(f2Dup, 2222);

        storage::LocalResourceIndex index;
        std::string err;

        if (!Expect(index.Open(dbPath, err), "Open for search test failed: " + err))
        {
            ++failures;
        }
        else
        {
            LocalFolderIndexer indexer({}, index, true);
            indexer.IndexRootsSynchronously({{"r1", rootDir}});

            const auto e1 = index.FindByPath(util::PathToUtf8(f1));
            const auto e2 = index.FindByPath(util::PathToUtf8(f2));

            if (!Expect(e1.has_value() && e2.has_value(), "Expected both indexed entries"))
            {
                ++failures;
            }
            else
            {
                index.UpdateEntryTags(e1->id, {"British", "Crunch"});
                index.UpdateEntryTags(e2->id, {"British", "Cab"});

                const auto tagCounts = index.GetTagCounts({}, {});

                if (!Expect(!tagCounts.empty() && tagCounts.front().first == "British" && tagCounts.front().second == 2,
                            "Expected British (2) as top tag"))
                {
                    ++failures;
                }

                const auto byTag = index.SearchEntries({}, {}, {}, {}, false, {"Crunch"}, 100);

                if (!Expect(byTag.size() == 1 && byTag.front().id == e1->id, "SearchEntries tag filter failed"))
                {
                    ++failures;
                }

                const auto byPrefix =
                    index.SearchEntries(util::PathToUtf8(rootDir / "Cabs"), {}, {}, {}, false, {}, 100);

                if (!Expect(byPrefix.size() == 1 && byPrefix.front().id == e2->id,
                            "SearchEntries prefix filter failed"))
                {
                    ++failures;
                }

                const auto dups = index.SearchEntries({}, {}, {}, {}, true, {}, 100);

                if (!Expect(dups.size() == 1 && dups.front().id == e2->id, "SearchEntries duplicates filter failed"))
                {
                    ++failures;
                }

                // Rename tag "British" -> "UK", then delete "Crunch".
                index.RenameOrDeleteTag("British", "UK");
                index.RenameOrDeleteTag("Crunch", "");
                const auto afterRename = index.GetTagCounts({}, {});

                if (!Expect(!afterRename.empty() && afterRename.front().first == "UK" &&
                                afterRename.front().second == 2,
                            "RenameOrDeleteTag rename failed"))
                {
                    ++failures;
                }

                const auto afterDelete = index.SearchEntries({}, {}, {}, {}, false, {"Crunch"}, 100);

                if (!Expect(afterDelete.empty(), "RenameOrDeleteTag delete failed"))
                {
                    ++failures;
                }

                // Delete f1 on disk, reindex to mark missing, then prune with RemoveMissingLocations().
                std::error_code ec;
                fs::remove(f1, ec);
                indexer.IndexRootsSynchronously({{"r1", rootDir}});
                const auto missingBefore = index.SearchEntries({}, {}, {}, "missing", false, {}, 100);

                if (!Expect(missingBefore.size() == 1, "Expected 1 missing entry before prune"))
                {
                    ++failures;
                }

                const int pruned = index.RemoveMissingLocations();
                const auto missingAfter = index.SearchEntries({}, {}, {}, "missing", false, {}, 100);

                if (!Expect(pruned == 1 && missingAfter.empty(), "RemoveMissingLocations failed"))
                {
                    ++failures;
                }
            }

            index.Close();
        }
    }

    // 4. Removing a configured folder root prunes obsolete alternative paths, preserves offline
    //    active roots, transfers ownership when a nested child root is removed, and clears all
    //    entries when the last root is removed.
    std::cout << "TestRemovedRootPruning...\n" << std::flush;
    {
        TempDir tmp;
        const fs::path dbPath = tmp.path / "local-index.db";
        const fs::path rootA = tmp.path / "tests";
        const fs::path rootB = tmp.path / "othertests";
        const fs::path childA = rootA / "sub";
        const fs::path irA = rootA / "test.wav";
        const fs::path irB = rootB / "test.wav";
        const fs::path onlyB = rootB / "only_b.wav";
        const fs::path nestedIr = childA / "nested.wav";

        test::WriteSmallWav(irA, 321);
        fs::create_directories(rootB);
        fs::copy_file(irA, irB);
        test::WriteSmallWav(onlyB, 654);
        test::WriteSmallWav(nestedIr, 987);

        storage::LocalResourceIndex index;
        std::string err;

        if (!Expect(index.Open(dbPath, err), "Open prune_roots DB failed: " + err))
        {
            ++failures;
        }
        else
        {
            LocalFolderIndexer indexer({}, index, true);
            const std::vector<IndexedFolderRoot> initialRoots = {
                {"root-a", rootA}, {"root-b", rootB}, {"root-sub", childA}};
            indexer.IndexRootsSynchronously(initialRoots);

            auto stats = index.GetStats();

            if (!Expect(stats.totalEntries == 3 && stats.presentLocations == 4 && stats.duplicateEntries == 1,
                        "Expected 3 entries, 4 locations, 1 duplicate before removing root-b"))
            {
                ++failures;
            }

            // Remove root-b and root-sub (keeping root-a, which still encloses nested.wav).
            // Note irB still exists on disk; removing root-b must still drop its alternative path.
            const auto pruned = indexer.IndexRootsSynchronously({{"root-a", rootA}});
            const std::string normA = storage::NormalizeIndexPath(irA);
            const std::string normB = storage::NormalizeIndexPath(irB);
            const std::string normOnlyB = storage::NormalizeIndexPath(onlyB);

            if (!Expect(pruned.removedLocations == 2 && pruned.removedEntries == 1,
                        "Expected 2 removed locations (irB + onlyB) and 1 orphan entry removed"))
            {
                ++failures;
            }

            if (!Expect(pruned.relocationsByNormalizedPath.count(normB) == 1 &&
                            storage::NormalizeIndexPath(pruned.relocationsByNormalizedPath.at(normB)) == normA,
                        "Expected relocation from removed root-b copy to surviving root-a copy"))
            {
                ++failures;
            }

            if (!Expect(pruned.removedNormalizedPaths.count(normOnlyB) == 1 &&
                            pruned.relocationsByNormalizedPath.count(normOnlyB) == 0,
                        "Unique file in removed root should be marked removed with no relocation"))
            {
                ++failures;
            }

            stats = index.GetStats();
            const auto remaining = index.FindByPath(util::PathToUtf8(irA));
            const auto goneB = index.FindByPath(util::PathToUtf8(irB));
            const auto nested = index.FindByPath(util::PathToUtf8(nestedIr));

            if (!Expect(stats.totalEntries == 2 && stats.presentLocations == 2 && stats.duplicateEntries == 0 &&
                            remaining.has_value() && remaining->locations.size() == 1 && !goneB.has_value() &&
                            nested.has_value() && nested->locations.size() == 1 &&
                            nested->locations.front().rootId == "root-a",
                        "Expected single remaining reference for test.wav and root-a ownership for nested.wav"))
            {
                ++failures;
            }

            // Removing the last root clears the remaining indexed locations.
            const auto cleared = indexer.IndexRootsSynchronously({});
            stats = index.GetStats();

            if (!Expect(cleared.removedLocations == 2 && cleared.removedEntries == 2 && stats.totalEntries == 0 &&
                            stats.presentLocations == 0,
                        "Removing the last root should prune all remaining entries"))
            {
                ++failures;
            }

            index.Close();
        }
    }

    // 5. Indexed files store positive Unix-epoch mtime_ns (never wrapped negative on Windows) and
    //    opening an existing DB migrates legacy negative wrapped Windows mtime_ns in place.
    std::cout << "TestMtimeUnixEpochAndMigration...\n" << std::flush;
    {
        TempDir tmp;
        const fs::path dbPath = tmp.path / "local-index.db";
        const fs::path rootDir = tmp.path / "irs";
        const fs::path irFile = rootDir / "FreshIR.wav";
        test::WriteSmallWav(irFile, 111);

        storage::LocalResourceIndex index;
        std::string err;

        if (!Expect(index.Open(dbPath, err), "Open mtime test DB failed: " + err))
        {
            ++failures;
        }
        else
        {
            LocalFolderIndexer indexer({}, index, true);
            indexer.IndexRootsSynchronously({{"r-mtime", rootDir}});
            const auto found = index.FindByPath(util::PathToUtf8(irFile));
            // 2001-09-09T01:46:40Z in nanoseconds — any modern file must exceed this and stay positive.
            constexpr std::int64_t kMinModernUnixNs = 1000000000000000000LL;

            if (!Expect(found.has_value() && !found->locations.empty() &&
                            found->locations.front().mtimeNs > kMinModernUnixNs,
                        "Expected indexed file mtimeNs to be positive Unix-epoch nanoseconds"))
            {
                ++failures;
            }

            // Simulate a pre-fix wrapped negative mtime_ns stored in SQLite, then reopen to verify migration.
#ifdef _WIN32
            constexpr std::int64_t kWrappedSample = -5005149989709551616LL;
            constexpr std::int64_t kExpectedUnixNs = 1797120484000000000LL;
            storage::IndexedFileUpsert legacy;
            legacy.contentHash = "ir-content-v1:wrapped-mtime-test";
            legacy.resourceType = "ir";
            legacy.rootId = "r-mtime";
            legacy.displayPath = util::PathToUtf8(rootDir / "Wrapped.wav");
            legacy.fileName = "Wrapped.wav";
            legacy.defaultDisplayName = "Wrapped";
            legacy.sizeBytes = 64;
            legacy.mtimeNs = kWrappedSample;
            index.UpsertFile(legacy);
            index.Close();

            if (!Expect(index.Open(dbPath, err), "Reopen mtime migration DB failed: " + err))
            {
                ++failures;
            }
            else
            {
                const auto migrated = index.FindByPath(legacy.displayPath);

                if (!Expect(migrated.has_value() && !migrated->locations.empty() &&
                                migrated->locations.front().mtimeNs == kExpectedUnixNs,
                            "Expected legacy wrapped Windows mtime_ns to migrate in place to exact Unix-epoch ns"))
                {
                    ++failures;
                }
            }

#endif
            index.Close();
        }
    }

    if (failures == 0)
    {
        std::cout << "LocalResourceIndexTests: ALL PASSED\n" << std::flush;
    }

    return failures;
}
