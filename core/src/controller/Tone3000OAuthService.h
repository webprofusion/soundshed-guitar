#pragma once

/**
 * Tone3000OAuthService.h — Controller-side Tone3000 OAuth 2.0 + PKCE manager.
 *
 * Drives the ephemeral loopback listener, system-browser authorize URL generation, authorization
 * code exchange, username lookup, and single-flight token refresh for both the Web UI and Nano Q
 * (via engine messages). Storing and refreshing tokens here keeps every open plugin instance and
 * UI in sync through the shared app-settings store.
 */

#include "net/Http.h"
#include "net/Tone3000OAuth.h"

#include <nlohmann/json.hpp>

#include <atomic>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <vector>

namespace guitarfx
{
class MessageHandlerRegistry;

class Tone3000OAuthService
{
  public:
    struct Callbacks
    {
        std::function<void(std::function<void()>)> postToMainThread;
        std::function<void(const std::string&)> sendToUI;
        std::function<void(const std::string&)> log;
        std::function<std::optional<nlohmann::json>(const std::string& key)> readSetting;
        std::function<void(const net::Tone3000OAuthTokens& tokens, const std::string& username)> persistSession;
        std::function<void()> clearSession;
    };

    explicit Tone3000OAuthService(Callbacks callbacks,
                                  std::shared_ptr<net::HttpTransport> transport = net::MakePlatformTransport());
    ~Tone3000OAuthService();

    Tone3000OAuthService(const Tone3000OAuthService&) = delete;
    Tone3000OAuthService& operator=(const Tone3000OAuthService&) = delete;

    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

    /// Stops any active loopback server and cancels in-flight HTTP requests. Must be called before
    /// the controller tears down its store/callbacks.
    void Shutdown();

    void StartSignIn(const std::string& apiOriginOverride = {});
    void CancelSignIn();
    void Disconnect();
    void RefreshSession(const std::string& requestId = {}, const std::string& apiOriginOverride = {});

  private:
    void EnsureWorkers();
    [[nodiscard]] std::string ResolveClientId() const;
    [[nodiscard]] std::string ResolveApiOrigin(const std::string& overrideOrigin) const;
    void SendStatus(const std::string& status, const nlohmann::json& extra = nlohmann::json::object());
    void SendRefreshResult(const std::vector<std::string>& requestIds, bool ok, bool invalidGrant,
                           const net::Tone3000OAuthTokens& tokens, const std::string& error);
    void HandleLoopbackCallback(const net::Tone3000OAuthCallback& cb, std::string expectedState,
                                std::string codeVerifier, std::string redirectUri, std::string clientId,
                                std::string apiOrigin);

    Callbacks mCallbacks;
    std::shared_ptr<net::HttpTransport> mTransport;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);

    std::unique_ptr<net::Tone3000LoopbackServer> mLoopback;
    std::unique_ptr<net::HttpWorkers> mWorkers;

    bool mRefreshInFlight = false;
    std::vector<std::string> mPendingRefreshIds;
};
} // namespace guitarfx
