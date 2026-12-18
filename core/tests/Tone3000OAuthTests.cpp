#include "PluginController.h"
#include "controller/Tone3000OAuthService.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/SettingsKeys.h"
#include "net/Tone3000OAuth.h"
#include "uiclient/Tone3000.h"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <iostream>
#include <mutex>
#include <string>
#include <vector>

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

class MockHttpTransport final : public guitarfx::net::HttpTransport
{
  public:
    std::function<guitarfx::net::HttpResponse(const guitarfx::net::HttpRequest&)> handler;

    guitarfx::net::HttpResponse Perform(const guitarfx::net::HttpRequest& request, guitarfx::net::CancelToken&) override
    {
        return handler ? handler(request) : guitarfx::net::HttpResponse{};
    }
};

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

    const auto url =
        guitarfx::net::BuildTone3000AuthorizeUrl("https://www.tone3000.com/", "t3k_pub_demo",
                                                 "https://api-guitar.soundshed.com/v1/tone3000/oauth/callback", pkce);

    CHECK(url.find("https://www.tone3000.com/api/v1/oauth/authorize?") == 0);
    CHECK(url.find("client_id=t3k_pub_demo") != std::string::npos);
    CHECK(url.find("redirect_uri=https%3A%2F%2Fapi-guitar.soundshed.com%2Fv1%2Ftone3000%2Foauth%2Fcallback") !=
          std::string::npos);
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

    const auto err =
        guitarfx::net::ParseTone3000OAuthCallback("/callback?error=access_denied&error_description=User+denied+access");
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

void TestRelayParsers()
{
    const auto startOk = guitarfx::net::ParseTone3000RelayStartResponse(
        200,
        R"({"ok":true,"data":{"state":"st-1","pollToken":"pt-1","redirectUri":"https://api-guitar.soundshed.com/v1/tone3000/oauth/callback","pollIntervalMs":1500}})",
        {});
    CHECK(startOk.ok);
    CHECK(startOk.state == "st-1");
    CHECK(startOk.pollToken == "pt-1");
    CHECK(startOk.redirectUri == "https://api-guitar.soundshed.com/v1/tone3000/oauth/callback");
    CHECK(startOk.pollIntervalMs == 1500);

    const auto startFail = guitarfx::net::ParseTone3000RelayStartResponse(
        503, R"({"ok":false,"error":{"code":"UNAVAILABLE","message":"Relay down"}})", {});
    CHECK(!startFail.ok);
    CHECK(startFail.error == "Relay down");

    const auto pending =
        guitarfx::net::ParseTone3000RelayPollResponse(200, R"({"ok":true,"data":{"status":"pending"}})", {});
    CHECK(pending.status == guitarfx::net::Tone3000OAuthPollResult::Status::Pending);

    const auto ready = guitarfx::net::ParseTone3000RelayPollResponse(
        200,
        R"({"ok":true,"data":{"status":"ready","state":"st-1","code":"code-xyz","error":"","errorDescription":"","canceled":false}})",
        {});
    CHECK(ready.status == guitarfx::net::Tone3000OAuthPollResult::Status::Ready);
    CHECK(ready.callback.state == "st-1");
    CHECK(ready.callback.code == "code-xyz");
    CHECK(!ready.callback.canceled);

    const auto expired = guitarfx::net::ParseTone3000RelayPollResponse(
        404, R"({"ok":false,"error":{"code":"SESSION_EXPIRED","message":"Expired"}})", {});
    CHECK(expired.status == guitarfx::net::Tone3000OAuthPollResult::Status::Expired);
}

void TestRelaySignInServiceFlow()
{
    auto transport = std::make_shared<MockHttpTransport>();
    std::atomic<int> pollCalls{0};
    bool sawPollBearer = false;
    bool sawTokenExchange = false;

    transport->handler = [&](const guitarfx::net::HttpRequest& req) {
        guitarfx::net::HttpResponse resp;

        if (req.method == "POST" && req.url == "https://relay.test/v1/tone3000/oauth/start")
        {
            resp.status = 200;
            resp.body =
                R"({"ok":true,"data":{"state":"relay-state-1","pollToken":"relay-poll-secret","redirectUri":"https://relay.test/v1/tone3000/oauth/callback","pollIntervalMs":10}})";
            return resp;
        }

        if (req.method == "GET" && req.url == "https://relay.test/v1/tone3000/oauth/poll?state=relay-state-1")
        {
            for (const auto& [k, v] : req.headers)
            {
                if (k == "Authorization" && v == "Bearer relay-poll-secret")
                {
                    sawPollBearer = true;
                }
            }

            const int n = ++pollCalls;
            resp.status = 200;

            if (n == 1)
            {
                resp.body = R"({"ok":true,"data":{"status":"pending"}})";
            }
            else
            {
                resp.body =
                    R"({"ok":true,"data":{"status":"ready","state":"relay-state-1","code":"auth-code-99","error":"","errorDescription":"","canceled":false}})";
            }

            return resp;
        }

        if (req.method == "POST" && req.url == "https://tone3000.test/api/v1/oauth/token")
        {
            sawTokenExchange =
                req.body.find("code=auth-code-99") != std::string::npos &&
                req.body.find("code_verifier=") != std::string::npos &&
                req.body.find("redirect_uri=https%3A%2F%2Frelay.test%2Fv1%2Ftone3000%2Foauth%2Fcallback") !=
                    std::string::npos;
            resp.status = 200;
            resp.body = R"({"access_token":"at-relay","refresh_token":"rt-relay","expires_in":3600})";
            return resp;
        }

        if (req.method == "GET" && req.url == "https://tone3000.test/api/v1/users/me")
        {
            resp.status = 200;
            resp.body = R"({"username":"chris"})";
            return resp;
        }

        resp.status = 404;
        return resp;
    };

    std::mutex mutex;
    std::condition_variable cv;
    std::vector<nlohmann::json> uiMessages;
    guitarfx::net::Tone3000OAuthTokens persistedTokens;
    std::string persistedUser;
    bool connected = false;

    guitarfx::Tone3000OAuthService::Callbacks callbacks;
    callbacks.postToMainThread = [](std::function<void()> fn) {
        if (fn)
        {
            fn();
        }
    };
    callbacks.sendToUI = [&](const std::string& raw) {
        std::lock_guard<std::mutex> lock(mutex);
        auto parsed = nlohmann::json::parse(raw, nullptr, false);

        if (parsed.is_object())
        {
            if (parsed.value("status", "") == "connected")
            {
                connected = true;
            }

            uiMessages.push_back(std::move(parsed));
            cv.notify_all();
        }
    };
    callbacks.readSetting = [](const std::string& key) -> std::optional<nlohmann::json> {
        if (key == guitarfx::controller_detail::kTone3000OAuthClientIdSettingKey)
        {
            return nlohmann::json("t3k_pub_test");
        }

        return std::nullopt;
    };
    callbacks.persistSession = [&](const guitarfx::net::Tone3000OAuthTokens& tokens, const std::string& username) {
        std::lock_guard<std::mutex> lock(mutex);
        persistedTokens = tokens;
        persistedUser = username;
    };

    guitarfx::Tone3000OAuthService service(std::move(callbacks), transport);
    service.StartSignIn("https://tone3000.test", "https://relay.test/v1/tone3000/oauth");

    {
        std::unique_lock<std::mutex> lock(mutex);
        cv.wait_for(lock, std::chrono::seconds(5), [&] { return connected; });
    }

    service.Shutdown();

    CHECK(connected);
    CHECK(pollCalls.load() >= 2);
    CHECK(sawPollBearer);
    CHECK(sawTokenExchange);
    CHECK(persistedTokens.accessToken == "at-relay");
    CHECK(persistedTokens.refreshToken == "rt-relay");
    CHECK(persistedUser == "chris");
    CHECK(uiMessages.size() >= 2);
    CHECK(uiMessages[0].value("status", "") == "pending");
    CHECK(uiMessages[0].value("authorizeUrl", "").find("state=relay-state-1") != std::string::npos);
    CHECK(uiMessages.back().value("status", "") == "connected");
    CHECK(uiMessages.back().value("username", "") == "chris");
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
    CHECK(uiclient::tone3000::IsUserScopedUrl("https://www.tone3000.com/api/v1/tones/42/favorite"));
    CHECK(uiclient::tone3000::FavoritePath("42") == "/tones/42/favorite");
    CHECK(uiclient::tone3000::IsUserScopedUrl("https://www.tone3000.com/api/v1/users/me"));
    CHECK(!uiclient::tone3000::IsUserScopedUrl("https://www.tone3000.com/api/v1/tones/search?page=1"));
    CHECK(!uiclient::tone3000::IsUserScopedUrl("https://www.tone3000.com/api/v1/tones/42"));
    CHECK(!uiclient::tone3000::IsUserScopedUrl("https://api-guitar.soundshed.com/v1/resourcesearch/tones/search"));
}
} // namespace

int main()
{
    TestPkceRfc7636Vector();
    TestAuthorizeUrlAndCallbackParsing();
    TestTokenResponseParsing();
    TestRelayParsers();
    TestRelaySignInServiceFlow();
    TestAccountSettingsAndRoutingHelpers();

    if (gFailures == 0)
    {
        std::cout << "Tone3000OAuthTests: ALL PASSED\n";
        return 0;
    }

    std::cerr << "Tone3000OAuthTests: " << gFailures << " failure(s)\n";
    return 1;
}
