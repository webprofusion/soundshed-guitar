#include "controller/LocalFolderIndexer.h"

#include "MessageHandlerRegistry.h"
#include "controller/internal/NamResourceMetadata.h"
#include "models/ContentHash.h"
#include "resources/ResourceLibrary.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"
#include "util/Sha256.h"
#include "util/Wav.h"

#ifdef _WIN32
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #include <windows.h>
#endif

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cstdio>
#include <fstream>
#include <set>

namespace guitarfx
{
namespace
{
std::string LowerExt(const std::filesystem::path& p)
{
    std::string ext = util::PathToUtf8(p.extension());
    std::transform(ext.begin(), ext.end(), ext.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return ext;
}

std::string ResourceTypeForPath(const std::filesystem::path& p)
{
    const std::string ext = LowerExt(p);

    if (ext == ".nam")
    {
        return "nam";
    }

    if (ext == ".wav" || ext == ".ir" || ext == ".flac")
    {
        return "ir";
    }

    return {};
}

std::int64_t FileMtimeNs(const std::filesystem::path& p)
{
    std::error_code ec;
    const auto ftime = std::filesystem::last_write_time(p, ec);

    if (ec)
    {
        return 0;
    }

    return std::chrono::duration_cast<std::chrono::nanoseconds>(ftime.time_since_epoch()).count();
}

std::int64_t NowEpochSeconds()
{
    return std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch())
        .count();
}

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

    if (!mWorker.joinable())
    {
        mWorker = std::thread([this] { WorkerLoop(); });
    }

    mCv.notify_one();
}

void LocalFolderIndexer::Shutdown()
{
    {
        std::lock_guard<std::mutex> lock(mMutex);
        mStop = true;
        ++mGeneration;
        mPendingRoots.clear();
        mHasPendingRequest = false;
    }
    mCv.notify_all();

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

    std::int64_t scanned = 0;
    std::int64_t hashed = 0;
    std::int64_t skipped = 0;
    const std::uint64_t gen = mGeneration;

    for (const auto& root : roots)
    {
        IndexSingleRoot(root, gen, false, scanned, hashed, skipped);
    }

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
        std::uint64_t generation = 0;

        {
            std::unique_lock<std::mutex> lock(mMutex);
            mCv.wait(lock, [this] { return mStop || mHasPendingRequest; });

            if (mStop)
            {
                return;
            }

            roots = std::move(mPendingRoots);
            mPendingRoots.clear();
            mHasPendingRequest = false;
            generation = mGeneration;
        }

        if (!mIndex.IsOpen())
        {
            continue;
        }

        mRunning.store(true, std::memory_order_relaxed);
        std::int64_t scanned = 0;
        std::int64_t hashed = 0;
        std::int64_t skipped = 0;
        EmitStatus(true, scanned, hashed, skipped);

        bool cancelled = false;

        for (const auto& root : roots)
        {
            {
                std::lock_guard<std::mutex> lock(mMutex);

                if (mStop || mGeneration != generation)
                {
                    cancelled = true;
                    break;
                }
            }
            IndexSingleRoot(root, generation, true, scanned, hashed, skipped);
        }

        if (!cancelled)
        {
            std::lock_guard<std::mutex> lock(mMutex);
            cancelled = mStop || mGeneration != generation;
        }

        if (!cancelled)
        {
            const auto pruned = PruneRemovedRoots(roots);

            if (mOnScanComplete)
            {
                mOnScanComplete(pruned);
            }
        }

        mRunning.store(false, std::memory_order_relaxed);
        EmitStatus(false, scanned, hashed, skipped);
    }
}

void LocalFolderIndexer::IndexSingleRoot(const IndexedFolderRoot& root, std::uint64_t generation,
                                         bool yieldBetweenFiles, std::int64_t& scanned, std::int64_t& hashed,
                                         std::int64_t& skipped)
{
    const auto cancelled = [this, generation]() {
        std::lock_guard<std::mutex> lock(mMutex);
        return mStop || mGeneration != generation;
    };

    std::error_code ec;

    if (!std::filesystem::exists(root.path, ec) || ec || !std::filesystem::is_directory(root.path, ec) || ec)
    {
        // Unmounted removable drive / offline NAS: preserve entries, mark offline.
        mIndex.MarkRootOffline(root.id);
        return;
    }

    std::set<std::string> seenNormalizedPaths;
    auto lastEmit = std::chrono::steady_clock::now();
    const std::int64_t nowSec = NowEpochSeconds();

    const auto opts = std::filesystem::directory_options::skip_permission_denied;
    std::filesystem::recursive_directory_iterator it(root.path, opts, ec);
    std::filesystem::recursive_directory_iterator end;

    for (; !ec && it != end; it.increment(ec))
    {
        if (cancelled())
        {
            return;
        }

        std::error_code entryEc;

        if (it->is_symlink(entryEc) || entryEc)
        {
            it.disable_recursion_pending();
            continue;
        }

        if (!it->is_regular_file(entryEc) || entryEc)
        {
            continue;
        }

        const std::filesystem::path entryPath = it->path();
        const std::string resourceType = ResourceTypeForPath(entryPath);

        if (resourceType.empty())
        {
            continue;
        }

        const std::string displayPath = util::PathToUtf8(entryPath);
        const std::string normPath = storage::NormalizeIndexPath(displayPath);
        seenNormalizedPaths.insert(normPath);
        ++scanned;

        const std::int64_t sizeBytes = static_cast<std::int64_t>(it->file_size(entryEc));
        const std::int64_t mtimeNs = FileMtimeNs(entryPath);

        // Stat-only fast-skip: unchanged file needs zero reads or hashing.
        if (auto fast = mIndex.GetLocationFastCheck(normPath))
        {
            if (fast->sizeBytes == sizeBytes && fast->mtimeNs == mtimeNs)
            {
                if (fast->status != "present" || fast->rootId != root.id)
                {
                    mIndex.TouchLocationPresent(normPath, root.id, nowSec);
                }

                ++skipped;
                continue;
            }
        }

        // New or modified file: compute content hash + parse header metadata.
        std::optional<std::string> contentHash = ContentHashOfFile(resourceType, entryPath);

        if (!contentHash || contentHash->empty())
        {
            // Fallback for non-standard files (e.g. .flac / .ir): raw file SHA-256.
            std::ifstream in(entryPath, std::ios::binary | std::ios::ate);

            if (in)
            {
                const auto sz = in.tellg();

                if (sz > 0)
                {
                    in.seekg(0, std::ios::beg);
                    std::vector<std::uint8_t> bytes(static_cast<std::size_t>(sz));

                    if (in.read(reinterpret_cast<char*>(bytes.data()), sz))
                    {
                        contentHash = "file-sha256:" + util::Sha256Hex(bytes);
                    }
                }
            }
        }

        if (!contentHash || contentHash->empty())
        {
            continue;
        }

        nlohmann::json fileMeta = nlohmann::json::object();
        std::string defaultName = util::PathToUtf8(entryPath.stem());

        if (resourceType == "nam")
        {
            LibraryResource temp;
            controller_detail::EnrichNamResourceMetadata(temp, entryPath);

            for (const auto& [k, v] : temp.metadata)
            {
                if (!v.empty())
                {
                    fileMeta[k] = v;
                }
            }

            if (const auto nameIt = temp.metadata.find("namName");
                nameIt != temp.metadata.end() && !nameIt->second.empty())
            {
                defaultName = nameIt->second;
            }
        }
        else if (LowerExt(entryPath) == ".wav")
        {
            const util::WavHeaderInfo wav = util::ProbeWavHeader(entryPath);

            if (wav.valid)
            {
                if (wav.sampleRate > 0)
                {
                    fileMeta["sampleRate"] = std::to_string(wav.sampleRate);
                }

                if (wav.channels > 0)
                {
                    fileMeta["channels"] = std::to_string(wav.channels);
                }

                if (wav.bitsPerSample > 0)
                {
                    fileMeta["bitsPerSample"] = std::to_string(wav.bitsPerSample);
                }

                if (wav.durationSec > 0.0)
                {
                    char buf[32];
                    std::snprintf(buf, sizeof(buf), "%.3f", wav.durationSec);
                    fileMeta["durationSec"] = std::string(buf);
                }
            }
        }

        storage::IndexedFileUpsert upsert;
        upsert.contentHash = *contentHash;
        upsert.resourceType = resourceType;
        upsert.rootId = root.id;
        upsert.displayPath = displayPath;
        upsert.fileName = util::PathToUtf8(entryPath.filename());
        upsert.defaultDisplayName = defaultName;
        upsert.sizeBytes = sizeBytes;
        upsert.mtimeNs = mtimeNs;
        upsert.fileMetadata = std::move(fileMeta);
        mIndex.UpsertFile(upsert);
        ++hashed;

        if (yieldBetweenFiles)
        {
            const auto now = std::chrono::steady_clock::now();

            if (now - lastEmit >= std::chrono::milliseconds(400))
            {
                lastEmit = now;
                EmitStatus(true, scanned, hashed, skipped);
            }

            std::this_thread::sleep_for(std::chrono::milliseconds(2));
        }
    }

    if (!cancelled())
    {
        mIndex.MarkUnseenUnderRootMissing(root.id, seenNormalizedPaths);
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
