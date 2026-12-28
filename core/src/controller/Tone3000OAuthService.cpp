#include "controller/Tone3000OAuthService.h"

#include "BundledApiKeys.h"
#include "MessageHandlerRegistry.h"
#include "controller/internal/SettingsKeys.h"
#include "i18n/Strings.h"

#include <chrono>
#include <utility>

namespace guitarfx
{
namespace
{
constexpr int kSignInTimeoutSeconds = 300;
constexpr int kMaxConsecutivePollErrors = 5;

std::string ReadStringSetting(const Tone3000OAuthService::Callbacks& cb, const char* key)
{
    if (!cb.readSetting)
    {
        return {};
    }

    const auto val = cb.readSetting(key);

    if (!val || !val->is_string())
    {
        return {};
    }

    auto s = val->get<std::string>();

    while (!s.empty() && (s.front() == ' ' || s.front() == '\t' || s.front() == '\r' || s.front() == '\n'))
    {
        s.erase(s.begin());
    }

    while (!s.empty() && (s.back() == ' ' || s.back() == '\t' || s.back() == '\r' || s.back() == '\n'))
    {
        s.pop_back();
    }

    return s;
}
} // namespace

Tone3000OAuthService::Tone3000OAuthService(Callbacks callbacks, std::shared_ptr<net::HttpTransport> transport)
    : mCallbacks(std::move(callbacks)), mTransport(std::move(transport))
{
}

Tone3000OAuthService::~Tone3000OAuthService()
{
    Shutdown();
}

void Tone3000OAuthService::StopActiveSignIn()
{
    {
        std::lock_guard<std::mutex> lock(mSignInMutex);
        mSignInStop = true;

        if (mSignInCancel)
        {
            mSignInCancel->Cancel();
        }
    }
    mSignInCv.notify_all();

    if (mSignInThread.joinable())
    {
        mSignInThread.join();
    }
}

void Tone3000OAuthService::Shutdown()
{
    if (mAlive)
    {
        mAlive->store(false);
    }

    StopActiveSignIn();

    // Before the member is cleared: a job still running reads it.
    if (mWorkers)
    {
        mWorkers->Stop();
    }

    mWorkers.reset();
    mRefreshInFlight = false;
    mPendingRefreshIds.clear();
}

void Tone3000OAuthService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("startTone3000OAuth", [this](const nlohmann::json& msg) {
        const auto origin = msg.contains("apiOrigin") && msg["apiOrigin"].is_string()
                                ? msg["apiOrigin"].get<std::string>()
                                : std::string{};
        const auto relayBase = msg.contains("relayBase") && msg["relayBase"].is_string()
                                   ? msg["relayBase"].get<std::string>()
                                   : std::string{};
        StartSignIn(origin, relayBase);
    });
    registry.Register("cancelTone3000OAuth", [this](const nlohmann::json&) { CancelSignIn(); });
    registry.Register("disconnectTone3000OAuth", [this](const nlohmann::json&) { Disconnect(); });
    registry.Register("refreshTone3000OAuth", [this](const nlohmann::json& msg) {
        const auto requestId = msg.contains("requestId") && msg["requestId"].is_string()
                                   ? msg["requestId"].get<std::string>()
                                   : std::string{};
        const auto origin = msg.contains("apiOrigin") && msg["apiOrigin"].is_string()
                                ? msg["apiOrigin"].get<std::string>()
                                : std::string{};
        RefreshSession(requestId, origin);
    });
}

void Tone3000OAuthService::EnsureWorkers()
{
    if (!mWorkers)
    {
        mWorkers = std::make_unique<net::HttpWorkers>(mTransport ? mTransport : net::MakePlatformTransport(), 1);
    }
}

std::string Tone3000OAuthService::ResolveClientId() const
{
    const auto settingClientId = ReadStringSetting(mCallbacks, controller_detail::kTone3000OAuthClientIdSettingKey);

    if (!settingClientId.empty())
    {
        return settingClientId;
    }

    return std::string(controller_detail::kBundledTone3000PublishableKey);
}

std::string Tone3000OAuthService::ResolveApiOrigin(const std::string& overrideOrigin) const
{
    if (!overrideOrigin.empty())
    {
        return overrideOrigin;
    }

    return std::string(net::kTone3000DefaultOrigin);
}

std::string Tone3000OAuthService::ResolveRelayBase(const std::string& overrideBase) const
{
    if (!overrideBase.empty())
    {
        return overrideBase;
    }

    return std::string(net::kSoundshedTone3000OAuthRelayBase);
}

void Tone3000OAuthService::SendStatus(const std::string& status, const nlohmann::json& extra)
{
    if (!mCallbacks.sendToUI)
    {
        return;
    }

    nlohmann::json msg = extra.is_object() ? extra : nlohmann::json::object();
    msg["type"] = "tone3000OAuthStatus";
    msg["status"] = status;
    mCallbacks.sendToUI(msg.dump());
}

void Tone3000OAuthService::SendRefreshResult(const std::vector<std::string>& requestIds, bool ok, bool invalidGrant,
                                             const net::Tone3000OAuthTokens& tokens, const std::string& error)
{
    if (!mCallbacks.sendToUI)
    {
        return;
    }

    const auto sendOne = [&](const std::string& id) {
        nlohmann::json msg = {
            {"type", "tone3000OAuthRefreshed"},
            {"ok", ok},
            {"invalidGrant", invalidGrant},
        };

        if (!id.empty())
        {
            msg["requestId"] = id;
        }

        if (ok)
        {
            msg["accessToken"] = tokens.accessToken;
            msg["expiresAt"] = tokens.expiresAtMs;
        }
        else if (!error.empty())
        {
            msg["error"] = error;
        }

        mCallbacks.sendToUI(msg.dump());
    };

    if (requestIds.empty())
    {
        sendOne({});
    }
    else
    {
        for (const auto& id : requestIds)
        {
            sendOne(id);
        }
    }
}

void Tone3000OAuthService::StartSignIn(const std::string& apiOriginOverride, const std::string& relayBaseOverride)
{
    const std::string clientId = ResolveClientId();

    if (clientId.empty())
    {
        SendStatus("error", {{"error", Tr("engine.tone3000SignInIsNot")}});
        return;
    }

    StopActiveSignIn();

    const std::string apiOrigin = ResolveApiOrigin(apiOriginOverride);
    const std::string relayBase = ResolveRelayBase(relayBaseOverride);
    auto alive = mAlive;
    auto cancel = std::make_shared<net::CancelToken>();
    auto transport = mTransport ? mTransport : net::MakePlatformTransport();

    {
        std::lock_guard<std::mutex> lock(mSignInMutex);
        mSignInStop = false;
        mSignInCancel = cancel;
    }

    mSignInThread = std::thread([this, alive, cancel, transport, clientId, apiOrigin, relayBase]() {
        const auto postStatus = [&](const std::string& status, nlohmann::json extra = nlohmann::json::object(),
                                    std::string logLine = {}) {
            if (!alive->load() || !mCallbacks.postToMainThread)
            {
                return;
            }

            mCallbacks.postToMainThread(
                [this, alive, status, extra = std::move(extra), logLine = std::move(logLine)]() {
                    if (!alive->load())
                    {
                        return;
                    }

                    if (!logLine.empty() && mCallbacks.log)
                    {
                        mCallbacks.log(logLine);
                    }

                    SendStatus(status, extra);
                });
        };

        const auto isStopped = [&]() {
            if (!alive->load() || cancel->IsCancelled())
            {
                return true;
            }

            std::lock_guard<std::mutex> lock(mSignInMutex);
            return mSignInStop;
        };

        const auto session = net::StartTone3000OAuthRelaySession(*transport, *cancel, relayBase);

        if (isStopped())
        {
            return;
        }

        if (!session.ok)
        {
            postStatus("error", {{"error", session.error}}, "Tone3000 OAuth relay start failed: " + session.error);
            return;
        }

        auto pkce = net::GenerateTone3000Pkce();
        pkce.state = session.state;
        const std::string authorizeUrl = net::BuildTone3000AuthorizeUrl(apiOrigin, clientId, session.redirectUri, pkce);

        postStatus("pending", {{"authorizeUrl", authorizeUrl}}, "Tone3000 OAuth sign-in started (Soundshed relay)");

        const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(kSignInTimeoutSeconds);
        const auto pollInterval = std::chrono::milliseconds(session.pollIntervalMs);
        int consecutiveErrors = 0;
        net::Tone3000OAuthCallback cb;
        bool gotCallback = false;

        while (!isStopped())
        {
            if (std::chrono::steady_clock::now() >= deadline)
            {
                postStatus("error", {{"error", Tr("engine.tone3000SignInTimedOut")}});
                return;
            }

            {
                std::unique_lock<std::mutex> lock(mSignInMutex);
                mSignInCv.wait_for(lock, pollInterval, [&]() { return mSignInStop || cancel->IsCancelled(); });
            }

            if (isStopped())
            {
                return;
            }

            const auto polled =
                net::PollTone3000OAuthRelaySession(*transport, *cancel, relayBase, session.state, session.pollToken);

            if (isStopped())
            {
                return;
            }

            if (polled.status == net::Tone3000OAuthPollResult::Status::Pending)
            {
                consecutiveErrors = 0;
                continue;
            }

            if (polled.status == net::Tone3000OAuthPollResult::Status::Expired)
            {
                postStatus("error", {{"error", Tr("engine.tone3000SignInTimedOut")}});
                return;
            }

            if (polled.status == net::Tone3000OAuthPollResult::Status::Error)
            {
                if (++consecutiveErrors >= kMaxConsecutivePollErrors)
                {
                    postStatus("error", {{"error", polled.error}}, "Tone3000 OAuth poll failed: " + polled.error);
                    return;
                }

                continue;
            }

            cb = polled.callback;
            gotCallback = true;
            break;
        }

        if (!gotCallback || isStopped())
        {
            return;
        }

        if (!cb.error.empty())
        {
            const std::string msg = cb.errorDescription.empty() ? cb.error : cb.errorDescription;
            postStatus("error", {{"error", msg}});
            return;
        }

        if (cb.canceled && cb.code.empty())
        {
            postStatus("canceled");
            return;
        }

        if (cb.state != pkce.state || cb.code.empty())
        {
            postStatus("error", {{"error", Tr("engine.tone3000SignInResponseFailed")}});
            return;
        }

        const auto exchanged = net::ExchangeTone3000AuthCode(*transport, *cancel, apiOrigin, clientId, cb.code,
                                                             pkce.codeVerifier, session.redirectUri);

        if (isStopped())
        {
            return;
        }

        std::string username;

        if (exchanged.ok)
        {
            username = net::FetchTone3000Username(*transport, *cancel, apiOrigin, exchanged.tokens.accessToken);
        }

        if (isStopped() || !mCallbacks.postToMainThread)
        {
            return;
        }

        mCallbacks.postToMainThread([this, alive, exchanged, username = std::move(username)]() {
            if (!alive->load())
            {
                return;
            }

            if (!exchanged.ok)
            {
                if (mCallbacks.log)
                {
                    mCallbacks.log("Tone3000 OAuth token exchange failed: " + exchanged.error);
                }

                SendStatus("error", {{"error", exchanged.error}});
                return;
            }

            if (mCallbacks.persistSession)
            {
                mCallbacks.persistSession(exchanged.tokens, username);
            }

            if (mCallbacks.log)
            {
                mCallbacks.log("Tone3000 OAuth connected" +
                               (username.empty() ? std::string{} : " (@" + username + ")"));
            }

            SendStatus("connected", {{"username", username}});
        });
    });
}

void Tone3000OAuthService::CancelSignIn()
{
    StopActiveSignIn();
    SendStatus("canceled");
}

void Tone3000OAuthService::Disconnect()
{
    StopActiveSignIn();

    if (mCallbacks.clearSession)
    {
        mCallbacks.clearSession();
    }

    if (mCallbacks.log)
    {
        mCallbacks.log("Tone3000 OAuth disconnected");
    }

    SendStatus("disconnected");
}

void Tone3000OAuthService::RefreshSession(const std::string& requestId, const std::string& apiOriginOverride)
{
    mPendingRefreshIds.push_back(requestId);

    if (mRefreshInFlight)
    {
        return;
    }

    const std::string clientId = ResolveClientId();
    const std::string refreshToken =
        ReadStringSetting(mCallbacks, controller_detail::kTone3000OAuthRefreshTokenSettingKey);

    if (clientId.empty() || refreshToken.empty())
    {
        auto ids = std::exchange(mPendingRefreshIds, {});
        SendRefreshResult(ids, false, true, {}, "Tone3000 session is not signed in.");
        return;
    }

    mRefreshInFlight = true;
    const std::string apiOrigin = ResolveApiOrigin(apiOriginOverride);
    const std::string existingUsername =
        ReadStringSetting(mCallbacks, controller_detail::kTone3000OAuthUsernameSettingKey);
    auto alive = mAlive;

    EnsureWorkers();
    mWorkers->Run([this, alive, clientId, refreshToken, apiOrigin, existingUsername]() {
        if (!alive->load())
        {
            return;
        }

        net::CancelToken cancel;
        auto transport = mTransport ? mTransport : net::MakePlatformTransport();
        auto refreshed = net::RefreshTone3000Tokens(*transport, cancel, apiOrigin, clientId, refreshToken);

        // If the server did not rotate refresh_token, keep the existing one.
        if (refreshed.ok && refreshed.tokens.refreshToken.empty())
        {
            refreshed.tokens.refreshToken = refreshToken;
        }

        std::string username = existingUsername;

        if (refreshed.ok && username.empty())
        {
            username = net::FetchTone3000Username(*transport, cancel, apiOrigin, refreshed.tokens.accessToken);
        }

        if (!alive->load() || !mCallbacks.postToMainThread)
        {
            return;
        }

        mCallbacks.postToMainThread([this, alive, refreshed, username = std::move(username)]() {
            if (!alive->load())
            {
                return;
            }

            mRefreshInFlight = false;
            auto ids = std::exchange(mPendingRefreshIds, {});

            if (refreshed.ok)
            {
                if (mCallbacks.persistSession)
                {
                    mCallbacks.persistSession(refreshed.tokens, username);
                }

                SendRefreshResult(ids, true, false, refreshed.tokens, {});
                return;
            }

            if (refreshed.invalidGrant)
            {
                if (mCallbacks.clearSession)
                {
                    mCallbacks.clearSession();
                }

                if (mCallbacks.log)
                {
                    mCallbacks.log("Tone3000 OAuth session expired: " + refreshed.error);
                }

                SendStatus("expired", {{"error", Tr("engine.tone3000SessionExpiredSignIn")}});
            }

            SendRefreshResult(ids, false, refreshed.invalidGrant, {}, refreshed.error);
        });
    });
}
} // namespace guitarfx
