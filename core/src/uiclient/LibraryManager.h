#pragma once

/**
 * LibraryManager.h - the library half of Tones > Models & IRs, as the web UI's
 * settings/libraryView.ts, libraryData.ts and libraryCleanup.ts: every model and IR in the
 * library, filtered by a search, type, creator, source and category, listed one per row or
 * grouped by the Tone3000 tone (or pack) they came from, and the cleanup of imported ones no
 * preset or blend uses.
 *
 * Unlike a chooser (ResourceIndex.h) nothing is deduplicated or left out: a missing file is listed,
 * flagged, so it can be pointed at again.
 */

#include "config/AppConfig.generated.h"
#include "uiclient/ClientState.h"

#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient
{
class UiCommands;
}

namespace guitarfx::uiclient::library_manager
{
/// Where a resource came from (inferResourceOrigin): "Tone3000", "Imported", "Local", "Built-in",
/// or "Unknown" with no file. Its metadata's provider first, else its file's place.
[[nodiscard]] std::string Origin(const LibraryResource& resource);

/// Content that came with the app, by its `provider`: the player cannot rename, tag or delete it.
/// `factoryProviders` in logic-cases.json.
[[nodiscard]] bool IsFactoryProvider(const std::string& provider);
/// An origin's name, as shown.
[[nodiscard]] std::string OriginLabel(const std::string& origin);
/// "Model", "IR", else the type in capitals.
[[nodiscard]] std::string TypeLabel(const std::string& type);

/// The manager's filters, as the web's selects: "all" passes everything.
struct Filter
{
    std::string query;
    std::string type = "all"; // "all", "nam", "ir"
    std::string creator = "all";
    std::string source = "all"; // "all", "built-in", "local", "tone3000", "imported"
    std::string category = "all";
    std::string architecture = "all"; // "all", "A1", "A2" (models only)
    std::string usage = "all";        // "all", "used", "unused", "missing"
    std::string sort = "name";        // "name", "recent", "creator", "used", "size"
    bool favoritesOnly = false;
    std::vector<std::string> tags; // the tag chips on: an entry needs every one (none: any entry)
    bool grouped = true;           // Group packs (with standalone items inline) or flat list
};

/// One library entry and its type.
struct Item
{
    const LibraryResource* resource = nullptr;
    std::string type;
};

/// Every model and IR in the library, in the order the engine lists them.
[[nodiscard]] std::vector<Item> AllItems(const ClientState& state);
/// Those the type filter keeps, which the category and creator choices are made from.
[[nodiscard]] std::vector<Item> OfType(const std::vector<Item>& items, const std::string& type);
/// The categories and creators among `items`, each once, sorted.
[[nodiscard]] std::vector<std::string> Categories(const std::vector<Item>& items);
[[nodiscard]] std::vector<std::string> Creators(const std::vector<Item>& items);
/// The tags among `items` (their tags and metadata.tags, ResourceTags), each once, sorted: the
/// tag chips.
[[nodiscard]] std::vector<std::string> Tags(const std::vector<Item>& items);
/// Tag -> occurrence count among `items`, sorted by count descending then tag name ascending.
[[nodiscard]] std::vector<std::pair<std::string, int>> TagCounts(const std::vector<Item>& items);
/// What the filters keep: type, category, source, creator, the tags (compared trimmed, spaces
/// single and lower case), then the search over name, id, category, description, path, creator,
/// gear and tags. Sorted as `filter.sort` says; "name" is plain A to Z.
[[nodiscard]] std::vector<Item> Filtered(const ClientState& state, const Filter& filter);

/// A Tone3000 tone or a pack its entries came from (groupLibraryItemsByTone): entries with no
/// tone are not grouped.
struct ToneGroup
{
    std::string groupId;
    std::string title;
    std::string typeLabel;     // the one type, or "Mixed"
    std::string categoryLabel; // the one category, or "Multiple"
    std::string originLabel;   // the one origin, or "Mixed"
    std::string author;        // the first entry's authorUsername
    std::vector<Item> items;
};

/// The groups among `items`, by title.
[[nodiscard]] std::vector<ToneGroup> GroupByTone(const std::vector<Item>& items);

/// Unified pack/row entry matching the web UI's `groupLibraryByPack`: multi-item packs
/// (Tone3000 tones or factory archives) become collapsible groups, while singletons and
/// local/standalone resources remain visible as plain rows in the same list.
struct PackEntry
{
    bool isPack = false;
    std::string packKey;
    std::string title;
    std::string creator;
    std::string resourceType; // "nam" | "ir" | "mixed"
    std::vector<Item> items;
};

[[nodiscard]] std::vector<PackEntry> GroupByPack(const ClientState& state, const std::vector<Item>& items,
                                                 const std::string& sortMode = "name");
/// A title for a pack that carries none (the web's packTitleFromNames): what its members' names
/// start with in common, cut back to a whole word ("JCM800 Clean", "JCM800 Crunch" -> "JCM800").
/// With less than three characters in common, the first name and how many more there are.
[[nodiscard]] std::string PackTitleFromNames(const std::vector<std::string>& names);

/// The line under a row's name: type, category ("Uncategorized" for none), origin, "by" its
/// creator, and its tags as #tags.
[[nodiscard]] std::string RowMeta(const Item& item);
/// The line under a group's title: type, category, origin, its count and its author.
[[nodiscard]] std::string GroupMeta(const ToneGroup& group);
/// "Showing N of M resources", or "... (grouped)" counting groups.
[[nodiscard]] std::string Summary(std::size_t shown, std::size_t total, bool grouped);

/// Gear a capture was never given: a "…-make …-model" left as it came, or a word for nothing
/// (isPlaceholderGear in tagSuggestions.ts). Never shown on a row, nor offered as a tag.
[[nodiscard]] bool IsPlaceholderGear(const std::string& gear);

/// A row's file action: a local file's path is changed in place ("Change Path", or "Set Path"
/// when it is missing); none for another, whose file is the library's own copy.
[[nodiscard]] std::string PathActionLabel(const Item& item);
/// Whether a row has Edit: everything but what came with the app.
[[nodiscard]] bool CanEdit(const Item& item);

/// What "Remove unused" offers to remove for a scope ("all", "nam", "ir"): every unused
/// resource stored under Soundshed's app data (Tone3000 downloads, imported archives, etc.),
/// never external local disk files or built-in assets.
[[nodiscard]] std::vector<Item> CleanupCandidates(const ClientState& state, const std::string& scope);

struct CleanupSummary
{
    std::size_t count = 0;
    std::uint64_t bytes = 0;
};

[[nodiscard]] CleanupSummary CleanupStats(const ClientState& state, const std::string& scope);
/// Removes `items` and their files (cleanupResourceLibrary); the engine skips ones in use.
void RemoveUnused(UiCommands& commands, const std::string& scope, const std::vector<Item>& items);

/// Truncates a tag label to `maxChars` UTF-8 code points + "..." ("…") when longer.
inline constexpr std::size_t kResourceTagMaxChars = 24;
[[nodiscard]] std::string TruncateTagLabel(const std::string& tag, std::size_t maxChars = kResourceTagMaxChars);

/// Replaces `oldTag` (matched case-insensitively) with `newTag` in `tags`, or removes it when
/// `newTag` is empty/whitespace. Returns {updatedTags, changed}.
struct TagReplaceResult
{
    std::vector<std::string> tags;
    bool changed = false;
};

[[nodiscard]] TagReplaceResult ReplaceTagInList(const std::vector<std::string>& tags, const std::string& oldTag,
                                                const std::string& newTag);
/// True when any built-in (non-editable) item in `allItems` carries `tag` (case-insensitively).
[[nodiscard]] bool IsBuiltInTag(const std::vector<Item>& allItems, const std::string& tag);

// ── Suggested tags (the web UI's resourceBrowser/tagSuggestions.ts) ─────────────────────────────
/// What is known about a model or IR that tags can be suggested from.
struct TagSuggestionSubject
{
    std::string name;
    std::string gear;     // its gear's make and model, when its metadata names them
    std::string toneType; // its metadata's tone type
    std::string folder;   // the folder a file sits in, which often names the amp or the pack
    std::vector<std::string> tags;
};

/// Tags `subject` could carry and does not, best first: the ones its pack-mates carry
/// (`siblingTags`, most shared first), the library's own tags that its name, gear, tone type or
/// folder spell out as whole words, its tone type and gear, a speaker layout in its name ("4x12")
/// and a few voicing words ("clean", "high gain"). A tag is spelled as `knownTags` spells it.
[[nodiscard]] std::vector<std::string> SuggestTags(const TagSuggestionSubject& subject,
                                                   const std::vector<std::string>& knownTags,
                                                   const std::vector<std::vector<std::string>>& siblingTags = {},
                                                   std::size_t limit = 6);
/// For several at once: what suits the most of them comes first.
[[nodiscard]] std::vector<std::string> SuggestTagsForMany(const std::vector<TagSuggestionSubject>& subjects,
                                                          const std::vector<std::string>& knownTags,
                                                          std::size_t limit = 6);
/// Every tag in the library, each once as it is first spelled: SuggestTags' `knownTags`.
[[nodiscard]] std::vector<std::string> KnownTags(const ClientState& state);
/// A library entry as a subject: its name (else id), its metadata's gearMake and gearModel, its
/// toneType and its tags.
[[nodiscard]] TagSuggestionSubject TagSubjectFor(const Item& item);
/// The key of the pack an entry belongs to, as GroupByPack keys it ("tone:<id>",
/// "archive:<key>"); empty for one that came on its own.
[[nodiscard]] std::string PackKeyOf(const LibraryResource& resource);
/// Suggestions for an entry being edited as `name` with `tags`, its pack-mates' tags first.
[[nodiscard]] std::vector<std::string> SuggestTagsForItem(const ClientState& state, const Item& item,
                                                          const std::string& name, const std::vector<std::string>& tags,
                                                          std::size_t limit = 6);

// ── Saved filters (the web UI's tonesPanel/savedFilters.ts) ──────────────────────────────────────
/// The app setting both UIs keep them in: an array of flat objects, a Filter's fields and a name.
inline constexpr const char* kSavedFiltersSetting = settings::kResourcesSavedFilters;
inline constexpr std::size_t kMaxSavedFilters = 24;
inline constexpr std::size_t kMaxSavedFilterName = 40;

/// A search, its selects, the favourites switch and the tag chips, kept under a name.
struct SavedFilter
{
    std::string name;
    Filter filter;
};

/// Reads the setting, dropping what is not a named filter (and a tag that is not text); the
/// first kMaxSavedFilters.
[[nodiscard]] std::vector<SavedFilter> ParseSavedFilters(const nlohmann::json& setting);
/// A name as a filter is saved under: trimmed, at most kMaxSavedFilterName characters.
[[nodiscard]] std::string SavedFilterName(const std::string& name);
/// The setting's value for `filters`.
[[nodiscard]] nlohmann::json SavedFiltersJson(const std::vector<SavedFilter>& filters);
/// `filters` with `filter` saved as `name` (trimmed, at most kMaxSavedFilterName characters):
/// in place of one of that name whatever its case, otherwise at the end.
[[nodiscard]] std::vector<SavedFilter> WithSavedFilter(std::vector<SavedFilter> filters, const std::string& name,
                                                       const Filter& filter);
/// Whether anything is narrowing the list. The sort order and the grouping are not filters.
[[nodiscard]] bool IsFilterActive(const Filter& filter);
/// The same search (trimmed, whatever its case), selects, favourites switch and tags (as a set,
/// compared as the tag chips are), whatever the sort order.
[[nodiscard]] bool SameFilter(const Filter& a, const Filter& b);
/// What a filter keeps, in a few words: `♥ NAM A2 by sam Unused #gold "plexi"`, or "Everything".
[[nodiscard]] std::string DescribeFilter(const Filter& filter);
} // namespace guitarfx::uiclient::library_manager
