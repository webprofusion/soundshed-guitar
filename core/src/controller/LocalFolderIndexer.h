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
 */

#include "storage/LocalResourceIndex.h"

#include <atomic>
#include <condition_variable>
#include <filesystem>
#include <functional>
#include <mutex>
#include <nlohmann/json.hpp>
#include <string>
#include <thread>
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

    /// Synchronous helper for unit tests: indexes `roots` on the calling thread with no yield delay,
    /// prunes locations outside `roots`, and invokes `onScanComplete` if set.
    storage::LocalIndexPruneResult IndexRootsSynchronously(const std::vector<IndexedFolderRoot>& roots);

    /// Stops the worker thread cleanly (called from PluginController teardown).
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
    void WorkerLoop();
    void IndexSingleRoot(const IndexedFolderRoot& root, std::uint64_t generation, bool yieldBetweenFiles,
                         std::int64_t& scanned, std::int64_t& hashed, std::int64_t& skipped);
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
    std::atomic<bool> mRunning{false};
    std::thread mWorker;
};
} // namespace guitarfx
