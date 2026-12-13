// The folder half of ModelsIrs.h: the saved folders, paths compared and walked, the order a
// folder's files are listed in, and what the chain holds.

#include "uiclient/ModelsIrs.h"
#include "uiclient/NameOrder.h"

#include "uiclient/ResourceIndex.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <functional>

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
    const auto it = appSettings.find("resources.folderBrowser.roots");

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
        {"library", query.status == "inLibrary" ? "in" : (query.status == "notInLibrary" ? "notIn" : "")},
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
    return "Show more (" + Grouped(static_cast<std::int64_t>(shown)) + " of " +
           Grouped(static_cast<std::int64_t>(total)) + ")";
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
} // namespace guitarfx::uiclient::models_irs
