#pragma once

/**
 * Tone3000.h - Tone3000 (www.tone3000.com) as the native UIs reach it: through Soundshed's own
 * relay (https://api-guitar.soundshed.com/v1/resourcesearch), which adds the shared key, so a UI
 * sends no credentials. The shapes of its answers, the paths it is asked, what a model is called
 * once imported, and which of a shared preset's models still have to be fetched.
 *
 * The web UI's equivalent is core/ui/ts/tone3000*.ts and resourceBrowser/tone3000Tab.ts. Like
 * ToneSharing.h this makes no requests: ToneService does, and hands the answers here.
 */

#include "config/AppConfig.generated.h"
#include "uiclient/ClientState.h"

#include <nlohmann/json.hpp>

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace guitarfx::uiclient::tone3000
{
inline constexpr const char* kProxyBase = links::kSoundshedTone3000Proxy;
/// Tone3000's own API, used with the player's own key while the relay is off.
inline constexpr const char* kOfficialBase = links::kTone3000Api;
/// Public requests always route through the Soundshed proxy; user-scoped endpoints (Favourites,
/// profile) go directly to kOfficialBase with the user's OAuth 2.0 Bearer token.
inline constexpr const char* kUseRelaySetting = settings::kTone3000UseSoundshedToneSearchApi;
inline constexpr const char* kApiKeySetting = settings::kTone3000ApiKey;
inline constexpr const char* kOAuthAccessTokenSetting = settings::kTone3000OauthAccessToken;
inline constexpr const char* kOAuthRefreshTokenSetting = settings::kTone3000OauthRefreshToken;
inline constexpr const char* kOAuthExpiresAtSetting = settings::kTone3000OauthExpiresAt;
inline constexpr const char* kOAuthUsernameSetting = settings::kTone3000OauthUsername;

/// Public Tone3000 traffic always goes through the Soundshed relay.
[[nodiscard]] bool UsesRelay(const nlohmann::json& appSettings);
/// Legacy API key reader (retired; always returns empty).
[[nodiscard]] std::string ApiKey(const nlohmann::json& appSettings);
/// True when the player has signed in to Tone3000 via OAuth.
[[nodiscard]] bool IsSignedIn(const nlohmann::json& appSettings);
[[nodiscard]] std::string OAuthAccessToken(const nlohmann::json& appSettings);
[[nodiscard]] std::string OAuthRefreshToken(const nlohmann::json& appSettings);
[[nodiscard]] std::int64_t OAuthExpiresAtMs(const nlohmann::json& appSettings);
[[nodiscard]] std::string SignedInUsername(const nlohmann::json& appSettings);
/// True for user-scoped endpoints (/tones/favorited, /users/me, etc.) that require user OAuth.
[[nodiscard]] bool IsUserScopedUrl(const std::string& url);

/// Results a search page holds, and the models one page of a tone holds, as the web UI asks.
inline constexpr int kSearchPageSize = 20;
inline constexpr int kModelsPageSize = 100;
/// Pages of a tone's models read at most (100 each), as the web UI's fetchAllTone3000ModelPages.
inline constexpr int kMaxModelPages = 50;

/// A tone: one capture session, holding models (NAM) or IRs.
struct Tone
{
    std::string id;
    std::string title;
    std::string slug;
    std::string description;
    std::string gear;     // amp, amp-cab, pedal, outboard, cab, space, experimental
    std::string platform; // nam, ir, aida-x...
    std::string license;
    std::string imageUrl;
    std::string creatorId, creatorName, creatorUsername, creatorUrl;
    int modelsCount = 0;
    int irsCount = 0;
    std::int64_t downloads = -1; // -1 when not known (a tone rebuilt from an import's metadata)
    std::vector<std::string> tags;
    // What listings carry for Discover and a tone's page (ParseToneListing).
    std::string format;           // nam, ir, aida-x: listings name this rather than the platform
    std::string url;              // the tone's page on tone3000.com
    std::string publishedAt;      // when it was published (or made, for older listings), ISO 8601
    std::string creatorAvatarUrl; // http(s) only
    bool creatorVerified = false;
    int a1ModelsCount = 0, a2ModelsCount = 0;
    std::int64_t favorites = 0;
    std::vector<std::string> makes; // the gear it captures ("Marshall JCM800")
};

/// A creator, as `users` lists them (Discover's creators).
struct User
{
    std::string id;
    std::string username;
    std::string displayName; // display_name, else name; may be empty
    std::string avatarUrl;   // http(s) only
    std::string bio;
    bool verified = false;
    int tonesCount = 0;
    std::int64_t downloads = 0;
};

/// A search with every option the API takes: `creators` limits it to one creator's tones (their
/// username), whatever the gear.
struct SearchQuery
{
    std::string query, gear, sort, architecture, creators;
    int page = 1;
    int pageSize = kSearchPageSize;
};

struct Model
{
    std::string id;
    std::string name;
    std::string modelUrl;
    std::string toneId;
    std::string architecture; // "1", "2", "custom", or empty
    std::string contentHash;  // "nam-content-v1:..." / "ir-content-v1:...", or empty
    std::string size;         // standard, lite, feather, nano, custom, or empty
};

/// Tone2Vec audio embedding response (`POST /api/v1/embeddings`).
struct AudioEmbedding
{
    std::string model;
    std::string metric;
    int dimensions = 0;
    std::vector<double> embedding;
    bool paired = false;
    double seconds = 0.0;
};

/// One nearest-neighbour match from `POST /api/v1/models/similar`.
struct SimilarModel
{
    double similarity = 0.0;
    Model model;
    Tone tone;
};

/// Query parameters for `POST /api/v1/models/similar`: set either `embedding` or `modelId`.
struct SimilarRequest
{
    std::vector<double> embedding;
    std::string modelId;
    int limit = 20;
    double minTrendingScore = -1.0;
    std::vector<std::string> gear;
    bool verified = false;
};

template <typename T> struct Page
{
    std::vector<T> items;
    int page = 1;
    int totalPages = 1;
};

/// A path under kProxyBase. `gear` and `sort` as the API takes them (sort: downloads-all-time,
/// newest, trending, best-match); `architecture` "1", "2" or empty for any.
[[nodiscard]] std::string TonesSearchPath(const std::string& query, const std::string& gear, const std::string& sort,
                                          const std::string& architecture, int page, int pageSize = kSearchPageSize);
/// A tone's models. Without an architecture the API lists A1 and custom models only; A2 twins
/// need architecture "2" (and newer tones are A2 only).
[[nodiscard]] std::string ModelsPath(const std::string& toneId, int page, const std::string& architecture,
                                     int pageSize = kModelsPageSize);
/// Models whose content hash (models/ContentHash.h) is `contentHash`, oldest first: reposts of
/// one file share it.
[[nodiscard]] std::string ModelLookupPath(const std::string& contentHash);
/// One tone by its id.
[[nodiscard]] std::string TonePath(const std::string& toneId);
/// The same with every option (Tone3000Discover.cpp).
[[nodiscard]] std::string TonesSearchPath(const SearchQuery& search);
/// This week's ten most popular tones, of one gear when `gear` is given (tones/trending).
[[nodiscard]] std::string TrendingPath(const std::string& gear = {});
/// Creators, the most downloaded first by default; the API gives at most 10 a page.
[[nodiscard]] std::string UsersPath(const std::string& sort = "downloads", int pageSize = 10);
/// The player's favourite tones (tones/favorited), on Tone3000's own API with their own key.
[[nodiscard]] std::string FavoritesPath(int page, int pageSize = kSearchPageSize);
/// PUT to favourite a tone, DELETE to unfavourite it; always user-scoped on the official API.
[[nodiscard]] std::string FavoritePath(const std::string& toneId);
/// Tone2Vec embedding endpoints.
[[nodiscard]] std::string ModelEmbeddingPath(const std::string& modelId);
[[nodiscard]] std::string UploadsPath();
[[nodiscard]] std::string EmbeddingsPath();
[[nodiscard]] std::string SimilarModelsPath();
[[nodiscard]] std::string Url(const std::string& path);
/// A path on Tone3000's own API.
[[nodiscard]] std::string OfficialUrl(const std::string& path);

/// A URL Tone3000 gave on its own API (a model's `model_url`,
/// https://www.tone3000.com/api/v1/models/<id>/download/...), moved onto the relay, which adds
/// the key that API wants; any other URL as it is (the web UI's normalizeTone3000RequestUrl).
[[nodiscard]] std::string ThroughRelay(const std::string& url);

[[nodiscard]] Page<Tone> ParseTones(const nlohmann::json& body);
[[nodiscard]] Page<Model> ParseModels(const nlohmann::json& body);
[[nodiscard]] Tone ParseTone(const nlohmann::json& tone);
/// The listing's fields Discover and a tone's page show (format, url, published date, the
/// creator's avatar and tick, the A1/A2 counts, favourites, makes), read into `tone`. ParseTone
/// calls it (Tone3000Discover.cpp).
void ParseToneListing(const nlohmann::json& json, Tone& tone);
/// The creators `users` answers with; one without a username is left out.
[[nodiscard]] Page<User> ParseUsers(const nlohmann::json& body);
/// Parses `POST /api/v1/embeddings` into an `AudioEmbedding` (nullopt when no vector is present).
[[nodiscard]] std::optional<AudioEmbedding> ParseAudioEmbedding(const nlohmann::json& body);
/// Parses `POST /api/v1/models/similar` into nearest-first `SimilarModel` matches.
[[nodiscard]] std::vector<SimilarModel> ParseSimilarModels(const nlohmann::json& body);
/// Cosine similarity in [0, 1] formatted as "91% match" (empty when non-finite).
[[nodiscard]] std::string FormatSimilarityPercent(double similarity);

/// The capture a tone is ("amp+cab" for a full rig), recorded with an import.
[[nodiscard]] std::string CaptureScope(const std::string& gear);

/// The library id a model is imported under (`tone3000:<model>`, `tone3000:<model>:<entry>` for
/// one file of a zip), as the web UI names it, so either UI finds the other's import.
[[nodiscard]] std::string LibraryId(const Model& model, const std::string& zipEntry = {});

/// A count as the web UI's toLocaleString writes it: "1,234,567".
[[nodiscard]] std::string FormatCount(std::int64_t count);
/// A tone's line under its title (renderToneMetaParts): its gear when `withGear` (favourites span
/// every gear), "by" its uploader, how many models (`modelCount`, or the tone's own count when
/// negative; IRs for an IR tone), its downloads and its platform, joined by middle dots.
[[nodiscard]] std::string ToneMetaLine(const Tone& tone, const std::string& resourceType, int modelCount,
                                       bool withGear);
/// The tone's import badge (renderToneBadge): with its models known, "Imported" when all are in
/// the library, else "k/n imported"; before that, how many of the library's entries came from it,
/// "k imported"; empty when none.
[[nodiscard]] std::string ToneImportedBadge(const ClientState& state, const std::string& resourceType, const Tone& tone,
                                            const std::vector<Model>* models);

/// The library entry a model was imported as, by its id or the model id its metadata records.
[[nodiscard]] const LibraryResource* FindImported(const ClientState& state, const std::string& resourceType,
                                                  const Model& model);

/// The tone a library entry was imported from (its toneId or groupId), for the browser to open
/// on, as the web UI's tone3000ToneFromResource; nothing for an entry not from Tone3000.
[[nodiscard]] std::optional<Tone> SourceToneOf(const LibraryResource& resource);

/// The importRemoteResource payload for a model's bytes (base64 in `data`).
[[nodiscard]] nlohmann::json ImportPayload(const Tone& tone, const Model& model, const std::string& resourceType,
                                           const std::string& category, std::string base64Data,
                                           const std::string& zipEntry = {});

// ── A shared preset's models ────────────────────────────────────────────────────

/// A model or IR a preset archive names rather than carries (its `remoteResources`).
struct RemoteRef
{
    std::string id; // the library id the archive's presets use
    std::string type = "nam";
    std::string name;
    std::string category;
    std::string provider;
    std::string providerKey;
    std::string hash;
    std::string contentHash; // the model's content hash, to find it when its ids are gone
    std::string toneId, modelId, modelUrl;
    nlohmann::json raw;
};

/// The archive's remote references none of the library's entries matches (by id; by provider
/// and provider key, or a Tone3000 tone and model id; by file hash or model content hash), the engine's own rules
/// (RemoteResourceRefs.cpp). Empty for bytes that are not a preset archive.
[[nodiscard]] std::vector<RemoteRef> MissingRemoteRefs(const ClientState& state, const std::string& archiveBytes);

/// The importRemoteResource payload for a referenced Tone3000 model fetched for an install: under
/// the reference's own id, so the archive's presets resolve to it.
[[nodiscard]] nlohmann::json ImportPayloadForRef(const RemoteRef& ref, std::string base64Data);

// ── A loaded preset's lost models ───────────────────────────────────────────────

/// The model and IR references in the preset (its graph and every scene's) whose library entry,
/// or its file, is gone and that no other library copy matches by the source the preset saved
/// (provider and key, file hash, content hash), once each by type and id, as the web UI's
/// findMissingPresetResources. A reference by file path alone is left out: the UI cannot tell
/// whether the file is there. Each comes back as a RemoteRef read from that source (`raw`), named
/// by the source, else the library entry, else its id.
[[nodiscard]] std::vector<RemoteRef> MissingPresetRefs(const ClientState& state, const Preset& preset);

/// Whether a lost reference can be downloaded again from Tone3000: it came from there and names
/// its tone and model, or its content hash (remoteRefForMissingResource).
[[nodiscard]] bool CanFetchAgain(const RemoteRef& ref);

/// The question asked before downloading lost models again, as the web UI words it: up to six
/// names as bullets, then "and N more".
[[nodiscard]] std::string MissingModelsQuestion(const std::vector<std::string>& names);
} // namespace guitarfx::uiclient::tone3000
