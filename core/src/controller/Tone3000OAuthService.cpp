#include "controller/Tone3000OAuthService.h"

#include "BundledApiKeys.h"
#include "MessageHandlerRegistry.h"
#include "controller/internal/SettingsKeys.h"

#include <utility>

namespace guitarfx
{
namespace
{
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
    : mCallbacks(std::move(callbacks)), mTransport(std::move(transport)),
      mLoopback(std::make_unique<net::Tone3000LoopbackServer>())
{
}

Tone3000OAuthService::~Tone3000OAuthService()
{
    Shutdown();
}

void Tone3000OAuthService::Shutdown()
{
    if (mAlive)
    {
        mAlive->store(false);
    }
    if (mLoopback)
    {
        mLoopback->Stop();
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
        StartSignIn(origin);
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

void Tone3000OAuthService::StartSignIn(const std::string& apiOriginOverride)
{
    const std::string clientId = ResolveClientId();
    if (clientId.empty())
    {
        SendStatus("error", {{"error", "Tone3000 sign-in is not configured in this build (missing publishable key)."}});
        return;
    }

    const std::string apiOrigin = ResolveApiOrigin(apiOriginOverride);
    const auto pkce = net::GenerateTone3000Pkce();
    auto alive = mAlive;

    // Bind first so we have the OS-assigned loopback port for redirect_uri.
    const bool started = mLoopback->Start(
        [this, alive, expectedState = pkce.state, codeVerifier = pkce.codeVerifier, clientId,
         apiOrigin](const net::Tone3000OAuthCallback& cb) {
            if (!alive->load())
            {
                return;
            }
            const std::string redirectUri = mLoopback ? mLoopback->RedirectUri() : std::string{};
            HandleLoopbackCallback(cb, expectedState, codeVerifier, redirectUri, clientId, apiOrigin);
        },
        300);

    if (!started)
    {
        SendStatus("error", {{"error", "Could not open local sign-in listener on 127.0.0.1."}});
        return;
    }

    const std::string redirectUri = mLoopback->RedirectUri();
    const std::string authorizeUrl = net::BuildTone3000AuthorizeUrl(apiOrigin, clientId, redirectUri, pkce);

    if (mCallbacks.log)
    {
        mCallbacks.log("Tone3000 OAuth sign-in started (loopback port " + std::to_string(mLoopback->Port()) + ")");
    }

    SendStatus("pending", {{"authorizeUrl", authorizeUrl}});
}

void Tone3000OAuthService::HandleLoopbackCallback(const net::Tone3000OAuthCallback& cb, std::string expectedState,
                                                  std::string codeVerifier, std::string redirectUri,
                                                  std::string clientId, std::string apiOrigin)
{
    auto alive = mAlive;
    auto post = mCallbacks.postToMainThread;
    if (!post)
    {
        return;
    }

    if (cb.timedOut)
    {
        post([this, alive]() {
            if (!alive->load()) return;
            SendStatus("error", {{"error", "Tone3000 sign-in timed out."}});
        });
        return;
    }

    if (!cb.error.empty())
    {
        const std::string msg = cb.errorDescription.empty() ? cb.error : cb.errorDescription;
        post([this, alive, msg]() {
            if (!alive->load()) return;
            SendStatus("error", {{"error", msg}});
        });
        return;
    }

    if (cb.canceled && cb.code.empty())
    {
        post([this, alive]() {
            if (!alive->load()) return;
            SendStatus("canceled");
        });
        return;
    }

    if (cb.state != expectedState || cb.code.empty())
    {
        post([this, alive]() {
            if (!alive->load()) return;
            SendStatus("error", {{"error", "Tone3000 sign-in response failed state verification."}});
        });
        return;
    }

    post([this, alive, code = cb.code, codeVerifier = std::move(codeVerifier), redirectUri = std::move(redirectUri),
          clientId = std::move(clientId), apiOrigin = std::move(apiOrigin)]() mutable {
        if (!alive->load())
        {
            return;
        }
        EnsureWorkers();
        mWorkers->Run([this, alive, code = std::move(code), codeVerifier = std::move(codeVerifier),
                       redirectUri = std::move(redirectUri), clientId = std::move(clientId),
                       apiOrigin = std::move(apiOrigin)]() {
            if (!alive->load())
            {
                return;
            }
            net::CancelToken cancel;
            auto transport = mTransport ? mTransport : net::MakePlatformTransport();
            const auto exchanged =
                net::ExchangeTone3000AuthCode(*transport, cancel, apiOrigin, clientId, code, codeVerifier, redirectUri);

            std::string username;
            if (exchanged.ok)
            {
                username = net::FetchTone3000Username(*transport, cancel, apiOrigin, exchanged.tokens.accessToken);
            }

            if (!alive->load() || !mCallbacks.postToMainThread)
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
                    mCallbacks.log("Tone3000 OAuth connected" + (username.empty() ? std::string{} : " (@" + username + ")"));
                }
                SendStatus("connected", {{"username", username}});
            });
        });
    });
}

void Tone3000OAuthService::CancelSignIn()
{
    if (mLoopback)
    {
        mLoopback->Stop();
    }
    SendStatus("canceled");
}

void Tone3000OAuthService::Disconnect()
{
    if (mLoopback)
    {
        mLoopback->Stop();
    }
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
                SendStatus("expired", {{"error", "Tone3000 session expired. Sign in again to access Favorites."}});
            }

            SendRefreshResult(ids, false, refreshed.invalidGrant, {}, refreshed.error);
        });
    });
}
} // namespace guitarfx
