#include "net/Tone3000OAuth.h"

#include "util/Base64.h"
#include "util/Sha256.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <array>
#include <cctype>
#include <chrono>
#include <cstring>
#include <random>
#include <thread>
#include <vector>

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
#include <bcrypt.h>
#else
#include <arpa/inet.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <unistd.h>
#ifdef __APPLE__
#include <stdlib.h>
#else
#include <fstream>
#endif
#endif

namespace guitarfx::net
{
namespace
{
#ifdef _WIN32
using SocketHandle = SOCKET;
constexpr SocketHandle kInvalidSocket = INVALID_SOCKET;

void CloseSocket(SocketHandle sock)
{
    if (sock != kInvalidSocket)
    {
        closesocket(sock);
    }
}

bool EnsureWinsock()
{
    static const bool ok = [] {
        WSADATA wsa{};
        return WSAStartup(MAKEWORD(2, 2), &wsa) == 0;
    }();
    return ok;
}
#else
using SocketHandle = int;
constexpr SocketHandle kInvalidSocket = -1;

void CloseSocket(SocketHandle sock)
{
    if (sock != kInvalidSocket)
    {
        ::close(sock);
    }
}

bool EnsureWinsock()
{
    return true;
}
#endif

std::int64_t CurrentEpochMs()
{
    return std::chrono::duration_cast<std::chrono::milliseconds>(
               std::chrono::system_clock::now().time_since_epoch())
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

std::string TrimTrailingSlash(std::string_view origin)
{
    while (!origin.empty() && origin.back() == '/')
    {
        origin.remove_suffix(1);
    }
    return origin.empty() ? std::string(kTone3000DefaultOrigin) : std::string(origin);
}

int HexValue(char ch)
{
    if (ch >= '0' && ch <= '9') return ch - '0';
    if (ch >= 'a' && ch <= 'f') return ch - 'a' + 10;
    if (ch >= 'A' && ch <= 'F') return ch - 'A' + 10;
    return -1;
}

std::string MakeCallbackHtml(const Tone3000OAuthCallback& cb)
{
    std::string title;
    std::string heading;
    std::string message;

    if (!cb.error.empty())
    {
        title = "Sign-in failed — Soundshed Guitar";
        heading = "Tone3000 sign-in failed";
        message = cb.errorDescription.empty() ? cb.error : cb.errorDescription;
    }
    else if (cb.canceled && cb.code.empty())
    {
        title = "Sign-in canceled — Soundshed Guitar";
        heading = "Tone3000 sign-in canceled";
        message = "You can close this tab and return to Soundshed Guitar.";
    }
    else
    {
        title = "Signed in — Soundshed Guitar";
        heading = "Signed in to Tone3000";
        message = "You can close this tab and return to Soundshed Guitar.";
    }

    // Minimal HTML escaping for dynamic error strings.
    std::string escapedMessage;
    escapedMessage.reserve(message.size());
    for (const char ch : message)
    {
        switch (ch)
        {
        case '&': escapedMessage += "&amp;"; break;
        case '<': escapedMessage += "&lt;"; break;
        case '>': escapedMessage += "&gt;"; break;
        case '"': escapedMessage += "&quot;"; break;
        default: escapedMessage.push_back(ch); break;
        }
    }

    return "<!doctype html><html><head><meta charset=\"utf-8\"><title>" + title +
           "</title><style>"
           "body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;"
           "background:#121418;color:#e8ecf2;font-family:system-ui,-apple-system,Segoe UI,sans-serif;}"
           ".card{max-width:420px;padding:28px 32px;border-radius:12px;background:#1c2028;"
           "border:1px solid #2c3340;text-align:center;box-shadow:0 12px 32px rgba(0,0,0,.35);}"
           "h1{margin:0 0 10px;font-size:20px;font-weight:600;}"
           "p{margin:0;color:#aab4c4;font-size:14px;line-height:1.5;}"
           "</style></head><body><div class=\"card\"><h1>" +
           heading + "</h1><p>" + escapedMessage + "</p></div></body></html>";
}

void SendHttpResponse(SocketHandle client, const char* statusLine, const char* contentType, const std::string& body)
{
    const std::string response = std::string("HTTP/1.1 ") + statusLine +
                                 "\r\nContent-Type: " + contentType +
                                 "\r\nContent-Length: " + std::to_string(body.size()) +
                                 "\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n" + body;

    std::size_t sent = 0;
    while (sent < response.size())
    {
        const auto chunk = static_cast<int>(response.size() - sent);
        const auto n = ::send(client, response.data() + sent, chunk, 0);
        if (n <= 0)
        {
            break;
        }
        sent += static_cast<std::size_t>(n);
    }
}
} // namespace

std::string Base64UrlEncode(std::span<const std::uint8_t> bytes)
{
    std::vector<std::uint8_t> vec(bytes.begin(), bytes.end());
    std::string encoded = util::EncodeBase64(vec);
    for (char& ch : encoded)
    {
        if (ch == '+') ch = '-';
        else if (ch == '/') ch = '_';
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
    return TrimTrailingSlash(apiOrigin) + "/api/v1/oauth/authorize"
           "?client_id=" + UrlEncode(clientId) +
           "&redirect_uri=" + UrlEncode(redirectUri) +
           "&response_type=code"
           "&code_challenge=" + UrlEncode(pkce.codeChallenge) +
           "&code_challenge_method=S256"
           "&state=" + UrlEncode(pkce.state);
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

            if (key == "code") cb.code = val;
            else if (key == "state") cb.state = val;
            else if (key == "error") cb.error = val;
            else if (key == "error_description") cb.errorDescription = val;
            else if (key == "canceled") cb.canceled = (val == "true" || val == "1");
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
           "&client_id=" + UrlEncode(clientId) +
           "&code=" + UrlEncode(code) +
           "&code_verifier=" + UrlEncode(codeVerifier) +
           "&redirect_uri=" + UrlEncode(redirectUri);
}

std::string BuildTone3000TokenRefreshBody(std::string_view clientId, std::string_view refreshToken)
{
    return "grant_type=refresh_token"
           "&client_id=" + UrlEncode(clientId) +
           "&refresh_token=" + UrlEncode(refreshToken);
}

Tone3000TokenResult ParseTone3000TokenResponse(int status, const std::string& body, const std::string& transportError,
                                               std::int64_t nowEpochMs)
{
    Tone3000TokenResult result;
    result.status = status;

    if (status == 0)
    {
        result.error = transportError.empty() ? "Could not reach Tone3000" : transportError;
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
            result.error = "Tone3000 returned an incomplete OAuth token response";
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
        result.error = "Tone3000 OAuth request failed (HTTP " + std::to_string(status) + ")";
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

    const nlohmann::json& user =
        (payload.contains("data") && payload["data"].is_object()) ? payload["data"] : payload;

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

// ── Loopback server ──────────────────────────────────────────────────────────

struct Tone3000LoopbackServer::Impl
{
    SocketHandle listenSock = kInvalidSocket;
    std::uint16_t port = 0;
    std::atomic<bool> running{false};
    std::atomic<bool> stopRequested{false};
    std::thread worker;
};

Tone3000LoopbackServer::Tone3000LoopbackServer() : mImpl(std::make_unique<Impl>()) {}

Tone3000LoopbackServer::~Tone3000LoopbackServer()
{
    Stop();
}

bool Tone3000LoopbackServer::IsRunning() const noexcept
{
    return mImpl && mImpl->running.load();
}

std::uint16_t Tone3000LoopbackServer::Port() const noexcept
{
    return mImpl ? mImpl->port : 0;
}

std::string Tone3000LoopbackServer::RedirectUri() const
{
    const auto port = Port();
    if (port == 0)
    {
        return {};
    }
    return "http://127.0.0.1:" + std::to_string(port) + "/callback";
}

bool Tone3000LoopbackServer::Start(std::function<void(const Tone3000OAuthCallback&)> onCallback, int timeoutSeconds)
{
    Stop();

    if (!EnsureWinsock())
    {
        return false;
    }

    SocketHandle sock = ::socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (sock == kInvalidSocket)
    {
        return false;
    }

    int opt = 1;
#ifdef _WIN32
    ::setsockopt(sock, SOL_SOCKET, SO_REUSEADDR, reinterpret_cast<const char*>(&opt), sizeof(opt));
#else
    ::setsockopt(sock, SOL_SOCKET, SO_REUSEADDR, &opt, sizeof(opt));
#endif

    sockaddr_in addr{};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = 0; // ephemeral OS-assigned port

    if (::bind(sock, reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) != 0 || ::listen(sock, 4) != 0)
    {
        CloseSocket(sock);
        return false;
    }

    sockaddr_in bound{};
#ifdef _WIN32
    int boundLen = sizeof(bound);
#else
    socklen_t boundLen = sizeof(bound);
#endif
    if (::getsockname(sock, reinterpret_cast<sockaddr*>(&bound), &boundLen) != 0)
    {
        CloseSocket(sock);
        return false;
    }

    mImpl->listenSock = sock;
    mImpl->port = ntohs(bound.sin_port);
    mImpl->stopRequested.store(false);
    mImpl->running.store(true);

    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(std::max(1, timeoutSeconds));

    mImpl->worker = std::thread([impl = mImpl.get(), onCallback = std::move(onCallback), deadline]() mutable {
        bool delivered = false;

        while (!impl->stopRequested.load())
        {
            if (std::chrono::steady_clock::now() >= deadline)
            {
                if (!delivered && onCallback)
                {
                    Tone3000OAuthCallback timedOut;
                    timedOut.timedOut = true;
                    timedOut.error = "Sign-in timed out";
                    delivered = true;
                    onCallback(timedOut);
                }
                break;
            }

            fd_set readSet;
            FD_ZERO(&readSet);
            FD_SET(impl->listenSock, &readSet);

            timeval tv{};
            tv.tv_sec = 0;
            tv.tv_usec = 150000; // 150 ms poll interval for responsive Stop()

#ifdef _WIN32
            const int ready = ::select(0, &readSet, nullptr, nullptr, &tv);
#else
            const int ready = ::select(impl->listenSock + 1, &readSet, nullptr, nullptr, &tv);
#endif
            if (ready <= 0)
            {
                continue;
            }

            SocketHandle client = ::accept(impl->listenSock, nullptr, nullptr);
            if (client == kInvalidSocket)
            {
                if (impl->stopRequested.load())
                {
                    break;
                }
                continue;
            }

            // Set a short receive timeout so a stalled connection never hangs the loop.
#ifdef _WIN32
            DWORD recvTimeoutMs = 2000;
            ::setsockopt(client, SOL_SOCKET, SO_RCVTIMEO, reinterpret_cast<const char*>(&recvTimeoutMs),
                         sizeof(recvTimeoutMs));
#else
            timeval recvTv{};
            recvTv.tv_sec = 2;
            ::setsockopt(client, SOL_SOCKET, SO_RCVTIMEO, &recvTv, sizeof(recvTv));
#endif

            std::string reqBuf;
            char chunk[2048];
            while (reqBuf.size() < 8192)
            {
                const auto n = ::recv(client, chunk, sizeof(chunk), 0);
                if (n <= 0)
                {
                    break;
                }
                reqBuf.append(chunk, static_cast<std::size_t>(n));
                if (reqBuf.find("\r\n\r\n") != std::string::npos || reqBuf.find('\n') != std::string::npos)
                {
                    break;
                }
            }

            // Parse request line: "GET /callback?... HTTP/1.1"
            const auto lineEnd = reqBuf.find('\n');
            std::string_view firstLine =
                (lineEnd != std::string::npos) ? std::string_view(reqBuf).substr(0, lineEnd) : std::string_view(reqBuf);
            if (!firstLine.empty() && firstLine.back() == '\r')
            {
                firstLine.remove_suffix(1);
            }

            const auto sp1 = firstLine.find(' ');
            const auto sp2 = (sp1 != std::string_view::npos) ? firstLine.find(' ', sp1 + 1) : std::string_view::npos;
            const std::string_view target =
                (sp1 != std::string_view::npos && sp2 != std::string_view::npos && sp2 > sp1 + 1)
                    ? firstLine.substr(sp1 + 1, sp2 - sp1 - 1)
                    : std::string_view{};

            const bool isCallback = target == "/callback" || target.rfind("/callback?", 0) == 0;
            if (!isCallback)
            {
                SendHttpResponse(client, "404 Not Found", "text/plain; charset=utf-8", "Not found");
                CloseSocket(client);
                continue;
            }

            const auto cb = ParseTone3000OAuthCallback(target);
            SendHttpResponse(client, "200 OK", "text/html; charset=utf-8", MakeCallbackHtml(cb));
            CloseSocket(client);

            delivered = true;
            if (onCallback && !impl->stopRequested.load())
            {
                onCallback(cb);
            }
            break;
        }

        CloseSocket(impl->listenSock);
        impl->listenSock = kInvalidSocket;
        impl->port = 0;
        impl->running.store(false);
    });

    return true;
}

void Tone3000LoopbackServer::Stop()
{
    if (!mImpl)
    {
        return;
    }

    mImpl->stopRequested.store(true);
    if (mImpl->worker.joinable())
    {
        mImpl->worker.join();
    }
    CloseSocket(mImpl->listenSock);
    mImpl->listenSock = kInvalidSocket;
    mImpl->port = 0;
    mImpl->running.store(false);
}
} // namespace guitarfx::net
