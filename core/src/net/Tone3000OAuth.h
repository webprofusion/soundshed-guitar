#pragma once

/**
 * Tone3000OAuth.h — Tone3000 OAuth 2.0 + PKCE (S256) helpers and ephemeral loopback callback
 * listener, shared by both PluginController (Web UI) and SoundshedUiClient (Nano Q).
 *
 * Tone3000 retired POST /api/v1/auth/session and moved user sign-in to OAuth 2.0 + PKCE:
 *   - GET  https://www.tone3000.com/api/v1/oauth/authorize
 *   - POST https://www.tone3000.com/api/v1/oauth/token  (authorization_code & refresh_token)
 *   - GET  https://www.tone3000.com/api/v1/users/me
 *
 * Loopback redirect URIs (http://127.0.0.1:<port>/callback) are accepted by Tone3000 without
 * registering redirect URIs on the publishable key (RFC 8252 §7.3).
 */

#include "net/Http.h"

#include <atomic>
#include <cstdint>
#include <functional>
#include <memory>
#include <span>
#include <string>
#include <string_view>

namespace guitarfx::net
{
inline constexpr const char* kTone3000DefaultOrigin = "https://www.tone3000.com";

struct Tone3000Pkce
{
    std::string codeVerifier;  // 43-char base64url (32 random bytes)
    std::string codeChallenge; // base64url(SHA-256(codeVerifier))
    std::string state;         // 22-char base64url (16 random bytes)
};

struct Tone3000OAuthCallback
{
    std::string code;
    std::string state;
    std::string error;
    std::string errorDescription;
    bool canceled = false;
    bool timedOut = false;
};

struct Tone3000OAuthTokens
{
    std::string accessToken;
    std::string refreshToken;
    std::int64_t expiresAtMs = 0; // Unix epoch milliseconds
};

struct Tone3000TokenResult
{
    bool ok = false;
    bool invalidGrant = false; // true on 400 invalid_grant or 401 — caller must clear stored tokens
    int status = 0;
    Tone3000OAuthTokens tokens;
    std::string error;
};

/// Base64url encoding without padding (RFC 7636 Appendix A).
[[nodiscard]] std::string Base64UrlEncode(std::span<const std::uint8_t> bytes);

/// Percent-encoding suitable for application/x-www-form-urlencoded and query parameters.
[[nodiscard]] std::string UrlEncode(std::string_view value);

/// Percent-decoding for query parameter keys and values (`+` decodes as space).
[[nodiscard]] std::string UrlDecode(std::string_view value);

/// Generates a fresh PKCE S256 verifier/challenge pair and CSRF state token.
[[nodiscard]] Tone3000Pkce GenerateTone3000Pkce();

/// Computes the S256 code_challenge for a given code_verifier (exposed for deterministic tests).
[[nodiscard]] std::string ComputePkceS256Challenge(std::string_view codeVerifier);

/// Builds the full /api/v1/oauth/authorize URL with PKCE S256 and state parameters.
[[nodiscard]] std::string BuildTone3000AuthorizeUrl(std::string_view apiOrigin, std::string_view clientId,
                                                    std::string_view redirectUri, const Tone3000Pkce& pkce);

/// Parses a callback URL or query string into its OAuth fields.
[[nodiscard]] Tone3000OAuthCallback ParseTone3000OAuthCallback(std::string_view queryOrUrl);

/// Builds the form-encoded POST body for grant_type=authorization_code.
[[nodiscard]] std::string BuildTone3000TokenExchangeBody(std::string_view clientId, std::string_view code,
                                                         std::string_view codeVerifier,
                                                         std::string_view redirectUri);

/// Builds the form-encoded POST body for grant_type=refresh_token.
[[nodiscard]] std::string BuildTone3000TokenRefreshBody(std::string_view clientId, std::string_view refreshToken);

/// Parses a /api/v1/oauth/token HTTP response into tokens or a structured error.
[[nodiscard]] Tone3000TokenResult ParseTone3000TokenResponse(int status, const std::string& body,
                                                             const std::string& transportError,
                                                             std::int64_t nowEpochMs);

/// Exchanges an authorization code for access + refresh tokens (blocking; run on worker thread).
[[nodiscard]] Tone3000TokenResult ExchangeTone3000AuthCode(HttpTransport& transport, CancelToken& cancel,
                                                           std::string_view apiOrigin, std::string_view clientId,
                                                           std::string_view code, std::string_view codeVerifier,
                                                           std::string_view redirectUri);

/// Refreshes an expired or near-expiry OAuth session (blocking; run on worker thread).
[[nodiscard]] Tone3000TokenResult RefreshTone3000Tokens(HttpTransport& transport, CancelToken& cancel,
                                                        std::string_view apiOrigin, std::string_view clientId,
                                                        std::string_view refreshToken);

/// Fetches the signed-in user's display username from GET /api/v1/users/me (empty on failure).
[[nodiscard]] std::string FetchTone3000Username(HttpTransport& transport, CancelToken& cancel,
                                                std::string_view apiOrigin, std::string_view accessToken);

/// Ephemeral HTTP listener bound to 127.0.0.1:0 for receiving one OAuth redirect callback.
class Tone3000LoopbackServer
{
  public:
    Tone3000LoopbackServer();
    ~Tone3000LoopbackServer();

    Tone3000LoopbackServer(const Tone3000LoopbackServer&) = delete;
    Tone3000LoopbackServer& operator=(const Tone3000LoopbackServer&) = delete;

    /// Binds 127.0.0.1 on an OS-assigned port and starts a background accept thread.
    /// `onCallback` fires at most once (on the accept thread) when `/callback` arrives or times out.
    bool Start(std::function<void(const Tone3000OAuthCallback&)> onCallback, int timeoutSeconds = 300);

    /// Stops waiting, closes the socket, and joins the accept thread. Safe to call repeatedly.
    void Stop();

    [[nodiscard]] bool IsRunning() const noexcept;
    [[nodiscard]] std::uint16_t Port() const noexcept;
    [[nodiscard]] std::string RedirectUri() const;

  private:
    struct Impl;
    std::unique_ptr<Impl> mImpl;
};
} // namespace guitarfx::net
