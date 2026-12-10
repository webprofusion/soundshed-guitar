// Tones -> Local Folders tab: full-page expanded version of the Resource Browser's Folder tab
// (ResourceBrowser.cpp, ResourceBrowserParts.h), reusing the same saved roots, default-folder
// settings, scroll restoration, tag filters, favourite toggle, inline details, and virtualized
// list, plus All/NAM/IR type filtering and DragSource onto compatible signal chain nodes.

#include "ui/library/ResourceBrowserParts.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/VirtualList.h"

#include "uiclient/FeatureFlags.h"
#include "uiclient/FolderToneLookup.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/ResourceIndex.h"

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

std::string LowerAscii(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}
} // namespace

struct Shell::TonesFoldersState
{
    std::string activeRootId;
    std::string currentPath;
    std::string requestedPath;
    std::string typeFilter = "all"; // "all" | "nam" | "ir"
    std::string query;
    std::set<std::string> activeTags;
    std::map<std::string, bool> groupToggles;
    std::string expandedDetailsPath;
    std::map<std::string, float> scrollPositions;
    std::map<std::string, std::string> lastVisitedChild;
    bool pendingRestoreScroll = false;
    bool initialized = false;
    std::uint64_t lookupVersion = 0;
    std::shared_ptr<el::basic_input_box> searchBox;
    Ptr searchElement;
    std::shared_ptr<VirtualList> virtualList;
    float listWidth = 640.0f;
};

std::string Shell::TonesFoldersSignature() const
{
    const auto& listing = mState.resourceFolder;
    std::string s = listing.path + "|" + listing.error + "|" + std::to_string(listing.dirs.size()) + "|" +
                    std::to_string(listing.files.size()) + "|" + std::to_string(static_cast<int>(StageWidth())) + "|";
    if (mTonesFolders)
    {
        s += mTonesFolders->activeRootId + "|" + mTonesFolders->typeFilter + "|" + mTonesFolders->query + "|" +
             mTonesFolders->expandedDetailsPath + "|" + std::to_string(mTonesFolders->lookupVersion) + "|" +
             std::to_string(mTonesFolders->groupToggles.size()) + "|";
        for (const auto& t : mTonesFolders->activeTags)
        {
            s += t + ",";
        }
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
    const auto roots = ReadSavedRoots(mState.appSettings);

    // Resolve default folder for the "default" role if saved.
    std::string defaultRootId;
    std::string defaultPath;
    if (const auto it = mState.appSettings.find(kDefaultLocationsSetting); it != mState.appSettings.end() && it->is_object())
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
        st.activeRootId = !defaultRootId.empty() ? defaultRootId : mState.appSettings.value(kActiveRootSetting, std::string());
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

    const auto saveScroll = [&st, this] {
        if (st.virtualList && !mState.resourceFolder.path.empty())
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
        st.pendingRestoreScroll = restoreScroll;
        st.currentPath = path;
        st.requestedPath = path;
        st.expandedDetailsPath.clear();
        mSession.Commands().ListResourceFolder(path);
        Mark(kPage);
    };

    // ── Toolbar: root selector, remove, add folder, type filter, search ──
    auto rootBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    rootBtn->Size(190, 30).Label(activeRoot ? activeRoot->label : "No folder selected", 11.0f).Caret(true);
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
            std::vector<SavedRoot> next;
            for (const auto& r : roots)
            {
                if (r.id != removedRoot.id)
                {
                    next.push_back(r);
                }
            }
            mSession.Commands().SetSetting(kRootsSetting, SerializeSavedRoots(next));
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
        };
    }

    auto addBtn = FixedWidth(
        102, FixedHeight(30, std::make_shared<Button>(
                                 mTheme, "Add Folder\xE2\x80\xA6",
                                 [this] { mSession.Commands().BrowseResourceFolder(); }, Button::Style::Flat)));

    const std::string typeLabel = st.typeFilter == "nam" ? "NAM Models" : st.typeFilter == "ir" ? "IRs" : "All Files";
    auto typeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    typeBtn->Size(116, 30).Label(typeLabel, 11.0f).Caret(true);
    typeBtn->AccessName("Filter by resource type");
    typeBtn->onClick = [this, &st, b = typeBtn.get()] {
        std::vector<MenuItem> items;
        for (const auto& [label, val] :
             {std::pair{"All Files", "all"}, std::pair{"NAM Models", "nam"}, std::pair{"IRs", "ir"}})
        {
            const std::string choice(val);
            items.push_back({label, st.typeFilter == choice, false, [this, &st, choice] {
                                 st.typeFilter = choice;
                                 Mark(kPage);
                             }});
        }
        OpenDropdown(b->Bounds(), std::move(items), std::max(140.0f, b->Bounds().width()));
    };

    if (!st.searchBox)
    {
        auto [element, box] = el::input_box("Filter this folder\xE2\x80\xA6", Font(Weight::Regular), 1.0f);
        st.searchBox = box;
        st.searchElement = el::share(std::move(element));
        st.searchBox->on_text = [this, &st](std::string_view typed) {
            st.query = std::string(typed);
            Mark(kPage);
        };
    }
    auto search = Over(PadXY(10, 0, Middle(st.searchElement)), el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));

    auto toolbar = FixedHeight(
        32, Row({Middle(rootBtn), HGap(6), Middle(removeBtn), HGap(6), Middle(addBtn), HGap(6), Middle(typeBtn),
                 HGap(8), Stretch(search, 1.0)}));

    // ── Breadcrumb row: Up, Go to default, Set default, current path, drag hint ──
    const auto& listing = mState.resourceFolder;
    const bool atRoot =
        activeRoot == nullptr || listing.parent.empty() || ComparablePath(listing.path) == ComparablePath(activeRoot->path);
    auto upBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-chevron-left", IconButton::Look::Boxed);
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
            if (!activeRoot || curPath.empty())
            {
                return;
            }
            nlohmann::json defaults = mState.appSettings.value(kDefaultLocationsSetting, nlohmann::json::object());
            if (!defaults.is_object())
            {
                defaults = nlohmann::json::object();
            }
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

    std::vector<Ptr> crumbCells{Middle(upBtn), HGap(6)};
    if (!defaultPath.empty() && !isCurrentDefault)
    {
        auto goDefaultBtn = std::make_shared<Button>(
            mTheme, "Go to default",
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
        crumbCells.push_back(Middle(goDefaultBtn));
        crumbCells.push_back(HGap(6));
    }
    crumbCells.push_back(Middle(setDefaultBtn));
    crumbCells.push_back(HGap(8));
    auto pathLabel = std::make_shared<Text>(mTheme, curPath.empty() ? "No folder open" : curPath, 11.5f);
    pathLabel->Colour(mTheme.TextSecondary());
    crumbCells.push_back(Middle(pathLabel));
    crumbCells.push_back(Stretch());

    // Build filtered file list early so "Look up details" knows how many files need lookup.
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
        }
        return nullptr;
    };

    const std::string qLower = LowerAscii(st.query);
    std::set<std::string> availableTagSet;
    std::vector<ResourceFolderListing::File> listedFiles;
    for (const auto& file : listing.files)
    {
        if (st.typeFilter != "all" && file.resourceType != st.typeFilter)
        {
            continue;
        }
        if (!qLower.empty() && LowerAscii(file.name).find(qLower) == std::string::npos)
        {
            continue;
        }
        const auto* existing = findLibraryEntry(file);
        const auto fileTags = FolderFileTags(file, existing);
        for (const auto& t : fileTags)
        {
            availableTagSet.insert(t);
        }
        if (!st.activeTags.empty())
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

    if (IsFeatureEnabled(mState, Feature::Tone3000) && !listedFiles.empty())
    {
        auto& folderLookup = mSession.FolderLookup();
        const auto pending = std::count_if(
            listedFiles.begin(), listedFiles.end(),
            [&folderLookup](const ResourceFolderListing::File& f) { return folderLookup.NeedsLookup(f); });
        if (folderLookup.Running() || pending > 0)
        {
            const std::string btnLabel =
                folderLookup.Running()
                    ? ("Looking up " + std::to_string(std::min(folderLookup.Done() + 1, folderLookup.Total())) +
                       " of " + std::to_string(folderLookup.Total()) + "\xE2\x80\xA6")
                    : "Look up details";
            auto lookupBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            lookupBtn->Size(136, 26).Label(btnLabel, 10.5f).Disabled(folderLookup.Running());
            lookupBtn->Tooltip("Find out who made the files listed here and which tone they belong to, ten files at a time");
            lookupBtn->onClick = [this, listedFiles, alive = std::weak_ptr<bool>(mAlive)] {
                auto& lookup = mSession.FolderLookup();
                if (lookup.Running())
                {
                    return;
                }
                const auto onProgress = [this, alive] {
                    if (!alive.lock())
                    {
                        return;
                    }
                    if (mTonesFolders)
                    {
                        ++mTonesFolders->lookupVersion;
                    }
                    Mark(kPage);
                };
                lookup.Start(listedFiles, onProgress, [this, onProgress, alive](const FolderToneLookup::Summary& summary) {
                    if (!alive.lock())
                    {
                        return;
                    }
                    onProgress();
                    if (!summary.error.empty())
                    {
                        ShowToast("Lookup failed", summary.error, true);
                        return;
                    }
                    if (summary.looked == 0)
                    {
                        return;
                    }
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
            crumbCells.push_back(Middle(lookupBtn));
            crumbCells.push_back(HGap(8));
        }
    }

    auto hintLabel = std::make_shared<Text>(mTheme, "Drag any model or IR onto a compatible node in the signal chain.", 11.0f);
    hintLabel->Colour(mTheme.TextMuted());
    crumbCells.push_back(Middle(hintLabel));

    const auto& idx = mState.localIndex;
    if (idx.known)
    {
        std::string idxText;
        if (idx.running)
        {
            idxText = "Indexing\xE2\x80\xA6 " + std::to_string(idx.scanned) + " scanned";
        }
        else if (idx.totalEntries > 0)
        {
            idxText = std::to_string(idx.totalEntries) + " indexed";
            if (idx.duplicateEntries > 0)
            {
                idxText += " \xC2\xB7 " + std::to_string(idx.duplicateEntries) +
                           (idx.duplicateEntries == 1 ? " duplicate" : " duplicates");
            }
            if (idx.offlineLocations > 0)
            {
                idxText += " \xC2\xB7 " + std::to_string(idx.offlineLocations) + " offline";
            }
            if (idx.missingLocations > 0)
            {
                idxText += " \xC2\xB7 " + std::to_string(idx.missingLocations) + " missing";
            }
            if (!idx.maintenanceAvailable)
            {
                idxText += " \xC2\xB7 maintained by Standalone";
            }
        }
        else if (!idx.maintenanceAvailable)
        {
            idxText = "Index maintained by Standalone";
        }

        if (!idxText.empty())
        {
            crumbCells.push_back(HGap(10));
            auto idxLabel = std::make_shared<Text>(mTheme, idxText, 10.5f);
            idxLabel->Colour(mTheme.TextMuted());
            crumbCells.push_back(Middle(idxLabel));
        }

        if (idx.maintenanceAvailable)
        {
            crumbCells.push_back(HGap(8));
            auto reindexBtn = std::make_shared<Button>(
                mTheme, idx.running ? "Indexing\xE2\x80\xA6" : "Reindex",
                [this] { mSession.Commands().ReindexLocalFolders(); }, Button::Style::Flat);
            reindexBtn->TextSize(10.5f);
            reindexBtn->Enabled(!idx.running);
            reindexBtn->Tooltip("Scan saved Local Folders to update content hashes, moved files, and duplicate counts");
            crumbCells.push_back(FixedWidth(74, FixedHeight(24, Middle(reindexBtn))));
        }
    }
    auto breadcrumb = FixedHeight(28, Row(crumbCells));

    // Tag filter chip strip (matches modal's Folder tab).
    Ptr tagBar;
    if (!availableTagSet.empty() || !st.activeTags.empty())
    {
        const auto chip = [this](const std::string& label, bool on, std::function<void()> act,
                                 const std::string& tooltip = {}) {
            auto c = std::make_shared<Button>(
                mTheme, label,
                [this, act] {
                    act();
                    Mark(kPage);
                },
                Button::Style::Flat);
            c->Selected(on).TextSize(10.5f);
            if (!tooltip.empty())
            {
                c->Tooltip(tooltip);
            }
            return c;
        };
        std::vector<Ptr> chips{chip("All Tags", st.activeTags.empty(), [&st] { st.activeTags.clear(); })};
        for (const auto& t : availableTagSet)
        {
            const bool on = st.activeTags.count(t) > 0;
            chips.push_back(HGap(2));
            chips.push_back(chip(
                lm::TruncateTagLabel(t), on,
                [&st, t, on] {
                    if (on)
                        st.activeTags.erase(t);
                    else
                        st.activeTags.insert(t);
                },
                t));
        }
        if (!st.activeTags.empty())
        {
            chips.push_back(HGap(2));
            chips.push_back(chip("Clear", false, [&st] { st.activeTags.clear(); }));
        }
        tagBar = FixedHeight(26, HScroll(Row(chips)));
    }

    // ── Build virtualized rows ──
    std::vector<VirtualRow> rows;
    const std::string lastVisitedNorm =
        !listing.path.empty() && st.lastVisitedChild.count(ComparablePath(listing.path))
            ? st.lastVisitedChild[ComparablePath(listing.path)]
            : std::string();

    if (!activeRoot)
    {
        auto empty = std::make_shared<Text>(
            mTheme, "No folder selected. Click \"Add Folder\xE2\x80\xA6\" to browse a folder of NAM/IR/WAV files.", 12.0f);
        empty->Colour(mTheme.TextSecondary());
        rows.push_back({48.0f, [empty] { return Pad(12, 16, 12, 16, Middle(empty)); }});
    }
    else if (!listing.error.empty())
    {
        auto err = std::make_shared<Text>(mTheme, "Error: " + listing.error, 12.0f);
        err->Colour(mTheme.Error());
        rows.push_back({48.0f, [err] { return Pad(12, 16, 12, 16, Middle(err)); }});
    }
    else
    {
        // Directories first (highlighting last-visited child when navigating Up).
        for (const auto& dir : listing.dirs)
        {
            if (!qLower.empty() && LowerAscii(dir.name).find(qLower) == std::string::npos)
            {
                continue;
            }
            const auto dirCopy = dir;
            const bool wasLastVisited = !lastVisitedNorm.empty() && ComparablePath(dir.path) == lastVisitedNorm;
            rows.push_back({36.0f, [this, dirCopy, wasLastVisited, navigateTo] {
                                auto icon = std::make_shared<Text>(mTheme, "\xF0\x9F\x93\x81", 12.0f);
                                auto name = std::make_shared<Text>(mTheme, dirCopy.name, 12.0f, Weight::Medium);
                                name->Colour(wasLastVisited ? mTheme.Accent() : mTheme.Text());
                                auto inner = PadXY(10, 6, Row({Middle(icon), HGap(8), Middle(name), Stretch()}));
                                auto btn = std::make_shared<Button>(
                                    mTheme, "", [navigateTo, path = dirCopy.path] { navigateTo(path, false); },
                                    Button::Style::Flat);
                                btn->Selected(wasLastVisited);
                                return FixedHeight(34, Over(inner, btn));
                            }});
        }

        auto& folderLookup = mSession.FolderLookup();
        std::vector<const ResourceFolderListing::File*> shownPtrs;
        shownPtrs.reserve(listedFiles.size());
        for (const auto& f : listedFiles)
        {
            shownPtrs.push_back(&f);
        }

        const auto appendFileRow = [&](const ResourceFolderListing::File& file, bool indented) {
            const auto* existing = findLibraryEntry(file);
            const auto fileTags = FolderFileTags(file, existing);
            const auto* toneDetails = folderLookup.DetailsFor(file);
            const auto fileCopy = file;
            const std::string existingId = existing ? existing->id : file.libraryId;
            const bool isFav = !existingId.empty() && IsResourceFavorite(mState, existingId);
            const bool detailsOpen = st.expandedDetailsPath == file.path;
            const std::string displayName = FolderFileDisplayName(file);
            std::string meta = FolderFileMetaLine(file, "", existing);
            const bool isOffline = file.indexStatus == "offline";
            const bool isMissing = file.indexStatus == "missing";
            const bool isUnavailable = isOffline || isMissing;
            auto appendMetaBadge = [&meta](const std::string& b) {
                if (!meta.empty())
                {
                    meta += " \xC2\xB7 ";
                }
                meta += b;
            };
            if (isOffline)
            {
                appendMetaBadge("Offline");
            }
            else if (isMissing)
            {
                appendMetaBadge(file.movedOrHasOtherCopy ? "Moved" : "Missing");
            }
            if (file.duplicateCount > 1)
            {
                appendMetaBadge("Dup \xC3\x97" + std::to_string(file.duplicateCount));
            }
            if (!existingId.empty())
            {
                appendMetaBadge("In Library");
            }
            const std::string sizeStr = FormatBytes(file.sizeBytes);
            const std::string typeBadge = file.resourceType == "ir" ? "IR" : "NAM";
            const std::string folderName = listing.name.empty() ? "Folder" : listing.name;
            const nlohmann::json detailsCopy = toneDetails ? *toneDetails : nlohmann::json();

            const float rowH = detailsOpen ? 98.0f : 48.0f;
            rows.push_back(
                {rowH,
                 [this, &st, fileCopy, existingId, isFav, isUnavailable, detailsOpen, displayName, meta, sizeStr,
                  typeBadge, folderName, fileTags, detailsCopy, indented] {
                     auto badge = std::make_shared<Text>(mTheme, typeBadge, 10.0f, Weight::SemiBold);
                     badge->Colour(isUnavailable ? mTheme.TextMuted() : mTheme.Accent());
                     auto title = std::make_shared<Text>(mTheme, displayName, 12.0f, Weight::Medium);
                     title->Colour(isUnavailable ? mTheme.TextMuted() : mTheme.Text());
                     auto sub = std::make_shared<Text>(mTheme, meta.empty() ? fileCopy.name : meta, 10.5f);
                     sub->Colour(mTheme.TextSecondary());
                     auto sizeText = std::make_shared<Text>(mTheme, sizeStr, 10.5f);
                     sizeText->Colour(mTheme.TextMuted());

                     std::vector<Ptr> right;
                     if (!isUnavailable)
                     {
                         auto loadBtn = std::make_shared<Button>(
                             mTheme, "\xE2\x96\xB6",
                             [this, fileCopy, existingId, displayName, folderName, fileTags, detailsCopy] {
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
                                                        : (fileCopy.metadata.is_object() ? fileCopy.metadata : nlohmann::json::object());
                                 if (!payload.metadata.contains("provider"))
                                 {
                                     payload.metadata["provider"] = "local";
                                 }
                                 QuickLoadResourceToChain(payload);
                             },
                             Button::Style::Flat);
                         loadBtn->TextSize(11.0f);
                         loadBtn->Tooltip("Load into first compatible signal chain node");
                         right.push_back(FixedWidth(26, Middle(loadBtn)));
                         right.push_back(HGap(4));

                         auto favBtn = std::make_shared<Button>(
                             mTheme, isFav ? "\xE2\x98\x85" : "\xE2\x98\x86",
                             [this, fileCopy, existingId, isFav, displayName, folderName, fileTags, detailsCopy] {
                                 if (!existingId.empty())
                                 {
                                     mSession.Commands().SetResourceFavorite(existingId, !isFav);
                                 }
                                 else
                                 {
                                     const auto* td = detailsCopy.is_object() ? &detailsCopy : nullptr;
                                     const auto importPayload = BuildFolderImport(
                                         fileCopy, td, fileCopy.resourceType == "ir" ? "cab" : folderName,
                                         mState.resourceFolder.path);
                                     mSession.Commands().SaveLocalLibraryResource(
                                         fileCopy.resourceType, fileCopy.path, displayName, importPayload.metadata, {}, -1,
                                         importPayload.category, fileTags);
                                 }
                                 Mark(kPage);
                             },
                             Button::Style::Flat);
                         favBtn->Selected(isFav).TextSize(12.0f);
                         favBtn->Tooltip(isFav ? "Remove from favourites" : "Add to favourites");
                         right.push_back(FixedWidth(26, Middle(favBtn)));
                         right.push_back(HGap(4));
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
                         auto removeBtn = FixedWidth(
                             62, FixedHeight(24, std::make_shared<Button>(
                                                     mTheme, "Remove",
                                                     [this, entryId = fileCopy.indexEntryId,
                                                      folderPath = mState.resourceFolder.path] {
                                                         mSession.Commands().RemoveLocalIndexEntry(entryId);
                                                         if (!folderPath.empty())
                                                         {
                                                             mSession.Commands().ListResourceFolder(folderPath);
                                                         }
                                                     },
                                                     Button::Style::Flat)));
                         right.push_back(Middle(removeBtn));
                         right.push_back(HGap(8));
                     }
                     else if (!existingId.empty())
                     {
                         auto editBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                         editBtn->Size(48, 24).Label("Edit", 10.5f);
                         editBtn->onClick = [this, type = fileCopy.resourceType, existingId, b = editBtn.get()] {
                             EditLibraryResource(type, existingId, b->Bounds());
                         };
                         right.push_back(Middle(editBtn));
                         right.push_back(HGap(8));
                     }
                     else if (!isUnavailable)
                     {
                         auto importBtn = FixedWidth(
                             48, FixedHeight(24, std::make_shared<Button>(
                                                     mTheme, "Add",
                                                     [this, fileCopy, displayName, folderName, fileTags, detailsCopy] {
                                                         const auto* td = detailsCopy.is_object() ? &detailsCopy : nullptr;
                                                         const auto importPayload = BuildFolderImport(
                                                             fileCopy, td,
                                                             fileCopy.resourceType == "ir" ? "cab" : folderName,
                                                             mState.resourceFolder.path);
                                                         mSession.Commands().SaveLocalLibraryResource(
                                                             fileCopy.resourceType, fileCopy.path, displayName,
                                                             importPayload.metadata, {}, -1, importPayload.category,
                                                             fileTags);
                                                     },
                                                     Button::Style::Flat)));
                         right.push_back(Middle(importBtn));
                         right.push_back(HGap(8));
                     }
                     right.push_back(Middle(sizeText));

                     auto rowContent = PadXY(
                         10, 6,
                         Row({HGap(indented ? 18.0f : 0.0f), FixedWidth(36, Middle(badge)), HGap(8),
                              Stretch(Col({title, VGap(2), sub}), 1.0), HGap(8), Tight(right)}));
                     auto card = FixedHeight(
                         44, Over(rowContent, el::share(Surface(mTheme.Elevated(), mTheme.Border().opacity(0.6f), 6.0f))));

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
                                                    : (fileCopy.metadata.is_object() ? fileCopy.metadata : nlohmann::json::object());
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

                     std::vector<Ptr> detailLines;
                     auto copyBtn = std::make_shared<Button>(
                         mTheme, "Copy Path",
                         [this, path = fileCopy.path] {
                             el::clipboard(path);
                             ShowToast("Path copied", path, false);
                         },
                         Button::Style::Flat);
                     copyBtn->TextSize(10.0f);
                     auto pLine = std::make_shared<Text>(mTheme, "Path: " + fileCopy.path, 10.5f);
                     pLine->Colour(mTheme.TextSecondary());
                     detailLines.push_back(
                         FixedHeight(22, Row({Stretch(Middle(pLine), 1.0), HGap(8), FixedWidth(72, Middle(copyBtn))})));
                     if (!fileTags.empty())
                     {
                         std::string tagLine = "Tags: ";
                         for (std::size_t ti = 0; ti < fileTags.size(); ++ti)
                         {
                             if (ti > 0) tagLine += ", ";
                             tagLine += fileTags[ti];
                         }
                         auto tLine = std::make_shared<Text>(mTheme, tagLine, 10.5f);
                         tLine->Colour(mTheme.TextSecondary());
                         detailLines.push_back(FixedHeight(16, tLine));
                     }
                     auto detailBox = Rounded(mTheme.Input(), 6.0f, Pad(10, 4, 10, 4, Col(detailLines)));
                     return Ptr(Col({rowVisual, VGap(4), detailBox}));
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
            const bool expanded = toggleIt != st.groupToggles.end() ? toggleIt->second : (!qLower.empty());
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
                     title->Colour(mTheme.Text());
                     auto sub = std::make_shared<Text>(mTheme, gSub, 10.5f);
                     sub->Colour(mTheme.TextSecondary());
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
            auto empty = std::make_shared<Text>(mTheme, "No folders or matching .nam / IR files here.", 12.0f);
            empty->Colour(mTheme.TextSecondary());
            rows.push_back({48.0f, [empty] { return Pad(12, 16, 12, 16, Middle(empty)); }});
        }
    }

    auto vlist = std::make_shared<VirtualList>(std::make_shared<VirtualRows>(std::move(rows)));
    if (st.pendingRestoreScroll && !listing.path.empty())
    {
        const auto it = st.scrollPositions.find(ComparablePath(listing.path));
        if (it != st.scrollPositions.end())
        {
            vlist->StartAt(it->second);
        }
        st.pendingRestoreScroll = false;
    }
    st.virtualList = vlist;

    std::vector<Ptr> pageCols{toolbar, VGap(8), breadcrumb};
    if (tagBar)
    {
        pageCols.push_back(VGap(6));
        pageCols.push_back(tagBar);
    }
    pageCols.push_back(VGap(8));
    pageCols.push_back(VScroll(vlist));
    return Pad(padX, 12.0f, padX, 12.0f, Col(std::move(pageCols)));
}
} // namespace nanoq::ui
