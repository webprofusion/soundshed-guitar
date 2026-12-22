/**
 * LocalIndexRelinkTests.cpp — what the engine does with a file that moved or was lost, through
 * the local index: `PluginController::ResolveResourceRef` finds a moved copy, and a library entry
 * whose file has gone is relinked to an indexed copy with the same contents.
 */

#include <chrono>
#include <filesystem>
#include <functional>
#include <iostream>
#include <string>
#include <thread>

#include <nlohmann/json.hpp>

#include "LocalIndexTestSupport.h"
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
using test::Expect;
using TempDir = test::IndexTempDir;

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

bool TestPluginControllerMoveTolerantResolve()
{
    TempDir tmp;
    const fs::path settingsSandbox = tmp.path / "settings";
    fs::create_directories(settingsSandbox);
    test::SetSettingsEnvRoot(settingsSandbox);

    const fs::path rootDir = tmp.path / "local_irs";
    const fs::path origPath = rootDir / "Original.wav";
    test::WriteSmallWav(origPath, 22222);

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

/// Legacy missing library entry (no contentHash, only legacy ModelHasher file hash) auto-heals
/// to a present indexed copy with the same filename & verified file hash, while a hash mismatch
/// with the same filename is never falsely relinked.
int TestLegacyHashAutoHeal()
{
    int failures = 0;
    TempDir tmp;
    test::SetSettingsEnvRoot(tmp.path / "settings");
    const fs::path localRoot = tmp.path / "local_irs";
    const fs::path movedIr = localRoot / "Bricasti" / "1 Halls 01 Large Hall, 48K L.wav";
    const fs::path missingOld = tmp.path / "old_temp" / "Bricasti" / "1 Halls 01 Large Hall, 48K L.wav";
    test::WriteSmallWav(movedIr, 555);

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

            if (!Expect(untouched.has_value() &&
                            storage::NormalizeIndexPath(untouched->filePath) == storage::NormalizeIndexPath(missingOld),
                        "Legacy entry with non-matching file hash must not be falsely relinked"))
            {
                ++failures;
            }

            store.Close();
        }
    }

    return failures;
}
} // namespace

int main()
{
    std::cout << "TestPluginControllerMoveTolerantResolve...\n" << std::flush;
    int failures = TestPluginControllerMoveTolerantResolve() ? 0 : 1;
    std::cout << "TestLegacyHashAutoHeal...\n" << std::flush;
    failures += TestLegacyHashAutoHeal();

    if (failures == 0)
    {
        std::cout << "LocalIndexRelinkTests: ALL PASSED\n" << std::flush;
    }

    return failures;
}
