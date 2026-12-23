/**
 * RemoteBackendServicesTests.cpp — Offline deterministic tests for ToneSharingBackendService
 * and RemoteDiscoveryBackendService using a mock net::HttpTransport.
 */

#include "MessageHandlerRegistry.h"
#include "controller/RemoteDiscoveryBackendService.h"
#include "controller/ToneSharingBackendService.h"

#include <algorithm>
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <future>
#include <iostream>
#include <map>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

using guitarfx::MessageHandlerRegistry;
using guitarfx::RemoteDiscoveryBackendService;
using guitarfx::ToneSharingBackendService;
using guitarfx::net::CancelToken;
using guitarfx::net::HttpRequest;
using guitarfx::net::HttpResponse;
using guitarfx::net::HttpTransport;

namespace
{
int gFailures = 0;

void Check(bool cond, const char* what)
{
    if (!cond)
    {
        std::cerr << "FAIL: " << what << "\n";
        ++gFailures;
    }
}

std::uint32_t Crc32(const std::string& data)
{
    std::uint32_t crc = 0xFFFFFFFFu;

    for (const unsigned char b : data)
    {
        crc ^= b;

        for (int i = 0; i < 8; ++i)
        {
            crc = (crc >> 1) ^ (0xEDB88320u & (0u - (crc & 1u)));
        }
    }

    return ~crc;
}

std::string MakePresetZip(const std::string& presetJson)
{
    const std::string fname = "preset.json";
    const auto crc = Crc32(presetJson);
    const auto sz = static_cast<std::uint32_t>(presetJson.size());
    const auto flen = static_cast<std::uint16_t>(fname.size());
    std::string out;
    auto u16 = [&](std::uint16_t v) {
        out.push_back(static_cast<char>(v & 0xFF));
        out.push_back(static_cast<char>((v >> 8) & 0xFF));
    };
    auto u32 = [&](std::uint32_t v) {
        u16(static_cast<std::uint16_t>(v & 0xFFFF));
        u16(static_cast<std::uint16_t>((v >> 16) & 0xFFFF));
    };
    // Local file header
    u32(0x04034B50u);
    u16(20);
    u16(0);
    u16(0);
    u16(0);
    u16(0);
    u32(crc);
    u32(sz);
    u32(sz);
    u16(flen);
    u16(0);
    out += fname;
    out += presetJson;
    const auto cdOffset = static_cast<std::uint32_t>(out.size());
    // Central directory header
    u32(0x02014B50u);
    u16(20);
    u16(20);
    u16(0);
    u16(0);
    u16(0);
    u16(0);
    u32(crc);
    u32(sz);
    u32(sz);
    u16(flen);
    u16(0);
    u16(0);
    u16(0);
    u16(0);
    u32(0);
    u32(0);
    out += fname;
    const auto cdSize = static_cast<std::uint32_t>(out.size()) - cdOffset;
    // End of central directory
    u32(0x06054B50u);
    u16(0);
    u16(0);
    u16(1);
    u16(1);
    u32(cdSize);
    u32(cdOffset);
    u16(0);
    return out;
}

class MockTransport final : public HttpTransport
{
  public:
    std::mutex mutex;
    std::vector<HttpRequest> seen;
    std::function<HttpResponse(const HttpRequest&)> responder;

    HttpResponse Perform(const HttpRequest& req, CancelToken&) override
    {
        {
            std::lock_guard<std::mutex> lock(mutex);
            seen.push_back(req);
        }

        return responder ? responder(req) : HttpResponse{};
    }
};
} // namespace

int main()
{
    std::mutex mu;
    std::condition_variable cv;
    std::vector<nlohmann::json> replies;
    std::map<std::string, nlohmann::json> settings;

    auto waitForCount = [&](std::size_t target) {
        std::unique_lock<std::mutex> lock(mu);
        return cv.wait_for(lock, std::chrono::seconds(5), [&]() { return replies.size() >= target; });
    };

    auto readSetting = [&](const std::string& key) -> std::optional<nlohmann::json> {
        std::lock_guard<std::mutex> lock(mu);
        const auto it = settings.find(key);
        return it == settings.end() ? std::nullopt : std::optional<nlohmann::json>(it->second);
    };
    auto writeSetting = [&](const std::string& key, const nlohmann::json& val) {
        std::lock_guard<std::mutex> lock(mu);

        if (val.is_null())
        {
            settings.erase(key);
        }
        else
        {
            settings[key] = val;
        }
    };
    auto sendToUI = [&](const std::string& raw) {
        {
            std::lock_guard<std::mutex> lock(mu);
            replies.push_back(nlohmann::json::parse(raw));
        }
        cv.notify_all();
    };
    auto runOnMain = [](std::function<void()> fn) { fn(); };

    auto transport = std::make_shared<MockTransport>();
    const std::string zipPayload = MakePresetZip(R"({"id":"p-zip","name":"Zip Rig","graph":{"nodes":[],"edges":[]}})");

    transport->responder = [&](const HttpRequest& req) {
        HttpResponse r;
        r.status = 200;

        if (req.url.find("/auth/verify") != std::string::npos)
        {
            r.body = R"({"sessionId":"sess-123","user":{"id":"u1","displayName":"Chris"}})";
        }
        else if (req.url.find("/preset") != std::string::npos)
        {
            // it-1 is on a service that cannot give the preset alone.
            r.status = req.url.find("/items/it-2/") != std::string::npos ? 200 : 404;
            r.body = R"({"preset":{"id":"p-2","name":"Preset Alone"},"resources":[]})";
        }
        else if (req.url.find("/items/it-1/download") != std::string::npos)
        {
            r.body = zipPayload;
        }
        else if (req.url.find("/items/it-1") != std::string::npos)
        {
            r.headers["x-soundshed-session"] = "sess-rotated";
            r.body = R"({"id":"it-1","title":"Warm Crunch"})";
        }
        else if (req.url.find("/tones/search") != std::string::npos)
        {
            r.body = R"({"data":[{"id":"t-99","title":"JCM800"}]})";
        }
        else if (req.url.find("youtube/v3/search") != std::string::npos)
        {
            r.body =
                R"({"items":[{"id":{"videoId":"vid42"},"snippet":{"title":"A Minor Backing","channelTitle":"JamChannel","thumbnails":{"medium":{"url":"https://img/1.jpg"}}}}]})";
        }
        else
        {
            r.body = "{}";
        }

        return r;
    };

    ToneSharingBackendService tsSvc(
        ToneSharingBackendService::Callbacks{runOnMain, sendToUI, readSetting, writeSetting}, transport);
    RemoteDiscoveryBackendService rdSvc(
        RemoteDiscoveryBackendService::Callbacks{runOnMain, sendToUI, readSetting, writeSetting,
                                                 []() { return "test-yt-key"; }, []() { return "test-pub-key"; }},
        transport);

    MessageHandlerRegistry reg;
    tsSvc.RegisterMessageHandlers(reg);
    rdSvc.RegisterMessageHandlers(reg);

    // 1. Tone Sharing auth verify persists sessionId & user
    reg.Dispatch("toneSharingAction", {{"action", "authVerify"}, {"email", "a@b.com"}, {"code", "123456"}});
    Check(waitForCount(1), "authVerify replied");
    Check(readSetting("toneSharing.sessionId").value_or(nlohmann::json{}) == "sess-123",
          "authVerify stores toneSharing.sessionId");

    // 2. Tone Sharing fetchItemDetail rotates session & unpacks preset.json from .sgpreset zip
    reg.Dispatch("toneSharingAction", {{"action", "fetchItemDetail"}, {"itemId", "it-1"}});
    Check(waitForCount(2), "fetchItemDetail replied");
    Check(readSetting("toneSharing.sessionId").value_or(nlohmann::json{}) == "sess-rotated",
          "fetchItemDetail rotates session");
    {
        std::lock_guard<std::mutex> lock(mu);
        Check(replies.back()["data"]["parsedPreset"].value("name", "") == "Zip Rig",
              "fetchItemDetail extracts preset.json from archive");
    }

    // 3. Tone3000 search builds canonical &creators= and sort=trending
    reg.Dispatch("tone3000Action",
                 {{"action", "search"}, {"query", "jcm"}, {"creators", "alice"}, {"sort", "downloads"}});
    Check(waitForCount(3), "tone3000 search replied");
    {
        std::lock_guard<std::mutex> lock(transport->mutex);
        const auto& lastUrl = transport->seen.back().url;
        Check(lastUrl.find("&creators=alice") != std::string::npos, "tone3000 uses canonical &creators=");
        Check(lastUrl.find("&sort=trending") != std::string::npos, "tone3000 maps downloads -> trending");
    }

    // 4. Jam Backing search + canonical jam.favorites toggle
    reg.Dispatch("jamBackingAction", {{"action", "search"}, {"query", "a minor backing"}});
    Check(waitForCount(4), "jamBacking search replied");
    {
        std::lock_guard<std::mutex> lock(mu);
        Check(replies.back()["items"].size() == 1 && replies.back()["items"][0]["videoId"] == "vid42",
              "jamBacking search normalizes YouTube items");
        Check(replies.back()["items"][0]["channelTitle"] == "JamChannel", "jamBacking search preserves channelTitle");
    }

    reg.Dispatch(
        "jamBackingAction",
        {{"action", "toggleFavorite"}, {"videoId", "vid42"}, {"title", "A Minor"}, {"channelTitle", "JamChannel"}});
    Check(waitForCount(5), "jamBacking toggleFavorite replied");
    Check(readSetting("jam.favorites").value_or(nlohmann::json::array()).size() == 1,
          "jamBacking writes canonical jam.favorites");

    // 5. A refused request answers with the service's own words, whatever shape they come in.
    // Reading them wrongly used to throw on the worker thread, which ended the process.
    struct Refusal
    {
        int status;
        const char* body;
        const char* expected;
    };

    std::size_t answered = 5;

    for (const auto& refusal : {
             Refusal{401, R"({"ok":false,"error":{"code":"INVALID_TOKEN","message":"Sign in again"}})",
                     "Sign in again"},
             Refusal{400, R"({"error":"Name is taken"})", "Name is taken"},
             Refusal{502, "[]", "Profile request failed"},
             Refusal{502, "null", "Profile request failed"},
             Refusal{502, R"({"error":7})", "Profile request failed"},
             Refusal{502, "<html>Bad Gateway</html>", "Profile request failed"},
         })
    {
        transport->responder = [refusal](const HttpRequest&) {
            HttpResponse r;
            r.status = refusal.status;
            r.body = refusal.body;
            return r;
        };
        reg.Dispatch("toneSharingAction",
                     {{"action", "updateProfile"}, {"profile", {{"displayName", "Ann"}, {"bio", ""}}}});
        Check(waitForCount(++answered), "a refused profile save replied");
        std::lock_guard<std::mutex> lock(mu);
        Check(!replies.back().value("ok", true) && replies.back().value("error", "") == refusal.expected, refusal.body);
    }

    // A sign-in answer that is not an object is not a session either.
    transport->responder = [](const HttpRequest&) {
        HttpResponse r;
        r.status = 200;
        r.body = "[]";
        return r;
    };
    reg.Dispatch("toneSharingAction", {{"action", "authVerify"}, {"email", "a@example.com"}, {"code", "1"}});
    Check(waitForCount(++answered), "a sign-in answered with a list replied");

    // The requests go where the service listens. Each case: what is asked, and what is sent.
    transport->responder = [](const HttpRequest& req) {
        HttpResponse r;
        r.status = 200;
        r.body = req.method == "POST" && req.url.ends_with("/packs")
                     ? R"({"ok":true,"data":{"pack":{"id":"new-pack"}}})"
                     : R"({"ok":true,"data":{}})";
        return r;
    };

    struct Route
    {
        nlohmann::json message;
        std::vector<std::string> requests;
        nlohmann::json body;
    };

    const std::vector<Route> routes = {
        {{{"action", "authRequestCode"}, {"email", "a@b.com"}}, {"POST /auth/start"}, {{"email", "a@b.com"}}},
        {{{"action", "getProfile"}}, {"GET /auth/me"}, nullptr},
        {{{"action", "updateProfile"}, {"profile", {{"displayName", "Ann"}}}},
         {"PATCH /auth/profile"},
         {{"displayName", "Ann"}}},
        {{{"action", "getConsent"}}, {"GET /share-consent/status"}, nullptr},
        {{{"action", "acceptConsent"}}, {"POST /share-consent/accept"}, {{"version", 1}}},
        {{{"action", "savePack"}, {"packId", "p"}, {"pack", {{"title", "T"}}}}, {"PATCH /packs/p"}, {{"title", "T"}}},
        {{{"action", "publishPack"}, {"pack", {{"title", "T"}}}},
         {"POST /packs", "POST /packs/new-pack/publish"},
         nlohmann::json::object()},
        {{{"action", "rateItem"}, {"itemId", "i"}, {"rating", 4}}, {"PUT /items/i/rating"}, {{"rating", 4}}},
        {{{"action", "toggleFavorite"}, {"itemId", "i"}, {"favorite", false}}, {"DELETE /items/i/favorite"}, nullptr},
        {{{"action", "adminModerate"}, {"kind", "pack"}, {"id", "p"}, {"decision", "reject"}, {"reason", "Too loud"}},
         {"POST /packs/p/moderate"},
         {{"action", "reject"}, {"notes", "Too loud"}, {"notifyAuthor", true}}},
        // The preset alone; it-1, above, falls back to the archive.
        {{{"action", "fetchItemDetail"}, {"itemId", "it-2"}}, {"GET /items/it-2", "GET /items/it-2/preset"}, nullptr},
        {{{"action", "fetchFeed"}, {"section", "packs"}, {"query", "x"}, {"tag", "y"}},
         {"GET /packs?page=1&pageSize=24"},
         nullptr},
    };

    for (const auto& route : routes)
    {
        {
            std::lock_guard<std::mutex> lock(transport->mutex);
            transport->seen.clear();
        }

        const std::string what = route.message.value("action", "");
        reg.Dispatch("toneSharingAction", route.message);
        Check(waitForCount(++answered), (what + " replied").c_str());
        std::lock_guard<std::mutex> lock(transport->mutex);
        Check(transport->seen.size() == route.requests.size(), (what + " sends the expected requests").c_str());

        for (std::size_t i = 0; i < std::min(transport->seen.size(), route.requests.size()); ++i)
        {
            const auto& sent = transport->seen[i];
            const auto space = route.requests[i].find(' ');
            const bool matches = sent.method == route.requests[i].substr(0, space) &&
                                 sent.url.ends_with(route.requests[i].substr(space + 1));
            Check(matches, (sent.method + " " + sent.url + ", not " + route.requests[i]).c_str());
        }

        if (!route.body.is_null() && !transport->seen.empty())
        {
            Check(nlohmann::json::parse(transport->seen.back().body, nullptr, false) == route.body,
                  (what + " sends the expected body").c_str());
        }
    }

    tsSvc.Shutdown();
    rdSvc.Shutdown();

    // 6. A job that throws ends neither the process nor its worker.
    {
        guitarfx::net::HttpWorkers workers(transport, 1);
        std::promise<void> ranNext;
        workers.Run([] { throw std::runtime_error("bad reply"); });
        workers.Run([&ranNext] { ranNext.set_value(); });
        Check(ranNext.get_future().wait_for(std::chrono::seconds(5)) == std::future_status::ready,
              "the worker goes on after a job throws");
    }

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "RemoteBackendServicesTests: all checks passed\n";
    return 0;
}
