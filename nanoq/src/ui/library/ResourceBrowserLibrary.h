#pragma once

// Consolidated Library + Folders view for the Effect Resource Picker dialog
// (ResourceBrowser.cpp), mirroring Tones > Models & IRs (ModelsIrsPage.h) and the
// WebView picker (core/ui/ts/resourceBrowser/pickerLibraryView.ts):
//   - Left rail with All, LIBRARY (All library, Favourites, type-compatible saved filters,
//     + Add file… when not pick-only) and FOLDERS (All folders, saved roots with context
//     menu, + Add folder…), collapsing to a Source dropdown on narrow dialogs (and hiding
//     FOLDERS in pick-only mode).
//   - Unified toolbar with Search, aggregated Category selector, ♥ Favourites,
//     aggregated Tags popover + Manage tags…, Sort, Filters popover, ⋯ Tools, and item count.
//   - Active filter chips row and folder path/default-location/problems bar.
//   - Pick-mode Library list (pack-grouped) or virtualized Folder/Index list.

#include "ui/library/ModelsIrsWidgets.h"
#include "ui/library/ResourceBrowserParts.h"
#include "ui/library/ResourceRow.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/VirtualList.h"

#include "uiclient/FolderToneLookup.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/ResourceThumbnails.h"
#include "uiclient/TonesBrowse.h"

#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

namespace nanoq::ui
{
struct PickerLibraryMemorySnapshot
{
    std::string
        sourceKey; // "library:all", "library:favourites", "library:saved:<name>", "folders:all", "folders:root:<id>"
    std::string query;
    std::string category; // "" = all
    std::string arch;
    std::string creator;
    std::string source; // "all", "built-in", "local", "tone3000", "imported"
    std::string usage;  // "all", "used", "unused", "missing"
    std::string sort = "name";
    std::string folderStatus; // "", "inLibrary", "notInLibrary", "missing", "offline"
    std::vector<std::string> tags;
    bool favouritesOnly = false;
    std::map<std::string, bool> openPacks;
    std::string sessionFolderRootId;
    std::string sessionFolderPath;
    std::map<std::string, float> folderScrollPositions;
    std::map<std::string, std::string> lastVisitedChildByParent;
};

class PickerLibraryPane : public std::enable_shared_from_this<PickerLibraryPane>
{
  public:
    using File = guitarfx::uiclient::ResourceFolderListing::File;
    using Filter = guitarfx::uiclient::library_manager::Filter;
    using Item = guitarfx::uiclient::library_manager::Item;
    using SavedFolder = guitarfx::uiclient::models_irs::SavedFolder;

    enum class Source
    {
        All,
        Library,
        Favourites,
        SavedFilter,
        AllFolders,
        Folder
    };

    enum Part : unsigned
    {
        kRail = 1,
        kToolbar = 2,
        kCount = 4,
        kChips = 8,
        kPath = 16,
        kList = 32,
        kAll = 63
    };

    struct Callbacks
    {
        std::function<void(const std::string& resourceId, const std::string& filePath, bool fromFolder)> onPreview;
        std::function<void(const std::string& resourceId, const std::string& filePath, bool fromFolder)> onConfirm;
        std::function<void()> onBrowseFile;
        std::function<void(const guitarfx::uiclient::tone3000::Tone& tone, const std::string& arch)> onOpenSource;
        std::function<std::shared_ptr<artist::image>(const std::string& resourceId)> thumbnailFor;
        guitarfx::uiclient::ResourceThumbnailFetcher* thumbnails = nullptr;
    };

    struct Config
    {
        std::string nodeId;
        std::string resourceType;
        int resourceIndex = -1;
        resource_browser::SlotRole role;
        std::string categoryHint;
        bool pickOnly = false;
        float dialogWidth = 900.0f;
        std::string selectedId;
        std::string selectedPath;
        PickerLibraryMemorySnapshot memory;
        Callbacks callbacks;
    };

    PickerLibraryPane(Shell& shell, Config config);

    /// Initializes initial source/folder requests and builds the consolidated pane element.
    [[nodiscard]] Ptr Build();

    /// The same for another width.
    [[nodiscard]] Ptr Build(float dialogWidth)
    {
        mDialogWidth = dialogWidth;
        return Build();
    }

    void SyncSelection(const std::string& resourceId, const std::string& filePath);
    void RevealLibraryEntry(const std::string& resourceId, const std::string& packKey = {});
    void ResetFiltersIfEntryHidden(const std::string& resourceId);
    void ScrollSelectedIntoView();

    /// Confirms a currently previewed folder file (adds to library in place or links existing entry).
    void ConfirmFolderFile(const std::string& filePath);

    /// Called by ResourceBrowser.cpp when engine topics arrive.
    void HandleFolderPicked(const std::string& path);
    void OnFoldersChanged();
    void OnLibraryChanged();
    void OnSettingsChanged();

    [[nodiscard]] bool IsAllSource() const;
    [[nodiscard]] bool IsFolderSource() const;

    [[nodiscard]] const std::vector<File>& ListedFolderFiles() const
    {
        return mListedFiles;
    }

    [[nodiscard]] PickerLibraryMemorySnapshot CaptureMemory() const;
    void Close();

  private:
    // ── ResourceBrowserLibrary.cpp ──
    void InitializeFromConfig();
    [[nodiscard]] std::string SourceKey() const;
    [[nodiscard]] bool ShowRail() const;
    /// Whether the favourites, tags and sort are in Filters, for want of height for a second line of
    /// tools: a phone on its side.
    [[nodiscard]] bool FoldsIntoFilters() const;
    [[nodiscard]] bool IndexView() const;
    [[nodiscard]] std::optional<SavedFolder> Root() const;
    [[nodiscard]] std::optional<std::pair<std::string, std::string>> DefaultLocationForRole() const;
    [[nodiscard]] std::vector<guitarfx::uiclient::library_manager::SavedFilter> ScopedSavedFilters() const;
    [[nodiscard]] Filter EffectiveFilter() const;
    [[nodiscard]] guitarfx::uiclient::models_irs::IndexQuery WantedQuery() const;
    [[nodiscard]] float MainWidth() const;
    [[nodiscard]] float ListWidth() const;
    [[nodiscard]] std::string SourceLabel() const;
    [[nodiscard]] std::size_t IndexStamp() const;
    [[nodiscard]] std::size_t IndexCountsStamp() const;

    void Refresh(unsigned parts);
    void FillNow(unsigned parts, bool relayout);
    void ViewChanged(unsigned parts = kToolbar | kCount | kChips | kPath | kList);
    void EnsureData(bool force);
    void SetSource(Source source, const std::string& id = {});
    void OpenFolder(const std::string& path, bool restoreScroll);
    void RememberFolderLocation(const std::string& path);
    void SaveCurrentFolderScroll();
    void SetSearch(const std::string& text);
    void ClearChips();
    void ResetFilters();
    [[nodiscard]] int FiltersSet() const;
    [[nodiscard]] bool AnythingFiltered() const;
    [[nodiscard]] std::string FolderImportCategory() const;
    void SaveFolderFile(const File& file, const std::optional<std::string>& name,
                        const std::optional<std::string>& category, const std::optional<std::vector<std::string>>& tags,
                        bool load);

    [[nodiscard]] Ptr BuildRail();
    [[nodiscard]] Ptr BuildToolbar();
    [[nodiscard]] Ptr BuildCount();
    [[nodiscard]] Ptr BuildChips();
    [[nodiscard]] Ptr BuildPath();
    void OpenSourceMenu(el::rect anchor);
    void OpenFolderMenu(const SavedFolder& folder, el::rect anchor);
    void OpenKindMenu(el::rect anchor);
    [[nodiscard]] Shell::TagFilter Tags();
    void OpenTagManager();
    void OpenSortMenu(el::rect anchor);
    void OpenFiltersMenu(el::rect anchor);
    void OpenToolsMenu(el::rect anchor);
    void IdentifyListedOnTone3000();
    [[nodiscard]] bool CanStep(int delta) const;
    void StepSelection(int delta);

    // ── ResourceBrowserLibraryList.cpp ──
    [[nodiscard]] Ptr BuildList();
    [[nodiscard]] Ptr BuildAllList();
    [[nodiscard]] Ptr BuildLibraryList();
    [[nodiscard]] Ptr BuildFoldersList();
    [[nodiscard]] std::vector<const guitarfx::uiclient::LibraryResource*> FilteredLibraryEntries(
        std::size_t* totalOut = nullptr) const;
    void RebuildFiles();

    Shell& s;
    std::string mNodeId;
    std::string mResourceType;
    int mResourceIndex = -1;
    resource_browser::SlotRole mRole;
    std::string mCategoryHint;
    bool mPickOnly = false;
    float mDialogWidth = 900.0f;
    Callbacks mCb;

    std::string mSelectedId;
    std::string mSelectedPath;
    std::string mExpandedId;
    std::string mExpandedPath;
    std::string mPendingRevealId;

    Source mSource = Source::Library;
    std::string mSavedName;
    std::string mRootId;
    std::string mFolderPath;
    Filter mFilter;
    bool mCategoryFromSlotHint = false;
    std::string mFolderStatus;
    std::map<std::string, bool> mOpenPacks;
    std::map<std::string, std::string> mOpenPackSections;
    std::map<std::string, std::string> mFolderByRoot;
    std::string mSessionFolderRootId;
    std::string mSessionFolderPath;
    std::map<std::string, float> mFolderScrollPositions;
    std::map<std::string, std::string> mLastVisitedChildByParent;

    guitarfx::uiclient::models_irs::IndexPages mPages;
    guitarfx::uiclient::models_irs::IndexQuery mAsked;
    bool mAskedOnce = false;
    std::string mListingAsked;

    struct AllStepItem
    {
        bool isFolder = false;
        std::string id;
        std::string path;
    };

    std::vector<AllStepItem> mAllSteps;
    std::vector<File> mListedFiles;
    std::vector<guitarfx::uiclient::ResourceFolderListing::Dir> mDirs;
    std::string mFilesPath;
    std::string mFilesError;
    std::set<std::string> mUnreachable;
    std::size_t mIndexStamp = 0;
    std::size_t mIndexCountsStamp = 0;
    bool mIndexKnown = false;
    std::size_t mListingStamp = static_cast<std::size_t>(-1);
    bool mScanning = false;
    bool mRestoreScroll = false;
    std::size_t mShown = 0;
    std::size_t mTotal = 0;

    SlotPtr mRailSlot = MakeSlot();
    SlotPtr mToolbarSlot = MakeSlot();
    SlotPtr mCountSlot = MakeSlot();
    SlotPtr mChipsSlot = MakeSlot();
    SlotPtr mPathSlot = MakeSlot();
    SlotPtr mListSlot = MakeSlot();
    std::shared_ptr<el::basic_input_box> mSearchBox;
    Ptr mSearchElement;
    std::weak_ptr<el::element> mSelectedRow;
    std::weak_ptr<VirtualList> mFolderList;
    std::string mFolderListKey;
    unsigned mPosted = 0;
    bool mOpen = true;
};
} // namespace nanoq::ui
