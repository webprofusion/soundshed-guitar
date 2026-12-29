#pragma once

// Tones > "Models & IRs": the resource library and the saved folders as one page. A rail down
// the side picks the source (the library, its favourites, a saved filter; every indexed folder,
// or one saved folder); one toolbar filters whatever the source lists; a chips row says what is
// in force; a folder source has its path; then the list, and a bulk bar docked under it while
// rows are ticked.
//
// A part of the shell with its own state (a friend of Shell, which builds it the first time the
// page shows). Each region sits in a slot and is made again alone: a keystroke in the search box
// refills the list and the count, a tick only the bulk bar (the row redraws itself), and a
// change in the library the rail's counts, the toolbar's figures and the list. What the page
// works out before drawing is uiclient/ModelsIrs.h's, shared with the web UI's rules.
//
// ModelsIrsPage.cpp holds the page, its rail and its sources; ModelsIrsToolbar.cpp the toolbar,
// the chips, the path and their menus; ModelsIrsList.cpp the rows; ModelsIrsBulk.cpp the bulk
// bar, the tags dialog and the tools.

#include "ui/library/ModelsIrsWidgets.h"
#include "ui/library/ResourceRow.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/VirtualList.h"

#include "uiclient/FolderToneLookup.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/ResourceThumbnails.h"

#include <map>
#include <memory>
#include <set>
#include <string>
#include <vector>

namespace nanoq::ui
{
class ModelsIrsPage
{
  public:
    using File = guitarfx::uiclient::ResourceFolderListing::File;
    using Filter = guitarfx::uiclient::library_manager::Filter;
    using Item = guitarfx::uiclient::library_manager::Item;
    using SavedFolder = guitarfx::uiclient::models_irs::SavedFolder;

    explicit ModelsIrsPage(Shell& shell);
    ~ModelsIrsPage();

    /// What the rail picks.
    enum class Source
    {
        All,
        Library,
        Favourites,
        SavedFilter,
        AllFolders,
        Folder,
        Collection // composites, blends or layouts (Shell::BuildCollection)
    };

    /// The page's regions, each made again alone.
    enum Part : unsigned
    {
        kRail = 1,
        kToolbar = 2,
        kCount = 4,
        kChips = 8,
        kPath = 16,
        kList = 32,
        kBulk = 64,
        kAll = 127
    };

    /// The page, under the Tones strip.
    [[nodiscard]] Ptr Build();
    /// What the whole page is built again for: its width and layout. Everything else refills a region.
    /// (Of a shell rather than of a page: asked before the page is first made.)
    [[nodiscard]] static std::string Signature(const Shell& shell);
    /// Shows the library, or (`folders`) the saved folders: what a link to either old tab comes to.
    void Open(bool folders);
    void OpenCollection(LibraryCollection collection);
    [[nodiscard]] bool ShowsCollection() const;
    void LibraryChanged();  // the library, or what uses it (Topic::Resources)
    void FoldersChanged();  // a listing, an index answer or status, a folder picked (Topic::ResourceFolders)
    void SettingsChanged(); // the saved filters, the stars, the saved folders (Topic::Session)
    void ChainChanged();    // the chain holds other models and IRs
    void RedrawRows();      // the row being listened to moved
    /// Up and Down move the highlight, Enter listens to it, Space ticks it. False for any other key.
    bool Key(const el::key_info& k);

  private:
    /// One row that can be highlighted, ticked and acted on, in the order listed.
    struct Listed
    {
        std::string key;  // "lib:<type>:<id>" or "file:<path>"
        std::string type; // "nam" or "ir"
        std::string id;   // its library entry; empty for a file not added
        std::shared_ptr<const File> file;
        float top = 0.0f; // where its row lies down the list
        bool available = true;
    };

    // ── ModelsIrsPage.cpp ──
    void Start();
    /// The source as the shared setting names it, and the page opening on the one it was left on
    /// (by this UI or the web one) and writing it when it changes.
    std::string SourceKey() const;
    void RestoreSource();
    void RememberSource();
    void Validate();
    void Refresh(unsigned parts);
    void FillNow(unsigned parts, bool relayout);
    void RebuildFiles();
    [[nodiscard]] Ptr BuildRail();
    void SetSource(Source source, const std::string& id = {});
    void OpenFolder(const std::string& path, bool restoreScroll);
    /// A filter, the source or the folder changed: the data is asked for again where it must be,
    /// and the regions that follow are refilled (the selection is pruned as the list is).
    void ViewChanged(unsigned parts = kToolbar | kCount | kChips | kPath | kList);
    void EnsureData(bool force);
    void AddFolder();
    void OpenFolderMenu(const SavedFolder& folder, el::rect anchor);
    void OpenSourceMenu(el::rect anchor);
    [[nodiscard]] std::string SourceLabel() const;
    [[nodiscard]] bool AllSource() const;
    [[nodiscard]] bool LibrarySource() const;
    /// A folder source shown through the index: every folder, or one with a search, a tag, a
    /// status, the star filter or a file's copies in force.
    [[nodiscard]] bool IndexView() const;
    [[nodiscard]] Ptr SourceButton();
    [[nodiscard]] std::optional<SavedFolder> Root() const;
    [[nodiscard]] Filter EffectiveFilter() const;
    [[nodiscard]] guitarfx::uiclient::models_irs::IndexQuery WantedQuery() const;
    [[nodiscard]] bool Showing() const;
    [[nodiscard]] std::size_t IndexStamp() const;
    [[nodiscard]] std::size_t IndexCountsStamp() const;
    void SetSearch(const std::string& text);
    [[nodiscard]] const Listed* Find(const std::string& key) const;
    [[nodiscard]] float MainWidth() const;

    // ── ModelsIrsToolbar.cpp ──
    [[nodiscard]] Ptr BuildToolbar();
    /// The bar over the page in a phone-sized window: the pages and the sources, the search and what
    /// narrows it. A collection has the first two alone.
    [[nodiscard]] Ptr BuildPhoneBar();
    [[nodiscard]] std::vector<MenuItem> SortItems();
    [[nodiscard]] Ptr BuildCount();
    [[nodiscard]] Ptr BuildChips();
    [[nodiscard]] Ptr BuildPath();
    void OpenKindMenu(el::rect anchor);
    [[nodiscard]] Shell::TagFilter Tags();
    void OpenSortMenu(el::rect anchor);
    void OpenFiltersMenu(el::rect anchor);
    void OpenToolsMenu(el::rect anchor);
    void SaveFilters();
    void ResetFilters();
    void ClearChips();
    [[nodiscard]] int FiltersSet() const;
    [[nodiscard]] bool AnythingFiltered() const;
    [[nodiscard]] std::vector<std::pair<std::string, int>> TagCounts() const;

    // ── ModelsIrsList.cpp ──
    [[nodiscard]] Ptr BuildList();
    void AddAllRows(std::vector<VirtualRow>& rows);
    void AddLibraryRows(std::vector<VirtualRow>& rows);
    void AddFolderRows(std::vector<VirtualRow>& rows);
    void AddIndexRows(std::vector<VirtualRow>& rows);
    void AddFileRow(std::vector<VirtualRow>& rows, std::shared_ptr<const File> file, bool showFolder);
    void AddEntryRow(std::vector<VirtualRow>& rows, const Item& item, int copies, const std::string& packTitle);
    void AddDetailsRow(std::vector<VirtualRow>& rows, const Listed& listed, bool groupMember = false);
    void AddMessage(std::vector<VirtualRow>& rows, const std::string& title, const std::string& hint,
                    const std::string& action = {}, std::function<void()> onAction = {});
    void Note(Listed listed);
    void Push(std::vector<VirtualRow>& rows, float height, std::function<el::element_ptr()> make);
    void FillSpec(resource_browser::RowSpec& spec, const std::string& key);
    [[nodiscard]] Ptr WithDrag(Ptr row, const std::string& key, bool available);
    void OpenPackMenu(const std::string& title, std::vector<std::pair<std::string, std::string>> unused,
                      el::rect anchor);
    [[nodiscard]] std::string ListKey() const;
    [[nodiscard]] float ListWidth() const;
    void Tick(const std::string& key, bool range);
    void Listen(const std::string& key);
    void ToggleDetails(const std::string& key);
    void ToggleDetailsUsedBy(const std::string& key);
    [[nodiscard]] std::optional<Shell::ResourceChainDrag> PayloadFor(const std::string& key) const;
    [[nodiscard]] std::shared_ptr<artist::image> Thumbnail(const std::string& type, const std::string& id) const;
    void Reveal(const std::string& key);

    // ── ModelsIrsBulk.cpp ──
    [[nodiscard]] Ptr BuildBulk();
    void OpenTagsDialog(std::vector<std::string> keys);
    void OpenTagManager();
    void ImportFiles();
    void IdentifyOnTone3000(std::vector<File> files);
    [[nodiscard]] std::vector<File> FilesToIdentify() const;
    void SetCategoryOfSelection();
    void FavouriteSelection();
    void AddSelectionToLibrary();
    void DeleteSelection();
    void RemoveUnused(el::rect anchor);
    [[nodiscard]] std::vector<const Listed*> SelectedRows() const;
    void ApplyTags(const std::vector<std::string>& keys, const std::vector<std::string>& add,
                   const std::vector<std::string>& remove);

    Shell& s;

    // Where it is looking.
    Source mSource = Source::Library;
    std::string mRememberedSource; // the source key last read from or written to the settings
    std::string mSavedName;        // the saved filter in force (Source::SavedFilter)
    std::string mRootId;           // the saved folder (Source::Folder)
    std::string mFolderPath;       // the directory shown in it
    LibraryCollection mCollection = LibraryCollection::Composites; // Source::Collection
    Filter mFilter;            // one grammar for every source: a folder source uses what applies to it
    std::string mFolderStatus; // a folder source's status: "", "inLibrary", "notInLibrary", "missing", "offline"
    std::string mCopiesKey, mCopiesName; // "Copies of <name>": the content whose copies are listed

    // What is listed, ticked and open.
    std::vector<Listed> mListed;
    std::map<std::string, std::size_t> mListedAt;
    std::set<std::string> mSelected;
    std::string mAnchor;    // the last row ticked: a Shift-click's range starts there
    std::string mHighlight; // the keyboard's place
    std::string mDetails;   // the row showing its details
    std::set<std::string> mOpenPacks;
    std::map<std::string, std::string> mOpenPackSections; // "models" | "details" per open pack
    std::size_t mShown = 0, mTotal = 0;                   // what the count says: rows listed, of how many there are
    float mListHeight = 0.0f;                             // the rows' heights summed while they are added
    bool mFootPad = false;                                // the list ends clear of the audition bar
    guitarfx::uiclient::models_irs::ChainUse mChain;      // what the chain holds, as the list was made

    // A folder source's data.
    guitarfx::uiclient::models_irs::IndexPages mPages;
    guitarfx::uiclient::models_irs::IndexQuery mAsked;
    bool mAskedOnce = false;
    std::string mListingAsked;                       // the folder a listing is awaited for
    std::vector<std::shared_ptr<const File>> mFiles; // the files shown: a listing's (sorted) or the index pages'
    std::vector<guitarfx::uiclient::ResourceFolderListing::Dir> mDirs; // the listing's subfolders
    std::string mFilesPath;                                            // the folder mFiles is the listing of
    std::string mFilesError;                                           // why it could not be read
    bool mFilesTruncated = false;                                      // the folder holds more than a listing carries
    std::map<std::string, std::string> mFolderByRoot;                  // where each saved folder was left
    std::size_t mIndexStamp = 0;                                       // of the index's status, as last drawn
    std::size_t mIndexCountsStamp = 0;                                 // of the index's location counts
    bool mIndexKnown = false;                                          // status was known on the last check
    std::size_t mListingStamp = static_cast<std::size_t>(-1);          // of the listing held, to see more of it come
    bool mScanning = false;                       // a scan was running when the status was last read
    std::set<std::string> mUnreachable;           // saved folders whose listing failed: their drive is away
    std::map<std::string, float> mScrollByFolder; // where each folder was scrolled to, for Up
    bool mRestoreScroll = false;

    // The regions.
    SlotPtr mRailSlot, mToolbarSlot, mCountSlot, mChipsSlot, mPathSlot, mListSlot, mBulkSlot;
    std::shared_ptr<el::basic_input_box> mSearchBox; // kept, with its focus, across refills
    Ptr mSearchElement;
    std::shared_ptr<VirtualList> mList;
    std::string mListKey; // the view the list shows: the same one built again stays where it was scrolled
    unsigned mPosted = 0; // the parts a posted refill will make
    bool mBuilt = false;
    bool mStarted = false;
    bool mBulkShown = false;

    // The tone pictures the rows show.
    std::unique_ptr<guitarfx::uiclient::ResourceThumbnailFetcher> mThumbnails;
    std::vector<guitarfx::uiclient::Subscription> mSubscriptions;
    int mToneListener = 0;
};
} // namespace nanoq::ui
