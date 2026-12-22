#pragma once

/**
 * LocalFolderIndexer.h — lightweight, removable-drive-tolerant background indexer
 * for Local Folders, backed by `storage::LocalResourceIndex` (`local-index.db`).
 *
 * Runs on a single low-priority background thread:
 *  - Skips unchanged files via stat-only `(sizeBytes, mtimeNs)` fast-check.
 *  - Only opens/parses/hashes new or modified files, yielding briefly between files
 *    so audio and UI threads are never starved.
 *  - If a configured root directory is unreachable (unplugged removable drive / NAS),
 *    marks its locations `offline` rather than `missing` and never deletes entries.
 *
 * Active indexing (`SetActiveRefresh`, the `resources.folderBrowser.activeIndexing` setting) has
 * the same thread look again every few seconds without being asked. A timed pass is built to
 * cost nothing when nothing changed: one statement per root for what the index holds, sizes and
 * times from the directory listing, no writes and no messages. The first change it finds turns it
 * into an ordinary scan as far as the UI can tell ("running", then the totals), which is what
 * makes an open list refresh. It waits while the editor is hidden, backs off after a slow pass,
 * and leaves a file alone until it has looked the same twice, so one still being copied in is not
 * indexed half-written.
 */

#include "storage/LocalResourceIndex.h"
#include "util/InterruptibleIo.h"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <filesystem>
#include <functional>
#include <mutex>
#include <nlohmann/json.hpp>
#include <string>
#include <thread>
#include <unordered_map>
#include <unordered_set>
#include <vector>

namespace guitarfx
{
class MessageHandlerRegistry;

struct IndexedFolderRoot
{
    std::string id;
    std::filesystem::path path;
};

class LocalFolderIndexer
{
  public:
    using SendMessageFn = std::function<void(const std::string&)>;
    using GetRootsFn = std::function<std::vector<IndexedFolderRoot>()>;
    using OnScanCompleteFn = std::function<void(const storage::LocalIndexPruneResult&)>;
    using EmitFullStatusFn = std::function<void()>;

    /// `allowBackgroundMaintenance` should be true only in Standalone so multiple DAW
    /// plugin instances never contend over background filesystem scans.
    LocalFolderIndexer(SendMessageFn sendMessage, storage::LocalResourceIndex& index,
                       bool allowBackgroundMaintenance = true, GetRootsFn getDefaultRoots = {},
                       OnScanCompleteFn onScanComplete = {}, EmitFullStatusFn emitFullStatus = {});
    ~LocalFolderIndexer();

    /// Parses the `resources.folderBrowser.roots` setting array into `IndexedFolderRoot`s.
    static std::vector<IndexedFolderRoot> ParseRootsFromSetting(const nlohmann::json& settingValue);

    LocalFolderIndexer(const LocalFolderIndexer&) = delete;
    LocalFolderIndexer& operator=(const LocalFolderIndexer&) = delete;

    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

    /// Queues a background incremental index pass over `roots` (superseding any earlier queue).
    void RequestIndexRoots(std::vector<IndexedFolderRoot> roots);

    /// Active indexing: while on, the worker looks over `roots` again every few seconds, and at
    /// once when it is turned on. Does nothing where background maintenance is not allowed.
    void SetActiveRefresh(bool enabled, std::vector<IndexedFolderRoot> roots);

    /// Holds the timed passes while nobody can see what they find (the editor is hidden), and
    /// runs one as soon as it is let go.
    void SetActiveRefreshPaused(bool paused);

    /// For tests: the wait between timed passes, and the wait before a second look at a file
    /// that was new or changed.
    void SetActiveRefreshTimingForTesting(std::chrono::milliseconds interval, std::chrono::milliseconds recheck);

    /// Synchronous helper for unit tests: indexes `roots` on the calling thread with no yield delay,
    /// prunes locations outside `roots`, and invokes `onScanComplete` if set.
    storage::LocalIndexPruneResult IndexRootsSynchronously(const std::vector<IndexedFolderRoot>& roots);

    /// Stops the worker thread cleanly (called from PluginController teardown). A folder on a
    /// server that does not answer is given up on at once rather than waited for (Windows only).
    void Shutdown();

    [[nodiscard]] bool IsRunning() const
    {
        return mRunning.load(std::memory_order_relaxed);
    }

    [[nodiscard]] bool IsMaintenanceAllowed() const
    {
        return mAllowBackgroundMaintenance;
    }

  private:
    using Clock = std::chrono::steady_clock;

    /// A new or changed file a timed pass has not indexed yet: its size and modification time
    /// at that look, and how often reading it has failed since.
    struct Unsettled
    {
        std::int64_t sizeBytes = 0;
        std::int64_t mtimeNs = 0;
        int failedReads = 0;
    };

    /// One pass over the roots, and what it has done so far.
    struct ScanPass
    {
        std::uint64_t generation = 0;
        /// On the worker: pause between files and report progress.
        bool background = false;
        /// Active indexing's own pass: silent until it finds a change, and new or changed files
        /// must look the same twice before they are read.
        bool timed = false;
        /// The ids of every root this pass covers. A file under two of them (one saved folder
        /// inside another) stays filed under the first to claim it, where each root's walk would
        /// otherwise take it back from the other and no pass would ever find nothing to do.
        std::unordered_set<std::string> rootIds;
        std::int64_t scanned = 0;
        std::int64_t hashed = 0;
        std::int64_t skipped = 0;
        /// The index was written to.
        bool changed = false;
        /// New or changed files a timed pass left for its next look, by normalised path.
        std::unordered_map<std::string, Unsettled> unsettled;
        /// One of those was seen for the first time, so the next look should come soon.
        bool recheckSoon = false;
    };

    void WorkerLoop();
    void StartWorkerLocked();
    void IndexRoots(const std::vector<IndexedFolderRoot>& roots, ScanPass& pass, bool& cancelled);
    void IndexSingleRoot(const IndexedFolderRoot& root, ScanPass& pass);
    /// The pass has changed the index. A timed pass says so from here on, like any other scan.
    void NoteChanged(ScanPass& pass);
    storage::LocalIndexPruneResult PruneRemovedRoots(const std::vector<IndexedFolderRoot>& roots);
    void EmitStatus(bool running, std::int64_t scanned, std::int64_t hashed, std::int64_t skipped);

    SendMessageFn mSendMessage;
    storage::LocalResourceIndex& mIndex;
    bool mAllowBackgroundMaintenance = true;
    GetRootsFn mGetDefaultRoots;
    OnScanCompleteFn mOnScanComplete;
    EmitFullStatusFn mEmitFullStatus;

    std::mutex mMutex;
    std::condition_variable mCv;
    std::vector<IndexedFolderRoot> mPendingRoots;
    bool mHasPendingRequest = false;
    std::uint64_t mGeneration = 0;
    bool mStop = false;
    bool mWorkerAlive = false;
    std::atomic<bool> mRunning{false};

    // Active indexing (guarded by mMutex).
    bool mActiveRefresh = false;
    bool mActiveRefreshPaused = false;
    std::vector<IndexedFolderRoot> mActiveRoots;
    Clock::time_point mNextRefresh{};
    std::chrono::milliseconds mRefreshInterval{15000};
    std::chrono::milliseconds mRecheckDelay{2000};
    /// What the last timed pass left for a second look. The worker's own.
    std::unordered_map<std::string, Unsettled> mUnsettled;

    /// What the worker does to the folders, as against the index: Shutdown() may break it off.
    util::InterruptibleIo mFolderIo;
    std::thread mWorker;
};
} // namespace guitarfx
