#include "uiclient/ToneService.h"

#include "controller/internal/PresetArchiveSupport.h"
#include "i18n/Strings.h"
#include "uiclient/FeatureFlags.h"
#include "util/Base64.h"

#include <algorithm>
#include <array>
#include <chrono>
#include <string_view>

namespace guitarfx::uiclient
{
namespace
{
constexpr int kConnectionTimeoutMs = 15000;
constexpr int kDownloadTimeoutMs = 60000; // a model can be tens of megabytes

std::string Base64(const std::string& bytes)
{
    return util::EncodeBase64(std::vector<std::uint8_t>(bytes.begin(), bytes.end()));
}

bool IsZip(const std::string& bytes)
{
    return bytes.size() > 4 && bytes[0] == 'P' && bytes[1] == 'K';
}

/// The model or IR file in a zip a provider serves: its first .nam/.json, or .wav/.ir.
std::optional<std::pair<std::string, std::string>> UnzipModel(const std::string& bytes, const std::string& resourceType)
{
    static constexpr std::array<std::string_view, 2> kNam{".nam", ".json"};
    static constexpr std::array<std::string_view, 2> kIr{".wav", ".ir"};
    const std::vector<std::uint8_t> zip(bytes.begin(), bytes.end());
    auto entry = controller_detail::ExtractFirstZipEntryWithExtension(
        zip, resourceType == "ir" ? std::span<const std::string_view>(kIr) : std::span<const std::string_view>(kNam));

    if (!entry)
    {
        return std::nullopt;
    }

    return std::make_pair(entry->name, std::string(entry->bytes.begin(), entry->bytes.end()));
}

/// Every preset of a pack that has no archive of its own, downloaded one by one.
struct PackDownload
{
    std::vector<ToneService::Download> archives; // in the pack's order
    std::size_t remaining = 0;
    bool failed = false;
};
} // namespace

ToneService::ToneService(UiClient& client, UiCommands& commands, Host host,
                         std::shared_ptr<net::HttpTransport> transport)
    : mClient(client), mCommands(commands), mHost(std::move(host)),
      mWorkers(std::make_unique<net::HttpWorkers>(std::move(transport), 3))
{
    mInstallSubscription = mClient.Subscribe(Topic::Tones, [this] { OnInstallsChanged(); });
    mResourceSubscription = mClient.Subscribe(Topic::Resources, [this] {
        OnResourcesChanged();
        CheckMissingModels();
    });
    mActivePresetSubscription = mClient.Subscribe(Topic::ActivePreset, [this] {
        OnActivePresetChanged();
        CheckMissingModels();
    });
    mCommands.onPresetFavoriteSet = [this](const std::string& presetId, bool favorite) {
        SyncFavorite(presetId, favorite);
    };
    mCommands.onPresetRatingSet = [this](const std::string& presetId, int rating) { SyncRating(presetId, rating); };
    mClient.onTone3000OAuthStatus = [this](const nlohmann::json& msg) { OnTone3000OAuthStatusMessage(msg); };
    mClient.onTone3000OAuthRefreshed = [this](const nlohmann::json& msg) { OnTone3000OAuthRefreshedMessage(msg); };
}

ToneService::~ToneService()
{
    // Callbacks already posted see this and do nothing; the workers, destroyed next, cut short
    // whatever is still in flight rather than waiting for the network to time out.
    mAlive->store(false);
    mCommands.onPresetFavoriteSet = nullptr;
    mCommands.onPresetRatingSet = nullptr;
    mClient.onTone3000OAuthStatus = nullptr;
    mClient.onTone3000OAuthRefreshed = nullptr;
    mWorkers.reset();
}

int ToneService::AddListener(std::function<void()> listener)
{
    mListeners[mNextListener] = std::move(listener);
    return mNextListener++;
}

void ToneService::RemoveListener(int id)
{
    mListeners.erase(id);
}

void ToneService::Changed()
{
    const auto listeners = mListeners; // a listener may remove itself

    for (const auto& [id, listener] : listeners)
    {
        if (listener)
        {
            listener();
        }
    }
}

// ── Requests ────────────────────────────────────────────────────────────────────

void ToneService::Request(const std::string& method, const std::string& url, const std::string& jsonBody, bool json,
                          BytesCallback done, Headers headers)
{
    const auto session = json ? SessionId() : std::string();
    auto alive = mAlive;
    auto* workers = mWorkers.get();
    auto post = mHost.post;

    mWorkers->Run([alive, workers, post, method, url, jsonBody, session, json, headers = std::move(headers),
                   done = std::move(done)] {
        const auto perform = [&](const std::string& withSession) {
            net::HttpRequest request;
            request.method = method;
            request.url = url;
            request.timeoutMs = json ? kConnectionTimeoutMs : kDownloadTimeoutMs;

            if (json)
            {
                request.headers.emplace_back("Accept", "application/json");
            }

            if (method != "GET" && (json || !jsonBody.empty()))
            {
                // POST, PUT and DELETE on tone sharing carry a JSON body; the service reads "{}" as no fields.
                request.body = jsonBody.empty() ? std::string("{}") : jsonBody;
                request.headers.emplace_back("Content-Type", "application/json");
            }

            if (!withSession.empty())
            {
                request.headers.emplace_back("x-session-id", withSession);
            }

            for (const auto& header : headers)
            {
                request.headers.push_back(header);
            }

            return workers->Perform(request);
        };

        auto response = perform(session);
        // As the web UI does: a stored session the service no longer knows is dropped, and the
        // request asked again without it.
        const bool retried = json && response.status == 401 && !session.empty() && !response.cancelled;

        if (retried)
        {
            response = perform({});
        }

        if (response.cancelled || !alive->load())
        {
            return;
        }

        HttpResult result{response.status, std::move(response.body), response.Header("x-session-id"), response.error,
                          retried && response.status != 401};
        post([alive, result = std::move(result), done] {
            if (alive->load())
            {
                done(result);
            }
        });
    });
}

void ToneService::CheckForUpdate(const std::string& currentVersion, const std::string& os, const std::string& cpu,
                                 bool standalone, const std::string& instanceId,
                                 std::function<void(const std::optional<AvailableUpdate>&)> callback)
{
    const nlohmann::json body = {{"current_version", currentVersion},
                                 {"os", os},
                                 {"cpu", cpu},
                                 {"is_standalone", standalone},
                                 {"instance_id", instanceId}};
    // json=false: no session header. The body still goes as JSON (every POST carries one).
    Request("POST", tones::ResolveUrl("/app/updatecheck"), body.dump(), false,
            [currentVersion, callback = std::move(callback)](const HttpResult& result) {
                const auto response = tones::ParseResponse(result.status, result.body);

                if (!response.ok || !response.data.is_object())
                {
                    callback(std::nullopt);
                    return;
                }

                const auto& data = response.data;
                const auto latest = data.value("latest_version", std::string());

                if (!IsVersionNewer(latest, currentVersion))
                {
                    callback(std::nullopt);
                    return;
                }

                AvailableUpdate update;
                update.version = latest;
                const auto url = data.value("download_url", std::string());
                update.downloadUrl =
                    url.rfind("https://", 0) == 0 || url.rfind("http://", 0) == 0 ? url : std::string();
                update.releaseNotes = data.value("release_notes", std::string());
                callback(update);
            });
}

void ToneService::SearchBackingTracks(const std::string& normalizedQuery, const std::string& apiKey,
                                      BackingTracksCallback callback)
{
    // json=false: no session header, which is the Soundshed service's, not Google's.
    Request("GET", jam::SearchUrl(normalizedQuery, apiKey), {}, false,
            [callback = std::move(callback)](const HttpResult& result) {
                const auto payload = nlohmann::json::parse(result.body, nullptr, false);

                if (result.status < 200 || result.status >= 300)
                {
                    callback({}, jam::DescribeError(static_cast<int>(result.status), payload));
                    return;
                }

                callback(jam::ParseSearchResults(payload), {});
            });
}

void ToneService::Get(const std::string& path, Callback callback)
{
    Request("GET", tones::ResolveUrl(path), {}, true, [this, callback = std::move(callback)](const HttpResult& result) {
        auto response = tones::ParseResponse(result.status, result.body, result.sessionHeader);

        if (result.status == 0 && !result.error.empty())
        {
            response.error = result.error;
        }

        if (result.droppedSession)
        {
            StoreSession({});
        }

        if (!response.sessionId.empty())
        {
            StoreSession(response.sessionId);
        }

        callback(response);
    });
}

void ToneService::Post(const std::string& path, const nlohmann::json& body, Callback callback)
{
    ToneRequest("POST", path, body.dump(), std::move(callback));
}

void ToneService::Patch(const std::string& path, const nlohmann::json& body, Callback callback)
{
    ToneRequest("PATCH", path, body.dump(), std::move(callback));
}

void ToneService::Delete(const std::string& path, Callback callback)
{
    ToneRequest("DELETE", path, {}, std::move(callback));
}

void ToneService::ToneRequest(const std::string& method, const std::string& path, const std::string& body,
                              Callback callback)
{
    Request(method, tones::ResolveUrl(path), body, true,
            [this, callback = std::move(callback)](const HttpResult& result) {
                auto response = tones::ParseResponse(result.status, result.body, result.sessionHeader);

                if (result.status == 0 && !result.error.empty())
                {
                    response.error = result.error;
                }

                if (result.droppedSession)
                {
                    StoreSession({});
                }

                if (!response.sessionId.empty())
                {
                    StoreSession(response.sessionId);
                }

                callback(response);
            });
}

const std::string* ToneService::Image(const std::string& url)
{
    if (url.empty())
    {
        return nullptr;
    }

    if (const auto it = mImages.find(url); it != mImages.end())
    {
        return &it->second;
    }

    if (mImagesRequested.insert(url).second)
    {
        Request("GET", url, {}, false, [this, url](const HttpResult& result) {
            mImages[url] = result.status == 200 ? result.body : std::string();
            Changed();
        });
    }

    return nullptr;
}

// ── Account ─────────────────────────────────────────────────────────────────────

std::string ToneService::SessionId() const
{
    const auto& settings = mClient.State().appSettings;
    const auto it = settings.find(tones::kSessionSettingKey);
    return it != settings.end() && it->is_string() ? it->get<std::string>() : std::string();
}

bool ToneService::HasSession() const
{
    return !SessionId().empty();
}

void ToneService::StoreSession(const std::string& session)
{
    if (session == SessionId())
    {
        return;
    }

    // The web UI's own setting: a sign-in here is a sign-in there. Null unsets it.
    mCommands.SetSetting(tones::kSessionSettingKey, session.empty() ? nlohmann::json() : nlohmann::json(session));

    if (session.empty() && mAccount)
    {
        mAccount.reset();
        Changed();
    }
}

void ToneService::RefreshAccount()
{
    if (!HasSession())
    {
        if (mAccount)
        {
            mAccount.reset();
            Changed();
        }

        return;
    }

    Get("/auth/me", [this](const Response& response) {
        mAccount = response.ok ? tones::ParseUser(response.data) : std::nullopt;
        Changed();
    });
}

void ToneService::RequestCode(const std::string& email, Callback callback)
{
    Post("/auth/start", {{"email", email}}, std::move(callback));
}

void ToneService::VerifyCode(const std::string& email, const std::string& code, Callback callback)
{
    Post("/auth/verify", {{"email", email}, {"code", code}},
         [this, callback = std::move(callback)](const Response& response) {
             if (response.ok)
             {
                 mAccount = tones::ParseUser(response.data);
                 Changed();
             }

             callback(response);
         });
}

void ToneService::SignOut()
{
    // Asked with the session still set, then forgotten here whatever the answer.
    Post("/auth/logout", nlohmann::json::object(), [](const Response&) {});
    StoreSession({});
    mAccount.reset();
    Changed();
}

// ── Installing ──────────────────────────────────────────────────────────────────

void ToneService::SetDownloading(const std::string& entryId, bool downloading)
{
    if (downloading ? mDownloading.insert(entryId).second : mDownloading.erase(entryId) > 0)
    {
        Changed();
    }
}

void ToneService::DownloadFailed(const std::string& entryId, const std::string& title, const std::string& reason)
{
    SetDownloading(entryId, false);

    if (mHost.toast)
    {
        mHost.toast(Tr("tones.couldNotDownload", {{"title", title}}), reason, true);
    }
}

void ToneService::Install(const tones::Tone& tone)
{
    if (tone.id.empty() || IsDownloading(tones::EntryIdFor(tone)))
    {
        return;
    }

    if (tone.IsPack())
    {
        InstallPack(tone);
    }
    else
    {
        InstallItem(tone);
    }
}

void ToneService::Remove(const std::string& entryId)
{
    mCommands.DeleteInstalledPresetArchive(entryId);
}

void ToneService::InstallItem(const tones::Tone& tone)
{
    const auto entryId = tones::ItemEntryId(tone.id);
    SetDownloading(entryId, true);
    Request("GET", tones::ResolveUrl(tones::ItemDownloadPath(tone.id)), {}, false,
            [this, tone, entryId](const HttpResult& result) {
                if (result.status != 200 || result.body.empty())
                {
                    DownloadFailed(entryId, tone.title,
                                   result.status == 0 ? result.error
                                                      : tones::ParseResponse(result.status, result.body).error);
                    return;
                }

                ResolveAndInstall({{"id", entryId}, {"title", tone.title}, {"source", "toneSharingApi"}}, {},
                                  {{tone.title, result.body, tone.id}});
            });
}

void ToneService::InstallPack(const tones::Tone& tone)
{
    const auto entryId = tones::PackEntryId(tone.id);
    SetDownloading(entryId, true);

    Get(tones::PackPath(tone.id), [this, tone, entryId](const Response& response) {
        const auto detail = response.ok ? tones::ParsePackDetail(response.data) : std::nullopt;

        if (!detail)
        {
            DownloadFailed(entryId, tone.title, response.error);
            return;
        }

        const auto title = detail->pack.title.empty() ? tone.title : detail->pack.title;
        const nlohmann::json entry = {
            {"id", entryId}, {"title", title}, {"source", "toneSharingApi"}, {"packId", tone.id}};

        Request("GET", tones::ResolveUrl(tones::PackDownloadPath(tone.id)), {}, false,
                [this, detail = *detail, entry, entryId, title](const HttpResult& archive) {
                    // A pack with an archive of its own installs from it.
                    if (archive.status == 200 && !archive.body.empty())
                    {
                        ResolveAndInstall(entry, title, {{title, archive.body, {}}});
                        return;
                    }

                    // Most have none (409): its presets are fetched one by one, as the web UI does.
                    if (archive.status != 409)
                    {
                        DownloadFailed(entryId, title,
                                       archive.status == 0 ? archive.error
                                                           : tones::ParseResponse(archive.status, archive.body).error);
                        return;
                    }

                    if (detail.items.empty())
                    {
                        DownloadFailed(entryId, title, Tr("tones.thisPackHasNoPresets"));
                        return;
                    }

                    auto pack = std::make_shared<PackDownload>();
                    pack->archives.resize(detail.items.size());
                    pack->remaining = detail.items.size();

                    for (std::size_t i = 0; i < detail.items.size(); ++i)
                    {
                        const auto item = detail.items[i];
                        Request("GET", tones::ResolveUrl(tones::ItemDownloadPath(item.itemId)), {}, false,
                                [this, pack, i, item, entry, entryId, title](const HttpResult& result) {
                                    if (pack->failed)
                                    {
                                        return;
                                    }

                                    if (result.status != 200 || result.body.empty())
                                    {
                                        pack->failed = true;
                                        DownloadFailed(
                                            entryId, title,
                                            "\"" + item.title + "\": " +
                                                (result.status == 0
                                                     ? result.error
                                                     : tones::ParseResponse(result.status, result.body).error));
                                        return;
                                    }

                                    pack->archives[i] = {item.title, result.body, item.itemId};

                                    if (--pack->remaining == 0)
                                    {
                                        ResolveAndInstall(entry, title, pack->archives);
                                    }
                                });
                    }
                });
    });
}

void ToneService::ResolveAndInstall(const nlohmann::json& entry, const std::string& folder,
                                    std::vector<Download> archives)
{
    // The models the archives name and the library lacks, once each.
    std::vector<tone3000::RemoteRef> missing;
    std::set<std::string> seen;

    for (const auto& archive : archives)
    {
        for (auto& ref : tone3000::MissingRemoteRefs(mClient.State(), archive.bytes))
        {
            if (ref.provider == "tone3000" && seen.insert(ref.id).second)
            {
                missing.push_back(std::move(ref));
            }
        }
    }

    if (missing.empty())
    {
        SendInstall(entry, folder, archives);
        return;
    }

    if (Tone3000NeedsKey() && mHost.needTone3000Key)
    {
        mHost.needTone3000Key(
            [this, entry, folder, archives] {
                // Asked again: the key may still be missing (the prompt was closed some other way).
                if (Tone3000NeedsKey())
                {
                    DownloadFailed(entry.value("id", std::string()), entry.value("title", std::string()),
                                   Tr("tones.aTone3000ApiKeyIs"));
                    return;
                }

                ResolveAndInstall(entry, folder, archives);
            },
            [this, entry] {
                DownloadFailed(entry.value("id", std::string()), entry.value("title", std::string()),
                               Tr("tones.importCancelledItNeedsA"));
            });
        return;
    }

    // Each fetched and imported; the install goes once every one has answered. One that cannot
    // be had leaves the engine to refuse the install, saying which.
    struct Pending
    {
        std::size_t remaining = 0;
        std::vector<std::string> failed;
    };

    auto pending = std::make_shared<Pending>();
    pending->remaining = missing.size();
    auto shared = std::make_shared<std::vector<Download>>(std::move(archives));
    const auto title = entry.value("title", std::string());

    const auto finishOne = [this, pending, shared, entry, folder, title](const std::string& name,
                                                                         const std::string& error) {
        if (!error.empty())
        {
            pending->failed.push_back(name + " (" + error + ")");
        }

        if (--pending->remaining > 0)
        {
            return;
        }

        if (!pending->failed.empty() && mHost.toast)
        {
            std::string list;

            for (const auto& f : pending->failed)
            {
                list += (list.empty() ? "" : ", ") + f;
            }

            mHost.toast(Tr("tones.someTone3000ModelsCouldNot"), list, true);
        }

        SendInstall(entry, folder, *shared);
    };

    for (const auto& ref : missing)
    {
        FetchRemoteRef(ref, [this, ref, finishOne](const std::string& bytes, const std::string& error) {
            const auto name = ref.name.empty() ? ref.id : ref.name;

            if (!error.empty())
            {
                finishOne(name, error);
                return;
            }

            std::string file = bytes;

            if (IsZip(bytes))
            {
                const auto entry = UnzipModel(bytes, ref.type);

                if (!entry)
                {
                    finishOne(name, Tr("tone3000.noModelInTheDownload"));
                    return;
                }

                file = entry->second;
            }

            ImportAndWait(tone3000::ImportPayloadForRef(ref, Base64(file)),
                          [finishOne, name](const std::string&, const std::string& importError) {
                              finishOne(name, importError);
                          });
        });
    }
}

void ToneService::SendInstall(const nlohmann::json& entry, const std::string& folder,
                              const std::vector<Download>& archives)
{
    const auto entryId = entry.value("id", std::string());
    SetDownloading(entryId, false);
    mAwaiting[entryId] = entry.value("title", std::string());
    auto list = nlohmann::json::array();

    for (const auto& archive : archives)
    {
        nlohmann::json item = {{"title", archive.title}, {"data", Base64(archive.bytes)}};

        if (!archive.itemId.empty())
        {
            item["itemId"] = archive.itemId;
        }

        list.push_back(std::move(item));
    }

    mCommands.InstallPresetArchives(entry, folder, std::move(list));
}

void ToneService::OnInstallsChanged()
{
    // The engine's answer to an install this service asked for: said once. A failure is on
    // screen already, as the engine's own error.
    const auto& installs = mClient.State().toneInstalls;

    for (auto it = mAwaiting.begin(); it != mAwaiting.end();)
    {
        const auto install = installs.find(it->first);

        if (install == installs.end() || install->second.status == ToneInstall::Status::Installing)
        {
            ++it;
            continue;
        }

        if (install->second.status == ToneInstall::Status::Installed && mHost.toast)
        {
            const auto count = install->second.presetIds.size();
            mHost.toast(Tr("tones.installed", {{"value", it->second}}),
                        Tr("tones.presetsAddedToYourLibrary", {{"count", count}}), false);
        }

        it = mAwaiting.erase(it);
    }

    Changed();
}

// ── Tone3000 ────────────────────────────────────────────────────────────────────

namespace
{
double SteadySeconds()
{
    return std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count();
}
} // namespace

bool ToneService::Tone3000UsesRelay() const
{
    return tone3000::UsesRelay(mClient.State().appSettings);
}

bool ToneService::Tone3000NeedsKey() const
{
    return false;
}

bool ToneService::Tone3000SignedIn() const
{
    return tone3000::IsSignedIn(mClient.State().appSettings);
}

std::string ToneService::Tone3000Username() const
{
    return tone3000::SignedInUsername(mClient.State().appSettings);
}

void ToneService::StartTone3000SignIn()
{
    mT3OAuthPending = true;
    mT3OAuthError.clear();
    mClient.Send("startTone3000OAuth", nlohmann::json::object());
    Changed();
}

void ToneService::CancelTone3000SignIn()
{
    mT3OAuthPending = false;
    mT3OAuthError.clear();
    mClient.Send("cancelTone3000OAuth", nlohmann::json::object());
    Changed();
}

void ToneService::SignOutTone3000()
{
    mT3OAuthPending = false;
    mT3OAuthError.clear();
    ClearTone3000FavoritesCache(true);
    mClient.Send("disconnectTone3000OAuth", nlohmann::json::object());
    Changed();
}

void ToneService::OnTone3000OAuthStatusMessage(const nlohmann::json& msg)
{
    const auto status = msg.value("status", std::string{});

    if (status == "pending")
    {
        mT3OAuthPending = true;
        mT3OAuthError.clear();
        const auto authorizeUrl = msg.value("authorizeUrl", std::string{});

        if (!authorizeUrl.empty())
        {
            mCommands.OpenUrl(authorizeUrl);
        }
    }
    else
    {
        mT3OAuthPending = false;

        if (status == "error" || status == "expired")
        {
            mT3OAuthError = msg.value("error", std::string{});
        }
        else
        {
            mT3OAuthError.clear();
        }

        if (status == "disconnected" || status == "expired")
        {
            ClearTone3000FavoritesCache(true);
        }
        else if (status == "connected" && mT3FavoritesUser != Tone3000Username())
        {
            ClearTone3000FavoritesCache(false);
        }
    }

    Changed();
}

void ToneService::OnTone3000OAuthRefreshedMessage(const nlohmann::json& msg)
{
    const bool ok = msg.value("ok", false);
    const std::string token = ok ? msg.value("accessToken", std::string{}) : std::string{};
    const std::string error = ok ? std::string{} : msg.value("error", std::string{Tr("tones.tone3000SessionExpired")});

    auto waiting = std::exchange(mT3Waiting, {});

    for (auto& w : waiting)
    {
        w(token, error);
    }

    Changed();
}

void ToneService::Tone3000OAuthToken(bool forceRefresh,
                                     std::function<void(const std::string& token, const std::string& error)> done)
{
    const auto& settings = mClient.State().appSettings;
    const auto accessToken = tone3000::OAuthAccessToken(settings);
    const auto refreshToken = tone3000::OAuthRefreshToken(settings);
    const auto expiresAtMs = tone3000::OAuthExpiresAtMs(settings);
    const auto nowMs =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();

    if (!forceRefresh && !accessToken.empty() && (expiresAtMs == 0 || (expiresAtMs - nowMs) > 60000))
    {
        done(accessToken, {});
        return;
    }

    if (refreshToken.empty())
    {
        if (!forceRefresh && !accessToken.empty())
        {
            done(accessToken, {});
        }
        else
        {
            done({}, Tr("common.signInWithTone3000To"));
        }

        return;
    }

    mT3Waiting.push_back(std::move(done));

    if (mT3Waiting.size() > 1)
    {
        return; // refresh already in flight
    }

    const std::string requestId = "nanoq-t3k-" + std::to_string(++mT3RefreshSeq);
    mClient.Send("refreshTone3000OAuth", {{"requestId", requestId}});
}

void ToneService::Tone3000DirectRequest(const std::string& method, const std::string& url, BytesCallback done)
{
    Tone3000OAuthToken(false, [this, method, url, done = std::move(done)](const std::string& token,
                                                                          const std::string& error) mutable {
        if (token.empty())
        {
            done(HttpResult{0, {}, {}, error, false});
            return;
        }

        Request(method, url, {}, false,
                [this, method, url, done = std::move(done)](const HttpResult& first) mutable {
                    if (first.status != 401)
                    {
                        done(first);
                        return;
                    }

                    Tone3000OAuthToken(true, [this, method, url, first, done = std::move(done)](
                                                 const std::string& refreshed, const std::string&) mutable {
                        if (refreshed.empty())
                        {
                            done(first);
                            return;
                        }

                        Request(method, url, {}, false, std::move(done), {{"Authorization", "Bearer " + refreshed}});
                    });
                },
                {{"Authorization", "Bearer " + token}});
    });
}

void ToneService::Tone3000DirectGet(const std::string& url, BytesCallback done)
{
    Tone3000DirectRequest("GET", url, std::move(done));
}

void ToneService::Tone3000Get(const std::string& url, BytesCallback done)
{
    // User-scoped endpoints (Favourites, profile) go directly to Tone3000 with the user's OAuth token.
    if (tone3000::IsUserScopedUrl(url))
    {
        Tone3000DirectGet(url, std::move(done));
        return;
    }

    // All public Tone3000 traffic routes through the Soundshed proxy.
    const std::string proxiedUrl = tone3000::ThroughRelay(url);
    Request("GET", proxiedUrl, {}, false,
            [this, url, proxiedUrl, done = std::move(done)](const HttpResult& result) mutable {
                // If the proxy cannot see a private tone/model and the player is signed in,
                // fall back to fetching directly with their OAuth token.
                if ((result.status == 403 || result.status == 404) && Tone3000SignedIn() && proxiedUrl != url)
                {
                    Tone3000DirectGet(url, std::move(done));
                    return;
                }

                done(result);
            });
}

void ToneService::VerifyTone3000Key(const std::string&, std::function<void(bool, const std::string&)> callback)
{
    callback(false, Tr("tones.tone3000ReplacedApiKeysWith"));
}

void ToneService::CheckTone3000Health(std::function<void(const std::string&)> callback)
{
    Request("GET", std::string(tone3000::kProxyBase) + "/health", {}, false,
            [callback = std::move(callback)](const HttpResult& result) {
                if (result.status >= 200 && result.status < 300)
                {
                    callback(Tr("tone3000.apiHealthOk"));
                    return;
                }

                std::string reason = result.status == 0 ? result.error : Tr("common.http", {{"status", result.status}});
                const auto payload = nlohmann::json::parse(result.body, nullptr, false);

                if (payload.is_object() && payload.contains("error") && payload["error"].is_object())
                {
                    const auto message = payload["error"].value("message", std::string());

                    if (!message.empty())
                    {
                        reason = message;
                    }
                }

                callback(Tr("tone3000.apiHealthFailed",
                            {{"message", (reason.empty() ? std::string(Tr("common.noAnswer")) : reason)}}));
            });
}

void ToneService::SearchTone3000(const std::string& query, const std::string& gear, const std::string& sort,
                                 const std::string& architecture, int page, TonesCallback callback)
{
    const auto url = tone3000::OfficialUrl(tone3000::TonesSearchPath(query, gear, sort, architecture, page));
    Tone3000Get(url, [callback = std::move(callback)](const HttpResult& result) {
        if (result.status != 200)
        {
            callback({},
                     result.status == 0 ? result.error : Tr("tones.tone3000SearchFailed", {{"status", result.status}}));
            return;
        }

        const auto body = nlohmann::json::parse(result.body, nullptr, false);

        if (body.is_discarded())
        {
            callback({}, Tr("tones.tone3000SentAnAnswerThat"));
            return;
        }

        callback(tone3000::ParseTones(body), {});
    });
}

void ToneService::Tone3000Favourites(int page, TonesCallback callback)
{
    Tone3000Get(tone3000::OfficialUrl(tone3000::FavoritesPath(page)),
                [this, callback = std::move(callback)](const HttpResult& result) {
                    if (result.status != 200)
                    {
                        // Tone3000 answers these for a key that cannot list favourites (the web UI's wording).
                        callback({}, result.status == 401 || result.status == 403 || result.status == 404
                                         ? std::string(Tr("tone3000.favouritesAreOnlyAvailableIn"))
                                     : result.status == 0 ? result.error
                                                          : Tr("common.searchFailed", {{"status", result.status}}));
                        return;
                    }

                    const auto body = nlohmann::json::parse(result.body, nullptr, false);

                    if (body.is_discarded())
                    {
                        callback({}, Tr("tones.tone3000SentAnAnswerThat"));
                        return;
                    }

                    auto parsed = tone3000::ParseTones(body);
                    RecordTone3000FavoritePage(parsed.items, parsed.page, parsed.totalPages);
                    callback(parsed, {});
                });
}

bool ToneService::IsTone3000Favorited(const std::string& toneId) const
{
    return Tone3000SignedIn() && !toneId.empty() && mT3Favorites.count(toneId) > 0;
}

bool ToneService::IsTone3000FavoritePending(const std::string& toneId) const
{
    return !toneId.empty() && mT3FavoritesPending.count(toneId) > 0;
}

void ToneService::ClearTone3000FavoritesCache(bool invalidatePages)
{
    ++mT3FavoritesGeneration;
    mT3FavoritesLoading = false;
    mT3FavoritesOverrides.clear();
    mT3Favorites.clear();
    mT3FavoritesPending.clear();
    mT3FavoritesLoadedAt.reset();
    mT3FavoritesUser.clear();
    ++mT3FavoritesVersion;

    if (invalidatePages)
    {
        ++mT3FavoritesInvalidationVersion;
    }
}

void ToneService::RecordTone3000FavoritePage(const std::vector<tone3000::Tone>& tones, int page, int totalPages)
{
    if (!Tone3000SignedIn())
    {
        return;
    }

    bool changed = false;

    if (page <= 1 && totalPages <= 1)
    {
        std::set<std::string> next;

        for (const auto& t : tones)
        {
            if (!t.id.empty())
            {
                next.insert(t.id);
            }
        }

        if (next != mT3Favorites)
        {
            mT3Favorites = std::move(next);
            changed = true;
        }

        mT3FavoritesLoadedAt = std::chrono::system_clock::now();
        mT3FavoritesUser = Tone3000Username();
    }
    else
    {
        for (const auto& t : tones)
        {
            if (!t.id.empty() && mT3Favorites.insert(t.id).second)
            {
                changed = true;
            }
        }
    }

    if (changed)
    {
        ++mT3FavoritesVersion;
        Changed();
    }
}

void ToneService::EnsureTone3000FavoritesLoaded(bool force)
{
    if (!Tone3000SignedIn())
    {
        if (!mT3Favorites.empty() || mT3FavoritesLoadedAt.has_value())
        {
            ClearTone3000FavoritesCache(false);
            Changed();
        }

        return;
    }

    const auto now = std::chrono::system_clock::now();
    const auto username = Tone3000Username();

    if (!force && mT3FavoritesLoadedAt.has_value() && mT3FavoritesUser == username && now >= *mT3FavoritesLoadedAt &&
        (now - *mT3FavoritesLoadedAt) < std::chrono::hours(1))
    {
        return;
    }

    if (mT3FavoritesLoading && !force)
    {
        return;
    }

    static constexpr int kFavoritesPageSize = 25;
    static constexpr int kMaxFavoritesPages = 20;

    mT3FavoritesLoading = true;
    mT3FavoritesOverrides.clear();
    const int generation = ++mT3FavoritesGeneration;
    auto collected = std::make_shared<std::set<std::string>>();
    auto next = std::make_shared<std::function<void(int)>>();

    *next = [this, generation, collected, next](int page) {
        Tone3000Get(tone3000::OfficialUrl(tone3000::FavoritesPath(page, kFavoritesPageSize)),
                    [this, generation, collected, next, page](const HttpResult& result) {
                        if (generation != mT3FavoritesGeneration || !Tone3000SignedIn())
                        {
                            return;
                        }

                        if (result.status != 200)
                        {
                            mT3FavoritesLoading = false;
                            mT3FavoritesOverrides.clear();
                            return;
                        }

                        const auto body = nlohmann::json::parse(result.body, nullptr, false);

                        if (body.is_discarded())
                        {
                            mT3FavoritesLoading = false;
                            mT3FavoritesOverrides.clear();
                            return;
                        }

                        const auto parsed = tone3000::ParseTones(body);
                        int added = 0;

                        for (const auto& t : parsed.items)
                        {
                            if (!t.id.empty() && collected->insert(t.id).second)
                            {
                                ++added;
                            }
                        }

                        const bool reportsPages =
                            body.is_object() &&
                            (body.contains("total_pages") || body.contains("totalPages") || body.contains("pages") ||
                             body.contains("total") || body.contains("total_count") || body.contains("count"));
                        const bool lastPage = reportsPages
                                                  ? (page >= parsed.totalPages)
                                                  : (static_cast<int>(parsed.items.size()) < kFavoritesPageSize);

                        if (added > 0 && !lastPage && page < kMaxFavoritesPages)
                        {
                            (*next)(page + 1);
                            return;
                        }

                        for (const auto& [id, fav] : mT3FavoritesOverrides)
                        {
                            if (fav)
                            {
                                collected->insert(id);
                            }
                            else
                            {
                                collected->erase(id);
                            }
                        }

                        mT3FavoritesOverrides.clear();
                        mT3Favorites = std::move(*collected);
                        mT3FavoritesLoadedAt = std::chrono::system_clock::now();
                        mT3FavoritesUser = Tone3000Username();
                        mT3FavoritesLoading = false;
                        ++mT3FavoritesVersion;
                        Changed();
                    });
    };

    (*next)(1);
}

void ToneService::ToggleTone3000Favorite(const tone3000::Tone& tone, std::function<void(bool favorited)> onDone)
{
    if (!Tone3000SignedIn() || tone.id.empty() || mT3FavoritesPending.count(tone.id) > 0)
    {
        if (onDone)
        {
            onDone(IsTone3000Favorited(tone.id));
        }

        return;
    }

    const std::string toneId = tone.id;
    const std::string title = tone.title.empty() ? std::string("Tone3000") : tone.title;
    const bool wasFavorite = mT3Favorites.count(toneId) > 0;
    const bool nextFavorite = !wasFavorite;
    const int generation = mT3FavoritesGeneration;

    if (nextFavorite)
    {
        mT3Favorites.insert(toneId);
    }
    else
    {
        mT3Favorites.erase(toneId);
    }

    if (mT3FavoritesLoading)
    {
        mT3FavoritesOverrides[toneId] = nextFavorite;
    }

    mT3FavoritesPending.insert(toneId);
    ++mT3FavoritesVersion;
    Changed();

    const std::string method = nextFavorite ? "PUT" : "DELETE";
    const std::string url = tone3000::OfficialUrl(tone3000::FavoritePath(toneId));
    Tone3000DirectRequest(method, url,
                          [this, generation, toneId, title, wasFavorite, nextFavorite,
                           onDone = std::move(onDone)](const HttpResult& result) {
                              mT3FavoritesPending.erase(toneId);
                              const bool ok = result.status >= 200 && result.status < 300;

                              if (ok)
                              {
                                  if (generation == mT3FavoritesGeneration && Tone3000SignedIn())
                                  {
                                      ++mT3FavoritesInvalidationVersion;
                                  }

                                  ++mT3FavoritesVersion;
                                  Changed();

                                  if (onDone)
                                  {
                                      onDone(nextFavorite);
                                  }

                                  return;
                              }

                              if (generation == mT3FavoritesGeneration)
                              {
                                  if (wasFavorite)
                                  {
                                      mT3Favorites.insert(toneId);
                                  }
                                  else
                                  {
                                      mT3Favorites.erase(toneId);
                                  }

                                  if (mT3FavoritesLoading)
                                  {
                                      mT3FavoritesOverrides[toneId] = wasFavorite;
                                  }
                              }

                              ++mT3FavoritesVersion;
                              Changed();

                              if (mHost.toast)
                              {
                                  mHost.toast(nextFavorite ? Tr("tone3000.couldNotFavouriteTone")
                                                           : Tr("tone3000.couldNotRemoveFavourite"),
                                              title, true);
                              }

                              if (onDone)
                              {
                                  onDone(wasFavorite);
                              }
                          });
}

void ToneService::Tone3000Models(const std::string& toneId, ModelsCallback callback)
{
    Tone3000Models(toneId, {}, std::move(callback));
}

void ToneService::Tone3000Models(const std::string& toneId, const std::string& architecture, ModelsCallback callback)
{
    // The default listing (A1 and custom, in the creator's order) page by page, then the A2 twins;
    // with an architecture, only its listing.
    struct Walk
    {
        std::vector<tone3000::Model> models;
        std::set<std::string> ids;
        std::string architecture; // empty while on the default listing
        int page = 1;
    };

    auto walk = std::make_shared<Walk>();
    walk->architecture = architecture;
    auto next = std::make_shared<std::function<void()>>();
    *next = [this, walk, next, toneId, callback] {
        const auto url = tone3000::OfficialUrl(tone3000::ModelsPath(toneId, walk->page, walk->architecture));
        Tone3000Get(url, [walk, next, callback](const HttpResult& result) {
            const auto body =
                result.status == 200 ? nlohmann::json::parse(result.body, nullptr, false) : nlohmann::json();

            if (result.status == 0)
            {
                callback(walk->models, result.error);
                *next = nullptr;
                return;
            }

            // Past the last page the API answers 500; anything unreadable ends this listing.
            tone3000::Page<tone3000::Model> page;

            if (!body.is_discarded() && !body.is_null())
            {
                page = tone3000::ParseModels(body);
            }

            for (auto& model : page.items)
            {
                if (walk->ids.insert(model.id).second)
                {
                    walk->models.push_back(std::move(model));
                }
            }

            if (!page.items.empty() && walk->page < page.totalPages && walk->page < tone3000::kMaxModelPages)
            {
                ++walk->page;
                (*next)();
                return;
            }

            if (walk->architecture.empty())
            {
                walk->architecture = "2";
                walk->page = 1;
                (*next)();
                return;
            }

            callback(walk->models, {});
            *next = nullptr; // breaks the cycle
        });
    };
    (*next)();
}

void ToneService::ImportTone3000(const tone3000::Tone& tone, const tone3000::Model& model,
                                 const std::string& resourceType, const std::string& category, ImportCallback callback)
{
    if (const auto* existing = tone3000::FindImported(mClient.State(), resourceType, model))
    {
        callback(existing->id, {});
        return;
    }

    if (model.modelUrl.empty())
    {
        callback({}, Tr("tones.tone3000GaveNoDownloadFor"));
        return;
    }

    // Asked again while it downloads: told how that import ends, so a count of models done
    // (Import All, "Importing 2/5") still reaches its total.
    if (const auto running = mImporting.find(model.id); running != mImporting.end())
    {
        running->second.push_back(std::move(callback));
        return;
    }

    mImporting[model.id];

    Changed();

    Tone3000Get(model.modelUrl, [this, tone, model, resourceType, category, callback](const HttpResult& result) {
        const auto finish = [this, model, callback](const std::string& id, const std::string& error) {
            std::vector<ImportCallback> waiting;

            if (const auto running = mImporting.find(model.id); running != mImporting.end())
            {
                waiting = std::move(running->second);
                mImporting.erase(running);
            }

            Changed();
            callback(id, error);

            for (const auto& waiter : waiting)
            {
                if (waiter)
                {
                    waiter(id, error);
                }
            }
        };

        if (result.status != 200 || result.body.empty())
        {
            finish({}, result.status == 0 ? result.error : Tr("tones.theDownloadFailed", {{"status", result.status}}));
            return;
        }

        std::string bytes = result.body;
        std::string entry;

        if (IsZip(bytes))
        {
            const auto unzipped = UnzipModel(bytes, resourceType);

            if (!unzipped)
            {
                finish({}, Tr("tones.theDownloadHoldsNoModel"));
                return;
            }

            entry = unzipped->first;
            bytes = unzipped->second;
        }

        ImportAndWait(tone3000::ImportPayload(tone, model, resourceType, category, Base64(bytes), entry), finish);
    });
}

void ToneService::DownloadTone3000(const tone3000::Model& model, const std::string& resourceType,
                                   DownloadCallback callback)
{
    if (model.modelUrl.empty())
    {
        callback({}, Tr("tones.tone3000GaveNoDownloadFor"));
        return;
    }

    Tone3000Get(model.modelUrl, [resourceType, callback](const HttpResult& result) {
        if (result.status != 200 || result.body.empty())
        {
            callback({},
                     result.status == 0 ? result.error : Tr("tones.theDownloadFailed", {{"status", result.status}}));
            return;
        }

        std::string bytes = result.body;

        if (IsZip(bytes))
        {
            const auto unzipped = UnzipModel(bytes, resourceType);

            if (!unzipped)
            {
                callback({}, Tr("tones.theDownloadHoldsNoModel"));
                return;
            }

            bytes = unzipped->second;
        }

        callback(Base64(bytes), {});
    });
}

void ToneService::Tone3000ModelsByContentHash(const std::string& contentHash, ModelsCallback callback)
{
    Tone3000Get(tone3000::OfficialUrl(tone3000::ModelLookupPath(contentHash)), [callback](const HttpResult& result) {
        if (result.status != 200)
        {
            callback({}, result.status == 0 ? result.error : Tr("tones.lookupFailed", {{"status", result.status}}));
            return;
        }

        const auto body = nlohmann::json::parse(result.body, nullptr, false);
        callback(body.is_discarded() ? std::vector<tone3000::Model>{} : tone3000::ParseModels(body).items, {});
    });
}

void ToneService::Tone3000Tone(const std::string& toneId, ToneCallback callback)
{
    Tone3000Get(tone3000::OfficialUrl(tone3000::TonePath(toneId)), [callback](const HttpResult& result) {
        if (result.status == 403 || result.status == 404)
        {
            callback(std::nullopt, {});
            return;
        }

        if (result.status != 200)
        {
            callback(std::nullopt,
                     result.status == 0 ? result.error : Tr("tones.toneLookupFailed", {{"status", result.status}}));
            return;
        }

        const auto body = nlohmann::json::parse(result.body, nullptr, false);

        if (body.is_discarded() || !body.is_object())
        {
            callback(std::nullopt, {});
            return;
        }

        // The relay may wrap the tone ({ "data": {...} }) as it wraps a page.
        const auto& tone = body.contains("data") && body["data"].is_object() ? body["data"] : body;
        auto parsed = tone3000::ParseTone(tone);
        callback(parsed.id.empty() ? std::nullopt : std::optional<tone3000::Tone>(std::move(parsed)), {});
    });
}

void ToneService::FetchRemoteRef(const tone3000::RemoteRef& ref,
                                 std::function<void(const std::string&, const std::string&)> done)
{
    const auto download = [this](const std::string& url,
                                 std::function<void(const std::string&, const std::string&)> finished) {
        Tone3000Get(url, [finished](const HttpResult& result) {
            if (result.status != 200 || result.body.empty())
            {
                finished({},
                         result.status == 0 ? result.error : Tr("tones.downloadFailed", {{"status", result.status}}));
            }
            else
            {
                finished(result.body, {});
            }
        });
    };

    // When its link fails (the model re-uploaded under a new id, its tone moved or made private),
    // a model with the same content hash is the same file, wherever it is now.
    const auto byContentHash = [this, ref, done, download](const std::string& error) {
        if (ref.contentHash.empty())
        {
            done({}, error);
            return;
        }

        Tone3000ModelsByContentHash(
            ref.contentHash,
            [ref, done, download, error](const std::vector<tone3000::Model>& models, const std::string&) {
                const auto sameTone = std::find_if(models.begin(), models.end(), [&](const tone3000::Model& model) {
                    return !ref.toneId.empty() && model.toneId == ref.toneId && !model.modelUrl.empty();
                });
                const auto any = std::find_if(models.begin(), models.end(),
                                              [](const tone3000::Model& model) { return !model.modelUrl.empty(); });
                const auto match = sameTone != models.end() ? sameTone : any;

                if (match == models.end())
                {
                    done({}, error);
                    return;
                }

                download(match->modelUrl, done);
            });
    };

    if (!ref.modelUrl.empty())
    {
        download(ref.modelUrl, [done, byContentHash](const std::string& bytes, const std::string& error) {
            if (error.empty())
            {
                done(bytes, {});
            }
            else
            {
                byContentHash(error);
            }
        });
        return;
    }

    if (ref.toneId.empty() || ref.modelId.empty())
    {
        byContentHash(Tr("presets.doesNotSayWhereItCameFrom"));
        return;
    }

    // Its URL from its tone's models: download URLs expire, so they are asked for now.
    Tone3000Models(ref.toneId, [ref, done, download, byContentHash](const std::vector<tone3000::Model>& models,
                                                                    const std::string& error) {
        for (const auto& model : models)
        {
            if (model.id == ref.modelId && !model.modelUrl.empty())
            {
                download(model.modelUrl, done);
                return;
            }
        }

        byContentHash(error.empty() ? "no longer on Tone3000" : error);
    });
}

void ToneService::ImportAndWait(nlohmann::json payload, ImportCallback done)
{
    const auto requestId = mCommands.ImportRemoteResource(std::move(payload));
    mPendingImports[requestId] = std::move(done);
}

void ToneService::OnResourcesChanged()
{
    auto& imports = mClient.MutableState().resourceImports;

    for (auto it = mPendingImports.begin(); it != mPendingImports.end();)
    {
        const auto found = imports.find(it->first);

        if (found == imports.end() || found->second.status == ResourceImport::Status::Importing)
        {
            ++it;
            continue;
        }

        auto callback = std::move(it->second);
        const auto result = found->second;
        imports.erase(found);
        it = mPendingImports.erase(it);

        if (callback)
        {
            callback(result.status == ResourceImport::Status::Imported ? result.resourceId : std::string(),
                     result.status == ResourceImport::Status::Failed
                         ? (result.detail.empty() ? Tr("common.theImportFailed") : result.detail)
                         : std::string());
        }
    }
}

// ── A loaded preset's lost models ───────────────────────────────────────────────

namespace
{
std::string JoinNames(const std::vector<std::string>& names)
{
    std::string joined;

    for (const auto& name : names)
    {
        joined += (joined.empty() ? "" : ", ") + name;
    }

    return joined;
}

/// What the check depends on: the preset's model and IR references, and the library's size per
/// type (it grows as an import lands). The ActivePreset topic fires on every parameter change, and
/// this keeps those from walking the library.
std::string MissingSignature(const ClientState& state)
{
    std::string signature;

    for (const auto& [type, list] : state.resources)
    {
        signature += type + "=" + std::to_string(list.size()) + ";";
    }

    signature += "|" + state.activePresetId + "|";
    const auto add = [&signature](const SignalGraph& graph) {
        for (const auto& node : graph.nodes)
        {
            for (const auto& ref : node.resources)
            {
                signature += ref.resourceType + ":" + ref.resourceId + ",";
            }
        }
    };

    add(state.activePreset->graph);

    for (const auto& scene : state.activePreset->scenes)
    {
        add(scene.graph);
    }

    return signature;
}
} // namespace

void ToneService::CheckMissingModels()
{
    const auto& state = mClient.State();

    // Before the library arrives every reference looks missing. While a download runs, its
    // imports land one by one and would each look like a change.
    if (mOfferingMissing || !state.resourcesKnown || !state.activePreset)
    {
        return;
    }

    // A community preview plays from its download, and Preview() says what it could not fetch: the
    // models it lacks were never in the library to go missing from it.
    if (state.activePresetId.starts_with(tones::kPreviewPresetPrefix))
    {
        return;
    }

    auto signature = MissingSignature(state);

    if (signature == mMissingSignature)
    {
        return;
    }

    mMissingSignature = std::move(signature);
    std::vector<tone3000::RemoteRef> fetchable;
    std::vector<std::string> unfetchable;
    const bool tone3000On = IsFeatureEnabled(state, Feature::OnlineTones);

    for (auto& ref : tone3000::MissingPresetRefs(state, *state.activePreset))
    {
        if (!mReportedMissing.insert(ref.type + ":" + ref.id).second)
        {
            continue;
        }

        if (tone3000On && tone3000::CanFetchAgain(ref))
        {
            fetchable.push_back(std::move(ref));
        }
        else
        {
            unfetchable.push_back(ref.name);
        }
    }

    if (!unfetchable.empty() && mHost.toast)
    {
        mHost.toast(unfetchable.size() == 1 ? Tr("common.aModelIsMissing")
                                            : Tr("common.modelsAreMissing", {{"count", unfetchable.size()}}),
                    JoinNames(unfetchable), false);
    }

    if (fetchable.empty())
    {
        return;
    }

    std::vector<std::string> names;

    for (const auto& ref : fetchable)
    {
        names.push_back(ref.name);
    }

    if (!mHost.offerMissingModels)
    {
        if (mHost.toast)
        {
            mHost.toast(names.size() == 1 ? Tr("common.aModelIsMissing")
                                          : Tr("common.modelsAreMissing", {{"count", names.size()}}),
                        JoinNames(names), false);
        }

        return;
    }

    // Asked once: what it names is reported, so the next check skips it whatever the answer.
    mHost.offerMissingModels(Tr("common.missingTone3000Models"), tone3000::MissingModelsQuestion(names),
                             [this, fetchable] { DownloadMissingModels(fetchable); });
}

void ToneService::DownloadMissingModels(std::vector<tone3000::RemoteRef> refs)
{
    mOfferingMissing = true;

    if (Tone3000NeedsKey() && mHost.needTone3000Key)
    {
        mHost.needTone3000Key(
            [this, refs] {
                // Asked again: the key may still be missing (the prompt was closed some other way).
                if (Tone3000NeedsKey())
                {
                    mOfferingMissing = false;

                    if (mHost.toast)
                    {
                        mHost.toast(Tr("common.downloadFailed"), Tr("tones.aTone3000ApiKeyIs"), true);
                    }

                    return;
                }

                DownloadMissingModels(refs);
            },
            [this] { mOfferingMissing = false; });
        return;
    }

    struct Pending
    {
        std::size_t remaining = 0;
        std::vector<std::string> fetched, failed;
    };

    auto pending = std::make_shared<Pending>();
    pending->remaining = refs.size();

    const auto finishOne = [this, pending](const std::string& name, const std::string& error) {
        (error.empty() ? pending->fetched : pending->failed).push_back(name);

        if (--pending->remaining > 0)
        {
            return;
        }

        mOfferingMissing = false;

        // Each import has been stored by now, so the rebuilt slots find them.
        if (!pending->fetched.empty())
        {
            mClient.Send("reloadPresetResources");
        }

        if (mHost.toast)
        {
            if (pending->failed.empty())
            {
                mHost.toast(Tr("common.modelsDownloaded"), JoinNames(pending->fetched), false);
            }
            else
            {
                mHost.toast(Tr("library.someModelsCouldNotBe"), JoinNames(pending->failed), true);
            }
        }
    };

    for (const auto& ref : refs)
    {
        FetchRemoteRef(ref, [this, ref, finishOne](const std::string& bytes, const std::string& error) {
            if (!error.empty())
            {
                finishOne(ref.name, error);
                return;
            }

            std::string file = bytes;

            if (IsZip(bytes))
            {
                const auto entry = UnzipModel(bytes, ref.type);

                if (!entry)
                {
                    finishOne(ref.name, Tr("tone3000.noModelInTheDownload"));
                    return;
                }

                file = entry->second;
            }

            ImportAndWait(tone3000::ImportPayloadForRef(ref, Base64(file)),
                          [finishOne, name = ref.name](const std::string&, const std::string& importError) {
                              finishOne(name, importError);
                          });
        });
    }
}
} // namespace guitarfx::uiclient
