/**
 * LocalIndexQueryMessageTests.cpp — "queryLocalIndex" as the UI sends it, through the controller:
 * the reply's shape with and without the paging fields, and the library and favourites filters
 * against a real resource library. Also times the search (`--bench-query`) and whole requests
 * (`--bench-message`) against a copy of a real index.
 */

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "LocalIndexTestSupport.h"
#include "MessageThreadTestHost.h"
#include "PluginController.h"
#include "controller/LocalFolderIndexer.h"
#include "presets/PresetStorage.h"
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
class RecordingHost final : public test::PumpedTestHost
{
  public:
    explicit RecordingHost(const fs::path& root, bool pumpAsync = false)
        : PumpedTestHost(root, std::this_thread::get_id(), 48000.0, 512), mPumpAsync(pumpAsync)
    {
    }

    bool IsStandalone() const override
    {
        return true;
    }

    void SendMessageToUI(const std::string& message) override
    {
        std::lock_guard<std::mutex> lock(mMutex);
        messages.push_back(message);

        if (message.find("\"type\":\"state\"") != std::string::npos)
        {
            lastState = message;
        }
    }

    void RunOnMainThread(std::function<void()> fn) override
    {
        if (mPumpAsync)
        {
            PumpedTestHost::RunOnMainThread(std::move(fn));
        }
        else
        {
            fn();
        }
    }

    std::vector<std::string> TakeMessages()
    {
        std::lock_guard<std::mutex> lock(mMutex);
        std::vector<std::string> out;
        out.swap(messages);
        return out;
    }

    bool WaitForScanIdle(int timeoutMs = 15000)
    {
        bool sawRunning = false;
        const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeoutMs);

        while (std::chrono::steady_clock::now() < deadline)
        {
            Pump();

            for (const auto& raw : TakeMessages())
            {
                const auto parsed = nlohmann::json::parse(raw, nullptr, false);

                if (!parsed.is_object() || parsed.value("type", "") != "localIndexStatus")
                {
                    continue;
                }

                if (parsed.value("running", false))
                {
                    sawRunning = true;
                }
                else if (sawRunning)
                {
                    Pump();
                    return true;
                }
            }

            std::this_thread::sleep_for(std::chrono::milliseconds(10));
        }

        Pump();
        return false;
    }

    /// Sends `request` and returns the last message of `replyType` it produced.
    nlohmann::json Ask(PluginController& controller, const nlohmann::json& request, const std::string& replyType)
    {
        (void)TakeMessages();
        controller.HandleUIMessage(request.dump());

        if (mPumpAsync)
        {
            Pump();
        }

        const auto batch = TakeMessages();

        for (auto it = batch.rbegin(); it != batch.rend(); ++it)
        {
            auto parsed = nlohmann::json::parse(*it, nullptr, false);

            if (parsed.is_object() && parsed.value("type", "") == replyType)
            {
                return parsed;
            }
        }

        return nlohmann::json::object();
    }

    /// The answer to a "queryLocalIndex" with these fields.
    nlohmann::json Query(PluginController& controller, nlohmann::json fields)
    {
        fields["type"] = "queryLocalIndex";
        return Ask(controller, fields, "localIndexResults");
    }

    bool mPumpAsync = false;
    std::mutex mMutex;
    std::vector<std::string> messages;
    std::string lastState;
};

/// The files of a reply, as normalised paths so they compare whatever the separators.
std::vector<std::string> FilePaths(const nlohmann::json& reply)
{
    std::vector<std::string> paths;

    if (reply.contains("files") && reply["files"].is_array())
    {
        for (const auto& file : reply["files"])
        {
            paths.push_back(storage::NormalizeIndexPath(file.value("path", std::string())));
        }
    }

    return paths;
}

bool TestQueryLocalIndexMessage()
{
    TempDir tmp;
    const fs::path settingsSandbox = tmp.path / "settings";
    fs::create_directories(settingsSandbox);
    test::SetSettingsEnvRoot(settingsSandbox);

    // Five IRs, one of them twice: Bravo also sits in Copies. Sizes differ so a sort can tell.
    const fs::path rootDir = tmp.path / "irs";
    const std::vector<std::pair<std::string, int>> files = {
        {"Alpha.wav", 4}, {"Bravo.wav", 40}, {"Charlie.wav", 12}, {"Delta.wav", 28}, {"Echo.wav", 20}};
    std::int16_t sample = 100;

    for (const auto& [name, extraSamples] : files)
    {
        test::WriteSmallWav(rootDir / name, sample, 4 + extraSamples);
        ++sample;
    }

    fs::create_directories(rootDir / "Copies");
    fs::copy_file(rootDir / "Bravo.wav", rootDir / "Copies" / "Bravo again.wav");

    RecordingHost host(tmp.path / "userdata");
    PluginController controller(host);
    controller.Initialize();

    FileSystem fsHelper;
    storage::LocalResourceIndex helperIndex;
    std::string err;

    if (!Expect(helperIndex.Open(fsHelper.ResolveSettingsDirectory() / "local-index.db", err),
                "Open sandbox index failed: " + err))
    {
        return false;
    }

    LocalFolderIndexer indexer({}, helperIndex, true);
    indexer.IndexRootsSynchronously({{"r1", rootDir}});
    const auto bravo = helperIndex.FindByPath(util::PathToUtf8(rootDir / "Bravo.wav"));
    helperIndex.Close();

    if (!Expect(bravo.has_value() && bravo->locations.size() == 2, "Bravo should be indexed at two locations"))
    {
        return false;
    }

    using Paths = std::vector<std::string>;
    const auto rawPath = [&](const std::string& relative) { return util::PathToUtf8(rootDir / relative); };
    const auto path = [&](const std::string& relative) { return storage::NormalizeIndexPath(rootDir / relative); };
    const auto normalized = [](const nlohmann::json& value) {
        return storage::NormalizeIndexPath(value.get<std::string>());
    };
    bool ok = true;

    // A request as it was before paging: every field it used to answer with, and the new three.
    const auto plain = host.Query(controller, {{"requestId", "r-1"}});
    ok &=
        Expect(plain.value("requestId", "") == "r-1" && plain.value("scope", "") == "all" &&
                   plain.value("folderPath", "x").empty() && plain.value("status", "x").empty() &&
                   !plain.value("duplicatesOnly", true) && plain.contains("tagCounts") && plain["tagCounts"].is_array(),
               "the reply lost a field it used to carry");
    ok &= Expect(plain.value("total", -1) == 5 && plain.value("offset", -1) == 0 && !plain.value("hasMore", true),
                 "the reply's total, offset and hasMore are wrong");
    ok &= Expect(FilePaths(plain) == Paths{path("Alpha.wav"), path("Bravo.wav"), path("Charlie.wav"), path("Delta.wav"),
                                           path("Echo.wav")},
                 "a plain request should list each entry once, by name");

    if (plain.contains("files") && plain["files"].size() == 5)
    {
        const auto& file = plain["files"][1];
        ok &= Expect(file.value("name", "") == "Bravo.wav" && file.value("resourceType", "") == "ir" &&
                         file.value("indexEntryId", "") == bravo->id &&
                         file.value("contentHash", "") == bravo->contentHash &&
                         file.value("indexStatus", "") == "present" && file.value("duplicateCount", 0) == 2 &&
                         file.contains("sizeBytes") && file.contains("mtimeNs") && file.contains("metadata") &&
                         file.contains("displayName") && !file.value("metadataPending", true) &&
                         !file.value("alreadyInLibrary", true) && file.contains("otherLocations") &&
                         file["otherLocations"].size() == 1 &&
                         normalized(file["otherLocations"][0]) == path("Copies/Bravo again.wav"),
                     "a file row lost a field it used to carry");
        ok &= Expect(!plain["files"][0].contains("duplicateCount") && !plain["files"][0].contains("otherLocations"),
                     "a file with one location should not list others");
    }

    // Pages: the total is of every match, and the pages do not overlap.
    Paths paged;

    for (int offset = 0; offset < 6; offset += 2)
    {
        const auto page = host.Query(controller, {{"limit", 2}, {"offset", offset}});
        ok &= Expect(page.value("total", -1) == 5 && page.value("offset", -1) == offset &&
                         page.value("hasMore", offset >= 4) == (offset < 4),
                     "page at offset " + std::to_string(offset) + " describes itself wrongly");
        const auto pagePaths = FilePaths(page);
        paged.insert(paged.end(), pagePaths.begin(), pagePaths.end());
    }

    ok &= Expect(paged == FilePaths(plain), "the pages do not add up to the whole list");

    // Sorts: largest first by default, and the other way when asked.
    const auto bySize = host.Query(controller, {{"sort", "size"}, {"limit", 2}});
    ok &= Expect(FilePaths(bySize) == Paths{path("Bravo.wav"), path("Delta.wav")} && bySize.value("total", -1) == 5 &&
                     bySize.value("hasMore", false),
                 "sort: size should start with the largest files");
    const auto smallest = host.Query(controller, {{"sort", "size"}, {"sortDescending", false}, {"limit", 1}});
    ok &= Expect(FilePaths(smallest) == Paths{path("Alpha.wav")}, "sort: size ascending is wrong");
    const auto byNameDown = host.Query(controller, {{"sort", "name"}, {"sortDescending", true}, {"limit", 1}});
    ok &= Expect(FilePaths(byNameDown) == Paths{path("Echo.wav")}, "sort: name descending is wrong");
    const auto byModified = host.Query(controller, {{"sort", "modified"}});
    ok &= Expect(byModified.value("total", -1) == 5 && FilePaths(byModified).size() == 5, "sort: modified lost rows");

    for (std::size_t i = 1; i < FilePaths(byModified).size(); ++i)
    {
        ok &= Expect(byModified["files"][i - 1].value("mtimeNs", std::int64_t{0}) >=
                         byModified["files"][i].value("mtimeNs", std::int64_t{0}),
                     "sort: modified should be newest first");
    }

    // The copies of one file: a row for each place it is.
    const auto copies = host.Query(controller, {{"contentHash", bravo->contentHash}});
    ok &= Expect(copies.value("total", -1) == 2 &&
                     FilePaths(copies) == Paths{path("Bravo.wav"), path("Copies/Bravo again.wav")},
                 "contentHash should list both copies");

    if (FilePaths(copies).size() == 2)
    {
        const auto& second = copies["files"][1];
        ok &= Expect(second.value("name", "") == "Bravo again.wav" && second.value("indexStatus", "") == "present" &&
                         second.contains("sizeBytes") && second.contains("otherLocations") &&
                         normalized(second["otherLocations"][0]) == path("Bravo.wav"),
                     "the second copy's row is not about the second copy");
    }

    // Charlie goes into the library, by path. Bravo's copy goes in too, so Bravo.wav itself is
    // in the library only through its content.
    const auto addToLibrary = [&](const std::string& relative, const std::string& name) {
        const auto imported = host.Ask(controller,
                                       {{"type", "saveLocalLibraryResource"},
                                        {"resourceType", "ir"},
                                        {"name", name},
                                        {"filePath", rawPath(relative)}},
                                       "resourceImported");
        return imported.value("id", std::string());
    };
    const std::string charlieId = addToLibrary("Charlie.wav", "Charlie");
    const std::string bravoId = addToLibrary("Copies/Bravo again.wav", "Bravo again");

    if (!Expect(!charlieId.empty() && !bravoId.empty(), "adding the files to the library failed"))
    {
        return false;
    }

    const auto inLibrary = host.Query(controller, {{"library", "in"}});
    ok &= Expect(inLibrary.value("total", -1) == 2 &&
                     FilePaths(inLibrary) == Paths{path("Bravo.wav"), path("Charlie.wav")},
                 "library: in should list the two files in the library");

    if (FilePaths(inLibrary).size() == 2)
    {
        const auto& byContent = inLibrary["files"][0];
        const auto& byPath = inLibrary["files"][1];
        ok &= Expect(byContent.value("alreadyInLibrary", false) && byContent.value("libraryId", "") == bravoId &&
                         byContent.value("libraryCrossRef", false),
                     "a file in the library by its content should say so");
        ok &= Expect(byPath.value("alreadyInLibrary", false) && byPath.value("libraryId", "") == charlieId &&
                         !byPath.contains("libraryCrossRef"),
                     "a file in the library by its path should say so");
    }

    const auto notInLibrary = host.Query(controller, {{"library", "notIn"}, {"sort", "size"}, {"limit", 2}});
    ok &= Expect(notInLibrary.value("total", -1) == 3 && notInLibrary.value("hasMore", false) &&
                     FilePaths(notInLibrary) == Paths{path("Delta.wav"), path("Echo.wav")},
                 "library: notIn by size should be the largest files outside the library");

    // Starring the library entry makes its file a favourite.
    ok &= Expect(host.Query(controller, {{"favorites", true}}).value("total", -1) == 0, "nothing is starred yet");
    controller.HandleUIMessage(
        nlohmann::json{{"type", "setResourceFavorite"}, {"resourceId", charlieId}, {"favorite", true}}.dump());
    const auto favorites = host.Query(controller, {{"favorites", true}});
    ok &= Expect(favorites.value("total", -1) == 1 && FilePaths(favorites) == Paths{path("Charlie.wav")},
                 "favorites should list the starred file");
    ok &= Expect(host.Query(controller, {{"favorites", true}, {"library", "notIn"}}).value("total", -1) == 0,
                 "no non-library favourite yet");

    // Starring an unimported folder entry by its indexEntryId (`idx:<contentHash>`) makes it
    // appear under favorites + notIn (top-level All + ★) without importing it into the library.
    std::string deltaIndexId;
    const auto deltaQuery = host.Query(controller, {{"query", "DELTA"}});

    if (deltaQuery.contains("files") && deltaQuery["files"].is_array() && !deltaQuery["files"].empty())
    {
        deltaIndexId = deltaQuery["files"][0].value("indexEntryId", std::string());
    }

    ok &= Expect(!deltaIndexId.empty(), "Delta should have an indexEntryId");
    controller.HandleUIMessage(
        nlohmann::json{{"type", "setResourceFavorite"}, {"resourceId", deltaIndexId}, {"favorite", true}}.dump());
    const auto notInFavs = host.Query(controller, {{"favorites", true}, {"library", "notIn"}});
    ok &= Expect(notInFavs.value("total", -1) == 1 && FilePaths(notInFavs) == Paths{path("Delta.wav")},
                 "favorites + notIn should list folder-only favourites");
    const auto allFavs = host.Query(controller, {{"favorites", true}});
    ok &= Expect(allFavs.value("total", -1) == 2 && FilePaths(allFavs) == Paths{path("Charlie.wav"), path("Delta.wav")},
                 "favorites across all indexed folders should list both library and folder-only favourites");

    // Importing a folder-favourited file migrates its idx:<hash> favourite to the new library id.
    const std::string deltaLibId = addToLibrary("Delta.wav", "Delta");
    ok &= Expect(!deltaLibId.empty(), "importing Delta failed");
    const auto afterImportNotInFavs = host.Query(controller, {{"favorites", true}, {"library", "notIn"}});
    ok &= Expect(afterImportNotInFavs.value("total", -1) == 0,
                 "once imported, Delta should no longer be returned under notIn");
    const auto afterImportInFavs = host.Query(controller, {{"favorites", true}, {"library", "in"}});
    ok &= Expect(afterImportInFavs.value("total", -1) == 2 &&
                     FilePaths(afterImportInFavs) == Paths{path("Charlie.wav"), path("Delta.wav")},
                 "migrated favourite should remain starred in the library");
    // Unstar Delta so later checks see the original fixture state.
    controller.HandleUIMessage(
        nlohmann::json{{"type", "setResourceFavorite"}, {"resourceId", deltaLibId}, {"favorite", false}}.dump());

    // The folder, a text search and the copies filter still narrow the list, and are counted.
    const auto inFolder = host.Query(controller, {{"scope", "subfolders"}, {"folderPath", rawPath("Copies")}});
    ok &=
        Expect(inFolder.value("total", -1) == 1 && FilePaths(inFolder) == Paths{path("Copies/Bravo again.wav")} &&
                   inFolder.value("scope", "") == "subfolders" && inFolder.value("folderPath", "") == rawPath("Copies"),
               "a folder query should be about the copy in that folder");
    const auto byText = host.Query(controller, {{"query", "DELTA"}});
    ok &= Expect(byText.value("total", -1) == 1 && FilePaths(byText) == Paths{path("Delta.wav")},
                 "a text query should find Delta");
    const auto duplicates = host.Query(controller, {{"duplicatesOnly", true}});
    ok &= Expect(duplicates.value("total", -1) == 1 && duplicates.value("duplicatesOnly", false) &&
                     FilePaths(duplicates) == Paths{path("Bravo.wav")},
                 "duplicatesOnly should find Bravo once");

    return ok;
}

bool TestRemovedFolderPruneAndAutoHeal()
{
    TempDir tmp;
    test::SetSettingsEnvRoot(tmp.path / "settings");

    const fs::path rootA = tmp.path / "tests", rootB = tmp.path / "othertests";
    const fs::path irA = rootA / "test.wav", irB = rootB / "test.wav";
    test::WriteSmallWav(irA, 412, 16);
    fs::create_directories(rootB);
    fs::copy_file(irA, irB);
    test::WriteSmallWav(rootB / "only_b.wav", 789, 12);

    const std::string normA = storage::NormalizeIndexPath(irA), normB = storage::NormalizeIndexPath(irB);
    RecordingHost host(tmp.path / "userdata", true);
    PluginController controller(host);
    controller.Initialize();
    controller.OnWebContentLoaded();

    const auto rootJson = [](const char* id, const fs::path& p) {
        return nlohmann::json{{"id", id}, {"label", id}, {"path", util::PathToUtf8(p)}};
    };
    const auto setRoots = [&](nlohmann::json roots) {
        (void)host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "setSetting"}, {"key", "resources.folderBrowser.roots"}, {"value", roots}}.dump());
        return host.WaitForScanIdle();
    };

    bool ok = Expect(setRoots({rootJson("root-a", rootA), rootJson("root-b", rootB)}), "Initial scan timed out");
    const auto beforeQuery = host.Query(controller, {{"requestId", "before"}});
    ok &= Expect(beforeQuery.value("total", -1) == 2 && beforeQuery["files"].size() == 2,
                 "Expected 2 indexed entries across both roots before removal");

    const auto imported = host.Ask(controller,
                                   {{"type", "saveLocalLibraryResource"},
                                    {"resourceType", "ir"},
                                    {"name", "Test IR"},
                                    {"filePath", util::PathToUtf8(irB)}},
                                   "resourceImported");
    const std::string libId = imported.value("id", std::string());
    ok &= Expect(!libId.empty(), "saveLocalLibraryResource for dirB/test.wav failed");

    const auto settingsDir = FileSystem().ResolveSettingsDirectory();
    {
        storage::JsonStore store;
        std::string err;
        ok &= Expect(store.Open(settingsDir / "soundshed.db", err), "Open test store failed: " + err);
        Preset p;
        p.id = "heal-preset-1";
        p.name = "Heal Test Preset";
        p.graph.nodes.push_back(
            GraphNode{"cab-1", EffectGuids::kCabIr, "cab", "", true, {}, {}, {ResourceRef{"ir", {}, irB}}});
        ok &= Expect(PresetStorage::SaveToStore(store, p), "Save test preset failed");
        const nlohmann::json effectPresets = {
            {"byEffectType",
             {{EffectGuids::kCabIr,
               {{{"id", "efp-heal-1"},
                 {"name", "Heal Cab"},
                 {"parameters", nlohmann::json::object()},
                 {"resources", {{{"resourceType", "ir"}, {"filePath", util::PathToUtf8(irB)}}}}}}}}}};
        ok &= Expect(store.Put(storage::ItemType::kDocument, "effect-presets", effectPresets),
                     "Save effect preset failed");
        store.Close();
    }

    controller.HandleUIMessage(nlohmann::json{{"type", "loadPreset"}, {"presetId", "heal-preset-1"}}.dump());
    host.Pump();

    // Remove root-b (even while irB stays on disk): rescan prunes root-b and heals all references to irA.
    ok &= Expect(setRoots(nlohmann::json::array({rootJson("root-a", rootA)})), "Post-removal folder rescan timed out");
    host.Pump();

    const auto afterQuery = host.Query(controller, {{"requestId", "after"}});
    ok &= Expect(afterQuery.value("total", -1) == 1 && afterQuery["files"].size() == 1,
                 "Removed folder entries should be pruned from localIndexResults");

    if (afterQuery.contains("files") && afterQuery["files"].size() == 1)
    {
        const auto& row = afterQuery["files"][0];
        ok &= Expect(storage::NormalizeIndexPath(row.value("path", "")) == normA && !row.contains("duplicateCount") &&
                         !row.contains("otherLocations"),
                     "Remaining entry should point only to root-a/test.wav with no stale alternative paths");
    }

    const auto stateMsg = nlohmann::json::parse(host.lastState, nullptr, false);
    const auto& pj = stateMsg.value("preset", nlohmann::json::object());
    const auto& gj = (pj.contains("scenes") && pj["scenes"].is_array() && !pj["scenes"].empty())
                         ? pj["scenes"][0].value("graph", nlohmann::json::object())
                         : pj.value("graph", nlohmann::json::object());
    std::string activePath;

    for (const auto& node : gj.value("nodes", nlohmann::json::array()))
    {
        if (node.value("id", "") == "cab-1" && node.contains("resources") && !node["resources"].empty())
        {
            activePath = node["resources"][0].value("filePath", "");
        }
    }

    ok &= Expect(storage::NormalizeIndexPath(activePath) == normA,
                 "Active preset should auto-heal to root-a/test.wav, got: " + activePath);

    storage::JsonStore store;
    std::string err;
    ok &= Expect(store.Open(settingsDir / "soundshed.db", err), "Reopen test store failed: " + err);
    ResourceLibrary reloadedLib;
    reloadedLib.LoadFromStore(store, settingsDir / "resources");
    const auto healedLib = reloadedLib.LookupResource("ir", libId);
    ok &= Expect(healedLib.has_value() && storage::NormalizeIndexPath(healedLib->filePath) == normA,
                 "Library resource should auto-heal to root-a/test.wav");
    const auto healedPreset = PresetStorage::LoadFromStore(store, "heal-preset-1");
    ok &= Expect(healedPreset.has_value() && !healedPreset->graph.nodes.empty() &&
                     !healedPreset->graph.nodes[0].resources.empty() &&
                     storage::NormalizeIndexPath(healedPreset->graph.nodes[0].resources[0].filePath) == normA,
                 "Stored preset should auto-heal to root-a/test.wav");
    const auto effectDoc = store.Get(storage::ItemType::kDocument, "effect-presets");
    const std::string healedEffectPath =
        (effectDoc && effectDoc->contains("byEffectType") && (*effectDoc)["byEffectType"].contains(EffectGuids::kCabIr))
            ? (*effectDoc)["byEffectType"][EffectGuids::kCabIr][0]["resources"][0].value("filePath", "")
            : std::string();
    ok &= Expect(storage::NormalizeIndexPath(healedEffectPath) == normA &&
                     storage::NormalizeIndexPath(healedEffectPath) != normB,
                 "Effect preset should auto-heal to root-a/test.wav, got: " + healedEffectPath);
    store.Close();
    return ok;
}

// ── Timing against a real index ─────────────────────────────────────────────

/// The middle and the fastest of a bench's runs. The fastest is the one a busy machine disturbs
/// least, so it is the number to compare between two builds.
struct Timing
{
    double median = 0.0;
    double best = 0.0;
};

std::ostream& operator<<(std::ostream& out, const Timing& timing)
{
    return out << timing.median << " ms (best " << timing.best << ")";
}

Timing Summarise(std::vector<double> ms)
{
    std::sort(ms.begin(), ms.end());
    return {ms[ms.size() / 2], ms.front()};
}

/// What a bench searches for. The defaults are words most model collections contain; `--word`,
/// `--phrase` and `--folder` name ones that suit the index being timed.
struct BenchOptions
{
    fs::path idsDir;
    std::string word = "crunch";
    std::string phrase = "clean boost";
    std::string folder;
};

/// `--bench-query <local-index.db> [--ids <dir>] [--word <w>] [--phrase <two words>]
/// [--folder <path>]`: times the searches the folder views make against a copy of a real index,
/// and writes each result's ids to the `--ids` folder so two builds can be compared. Run it on a
/// copy: opening an index can create its tables and its WAL.
int RunQueryBench(const fs::path& dbPath, const BenchOptions& options)
{
    const fs::path& outDir = options.idsDir;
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

/// `--bench-message <local-index.db> [--word <w>]`: times whole "queryLocalIndex" requests, as
/// the UI waits for them, against a copy of that index placed in a scratch settings folder. The
/// scratch library is empty, so every file is "not in the library".
int RunMessageBench(const fs::path& dbPath, const BenchOptions& options)
{
    TempDir tmp;
    const fs::path settingsSandbox = tmp.path / "settings";
    fs::create_directories(settingsSandbox);
    test::SetSettingsEnvRoot(settingsSandbox);
    FileSystem fsHelper;
    std::error_code ec;
    fs::create_directories(fsHelper.ResolveSettingsDirectory(), ec);
    fs::copy_file(dbPath, fsHelper.ResolveSettingsDirectory() / "local-index.db", ec);

    if (ec)
    {
        std::cerr << "Could not copy the index: " << ec.message() << "\n";
        return 1;
    }

    RecordingHost host(tmp.path / "userdata");
    PluginController controller(host);
    controller.Initialize();

    const std::vector<std::pair<std::string, nlohmann::json>> requests = {
        {"first page", {{"limit", 200}}},
        {"page at 20000", {{"limit", 200}, {"offset", 20000}}},
        {"copies only", {{"limit", 200}, {"duplicatesOnly", true}}},
        {"text", {{"limit", 200}, {"query", options.word}}},
        {"not in library, by size", {{"limit", 200}, {"library", "notIn"}, {"sort", "size"}}},
        {"not in library, by size, at 15000",
         {{"limit", 200}, {"library", "notIn"}, {"sort", "size"}, {"offset", 15000}}},
        {"as before paging (limit 500)", {{"limit", 500}}},
    };

    for (const auto& [name, request] : requests)
    {
        std::vector<double> ms;
        nlohmann::json reply;

        for (int i = 0; i < 15; ++i)
        {
            const auto t0 = std::chrono::steady_clock::now();
            reply = host.Query(controller, request);
            ms.push_back(std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t0).count());
        }

        std::cout << name << ": " << Summarise(std::move(ms)) << ", " << FilePaths(reply).size() << " of "
                  << reply.value("total", -1) << " files\n"
                  << std::flush;
    }

    return 0;
}
} // namespace

int main(int argc, char** argv)
{
    if (argc >= 3 && std::string(argv[1]).starts_with("--bench-"))
    {
        BenchOptions options;

        for (int i = 3; i + 1 < argc; i += 2)
        {
            const std::string name = argv[i];
            const std::string value = argv[i + 1];

            if (name == "--ids")
            {
                options.idsDir = fs::path(value);
            }
            else if (name == "--word")
            {
                options.word = value;
            }
            else if (name == "--phrase")
            {
                options.phrase = value;
            }
            else if (name == "--folder")
            {
                options.folder = value;
            }
        }

        return std::string(argv[1]) == "--bench-message" ? RunMessageBench(fs::path(argv[2]), options)
                                                         : RunQueryBench(fs::path(argv[2]), options);
    }

    std::cout << "TestQueryLocalIndexMessage...\n" << std::flush;
    int failures = TestQueryLocalIndexMessage() ? 0 : 1;
    std::cout << "TestRemovedFolderPruneAndAutoHeal...\n" << std::flush;
    failures += TestRemovedFolderPruneAndAutoHeal() ? 0 : 1;

    if (failures == 0)
    {
        std::cout << "LocalIndexQueryMessageTests: ALL PASSED\n" << std::flush;
    }

    return failures;
}
