/**
 * LocalFolderIndexerScan.cpp — the walk over one saved folder: which files the index already
 * has as they are, which are new or changed and get read, and which have gone.
 */

#include "controller/LocalFolderIndexer.h"

#include "controller/internal/NamResourceMetadata.h"
#include "models/ContentHash.h"
#include "resources/ResourceLibrary.h"
#include "util/LongPath.h"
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

/// The file's modification time as the directory listing gave it. On Windows the listing carries
/// it (and the size), so a walk over unchanged files opens none of them.
std::int64_t EntryMtimeNs(const std::filesystem::directory_entry& entry)
{
    std::error_code ec;
    const auto ftime = entry.last_write_time(ec);

    if (ec)
    {
        return 0;
    }

    return storage::FileTimeToUnixNs(ftime);
}

/// True when another program still has the file open for writing. A copy in progress can show
/// its final size and an old time in the directory listing long before its contents are there.
/// Only Windows can be asked; elsewhere the size and time are live, and a second look sees a
/// file that is still growing.
bool OpenForWritingElsewhere(const std::filesystem::path& p)
{
#ifdef _WIN32
    // Opened without sharing write access, which fails while any other handle has it.
    const HANDLE handle =
        ::CreateFileW(util::LongPathSafe(p).c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_DELETE, nullptr,
                      OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);

    if (handle == INVALID_HANDLE_VALUE)
    {
        return ::GetLastError() == ERROR_SHARING_VIOLATION;
    }

    ::CloseHandle(handle);
    return false;
#else
    (void)p;
    return false;
#endif
}

/// How many timed passes in a row try a file that cannot be read before leaving it alone.
constexpr int kMaxReadAttempts = 3;
/// A timed pass pauses this often, so a large folder is walked in short bursts.
constexpr std::int64_t kTimedPassBreathEvery = 512;

std::int64_t NowEpochSeconds()
{
    return std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch())
        .count();
}
} // namespace

void LocalFolderIndexer::IndexSingleRoot(const IndexedFolderRoot& root, ScanPass& pass)
{
    const auto cancelled = [this, generation = pass.generation]() {
        std::lock_guard<std::mutex> lock(mMutex);
        return mStop || mGeneration != generation;
    };

    util::InterruptibleIo::Worker io(mFolderIo);
    std::error_code ec;
    bool reachable = false;
    io.Run([&] {
        reachable =
            std::filesystem::exists(root.path, ec) && !ec && std::filesystem::is_directory(root.path, ec) && !ec;
    });

    // Asked first: a look-up that was broken off says nothing about the folder.
    if (cancelled())
    {
        return;
    }

    if (!reachable)
    {
        // Unmounted removable drive / offline NAS: preserve entries, mark offline.
        if (mIndex.MarkRootOffline(root.id) > 0)
        {
            NoteChanged(pass);
        }

        return;
    }

    // What the index holds for this root, read once: a walk that finds nothing changed asks
    // the database nothing more.
    const auto known = mIndex.GetLocationFastChecksForRoot(root.id);
    std::set<std::string> seenNormalizedPaths;
    auto lastEmit = std::chrono::steady_clock::now();
    const std::int64_t nowSec = NowEpochSeconds();

    const auto opts = std::filesystem::directory_options::skip_permission_denied;
    std::filesystem::recursive_directory_iterator it;
    const std::filesystem::recursive_directory_iterator end;
    io.Run([&] { it = std::filesystem::recursive_directory_iterator(root.path, opts, ec); });

    for (; !ec && it != end; io.Run([&] { it.increment(ec); }))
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
        ++pass.scanned;

        if (pass.timed && pass.scanned % kTimedPassBreathEvery == 0)
        {
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        }

        const std::int64_t sizeBytes = static_cast<std::int64_t>(it->file_size(entryEc));
        const std::int64_t mtimeNs = EntryMtimeNs(*it);

        // Stat-only fast-skip: unchanged file needs zero reads or hashing. A file the index has
        // under another root (or none) is not in `known`, and is looked up on its own.
        std::optional<storage::LocationFastCheck> lookedUp;
        const storage::LocationFastCheck* fast = nullptr;

        if (const auto found = known.find(normPath); found != known.end())
        {
            fast = &found->second;
        }
        else if ((lookedUp = mIndex.GetLocationFastCheck(normPath)))
        {
            fast = &*lookedUp;
        }

        if (fast != nullptr && fast->sizeBytes == sizeBytes && fast->mtimeNs == mtimeNs)
        {
            // Present again, or filed under a root that is no longer scanned.
            if (fast->status != "present" || (fast->rootId != root.id && pass.rootIds.count(fast->rootId) == 0))
            {
                mIndex.TouchLocationPresent(normPath, root.id, nowSec);
                NoteChanged(pass);
            }

            ++pass.skipped;
            continue;
        }

        // From here to the upsert the file is read and the index is not touched.
        auto reading = io.Enter();

        // New or modified. A timed pass may have come across it half-written, so it reads the
        // file only once it has looked the same twice and nothing still has it open for writing.
        int failedReads = 0;

        if (pass.timed)
        {
            const auto before = mUnsettled.find(normPath);
            const bool sameAsBefore = before != mUnsettled.end() && before->second.sizeBytes == sizeBytes &&
                                      before->second.mtimeNs == mtimeNs;

            if (!sameAsBefore)
            {
                pass.unsettled[normPath] = {sizeBytes, mtimeNs, 0};
                pass.recheckSoon = true;
                continue;
            }

            failedReads = before->second.failedReads;

            if (failedReads >= kMaxReadAttempts || OpenForWritingElsewhere(entryPath))
            {
                pass.unsettled[normPath] = before->second;
                continue;
            }
        }

        // Compute content hash + parse header metadata.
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
            if (pass.timed)
            {
                // Not readable. Tried again on the next few passes, then left until it changes.
                pass.unsettled[normPath] = {sizeBytes, mtimeNs, failedReads + 1};
            }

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

        reading.Leave();

        // The file may have been read only in part.
        if (cancelled())
        {
            return;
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
        ++pass.hashed;
        NoteChanged(pass);

        if (pass.background)
        {
            const auto now = std::chrono::steady_clock::now();

            if (now - lastEmit >= std::chrono::milliseconds(400))
            {
                lastEmit = now;
                EmitStatus(true, pass.scanned, pass.hashed, pass.skipped);
            }

            std::this_thread::sleep_for(std::chrono::milliseconds(2));
        }
    }

    // A walk cut short (the drive went away under it) says nothing about the files it did not
    // reach; the next pass finds the root gone and marks them offline.
    if (ec || cancelled())
    {
        return;
    }

    // Anything the index had here that the walk did not find.
    const bool anyUnseen = std::any_of(known.begin(), known.end(), [&seenNormalizedPaths](const auto& location) {
        return location.second.status != "missing" && seenNormalizedPaths.count(location.first) == 0;
    });

    if (anyUnseen && mIndex.MarkUnseenUnderRootMissing(root.id, seenNormalizedPaths) > 0)
    {
        NoteChanged(pass);
    }
}
} // namespace guitarfx
