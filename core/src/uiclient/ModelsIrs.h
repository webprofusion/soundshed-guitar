#pragma once

/**
 * ModelsIrs.h - what Tones > "Models & IRs" works out before it draws anything, so the native UIs
 * and the web UI (core/ui/ts/resourceBrowser, tonesPanel) agree: the one tag-list parser, the
 * saved folders, the Kind choices with their counts, copies by content, what a row's line says,
 * the selection kept to the rows listed, the index query a view asks and its pages, and what a
 * delete or a cleanup did.
 *
 * The library's own filtering, sorting and pack grouping are LibraryManager.h's; a chooser's
 * list is ResourceIndex.h's.
 */

#include "uiclient/ClientState.h"
#include "uiclient/LibraryManager.h"

#include <cstdint>
#include <map>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient::models_irs
{
// ── Tags ──

/// A typed list of tags: split on commas, semicolons and new lines, each trimmed, empties
/// dropped, and a tag written twice kept once whatever its capitals (the first spelling stays).
[[nodiscard]] std::vector<std::string> ParseTagList(const std::string& text);
/// "Clean" and "clean " are one tag.
[[nodiscard]] bool SameTag(const std::string& a, const std::string& b);
[[nodiscard]] bool HasTag(const std::vector<std::string>& tags, const std::string& tag);
/// `tags` with `tag` put on, or taken off when it is there already, whatever its capitals.
[[nodiscard]] std::vector<std::string> ToggledTag(std::vector<std::string> tags, const std::string& tag);

/// A tag on a selection: on every item, or only on some (drawn as a partial pill).
struct SelectionTag
{
    std::string tag;
    int count = 0;
    bool onAll = false;
};

/// The tags the selected items carry, most shared first, then A to Z.
[[nodiscard]] std::vector<SelectionTag> SelectionTags(const std::vector<std::vector<std::string>>& tagsPerItem);

// ── Saved folders (resources.folderBrowser.roots) ──

struct SavedFolder
{
    std::string id;
    std::string path;
    std::string label;
};

/// The folders saved in the app settings; one with no label is called by its path's last part.
[[nodiscard]] std::vector<SavedFolder> SavedFolders(const nlohmann::json& appSettings);
[[nodiscard]] nlohmann::json SavedFoldersJson(const std::vector<SavedFolder>& folders);
/// The id of the saved folder at `path`, adding it to `folders` when it is not there (`added`).
std::string AddSavedFolder(std::vector<SavedFolder>& folders, const std::string& path, bool* added = nullptr);

/// A path compared whatever its slashes and capitals, and with no slash at its end.
[[nodiscard]] std::string ComparablePath(std::string path);
/// Whether `path` is `root` or lies under it.
[[nodiscard]] bool IsPathWithin(const std::string& path, const std::string& root);
/// The last part of a path ("Plexi" of "D:\Captures\Plexi\").
[[nodiscard]] std::string FolderName(const std::string& path);
/// The folder a path lies in; empty at a drive's or the tree's top.
[[nodiscard]] std::string ParentFolder(const std::string& path);

/// The breadcrumb from a saved folder down to `path`: label and path of each step, the first the
/// saved folder under its own name. Just `path` when it is not inside `root`.
[[nodiscard]] std::vector<std::pair<std::string, std::string>> Breadcrumb(const std::string& path,
                                                                          const SavedFolder& root);

// ── Sorting ──

/// The sorts a folder's files and the index take: "name" (A to Z), "recent" (newest first) and
/// "size" (largest first). Any other falls back to the name.
void SortFolderFiles(std::vector<ResourceFolderListing::File>& files, const std::string& sort);
/// The name a folder file is listed and sorted by: the engine's display name, else its file name.
[[nodiscard]] std::string ListedName(const ResourceFolderListing::File& file);

// ── The chain ──

/// The models and IRs the active preset's chain holds: library entries as "type:id", files by
/// their comparable path.
struct ChainUse
{
    std::set<std::string> keys;
    std::set<std::string> paths;

    [[nodiscard]] bool Has(const std::string& type, const std::string& id, const std::string& path) const;
};

[[nodiscard]] ChainUse ActiveChainUse(const ClientState& state);

// ── Kinds ──

/// A category as the Kind list and a row write it: "amp" is "Amps", "full-rig" "Full rigs",
/// "cab" "Cabs"; one the user made up is left as written.
[[nodiscard]] std::string KindLabel(const std::string& category);
/// Two spellings of one kind ("amp", "Amp", "Amps") match one category filter.
[[nodiscard]] bool SameCategory(const std::string& a, const std::string& b);
/// A row's kind: "Model" or "IR", then its category ("Model · Amps"); the type alone with none.
[[nodiscard]] std::string RowKind(const std::string& type, const std::string& category);

/// One line of the Kind drop-down. `type` and `category` are what the filter is set to ("all"
/// for either); a category line is indented under its type.
struct KindOption
{
    std::string label;
    std::string type = "all";
    std::string category = "all";
    int count = 0;
    bool indent = false;
};

/// The library's kinds: "All kinds", "Models" with the model categories present, "IRs" with the
/// IR categories present, each with its count. A category belongs to the type most of its
/// entries have; the known ones come in their usual order, the others A to Z.
[[nodiscard]] std::vector<KindOption> KindOptions(const std::vector<library_manager::Item>& items);
/// Builds the Kind list from aggregated `(resourceType, category, count)` rows. When `filterType`
/// is `"nam"` or `"ir"`, returns `"All Categories"` followed by that type's categories only.
[[nodiscard]] std::vector<KindOption> KindOptionsFromCounts(const std::vector<LocalIndexCategoryCount>& counts,
                                                            const std::string& filterType = {});
/// Aggregated Kind list across both Library and Local Index (falls back to Library when facets
/// have not arrived yet). Pass `"nam"` or `"ir"` for a single-type effect slot picker.
[[nodiscard]] std::vector<KindOption> AggregatedKindOptions(const ClientState& state,
                                                            const std::string& filterType = {});
/// Aggregated Tag counts across both Library and Local Index (falls back to Library when facets
/// have not arrived yet). Pass `"nam"` or `"ir"` for a single-type effect slot picker.
[[nodiscard]] std::vector<std::pair<std::string, int>> AggregatedTagCounts(const ClientState& state,
                                                                           const std::string& filterType = {});
/// Total deduplicated item count across Library and Local Index (optionally scoped to `"nam"` or `"ir"`).
[[nodiscard]] int AggregatedTotalCount(const ClientState& state, const std::string& filterType = {});
/// A folder source's kinds: "All kinds", "Models", "IRs" (its files carry no category to trust).
[[nodiscard]] std::vector<KindOption> FolderKindOptions();

/// `items` without what is neither a model nor an IR: the library holds other things too, and
/// this page lists, counts and tags only these two.
[[nodiscard]] std::vector<library_manager::Item> ModelsAndIrs(std::vector<library_manager::Item> items);
/// The library as the page lists it: its models, then its IRs.
[[nodiscard]] std::vector<library_manager::Item> LibraryItems(const ClientState& state);
/// What the Kind button says for a filter's type and category.
[[nodiscard]] std::string KindButtonLabel(const std::string& type, const std::string& category);

// ── Copies ──

/// What says two library entries hold the same file: the content hash, else the file hash.
[[nodiscard]] std::string ContentKey(const LibraryResource& resource);
/// How many entries share each content key (only keys more than one entry has).
[[nodiscard]] std::map<std::string, int> CopyCounts(const std::vector<library_manager::Item>& items);
/// The entries holding the content `key`.
[[nodiscard]] std::vector<library_manager::Item> CopiesOf(const std::vector<library_manager::Item>& items,
                                                          const std::string& key);
/// "3 copies".
[[nodiscard]] std::string CopiesLabel(int count);

// ── Rows ──

/// What a row's line says, in the order drawn: kind, "by" creator, architecture, gear, tone type,
/// source and size, each empty when there is none; then its tags. Gear nobody filled in
/// (library_manager::IsPlaceholderGear) is left out.
struct RowFacts
{
    std::string kind, creator, architecture, gear, toneType, source, size;
    std::vector<std::string> tags;

    /// The parts after the creator, joined by " · ".
    [[nodiscard]] std::string Rest() const;
};

[[nodiscard]] RowFacts LibraryRowFacts(const library_manager::Item& item);
/// A folder file's; with its library entry when it has one, whose category and tags then stand.
[[nodiscard]] RowFacts FolderRowFacts(const ResourceFolderListing::File& file, const LibraryResource* entry);

/// The library entry a folder file is: by its id, else by its path. Null for one not added.
[[nodiscard]] const LibraryResource* LibraryEntryOf(const ClientState& state, const ResourceFolderListing::File& file);

/// What an index entry's state badge says: "Drive not connected", "Moved", "Not found", or nothing.
[[nodiscard]] std::string IndexStateLabel(const ResourceFolderListing::File& file);

// ── Selection ──

/// Keeps `selected` to the keys still listed. True when it dropped any.
bool PruneSelection(std::set<std::string>& selected, const std::vector<std::string>& listed);
/// The keys from `anchor` to `key` in `listed`, both included (a Shift-click's range); just `key`
/// when either is not listed.
[[nodiscard]] std::vector<std::string> RangeBetween(const std::vector<std::string>& listed, const std::string& anchor,
                                                    const std::string& key);

// ── The index: one query, in pages ──

inline constexpr int kIndexPageSize = 200;

/// What an index view asks for. `status` is "" (any), "missing", "offline", "inLibrary" or
/// "notInLibrary"; `sort` one of SortFolderFiles'.
struct IndexQuery
{
    std::string folderPath; // limited to this folder and everything below it; empty: every folder
    std::string query;
    std::string type = "all";     // "all", "nam", "ir"
    std::string category = "all"; // "all" or category spelling
    std::string status;
    std::vector<std::string> tags;
    bool favourites = false;
    bool excludeInLibrary = false; // for the combined "All" view: only files not already in the library
    std::string contentHash;       // only this file, one row per place it lies
    std::string sort = "name";

    [[nodiscard]] bool operator==(const IndexQuery&) const = default;
};

/// One entry in a merged "All" (Library + Indexed Folders) listing.
struct AllRowRef
{
    bool isLibrary = true;
    std::size_t index = 0;
};

/// Result of merging filtered Library items and paged unimported Indexed Folder files.
struct MergedAllRows
{
    std::vector<AllRowRef> order;
    std::size_t shown = 0;
    bool hasMore = false;
};

/// Merges filtered Library items and paged unimported Indexed Folder files in the active sort order
/// ("name", "recent", or "size"), deduplicating by library id, path, and content hash. While more
/// index pages remain (`indexHasMore`), library items sorting after the last loaded index file wait
/// for subsequent pages so the visible prefix stays in global sort order.
[[nodiscard]] MergedAllRows MergeAllItems(const std::vector<library_manager::Item>& libraryItems,
                                          const std::vector<ResourceFolderListing::File>& indexFiles, int indexTotal,
                                          bool indexHasMore, const std::string& sort);

/// The queryLocalIndex payload for one page of `query`, starting at `offset`.
[[nodiscard]] nlohmann::json IndexRequest(const IndexQuery& query, const std::string& requestId, int offset);

/// The rows an index view has so far, page after page.
struct IndexPages
{
    std::vector<ResourceFolderListing::File> files;
    std::vector<std::pair<std::string, int>> tagCounts;
    int total = 0;
    bool hasMore = false;
    bool loading = false;  // a page was asked for and has not come
    bool answered = false; // the first page of the query in force has come
    std::string pendingId; // the request an answer is awaited for
    int sequence = 0;

    /// A new query: its first page is asked for under the id returned. The rows shown stay until
    /// the answer comes.
    [[nodiscard]] std::string Begin();
    /// The next page of the same query; empty when there is no more or one is on its way.
    [[nodiscard]] std::string More();
    /// Takes an answer: the first page replaces the rows, a later one is added to them. False for
    /// an answer to a request no longer waited for. An answer with no total is the whole list.
    bool Accept(const LocalIndexResults& reply);
};

/// "Show more (200 of 893)".
[[nodiscard]] std::string ShowMoreLabel(std::size_t shown, std::size_t total);
/// The toolbar's count: "728", or "12 of 728" when a filter keeps only some.
[[nodiscard]] std::string CountLabel(std::size_t shown, std::size_t total);
/// A count with its thousands apart: "25,736".
[[nodiscard]] std::string Grouped(std::int64_t count);

// ── Results ──

/// What a delete or a cleanup did: "Removed 12. Skipped 3 that are in use." A skip for another
/// reason is said apart; nothing removed and nothing skipped is "Nothing to remove."
[[nodiscard]] std::string CleanupResultText(int removed, int skipped, int skippedUsed);

// ── Details ──

struct Fact
{
    std::string label;
    std::string value;
};

/// A capture's own facts for the details panel, each once: creator, gear, tone type,
/// architecture, sample rate and date. `shownKeys`, when given, receives the metadata keys these
/// were read from, which "All metadata" then has no need to repeat.
[[nodiscard]] std::vector<Fact> CaptureFacts(const nlohmann::json& metadata, const std::string& type,
                                             std::set<std::string>* shownKeys = nullptr);
/// Whether an entry or a file is matched to a Tone3000 tone (its metadata names one).
[[nodiscard]] bool IsToneMatched(const nlohmann::json& metadata);
} // namespace guitarfx::uiclient::models_irs
