#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
#else
#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>
#endif

#include "PluginController.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/SettingsKeys.h"
#include "net/Tone3000OAuth.h"
#include "uiclient/Tone3000.h"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstring>
#include <iostream>
#include <mutex>
#include <string>

namespace
{
int gFailures = 0;

void Check(bool cond, const char* expr, int line)
{
    if (!cond)
    {
        std::cerr << "FAIL line " << line << ": " << expr << "\n";
        ++gFailures;
    }
}

#define CHECK(expr) Check((expr), #expr, __LINE__)

std::string SendRawHttpGet(std::uint16_t port, const std::string& path)
{
#ifdef _WIN32
    SOCKET sock = ::socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (sock == INVALID_SOCKET) return {};
#else
    int sock = ::socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (sock < 0) return {};
#endif

    sockaddr_in addr{};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons(port);

    if (::connect(sock, reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) != 0)
    {
#ifdef _WIN32
        closesocket(sock);
#else
        ::close(sock);
#endif
        return {};
    }

    const std::string req = "GET " + path + " HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    ::send(sock, req.data(), static_cast<int>(req.size()), 0);

    std::string response;
    char buf[1024];
    for (;;)
    {
        const auto n = ::recv(sock, buf, sizeof(buf), 0);
        if (n <= 0) break;
        response.append(buf, static_cast<std::size_t>(n));
    }

#ifdef _WIN32
    closesocket(sock);
#else
    ::close(sock);
#endif
    return response;
}

void TestPkceRfc7636Vector()
{
    // RFC 7636 Appendix B test vector.
    const std::string verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const std::string expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    CHECK(guitarfx::net::ComputePkceS256Challenge(verifier) == expected);

    const auto pkce = guitarfx::net::GenerateTone3000Pkce();
    CHECK(pkce.codeVerifier.size() == 43);
    CHECK(pkce.codeChallenge == guitarfx::net::ComputePkceS256Challenge(pkce.codeVerifier));
    CHECK(pkce.state.size() == 22);
    CHECK(pkce.codeVerifier.find('=') == std::string::npos);
    CHECK(pkce.codeChallenge.find('=') == std::string::npos);
}

void TestAuthorizeUrlAndCallbackParsing()
{
    guitarfx::net::Tone3000Pkce pkce;
    pkce.codeVerifier = "verifier123";
    pkce.codeChallenge = "challenge456";
    pkce.state = "state789";

    const auto url = guitarfx::net::BuildTone3000AuthorizeUrl(
        "https://www.tone3000.com/", "t3k_pub_demo", "http://127.0.0.1:54321/callback", pkce);

    CHECK(url.find("https://www.tone3000.com/api/v1/oauth/authorize?") == 0);
    CHECK(url.find("client_id=t3k_pub_demo") != std::string::npos);
    CHECK(url.find("redirect_uri=http%3A%2F%2F127.0.0.1%3A54321%2Fcallback") != std::string::npos);
    CHECK(url.find("response_type=code") != std::string::npos);
    CHECK(url.find("code_challenge=challenge456") != std::string::npos);
    CHECK(url.find("code_challenge_method=S256") != std::string::npos);
    CHECK(url.find("state=state789") != std::string::npos);

    const auto ok = guitarfx::net::ParseTone3000OAuthCallback("/callback?code=abc%20123&state=state789#frag");
    CHECK(ok.code == "abc 123");
    CHECK(ok.state == "state789");
    CHECK(!ok.canceled);
    CHECK(ok.error.empty());

    const auto canceled = guitarfx::net::ParseTone3000OAuthCallback("/callback?canceled=true&state=state789");
    CHECK(canceled.canceled);
    CHECK(canceled.code.empty());

    const auto err = guitarfx::net::ParseTone3000OAuthCallback(
        "/callback?error=access_denied&error_description=User+denied+access");
    CHECK(err.error == "access_denied");
    CHECK(err.errorDescription == "User denied access");
}

void TestTokenResponseParsing()
{
    const std::int64_t nowMs = 1700000000000LL;
    const auto ok = guitarfx::net::ParseTone3000TokenResponse(
        200, R"({"access_token":"at-1","refresh_token":"rt-1","expires_in":3600})", {}, nowMs);
    CHECK(ok.ok);
    CHECK(!ok.invalidGrant);
    CHECK(ok.tokens.accessToken == "at-1");
    CHECK(ok.tokens.refreshToken == "rt-1");
    CHECK(ok.tokens.expiresAtMs == nowMs + 3600000LL);

    const auto expired = guitarfx::net::ParseTone3000TokenResponse(
        400, R"({"error":"invalid_grant","error_description":"Refresh token expired"})", {}, nowMs);
    CHECK(!expired.ok);
    CHECK(expired.invalidGrant);
    CHECK(expired.error == "Refresh token expired");

    const auto unauth = guitarfx::net::ParseTone3000TokenResponse(401, R"({"error":"unauthorized"})", {}, nowMs);
    CHECK(!unauth.ok);
    CHECK(unauth.invalidGrant);

    const auto netErr = guitarfx::net::ParseTone3000TokenResponse(0, {}, "timeout", nowMs);
    CHECK(!netErr.ok);
    CHECK(!netErr.invalidGrant);
    CHECK(netErr.error == "timeout");
}

void TestLoopbackServer()
{
    guitarfx::net::Tone3000LoopbackServer server;
    std::mutex mutex;
    std::condition_variable cv;
    bool gotCallback = false;
    guitarfx::net::Tone3000OAuthCallback received;

    CHECK(server.Start(
        [&](const guitarfx::net::Tone3000OAuthCallback& cb) {
            std::lock_guard<std::mutex> lock(mutex);
            received = cb;
            gotCallback = true;
            cv.notify_all();
        },
        10));

    const std::uint16_t port = server.Port();
    CHECK(port > 0);
    CHECK(server.RedirectUri() == "http://127.0.0.1:" + std::to_string(port) + "/callback");

    // Non-callback paths (e.g. favicon) return 404 and keep the listener alive.
    const std::string favResp = SendRawHttpGet(port, "/favicon.ico");
    CHECK(favResp.find("404 Not Found") != std::string::npos);

    // Real callback returns 200 HTML and invokes the handler.
    const std::string cbResp = SendRawHttpGet(port, "/callback?code=code-xyz&state=state-abc");
    CHECK(cbResp.find("200 OK") != std::string::npos);
    CHECK(cbResp.find("Signed in to Tone3000") != std::string::npos);

    {
        std::unique_lock<std::mutex> lock(mutex);
        cv.wait_for(lock, std::chrono::seconds(3), [&] { return gotCallback; });
    }

    CHECK(gotCallback);
    CHECK(received.code == "code-xyz");
    CHECK(received.state == "state-abc");
    server.Stop();
    CHECK(!server.IsRunning());
}

void TestAccountSettingsAndRoutingHelpers()
{
    using namespace guitarfx;
    using namespace guitarfx::controller_detail;

    CHECK(PluginController::IsAccountSettingKey(kTone3000OAuthAccessTokenSettingKey));
    CHECK(PluginController::IsAccountSettingKey(kTone3000OAuthRefreshTokenSettingKey));
    CHECK(PluginController::IsAccountSettingKey(kTone3000OAuthExpiresAtSettingKey));
    CHECK(PluginController::IsAccountSettingKey(kTone3000OAuthUsernameSettingKey));
    CHECK(PluginController::IsAccountSettingKey(kTone3000OAuthClientIdSettingKey));

    nlohmann::json debug = {
        {"appSettings",
         {
             {kTone3000OAuthAccessTokenSettingKey, "secret-access"},
             {kTone3000OAuthRefreshTokenSettingKey, "secret-refresh"},
         }},
    };
    ScrubSensitiveJson(debug);
    CHECK(debug["appSettings"][kTone3000OAuthAccessTokenSettingKey] == "<redacted>");
    CHECK(debug["appSettings"][kTone3000OAuthRefreshTokenSettingKey] == "<redacted>");

    CHECK(uiclient::tone3000::UsesRelay(nlohmann::json::object()));
    CHECK(uiclient::tone3000::UsesRelay({{"tone3000.useSoundshedToneSearchApi", false}}));
    CHECK(!uiclient::tone3000::IsSignedIn(nlohmann::json::object()));
    CHECK(uiclient::tone3000::IsSignedIn({{kTone3000OAuthAccessTokenSettingKey, "tok"}}));
    CHECK(uiclient::tone3000::IsUserScopedUrl("https://www.tone3000.com/api/v1/tones/favorited?page=1"));
    CHECK(uiclient::tone3000::IsUserScopedUrl("https://www.tone3000.com/api/v1/users/me"));
    CHECK(!uiclient::tone3000::IsUserScopedUrl("https://www.tone3000.com/api/v1/tones/search?page=1"));
    CHECK(!uiclient::tone3000::IsUserScopedUrl("https://api-guitar.soundshed.com/v1/resourcesearch/tones/search"));
}
} // namespace

int main()
{
    TestPkceRfc7636Vector();
    TestAuthorizeUrlAndCallbackParsing();
    TestTokenResponseParsing();
    TestLoopbackServer();
    TestAccountSettingsAndRoutingHelpers();

    if (gFailures == 0)
    {
        std::cout << "Tone3000OAuthTests: ALL PASSED\n";
        return 0;
    }
    std::cerr << "Tone3000OAuthTests: " << gFailures << " failure(s)\n";
    return 1;
}
