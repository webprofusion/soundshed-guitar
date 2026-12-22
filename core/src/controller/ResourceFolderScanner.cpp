/**
 * ResourceFolderScanner.cpp — the resource browser's folder listing.
 *
 * Everything here past HandleListResourceFolderRequest runs on a detached
 * worker thread. See ResourceFolderScanner.h for why the work is off the
 * message thread, how a newer request supersedes an older one, and what
 * Shutdown() guarantees about worker lifetimes.
 */

#include "controller/ResourceFolderScanner.h"

#include "MessageHandlerRegistry.h"
#include "controller/internal/NamResourceMetadata.h"
#include "models/ContentHash.h"
#include "resources/ResourceLibrary.h"
#include "storage/LocalResourceIndex.h"
#include "util/PathEncoding.h"
#include "util/Wav.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cstdio>
#include <filesystem>
#include <map>
#include <optional>
#include <system_error>
#include <thread>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
/// Serialises a listing or metadata batch. Its strings should all be UTF-8 already, but
/// they come from what is on disk, and one that is not must cost a U+FFFD, not the scan:
/// plain dump() throws, and the whole folder would be reported as unreadable.
std::string DumpForUi(const nlohmann::json& message)
{
    return message.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace);
}
} // namespace

ResourceFolderScanner::ResourceFolderScanner(SendMessageFn sendMessage, ResourceLibrary& resourceLibrary,
                                             const storage::LocalResourceIndex* localIndex)
    : mSendMessage(std::move(sendMessage)), mResourceLibrary(resourceLibrary), mLocalIndex(localIndex)
{
}

ResourceFolderScanner::~ResourceFolderScanner()
{
    Shutdown();
}

void ResourceFolderScanner::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("listResourceFolder",
                      [this](const nlohmann::json& payload) { HandleListResourceFolderRequest(payload); });
    registry.Register("hashResourceFile",
                      [this](const nlohmann::json& payload) { HandleHashResourceFileRequest(payload); });
}

void ResourceFolderScanner::Shutdown()
{
    // Bump first: workers check the generation at every step, so superseding them
    // before waiting is what bounds how long the wait can last.
    mScanGeneration.fetch_add(1, std::memory_order_relaxed);

    std::unique_lock<std::mutex> lock(mScanDoneMutex);
    mFolderIo.InterruptUntil(lock, mScanDoneCv, [this]() { return mActiveScans.load(std::memory_order_relaxed) == 0; });
}

void ResourceFolderScanner::ReleaseWorker()
{
    // Notified under the lock: once the count reaches 0, Shutdown() may return and the
    // scanner be destroyed, so a detached worker must not touch the condition variable after
    // it has let go of the mutex.
    const std::lock_guard<std::mutex> lock(mScanDoneMutex);
    mActiveScans.fetch_sub(1, std::memory_order_relaxed);
    mScanDoneCv.notify_all();
}

void ResourceFolderScanner::HandleListResourceFolderRequest(const nlohmann::json& payload)
{
    const std::string rawPath = payload.value("path", "");

    // Snapshot existing library (filePath -> id) on the message thread. This
    // uses the lightweight path index (two string copies per entry, no metadata
    // maps, no filesystem access, no canonicalization) so even a very large
    // library can never freeze the UI. The worker normalizes/matches off-thread.
    std::vector<std::pair<std::string, std::string>> libraryPaths = mResourceLibrary.GetResourcePathIndex();
    std::vector<std::pair<std::string, std::string>> libraryHashes = mResourceLibrary.GetResourceContentHashIndex();

    // Supersede any in-flight scan, then spawn a detached worker. We never join
    // on the message thread (which could block on a slow filesystem); detached
    // workers observe the bumped generation and exit quickly, and Shutdown()
    // waits for all of them via mScanDoneCv.
    const std::uint64_t generation = mScanGeneration.fetch_add(1, std::memory_order_relaxed) + 1;
    mActiveScans.fetch_add(1, std::memory_order_relaxed);

    try
    {
        std::thread worker([this, rawPath, libraryPaths = std::move(libraryPaths),
                            libraryHashes = std::move(libraryHashes), generation]() mutable {
            const std::string requestedPath = rawPath;
            try
            {
                ScanWorker(std::move(rawPath), std::move(libraryPaths), std::move(libraryHashes), generation);
            }
            catch (const std::exception& exception)
            {
                if (mScanGeneration.load(std::memory_order_relaxed) == generation)
                {
                    mSendMessage(
                        nlohmann::json{{"type", "resourceFolderListingFailed"},
                                       {"path", requestedPath},
                                       {"message", Tr("engine.unableToScanFolder", {{"error", exception.what()}})}}
                            .dump());
                }
            }
            catch (...)
            {
                if (mScanGeneration.load(std::memory_order_relaxed) == generation)
                {
                    mSendMessage(nlohmann::json{{"type", "resourceFolderListingFailed"},
                                                {"path", requestedPath},
                                                {"message", Tr("engine.unableToScanFolder2")}}
                                     .dump());
                }
            }
            ReleaseWorker();
        });
        worker.detach();
    }
    catch (const std::exception&)
    {
        // Spawning failed: undo the active-scan bump and report the error so the
        // UI doesn't sit on "Loading…" forever. Never let the exception escape
        // into the WebView native-function callback (which would skip its
        // completion handler and can wedge the message pump).
        ReleaseWorker();
        mSendMessage(nlohmann::json{{"type", "resourceFolderListingFailed"},
                                    {"path", rawPath},
                                    {"message", Tr("engine.unableToStartFolderScan")}}
                         .dump());
    }
}

void ResourceFolderScanner::HandleHashResourceFileRequest(const nlohmann::json& payload)
{
    const std::string path = payload.value("path", "");
    const std::string resourceType = payload.value("resourceType", "");

    // A hash says nothing about a scan, so it never bumps the generation; it only counts as a
    // worker, so Shutdown() still waits for it. Hashing one file is bounded (one read and, for a
    // .nam, one parse), so it only needs cutting short when the file's server does not answer.
    const auto reply = [this, path, resourceType](const std::string& contentHash, const std::string& error) {
        nlohmann::json message{{"type", "resourceFileContentHash"},
                               {"path", path},
                               {"resourceType", resourceType},
                               {"contentHash", contentHash}};

        if (!error.empty())
        {
            message["error"] = error;
        }

        mSendMessage(DumpForUi(message));
    };

    if (path.empty() || (resourceType != "nam" && resourceType != "ir"))
    {
        reply("", Tr("engine.missingFilePathOrResource"));
        return;
    }

    mActiveScans.fetch_add(1, std::memory_order_relaxed);

    try
    {
        std::thread worker([this, path, resourceType, reply]() {
            try
            {
                std::optional<std::string> hash;
                {
                    util::InterruptibleIo::Worker io(mFolderIo);
                    io.Run([&] { hash = ContentHashOfFile(resourceType, util::PathFromUtf8(path)); });
                }
                reply(hash.value_or(std::string{}),
                      hash ? std::string{} : std::string{Tr("engine.theFileCouldNotBeHashed")});
            }
            catch (const std::exception& exception)
            {
                reply("", exception.what());
            }
            catch (...)
            {
                reply("", Tr("engine.theFileCouldNotBeHashed"));
            }
            ReleaseWorker();
        });
        worker.detach();
    }
    catch (const std::exception&)
    {
        ReleaseWorker();
        reply("", Tr("engine.unableToStartHashingThe"));
    }
}

void ResourceFolderScanner::ScanWorker(std::string requestPath,
                                       std::vector<std::pair<std::string, std::string>> libraryPaths,
                                       std::vector<std::pair<std::string, std::string>> libraryHashes,
                                       std::uint64_t generation)
{
    const auto superseded = [this, generation]() {
        return mScanGeneration.load(std::memory_order_relaxed) != generation;
    };

    // Pure-lexical, no-filesystem normalization: lowercase + forward slashes +
    // collapse of "."/".."/redundant separators. Unlike weakly_canonical this
    // never touches the disk, so it can't stall on a slow/disconnected drive.
    const auto normalizePath = [](const std::filesystem::path& p) -> std::string {
        std::string s = util::PathToUtf8(p.lexically_normal());

        if (!s.empty() && s.back() == '/')
        {
            s.pop_back();
        }

        std::transform(s.begin(), s.end(), s.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        return s;
    };

    const auto classify = [](const std::filesystem::path& p) -> std::string {
        // Not extension().string(): that converts to the ANSI code page and throws for a
        // name it cannot hold, and "Notes v1.2 <Hebrew>" has the extension ".2 <Hebrew>".
        std::string ext = util::PathToUtf8(p.extension());
        std::transform(ext.begin(), ext.end(), ext.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

        if (ext == ".nam")
        {
            return std::string{"nam"};
        }

        if (ext == ".wav" || ext == ".ir" || ext == ".aif" || ext == ".aiff" || ext == ".flac")
        {
            return std::string{"ir"};
        }

        return std::string{};
    };

    // Validate the requested path here (off the message thread) so even a slow
    // exists()/is_directory() probe on a bad drive never freezes the UI.
    if (requestPath.empty())
    {
        if (!superseded())
        {
            mSendMessage(
                nlohmann::json{{"type", "resourceFolderListingFailed"}, {"message", Tr("engine.missingFolderPath")}}
                    .dump());
        }

        return;
    }

    const std::filesystem::path dir = util::PathFromUtf8(requestPath);
    util::InterruptibleIo::Worker io(mFolderIo);
    std::error_code dec;
    bool isFolder = false;
    io.Run([&] { isFolder = std::filesystem::is_directory(dir, dec) && !dec; });

    if (!isFolder)
    {
        if (!superseded())
        {
            mSendMessage(nlohmann::json{{"type", "resourceFolderListingFailed"},
                                        {"path", requestPath},
                                        {"message", Tr("library.folderNotFound")}}
                             .dump());
        }

        return;
    }

    // Build the (normalized path -> library id) lookup off-thread from the cheap
    // snapshot captured on the message thread.
    std::map<std::string, std::string> libraryIdByPath;

    for (auto& entry : libraryPaths)
    {
        if (superseded())
        {
            return;
        }

        libraryIdByPath.emplace(normalizePath(util::PathFromUtf8(entry.first)), std::move(entry.second));
    }

    std::map<std::string, std::string> libraryIdByHash;

    for (auto& entry : libraryHashes)
    {
        if (!entry.first.empty())
        {
            libraryIdByHash.emplace(std::move(entry.first), std::move(entry.second));
        }
    }

    // Load indexed entries for this folder (if local-index.db is open) so already-indexed
    // files get instant metadata, Tone 3000 external metadata, duplicate counts, and
    // content-hash cross-references without re-parsing headers on disk.
    struct IndexedLocView
    {
        const storage::LocalIndexEntry* entry = nullptr;
        const storage::LocalIndexLocation* loc = nullptr;
        int presentCount = 0;
    };

    std::vector<storage::LocalIndexEntry> folderIndexEntries;
    std::map<std::string, IndexedLocView> indexedByNormPath;

    if (mLocalIndex && mLocalIndex->IsOpen())
    {
        folderIndexEntries = mLocalIndex->GetEntriesInFolder(util::PathToUtf8(dir));

        for (const auto& entry : folderIndexEntries)
        {
            int presentCount = 0;

            for (const auto& l : entry.locations)
            {
                if (l.status == "present")
                {
                    ++presentCount;
                }
            }

            for (const auto& l : entry.locations)
            {
                indexedByNormPath[l.normalizedPath] = IndexedLocView{&entry, &l, presentCount};
            }
        }
    }

    std::error_code ec;
    constexpr std::size_t kMaxEntries = 5000;
    std::vector<nlohmann::json> dirs;
    std::vector<nlohmann::json> files;
    bool truncated = false;

    // Parallel list of (filesystem path, resourceType) for the second (metadata)
    // pass. Kept separate so the cheap listing can be sent before any file is
    // opened and parsed.
    struct PendingFile
    {
        std::filesystem::path path;
        std::string resourceType;
    };

    std::vector<PendingFile> pendingMetadata;

    // ── Phase 1: enumerate the immediate level only (no file content reads) ──
    // directory_iterator is intentionally non-recursive: we list just the folder
    // the user navigated into. This is cheap even for large folders, so the UI
    // gets a populated listing almost immediately.
    std::filesystem::directory_iterator it;
    io.Run([&] {
        it = std::filesystem::directory_iterator(dir, std::filesystem::directory_options::skip_permission_denied, ec);
    });

    if (ec)
    {
        const std::string detail = ec.message();

        if (!superseded())
        {
            mSendMessage(nlohmann::json{{"type", "resourceFolderListingFailed"},
                                        {"path", requestPath},
                                        {"message", detail.empty()
                                                        ? Tr("engine.unableToReadFolder")
                                                        : Tr("engine.unableToReadFolderBecause", {{"detail", detail}})}}
                             .dump());
        }

        return;
    }

    std::set<std::string> seenIndexNormPaths;
    // The walk asks each file for its size and time, and touches the index nowhere.
    auto walking = io.Enter();

    for (; it != std::filesystem::directory_iterator(); it.increment(ec))
    {
        if (ec)
        {
            break; // Stop on iteration error rather than throwing on a detached thread.
        }

        if (superseded())
        {
            return;
        }

        const auto& entry = *it;

        if (dirs.size() + files.size() >= kMaxEntries)
        {
            truncated = true;
            break;
        }

        std::error_code eec;
        const auto& entryPath = entry.path();

        if (entry.is_directory(eec) && !eec)
        {
            dirs.push_back(nlohmann::json{{"name", util::PathToUtf8(entryPath.filename())},
                                          {"path", util::PathToUtf8(entryPath)}});
            continue;
        }

        if (!entry.is_regular_file(eec) || eec)
        {
            continue;
        }

        const std::string resourceType = classify(entryPath);

        if (resourceType.empty())
        {
            continue;
        }

        nlohmann::json file;
        file["name"] = util::PathToUtf8(entryPath.filename());
        file["path"] = util::PathToUtf8(entryPath);
        file["resourceType"] = resourceType;

        std::error_code sec;
        const auto sizeBytes = std::filesystem::file_size(entryPath, sec);
        file["sizeBytes"] = sec ? 0 : static_cast<std::uint64_t>(sizeBytes);
        std::error_code mec;
        const auto ftime = std::filesystem::last_write_time(entryPath, mec);
        file["mtimeNs"] = mec ? std::int64_t{0} : storage::FileTimeToUnixNs(ftime);

        const std::string normEntryPath = normalizePath(entryPath);
        const std::string indexNormPath = storage::NormalizeIndexPath(entryPath);
        seenIndexNormPaths.insert(indexNormPath);
        const auto libIt = libraryIdByPath.find(normEntryPath);

        if (libIt != libraryIdByPath.end())
        {
            file["alreadyInLibrary"] = true;
            file["libraryId"] = libIt->second;
        }
        else
        {
            file["alreadyInLibrary"] = false;
        }

        // Enrich from local-index.db when available (avoids Phase 2 header re-parse
        // and surfaces persisted Tone 3000 metadata, duplicate counts, and hash cross-refs).
        bool usedIndexedMeta = false;

        if (const auto idxIt = indexedByNormPath.find(indexNormPath); idxIt != indexedByNormPath.end())
        {
            const auto* entry = idxIt->second.entry;
            const auto* loc = idxIt->second.loc;
            file["indexEntryId"] = entry->id;
            file["contentHash"] = entry->contentHash;
            file["indexStatus"] = "present";

            if (auto shownName = storage::DisplayNameForLocation(*entry, *loc); !shownName.empty())
            {
                file["displayName"] = std::move(shownName);
            }

            if (!entry->category.empty())
            {
                file["category"] = entry->category;
            }

            if (idxIt->second.presentCount > 1)
            {
                file["duplicateCount"] = idxIt->second.presentCount;
                nlohmann::json others = nlohmann::json::array();

                for (const auto& ol : entry->locations)
                {
                    if (ol.status == "present" && ol.normalizedPath != indexNormPath)
                    {
                        others.push_back(ol.displayPath);
                    }
                }

                if (!others.empty())
                {
                    file["otherLocations"] = std::move(others);
                }
            }

            if (entry->externalMetadata.is_object() && !entry->externalMetadata.empty())
            {
                file["externalMetadata"] = entry->externalMetadata;
            }

            if (!entry->tags.empty())
            {
                file["tags"] = entry->tags;
            }

            // Cross-reference ResourceLibrary by contentHash even when the imported copy
            // lives in a different path under resources/.
            if (!file.value("alreadyInLibrary", false))
            {
                if (const auto hashLibIt = libraryIdByHash.find(entry->contentHash); hashLibIt != libraryIdByHash.end())
                {
                    file["alreadyInLibrary"] = true;
                    file["libraryId"] = hashLibIt->second;
                    file["libraryCrossRef"] = true;
                }
            }

            if (!sec && loc->sizeBytes == static_cast<std::int64_t>(sizeBytes) && entry->fileMetadata.is_object() &&
                !entry->fileMetadata.empty())
            {
                file["metadata"] = entry->fileMetadata;
                file["metadataPending"] = false;
                usedIndexedMeta = true;
            }
        }

        if (!usedIndexedMeta)
        {
            // Metadata is filled in later (Phase 2) so the listing isn't blocked.
            file["metadata"] = nlohmann::json::object();
            file["metadataPending"] = true;
            pendingMetadata.push_back({entryPath, resourceType});
        }

        files.push_back(std::move(file));
    }

    walking.Leave();

    // Surface semi-permanent missing/offline indexed files that used to live in this folder
    // so users can inspect their persisted metadata or manually remove them from the index.
    const std::string normDirPrefix = storage::NormalizeIndexPath(dir) + "/";

    for (const auto& [normLocPath, view] : indexedByNormPath)
    {
        if (seenIndexNormPaths.contains(normLocPath))
        {
            continue;
        }

        // Only include direct children of this folder.
        if (normLocPath.rfind(normDirPrefix, 0) != 0 ||
            normLocPath.find('/', normDirPrefix.size()) != std::string::npos)
        {
            continue;
        }

        const auto* entry = view.entry;
        const auto* loc = view.loc;
        nlohmann::json ghost;
        ghost["name"] = loc->fileName;
        ghost["path"] = loc->displayPath;
        ghost["resourceType"] = entry->resourceType;
        ghost["sizeBytes"] = static_cast<std::uint64_t>(std::max<std::int64_t>(0, loc->sizeBytes));
        ghost["mtimeNs"] = loc->mtimeNs;

        if (const auto displayName = storage::DisplayNameForLocation(*entry, *loc); !displayName.empty())
        {
            ghost["displayName"] = displayName;
        }

        if (!entry->category.empty())
        {
            ghost["category"] = entry->category;
        }

        ghost["alreadyInLibrary"] = false;

        if (const auto hashLibIt = libraryIdByHash.find(entry->contentHash); hashLibIt != libraryIdByHash.end())
        {
            ghost["alreadyInLibrary"] = true;
            ghost["libraryId"] = hashLibIt->second;
            ghost["libraryCrossRef"] = true;
        }

        ghost["indexEntryId"] = entry->id;
        ghost["contentHash"] = entry->contentHash;
        ghost["indexStatus"] = (loc->status == "offline") ? "offline" : "missing";

        if (view.presentCount > 0)
        {
            ghost["movedOrHasOtherCopy"] = true;
        }

        if (entry->externalMetadata.is_object() && !entry->externalMetadata.empty())
        {
            ghost["externalMetadata"] = entry->externalMetadata;
        }

        if (!entry->tags.empty())
        {
            ghost["tags"] = entry->tags;
        }

        ghost["metadata"] = entry->fileMetadata.is_object() ? entry->fileMetadata : nlohmann::json::object();
        ghost["metadataPending"] = false;
        files.push_back(std::move(ghost));
    }

    if (superseded())
    {
        return;
    }

    const auto byName = [](const nlohmann::json& a, const nlohmann::json& b) {
        std::string an = a.value("name", "");
        std::string bn = b.value("name", "");
        std::transform(an.begin(), an.end(), an.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        std::transform(bn.begin(), bn.end(), bn.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        return an < bn;
    };
    std::sort(dirs.begin(), dirs.end(), byName);
    std::sort(files.begin(), files.end(), byName);

    const auto parentPath = dir.parent_path();
    std::string parentStr;

    if (!parentPath.empty() && parentPath != dir)
    {
        parentStr = util::PathToUtf8(parentPath);
    }

    const std::string folderPath = util::PathToUtf8(dir);

    nlohmann::json msg;
    msg["type"] = "resourceFolderListing";
    msg["path"] = folderPath;
    msg["parent"] = parentStr;
    const auto leaf = dir.filename();
    msg["name"] = leaf.empty() ? folderPath : util::PathToUtf8(leaf);
    msg["dirs"] = dirs;
    msg["files"] = files;
    msg["truncated"] = truncated;
    msg["metadataPending"] = !pendingMetadata.empty();

    if (superseded())
    {
        return;
    }

    mSendMessage(DumpForUi(msg));

    // ── Phase 2: parse per-file metadata and stream it back in batches ──
    // This is the expensive part (each file is opened/parsed). It runs after the
    // listing is already on screen, so badges/details fill in progressively
    // without ever blocking the UI.
    constexpr std::size_t kMetadataBatchSize = 40;
    nlohmann::json batch = nlohmann::json::array();

    const auto flushBatch = [&]() {
        if (batch.empty())
        {
            return true;
        }

        if (superseded())
        {
            return false;
        }

        mSendMessage(
            DumpForUi(nlohmann::json{{"type", "resourceFolderMetadata"}, {"path", folderPath}, {"items", batch}}));
        batch = nlohmann::json::array();
        return true;
    };

    for (const auto& pending : pendingMetadata)
    {
        if (superseded())
        {
            return;
        }

        nlohmann::json metadata = nlohmann::json::object();

        if (pending.resourceType == "nam")
        {
            LibraryResource temp;
            io.Run([&] { EnrichNamResourceMetadata(temp, pending.path); });

            for (const auto& [key, value] : temp.metadata)
            {
                if (!value.empty())
                {
                    metadata[key] = value;
                }
            }
        }
        else
        {
            util::WavHeaderInfo wav;
            io.Run([&] { wav = util::ProbeWavHeader(pending.path); });

            if (wav.valid)
            {
                if (wav.sampleRate > 0)
                {
                    metadata["sampleRate"] = std::to_string(wav.sampleRate);
                }

                if (wav.channels > 0)
                {
                    metadata["channels"] = std::to_string(wav.channels);
                }

                if (wav.bitsPerSample > 0)
                {
                    metadata["bitsPerSample"] = std::to_string(wav.bitsPerSample);
                }

                if (wav.durationSec > 0.0)
                {
                    char buf[32];
                    std::snprintf(buf, sizeof(buf), "%.3f", wav.durationSec);
                    metadata["durationSec"] = std::string(buf);
                }
            }
        }

        batch.push_back(nlohmann::json{{"path", util::PathToUtf8(pending.path)}, {"metadata", std::move(metadata)}});

        if (batch.size() >= kMetadataBatchSize)
        {
            if (!flushBatch())
            {
                return;
            }
        }
    }

    flushBatch();
}
} // namespace guitarfx
