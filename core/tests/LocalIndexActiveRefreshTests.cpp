/**
 * LocalIndexActiveRefreshTests.cpp — active indexing: the folder indexer's timed passes on their
 * own (what they find, what they leave alone, and that they say nothing while nothing changes),
 * and the setting that turns them on, through the controller.
 */

#include <chrono>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <mutex>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "LocalIndexTestSupport.h"
#include "MessageThreadTestHost.h"
#include "PluginController.h"
#include "controller/LocalFolderIndexer.h"
#include "storage/LocalResourceIndex.h"
#include "util/PathEncoding.h"

namespace fs = std::filesystem;
using namespace guitarfx;
using test::Expect;
using test::WriteSmallWav;
using TempDir = test::IndexTempDir;

namespace
{
/// Polls `done` until it holds; false if it has not by `limit`.
bool WaitFor(const std::function<bool()>& done, std::chrono::milliseconds limit = std::chrono::seconds(10))
{
    const auto until = std::chrono::steady_clock::now() + limit;

    while (!done())
    {
        if (std::chrono::steady_clock::now() > until)
        {
            return false;
        }

        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }

    return true;
}

/// The indexer alone: its timed passes find a new, a removed and a held-open file without being
/// asked, say nothing while nothing changes, and stop while paused or switched off.
bool TestActiveRefresh()
{
    TempDir tmp;
    const fs::path rootDir = tmp.path / "watched";
    const fs::path first = rootDir / "First.wav";
    WriteSmallWav(first, 101);

    storage::LocalResourceIndex index;
    std::string err;

    if (!Expect(index.Open(tmp.path / "local-index.db", err), "Open failed: " + err))
    {
        return false;
    }

    std::mutex emittedMutex;
    std::vector<nlohmann::json> emitted;
    LocalFolderIndexer indexer(
        [&](const std::string& raw) {
            std::lock_guard<std::mutex> lock(emittedMutex);
            emitted.push_back(nlohmann::json::parse(raw));
        },
        index, true);
    const std::vector<IndexedFolderRoot> roots = {{"root-1", rootDir}};
    indexer.IndexRootsSynchronously(roots);

    // What a pass compares against, in one read.
    const auto known = index.GetLocationFastChecksForRoot("root-1");
    const auto knownFirst = known.find(storage::NormalizeIndexPath(first));

    if (!Expect(known.size() == 1 && knownFirst != known.end() && knownFirst->second.status == "present" &&
                    knownFirst->second.rootId == "root-1" && knownFirst->second.sizeBytes > 0,
                "GetLocationFastChecksForRoot should return the root's one present location"))
    {
        return false;
    }

    // The scan takes a file's time from the directory listing. It has to be the time a stat of
    // the file gives, or every file an older build indexed would be read again.
    for (const auto& entry : fs::directory_iterator(rootDir))
    {
        if (!Expect(entry.last_write_time() == fs::last_write_time(entry.path()),
                    "A directory entry's modification time should match the file's own"))
        {
            return false;
        }
    }

    const auto presentCount = [&index] { return index.GetStats().presentLocations; };
    const auto emittedCount = [&] {
        std::lock_guard<std::mutex> lock(emittedMutex);
        return emitted.size();
    };
    const auto settle = [] { std::this_thread::sleep_for(std::chrono::milliseconds(150)); };

    indexer.SetActiveRefreshTimingForTesting(std::chrono::milliseconds(10), std::chrono::milliseconds(5));
    indexer.SetActiveRefresh(true, roots);
    settle();

    if (!Expect(emittedCount() == 0, "Timed passes over an unchanged folder must send nothing"))
    {
        return false;
    }

    // A new file, in a new subfolder.
    WriteSmallWav(rootDir / "sub" / "Second.wav", 202);

    if (!Expect(WaitFor([&] { return presentCount() == 2; }), "A timed pass should index a new file"))
    {
        return false;
    }

    // That pass reports like a requested scan: running, then finished, which is what makes
    // an open list refresh.
    const auto reportedRunThenDone = [&] {
        std::lock_guard<std::mutex> lock(emittedMutex);
        bool sawRunning = false;

        for (const auto& msg : emitted)
        {
            sawRunning = sawRunning || msg.value("running", false);
        }

        return sawRunning && !emitted.empty() && !emitted.back().value("running", true);
    };

    if (!Expect(WaitFor(reportedRunThenDone), "A timed pass that found a change should report running, then done"))
    {
        return false;
    }

    // A removed file.
    fs::remove(first);

    if (!Expect(WaitFor([&] { return index.GetStats().missingLocations == 1 && presentCount() == 1; }),
                "A timed pass should mark a removed file missing"))
    {
        return false;
    }

#ifdef _WIN32
    // A file another program still has open for writing is left until it is closed.
    {
        // Written and opened with the passes held, so none sees it between the two.
        const fs::path heldPath = rootDir / "Held.wav";
        indexer.SetActiveRefreshPaused(true);
        settle();
        WriteSmallWav(heldPath, 303);
        std::ofstream held(heldPath, std::ios::binary | std::ios::app);
        indexer.SetActiveRefreshPaused(false);
        settle();

        if (!Expect(presentCount() == 1, "A file still open for writing must not be indexed yet"))
        {
            return false;
        }

        held.close();

        if (!Expect(WaitFor([&] { return presentCount() == 2; }), "The file should be indexed once it is closed"))
        {
            return false;
        }
    }
#else
    WriteSmallWav(rootDir / "Held.wav", 303);

    if (!Expect(WaitFor([&] { return presentCount() == 2; }), "A timed pass should index another new file"))
    {
        return false;
    }

#endif

    // Paused (the editor hidden): nothing is looked at until it is let go.
    indexer.SetActiveRefreshPaused(true);
    settle();
    WriteSmallWav(rootDir / "WhilePaused.wav", 404);
    settle();

    if (!Expect(presentCount() == 2, "A paused indexer must not run timed passes"))
    {
        return false;
    }

    indexer.SetActiveRefreshPaused(false);

    if (!Expect(WaitFor([&] { return presentCount() == 3; }), "Timed passes should resume when un-paused"))
    {
        return false;
    }

    // Switched off.
    indexer.SetActiveRefresh(false, {});
    settle();
    WriteSmallWav(rootDir / "WhileOff.wav", 505);
    settle();

    if (!Expect(presentCount() == 3, "No timed passes once active indexing is off"))
    {
        return false;
    }

    indexer.Shutdown();
    return true;
}

/// A standalone host that keeps what the engine sends, with the main thread pumped by the test.
class RecordingHost final : public test::PumpedTestHost
{
  public:
    explicit RecordingHost(const fs::path& root) : PumpedTestHost(root, std::this_thread::get_id(), 48000.0, 512)
    {
    }

    bool IsStandalone() const override
    {
        return true;
    }

    void SendMessageToUI(const std::string& message) override
    {
        std::lock_guard<std::mutex> lock(mMutex);
        mMessages.push_back(message);
    }

    std::vector<nlohmann::json> TakeMessages()
    {
        std::vector<std::string> raw;
        {
            std::lock_guard<std::mutex> lock(mMutex);
            raw.swap(mMessages);
        }

        std::vector<nlohmann::json> out;

        for (const auto& message : raw)
        {
            auto parsed = nlohmann::json::parse(message, nullptr, false);

            if (parsed.is_object())
            {
                out.push_back(std::move(parsed));
            }
        }

        return out;
    }

    /// True once a scan has reported running and then finished.
    bool WaitForScanIdle()
    {
        bool sawRunning = false;

        return WaitFor([&] {
            Pump();

            for (const auto& message : TakeMessages())
            {
                if (message.value("type", "") != "localIndexStatus")
                {
                    continue;
                }

                if (message.value("running", false))
                {
                    sawRunning = true;
                }
                else if (sawRunning)
                {
                    Pump();
                    return true;
                }
            }

            return false;
        });
    }

    /// How many indexed files have `status`, as the UI would ask.
    int CountWithStatus(PluginController& controller, const char* status)
    {
        (void)TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "queryLocalIndex"}, {"requestId", "count"}, {"status", status}}.dump());
        Pump();
        int total = -1;

        for (const auto& message : TakeMessages())
        {
            if (message.value("type", "") == "localIndexResults")
            {
                total = message.value("total", -1);
            }
        }

        return total;
    }

  private:
    std::mutex mMutex;
    std::vector<std::string> mMessages;
};

/// The setting through the controller: off, a file removed on disk stays in the index as it was;
/// turned on, the indexer's first timed pass runs at once and reports like a scan.
bool TestActiveIndexingSetting()
{
    TempDir tmp;
    test::SetSettingsEnvRoot(tmp.path / "settings");

    const fs::path root = tmp.path / "watched";
    const fs::path removed = root / "removed.wav";
    WriteSmallWav(root / "kept.wav", 412, 16);
    WriteSmallWav(removed, 789, 12);

    RecordingHost host(tmp.path / "userdata");
    PluginController controller(host);
    controller.Initialize();
    controller.OnWebContentLoaded();

    const auto set = [&](const char* key, nlohmann::json value) {
        (void)host.TakeMessages();
        controller.HandleUIMessage(nlohmann::json{{"type", "setSetting"}, {"key", key}, {"value", value}}.dump());
    };

    set("resources.folderBrowser.roots",
        nlohmann::json::array({{{"id", "root-w"}, {"label", "watched"}, {"path", util::PathToUtf8(root)}}}));
    bool ok = Expect(host.WaitForScanIdle(), "Initial scan timed out");
    ok &= Expect(host.CountWithStatus(controller, "present") == 2,
                 "Expected both files indexed by the scan the folder list starts");

    fs::remove(removed);
    std::this_thread::sleep_for(std::chrono::milliseconds(200));
    host.Pump();
    ok &= Expect(host.CountWithStatus(controller, "missing") == 0,
                 "With active indexing off, nothing looks at the folder again");

    set("resources.folderBrowser.activeIndexing", true);
    ok &= Expect(host.WaitForScanIdle(), "Turning active indexing on should run a pass that reports its change");
    ok &= Expect(host.CountWithStatus(controller, "missing") == 1,
                 "The timed pass should have marked the removed file missing");
    return ok;
}
} // namespace

int main()
{
    std::cout << "TestActiveRefresh...\n" << std::flush;
    int failures = TestActiveRefresh() ? 0 : 1;
    std::cout << "TestActiveIndexingSetting...\n" << std::flush;
    failures += TestActiveIndexingSetting() ? 0 : 1;

    if (failures == 0)
    {
        std::cout << "LocalIndexActiveRefreshTests: ALL PASSED\n" << std::flush;
    }

    return failures;
}
