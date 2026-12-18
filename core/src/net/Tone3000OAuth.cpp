#include "net/Tone3000OAuth.h"

#include "util/Base64.h"
#include "util/Sha256.h"
#include "i18n/Strings.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <array>
#include <cctype>
#include <chrono>
#include <random>
#include <vector>

#ifdef _WIN32
    #ifndef WIN32_LEAN_AND_MEAN
        #define WIN32_LEAN_AND_MEAN
    #endif
    #include <windows.h>
    #include <bcrypt.h>
#elif defined(__APPLE__)
    #include <stdlib.h>
#else
    #include <fstream>
#endif

namespace guitarfx::net
{
namespace
{
std::int64_t CurrentEpochMs()
{
    return std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
        .count();
}

void FillSecureRandom(std::span<std::uint8_t> out)
{
    if (out.empty())
    {
        return;
    }

#ifdef _WIN32

    if (BCryptGenRandom(nullptr, out.data(), static_cast<ULONG>(out.size()), BCRYPT_USE_SYSTEM_PREFERRED_RNG) == 0)
    {
        return;
    }

#elif defined(__APPLE__)
    arc4random_buf(out.data(), out.size());
    return;
#else
    std::ifstream urandom("/dev/urandom", std::ios::binary);

    if (urandom.read(reinterpret_cast<char*>(out.data()), static_cast<std::streamsize>(out.size())))
    {
        return;
    }

#endif

    std::random_device rd;

    for (auto& byte : out)
    {
        byte = static_cast<std::uint8_t>(rd() & 0xffu);
    }
}

std::string TrimTrailingSlash(std::string_view origin, std::string_view fallback = kTone3000DefaultOrigin)
{
    while (!origin.empty() && origin.back() == '/')
    {
        origin.remove_suffix(1);
    }

    return origin.empty() ? std::string(fallback) : std::string(origin);
}

int HexValue(char ch)
{
    if (ch >= '0' && ch <= '9')
    {
        return ch - '0';
    }

    if (ch >= 'a' && ch <= 'f')
    {
        return ch - 'a' + 10;
    }

    if (ch >= 'A' && ch <= 'F')
    {
        return ch - 'A' + 10;
    }

    return -1;
}

std::string ExtractApiErrorMessage(const std::string& body, const std::string& fallback)
{
    const auto payload = nlohmann::json::parse(body, nullptr, false);

    if (payload.is_object())
    {
        if (payload.contains("error") && payload["error"].is_object())
        {
            const auto& errObj = payload["error"];

            if (errObj.contains("message") && errObj["message"].is_string() &&
                !errObj["message"].get<std::string>().empty())
            {
                return errObj["message"].get<std::string>();
            }
        }

        if (payload.contains("error") && payload["error"].is_string() && !payload["error"].get<std::string>().empty())
        {
            return payload["error"].get<std::string>();
        }
    }

    return fallback;
}
} // namespace

std::string Base64UrlEncode(std::span<const std::uint8_t> bytes)
{
    std::vector<std::uint8_t> vec(bytes.begin(), bytes.end());
    std::string encoded = util::EncodeBase64(vec);

    for (char& ch : encoded)
    {
        if (ch == '+')
        {
            ch = '-';
        }
        else if (ch == '/')
        {
            ch = '_';
        }
    }

    while (!encoded.empty() && encoded.back() == '=')
    {
        encoded.pop_back();
    }

    return encoded;
}

std::string UrlEncode(std::string_view value)
{
    static constexpr char kHex[] = "0123456789ABCDEF";
    std::string out;
    out.reserve(value.size() * 3 / 2);

    for (const unsigned char ch : value)
    {
        if ((ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z') || (ch >= '0' && ch <= '9') || ch == '-' ||
            ch == '_' || ch == '.' || ch == '~')
        {
            out.push_back(static_cast<char>(ch));
        }
        else
        {
            out.push_back('%');
            out.push_back(kHex[(ch >> 4) & 0xf]);
            out.push_back(kHex[ch & 0xf]);
        }
    }

    return out;
}

std::string UrlDecode(std::string_view value)
{
    std::string out;
    out.reserve(value.size());

    for (std::size_t i = 0; i < value.size(); ++i)
    {
        if (value[i] == '+')
        {
            out.push_back(' ');
        }
        else if (value[i] == '%' && i + 2 < value.size())
        {
            const int hi = HexValue(value[i + 1]);
            const int lo = HexValue(value[i + 2]);

            if (hi >= 0 && lo >= 0)
            {
                out.push_back(static_cast<char>((hi << 4) | lo));
                i += 2;
                continue;
            }

            out.push_back(value[i]);
        }
        else
        {
            out.push_back(value[i]);
        }
    }

    return out;
}

std::string ComputePkceS256Challenge(std::string_view codeVerifier)
{
    const auto* data = reinterpret_cast<const std::uint8_t*>(codeVerifier.data());
    const auto digest = util::Sha256Digest(std::span<const std::uint8_t>(data, codeVerifier.size()));
    return Base64UrlEncode(digest);
}

Tone3000Pkce GenerateTone3000Pkce()
{
    std::array<std::uint8_t, 32> verifierBytes{};
    std::array<std::uint8_t, 16> stateBytes{};
    FillSecureRandom(verifierBytes);
    FillSecureRandom(stateBytes);

    Tone3000Pkce pkce;
    pkce.codeVerifier = Base64UrlEncode(verifierBytes);
    pkce.codeChallenge = ComputePkceS256Challenge(pkce.codeVerifier);
    pkce.state = Base64UrlEncode(stateBytes);
    return pkce;
}

std::string BuildTone3000AuthorizeUrl(std::string_view apiOrigin, std::string_view clientId,
                                      std::string_view redirectUri, const Tone3000Pkce& pkce)
{
    return TrimTrailingSlash(apiOrigin) +
           "/api/v1/oauth/authorize"
           "?client_id=" +
           UrlEncode(clientId) + "&redirect_uri=" + UrlEncode(redirectUri) +
           "&response_type=code"
           "&code_challenge=" +
           UrlEncode(pkce.codeChallenge) +
           "&code_challenge_method=S256"
           "&state=" +
           UrlEncode(pkce.state);
}

Tone3000OAuthCallback ParseTone3000OAuthCallback(std::string_view queryOrUrl)
{
    Tone3000OAuthCallback cb;

    const auto qPos = queryOrUrl.find('?');
    std::string_view query = (qPos != std::string_view::npos) ? queryOrUrl.substr(qPos + 1) : queryOrUrl;
    const auto hashPos = query.find('#');

    if (hashPos != std::string_view::npos)
    {
        query = query.substr(0, hashPos);
    }

    std::size_t pos = 0;

    while (pos < query.size())
    {
        const auto amp = query.find('&', pos);
        const auto pair = (amp == std::string_view::npos) ? query.substr(pos) : query.substr(pos, amp - pos);
        const auto eq = pair.find('=');

        if (eq != std::string_view::npos)
        {
            const std::string key = UrlDecode(pair.substr(0, eq));
            const std::string val = UrlDecode(pair.substr(eq + 1));

            if (key == "code")
            {
                cb.code = val;
            }
            else if (key == "state")
            {
                cb.state = val;
            }
            else if (key == "error")
            {
                cb.error = val;
            }
            else if (key == "error_description")
            {
                cb.errorDescription = val;
            }
            else if (key == "canceled")
            {
                cb.canceled = (val == "true" || val == "1");
            }
        }

        if (amp == std::string_view::npos)
        {
            break;
        }

        pos = amp + 1;
    }

    return cb;
}

std::string BuildTone3000TokenExchangeBody(std::string_view clientId, std::string_view code,
                                           std::string_view codeVerifier, std::string_view redirectUri)
{
    return "grant_type=authorization_code"
           "&client_id=" +
           UrlEncode(clientId) + "&code=" + UrlEncode(code) + "&code_verifier=" + UrlEncode(codeVerifier) +
           "&redirect_uri=" + UrlEncode(redirectUri);
}

std::string BuildTone3000TokenRefreshBody(std::string_view clientId, std::string_view refreshToken)
{
    return "grant_type=refresh_token"
           "&client_id=" +
           UrlEncode(clientId) + "&refresh_token=" + UrlEncode(refreshToken);
}

Tone3000TokenResult ParseTone3000TokenResponse(int status, const std::string& body, const std::string& transportError,
                                               std::int64_t nowEpochMs)
{
    Tone3000TokenResult result;
    result.status = status;

    if (status == 0)
    {
        result.error = transportError.empty() ? Tr("tones.couldNotReachTone3000") : transportError;
        return result;
    }

    const auto payload = nlohmann::json::parse(body, nullptr, false);

    if (status >= 200 && status < 300 && payload.is_object())
    {
        const std::string accessToken = payload.value("access_token", std::string{});
        const std::string refreshToken = payload.value("refresh_token", std::string{});
        double expiresInSec = 3600.0;

        if (payload.contains("expires_in") && payload["expires_in"].is_number())
        {
            expiresInSec = payload["expires_in"].get<double>();
        }

        if (accessToken.empty() || expiresInSec <= 0.0)
        {
            result.error = Tr("engine.tone3000ReturnedAnIncompleteOauth");
            return result;
        }

        result.ok = true;
        result.tokens.accessToken = accessToken;
        result.tokens.refreshToken = refreshToken;
        result.tokens.expiresAtMs = nowEpochMs + static_cast<std::int64_t>(expiresInSec * 1000.0);
        return result;
    }

    std::string errCode;
    std::string errDesc;

    if (payload.is_object())
    {
        if (payload.contains("error") && payload["error"].is_string())
        {
            errCode = payload["error"].get<std::string>();
        }

        if (payload.contains("error_description") && payload["error_description"].is_string())
        {
            errDesc = payload["error_description"].get<std::string>();
        }
    }

    result.invalidGrant = (status == 401) || (status == 400 && errCode == "invalid_grant");

    if (!errDesc.empty())
    {
        result.error = errDesc;
    }
    else if (!errCode.empty())
    {
        result.error = errCode;
    }
    else
    {
        result.error = Tr("engine.tone3000OauthRequestFailedHttp", {{"status", status}});
    }

    return result;
}

Tone3000TokenResult ExchangeTone3000AuthCode(HttpTransport& transport, CancelToken& cancel, std::string_view apiOrigin,
                                             std::string_view clientId, std::string_view code,
                                             std::string_view codeVerifier, std::string_view redirectUri)
{
    HttpRequest req;
    req.method = "POST";
    req.url = TrimTrailingSlash(apiOrigin) + "/api/v1/oauth/token";
    req.headers = {{"Content-Type", "application/x-www-form-urlencoded"}, {"Accept", "application/json"}};
    req.body = BuildTone3000TokenExchangeBody(clientId, code, codeVerifier, redirectUri);
    req.timeoutMs = 20000;

    const auto resp = transport.Perform(req, cancel);
    return ParseTone3000TokenResponse(resp.status, resp.body, resp.error, CurrentEpochMs());
}

Tone3000TokenResult RefreshTone3000Tokens(HttpTransport& transport, CancelToken& cancel, std::string_view apiOrigin,
                                          std::string_view clientId, std::string_view refreshToken)
{
    HttpRequest req;
    req.method = "POST";
    req.url = TrimTrailingSlash(apiOrigin) + "/api/v1/oauth/token";
    req.headers = {{"Content-Type", "application/x-www-form-urlencoded"}, {"Accept", "application/json"}};
    req.body = BuildTone3000TokenRefreshBody(clientId, refreshToken);
    req.timeoutMs = 20000;

    const auto resp = transport.Perform(req, cancel);
    return ParseTone3000TokenResponse(resp.status, resp.body, resp.error, CurrentEpochMs());
}

std::string FetchTone3000Username(HttpTransport& transport, CancelToken& cancel, std::string_view apiOrigin,
                                  std::string_view accessToken)
{
    if (accessToken.empty())
    {
        return {};
    }

    HttpRequest req;
    req.method = "GET";
    req.url = TrimTrailingSlash(apiOrigin) + "/api/v1/users/me";
    req.headers = {{"Authorization", "Bearer " + std::string(accessToken)}, {"Accept", "application/json"}};
    req.timeoutMs = 15000;

    const auto resp = transport.Perform(req, cancel);

    if (resp.status < 200 || resp.status >= 300)
    {
        return {};
    }

    const auto payload = nlohmann::json::parse(resp.body, nullptr, false);

    if (!payload.is_object())
    {
        return {};
    }

    const nlohmann::json& user = (payload.contains("data") && payload["data"].is_object()) ? payload["data"] : payload;

    for (const char* field : {"username", "display_name", "name"})
    {
        if (user.contains(field) && user[field].is_string())
        {
            const auto value = user[field].get<std::string>();

            if (!value.empty())
            {
                return value;
            }
        }
    }

    return {};
}

// ── Soundshed API OAuth relay ────────────────────────────────────────────────

Tone3000OAuthRelaySession ParseTone3000RelayStartResponse(int status, const std::string& body,
                                                          const std::string& transportError)
{
    Tone3000OAuthRelaySession result;
    result.status = status;

    if (!transportError.empty())
    {
        result.error = transportError;
        return result;
    }

    if (status < 200 || status >= 300)
    {
        result.error = ExtractApiErrorMessage(body, Tr("engine.couldNotStartTone3000Sign", {{"status", status}}));
        return result;
    }

    const auto payload = nlohmann::json::parse(body, nullptr, false);

    if (!payload.is_object())
    {
        result.error = Tr("engine.invalidJsonResponseFromSoundshed");
        return result;
    }

    const nlohmann::json& data = (payload.contains("data") && payload["data"].is_object()) ? payload["data"] : payload;

    if (data.contains("state") && data["state"].is_string())
    {
        result.state = data["state"].get<std::string>();
    }

    if (data.contains("pollToken") && data["pollToken"].is_string())
    {
        result.pollToken = data["pollToken"].get<std::string>();
    }

    if (data.contains("redirectUri") && data["redirectUri"].is_string())
    {
        result.redirectUri = data["redirectUri"].get<std::string>();
    }

    if (data.contains("pollIntervalMs") && data["pollIntervalMs"].is_number_integer())
    {
        result.pollIntervalMs = std::clamp(data["pollIntervalMs"].get<int>(), 10, 10000);
    }

    if (result.state.empty() || result.pollToken.empty() || result.redirectUri.empty())
    {
        result.error = Tr("engine.soundshedSignInRelayReturned");
        return result;
    }

    result.ok = true;
    return result;
}

Tone3000OAuthPollResult ParseTone3000RelayPollResponse(int status, const std::string& body,
                                                       const std::string& transportError)
{
    Tone3000OAuthPollResult result;
    result.httpStatus = status;

    if (!transportError.empty())
    {
        result.status = Tone3000OAuthPollResult::Status::Error;
        result.error = transportError;
        return result;
    }

    if (status == 404 || status == 410)
    {
        result.status = Tone3000OAuthPollResult::Status::Expired;
        result.error = ExtractApiErrorMessage(body, Tr("engine.tone3000SignInSessionExpired"));
        return result;
    }

    if (status < 200 || status >= 300)
    {
        result.status = Tone3000OAuthPollResult::Status::Error;
        result.error = ExtractApiErrorMessage(body, Tr("engine.tone3000SignInPollFailed", {{"status", status}}));
        return result;
    }

    const auto payload = nlohmann::json::parse(body, nullptr, false);

    if (!payload.is_object())
    {
        result.status = Tone3000OAuthPollResult::Status::Error;
        result.error = Tr("engine.invalidJsonResponseFromSoundshed");
        return result;
    }

    const nlohmann::json& data = (payload.contains("data") && payload["data"].is_object()) ? payload["data"] : payload;
    const std::string stateStr =
        (data.contains("status") && data["status"].is_string()) ? data["status"].get<std::string>() : std::string{};

    if (stateStr == "pending")
    {
        result.status = Tone3000OAuthPollResult::Status::Pending;
        return result;
    }

    if (stateStr == "ready")
    {
        result.status = Tone3000OAuthPollResult::Status::Ready;

        if (data.contains("state") && data["state"].is_string())
        {
            result.callback.state = data["state"].get<std::string>();
        }

        if (data.contains("code") && data["code"].is_string())
        {
            result.callback.code = data["code"].get<std::string>();
        }

        if (data.contains("error") && data["error"].is_string())
        {
            result.callback.error = data["error"].get<std::string>();
        }

        if (data.contains("errorDescription") && data["errorDescription"].is_string())
        {
            result.callback.errorDescription = data["errorDescription"].get<std::string>();
        }

        if (data.contains("canceled") && data["canceled"].is_boolean())
        {
            result.callback.canceled = data["canceled"].get<bool>();
        }

        return result;
    }

    result.status = Tone3000OAuthPollResult::Status::Error;
    result.error = Tr("engine.unexpectedStatusFromSoundshedSign");
    return result;
}

Tone3000OAuthRelaySession StartTone3000OAuthRelaySession(HttpTransport& transport, CancelToken& cancel,
                                                         std::string_view relayBase)
{
    HttpRequest req;
    req.method = "POST";
    req.url = TrimTrailingSlash(relayBase, kSoundshedTone3000OAuthRelayBase) + "/start";
    req.headers = {{"Accept", "application/json"}};
    req.timeoutMs = 15000;

    const auto resp = transport.Perform(req, cancel);
    return ParseTone3000RelayStartResponse(resp.status, resp.body, resp.error);
}

Tone3000OAuthPollResult PollTone3000OAuthRelaySession(HttpTransport& transport, CancelToken& cancel,
                                                      std::string_view relayBase, std::string_view state,
                                                      std::string_view pollToken)
{
    HttpRequest req;
    req.method = "GET";
    req.url = TrimTrailingSlash(relayBase, kSoundshedTone3000OAuthRelayBase) + "/poll?state=" + UrlEncode(state);
    req.headers = {{"Authorization", "Bearer " + std::string(pollToken)}, {"Accept", "application/json"}};
    req.timeoutMs = 15000;

    const auto resp = transport.Perform(req, cancel);
    return ParseTone3000RelayPollResponse(resp.status, resp.body, resp.error);
}
} // namespace guitarfx::net
