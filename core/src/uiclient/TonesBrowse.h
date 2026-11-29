#pragma once

/**
 * TonesBrowse.h - What the Tones page's Your Presets and Tone 3000 tabs show, worked out from
 * plain data, as the web UI's tonesPanel/localPresetsModel.ts, tone3000BrowserCache.ts and the
 * parts of tone3000Browser.ts that are not drawing.
 *
 * Your Presets: the order of the cards, the tags on offer, a card's initials and the count.
 * Tone 3000: the categories, the sort names, how much of a tone is in the library, and the
 * results held for an hour so that looking at them again is not another request (Tone3000 is
 * asked only on a miss, results over an hour old, or Search / Enter / Refresh).
 */

#include "uiclient/ClientState.h"
#include "uiclient/Tone3000.h"

#include <chrono>
#include <cstdint>
#include <functional>
#include <list>
#include <optional>
#include <set>
#include <string>
#include <vector>

namespace guitarfx::uiclient
{
// ── Your Presets ─────────────────────────────────────────────────────────────

enum class LocalPresetSort
{
    Name,  // Name A-Z
    Rating // Top rated: the highest first, the unrated last, by name within a rating
};

/// The cards in order. `keepOrder` is for Recents, whose order is the point of the folder.
[[nodiscard]] std::vector<PresetSummary> SortLocalPresets(const ClientState& state, std::vector<PresetSummary> presets,
                                                          LocalPresetSort sort, bool keepOrder);

/// Every tag the presets carry, trimmed, once each, in name order (collectPresetTags).
[[nodiscard]] std::vector<std::string> CollectPresetTags(const std::vector<PresetSummary>& presets);

/// Two letters for a card with no artwork (presetInitials): the first two words' initials, else
/// the first two characters, a leading number skipped ("01 Big Muff" is BM); "?" for none.
[[nodiscard]] std::string PresetInitials(const std::string& name);

/// "12 presets", or "3 of 12 presets" when a search or a tag has narrowed them.
[[nodiscard]] std::string DescribePresetCount(std::size_t shown, std::size_t inFolder);

// ── Tone 3000 ────────────────────────────────────────────────────────────────

struct Tone3000Category
{
    const char* id;
    const char* label;
    const char* gear;     // the API's gear
    const char* platform; // "nam" or "ir": results of another platform are left out
};

/// The side list, in order: Pedals (FX), Preamps, Amps, Full Rigs, Cab IRs, Room & Reverb IRs.
[[nodiscard]] const std::vector<Tone3000Category>& Tone3000Categories();
[[nodiscard]] const Tone3000Category& Tone3000CategoryById(const std::string& id);

struct Tone3000SortOption
{
    const char* id;    // the web UI's select value: popular, recent, trending, name
    const char* label; // Most Popular, Most Recent, Trending, Name A-Z
    const char* api;   // downloads-all-time, newest, trending, best-match
};

[[nodiscard]] const std::vector<Tone3000SortOption>& Tone3000SortOptions();
[[nodiscard]] const Tone3000SortOption& Tone3000SortById(const std::string& id);

/// The tones a category shows from a page of results: those of its platform, and those that do
/// not say which they are.
[[nodiscard]] std::vector<tone3000::Tone> FilterTone3000ByPlatform(std::vector<tone3000::Tone> tones,
                                                                   const std::string& platform);

/// How much of a tone the library holds (getToneImportStatus): every model, some, or none, and
/// how many distinct models were found (NAM and IR entries whose toneId or groupId is the tone).
struct Tone3000ImportStatus
{
    enum class Kind
    {
        None,
        Partial,
        Imported
    };

    Kind kind = Kind::None;
    int importedCount = 0;
};

[[nodiscard]] Tone3000ImportStatus Tone3000ToneImportStatus(const ClientState& state, const tone3000::Tone& tone);

/// "1.2K", "34M": a count in a few characters (formatCompactCount).
[[nodiscard]] std::string FormatCompactCount(std::int64_t count);

/// Two letters for a tone with no picture (getToneInitials); "T3" for none.
[[nodiscard]] std::string Tone3000Initials(const std::string& title);

struct Tone3000ResultsRequest
{
    bool favourites = false;
    std::string categoryId;
    std::string query;
    std::string sort;
    int page = 1;
    /// A creator's username the search is limited to (Discover's creators); the category is
    /// then ignored. Their name as shown goes with it, for the "Tones by" chip.
    std::string creator;
    std::string creatorLabel;
};

struct Tone3000CachedResults
{
    Tone3000ResultsRequest request;
    std::vector<tone3000::Tone> tones;
    int page = 1;
    int totalPages = 1;
    std::chrono::system_clock::time_point fetchedAt;
};

/// The results of the last hour, one entry per request (mode, category, search ignoring case
/// and the ends' spaces, sort, page; favourites ignore all but the page), at most 40.
class Tone3000ResultsCache
{
  public:
    static constexpr std::chrono::minutes kMaxAge{60};
    static constexpr std::size_t kMaxEntries = 40;

    [[nodiscard]] static std::string Key(const Tone3000ResultsRequest& request);
    /// Under an hour old; one from the future (a clock set back) is stale.
    [[nodiscard]] static bool IsFresh(std::chrono::system_clock::time_point fetchedAt,
                                      std::chrono::system_clock::time_point now);

    /// The results for a request if they were fetched within the hour; a stale entry is dropped.
    [[nodiscard]] std::optional<Tone3000CachedResults> Find(const Tone3000ResultsRequest& request,
                                                            std::chrono::system_clock::time_point now);
    void Store(Tone3000CachedResults results);
    void Clear();

  private:
    std::list<std::pair<std::string, Tone3000CachedResults>> mEntries; // oldest stored first
};

/// "just now", "12 min ago", "over an hour ago", "3 hours ago" (describeTone3000ResultsAge).
[[nodiscard]] std::string DescribeTone3000ResultsAge(std::chrono::system_clock::time_point fetchedAt,
                                                     std::chrono::system_clock::time_point now);

// ── Tone 3000: Discover and a tone's page (Tone3000Discover.cpp) ──────────────
//
// As the web UI's tone3000DiscoverModel.ts and tone3000TonePageModel.ts: what Discover shows and
// how long it keeps it, the labels both views write, and the cache a tone page's two rows share.

/// The tab's three views: Discover (the default), Search and Favourites.
enum class Tone3000Mode
{
    Discover,
    Search,
    Favourites
};

/// What Discover shows: this week's trending top 10, the most downloaded creators, and the
/// trending tones of one other kind of gear for "Something different".
struct Tone3000DiscoverData
{
    std::vector<tone3000::Tone> trending; // best first, without the tones the app cannot load
    std::vector<tone3000::User> creators; // empty when that request failed (creatorsFailed)
    bool creatorsFailed = false;
    std::string suggestionGear; // e.g. "cab"
    std::vector<tone3000::Tone> suggestions;
    std::chrono::system_clock::time_point fetchedAt;
};

/// Discover's three answers, each nullopt when its request failed.
struct Tone3000DiscoverAnswers
{
    std::optional<std::vector<tone3000::Tone>> trending, suggestions;
    std::optional<std::vector<tone3000::User>> creators;

    /// Whether every request was answered: only then is it kept for the hour, so the next look
    /// asks again for what failed.
    [[nodiscard]] bool Complete() const
    {
        return trending && suggestions && creators;
    }
};

/// What Discover shows from its answers: the loadable trending tones cut to ten, the loadable
/// suggestions, and the creators with a username.
[[nodiscard]] Tone3000DiscoverData BuildTone3000Discover(const Tone3000DiscoverAnswers& answers,
                                                         const std::string& suggestionGear,
                                                         std::chrono::system_clock::time_point now);

/// The kinds of gear "Something different" rotates through, one a day.
[[nodiscard]] const std::vector<std::string>& Tone3000SuggestionGears();
/// Today's gear (by the UTC day of the year), so the card changes daily without a timer.
[[nodiscard]] std::string PickTone3000SuggestionGear(std::chrono::system_clock::time_point now);

/// The app loads NAM models and IRs; a tone of neither (AIDA-X) is left out.
[[nodiscard]] bool IsLoadableTone3000Tone(const tone3000::Tone& tone);
[[nodiscard]] bool IsTone3000IrTone(const tone3000::Tone& tone);

/// Suggestions to offer: those not in the library first (in trending order), then the rest; a
/// tone in `exclude` (the trending top 10, which the hero has already) is left out.
[[nodiscard]] std::vector<tone3000::Tone> OrderTone3000Suggestions(
    const std::vector<tone3000::Tone>& suggestions, const std::function<bool(const tone3000::Tone&)>& isInLibrary,
    const std::vector<tone3000::Tone>& exclude);

/// "Full rig", "Preamp", "Cab IR"; another gear capitalised; "Tone" for none.
[[nodiscard]] std::string DescribeTone3000Gear(const std::string& gear);
/// The suggestion card's plural: "cab IRs", "preamps", "pedals".
[[nodiscard]] std::string DescribeTone3000GearPlural(const std::string& gear);
/// What a tone holds: "3 IRs", "1 model · A2", "12 models · A1".
[[nodiscard]] std::string DescribeTone3000Contents(const tone3000::Tone& tone);

/// The name to show for a creator: their display name, else their username without a leading
/// @, else "community".
[[nodiscard]] std::string Tone3000CreatorLabel(const tone3000::Tone& tone);
[[nodiscard]] std::string Tone3000CreatorLabel(const tone3000::User& user);
/// The tone's creator's username without a leading @; empty when it has none.
[[nodiscard]] std::string Tone3000CreatorUsername(const tone3000::Tone& tone);

/// What a tone page's Back says: the tone under it, else where the tab was ("Back to Discover",
/// "Back to favourites", "Back to <creator>", "Back to results").
[[nodiscard]] std::string Tone3000BackLabel(const tone3000::Tone* previous, Tone3000Mode mode,
                                            const std::string& creatorLabel);

/// What "Similar tones" looks for: the tone's make (the gear it captures), else its first tag
/// that describes a sound, kept to the tone's gear. Nullopt when it has neither.
struct Tone3000SimilarSearch
{
    std::string query; // what the row searches for, and what "See all" searches
    std::string gear;  // the gear to keep it to when the query is only a tag; empty otherwise
    std::string label; // what the row's heading names
};

[[nodiscard]] std::optional<Tone3000SimilarSearch> PickTone3000SimilarSearch(const tone3000::Tone& tone);

/// A run of a tone's description: text, a link (its text is the URL), or a line break.
struct Tone3000TextRun
{
    std::string text;
    bool link = false;
    bool lineBreak = false;
};

/// A tone's description as paragraphs (split at blank lines) of runs, the http(s) URLs in it
/// made links, as the web UI's formatTone3000Description. Empty for no text.
[[nodiscard]] std::vector<std::vector<Tone3000TextRun>> Tone3000DescriptionParagraphs(const std::string& text);

/// A licence id in its usual spelling ("CC-BY" is cc-by, "cco" cc0); empty for none.
[[nodiscard]] std::string NormaliseTone3000Licence(const std::string& licence);
/// "CC BY-NC", "CC0", "Tone3000 licence"; empty for none.
[[nodiscard]] std::string DescribeTone3000Licence(const std::string& licence);
/// The Creative Commons page of a CC licence; empty for any other.
[[nodiscard]] std::string Tone3000LicenceUrl(const std::string& licence);
/// "1 Sep 2026", from the tone's published date; empty when it has none that reads.
[[nodiscard]] std::string DescribeTone3000Published(const tone3000::Tone& tone);

/// A model's line on a tone page: "A2 · Standard" (its size left out when custom).
[[nodiscard]] std::string DescribeTone3000ModelFacts(const tone3000::Model& model);
/// The models ticked when a tone's page opens: those not in the library yet, or all of them when
/// every one already is (importing again then refreshes them).
[[nodiscard]] std::set<std::string> InitialTone3000ModelSelection(const std::vector<tone3000::Model>& models,
                                                                  const std::set<std::string>& imported);

/// A tone page's rows of other tones: "More from <creator>" and "Similar tones".
enum class Tone3000RowKind
{
    Creator,
    Similar
};

/// What one of those rows asks for (tones/search, sorted by all-time downloads, one more than it
/// shows so the tone itself can be left out) and the key it is kept under. Nullopt when the tone
/// has no creator to ask about, or nothing to call similar.
struct Tone3000RowRequest
{
    std::string key;
    tone3000::SearchQuery search;
};

inline constexpr int kTone3000RowSize = 12;

[[nodiscard]] std::optional<Tone3000RowRequest> Tone3000RowRequestFor(Tone3000RowKind kind, const tone3000::Tone& tone);
/// The tones a row shows from its answer: up to twelve loadable ones other than the tone itself.
[[nodiscard]] std::vector<tone3000::Tone> Tone3000RowTones(const std::vector<tone3000::Tone>& tones,
                                                           const std::string& toneId);

/// The rows' answers, kept an hour in memory, at most 24, so opening the same tone again (or
/// another by the same creator) sends nothing.
class Tone3000RowCache
{
  public:
    static constexpr std::size_t kMaxEntries = 24;

    [[nodiscard]] std::optional<std::vector<tone3000::Tone>> Find(const std::string& key,
                                                                  std::chrono::system_clock::time_point now);
    void Store(const std::string& key, std::vector<tone3000::Tone> tones, std::chrono::system_clock::time_point now);
    void Clear();

  private:
    struct Entry
    {
        std::string key;
        std::vector<tone3000::Tone> tones;
        std::chrono::system_clock::time_point fetchedAt;
    };

    std::list<Entry> mEntries; // oldest stored first
};
} // namespace guitarfx::uiclient
