#include "controller/LocalFolderIndexer.h"

#include "MessageHandlerRegistry.h"
#include "util/PathEncoding.h"

#ifdef _WIN32
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #include <windows.h>
#endif

#include <algorithm>
#include <chrono>

namespace guitarfx
{
namespace
{
/// The wait after a timed pass is this many times as long as the pass took, when that is longer
/// than the usual interval: a slow drive is looked at less often, and never more than this cap.
constexpr int kRefreshBackoffFactor = 20;
constexpr std::chrono::minutes kRefreshBackoffCap{10};

void LowerCurrentThreadPriority()
{
#ifdef _WIN32
    ::SetThreadPriority(::GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
#endif
}
} // namespace

LocalFolderIndexer::LocalFolderIndexer(SendMessageFn sendMessage, storage::LocalResourceIndex& index,
                                       bool allowBackgroundMaintenance, GetRootsFn getDefaultRoots,
                                       OnScanCompleteFn onScanComplete, EmitFullStatusFn emitFullStatus)
    : mSendMessage(std::move(sendMessage)), mIndex(index), mAllowBackgroundMaintenance(allowBackgroundMaintenance),
      mGetDefaultRoots(std::move(getDefaultRoots)), mOnScanComplete(std::move(onScanComplete)),
      mEmitFullStatus(std::move(emitFullStatus))
{
}

std::vector<IndexedFolderRoot> LocalFolderIndexer::ParseRootsFromSetting(const nlohmann::json& settingValue)
{
    std::vector<IndexedFolderRoot> roots;

    if (!settingValue.is_array())
    {
        return roots;
    }

    for (const auto& entry : settingValue)
    {
        if (entry.is_string())
        {
            const std::string p = entry.get<std::string>();

            if (!p.empty())
            {
                roots.push_back({storage::NormalizeIndexPath(p), util::PathFromUtf8(p)});
            }

            continue;
        }

        if (!entry.is_object())
        {
            continue;
        }

        const std::string path = entry.value("path", std::string());

        if (path.empty())
        {
            continue;
        }

        std::string id = entry.value("id", std::string());

        if (id.empty())
        {
            id = storage::NormalizeIndexPath(path);
        }

        roots.push_back({std::move(id), util::PathFromUtf8(path)});
    }

    return roots;
}

LocalFolderIndexer::~LocalFolderIndexer()
{
    Shutdown();
}

void LocalFolderIndexer::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("reindexLocalFolders", [this](const nlohmann::json& payload) {
        if (!mAllowBackgroundMaintenance)
        {
            EmitStatus(false, 0, 0, 0);
            return;
        }

        std::vector<IndexedFolderRoot> roots;

        if (const auto it = payload.find("roots"); it != payload.end() && it->is_array())
        {
            roots = ParseRootsFromSetting(*it);
        }
        else if (mGetDefaultRoots)
        {
            roots = mGetDefaultRoots();
        }

        RequestIndexRoots(std::move(roots));
    });

    registry.Register("getLocalIndexStatus", [this](const nlohmann::json&) {
        if (mEmitFullStatus)
        {
            mEmitFullStatus();
        }
        else
        {
            EmitStatus(mRunning.load(std::memory_order_relaxed), 0, 0, 0);
        }
    });

    registry.Register("saveLocalIndexExternalMetadata", [this](const nlohmann::json& payload) {
        const std::string contentHash = payload.value("contentHash", std::string());
        const auto metaIt = payload.find("metadata");

        if (!contentHash.empty() && metaIt != payload.end() && metaIt->is_object())
        {
            mIndex.UpdateExternalMetadata(contentHash, *metaIt);
        }
    });

    registry.Register("removeLocalIndexEntry", [this](const nlohmann::json& payload) {
        const std::string entryId = payload.value("entryId", std::string());

        if (!entryId.empty())
        {
            mIndex.RemoveEntry(entryId);

            if (mEmitFullStatus)
            {
                mEmitFullStatus();
            }
            else
            {
                EmitStatus(mRunning.load(std::memory_order_relaxed), 0, 0, 0);
            }
        }
    });
}

void LocalFolderIndexer::RequestIndexRoots(std::vector<IndexedFolderRoot> roots)
{
    if (!mAllowBackgroundMaintenance)
    {
        EmitStatus(false, 0, 0, 0);
        return;
    }

    std::lock_guard<std::mutex> lock(mMutex);

    if (mStop)
    {
        return;
    }

    mPendingRoots = std::move(roots);
    mHasPendingRequest = true;
    ++mGeneration;
    StartWorkerLocked();
    mCv.notify_one();
}

void LocalFolderIndexer::StartWorkerLocked()
{
    if (!mWorker.joinable())
    {
        mWorker = std::thread([this] {
            WorkerLoop();
            const std::lock_guard<std::mutex> lock(mMutex);
            mWorkerAlive = false;
            mCv.notify_all();
        });
        mWorkerAlive = true;
    }
}

void LocalFolderIndexer::SetActiveRefresh(bool enabled, std::vector<IndexedFolderRoot> roots)
{
    if (!mAllowBackgroundMaintenance)
    {
        return;
    }

    std::lock_guard<std::mutex> lock(mMutex);

    if (mStop)
    {
        return;
    }

    if (enabled && !mActiveRefresh)
    {
        mNextRefresh = Clock::now();
    }

    mActiveRefresh = enabled;
    mActiveRoots = enabled ? std::move(roots) : std::vector<IndexedFolderRoot>();

    if (enabled && !mActiveRoots.empty())
    {
        StartWorkerLocked();
    }

    mCv.notify_one();
}

void LocalFolderIndexer::SetActiveRefreshPaused(bool paused)
{
    std::lock_guard<std::mutex> lock(mMutex);

    if (mActiveRefreshPaused != paused)
    {
        // Let go after the next pass fell due, that pass runs now.
        mActiveRefreshPaused = paused;
        mCv.notify_one();
    }
}

void LocalFolderIndexer::SetActiveRefreshTimingForTesting(std::chrono::milliseconds interval,
                                                          std::chrono::milliseconds recheck)
{
    std::lock_guard<std::mutex> lock(mMutex);
    mRefreshInterval = interval;
    mRecheckDelay = recheck;
    mNextRefresh = Clock::now();
    mCv.notify_one();
}

void LocalFolderIndexer::Shutdown()
{
    {
        std::unique_lock<std::mutex> lock(mMutex);
        mStop = true;
        ++mGeneration;
        mPendingRoots.clear();
        mHasPendingRequest = false;
        mCv.notify_all();
        mFolderIo.InterruptUntil(lock, mCv, [this] { return !mWorkerAlive; });
    }

    if (mWorker.joinable())
    {
        mWorker.join();
    }
}

storage::LocalIndexPruneResult LocalFolderIndexer::PruneRemovedRoots(const std::vector<IndexedFolderRoot>& roots)
{
    std::unordered_set<std::string> activeRootIds;
    std::vector<std::filesystem::path> activeRootPaths;
    activeRootIds.reserve(roots.size());
    activeRootPaths.reserve(roots.size());

    for (const auto& root : roots)
    {
        if (!root.id.empty())
        {
            activeRootIds.insert(root.id);
        }

        if (!root.path.empty())
        {
            activeRootPaths.push_back(root.path);
        }
    }

    return mIndex.PruneLocationsOutsideRoots(activeRootIds, activeRootPaths);
}

storage::LocalIndexPruneResult LocalFolderIndexer::IndexRootsSynchronously(const std::vector<IndexedFolderRoot>& roots)
{
    if (!mIndex.IsOpen())
    {
        return {};
    }

    ScanPass pass;
    pass.generation = mGeneration;
    bool cancelled = false;
    IndexRoots(roots, pass, cancelled);

    auto pruned = PruneRemovedRoots(roots);

    if (mOnScanComplete)
    {
        mOnScanComplete(pruned);
    }

    return pruned;
}

void LocalFolderIndexer::WorkerLoop()
{
    LowerCurrentThreadPriority();

    while (true)
    {
        std::vector<IndexedFolderRoot> roots;
        ScanPass pass;
        pass.background = true;

        {
            std::unique_lock<std::mutex> lock(mMutex);

            // A requested scan first; failing that, active indexing's next timed pass.
            while (true)
            {
                if (mStop)
                {
                    return;
                }

                if (mHasPendingRequest)
                {
                    roots = std::move(mPendingRoots);
                    mPendingRoots.clear();
                    mHasPendingRequest = false;
                    break;
                }

                if (!mActiveRefresh || mActiveRefreshPaused || mActiveRoots.empty())
                {
                    mCv.wait(lock);
                    continue;
                }

                if (Clock::now() >= mNextRefresh)
                {
                    roots = mActiveRoots;
                    pass.timed = true;
                    break;
                }

                mCv.wait_until(lock, mNextRefresh);
            }

            pass.generation = mGeneration;
        }

        const auto started = Clock::now();
        bool cancelled = !mIndex.IsOpen();

        if (!cancelled && !pass.timed)
        {
            mRunning.store(true, std::memory_order_relaxed);
            EmitStatus(true, 0, 0, 0);
        }

        IndexRoots(roots, pass, cancelled);

        if (!cancelled)
        {
            // A timed pass has the roots the last requested scan pruned to, so it prunes nothing,
            // and it has nothing to tell anyone unless it changed the index.
            if (!pass.timed)
            {
                const auto pruned = PruneRemovedRoots(roots);

                if (mOnScanComplete)
                {
                    mOnScanComplete(pruned);
                }
            }
            else if (pass.changed && mOnScanComplete)
            {
                mOnScanComplete({});
            }
        }

        // A requested scan reads every file it finds, so nothing is left waiting after one.
        mUnsettled = pass.timed && !cancelled ? std::move(pass.unsettled) : decltype(mUnsettled)();

        if (mRunning.exchange(false, std::memory_order_relaxed))
        {
            EmitStatus(false, pass.scanned, pass.hashed, pass.skipped);
        }

        {
            std::lock_guard<std::mutex> lock(mMutex);
            const auto took = std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now() - started);
            const auto longest = std::max<std::chrono::milliseconds>(mRefreshInterval, kRefreshBackoffCap);
            mNextRefresh = Clock::now() + (pass.timed && pass.recheckSoon && !cancelled
                                               ? mRecheckDelay
                                               : std::clamp(took * kRefreshBackoffFactor, mRefreshInterval, longest));
        }
    }
}

void LocalFolderIndexer::IndexRoots(const std::vector<IndexedFolderRoot>& roots, ScanPass& pass, bool& cancelled)
{
    const auto superseded = [this, &pass] {
        std::lock_guard<std::mutex> lock(mMutex);
        return mStop || mGeneration != pass.generation;
    };

    for (const auto& root : roots)
    {
        pass.rootIds.insert(root.id);
    }

    for (const auto& root : roots)
    {
        cancelled = cancelled || superseded();

        if (cancelled)
        {
            return;
        }

        IndexSingleRoot(root, pass);
    }

    cancelled = cancelled || superseded();
}

void LocalFolderIndexer::NoteChanged(ScanPass& pass)
{
    if (pass.changed)
    {
        return;
    }

    pass.changed = true;

    if (pass.timed)
    {
        mRunning.store(true, std::memory_order_relaxed);
        EmitStatus(true, pass.scanned, pass.hashed, pass.skipped);
    }
}

void LocalFolderIndexer::EmitStatus(bool running, std::int64_t scanned, std::int64_t hashed, std::int64_t skipped)
{
    if (!mSendMessage)
    {
        return;
    }

    const auto stats = mIndex.GetStats();
    nlohmann::json msg{{"type", "localIndexStatus"},
                       {"maintenanceAvailable", mAllowBackgroundMaintenance},
                       {"running", running},
                       {"scanned", scanned},
                       {"hashed", hashed},
                       {"skipped", skipped},
                       {"stats",
                        {{"totalEntries", stats.totalEntries},
                         {"presentLocations", stats.presentLocations},
                         {"offlineLocations", stats.offlineLocations},
                         {"missingLocations", stats.missingLocations},
                         {"duplicateEntries", stats.duplicateEntries}}}};
    mSendMessage(msg.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace));
}
} // namespace guitarfx
