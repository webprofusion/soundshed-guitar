// The folder half of ModelsIrs.h: the saved folders, paths compared and walked, the order a
// folder's files are listed in, and what the chain holds.

#include "config/AppConfig.generated.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/NameOrder.h"

#include "uiclient/ResourceIndex.h"
#include "uiclient/Strings.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <ctime>
#include <functional>
#include <unordered_set>

namespace guitarfx::uiclient::models_irs
{
namespace
{
std::string Lower(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
}

std::string Trim(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}
} // namespace

std::vector<SavedFolder> SavedFolders(const nlohmann::json& appSettings)
{
    std::vector<SavedFolder> out;
    const auto it = appSettings.find(settings::kResourcesFolderBrowserRoots);

    if (it == appSettings.end() || !it->is_array())
    {
        return out;
    }

    for (const auto& entry : *it)
    {
        if (!entry.is_object())
        {
            continue;
        }

        SavedFolder folder;
        folder.id = entry.value("id", std::string());
        folder.path = entry.value("path", std::string());
        folder.label = Trim(entry.value("label", std::string()));

        if (folder.label.empty())
        {
            folder.label = FolderName(folder.path);
        }

        if (!folder.id.empty() && !folder.path.empty())
        {
            out.push_back(std::move(folder));
        }
    }

    return out;
}

nlohmann::json SavedFoldersJson(const std::vector<SavedFolder>& folders)
{
    auto list = nlohmann::json::array();

    for (const auto& folder : folders)
    {
        list.push_back({{"id", folder.id}, {"path", folder.path}, {"label", folder.label}});
    }

    return list;
}

std::string AddSavedFolder(std::vector<SavedFolder>& folders, const std::string& path, bool* added)
{
    const auto wanted = ComparablePath(path);

    if (added != nullptr)
    {
        *added = false;
    }

    for (const auto& folder : folders)
    {
        if (ComparablePath(folder.path) == wanted)
        {
            return folder.id;
        }
    }

    // The id the folder page has always given a folder: the same folder is the same one to both UIs.
    auto id = "root-" + std::to_string(std::hash<std::string>{}(wanted));
    folders.push_back({id, path, FolderName(path)});

    if (added != nullptr)
    {
        *added = true;
    }

    return id;
}

std::string ComparablePath(std::string path)
{
    std::replace(path.begin(), path.end(), '\\', '/');

    while (path.size() > 1 && path.back() == '/')
    {
        path.pop_back();
    }

    return Lower(std::move(path));
}

bool IsPathWithin(const std::string& path, const std::string& root)
{
    const auto p = ComparablePath(path);
    const auto r = ComparablePath(root);

    if (p.empty() || r.empty())
    {
        return false;
    }

    if (r == "/")
    {
        return p.front() == '/';
    }

    return p == r || (p.size() > r.size() && p.rfind(r + "/", 0) == 0);
}

std::string FolderName(const std::string& path)
{
    auto p = path;

    while (p.size() > 1 && (p.back() == '/' || p.back() == '\\'))
    {
        p.pop_back();
    }

    const auto slash = p.find_last_of("/\\");
    return slash == std::string::npos ? p : p.substr(slash + 1);
}

std::string ParentFolder(const std::string& path)
{
    auto p = path;

    while (p.size() > 1 && (p.back() == '/' || p.back() == '\\'))
    {
        p.pop_back();
    }

    const auto slash = p.find_last_of("/\\");
    return slash != std::string::npos && slash > 0 ? p.substr(0, slash) : std::string();
}

std::vector<std::pair<std::string, std::string>> Breadcrumb(const std::string& path, const SavedFolder& root)
{
    std::vector<std::pair<std::string, std::string>> out;

    if (path.empty())
    {
        return out;
    }

    if (root.path.empty() || !IsPathWithin(path, root.path))
    {
        out.emplace_back(FolderName(path), path);
        return out;
    }

    // Walk up from the folder to the saved one, then turn the steps round.
    std::string at = path;

    while (!at.empty() && ComparablePath(at) != ComparablePath(root.path))
    {
        out.emplace_back(FolderName(at), at);
        at = ParentFolder(at);
    }

    out.emplace_back(root.label.empty() ? FolderName(root.path) : root.label, root.path);
    std::reverse(out.begin(), out.end());
    return out;
}

std::string ListedName(const ResourceFolderListing::File& file)
{
    return !file.displayName.empty() ? file.displayName : FolderFileDisplayName(file);
}

void SortFolderFiles(std::vector<ResourceFolderListing::File>& files, const std::string& sort)
{
    const auto byName = [](const ResourceFolderListing::File& a, const ResourceFolderListing::File& b) {
        const int order = CompareNames(ListedName(a), ListedName(b));
        return order != 0 ? order < 0 : a.path < b.path;
    };

    if (sort == "recent")
    {
        std::stable_sort(files.begin(), files.end(), [&byName](const auto& a, const auto& b) {
            return a.mtimeNs != b.mtimeNs ? a.mtimeNs > b.mtimeNs : byName(a, b);
        });
    }
    else if (sort == "size")
    {
        std::stable_sort(files.begin(), files.end(), [&byName](const auto& a, const auto& b) {
            return a.sizeBytes != b.sizeBytes ? a.sizeBytes > b.sizeBytes : byName(a, b);
        });
    }
    else
    {
        std::stable_sort(files.begin(), files.end(), byName);
    }
}

bool ChainUse::Has(const std::string& type, const std::string& id, const std::string& path) const
{
    return (!id.empty() && keys.count(type + ":" + id) > 0) || (!path.empty() && paths.count(ComparablePath(path)) > 0);
}

ChainUse ActiveChainUse(const ClientState& state)
{
    ChainUse use;

    if (!state.activePreset)
    {
        return use;
    }

    for (const auto& node : state.activePreset->graph.nodes)
    {
        for (const auto& ref : node.resources)
        {
            if (!ref.resourceId.empty())
            {
                use.keys.insert(ref.resourceType + ":" + ref.resourceId);
            }

            if (!ref.filePath.empty())
            {
                use.paths.insert(ComparablePath(util::PathToUtf8(ref.filePath)));
            }
        }
    }

    return use;
}

nlohmann::json IndexRequest(const IndexQuery& query, const std::string& requestId, int offset)
{
    auto tags = nlohmann::json::array();

    for (const auto& tag : query.tags)
    {
        tags.push_back(tag);
    }

    const bool index = query.status == "missing" || query.status == "offline";
    const char* libraryFilter =
        (query.excludeInLibrary && query.status != "offline")
            ? "notIn"
            : (query.status == "inLibrary" ? "in" : (query.status == "notInLibrary" ? "notIn" : ""));
    nlohmann::json request{
        {"requestId", requestId},
        {"scope", query.folderPath.empty() ? "all" : "subfolders"},
        {"folderPath", query.folderPath},
        {"query", query.query},
        {"resourceType", query.type == "all" ? "" : query.type},
        {"category", query.category == "all" ? "" : query.category},
        {"status", index ? query.status : ""},
        {"duplicatesOnly", false},
        {"tags", std::move(tags)},
        {"library", libraryFilter},
        {"favorites", query.favourites},
        {"contentHash", query.contentHash},
        {"sort", query.sort == "recent" ? "modified" : (query.sort == "size" ? "size" : "name")},
        {"offset", std::max(0, offset)},
        {"limit", kIndexPageSize},
    };
    return request;
}

std::string IndexPages::Begin()
{
    loading = true;
    answered = false;
    pendingId = "mi-" + std::to_string(++sequence) + "-0";
    return pendingId;
}

std::string IndexPages::More()
{
    if (loading || !hasMore)
    {
        return {};
    }

    loading = true;
    pendingId = "mi-" + std::to_string(++sequence) + "-" + std::to_string(files.size());
    return pendingId;
}

bool IndexPages::Accept(const LocalIndexResults& reply)
{
    if (pendingId.empty() || reply.requestId != pendingId)
    {
        return false;
    }

    // Which page was asked for is in the id: an engine that does not page echoes no offset.
    const auto dash = pendingId.rfind('-');
    const bool first = pendingId.substr(dash + 1) == "0";
    pendingId.clear();
    loading = false;
    answered = true;

    if (first)
    {
        files = reply.files;
        tagCounts = reply.tagCounts;
    }
    else if (reply.total >= 0 && reply.offset == static_cast<int>(files.size()))
    {
        files.insert(files.end(), reply.files.begin(), reply.files.end());
    }

    // With no total the page is the whole list: nothing more to fetch.
    total = reply.total >= 0 ? std::max(reply.total, static_cast<int>(files.size())) : static_cast<int>(files.size());
    hasMore = reply.total >= 0 && reply.hasMore && !reply.files.empty() && static_cast<int>(files.size()) < total;
    return true;
}

std::string Grouped(std::int64_t count)
{
    auto digits = std::to_string(count < 0 ? -count : count);

    for (auto at = static_cast<int>(digits.size()) - 3; at > 0; at -= 3)
    {
        digits.insert(static_cast<std::size_t>(at), ",");
    }

    return count < 0 ? "-" + digits : digits;
}

std::string ShowMoreLabel(std::size_t shown, std::size_t total)
{
    return Tr("library.showMoreOf", {{"shown", Grouped(static_cast<std::int64_t>(shown))},
                                     {"total", Grouped(static_cast<std::int64_t>(total))}});
}

std::vector<KindOption> AggregatedKindOptions(const ClientState& state, const std::string& filterType)
{
    if (state.localIndex.facets.known)
    {
        return KindOptionsFromCounts(state.localIndex.facets.categories, filterType);
    }

    std::vector<LocalIndexCategoryCount> counts;

    for (const auto& item : LibraryItems(state))
    {
        counts.push_back({item.type, item.resource->category, 1});
    }

    return KindOptionsFromCounts(counts, filterType);
}

std::vector<std::pair<std::string, int>> AggregatedTagCounts(const ClientState& state, const std::string& filterType)
{
    if (state.localIndex.facets.known)
    {
        if (filterType == "nam")
        {
            return state.localIndex.facets.namTagCounts;
        }

        if (filterType == "ir")
        {
            return state.localIndex.facets.irTagCounts;
        }

        return state.localIndex.facets.tagCounts;
    }

    auto items = LibraryItems(state);

    if (filterType == "nam" || filterType == "ir")
    {
        std::erase_if(items, [&filterType](const library_manager::Item& item) { return item.type != filterType; });
    }

    return library_manager::TagCounts(items);
}

int AggregatedTotalCount(const ClientState& state, const std::string& filterType)
{
    if (state.localIndex.facets.known)
    {
        int total = 0;

        for (const auto& entry : state.localIndex.facets.categories)
        {
            if (entry.count <= 0)
            {
                continue;
            }

            if (filterType.empty() || filterType == "all")
            {
                if (entry.resourceType == "nam" || entry.resourceType == "ir")
                {
                    total += entry.count;
                }
            }
            else if (entry.resourceType == filterType)
            {
                total += entry.count;
            }
        }

        return total;
    }

    auto items = LibraryItems(state);

    if (filterType == "nam" || filterType == "ir")
    {
        std::erase_if(items, [&filterType](const library_manager::Item& item) { return item.type != filterType; });
    }

    return static_cast<int>(items.size());
}

namespace
{
/// Parses an ISO-8601 UTC timestamp ("YYYY-MM-DDTHH:MM:SS...") into epoch milliseconds (0 on failure).
std::int64_t ParseIsoTimestampMs(const std::string& text)
{
    if (text.size() < 10)
    {
        return 0;
    }

    auto digits = [&](std::size_t pos, std::size_t len, int& out) -> bool {
        if (pos + len > text.size())
        {
            return false;
        }

        int value = 0;

        for (std::size_t i = 0; i < len; ++i)
        {
            const unsigned char c = static_cast<unsigned char>(text[pos + i]);

            if (c < '0' || c > '9')
            {
                return false;
            }

            value = value * 10 + (c - '0');
        }

        out = value;
        return true;
    };

    int year = 0, month = 0, day = 0, hour = 0, minute = 0, second = 0;

    if (!digits(0, 4, year) || text[4] != '-' || !digits(5, 2, month) || text[7] != '-' || !digits(8, 2, day))
    {
        return 0;
    }

    if (text.size() >= 19 && (text[10] == 'T' || text[10] == ' '))
    {
        (void)digits(11, 2, hour);
        (void)digits(14, 2, minute);
        (void)digits(17, 2, second);
    }

    std::tm tm{};
    tm.tm_year = year - 1900;
    tm.tm_mon = month - 1;
    tm.tm_mday = day;
    tm.tm_hour = hour;
    tm.tm_min = minute;
    tm.tm_sec = second;
#if defined(_WIN32)
    const std::time_t secs = _mkgmtime(&tm);
#else
    const std::time_t secs = timegm(&tm);
#endif
    return secs > 0 ? static_cast<std::int64_t>(secs) * 1000 : 0;
}

std::int64_t LibraryTimestampMs(const LibraryResource& r)
{
    for (const char* key : {"importedAt", "createdAt"})
    {
        const auto it = r.metadata.find(key);

        if (it != r.metadata.end() && it->is_string())
        {
            if (const auto ms = ParseIsoTimestampMs(it->get<std::string>()); ms > 0)
            {
                return ms;
            }
        }
    }

    return 0;
}
} // namespace

MergedAllRows MergeAllItems(const std::vector<library_manager::Item>& libraryItems,
                            const std::vector<ResourceFolderListing::File>& indexFiles, int indexTotal,
                            bool indexHasMore, const std::string& sort)
{
    std::unordered_set<std::string> libIds;
    std::unordered_set<std::string> libPaths;
    std::unordered_set<std::string> libHashes;
    libIds.reserve(libraryItems.size());
    libPaths.reserve(libraryItems.size());
    libHashes.reserve(libraryItems.size());

    for (const auto& item : libraryItems)
    {
        if (item.resource == nullptr)
        {
            continue;
        }

        const auto& r = *item.resource;

        if (!r.id.empty())
        {
            libIds.insert(r.id);
        }

        if (!r.filePath.empty())
        {
            libPaths.insert(ComparablePath(r.filePath));
        }

        if (const auto hash = ContentKey(r); !hash.empty())
        {
            libHashes.insert(item.type + ":" + hash);
        }
    }

    std::vector<std::size_t> libOrder;
    libOrder.reserve(libraryItems.size());

    for (std::size_t i = 0; i < libraryItems.size(); ++i)
    {
        if (libraryItems[i].resource != nullptr)
        {
            libOrder.push_back(i);
        }
    }

    std::vector<std::size_t> idxOrder;
    idxOrder.reserve(indexFiles.size());
    std::size_t dropped = 0;

    for (std::size_t j = 0; j < indexFiles.size(); ++j)
    {
        const auto& f = indexFiles[j];
        const bool dup = (!f.libraryId.empty() && libIds.count(f.libraryId) > 0) ||
                         (!f.path.empty() && libPaths.count(ComparablePath(f.path)) > 0) ||
                         (!f.contentHash.empty() && libHashes.count(f.resourceType + ":" + f.contentHash) > 0);

        if (dup)
        {
            ++dropped;
            continue;
        }

        idxOrder.push_back(j);
    }

    struct SortEntry
    {
        bool isLibrary = true;
        std::size_t index = 0;
        std::string name;
        std::string key;
        std::int64_t timestampMs = 0;
        std::int64_t sizeBytes = 0;
    };

    const auto makeLib = [&](std::size_t i) -> SortEntry {
        const auto& item = libraryItems[i];
        const auto& r = *item.resource;
        return {true,
                i,
                r.name.empty() ? r.id : r.name,
                "lib:" + item.type + ":" + r.id,
                sort == "recent" ? LibraryTimestampMs(r) : 0,
                static_cast<std::int64_t>(r.fileSizeBytes)};
    };
    const auto makeFile = [&](std::size_t j) -> SortEntry {
        const auto& f = indexFiles[j];
        // Defense-in-depth for unmigrated Windows wrapped FILETIME nanoseconds (`filetime_ns - 2^64`).
        const std::int64_t unixNs =
            f.mtimeNs < -1000000000000000000LL ? (f.mtimeNs + 6802270473709551616LL) : f.mtimeNs;
        return {false, j, ListedName(f), "file:" + f.path, unixNs / 1000000, f.sizeBytes};
    };

    std::vector<SortEntry> libSorted;
    libSorted.reserve(libOrder.size());

    for (const auto i : libOrder)
    {
        libSorted.push_back(makeLib(i));
    }

    std::vector<SortEntry> idxSorted;
    idxSorted.reserve(idxOrder.size());

    for (const auto j : idxOrder)
    {
        idxSorted.push_back(makeFile(j));
    }

    const auto less = [&sort](const SortEntry& a, const SortEntry& b) {
        if (sort == "recent" && a.timestampMs != b.timestampMs)
        {
            return a.timestampMs > b.timestampMs;
        }

        if (sort == "size" && a.sizeBytes != b.sizeBytes)
        {
            return a.sizeBytes > b.sizeBytes;
        }

        if (const int order = CompareNames(a.name, b.name); order != 0)
        {
            return order < 0;
        }

        if (a.isLibrary != b.isLibrary)
        {
            return a.isLibrary;
        }

        return a.key < b.key;
    };

    std::stable_sort(libSorted.begin(), libSorted.end(), less);
    std::stable_sort(idxSorted.begin(), idxSorted.end(), less);

    MergedAllRows out;
    out.order.reserve(libSorted.size() + idxSorted.size());
    std::size_t i = 0;
    std::size_t j = 0;

    while (i < libSorted.size() && j < idxSorted.size())
    {
        if (!less(idxSorted[j], libSorted[i]))
        {
            out.order.push_back({true, libSorted[i++].index});
        }
        else
        {
            out.order.push_back({false, idxSorted[j++].index});
        }
    }

    while (j < idxSorted.size())
    {
        out.order.push_back({false, idxSorted[j++].index});
    }

    if (!(indexHasMore && !idxSorted.empty()))
    {
        while (i < libSorted.size())
        {
            out.order.push_back({true, libSorted[i++].index});
        }
    }

    const std::size_t effectiveIndex = static_cast<std::size_t>(
        std::max<std::int64_t>(0, static_cast<std::int64_t>(indexTotal) - static_cast<std::int64_t>(dropped)));
    out.shown = libSorted.size() + effectiveIndex;
    out.hasMore = indexHasMore;
    return out;
}
} // namespace guitarfx::uiclient::models_irs
