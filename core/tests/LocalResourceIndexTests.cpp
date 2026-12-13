/**
 * LocalResourceIndexTests.cpp — unit tests for the semi-permanent SQLite Local
 * Resource Index (`storage::LocalResourceIndex`), `LocalFolderIndexer`, and
 * move-tolerant `PluginController::ResolveResourceRef`.
 */

#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <random>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "MessageHandlerRegistry.h"
#include "MessageThreadTestHost.h"
#include "PluginController.h"
#include "controller/LocalFolderIndexer.h"
#include "models/ContentHash.h"
#include "models/ModelHasher.h"
#include "resources/ResourceLibrary.h"
#include "storage/JsonStore.h"
#include "storage/LocalResourceIndex.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

namespace fs = std::filesystem;
using namespace guitarfx;

namespace
{
class QuietHost final : public test::PumpedTestHost
{
  public:
    explicit QuietHost(const fs::path& root, bool standalone = true)
        : PumpedTestHost(root, std::this_thread::get_id(), 48000.0, 512), mStandalone(standalone)
    {
    }

    bool IsStandalone() const override
    {
        return mStandalone;
    }

    void SendMessageToUI(const std::string&) override
    {
    }

    void RunOnMainThread(std::function<void()> fn) override
    {
        fn();
    }

  private:
    bool mStandalone = true;
};

struct TempDir
{
    fs::path path;

    TempDir()
    {
        std::random_device rd;
        std::mt19937_64 gen(rd());
        const auto suffix = std::to_string(gen());
        path = fs::temp_directory_path() / ("soundshed_local_index_test_" + suffix);
        fs::create_directories(path);
    }

    ~TempDir()
    {
        std::error_code ec;
        fs::remove_all(path, ec);
    }
};

bool Expect(bool cond, const std::string& msg)
{
    if (!cond)
    {
        std::cerr << "FAIL: " << msg << "\n";
    }

    return cond;
}

void WriteMinimalWav(const fs::path& filePath, std::int16_t sampleVal)
{
    fs::create_directories(filePath.parent_path());
    std::ofstream out(filePath, std::ios::binary);
    // Minimal 16-bit mono PCM WAV with 4 samples.
    const std::uint32_t dataSize = 8;
    const std::uint32_t riffSize = 36 + dataSize;
    const std::uint32_t fmtSize = 16;
    const std::uint16_t audioFmt = 1;
    const std::uint16_t channels = 1;
    const std::uint32_t sampleRate = 48000;
    const std::uint32_t byteRate = sampleRate * channels * 2;
    const std::uint16_t blockAlign = channels * 2;
    const std::uint16_t bitsPerSample = 16;

    out.write("RIFF", 4);
    out.write(reinterpret_cast<const char*>(&riffSize), 4);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    out.write(reinterpret_cast<const char*>(&fmtSize), 4);
    out.write(reinterpret_cast<const char*>(&audioFmt), 2);
    out.write(reinterpret_cast<const char*>(&channels), 2);
    out.write(reinterpret_cast<const char*>(&sampleRate), 4);
    out.write(reinterpret_cast<const char*>(&byteRate), 4);
    out.write(reinterpret_cast<const char*>(&blockAlign), 2);
    out.write(reinterpret_cast<const char*>(&bitsPerSample), 2);
    out.write("data", 4);
    out.write(reinterpret_cast<const char*>(&dataSize), 4);

    for (int i = 0; i < 4; ++i)
    {
        out.write(reinterpret_cast<const char*>(&sampleVal), 2);
    }
}

bool TestMoveDuplicateOfflineAndSemiPermanent()
{
    TempDir tmp;
    const fs::path dbPath = tmp.path / "local-index.db";
    const fs::path rootDir = tmp.path / "collection";
    const fs::path irOrig = rootDir / "CabA.wav";
    WriteMinimalWav(irOrig, 12345);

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

bool TestPluginControllerMoveTolerantResolve()
{
    TempDir tmp;
    const fs::path settingsSandbox = tmp.path / "settings";
    fs::create_directories(settingsSandbox);
    test::SetSettingsEnvRoot(settingsSandbox);

    const fs::path rootDir = tmp.path / "local_irs";
    const fs::path origPath = rootDir / "Original.wav";
    WriteMinimalWav(origPath, 22222);

    QuietHost host(tmp.path / "userdata", /*standalone=*/true);
    PluginController controller(host);
    controller.Initialize();

    // Populate the controller's local-index.db synchronously via a second handle on the same DB.
    FileSystem fsHelper;
    const fs::path controllerIndexPath = fsHelper.ResolveSettingsDirectory() / "local-index.db";
    storage::LocalResourceIndex helperIndex;
    std::string err;

    if (!Expect(helperIndex.Open(controllerIndexPath, err), "Open sandbox index failed: " + err))
    {
        return false;
    }

    LocalFolderIndexer indexer({}, helperIndex, true);
    indexer.IndexRootsSynchronously({{"r1", rootDir}});

    auto entry = helperIndex.FindByPath(util::PathToUtf8(origPath));

    if (!Expect(entry.has_value(), "Expected indexed entry for Original.wav"))
    {
        return false;
    }

    // Move the file and reindex.
    const fs::path movedPath = rootDir / "nested" / "Moved.wav";
    fs::create_directories(movedPath.parent_path());
    fs::rename(origPath, movedPath);
    indexer.IndexRootsSynchronously({{"r1", rootDir}});
    helperIndex.Close();

    // 1. Resolve by idx:<contentHash>
    ResourceRef idxRef;
    idxRef.resourceType = "ir";
    idxRef.resourceId = entry->id;
    auto resolvedIdx = controller.ResolveResourceRef(idxRef);

    if (!Expect(resolvedIdx.has_value() &&
                    storage::NormalizeIndexPath(*resolvedIdx) == storage::NormalizeIndexPath(movedPath),
                "PluginController::ResolveResourceRef failed for idx: ref"))
    {
        return false;
    }

    // 2. Resolve by stale direct filePath (auto-heals to movedPath!)
    ResourceRef stalePathRef;
    stalePathRef.resourceType = "ir";
    stalePathRef.filePath = origPath;
    auto resolvedStale = controller.ResolveResourceRef(stalePathRef);

    if (!Expect(resolvedStale.has_value() &&
                    storage::NormalizeIndexPath(*resolvedStale) == storage::NormalizeIndexPath(movedPath),
                "PluginController::ResolveResourceRef failed to heal moved direct filePath"))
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

    std::cout << "[3] TestPluginControllerMoveTolerantResolve...\n" << std::flush;

    if (!TestPluginControllerMoveTolerantResolve())
    {
        ++failures;
    }

    std::cout << "[4] TestSearchTagsAndRemoveMissing...\n" << std::flush;
    {
        TempDir tmp;
        const fs::path dbPath = tmp.path / "local-index.db";
        const fs::path rootDir = tmp.path / "rig";
        const fs::path f1 = rootDir / "Amps" / "JCM800.wav";
        const fs::path f2 = rootDir / "Cabs" / "V30.wav";
        const fs::path f2Dup = rootDir / "Backup" / "V30_copy.wav";
        WriteMinimalWav(f1, 1111);
        WriteMinimalWav(f2, 2222);
        WriteMinimalWav(f2Dup, 2222);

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

    // 5. Removing a configured folder root prunes obsolete alternative paths, preserves offline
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

        WriteMinimalWav(irA, 321);
        fs::create_directories(rootB);
        fs::copy_file(irA, irB);
        WriteMinimalWav(onlyB, 654);
        WriteMinimalWav(nestedIr, 987);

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

    // 6. Legacy missing library entry (no contentHash, only legacy ModelHasher file hash) auto-heals
    //    to a present indexed copy with the same filename & verified file hash, while a hash mismatch
    //    with the same filename is never falsely relinked.
    std::cout << "TestLegacyHashAutoHeal...\n" << std::flush;
    {
        TempDir tmp;
        test::SetSettingsEnvRoot(tmp.path / "settings");
        const fs::path localRoot = tmp.path / "local_irs";
        const fs::path movedIr = localRoot / "Bricasti" / "1 Halls 01 Large Hall, 48K L.wav";
        const fs::path missingOld = tmp.path / "old_temp" / "Bricasti" / "1 Halls 01 Large Hall, 48K L.wav";
        WriteMinimalWav(movedIr, 555);

        FileSystem fsHelper;
        const fs::path settingsDir = fsHelper.ResolveSettingsDirectory();
        fs::create_directories(settingsDir);
        const std::string legacyHash = ModelHasher().HashFile(movedIr);

        {
            storage::LocalResourceIndex idx;
            std::string err;

            if (!Expect(idx.Open(settingsDir / "local-index.db", err), "Open legacy heal index failed: " + err))
            {
                ++failures;
            }
            else
            {
                LocalFolderIndexer indexer({}, idx, true);
                indexer.IndexRootsSynchronously({{"root-local", localRoot}});
                const auto byName = idx.FindPresentLocationsByFileName("1 halls 01 large hall, 48k l.wav", "ir");

                if (!Expect(byName.size() == 1 && storage::NormalizeIndexPath(byName.front().displayPath) ==
                                                      storage::NormalizeIndexPath(movedIr),
                            "FindPresentLocationsByFileName should match case-insensitively"))
                {
                    ++failures;
                }

                idx.Close();
            }
        }

        {
            storage::JsonStore store;
            std::string err;

            if (!Expect(store.Open(settingsDir / "soundshed.db", err), "Open legacy heal store failed: " + err))
            {
                ++failures;
            }
            else
            {
                LibraryResource matching;
                matching.type = "ir";
                matching.id = "legacy-ir-match";
                matching.name = "1 Halls 01 Large Hall, 48K L";
                matching.category = "reverb";
                matching.filePath = missingOld;
                matching.hash = legacyHash;
                matching.metadata = {{"provider", "local"}, {"sourceFileName", "1 Halls 01 Large Hall, 48K L.wav"}};

                LibraryResource wrongHash = matching;
                wrongHash.id = "legacy-ir-wrong-hash";
                wrongHash.hash = "0000000000000000";

                const fs::path resourcesRoot = settingsDir / "resources";
                ResourceLibrary::PutInStore(store, matching, resourcesRoot);
                ResourceLibrary::PutInStore(store, wrongHash, resourcesRoot);
                store.Close();
            }
        }

        QuietHost host(tmp.path / "userdata", true);
        PluginController controller(host);
        controller.Initialize();
        controller.HandleUIMessage(nlohmann::json{
            {"type", "setSetting"},
            {"key", "resources.folderBrowser.roots"},
            {"value", nlohmann::json::array(
                          {{{"id", "root-local"}, {"label", "local_irs"}, {"path", util::PathToUtf8(localRoot)}}})}}
                                       .dump());

        // Wait for the background scan + posted HealReferencesFromLocalIndex main-thread task to complete.
        const auto healDeadline = std::chrono::steady_clock::now() + std::chrono::seconds(10);
        bool healedInStore = false;

        while (std::chrono::steady_clock::now() < healDeadline && !healedInStore)
        {
            host.Pump();
            storage::JsonStore checkStore;
            std::string checkErr;

            if (checkStore.Open(settingsDir / "soundshed.db", checkErr))
            {
                ResourceLibrary probe;
                probe.LoadFromStore(checkStore, settingsDir / "resources");
                const auto entry = probe.LookupResource("ir", "legacy-ir-match");
                checkStore.Close();
                healedInStore =
                    entry && storage::NormalizeIndexPath(entry->filePath) == storage::NormalizeIndexPath(movedIr);
            }

            if (!healedInStore)
            {
                std::this_thread::sleep_for(std::chrono::milliseconds(15));
            }
        }

        if (!Expect(healedInStore, "Timed out waiting for legacy entry auto-heal after rescan"))
        {
            ++failures;
        }

        {
            storage::JsonStore store;
            std::string err;

            if (!Expect(store.Open(settingsDir / "soundshed.db", err), "Reopen legacy heal store failed: " + err))
            {
                ++failures;
            }
            else
            {
                ResourceLibrary reloaded;
                reloaded.LoadFromStore(store, settingsDir / "resources");
                const auto healed = reloaded.LookupResource("ir", "legacy-ir-match");
                const auto untouched = reloaded.LookupResource("ir", "legacy-ir-wrong-hash");

                if (!Expect(healed.has_value() &&
                                storage::NormalizeIndexPath(healed->filePath) == storage::NormalizeIndexPath(movedIr) &&
                                healed->metadata.count(kContentHashMetadataKey) == 1 &&
                                !healed->metadata.at(kContentHashMetadataKey).empty(),
                            "Legacy entry with matching file hash should auto-heal and backfill contentHash"))
                {
                    ++failures;
                }

                if (!Expect(untouched.has_value() && storage::NormalizeIndexPath(untouched->filePath) ==
                                                         storage::NormalizeIndexPath(missingOld),
                            "Legacy entry with non-matching file hash must not be falsely relinked"))
                {
                    ++failures;
                }

                store.Close();
            }
        }
    }

    // 7. Indexed files store positive Unix-epoch mtime_ns (never wrapped negative on Windows) and
    //    opening an existing DB migrates legacy negative wrapped Windows mtime_ns in place.
    std::cout << "TestMtimeUnixEpochAndMigration...\n" << std::flush;
    {
        TempDir tmp;
        const fs::path dbPath = tmp.path / "local-index.db";
        const fs::path rootDir = tmp.path / "irs";
        const fs::path irFile = rootDir / "FreshIR.wav";
        WriteMinimalWav(irFile, 111);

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
