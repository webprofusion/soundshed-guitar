#pragma once

/**
 * ToneSharing.h - The Soundshed tone sharing service (https://api-guitar.soundshed.com/v1),
 * as a native UI reads it: the shapes of its answers, the paths it is asked, and what the
 * library says is already installed.
 *
 * Soundshed Guitar's web UI talks to the service from TypeScript (core/ui/ts/toneSharingPanel/);
 * this is the same contract for a UI that has no browser. It makes no requests itself - the
 * UI's HTTP client does, and hands the status and body here - so it stays testable without a
 * network. Installing what is downloaded is the engine's job ("installPresetArchives"), and the
 * record of it is the toneSharing.installedPacks setting both UIs share.
 */

#include "config/AppConfig.generated.h"
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

namespace guitarfx
{
struct Preset;
}

namespace guitarfx::uiclient
{
struct ClientState;
}

namespace guitarfx::uiclient::tones
{
inline constexpr const char* kApiBase = links::kSoundshedApi;
inline constexpr const char* kApiOrigin = links::kSoundshedApiOrigin;

/// App settings the web UI's tone sharing panel keeps, read and written the same way here.
inline constexpr const char* kSessionSettingKey = settings::kToneSharingSessionId;
inline constexpr const char* kInstalledSettingKey = settings::kToneSharingInstalledPacks;
inline constexpr const char* kPublishConsentSettingKey = settings::kToneSharingPublishConsent;
inline constexpr int kPublishConsentVersion = 1;

/// Community presets are listed this many at a time, as the web UI asks for them.
inline constexpr int kItemsPageSize = 36;
inline constexpr int kPacksPageSize = 24;

/// A shared preset or pack, as a list shows it.
struct Tone
{
    enum class Kind
    {
        Preset,
        Pack
    };

    Kind kind = Kind::Preset;
    std::string id;
    std::string title;
    std::string type; // preset, blend, layout...; empty for a pack
    std::string description;
    std::vector<std::string> tags;
    std::string creatorId;
    std::string creatorName;
    std::string creatorHandle; // "@name", or empty
    std::string creatorAvatarUrl;
    std::string creatorBio;
    std::string thumbnailUrl; // absolute, or empty
    std::string moderationStatus;
    std::string moderationNote;
    std::string sourcePresetId;  // local preset id this item was published from, if any
    std::int64_t downloads = -1; // -1 where the service does not say (packs)
    std::optional<double> averageRating;
    int ratingCount = 0;
    int favoriteCount = 0;
    bool featured = false;

    [[nodiscard]] bool IsPack() const noexcept
    {
        return kind == Kind::Pack;
    }
};

/// One row of the featured page.
struct HomeRow
{
    std::string id;
    std::string title;
    std::vector<Tone> tones;
};

/// A pack and the presets in it, in the pack's order.
struct PackDetail
{
    struct Entry
    {
        std::string itemId;
        std::string title;
        std::string type;
        int sortOrder = 0;
        std::string description;
        std::vector<std::string> tags;
    };

    Tone pack;
    std::vector<Entry> items;
};

/// The signed-in user.
struct User
{
    std::string id;
    std::string email;
    std::string displayName;
    std::string handle;
    std::string role;
    std::string bio;

    /// What the account button shows: the display name, else the email.
    [[nodiscard]] std::string Label() const
    {
        return displayName.empty() ? email : displayName;
    }
};

/// One answer from the service, unwrapped from its {ok, data, error} envelope.
struct Response
{
    int status = 0;
    bool ok = false;
    nlohmann::json data;   // the envelope's data, on success
    std::string error;     // the service's message, or "Request failed (<status>)"
    std::string sessionId; // a session the answer handed out (sign-in), or empty
};

/// Unwraps a JSON answer. `sessionHeader` is the response's x-session-id header, if any.
/// A status of 0 means the request never got an answer (no network).
[[nodiscard]] Response ParseResponse(int status, const std::string& body, const std::string& sessionHeader = {});

[[nodiscard]] std::vector<HomeRow> ParseHome(const nlohmann::json& data);
[[nodiscard]] std::vector<Tone> ParseItems(const nlohmann::json& data);
[[nodiscard]] std::vector<Tone> ParsePacks(const nlohmann::json& data);
[[nodiscard]] std::optional<Tone> ParseItem(const nlohmann::json& data);
[[nodiscard]] std::optional<PackDetail> ParsePackDetail(const nlohmann::json& data);
[[nodiscard]] std::optional<User> ParseUser(const nlohmann::json& data);

// ── Paths (relative to kApiBase) and links ──────────────────────────────────────

[[nodiscard]] std::string ItemsPath(int page, const std::string& query, const std::string& tag);
[[nodiscard]] std::string PacksPath(int page);
/// The signed-in account's own presets and packs (the web UI's My Content, browse.ts loadMine).
inline constexpr const char* kMyItemsPath = "/items/me/list";
inline constexpr const char* kMyPacksPath = "/packs/me/list";
inline constexpr const char* kUploadsInitPath = "/uploads/init";
inline constexpr const char* kUploadsCompletePath = "/uploads/complete";
inline constexpr const char* kItemsPath = "/items";
inline constexpr const char* kPacksPath = "/packs";
inline constexpr const char* kConsentStatusPath = "/share-consent/status";
inline constexpr const char* kConsentAcceptPath = "/share-consent/accept";
[[nodiscard]] std::string UploadPath(const std::string& uploadId);
[[nodiscard]] std::string ItemPath(const std::string& itemId);
[[nodiscard]] std::string ItemPublishPath(const std::string& itemId);
/// The preset.json of an item's archive, without the models and IRs that come with it.
[[nodiscard]] std::string ItemPresetPath(const std::string& itemId);
[[nodiscard]] std::string ItemDownloadPath(const std::string& itemId);
[[nodiscard]] std::string PackPath(const std::string& packId);
[[nodiscard]] std::string PackItemsPath(const std::string& packId);
[[nodiscard]] std::string PackPublishPath(const std::string& packId);
[[nodiscard]] std::string PackDownloadPath(const std::string& packId);

/// A path from kApiBase, or a URL the service gave ("/v1/packs/x/thumbnail"), made absolute.
[[nodiscard]] std::string ResolveUrl(const std::string& pathOrUrl);

/// The link the web UI's Share button copies, which opens the tone in the app when installed.
[[nodiscard]] std::string ShareLink(const Tone& tone);

/// Where a signed-in user's favourite and rating of an item are kept: PUT marks, DELETE clears
/// (the rating's PUT body is {"rating": 1..5}), as the web UI's preset links send them.
[[nodiscard]] std::string ItemFavoritePath(const std::string& itemId);
[[nodiscard]] std::string ItemRatingPath(const std::string& itemId);

/// What a tone sharing link points at.
struct LinkTarget
{
    Tone::Kind kind = Tone::Kind::Preset;
    std::string id;
};

/// Reads a link to a shared tone: the deep link the browser hands the app
/// ("soundshed://...?itemId=<id>" or "packId=<id>", or that query alone), or a share link
/// (".../share/item/<id>", ".../share/pack/<id>"), as the JUCE standalone and the web UI read
/// them. Anything else, or an id with characters no id has, is nothing.
[[nodiscard]] std::optional<LinkTarget> ParseLink(const std::string& text);

/// Percent-encodes a query parameter value.
[[nodiscard]] std::string EncodeQueryValue(const std::string& value);

// ── What is installed (the toneSharing.installedPacks setting) ──────────────────

/// The installedPacks entry id an install of this preset or pack is recorded under.
[[nodiscard]] std::string ItemEntryId(const std::string& itemId);
[[nodiscard]] std::string PackEntryId(const std::string& packId);
[[nodiscard]] std::string EntryIdFor(const Tone& tone);

struct InstalledEntry
{
    std::string id;
    std::string title;
    std::string source; // toneSharingApi, zipImport, generatedPack
    std::string importedAt;
    std::string packId;
    std::vector<std::string> presetIds;
    std::size_t resourceCount = 0;

    [[nodiscard]] bool IsPack() const
    {
        return !packId.empty() || presetIds.size() > 1;
    }
};

/// The entries of the installedPacks setting, newest first as stored.
[[nodiscard]] std::vector<InstalledEntry> InstalledEntries(const nlohmann::json& appSettings);
[[nodiscard]] std::optional<InstalledEntry> FindInstalled(const nlohmann::json& appSettings,
                                                          const std::string& entryId);

/// The tone sharing item an installed preset came from, or empty: a single item's install names
/// it in its entry id, a pack's records each preset's item (`presetItems`).
[[nodiscard]] std::string ItemIdForPreset(const nlohmann::json& appSettings, const std::string& presetId);

// ── Display ─────────────────────────────────────────────────────────────────────

/// "1.2K", "3.4M": the web UI's compact download count.
[[nodiscard]] std::string FormatCount(std::int64_t count);

/// "@name" from a handle the service gives with or without its "@"; empty if it is not one.
[[nodiscard]] std::string NormalizeHandle(const std::string& handle);

/// The creator line under a card, as the web's feed.ts: "Name (@handle)" where both are given
/// and differ, else whichever there is.
[[nodiscard]] std::string CreatorLine(const Tone& tone);

/// A card's moderation badge, as the web's buildModerationBadge: the status in lower case with
/// spaces ("pending review"), or empty for approved content and none.
[[nodiscard]] std::string ModerationLabel(const std::string& status);

/// What a search with no results says, as the web's: No community presets match "q" with the
/// tag "t".
[[nodiscard]] std::string NoMatchText(const std::string& query, const std::string& tag);

/// The line beside Load More, as the web's feed footer: "36 loaded", "40 loaded, end of results".
[[nodiscard]] std::string LoadedText(std::size_t loaded, bool more);

/// Where the signed-in account's profile is changed (PATCH, {"displayName", "bio"}).
inline constexpr const char* kProfilePath = "/auth/profile";

/// The tags a shared preset can carry (shared::kStandardPresetTags), for the tag filter.
[[nodiscard]] const std::vector<std::string>& StandardTags();

/// What the id of a community tone's preview starts with, while it plays from its download.
inline constexpr const char* kPreviewPresetPrefix = "preview-";

/// What an install says when models it uses could not be downloaded, as the web's install.ts:
/// "2 presets imported, but these models could not be downloaded and their slots are left empty:
/// A, B. ..."
[[nodiscard]] std::string MissingModelsNotice(std::size_t presetCount, const std::vector<std::string>& missing);

// ── Publishing & pack matching (itemUpload.ts, packEditor.ts, chainValidation.ts) ──

struct PublishedItemMatch
{
    enum class Kind
    {
        Preset, // matched by sourcePresetId
        Title,  // older unkeyed item with the same title
    };

    Tone item;
    Kind match = Kind::Preset;
};

/// The user's item this preset is already published as (itemUpload.ts findPublishedItemForPreset).
[[nodiscard]] std::optional<PublishedItemMatch> FindPublishedItemForPreset(const std::string& presetId,
                                                                           const std::string& presetName,
                                                                           const std::vector<Tone>& myItems,
                                                                           bool includeRejected = true);

/// The user's pack with this title, case and surrounding whitespace ignored (packEditor.ts).
[[nodiscard]] std::optional<Tone> FindPackByTitle(const std::string& title, const std::vector<Tone>& myPacks);

/// True when the preset has input, output, and at least one effect node (itemUpload.ts).
[[nodiscard]] bool HasPublishableSignalChain(const Preset& preset);

struct SignalChainIssue
{
    std::string nodeId;
    std::string nodeName;
    std::string cabNodeId;
    std::string cabNodeName;
    std::string sceneTitle;
    std::string message;
};

/// Checks the preset's main graph and scenes for gain stages placed after a cab or full-rig
/// model (chainValidation.ts validatePresetSignalChain).
[[nodiscard]] std::vector<SignalChainIssue> ValidatePresetSignalChain(const Preset& preset, const ClientState& state);

/// One line for a status bar or error: the first problem, and how many more there are.
[[nodiscard]] std::string SummarizeSignalChainIssues(const std::vector<SignalChainIssue>& issues);

struct LocalPublishConsent
{
    int version = 0;
    std::string acceptedAt;
    std::string userId;
};

/// Reads `toneSharing.publishConsent` from appSettings (consent.ts getLocalPublishConsent).
[[nodiscard]] std::optional<LocalPublishConsent> ReadLocalPublishConsent(const nlohmann::json& appSettings);

/// True when the given preset was installed from Tone Sharing and cannot be republished as-is.
[[nodiscard]] bool IsPresetRepublishBlocked(const nlohmann::json& appSettings, const std::string& presetId);
} // namespace guitarfx::uiclient::tones
