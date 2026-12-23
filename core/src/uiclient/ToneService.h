#pragma once

/**
 * ToneService - the native UIs' network side, shared by every product that has no browser:
 * Soundshed's tone sharing service (browse, account, installing shared presets and packs) and
 * Tone3000 through Soundshed's relay (search, a tone's models, importing a model into the
 * library). It makes the requests (net::HttpWorkers on a transport the product chooses), hands
 * the answers to the pure helpers in ToneSharing.h and Tone3000.h, and sends the engine what to
 * store (importRemoteResource, installPresetArchives).
 *
 * Everything public is called on the UI thread, and every callback comes back on it, through the
 * Host's `post`; none arrives once the service is gone. The account is the web UI's own setting
 * (toneSharing.sessionId), so signing in in either product signs in both.
 *
 * Installing: the engine refuses an archive whose Tone3000 models are not in the library, and
 * has no network to fetch them, so the service fetches what is missing first (as the web UI's
 * importPresetArchive does), imports each, waits for the engine to store them, then installs.
 */

#include "net/Http.h"
#include "uiclient/Jam.h"
#include "uiclient/Tone3000.h"
#include "uiclient/ToneSharing.h"
#include "uiclient/UpdateCheck.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

#include <atomic>
#include <chrono>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

namespace guitarfx::uiclient
{
class ToneService
{
  public:
    struct Host
    {
        /// Runs `fn` on the UI thread, soon. Called from worker threads.
        std::function<void(std::function<void()>)> post;
        /// Shows a transient message.
        std::function<void(const std::string& title, const std::string& detail, bool isError)> toast;
        /// A shared preset needs Tone3000 models while the relay is off and no key is stored:
        /// the UI asks for one (the web UI's "Tone3000 API Key Required"), then proceeds or
        /// cancels. Unset, the install goes on and its fetches fail.
        std::function<void(std::function<void()> proceed, std::function<void()> cancel)> needTone3000Key;
        /// The preset playing uses Tone3000 models the library has lost: the UI asks `question`
        /// under `title` (the web UI's "Missing Tone3000 models", Download / Not now) and calls
        /// `download` on Download. Unset, they are only named in a toast.
        std::function<void(const std::string& title, const std::string& question, std::function<void()> download)>
            offerMissingModels;
    };

    using Response = tones::Response;
    using Callback = std::function<void(const Response&)>;

    /// One downloaded archive: its title, its bytes, and the item it is (recorded with the install,
    /// so a favourite or rating of its preset can reach the service).
    struct Download
    {
        std::string title;
        std::string bytes;
        std::string itemId;
    };

    ToneService(UiClient& client, UiCommands& commands, Host host,
                std::shared_ptr<net::HttpTransport> transport = net::MakePlatformTransport());
    ~ToneService();

    ToneService(const ToneService&) = delete;
    ToneService& operator=(const ToneService&) = delete;

    /// Called whenever the account, a picture, or a download's progress changes.
    int AddListener(std::function<void()> listener);
    void RemoveListener(int id);

    // ── Software updates ────────────────────────────────────────────────────────
    /// Asks the Soundshed service for its newest release (POST /app/updatecheck, without the
    /// account's session: the web UI sends none either). The callback gets the update when it is
    /// newer than `currentVersion`, else nothing; a failed request is nothing too.
    void CheckForUpdate(const std::string& currentVersion, const std::string& os, const std::string& cpu,
                        bool standalone, const std::string& instanceId,
                        std::function<void(const std::optional<AvailableUpdate>&)> callback);

    // ── Jam ─────────────────────────────────────────────────────────────────────
    /// YouTube's search for embeddable backing tracks (the web UI's jam/search.ts), with the
    /// engine's bundled key: the videos, or the API's own message.
    using BackingTracksCallback = std::function<void(const std::vector<jam::Video>& videos, const std::string& error)>;
    void SearchBackingTracks(const std::string& normalizedQuery, const std::string& apiKey,
                             BackingTracksCallback callback);

    // ── Tone sharing ────────────────────────────────────────────────────────────
    void Get(const std::string& path, Callback callback);
    void Post(const std::string& path, const nlohmann::json& body, Callback callback);
    /// PATCH with a JSON body (the profile), and DELETE (the account's own preset or pack).
    void Patch(const std::string& path, const nlohmann::json& body, Callback callback);
    void Delete(const std::string& path, Callback callback);
    /// PUT raw binary bytes (uploads) to a Tone Sharing API path with the session header.
    void PutBinary(const std::string& path, const std::string& mimeType, const std::string& bytes, Callback callback);

    // ── Publishing presets & packs (ToneServicePublish.cpp) ─────────────────────
    struct ConsentStatus
    {
        bool accepted = false;
        int version = tones::kPublishConsentVersion;
        std::string acceptedAt;
    };

    struct PresetPublishMeta
    {
        std::string title;
        std::string description;
        std::vector<std::string> tags;
    };

    struct PackSaveRequest
    {
        std::string editingPackId;
        std::string title;
        std::string description;
        std::vector<std::string> itemIds;
        /// Items in `itemIds` currently in "draft" status: submitted alongside the pack on publish.
        std::vector<std::string> draftItemIds;
        std::string thumbnailMimeType;
        std::string thumbnailBytes;
        bool publish = false;
    };

    struct PackSaveResult
    {
        bool ok = false;
        std::string packId;
        bool live = false;
        std::string conflictPackId; // set when POST /packs returns PACK_EXISTS
        std::string error;
    };

    void UploadAsset(const std::string& kind, const std::string& mimeType, const std::string& bytes,
                     std::function<void(const std::string& assetId, const std::string& error)> callback);
    void CheckPublishConsent(
        std::function<void(const std::optional<ConsentStatus>& status, const std::string& error)> callback);
    void AcceptPublishConsent(
        std::function<void(const std::optional<ConsentStatus>& status, const std::string& error)> callback);
    void CreatePresetItem(
        const std::string& presetId, const PresetPublishMeta& meta,
        std::function<void(const std::optional<tones::Tone>& item, bool updatedExisting, const std::string& error)>
            callback);
    void UpdatePresetItem(
        const std::string& itemId, const std::string& presetId, const PresetPublishMeta& meta,
        std::function<void(const std::optional<tones::Tone>& item, const std::string& error)> callback);
    void PublishItem(const std::string& itemId, std::function<void(bool ok, bool live, const std::string& error)> cb);
    void AddItemToExistingPack(const std::string& packId, const std::string& itemId,
                               std::function<void(bool ok, const std::string& error)> callback);
    void SavePack(const PackSaveRequest& request, std::function<void(const PackSaveResult& result)> callback);

    /// A picture's bytes by absolute URL: null while it is being fetched (listeners hear when it
    /// arrives), empty when the fetch failed. A failed fetch is not retried.
    [[nodiscard]] const std::string* Image(const std::string& url);

    [[nodiscard]] const std::optional<tones::User>& Account() const noexcept
    {
        return mAccount;
    }

    [[nodiscard]] bool HasSession() const;
    void RefreshAccount();
    void RequestCode(const std::string& email, Callback callback);
    void VerifyCode(const std::string& email, const std::string& code, Callback callback);
    void SignOut();

    /// Downloads a shared preset, or every preset of a pack, fetches the Tone3000 models it
    /// names that the library lacks, and asks the engine to install it.
    void Install(const tones::Tone& tone);

    [[nodiscard]] bool IsDownloading(const std::string& entryId) const
    {
        return mDownloading.count(entryId) > 0;
    }

    /// Removes an install: its presets, and resources nothing else uses.
    void Remove(const std::string& entryId);

    // ── Previewing (ToneServicePreview.cpp) ─────────────────────────────────────
    /// Auditions a shared preset without installing it: downloads it, fetches the Tone3000 models
    /// it names that the library lacks (found by their tone and model ids, never by a URL the
    /// archive gives), and has the engine play it (previewPresetArchive), which writes nothing.
    /// The preset playing before the first preview is remembered for StopPreview. A pack's
    /// presets are previewed one by one.
    void Preview(const tones::Tone& item, std::string sceneId = {}, std::function<void(bool ok)> onReady = {});
    /// Loads the preset that was playing before the first preview, and ends the preview.
    void StopPreview();

    /// Parsed metadata from a community preset's archive, for inspecting its signal chain and
    /// referenced models/IRs/blends without installing or decompressing audio blobs.
    struct ItemArchiveDetail
    {
        Preset preset;
        std::map<std::string, std::string> resourceNames;
        std::map<std::string, std::string> blendNames;
        std::set<std::string> bundledResourceIds;
        std::map<std::string, std::string> remoteResourceNames;
    };

    /// Fetches what a community preset holds (cached in memory per itemId): its preset alone, or the
    /// whole archive from a service that cannot give that.
    void FetchItemArchive(const std::string& itemId,
                          std::function<void(std::optional<ItemArchiveDetail>, const std::string& error)> callback);

    /// The item previewed, or being fetched for a preview; empty when none.
    [[nodiscard]] const std::string& PreviewItemId() const noexcept
    {
        return mPreviewItemId;
    }

    [[nodiscard]] const std::string& PreviewTitle() const noexcept
    {
        return mPreviewTitle;
    }

    /// Still downloading, or waiting for the engine to play it.
    [[nodiscard]] bool IsPreviewLoading() const noexcept
    {
        return mPreviewLoading;
    }

    // ── Tone3000 ────────────────────────────────────────────────────────────────
    using TonesCallback = std::function<void(const tone3000::Page<tone3000::Tone>& page, const std::string& error)>;
    using ModelsCallback = std::function<void(const std::vector<tone3000::Model>& models, const std::string& error)>;
    /// The library id the model was stored under, or an error.
    using ImportCallback = std::function<void(const std::string& resourceId, const std::string& error)>;

    void SearchTone3000(const std::string& query, const std::string& gear, const std::string& sort,
                        const std::string& architecture, int page, TonesCallback callback);

    // Discover and a tone's page (ToneServiceDiscover.cpp). Errors are "Tone3000 answered <status>",
    // as the web UI's.
    /// A search with every option: a creator's tones, a page size of its own.
    void SearchTone3000(const tone3000::SearchQuery& search, TonesCallback callback);
    /// This week's trending tones (tones/trending), of one gear when `gear` is given.
    void Tone3000Trending(const std::string& gear, TonesCallback callback);
    /// The ten most downloaded creators (users?sort=downloads).
    using UsersCallback = std::function<void(const std::vector<tone3000::User>& users, const std::string& error)>;
    void Tone3000Users(UsersCallback callback);
    /// Every model of a tone, both the default listing (A1 and custom) and the A2 twins, in the
    /// creator's order with A2 after.
    void Tone3000Models(const std::string& toneId, ModelsCallback callback);
    /// A tone's models of one architecture ("1", "2", "custom"), as the resource browser's filter
    /// asks; empty is the walk above.
    void Tone3000Models(const std::string& toneId, const std::string& architecture, ModelsCallback callback);
    /// The player's favourite tones, a page at a time: only with their own key (the relay off).
    void Tone3000Favourites(int page, TonesCallback callback);
    /// Signed-in player's Tone3000 favourite status (cached for 1 hour; user-scoped OAuth).
    [[nodiscard]] bool IsTone3000Favorited(const std::string& toneId) const;
    [[nodiscard]] bool IsTone3000FavoritePending(const std::string& toneId) const;

    /// Bumped whenever the cached favourite ID set or pending state changes.
    [[nodiscard]] int Tone3000FavoritesVersion() const noexcept
    {
        return mT3FavoritesVersion;
    }

    /// Bumped when a toggle succeeds or OAuth disconnects, so views can drop cached Favourites pages.
    [[nodiscard]] int Tone3000FavoritesInvalidationVersion() const noexcept
    {
        return mT3FavoritesInvalidationVersion;
    }

    void EnsureTone3000FavoritesLoaded(bool force = false);
    void RecordTone3000FavoritePage(const std::vector<tone3000::Tone>& tones, int page, int totalPages);
    void ToggleTone3000Favorite(const tone3000::Tone& tone, std::function<void(bool favorited)> onDone = {});
    /// Tone3000's models whose content hash is `contentHash` (reposts share one), oldest first.
    void Tone3000ModelsByContentHash(const std::string& contentHash, ModelsCallback callback);
    /// One tone by its id; nullopt with no error when Tone3000 does not show it (private, deleted).
    using ToneCallback = std::function<void(const std::optional<tone3000::Tone>& tone, const std::string& error)>;
    void Tone3000Tone(const std::string& toneId, ToneCallback callback);
    /// Downloads a model and stores it in the library (an IR zip: its first .wav), then answers
    /// with its library id; a model already imported answers at once, and one being imported
    /// answers when that import ends.
    void ImportTone3000(const tone3000::Tone& tone, const tone3000::Model& model, const std::string& resourceType,
                        const std::string& category, ImportCallback callback);
    /// The model's file (an IR zip: its first .wav), base64, without importing it: what an
    /// audition plays (UiCommands::PreviewRemoteResource), as the web UI's preview fetches it.
    using DownloadCallback = std::function<void(const std::string& base64, const std::string& error)>;
    void DownloadTone3000(const tone3000::Model& model, const std::string& resourceType, DownloadCallback callback);

    // ── Tone3000 Tone2Vec (ToneServiceAudioSearch.cpp) ──────────────────────────
    using AudioEmbedCallback =
        std::function<void(const std::optional<tone3000::AudioEmbedding>& embedding, const std::string& error)>;
    using SimilarModelsCallback =
        std::function<void(const std::vector<tone3000::SimilarModel>& matches, const std::string& error)>;
    /// Uploads a mono 48 kHz 24-bit WAV snippet (`POST /uploads` -> direct presigned `PUT` -> `POST /embeddings`)
    /// using hybrid auth (user OAuth directly when signed in, Soundshed proxy fallback when signed out).
    void Tone3000EmbedAudioWav(const std::string& wavBytes, const std::string& filename,
                               std::function<void(const std::string& stage)> onStage, AudioEmbedCallback callback);
    /// Finds nearest-neighbour A2 NAM models via `POST /models/similar` (by embedding vector or model ID).
    void Tone3000FindSimilar(const tone3000::SimilarRequest& request, SimilarModelsCallback callback);

    /// Public Tone3000 traffic always goes through the Soundshed relay.
    [[nodiscard]] bool Tone3000UsesRelay() const;
    /// Always false now that public traffic routes through the Soundshed relay.
    [[nodiscard]] bool Tone3000NeedsKey() const;
    /// True when the player has signed in to Tone3000 via OAuth (unlocks Favourites).
    [[nodiscard]] bool Tone3000SignedIn() const;

    /// True while a browser OAuth sign-in is waiting for the loopback callback.
    [[nodiscard]] bool Tone3000SignInPending() const
    {
        return mT3OAuthPending;
    }

    /// Signed-in Tone3000 username, or empty if not signed in / unknown.
    [[nodiscard]] std::string Tone3000Username() const;

    /// Last OAuth error message (cleared on next sign-in or disconnect).
    [[nodiscard]] const std::string& Tone3000OAuthError() const
    {
        return mT3OAuthError;
    }

    void StartTone3000SignIn();
    void CancelTone3000SignIn();
    void SignOutTone3000();
    /// Legacy API key verification stub (Tone3000 removed POST /auth/session).
    void VerifyTone3000Key(const std::string& key, std::function<void(bool ok, const std::string& error)> callback);
    /// The relay's health (GET <relay>/health), as Settings words it: "API health: OK" or
    /// "API health: failed (...)".
    void CheckTone3000Health(std::function<void(const std::string& status)> callback);

    [[nodiscard]] bool IsImporting(const std::string& modelId) const
    {
        return mImporting.count(modelId) > 0;
    }

  private:
    struct HttpResult
    {
        int status = 0;
        std::string body;
        std::string sessionHeader;
        std::string error;
        bool droppedSession = false; // asked again without a session the service refused
    };

    using BytesCallback = std::function<void(const HttpResult&)>;
    using Headers = std::vector<std::pair<std::string, std::string>>;

    void Request(const std::string& method, const std::string& url, const std::string& jsonBody, bool json,
                 BytesCallback done, Headers headers = {});
    /// A tone sharing request with a JSON answer: the session it carries is kept, a dropped one
    /// forgotten.
    void ToneRequest(const std::string& method, const std::string& path, const std::string& body, Callback callback);
    /// A GET on Tone3000's own API (`url` is an official one): through the relay while it is on;
    /// off it, with a session started from the player's key, which is kept until near its expiry.
    void Tone3000Get(const std::string& url, BytesCallback done);
    /// A session token for `key`, started or reused; empty with an error when Tone3000 refused.
    void Tone3000OAuthToken(bool forceRefresh,
                            std::function<void(const std::string& token, const std::string& error)> done);
    void Tone3000DirectRequest(const std::string& method, const std::string& url, BytesCallback done);
    void Tone3000DirectGet(const std::string& url, BytesCallback done);
    /// Hybrid JSON POST for Tone2Vec endpoints: prefers user OAuth directly against Tone3000 when
    /// signed in (refreshing on 401), falling back to the Soundshed proxy when signed out.
    void Tone3000HybridPost(const std::string& officialUrl, const std::string& jsonBody, BytesCallback done);
    void ClearTone3000FavoritesCache(bool invalidatePages);
    void OnTone3000OAuthStatusMessage(const nlohmann::json& msg);
    void OnTone3000OAuthRefreshedMessage(const nlohmann::json& msg);
    void Changed();

    void InstallItem(const tones::Tone& tone);
    void InstallPack(const tones::Tone& tone);
    /// Fetches and imports what the archives lack, then sends the install.
    void ResolveAndInstall(const nlohmann::json& entry, const std::string& folder, std::vector<Download> archives);
    void SendInstall(const nlohmann::json& entry, const std::string& folder, const std::vector<Download>& archives);
    void DownloadFailed(const std::string& entryId, const std::string& title, const std::string& reason);
    void SetDownloading(const std::string& entryId, bool downloading);
    void OnInstallsChanged();

    /// Downloads a referenced model: its own URL when the archive gave one, else found among its
    /// tone's models. Answers with the bytes, or an error.
    void FetchRemoteRef(const tone3000::RemoteRef& ref,
                        std::function<void(const std::string& bytes, const std::string& error)> done);
    /// Sends an import and calls `done` once the engine answers it.
    void ImportAndWait(nlohmann::json payload, ImportCallback done);
    void OnResourcesChanged();

    // ToneServicePreview.cpp
    void SendPreview(int generation, const tones::Tone& item, const std::string& archive,
                     const nlohmann::json& fetched);
    void PreviewFailed(int generation, const std::string& reason);
    void OnActivePresetChanged();
    /// A favourite or rating given to a preset installed from tone sharing, sent to the service
    /// when signed in (PUT or DELETE /items/<id>/favorite and /rating), as the web UI's preset
    /// links send them. Others are local only.
    void SyncFavorite(const std::string& presetId, bool favorite);
    void SyncRating(const std::string& presetId, int rating);

    // A loaded preset's or project's lost models, as the web UI's
    // presets/missingResources.ts. Each is raised once a session; the Tone3000 ones are offered
    // for download under their old library ids, so the preset finds them as it was.
    void CheckMissingModels();
    void DownloadMissingModels(std::vector<tone3000::RemoteRef> refs);

    [[nodiscard]] std::string SessionId() const;
    void StoreSession(const std::string& session);

    UiClient& mClient;
    UiCommands& mCommands;
    Host mHost;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
    std::unique_ptr<net::HttpWorkers> mWorkers;

    std::optional<tones::User> mAccount;
    std::map<std::string, std::string> mImages; // url -> bytes ("" when the fetch failed)
    std::set<std::string> mImagesRequested;
    std::set<std::string> mDownloading;
    std::map<std::string, std::string> mAwaiting; // entry id -> title: installs sent to the engine
    // Tone3000 model ids being imported, each with the callers that asked again meanwhile.
    std::map<std::string, std::vector<ImportCallback>> mImporting;
    // Tone3000 OAuth state (user-scoped requests like Favourites).
    bool mT3OAuthPending = false;
    std::string mT3OAuthError;
    int mT3RefreshSeq = 0;
    std::vector<std::function<void(const std::string&, const std::string&)>> mT3Waiting;
    // Signed-in Tone3000 favourite tone IDs (1-hour cache).
    std::set<std::string> mT3Favorites;
    std::set<std::string> mT3FavoritesPending;
    std::map<std::string, bool> mT3FavoritesOverrides; // toggles made while a full load is in flight
    std::optional<std::chrono::system_clock::time_point> mT3FavoritesLoadedAt;
    std::string mT3FavoritesUser;
    bool mT3FavoritesLoading = false;
    int mT3FavoritesGeneration = 0;
    int mT3FavoritesVersion = 0;
    int mT3FavoritesInvalidationVersion = 0;
    std::map<std::string, ImportCallback> mPendingImports; // request id -> callback
    std::map<int, std::function<void()>> mListeners;
    int mNextListener = 1;
    Subscription mInstallSubscription, mResourceSubscription;

    // The preview (ToneServicePreview.cpp).
    std::string mPreviewItemId, mPreviewTitle;
    std::string mPrevPreviewItemId, mPrevPreviewTitle;
    std::string mPreviewStartingPresetId;
    std::string mPreviewSceneId;
    std::function<void(bool ok)> mPreviewOnReady;
    std::string mPriorPresetId; // what played before the first preview, put back by StopPreview
    bool mPreviewLoading = false;
    int mPreviewGeneration = 0; // a newer preview or a stop drops what an older one fetches
    Subscription mActivePresetSubscription;
    std::map<std::string, ItemArchiveDetail> mItemArchiveCache;

    // Lost models (CheckMissingModels).
    std::set<std::string> mReportedMissing; // "type:id", raised already this session
    std::string mMissingSignature;          // the preset's references and the library's size, last checked
    bool mOfferingMissing = false;          // a download is under way
};
} // namespace guitarfx::uiclient
