// Tones -> Local Folders tab: full-page content-aware local folder browser backed by
// LocalResourceIndex (SQLite). Shares clickable breadcrumbs, recursive / global index search,
// interactive Index Health chips (Duplicates, Missing, Offline + Remove Missing), Sort & Status
// filters, compact frequency-sorted tag bar + Manage Tags..., direct local tagging by content
// hash, bulk tag/import actions, rich FolderFileDetailsPanel, ACTIVE badge, and drag-to-chain.

#include "ui/library/ResourceBrowserParts.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/VirtualList.h"

#include "uiclient/FeatureFlags.h"
#include "uiclient/FolderToneLookup.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/Tone3000.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <map>
#include <set>
#include <string>
#include <vector>

namespace nanoq::ui
{
using namespace resource_browser;
using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;

namespace
{
constexpr const char* kDefaultContextKey = "default";

struct SavedRoot
{
    std::string id;
    std::string path;
    std::string label;
};

std::vector<SavedRoot> ReadSavedRoots(const nlohmann::json& appSettings)
{
    std::vector<SavedRoot> out;
    const auto it = appSettings.find(kRootsSetting);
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
        SavedRoot r;
        r.id = entry.value("id", std::string());
        r.path = entry.value("path", std::string());
        r.label = entry.value("label", std::string());
        if (r.label.empty())
        {
            r.label = r.path;
        }
        if (!r.id.empty() && !r.path.empty())
        {
            out.push_back(std::move(r));
        }
    }
    return out;
}

nlohmann::json SerializeSavedRoots(const std::vector<SavedRoot>& roots)
{
    nlohmann::json arr = nlohmann::json::array();
    for (const auto& r : roots)
    {
        arr.push_back({{"id", r.id}, {"path", r.path}, {"label", r.label}});
    }
    return arr;
}

std::string FolderBaseName(const std::string& path)
{
    auto p = path;
    while (p.size() > 1 && (p.back() == '/' || p.back() == '\\'))
    {
        p.pop_back();
    }
    const auto slash = p.find_last_of("/\\");
    return slash == std::string::npos ? p : p.substr(slash + 1);
}

std::string ParentDirOf(const std::string& path)
{
    const auto slash = path.find_last_of("/\\");
    return slash != std::string::npos && slash > 0 ? path.substr(0, slash) : std::string();
}

/// The category a folder file is filed under when it is added to the library: its own, else the
/// name of the folder it lies in (not the one being browsed: a search across folders lists files
/// of many), as the web UI's folderFilePayload.
std::string DefaultFolderCategory(const ResourceFolderListing::File& file)
{
    if (!file.category.empty())
    {
        return file.category;
    }

    const auto parent = FolderBaseName(ParentDirOf(file.path));
    return parent.empty() ? std::string("Folder") : parent;
}

std::string LowerAscii(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

std::vector<std::pair<std::string, std::string>> BreadcrumbSegments(const std::string& currentPath,
                                                                    const std::string& rootPath,
                                                                    const std::string& rootLabel)
{
    std::vector<std::pair<std::string, std::string>> out;
    if (currentPath.empty())
    {
        return out;
    }
    const char sep = currentPath.find('\\') != std::string::npos ? '\\' : '/';
    const auto normCur = ComparablePath(currentPath);
    const auto normRoot = rootPath.empty() ? std::string() : ComparablePath(rootPath);
    if (!normRoot.empty() && (normCur == normRoot || normCur.rfind(normRoot + "/", 0) == 0))
    {
        std::string cleanRoot = rootPath;
        while (cleanRoot.size() > 1 && (cleanRoot.back() == '/' || cleanRoot.back() == '\\'))
        {
            cleanRoot.pop_back();
        }
        out.emplace_back(rootLabel.empty() ? FolderBaseName(cleanRoot) : rootLabel, cleanRoot);
        if (normCur.size() > normRoot.size())
        {
            std::string rest = currentPath;
            std::replace(rest.begin(), rest.end(), '\\', '/');
            rest = rest.substr(std::min(rest.size(), normRoot.size()));
            while (!rest.empty() && rest.front() == '/')
            {
                rest.erase(rest.begin());
            }
            std::string acc = cleanRoot;
            std::size_t at = 0;
            while (at < rest.size())
            {
                const auto slash = rest.find('/', at);
                const auto part = rest.substr(at, slash == std::string::npos ? std::string::npos : slash - at);
                if (!part.empty())
                {
                    acc += sep + part;
                    out.emplace_back(part, acc);
                }
                if (slash == std::string::npos)
                {
                    break;
                }
                at = slash + 1;
            }
        }
        return out;
    }
    out.emplace_back(currentPath, currentPath);
    return out;
}

std::vector<std::string> SplitCsvTags(const std::string& raw)
{
    std::vector<std::string> out;
    std::string text = raw;
    std::replace(text.begin(), text.end(), ';', ',');
    std::size_t at = 0;
    while (at <= text.size())
    {
        const auto end = std::min(text.find(',', at), text.size());
        auto t = text.substr(at, end - at);
        while (!t.empty() && std::isspace(static_cast<unsigned char>(t.front()))) t.erase(t.begin());
        while (!t.empty() && std::isspace(static_cast<unsigned char>(t.back()))) t.pop_back();
        const bool have = std::any_of(out.begin(), out.end(), [&t](const std::string& o) {
            return LowerAscii(o) == LowerAscii(t); // "Clean" and "clean" are one tag
        });
        if (!t.empty() && !have)
        {
            out.push_back(std::move(t));
        }
        at = end + 1;
    }
    return out;
}
} // namespace

struct Shell::TonesFoldersState
{
    std::string activeRootId;
    std::string currentPath;
    std::string requestedPath;
    std::string typeFilter = "all";   // "all" | "nam" | "ir"
    std::string scope = "folder";     // "folder" | "subfolders" | "all"
    std::string sortMode = "name";    // "name" | "modified" | "size" | "library"
    std::string statusFilter = "all"; // "all" | "in-library" | "not-in-library" | "favorites" | "matched" | "duplicates" | "missing" | "offline"
    std::string query;
    std::set<std::string> activeTags;
    std::set<std::string> selectedPaths;
    std::set<std::string> pendingFavoritePaths;
    std::map<std::string, bool> groupToggles;
    std::string expandedDetailsPath;
    std::map<std::string, float> scrollPositions;
    std::map<std::string, std::string> lastVisitedChild;
    bool pendingRestoreScroll = false;
    bool initialized = false;
    std::uint64_t lookupVersion = 0;
    std::uint64_t indexQuerySeq = 0;
    std::shared_ptr<el::basic_input_box> searchBox;
    Ptr searchElement;
    std::shared_ptr<VirtualList> virtualList;
    std::string listKey; // what the list last showed: a rebuild of the same stays where it was scrolled
    float listWidth = 640.0f;

    [[nodiscard]] bool IsIndexedMode() const
    {
        return scope != "folder" || statusFilter == "duplicates" || statusFilter == "missing" ||
               statusFilter == "offline";
    }
};

std::string Shell::TonesFoldersSignature() const
{
    const auto& listing = mState.resourceFolder;
    std::string s = listing.path + "|" + listing.error + "|" + std::to_string(listing.dirs.size()) + "|" +
                    std::to_string(listing.files.size()) + "|" + std::to_string(static_cast<int>(StageWidth())) + "|";
    if (mTonesFolders)
    {
        s += mTonesFolders->activeRootId + "|" + mTonesFolders->typeFilter + "|" + mTonesFolders->scope + "|" +
             mTonesFolders->sortMode + "|" + mTonesFolders->statusFilter + "|" + mTonesFolders->query + "|" +
             mTonesFolders->expandedDetailsPath + "|" + std::to_string(mTonesFolders->lookupVersion) + "|" +
             std::to_string(mTonesFolders->groupToggles.size()) + "|" +
             std::to_string(mTonesFolders->selectedPaths.size()) + "|";
        for (const auto& t : mTonesFolders->activeTags)
        {
            s += t + ",";
        }
    }
    // A row's ACTIVE follows the chain, and the row being listened to is marked.
    s += "|" + std::to_string(ChainResourceStamp());
    if (mAudition)
    {
        s += "|a" + mAudition->current.resourceId + "|" + mAudition->current.filePath;
    }
    const auto roots = ReadSavedRoots(mState.appSettings);
    s += "|" + std::to_string(roots.size());
    if (const auto it = mState.appSettings.find(kDefaultLocationsSetting); it != mState.appSettings.end())
    {
        s += "|" + it->dump();
    }
    const auto& idx = mState.localIndex;
    s += "|" + std::to_string(idx.known) + ":" + std::to_string(idx.maintenanceAvailable) + ":" +
         std::to_string(idx.running) + ":" + std::to_string(idx.scanned) + ":" + std::to_string(idx.totalEntries) +
         ":" + std::to_string(idx.duplicateEntries) + ":" + std::to_string(idx.offlineLocations) + ":" +
         std::to_string(idx.missingLocations);
    s += "|" + mState.localIndexResults.requestId + ":" + std::to_string(mState.localIndexResults.files.size()) +
         ":" + std::to_string(mState.localIndexResults.tagCounts.size());

    // A row's "In Library", its star and its tags follow the library: a file starred or added
    // here shows it as soon as the library has it.
    for (const char* type : {"nam", "ir"})
    {
        std::size_t stamp = 0;

        if (const auto it = mState.resources.find(type); it != mState.resources.end())
        {
            stamp = it->second.size();

            for (const auto& r : it->second)
            {
                stamp = stamp * 31 + r.name.size() + r.category.size() + r.tags.size();
            }
        }

        s += "|" + std::to_string(stamp);
    }

    if (const auto it = mState.appSettings.find("resources.favorites"); it != mState.appSettings.end())
    {
        s += "|" + std::to_string(std::hash<std::string>{}(it->dump()));
    }

    if (mTonesFolders)
    {
        s += "|" + std::to_string(mTonesFolders->pendingFavoritePaths.size());
    }

    return s;
}

void Shell::OnTonesFoldersUpdated()
{
    if (!mTonesFolders)
    {
        mTonesFolders = std::make_shared<TonesFoldersState>();
    }

    auto& st = *mTonesFolders;

    if (!mState.pickedResourceFolder.empty())
    {
        const std::string picked = mState.pickedResourceFolder;
        mState.pickedResourceFolder.clear();
        auto roots = ReadSavedRoots(mState.appSettings);
        const auto normPicked = ComparablePath(picked);
        std::string rootId;
        for (const auto& r : roots)
        {
            if (ComparablePath(r.path) == normPicked)
            {
                rootId = r.id;
                break;
            }
        }
        if (rootId.empty())
        {
            rootId = "root-" + std::to_string(std::hash<std::string>{}(normPicked));
            roots.push_back({rootId, picked, FolderBaseName(picked)});
            mSession.Commands().SetSetting(kRootsSetting, SerializeSavedRoots(roots));
        }
        st.activeRootId = rootId;
        st.currentPath = picked;
        st.requestedPath = picked;
        st.scope = "folder";
        mSession.Commands().SetSetting(kActiveRootSetting, rootId);
        mSession.Commands().ListResourceFolder(picked);
        Mark(kPage);
        return;
    }

    if (!mState.resourceFolder.path.empty())
    {
        st.currentPath = mState.resourceFolder.path;
    }

    Mark(kPage);
}

Ptr Shell::BuildTonesFolders()
{
    if (!mTonesFolders)
    {
        mTonesFolders = std::make_shared<TonesFoldersState>();
    }

    auto& st = *mTonesFolders;

    // Resolve any pending favourites queued when starring an un-imported local file.
    if (!st.pendingFavoritePaths.empty())
    {
        for (auto it = st.pendingFavoritePaths.begin(); it != st.pendingFavoritePaths.end();)
        {
            std::string foundId;
            for (const char* t : {"nam", "ir"})
            {
                if (const auto resIt = mState.resources.find(t); resIt != mState.resources.end())
                {
                    for (const auto& r : resIt->second)
                    {
                        if (!r.filePath.empty() && ComparablePath(r.filePath) == *it)
                        {
                            foundId = r.id;
                            break;
                        }
                    }
                }
                if (!foundId.empty())
                {
                    break;
                }
            }
            if (!foundId.empty())
            {
                mSession.Commands().SetResourceFavorite(foundId, true);
                it = st.pendingFavoritePaths.erase(it);
            }
            else
            {
                ++it;
            }
        }
    }

    const auto roots = ReadSavedRoots(mState.appSettings);

    // Resolve default folder for the "default" role if saved.
    std::string defaultRootId;
    std::string defaultPath;
    if (const auto it = mState.appSettings.find(kDefaultLocationsSetting);
        it != mState.appSettings.end() && it->is_object())
    {
        if (const auto loc = it->find(kDefaultContextKey); loc != it->end() && loc->is_object())
        {
            const std::string rid = loc->value("rootId", std::string());
            const std::string p = loc->value("path", std::string());
            for (const auto& r : roots)
            {
                if (r.id == rid && IsPathWithinRoot(p, r.path))
                {
                    defaultRootId = rid;
                    defaultPath = p;
                    break;
                }
            }
        }
    }

    if (!st.initialized)
    {
        st.initialized = true;
        st.activeRootId =
            !defaultRootId.empty() ? defaultRootId : mState.appSettings.value(kActiveRootSetting, std::string());
        std::string startPath = defaultPath;
        const SavedRoot* active = nullptr;
        for (const auto& r : roots)
        {
            if (r.id == st.activeRootId)
            {
                active = &r;
                break;
            }
        }
        if (!active && !roots.empty())
        {
            active = &roots.front();
            st.activeRootId = active->id;
        }
        if (active)
        {
            if (startPath.empty())
            {
                startPath = active->path;
            }
            st.currentPath = startPath;
            if (ComparablePath(mState.resourceFolder.path) != ComparablePath(startPath))
            {
                st.requestedPath = startPath;
                mSession.Commands().ListResourceFolder(startPath);
            }
        }
        mSession.Commands().GetLocalIndexStatus();
    }

    const SavedRoot* activeRoot = nullptr;
    for (const auto& r : roots)
    {
        if (r.id == st.activeRootId)
        {
            activeRoot = &r;
            break;
        }
    }
    if (!activeRoot && !roots.empty())
    {
        activeRoot = &roots.front();
        st.activeRootId = activeRoot->id;
    }

    const float padX = mWide ? 24.0f : 10.0f;
    const float listWidth = std::max(280.0f, StageWidth() - padX * 2.0f - 16.0f);
    st.listWidth = listWidth;

    const auto sendIndexedQuery = [this, &st] {
        nlohmann::json tagsJson = nlohmann::json::array();
        for (const auto& t : st.activeTags)
        {
            tagsJson.push_back(t);
        }
        const std::string folderPath =
            (st.scope == "subfolders" || st.scope == "folder")
                ? (!mState.resourceFolder.path.empty() ? mState.resourceFolder.path : st.currentPath)
                : std::string();
        mSession.Commands().QueryLocalIndex({
            {"requestId", std::to_string(++st.indexQuerySeq)},
            {"scope", st.scope == "folder" ? "subfolders" : st.scope},
            {"folderPath", folderPath},
            {"query", st.query},
            {"resourceType", st.typeFilter == "all" ? "" : st.typeFilter},
            {"status", (st.statusFilter == "missing" || st.statusFilter == "offline") ? st.statusFilter : ""},
            {"duplicatesOnly", st.statusFilter == "duplicates"},
            {"tags", std::move(tagsJson)},
            {"limit", 400},
        });
    };

    const auto saveScroll = [&st, this] {
        if (st.virtualList && !mState.resourceFolder.path.empty() && !st.IsIndexedMode())
        {
            st.scrollPositions[ComparablePath(mState.resourceFolder.path)] = st.virtualList->Scrolled();
        }
    };

    const auto navigateTo = [this, &st, saveScroll](const std::string& path, bool restoreScroll) {
        if (path.empty())
        {
            return;
        }
        saveScroll();
        st.scope = "folder";
        if (st.statusFilter == "duplicates" || st.statusFilter == "missing" || st.statusFilter == "offline")
        {
            st.statusFilter = "all";
        }
        st.pendingRestoreScroll = restoreScroll;
        st.currentPath = path;
        st.requestedPath = path;
        st.expandedDetailsPath.clear();
        mSession.Commands().ListResourceFolder(path);
        Mark(kPage);
    };

    // ── Row 1 Toolbar: root selector, remove, add, type, scope, status, sort, search ──
    auto rootBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    rootBtn->Size(165, 30).Label(activeRoot ? activeRoot->label : "No folder selected", 11.0f).Caret(true);
    rootBtn->AccessName("Saved folders");
    rootBtn->onClick = [this, roots, &st, navigateTo, b = rootBtn.get()] {
        std::vector<MenuItem> items;
        for (const auto& r : roots)
        {
            items.push_back({r.label, r.id == st.activeRootId, false, [this, r, &st, navigateTo] {
                                 st.activeRootId = r.id;
                                 mSession.Commands().SetSetting(kActiveRootSetting, r.id);
                                 navigateTo(r.path, false);
                             }});
        }
        if (items.empty())
        {
            items.push_back({"No saved folders", false, true, {}});
        }
        OpenDropdown(b->Bounds(), std::move(items), std::max(200.0f, b->Bounds().width()));
    };

    auto removeBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-trash", IconButton::Look::Boxed);
    removeBtn->Size(30, 30).IconSize(14).AccessName("Remove folder");
    removeBtn->Disabled(activeRoot == nullptr);
    if (activeRoot)
    {
        const auto removedRoot = *activeRoot;
        removeBtn->onClick = [this, removedRoot, roots, &st, navigateTo] {
            OpenConfirm(
                "Remove Folder",
                "Remove \"" + removedRoot.label + "\" from saved folders? Your files on disk stay untouched.",
                "Remove", [this, removedRoot, roots, &st, navigateTo] {
                    std::vector<SavedRoot> next;
                    for (const auto& r : roots)
                    {
                        if (r.id != removedRoot.id)
                        {
                            next.push_back(r);
                        }
                    }
                    mSession.Commands().SetSetting(kRootsSetting, SerializeSavedRoots(next));

                    // Prune default & last location entries pointing into the removed root.
                    for (const char* settingKey : {kDefaultLocationsSetting, kLastLocationsSetting})
                    {
                        if (const auto it = mState.appSettings.find(settingKey);
                            it != mState.appSettings.end() && it->is_object())
                        {
                            nlohmann::json pruned = nlohmann::json::object();
                            bool changed = false;
                            for (const auto& [k, v] : it->items())
                            {
                                if (v.is_object() && v.value("rootId", std::string()) == removedRoot.id)
                                {
                                    changed = true;
                                }
                                else
                                {
                                    pruned[k] = v;
                                }
                            }
                            if (changed)
                            {
                                mSession.Commands().SetSetting(settingKey, std::move(pruned));
                            }
                        }
                    }

                    if (!next.empty())
                    {
                        st.activeRootId = next.front().id;
                        mSession.Commands().SetSetting(kActiveRootSetting, st.activeRootId);
                        navigateTo(next.front().path, false);
                    }
                    else
                    {
                        st.activeRootId.clear();
                        st.currentPath.clear();
                        mSession.Commands().SetSetting(kActiveRootSetting, "");
                        Mark(kPage);
                    }
                });
        };
    }

    auto addBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    addBtn->Size(100, 30).Label("Add Folder\xE2\x80\xA6", 11.0f);
    addBtn->AccessName("Add folder");
    addBtn->onClick = [this] { mSession.Commands().BrowseResourceFolder(); };

    const auto makeChooser = [this, &st, sendIndexedQuery](
                                 const char* accessName, float width,
                                 std::vector<std::pair<std::string, std::string>> choices, std::string* target,
                                 bool triggersIndexQuery) {
        std::string currentLabel = choices.empty() ? "" : choices.front().first;
        for (const auto& [lbl, val] : choices)
        {
            if (*target == val)
            {
                currentLabel = lbl;
                break;
            }
        }
        auto btn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        btn->Size(width, 30).Label(currentLabel, 11.0f).Caret(true);
        btn->AccessName(accessName);
        btn->onClick = [this, &st, sendIndexedQuery, choices, target, triggersIndexQuery, b = btn.get()] {
            std::vector<MenuItem> items;
            for (const auto& [lbl, val] : choices)
            {
                items.push_back({lbl, *target == val, false, [this, &st, sendIndexedQuery, target, val, triggersIndexQuery] {
                                     *target = val;
                                     if (triggersIndexQuery && st.IsIndexedMode())
                                     {
                                         sendIndexedQuery();
                                     }
                                     Mark(kPage);
                                 }});
            }
            OpenDropdown(b->Bounds(), std::move(items), std::max(150.0f, b->Bounds().width()));
        };
        return btn;
    };

    auto typeBtn = makeChooser("Resource type", 96, {{"All Files", "all"}, {"NAM", "nam"}, {"IRs", "ir"}},
                               &st.typeFilter, true);
    auto scopeBtn = makeChooser("Search scope", 118,
                                {{"This folder", "folder"}, {"All subfolders", "subfolders"}, {"All folders", "all"}},
                                &st.scope, true);
    auto statusBtn = makeChooser("Status filter", 112,
                                 {{"All Status", "all"},
                                  {"In Library", "in-library"},
                                  {"Not in Library", "not-in-library"},
                                  {"\xE2\x98\x85 Favourites", "favorites"},
                                  {"Matched", "matched"},
                                  {"Duplicates", "duplicates"},
                                  {"Missing", "missing"},
                                  {"Offline", "offline"}},
                                 &st.statusFilter, true);
    auto sortBtn = makeChooser("Sort files", 112,
                               {{"Sort: Name", "name"},
                                {"Sort: Modified", "modified"},
                                {"Sort: Size", "size"},
                                {"Sort: In Library", "library"}},
                               &st.sortMode, false);

    if (!st.searchBox)
    {
        auto [element, box] = el::input_box("Filter name, tags, gear, creator\xE2\x80\xA6", Font(Weight::Regular), 1.0f);
        st.searchBox = box;
        st.searchElement = el::share(std::move(element));
        st.searchBox->on_text = [this, &st, sendIndexedQuery](std::string_view typed) {
            st.query = std::string(typed);
            if (st.IsIndexedMode())
            {
                sendIndexedQuery();
            }
            Mark(kPage);
        };
    }
    auto search = Over(PadXY(10, 0, Middle(st.searchElement)), el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));

    Ptr toolbar;
    if (listWidth < 920.0f)
    {
        toolbar = Col({FixedHeight(32, Row({Middle(rootBtn), HGap(6), Middle(removeBtn), HGap(6), Middle(addBtn),
                                            HGap(8), Stretch(search, 1.0)})),
                       VGap(6),
                       FixedHeight(30, Row({Middle(typeBtn), HGap(6), Middle(scopeBtn), HGap(6), Middle(statusBtn),
                                            HGap(6), Middle(sortBtn), Stretch()}))});
    }
    else
    {
        toolbar = FixedHeight(32, Row({Middle(rootBtn), HGap(6), Middle(removeBtn), HGap(6), Middle(addBtn), HGap(6),
                                       Middle(typeBtn), HGap(6), Middle(scopeBtn), HGap(6), Middle(statusBtn), HGap(6),
                                       Middle(sortBtn), HGap(8), Stretch(search, 1.0)}));
    }

    // ── Active chain set for ACTIVE badge ──
    std::set<std::string> activeChainKeys;
    std::set<std::string> activeChainPaths;
    if (mState.activePreset)
    {
        const auto scanGraph = [&](const guitarfx::SignalGraph& graph) {
            for (const auto& node : graph.nodes)
            {
                for (const auto& ref : node.resources)
                {
                    if (!ref.resourceId.empty())
                    {
                        activeChainKeys.insert(ref.resourceType + ":" + ref.resourceId);
                    }
                    if (!ref.filePath.empty())
                    {
                        activeChainPaths.insert(ComparablePath(guitarfx::util::PathToUtf8(ref.filePath)));
                    }
                }
            }
        };
        scanGraph(mState.activePreset->graph);
    }

    const auto findLibraryEntry = [this](const ResourceFolderListing::File& file) -> const LibraryResource* {
        const auto norm = ComparablePath(file.path);
        const auto it = mState.resources.find(file.resourceType);
        if (it == mState.resources.end())
        {
            return nullptr;
        }
        for (const auto& r : it->second)
        {
            if (!r.filePath.empty() && ComparablePath(r.filePath) == norm)
            {
                return &r;
            }
            if (!file.libraryId.empty() && r.id == file.libraryId)
            {
                return &r;
            }
        }
        return nullptr;
    };

    // ── Filter, tag counts & sort ──
    const auto& listing = mState.resourceFolder;
    const bool indexedMode = st.IsIndexedMode();
    const std::string qLower = LowerAscii(st.query);
    auto& folderLookup = mSession.FolderLookup();

    const auto& sourceFiles = indexedMode ? mState.localIndexResults.files : listing.files;
    std::map<std::string, int> tagCountMap;
    std::vector<ResourceFolderListing::File> listedFiles;

    for (const auto& file : sourceFiles)
    {
        if (st.typeFilter != "all" && file.resourceType != st.typeFilter)
        {
            continue;
        }
        const auto* existing = findLibraryEntry(file);
        const auto* toneDetails = folderLookup.DetailsFor(file);
        const auto fileTags = FolderFileTags(file, existing);

        if (!indexedMode && !qLower.empty())
        {
            std::string hay = file.name + " " + file.displayName + " " + file.category + " " + file.path;
            for (const auto& t : fileTags) hay += " " + t;
            if (file.metadata.is_object())
            {
                for (const char* k : {"namName", "gearMake", "gearModel", "toneType", "creatorName", "authorUsername"})
                {
                    if (file.metadata.contains(k) && file.metadata[k].is_string())
                    {
                        hay += " " + file.metadata[k].get<std::string>();
                    }
                }
            }
            if (toneDetails && toneDetails->is_object())
            {
                for (const char* k : {"toneTitle", "creatorName", "authorUsername", "gear"})
                {
                    if (toneDetails->contains(k) && (*toneDetails)[k].is_string())
                    {
                        hay += " " + (*toneDetails)[k].get<std::string>();
                    }
                }
            }
            if (LowerAscii(hay).find(qLower) == std::string::npos)
            {
                continue;
            }
        }

        const bool inLib = existing != nullptr || file.inLibrary;
        const std::string libId = existing ? existing->id : file.libraryId;
        if (st.statusFilter == "in-library" && !inLib) continue;
        if (st.statusFilter == "not-in-library" && inLib) continue;
        if (st.statusFilter == "favorites" && (libId.empty() || !IsResourceFavorite(mState, libId))) continue;
        if (st.statusFilter == "matched" && toneDetails == nullptr &&
            !(file.externalMetadata.is_object() && file.externalMetadata.contains("toneId")))
            continue;
        if (st.statusFilter == "duplicates" && file.duplicateCount <= 1) continue;
        if (st.statusFilter == "missing" && file.indexStatus != "missing") continue;
        if (st.statusFilter == "offline" && file.indexStatus != "offline") continue;

        for (const auto& t : fileTags)
        {
            ++tagCountMap[t];
        }

        if (!indexedMode && !st.activeTags.empty())
        {
            bool allMatch = true;
            for (const auto& wanted : st.activeTags)
            {
                if (std::find(fileTags.begin(), fileTags.end(), wanted) == fileTags.end())
                {
                    allMatch = false;
                    break;
                }
            }
            if (!allMatch)
            {
                continue;
            }
        }

        listedFiles.push_back(file);
    }

    // Sort listed files according to st.sortMode.
    std::stable_sort(listedFiles.begin(), listedFiles.end(),
                     [&st, &findLibraryEntry](const ResourceFolderListing::File& a,
                                              const ResourceFolderListing::File& b) {
                         if (st.sortMode == "modified")
                         {
                             if (a.mtimeNs != b.mtimeNs) return a.mtimeNs > b.mtimeNs;
                         }
                         else if (st.sortMode == "size")
                         {
                             if (a.sizeBytes != b.sizeBytes) return a.sizeBytes > b.sizeBytes;
                         }
                         else if (st.sortMode == "library")
                         {
                             const bool al = findLibraryEntry(a) != nullptr || a.inLibrary;
                             const bool bl = findLibraryEntry(b) != nullptr || b.inLibrary;
                             if (al != bl) return al;
                         }
                         const auto na = LowerAscii(a.displayName.empty() ? a.name : a.displayName);
                         const auto nb = LowerAscii(b.displayName.empty() ? b.name : b.displayName);
                         return na < nb;
                     });

    std::vector<std::pair<std::string, int>> tagCounts;
    if (indexedMode && !mState.localIndexResults.tagCounts.empty())
    {
        tagCounts = mState.localIndexResults.tagCounts;
    }
    else
    {
        tagCounts.assign(tagCountMap.begin(), tagCountMap.end());
        std::sort(tagCounts.begin(), tagCounts.end(), [](const auto& a, const auto& b) {
            if (a.second != b.second) return a.second > b.second;
            return LowerAscii(a.first) < LowerAscii(b.first);
        });
    }

    // ── Row 2: Breadcrumb row (Up, Go Default, Set Default, clickable segments, Look up details) ──
    const bool atRoot =
        activeRoot == nullptr || listing.parent.empty() || ComparablePath(listing.path) == ComparablePath(activeRoot->path);
    auto upBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-up", IconButton::Look::Boxed);
    upBtn->Size(28, 26).IconSize(13).Disabled(atRoot);
    upBtn->AccessName("Up one level");
    if (!atRoot)
    {
        const std::string parentPath = listing.parent;
        const std::string curPath = listing.path;
        upBtn->onClick = [&st, navigateTo, parentPath, curPath] {
            st.lastVisitedChild[ComparablePath(parentPath)] = ComparablePath(curPath);
            navigateTo(parentPath, true);
        };
    }

    const std::string curPath = !listing.path.empty() ? listing.path : st.currentPath;
    const bool isCurrentDefault =
        !defaultPath.empty() && !curPath.empty() && ComparablePath(defaultPath) == ComparablePath(curPath);
    auto setDefaultBtn = std::make_shared<Button>(
        mTheme, isCurrentDefault ? "\xE2\x98\x85 Default" : "\xE2\x98\x86 Set default",
        [this, activeRoot, curPath, isCurrentDefault] {
            if (!activeRoot || curPath.empty()) return;
            nlohmann::json defaults = mState.appSettings.value(kDefaultLocationsSetting, nlohmann::json::object());
            if (!defaults.is_object()) defaults = nlohmann::json::object();
            if (isCurrentDefault)
            {
                defaults.erase(kDefaultContextKey);
                ShowToast("Default folder cleared", "Cleared default folder for Resources.", false);
            }
            else
            {
                defaults[kDefaultContextKey] = {{"rootId", activeRoot->id}, {"path", curPath}};
                ShowToast("Default folder set", curPath + " is now the default folder.", false);
            }
            mSession.Commands().SetSetting(kDefaultLocationsSetting, defaults);
            Mark(kPage);
        },
        Button::Style::Flat);
    setDefaultBtn->Selected(isCurrentDefault).TextSize(10.5f);

    std::vector<Ptr> crumbCells{Middle(upBtn), HGap(4)};
    if (!defaultPath.empty() && !isCurrentDefault)
    {
        auto goDefaultBtn = std::make_shared<Button>(
            mTheme, "Default",
            [this, &st, defaultRootId, defaultPath, navigateTo] {
                if (defaultRootId != st.activeRootId)
                {
                    st.activeRootId = defaultRootId;
                    mSession.Commands().SetSetting(kActiveRootSetting, defaultRootId);
                }
                navigateTo(defaultPath, false);
            },
            Button::Style::Flat);
        goDefaultBtn->TextSize(10.5f);
        goDefaultBtn->Tooltip("Go to default folder: " + defaultPath);
        crumbCells.push_back(Middle(goDefaultBtn));
        crumbCells.push_back(HGap(4));
    }
    crumbCells.push_back(Middle(setDefaultBtn));
    crumbCells.push_back(HGap(8));

    // Clickable breadcrumb segments.
    const auto segments =
        BreadcrumbSegments(curPath, activeRoot ? activeRoot->path : "", activeRoot ? activeRoot->label : "");
    if (segments.empty())
    {
        auto none = std::make_shared<Text>(mTheme, "No folder open", 11.5f);
        none->Colour(mTheme.TextSecondary());
        crumbCells.push_back(Middle(none));
    }
    else
    {
        std::vector<Ptr> segRow;
        for (std::size_t i = 0; i < segments.size(); ++i)
        {
            if (i > 0)
            {
                // Its own width: in a scroller a text that takes what is left is given nothing.
                auto sep = std::make_shared<Text>(mTheme, "\xE2\x80\xBA", 12.0f);
                sep->Colour(mTheme.TextMuted()).Fixed(true);
                segRow.push_back(HGap(2));
                segRow.push_back(Middle(sep));
                segRow.push_back(HGap(2));
            }
            const bool isLast = (i + 1 == segments.size()) && !indexedMode;
            if (isLast)
            {
                auto cur = std::make_shared<Text>(mTheme, segments[i].first, 11.5f, Weight::SemiBold);
                cur->Colour(mTheme.Text()).Fixed(true);
                segRow.push_back(HGap(6));
                segRow.push_back(Middle(cur));
            }
            else
            {
                auto btn = std::make_shared<Button>(
                    mTheme, segments[i].first, [navigateTo, path = segments[i].second] { navigateTo(path, false); },
                    Button::Style::Flat);
                btn->TextSize(11.0f);
                btn->Tooltip(segments[i].second);
                segRow.push_back(Middle(btn));
            }
        }
        // A path too long for the row scrolls, and starts at its end: the open folder is the
        // last thing cut, not the first.
        auto trail = MakeScroller(Tight(segRow), el::no_vscroll | el::no_scrollbars);
        trail->halign(1.0);
        crumbCells.push_back(Stretch(Expand(trail), 1.0));
    }

    Ptr lookupCell;
    if (IsFeatureEnabled(mState, Feature::Tone3000) && !listedFiles.empty())
    {
        const auto pending = std::count_if(
            listedFiles.begin(), listedFiles.end(),
            [&folderLookup](const ResourceFolderListing::File& f) { return folderLookup.NeedsLookup(f); });
        if (folderLookup.Running() || pending > 0)
        {
            const auto batch = std::min<std::size_t>(static_cast<std::size_t>(pending), FolderToneLookup::kBatch);
            const std::string btnLabel =
                folderLookup.Running()
                    ? ("Looking up " + std::to_string(std::min(folderLookup.Done() + 1, folderLookup.Total())) +
                       " of " + std::to_string(folderLookup.Total()) + "\xE2\x80\xA6")
                    : ("Look up details (" + std::to_string(batch) + " of " + std::to_string(pending) + ")");
            auto lookupBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            lookupBtn->Size(168, 26).Label(btnLabel, 10.5f).Disabled(folderLookup.Running());
            lookupBtn->Tooltip("Find out who made the files listed here and which tone they belong to, ten files at a time");
            lookupBtn->onClick = [this, listedFiles, alive = std::weak_ptr<bool>(mAlive)] {
                auto& lookup = mSession.FolderLookup();
                if (lookup.Running()) return;
                const auto onProgress = [this, alive] {
                    if (!alive.lock()) return;
                    if (mTonesFolders) ++mTonesFolders->lookupVersion;
                    Mark(kPage);
                };
                lookup.Start(listedFiles, onProgress, [this, onProgress, alive](const FolderToneLookup::Summary& summary) {
                    if (!alive.lock()) return;
                    onProgress();
                    if (!summary.error.empty())
                    {
                        ShowToast("Lookup failed", summary.error, true);
                        return;
                    }
                    if (summary.looked == 0) return;
                    const std::string more =
                        summary.remaining > 0
                            ? " Look up again for the next " +
                                  std::to_string(std::min(summary.remaining, FolderToneLookup::kBatch)) + "."
                            : std::string();
                    ShowToast(summary.found > 0 ? "Details found" : "No details found",
                              std::to_string(summary.found) + " of " + std::to_string(summary.looked) +
                                  (summary.looked == 1 ? " file" : " files") + " matched a published tone." + more,
                              false);
                });
            };
            lookupCell = Middle(lookupBtn);
        }
    }

    // ── Row 3: Compact frequency-sorted tag bar + Manage Tags... ──
    const auto openFolderTagManager = [this, &st, tagCounts, sendIndexedQuery] {
        TagManagerAdapter adapter;
        adapter.title = "Manage Local Folder Tags";
        adapter.subtitle = "Tags are persisted by content hash in your Local Index and stay synced with Resource Library.";
        adapter.getTagCounts = [tagCounts] { return tagCounts; };
        adapter.isFilterActive = [&st](const std::string& tag) { return st.activeTags.count(tag) > 0; };
        adapter.isBuiltInTag = [](const std::string&) { return false; };
        adapter.onToggleFilter = [this, &st, sendIndexedQuery](const std::string& tag) {
            if (st.activeTags.count(tag)) st.activeTags.erase(tag);
            else st.activeTags.insert(tag);
            if (st.IsIndexedMode()) sendIndexedQuery();
            Mark(kPage);
        };
        adapter.onClearFilters = [this, &st, sendIndexedQuery] {
            st.activeTags.clear();
            if (st.IsIndexedMode()) sendIndexedQuery();
            Mark(kPage);
        };
        adapter.onRenameTag = [this, &st, sendIndexedQuery](const std::string& oldTag, const std::string& newTag) {
            mSession.Commands().BatchUpdateLocalIndexEntries(
                {{"renameTag", {{"from", oldTag}, {"to", newTag}}}, {"syncResourceLibrary", true}});
            if (st.activeTags.erase(oldTag) > 0) st.activeTags.insert(newTag);
            ShowToast("Tag updated", "Renamed \"" + oldTag + "\" \xE2\x86\x92 \"" + newTag + "\".", false);
            if (st.IsIndexedMode()) sendIndexedQuery();
            else if (!mState.resourceFolder.path.empty()) mSession.Commands().ListResourceFolder(mState.resourceFolder.path);
            Mark(kPage);
        };
        adapter.onDeleteTag = [this, &st, sendIndexedQuery](const std::string& tag) {
            mSession.Commands().BatchUpdateLocalIndexEntries({{"deleteTag", tag}, {"syncResourceLibrary", true}});
            st.activeTags.erase(tag);
            ShowToast("Tag deleted", "Removed \"" + tag + "\" from indexed local files.", false);
            if (st.IsIndexedMode()) sendIndexedQuery();
            else if (!mState.resourceFolder.path.empty()) mSession.Commands().ListResourceFolder(mState.resourceFolder.path);
            Mark(kPage);
        };
        OpenTagManagerDialog(std::move(adapter));
    };

    Ptr tagBar;
    if (!tagCounts.empty() || !st.activeTags.empty())
    {
        const auto chip = [this, &st, sendIndexedQuery](const std::string& label, bool on, std::function<void()> act,
                                                        const std::string& tooltip = {}) {
            auto c = std::make_shared<Button>(
                mTheme, label,
                [this, &st, sendIndexedQuery, act] {
                    act();
                    if (st.IsIndexedMode()) sendIndexedQuery();
                    Mark(kPage);
                },
                Button::Style::Flat);
            c->Selected(on).TextSize(10.5f);
            if (!tooltip.empty()) c->Tooltip(tooltip);
            return c;
        };
        std::vector<Ptr> chips{chip("All Tags", st.activeTags.empty(), [&st] { st.activeTags.clear(); })};
        constexpr std::size_t kMaxInline = 12;
        std::size_t added = 0;
        for (const auto& [t, count] : tagCounts)
        {
            if (added >= kMaxInline && st.activeTags.count(t) == 0) continue;
            ++added;
            const bool on = st.activeTags.count(t) > 0;
            chips.push_back(HGap(2));
            chips.push_back(chip(
                lm::TruncateTagLabel(t) + " (" + std::to_string(count) + ")", on,
                [&st, t, on] {
                    if (on) st.activeTags.erase(t);
                    else st.activeTags.insert(t);
                },
                t));
        }
        if (tagCounts.size() > kMaxInline)
        {
            chips.push_back(HGap(4));
            chips.push_back(chip("+" + std::to_string(tagCounts.size() - kMaxInline) + " more\xE2\x80\xA6", false,
                                 openFolderTagManager, "Manage all local folder tags"));
        }
        if (!st.activeTags.empty())
        {
            chips.push_back(HGap(2));
            chips.push_back(chip("Clear", false, [&st] { st.activeTags.clear(); }));
        }
        chips.push_back(HGap(6));
        auto manageBtn = std::make_shared<Button>(mTheme, "Manage Tags\xE2\x80\xA6", openFolderTagManager, Button::Style::Flat);
        manageBtn->TextSize(10.5f);
        chips.push_back(manageBtn);
        tagBar = FixedHeight(26, HScroll(Row(std::move(chips))));
    }

    // Prune stale selections not in current visible list.
    std::set<std::string> visiblePathSet;
    for (const auto& f : listedFiles) visiblePathSet.insert(f.path);
    for (auto it = st.selectedPaths.begin(); it != st.selectedPaths.end();)
    {
        if (visiblePathSet.count(*it) == 0) it = st.selectedPaths.erase(it);
        else ++it;
    }

    // ── Row 4 (optional): Bulk Action Bar ──
    Ptr bulkBar;
    if (!st.selectedPaths.empty())
    {
        std::vector<ResourceFolderListing::File> selectedFiles;
        for (const auto& f : listedFiles)
        {
            if (st.selectedPaths.count(f.path) > 0) selectedFiles.push_back(f);
        }
        if (!selectedFiles.empty())
        {
            auto countLbl = std::make_shared<Text>(
                mTheme, std::to_string(selectedFiles.size()) + " selected", 11.0f, Weight::SemiBold);
            auto addTagBtn = std::make_shared<Button>(
                mTheme, "Add Tag\xE2\x80\xA6",
                [this, &st, selectedFiles, sendIndexedQuery, findLibraryEntry] {
                    PromptOptions opts;
                    opts.placeholder = "Tag(s), comma-separated";

                    // What suits the most of the files ticked, from their names and folders.
                    std::vector<lm::TagSuggestionSubject> subjects;
                    for (const auto& f : selectedFiles)
                    {
                        lm::TagSuggestionSubject subject;
                        subject.name = !f.displayName.empty() ? f.displayName : FolderFileDisplayName(f);
                        subject.folder = FolderBaseName(ParentDirOf(f.path));
                        subject.tags = FolderFileTags(f, findLibraryEntry(f));
                        subjects.push_back(std::move(subject));
                    }
                    opts.suggestedTags = lm::SuggestTagsForMany(subjects, lm::KnownTags(mState));
                    PostPrompt("Add tags to " + std::to_string(selectedFiles.size()) + " local files", "", "Add", opts,
                               [this, &st, selectedFiles, sendIndexedQuery](const std::string& entered) {
                                   const auto tags = SplitCsvTags(entered);
                                   if (tags.empty()) return;
                                   nlohmann::json updates = nlohmann::json::array();
                                   for (const auto& f : selectedFiles)
                                   {
                                       updates.push_back({{"entryId", f.indexEntryId},
                                                          {"filePath", f.path},
                                                          {"resourceType", f.resourceType},
                                                          {"addTags", tags}});
                                   }
                                   mSession.Commands().BatchUpdateLocalIndexEntries(
                                       {{"updates", std::move(updates)}, {"syncResourceLibrary", true}});
                                   ShowToast("Tags added",
                                             "Tagged " + std::to_string(selectedFiles.size()) + " local files.", false);
                                   if (st.IsIndexedMode()) sendIndexedQuery();
                                   else if (!mState.resourceFolder.path.empty())
                                       mSession.Commands().ListResourceFolder(mState.resourceFolder.path);
                               });
                },
                Button::Style::Flat);
            addTagBtn->TextSize(10.5f);

            auto remTagBtn = std::make_shared<Button>(
                mTheme, "Remove Tag\xE2\x80\xA6",
                [this, &st, selectedFiles, sendIndexedQuery] {
                    PromptOptions opts;
                    opts.placeholder = "Tag(s) to remove";
                    PostPrompt("Remove tags from " + std::to_string(selectedFiles.size()) + " local files", "",
                               "Remove", opts, [this, &st, selectedFiles, sendIndexedQuery](const std::string& entered) {
                                   const auto tags = SplitCsvTags(entered);
                                   if (tags.empty()) return;
                                   nlohmann::json updates = nlohmann::json::array();
                                   for (const auto& f : selectedFiles)
                                   {
                                       updates.push_back({{"entryId", f.indexEntryId},
                                                          {"filePath", f.path},
                                                          {"resourceType", f.resourceType},
                                                          {"removeTags", tags}});
                                   }
                                   mSession.Commands().BatchUpdateLocalIndexEntries(
                                       {{"updates", std::move(updates)}, {"syncResourceLibrary", true}});
                                   ShowToast("Tags removed",
                                             "Updated " + std::to_string(selectedFiles.size()) + " local files.", false);
                                   if (st.IsIndexedMode()) sendIndexedQuery();
                                   else if (!mState.resourceFolder.path.empty())
                                       mSession.Commands().ListResourceFolder(mState.resourceFolder.path);
                               });
                },
                Button::Style::Flat);
            remTagBtn->TextSize(10.5f);

            auto importBtn = std::make_shared<Button>(
                mTheme, "Import to Library",
                [this, &st, selectedFiles, folderPath = listing.path] {
                    int imported = 0;
                    for (const auto& f : selectedFiles)
                    {
                        if (f.inLibrary || f.indexStatus == "missing" || f.indexStatus == "offline") continue;
                        const auto* td = mSession.FolderLookup().DetailsFor(f);
                        const auto payload =
                            BuildFolderImport(f, td, f.resourceType == "ir" ? "cab" : DefaultFolderCategory(f), folderPath);
                        mSession.Commands().SaveLocalLibraryResource(
                            f.resourceType, f.path, FolderFileDisplayName(f), payload.metadata, {}, -1,
                            payload.category, FolderFileTags(f, nullptr));
                        ++imported;
                    }
                    st.selectedPaths.clear();
                    ShowToast("Imported to Library",
                              imported > 0 ? ("Added " + std::to_string(imported) + " files to Resource Library.")
                                           : "All selected files are already in Resource Library.",
                              false);
                    Mark(kPage);
                },
                Button::Style::Flat);
            importBtn->TextSize(10.5f);

            auto clearBtn = std::make_shared<Button>(
                mTheme, "Clear",
                [this, &st] {
                    st.selectedPaths.clear();
                    Mark(kPage);
                },
                Button::Style::Flat);
            clearBtn->TextSize(10.5f);

            bulkBar = Rounded(
                mTheme.Elevated(), 6.0f,
                Pad(10, 4, 10, 4,
                    FixedHeight(26, Row({Middle(countLbl), Stretch(), Middle(addTagBtn), HGap(4), Middle(remTagBtn),
                                         HGap(4), Middle(importBtn), HGap(4), Middle(clearBtn)}))));
        }
    }

    // ── Row 5: Status & Interactive Index Health Strip ──
    const bool allSelected = !listedFiles.empty() && st.selectedPaths.size() == listedFiles.size();
    auto selectAllBtn = std::make_shared<Button>(
        mTheme, allSelected ? "\xE2\x98\x91 Deselect all" : "\xE2\x98\x90 Select all",
        [this, &st, listedFiles, allSelected] {
            if (allSelected) st.selectedPaths.clear();
            else
            {
                for (const auto& f : listedFiles) st.selectedPaths.insert(f.path);
            }
            Mark(kPage);
        },
        Button::Style::Flat);
    selectAllBtn->TextSize(10.5f).Enabled(!listedFiles.empty());

    // What sits at the right of the breadcrumb when there is room for one row, and under it
    // when there is not: the match count, the look-up, and the index's health.
    const bool oneRow = listWidth >= 820.0f;
    std::vector<Ptr> statusCells;
    if (indexedMode || !oneRow)
    {
        auto hintLabel = std::make_shared<Text>(
            mTheme,
            indexedMode ? (std::to_string(listedFiles.size()) + (listedFiles.size() == 1 ? " match" : " matches"))
                        : "Drag a model or IR onto the chain, or click \xE2\x96\xB6.",
            10.5f);
        hintLabel->Colour(mTheme.TextMuted()).Hug(true);
        statusCells.push_back(Middle(hintLabel));
        statusCells.push_back(HGap(10));
    }
    if (!oneRow)
    {
        statusCells.push_back(Stretch());
    }
    if (lookupCell && oneRow)
    {
        statusCells.push_back(lookupCell);
        statusCells.push_back(HGap(10));
    }

    const auto& idx = mState.localIndex;
    if (idx.known)
    {
        if (idx.running)
        {
            auto runLbl = std::make_shared<Text>(mTheme, "Indexing\xE2\x80\xA6 " + std::to_string(idx.scanned) + " scanned", 10.5f);
            runLbl->Colour(mTheme.Accent()).Fixed(true);
            statusCells.push_back(Middle(runLbl));
        }
        else if (idx.totalEntries > 0)
        {
            auto totLbl = std::make_shared<Text>(mTheme, std::to_string(idx.totalEntries) + " indexed", 10.5f);
            totLbl->Colour(mTheme.TextSecondary()).Fixed(true);
            statusCells.push_back(Middle(totLbl));

            const auto addHealthChip = [&](const std::string& label, const std::string& filterVal) {
                const bool active = st.statusFilter == filterVal;
                auto chip = std::make_shared<Button>(
                    mTheme, label,
                    [this, &st, sendIndexedQuery, filterVal, active] {
                        if (active)
                        {
                            st.statusFilter = "all";
                            st.scope = "folder";
                        }
                        else
                        {
                            st.statusFilter = filterVal;
                            st.scope = "all";
                            sendIndexedQuery();
                        }
                        Mark(kPage);
                    },
                    Button::Style::Flat);
                chip->Selected(active).TextSize(10.5f);
                statusCells.push_back(HGap(4));
                statusCells.push_back(Middle(chip));
            };

            if (idx.duplicateEntries > 0)
            {
                addHealthChip(std::to_string(idx.duplicateEntries) +
                                  (idx.duplicateEntries == 1 ? " duplicate" : " duplicates"),
                              "duplicates");
            }
            if (idx.missingLocations > 0)
            {
                addHealthChip(std::to_string(idx.missingLocations) + " missing", "missing");
            }
            if (idx.offlineLocations > 0)
            {
                addHealthChip(std::to_string(idx.offlineLocations) + " offline", "offline");
            }
        }
        else if (!idx.maintenanceAvailable)
        {
            auto maintLbl = std::make_shared<Text>(mTheme, "Index maintained by Standalone", 10.5f);
            maintLbl->Colour(mTheme.TextMuted()).Fixed(true);
            statusCells.push_back(Middle(maintLbl));
        }

        if (idx.maintenanceAvailable && !idx.running && idx.missingLocations > 0)
        {
            statusCells.push_back(HGap(6));
            auto rmMissingBtn = std::make_shared<Button>(
                mTheme, "Remove Missing (" + std::to_string(idx.missingLocations) + ")",
                [this, count = idx.missingLocations] {
                    OpenConfirm("Remove Missing Entries",
                                "Remove " + std::to_string(count) +
                                    " missing file entries from your Local Index? No files on disk are touched.",
                                "Remove", [this] { mSession.Commands().RemoveMissingLocalIndexEntries(); });
                },
                Button::Style::Flat);
            rmMissingBtn->TextSize(10.5f);
            statusCells.push_back(Middle(rmMissingBtn));
        }

        if (idx.maintenanceAvailable)
        {
            statusCells.push_back(HGap(6));
            auto reindexBtn = std::make_shared<Button>(
                mTheme, idx.running ? "Indexing\xE2\x80\xA6" : "Reindex",
                [this] { mSession.Commands().ReindexLocalFolders(); }, Button::Style::Flat);
            reindexBtn->TextSize(10.5f).Enabled(!idx.running);
            statusCells.push_back(Middle(reindexBtn));
        }
    }

    // Wide: the folder's row carries everything (select all, up, default, the path, then the
    // look-up and the index). Narrow: the path has a row and the rest the next.
    Ptr breadcrumb;
    Ptr statusRow;
    if (oneRow)
    {
        std::vector<Ptr> cells{Middle(selectAllBtn), HGap(8)};
        cells.insert(cells.end(), crumbCells.begin(), crumbCells.end());
        cells.push_back(HGap(10));
        cells.insert(cells.end(), statusCells.begin(), statusCells.end());
        breadcrumb = FixedHeight(28, Row(cells));
    }
    else
    {
        if (lookupCell)
        {
            crumbCells.push_back(HGap(8));
            crumbCells.push_back(lookupCell);
        }
        breadcrumb = FixedHeight(28, Row(crumbCells));
        std::vector<Ptr> cells{Middle(selectAllBtn), HGap(10)};
        cells.insert(cells.end(), statusCells.begin(), statusCells.end());
        statusRow = FixedHeight(26, Row(cells));
    }

    // ── Virtualized rows ──
    std::vector<VirtualRow> rows;
    std::optional<std::size_t> auditionedRow; // the row being listened to, if it is listed
    const std::string lastVisitedNorm =
        !listing.path.empty() && st.lastVisitedChild.count(ComparablePath(listing.path))
            ? st.lastVisitedChild[ComparablePath(listing.path)]
            : std::string();

    if (!indexedMode && !activeRoot)
    {
        auto empty = std::make_shared<Text>(
            mTheme, "No folder selected. Click \"Add Folder\xE2\x80\xA6\" to browse a folder of NAM/IR/WAV files.", 12.0f);
        empty->Colour(mTheme.TextSecondary());
        rows.push_back({48.0f, [empty] { return Pad(12, 16, 12, 16, Middle(empty)); }});
    }
    else if (!indexedMode && !listing.error.empty())
    {
        auto err = std::make_shared<Text>(mTheme, "Error: " + listing.error, 12.0f);
        err->Colour(mTheme.Error());
        rows.push_back({48.0f, [err] { return Pad(12, 16, 12, 16, Middle(err)); }});
    }
    else
    {
        // Directories first when browsing a single folder.
        if (!indexedMode)
        {
            for (const auto& dir : listing.dirs)
            {
                if (!qLower.empty() && LowerAscii(dir.name).find(qLower) == std::string::npos)
                {
                    continue;
                }
                const auto dirCopy = dir;
                const bool wasLastVisited = !lastVisitedNorm.empty() && ComparablePath(dir.path) == lastVisitedNorm;
                // The model browser's folder row: the whole row opens the folder.
                rows.push_back({36.0f, [this, dirCopy, wasLastVisited, navigateTo]() -> Ptr {
                                    auto row = std::make_shared<BrowserRow>(mTheme, mIcons, dirCopy.name, "");
                                    row->icon = "ui-folder";
                                    row->selected = wasLastVisited;
                                    row->onClick = [navigateTo, path = dirCopy.path] { navigateTo(path, false); };
                                    return row;
                                }});
            }
        }

        std::vector<const ResourceFolderListing::File*> shownPtrs;
        shownPtrs.reserve(listedFiles.size());
        for (const auto& f : listedFiles) shownPtrs.push_back(&f);

        // What the play button loads for a file, and the files it can step through: those of the
        // list that can be loaded, in the order shown.
        const auto payloadFor = [this, findLibraryEntry](const ResourceFolderListing::File& file) {
            const auto* existing = findLibraryEntry(file);
            const auto* toneDetails = mSession.FolderLookup().DetailsFor(file);
            ResourceChainDrag payload;
            payload.kind = ResourceChainDrag::Kind::FolderFile;
            payload.resourceType = file.resourceType;
            payload.name = !file.displayName.empty() ? file.displayName : FolderFileDisplayName(file);
            payload.resourceId = existing ? existing->id : file.libraryId;
            payload.filePath = file.path;
            payload.category = file.resourceType == "ir" ? std::string("cab") : DefaultFolderCategory(file);
            payload.tags = FolderFileTags(file, existing);

            if (toneDetails != nullptr && toneDetails->is_object())
            {
                payload.metadata = *toneDetails;
            }
            else if (file.externalMetadata.is_object() && file.externalMetadata.contains("toneId"))
            {
                payload.metadata = file.externalMetadata;
            }
            else if (file.metadata.is_object())
            {
                payload.metadata = file.metadata;
            }

            if (!payload.metadata.contains("provider"))
            {
                payload.metadata["provider"] = "local";
            }

            return payload;
        };
        const auto stepFiles = std::make_shared<std::vector<ResourceFolderListing::File>>();
        for (const auto& f : listedFiles)
        {
            if (f.indexStatus != "missing" && f.indexStatus != "offline")
            {
                stepFiles->push_back(f);
            }
        }

        const auto appendFileRow = [&](const ResourceFolderListing::File& file, bool indented) {
            const auto* existing = findLibraryEntry(file);
            const auto fileTags = FolderFileTags(file, existing);
            const auto* toneDetails = folderLookup.DetailsFor(file);
            const auto fileCopy = file;
            const std::string existingId = existing ? existing->id : file.libraryId;
            const bool isFav = !existingId.empty() && IsResourceFavorite(mState, existingId);
            const bool detailsOpen = st.expandedDetailsPath == file.path;
            const bool isChecked = st.selectedPaths.count(file.path) > 0;
            const bool isActiveInChain =
                activeChainPaths.count(ComparablePath(file.path)) > 0 ||
                (!existingId.empty() && activeChainKeys.count(file.resourceType + ":" + existingId) > 0);

            const std::string displayName =
                !file.displayName.empty() ? file.displayName : FolderFileDisplayName(file);
            std::string meta = FolderFileMetaLine(file, "", existing);
            const bool isOffline = file.indexStatus == "offline";
            const bool isMissing = file.indexStatus == "missing";
            const bool isUnavailable = isOffline || isMissing;
            auto appendMetaBadge = [&meta](const std::string& b) {
                if (!meta.empty()) meta += " \xC2\xB7 ";
                meta += b;
            };
            if (isActiveInChain) appendMetaBadge("ACTIVE");
            if (isOffline) appendMetaBadge("Offline");
            else if (isMissing) appendMetaBadge(file.movedOrHasOtherCopy ? "Moved" : "Missing");
            if (file.duplicateCount > 1) appendMetaBadge("Dup \xC3\x97" + std::to_string(file.duplicateCount));
            if (!existingId.empty()) appendMetaBadge("In Library");
            if (indexedMode)
            {
                if (const auto parent = ParentDirOf(file.path); !parent.empty())
                {
                    appendMetaBadge(FolderBaseName(parent));
                }
            }

            const std::string sizeStr = FormatBytes(file.sizeBytes);
            const std::string typeBadge = file.resourceType == "ir" ? "IR" : "NAM";
            const std::string folderName = DefaultFolderCategory(file);
            nlohmann::json detailsCopy =
                toneDetails ? *toneDetails
                            : (file.externalMetadata.is_object() && file.externalMetadata.contains("toneId")
                                   ? file.externalMetadata
                                   : nlohmann::json());

            // The one being listened to is marked, and in view after a step to it.
            const bool auditioned = IsAuditioned(existingId, file.path);
            if (auditioned)
            {
                auditionedRow = rows.size();
            }

            // Use -1.0f auto-measured height when details are open so FolderFileDetailsPanel is never clipped!
            const float rowH = detailsOpen ? -1.0f : 48.0f;
            rows.push_back(
                {rowH,
                 [this, &st, fileCopy, existingId, isFav, isUnavailable, isChecked, isActiveInChain, detailsOpen,
                  displayName, meta, sizeStr, typeBadge, folderName, fileTags, detailsCopy, indented, indexedMode,
                  navigateTo, sendIndexedQuery, listWidth, payloadFor, stepFiles, auditioned] {
                     auto checkBtn = std::make_shared<Button>(
                         mTheme, isChecked ? "\xE2\x98\x91" : "\xE2\x98\x90",
                         [this, &st, path = fileCopy.path, isChecked] {
                             if (isChecked) st.selectedPaths.erase(path);
                             else st.selectedPaths.insert(path);
                             Mark(kPage);
                         },
                         Button::Style::Flat);
                     checkBtn->Selected(isChecked).TextSize(12.0f);

                     auto badge = std::make_shared<Text>(mTheme, typeBadge, 10.0f, Weight::SemiBold);
                     badge->Colour(isUnavailable ? mTheme.TextMuted()
                                                 : (isActiveInChain ? mTheme.Success() : mTheme.Accent()));
                     auto title = std::make_shared<Text>(mTheme, displayName, 12.0f, Weight::Medium);
                     title->Colour(isUnavailable ? mTheme.TextMuted() : mTheme.Text());
                     auto sub = std::make_shared<Text>(mTheme, meta.empty() ? fileCopy.name : meta, 10.5f);
                     sub->Colour(mTheme.TextSecondary());
                     auto sizeText = std::make_shared<Text>(mTheme, sizeStr, 10.5f);
                     sizeText->Colour(mTheme.TextMuted()).Alignment(Text::Align::Right);

                     // Every row has the same slots, filled or not, so the actions line up down
                     // the list: play, star, details, Edit, Add, then the size at the far right.
                     constexpr float kEditWidth = 48.0f, kAddWidth = 46.0f, kSizeWidth = 64.0f;
                     std::vector<Ptr> right;
                     if (indexedMode)
                     {
                         if (const auto parent = ParentDirOf(fileCopy.path); !parent.empty())
                         {
                             auto jumpBtn = std::make_shared<Button>(
                                 mTheme, "Folder", [navigateTo, parent] { navigateTo(parent, false); },
                                 Button::Style::Flat);
                             jumpBtn->TextSize(10.0f);
                             jumpBtn->Tooltip("Open containing folder: " + parent);
                             right.push_back(Middle(jumpBtn));
                             right.push_back(HGap(4));
                         }
                     }
                     if (!isUnavailable)
                     {
                         auto loadBtn = std::make_shared<Button>(
                             mTheme, "\xE2\x96\xB6",
                             [this, fileCopy, payloadFor, stepFiles] {
                                 // Its neighbours of the same kind in the list, for the bar's steps.
                                 AuditionSteps steps;
                                 auto files = std::make_shared<std::vector<const ResourceFolderListing::File*>>();

                                 for (const auto& f : *stepFiles)
                                 {
                                     if (f.resourceType == fileCopy.resourceType)
                                     {
                                         steps.keys.push_back(f.path);
                                         files->push_back(&f);
                                     }
                                 }

                                 steps.item = [payloadFor, stepFiles,
                                               files](std::size_t index) -> std::optional<ResourceChainDrag> {
                                     return index < files->size() ? std::optional(payloadFor(*(*files)[index]))
                                                                  : std::nullopt;
                                 };
                                 AuditionResource(payloadFor(fileCopy), std::move(steps));
                             },
                             Button::Style::Flat);
                         loadBtn->TextSize(11.0f);
                         loadBtn->Tooltip("Listen to it in the first node of the chain that takes one");
                         right.push_back(FixedWidth(26, Middle(loadBtn)));
                         right.push_back(HGap(4));

                         auto favBtn = std::make_shared<Button>(
                             mTheme, isFav ? "\xE2\x98\x85" : "\xE2\x98\x86",
                             [this, &st, fileCopy, existingId, isFav, displayName, folderName, fileTags, detailsCopy] {
                                 if (!existingId.empty())
                                 {
                                     mSession.Commands().SetResourceFavorite(existingId, !isFav);
                                 }
                                 else
                                 {
                                     st.pendingFavoritePaths.insert(ComparablePath(fileCopy.path));
                                     const auto* td = detailsCopy.is_object() ? &detailsCopy : nullptr;
                                     const auto importPayload = BuildFolderImport(
                                         fileCopy, td, fileCopy.resourceType == "ir" ? "cab" : folderName,
                                         mState.resourceFolder.path);
                                     mSession.Commands().SaveLocalLibraryResource(
                                         fileCopy.resourceType, fileCopy.path, displayName, importPayload.metadata, {},
                                         -1, importPayload.category, fileTags);
                                     ShowToast("Adding to favourites", displayName, false);
                                 }
                                 Mark(kPage);
                             },
                             Button::Style::Flat);
                         favBtn->Selected(isFav).TextSize(12.0f);
                         favBtn->Tooltip(isFav ? "Remove from favourites" : "Add to favourites");
                         right.push_back(FixedWidth(26, Middle(favBtn)));
                         right.push_back(HGap(4));
                     }
                     else
                     {
                         right.push_back(HGap(26.0f + 4.0f + 26.0f + 4.0f));
                     }

                     auto infoBtn = std::make_shared<Button>(
                         mTheme, "i",
                         [this, &st, path = fileCopy.path, detailsOpen] {
                             st.expandedDetailsPath = detailsOpen ? std::string() : path;
                             Mark(kPage);
                         },
                         Button::Style::Flat);
                     infoBtn->Selected(detailsOpen).TextSize(11.0f);
                     infoBtn->Tooltip(detailsOpen ? "Hide details" : "Show details");
                     right.push_back(FixedWidth(24, Middle(infoBtn)));
                     right.push_back(HGap(6));

                     if (isUnavailable && !fileCopy.indexEntryId.empty())
                     {
                         auto rmBtn = FixedWidth(
                             62, FixedHeight(24, std::make_shared<Button>(
                                                     mTheme, "Remove",
                                                     [this, &st, sendIndexedQuery, entryId = fileCopy.indexEntryId,
                                                      folderPath = mState.resourceFolder.path] {
                                                         mSession.Commands().RemoveLocalIndexEntry(entryId);
                                                         if (st.IsIndexedMode()) sendIndexedQuery();
                                                         else if (!folderPath.empty())
                                                             mSession.Commands().ListResourceFolder(folderPath);
                                                     },
                                                     Button::Style::Flat)));
                         right.push_back(Middle(rmBtn));
                         right.push_back(HGap(kEditWidth + 6.0f + kAddWidth + 6.0f - 62.0f));
                     }
                     else if (isUnavailable)
                     {
                         right.push_back(HGap(kEditWidth + 6.0f + kAddWidth + 6.0f));
                     }
                     else if (!isUnavailable)
                     {
                         // Edit: library editor if in library, else direct local-index tagging (no forced import!).
                         auto editBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                         editBtn->Size(kEditWidth, 24).Label("Edit", 10.5f);
                         editBtn->onClick = [this, &st, sendIndexedQuery, fileCopy, existingId, displayName, folderName,
                                             fileTags, b = editBtn.get()] {
                             if (!existingId.empty())
                             {
                                 EditLibraryResource(fileCopy.resourceType, existingId, b->Bounds());
                                 return;
                             }
                             OpenResourceEditor(
                                 b->Bounds(), fileCopy.resourceType, displayName,
                                 fileCopy.resourceType == "ir" ? "cab" : folderName, fileTags,
                                 [this, &st, sendIndexedQuery, fileCopy](std::string name, std::string category,
                                                                         std::vector<std::string> tags) {
                                     mSession.Commands().UpdateLocalIndexEntry({
                                         {"entryId", fileCopy.indexEntryId},
                                         {"filePath", fileCopy.path},
                                         {"resourceType", fileCopy.resourceType},
                                         {"name", name},
                                         {"category", category},
                                         {"tags", tags},
                                     });
                                     ShowToast("Local file updated", name.empty() ? fileCopy.name : name, false);
                                     if (st.IsIndexedMode()) sendIndexedQuery();
                                     else if (!mState.resourceFolder.path.empty())
                                         mSession.Commands().ListResourceFolder(mState.resourceFolder.path);
                                 },
                                 SuggestFolderFileTags(displayName, fileCopy.path, fileTags));
                         };
                         right.push_back(Middle(editBtn));
                         right.push_back(HGap(6));

                         if (existingId.empty())
                         {
                             auto addLibBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                             addLibBtn->Size(kAddWidth, 24).Label("Add", 10.5f);
                             addLibBtn->AccessName("Add to Resource Library");
                             addLibBtn->Tooltip("Add to the Resource Library");
                             addLibBtn->onClick = [this, fileCopy, displayName, folderName, fileTags, detailsCopy] {
                                 const auto* td = detailsCopy.is_object() ? &detailsCopy : nullptr;
                                 const auto importPayload = BuildFolderImport(
                                     fileCopy, td, fileCopy.resourceType == "ir" ? "cab" : folderName,
                                     mState.resourceFolder.path);
                                 mSession.Commands().SaveLocalLibraryResource(
                                     fileCopy.resourceType, fileCopy.path, displayName, importPayload.metadata, {}, -1,
                                     importPayload.category, fileTags);
                                 ShowToast("Added to Resource Library", displayName, false);
                             };
                             right.push_back(Middle(addLibBtn));
                             right.push_back(HGap(6));
                         }
                         else
                         {
                             right.push_back(HGap(kAddWidth + 6.0f));
                         }
                     }
                     right.push_back(FixedWidth(kSizeWidth, Middle(sizeText)));

                     auto rowContent = PadXY(
                         8, 6,
                         Row({HGap(indented ? 18.0f : 0.0f), FixedWidth(22, Middle(checkBtn)), HGap(4),
                              FixedWidth(34, Middle(badge)), HGap(6), Stretch(Col({title, VGap(2), sub}), 1.0), HGap(8),
                              Tight(right)}));
                     Ptr surface = el::share(Surface(mTheme.Elevated(), mTheme.Border().opacity(0.6f), 6.0f));
                     if (auditioned)
                     {
                         surface = Over(std::make_shared<RowMark>(mTheme.Accent(), mTheme.Border(), 6.0f), surface);
                     }
                     auto card = FixedHeight(44, Over(rowContent, surface));

                     Ptr rowVisual = card;
                     if (!isUnavailable)
                     {
                         auto drag = std::make_shared<DragSource>(card);
                         drag->onDrag = [this, fileCopy, existingId, displayName, folderName, fileTags, detailsCopy](
                                            el::point to, bool done) {
                             ResourceChainDrag payload;
                             payload.kind = ResourceChainDrag::Kind::FolderFile;
                             payload.resourceType = fileCopy.resourceType;
                             payload.name = displayName;
                             payload.resourceId = existingId;
                             payload.filePath = fileCopy.path;
                             payload.category = fileCopy.resourceType == "ir" ? "cab" : folderName;
                             payload.tags = fileTags;
                             payload.metadata = detailsCopy.is_object()
                                                    ? detailsCopy
                                                    : (fileCopy.metadata.is_object() ? fileCopy.metadata
                                                                                     : nlohmann::json::object());
                             if (!payload.metadata.contains("provider"))
                             {
                                 payload.metadata["provider"] = "local";
                             }
                             DragResourceToChain(payload, to, done);
                         };
                         rowVisual = drag;
                     }

                     if (!detailsOpen)
                     {
                         return rowVisual;
                     }

                     const nlohmann::json* tonePtr = detailsCopy.is_object() && !detailsCopy.empty() ? &detailsCopy : nullptr;
                     auto detailsPanel = FolderFileDetailsPanel(fileCopy, tonePtr, std::max(260.0f, listWidth - 16.0f));
                     return Ptr(Col({rowVisual, VGap(4), detailsPanel}));
                 }});
        };

        const auto grouped =
            GroupFolderFiles(shownPtrs, [&folderLookup](const ResourceFolderListing::File& f) {
                return folderLookup.DetailsFor(f);
            });
        for (const auto& entry : grouped.items)
        {
            if (entry.file != nullptr)
            {
                appendFileRow(*entry.file, false);
                continue;
            }
            const auto& group = grouped.groups[entry.group];
            const auto toggleIt = st.groupToggles.find(group.key);
            const bool expanded = toggleIt != st.groupToggles.end() ? toggleIt->second : (!qLower.empty() || indexedMode);
            const std::string gTitle = group.title.empty() ? group.key : group.title;
            const std::string gCreator = FolderGroupCreator(group.metadata);
            const std::string gSub = std::to_string(group.files.size()) +
                                     (group.files.size() == 1 ? " file" : " files") +
                                     (gCreator.empty() ? "" : (" \xC2\xB7 by " + gCreator));
            rows.push_back(
                {40.0f, [this, &st, gKey = group.key, gTitle, gSub, expanded] {
                     auto chev = std::make_shared<Text>(mTheme, expanded ? "\xE2\x96\xBE" : "\xE2\x96\xB8", 12.0f);
                     chev->Colour(mTheme.TextSecondary());
                     auto title = std::make_shared<Text>(mTheme, gTitle, 12.0f, Weight::SemiBold);
                     title->Colour(mTheme.Text()).Hug(true);
                     auto sub = std::make_shared<Text>(mTheme, gSub, 10.5f);
                     sub->Colour(mTheme.TextSecondary()).Hug(true);
                     auto inner = PadXY(10, 6, Row({FixedWidth(18, Middle(chev)), HGap(6), Middle(title), HGap(10),
                                                    Middle(sub), Stretch()}));
                     auto btn = std::make_shared<Button>(
                         mTheme, "",
                         [this, &st, gKey, expanded] {
                             st.groupToggles[gKey] = !expanded;
                             ++st.lookupVersion;
                             Mark(kPage);
                         },
                         Button::Style::Flat);
                     btn->Flexible(true); // the row's width, not its (empty) label's
                     return FixedHeight(36, Over(inner, btn));
                 }});
            if (expanded)
            {
                for (const auto* member : group.files)
                {
                    appendFileRow(*member, true);
                }
            }
        }

        if (rows.empty())
        {
            auto empty = std::make_shared<Text>(
                mTheme,
                indexedMode ? "No matching files in your Local Index." : "No folders or matching .nam / IR files here.",
                12.0f);
            empty->Colour(mTheme.TextSecondary());
            rows.push_back({48.0f, [empty] { return Pad(12, 16, 12, 16, Middle(empty)); }});
        }
    }

    // Where the row being listened to lies, for bringing it into view after a step (a row with
    // its details open is measured later: taken as a closed one here).
    std::optional<std::pair<float, float>> reveal;
    if (auditionedRow && std::exchange(mAuditionReveal, false))
    {
        float top = 0.0f;
        for (std::size_t i = 0; i < *auditionedRow; ++i)
        {
            top += rows[i].height < 0.0f ? 48.0f : rows[i].height;
        }
        reveal = std::pair(top, top + 48.0f + kAuditionFootPad);
    }

    // The audition bar lies over the foot of the list: its last rows scroll clear of it.
    if (mAudition)
    {
        rows.push_back({kAuditionFootPad, [] { return VGap(kAuditionFootPad); }});
    }

    auto vlist = std::make_shared<VirtualList>(std::make_shared<VirtualRows>(std::move(rows)));
    if (reveal)
    {
        vlist->Reveal(reveal->first, reveal->second);
    }
    // The same listing built again (a row starred, ticked, opened, added, a look-up's answer)
    // stays where it was scrolled; another folder, search or filter starts at its top.
    std::string listKey = (indexedMode ? "i|" : "f|") + ComparablePath(listing.path) + "|" + st.scope + "|" +
                          st.statusFilter + "|" + st.typeFilter + "|" + st.sortMode + "|" + st.query + "|" +
                          (indexedMode ? mState.localIndexResults.requestId : std::string());
    for (const auto& t : st.activeTags)
    {
        listKey += "|" + t;
    }

    if (st.pendingRestoreScroll && !listing.path.empty() && !indexedMode)
    {
        const auto it = st.scrollPositions.find(ComparablePath(listing.path));
        if (it != st.scrollPositions.end())
        {
            vlist->StartAt(it->second);
        }
        st.pendingRestoreScroll = false;
    }
    else if (st.virtualList && listKey == st.listKey)
    {
        vlist->StartAt(st.virtualList->Scrolled());
    }
    st.listKey = std::move(listKey);
    st.virtualList = vlist;

    std::vector<Ptr> pageCols{toolbar, VGap(6), breadcrumb};
    if (tagBar)
    {
        pageCols.push_back(VGap(6));
        pageCols.push_back(tagBar);
    }
    if (bulkBar)
    {
        pageCols.push_back(VGap(6));
        pageCols.push_back(bulkBar);
    }
    if (statusRow)
    {
        pageCols.push_back(VGap(6));
        pageCols.push_back(statusRow);
    }
    pageCols.push_back(VGap(6));
    pageCols.push_back(VScroll(vlist));
    return Pad(padX, 12.0f, padX, 12.0f, Col(std::move(pageCols)));
}
} // namespace nanoq::ui
