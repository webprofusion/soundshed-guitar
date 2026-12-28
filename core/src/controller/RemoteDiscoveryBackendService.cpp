#include "controller/RemoteDiscoveryBackendService.h"
#include "config/AppConfig.generated.h"

#include "MessageHandlerRegistry.h"
#include "controller/internal/SettingsKeys.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cctype>
#include <iomanip>
#include <sstream>

namespace guitarfx
{
namespace
{
constexpr const char* kDefaultTone3000ProxyBase = links::kSoundshedTone3000Proxy;
constexpr const char* kTone3000DirectBase = links::kTone3000Api;
constexpr const char* kTone3000ProxyBaseKey = settings::kTone3000ProxyApiBaseUrl;
constexpr const char* kJamFavoritesKey = settings::kJamFavorites;
constexpr const char* kJamSearchCacheKey = settings::kJamSearchCache;
constexpr const char* kJamApiKeySetting = settings::kJamYoutubeApiKey;

std::string Trim(std::string s)
{
    const auto isSpace = [](unsigned char c) { return std::isspace(c) != 0; };
    s.erase(s.begin(), std::find_if_not(s.begin(), s.end(), isSpace));
    s.erase(std::find_if_not(s.rbegin(), s.rend(), isSpace).base(), s.end());
    return s;
}

std::string StripTrailingSlash(std::string s)
{
    while (!s.empty() && s.back() == '/')
    {
        s.pop_back();
    }

    return s;
}

std::string UrlEncode(const std::string& value)
{
    std::ostringstream oss;
    oss << std::uppercase << std::hex;

    for (const unsigned char c : value)
    {
        if (std::isalnum(c) || c == '-' || c == '_' || c == '.' || c == '~')
        {
            oss << static_cast<char>(c);
        }
        else
        {
            oss << '%' << std::setw(2) << std::setfill('0') << static_cast<unsigned>(c);
        }
    }

    return oss.str();
}

nlohmann::json ParseJsonBody(const std::string& body)
{
    if (body.empty())
    {
        return nlohmann::json::object();
    }

    auto parsed = nlohmann::json::parse(body, nullptr, false);
    return parsed.is_discarded() ? nlohmann::json::object() : parsed;
}

std::string CanonicalTone3000Sort(const std::string& raw)
{
    std::string s = Trim(raw);
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

    if (s == "downloads" || s == "popular" || s == "most-downloaded" || s == "trending")
    {
        return "trending";
    }

    if (s == "newest" || s == "recent" || s == "latest")
    {
        return "newest";
    }

    if (s == "top" || s == "favorites" || s == "top-rated")
    {
        return "top";
    }

    if (s == "best-match" || s == "relevance" || s == "match")
    {
        return "best-match";
    }

    return s.empty() ? "trending" : s;
}
} // namespace

RemoteDiscoveryBackendService::RemoteDiscoveryBackendService(Callbacks callbacks,
                                                             std::shared_ptr<net::HttpTransport> transport)
    : mCallbacks(std::move(callbacks)), mTransport(std::move(transport))
{
}

RemoteDiscoveryBackendService::~RemoteDiscoveryBackendService()
{
    Shutdown();
}

void RemoteDiscoveryBackendService::Shutdown()
{
    mAlive->store(false, std::memory_order_release);

    // Before the member is cleared: a job still running reads it.
    if (mWorkers)
    {
        mWorkers->Stop();
    }

    mWorkers.reset();
}

void RemoteDiscoveryBackendService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("tone3000Action", [this](const nlohmann::json& msg) { HandleTone3000Action(msg); });
    registry.Register("jamBackingAction", [this](const nlohmann::json& msg) { HandleJamBackingAction(msg); });
}

void RemoteDiscoveryBackendService::EnsureWorkers()
{
    if (!mWorkers)
    {
        auto transport = mTransport ? mTransport : net::MakePlatformTransport();
        mWorkers = std::make_unique<net::HttpWorkers>(std::move(transport), 2);
    }
}

std::string RemoteDiscoveryBackendService::ReadStringSetting(const std::string& key) const
{
    if (!mCallbacks.readSetting)
    {
        return {};
    }

    if (const auto val = mCallbacks.readSetting(key); val && val->is_string())
    {
        return val->get<std::string>();
    }

    return {};
}

void RemoteDiscoveryBackendService::HandleTone3000Action(const nlohmann::json& msg)
{
    if (!msg.is_object())
    {
        return;
    }

    const std::string action = msg.value("action", "");
    const nlohmann::json requestId = msg.contains("requestId") ? msg["requestId"] : nlohmann::json();

    if (action.empty())
    {
        return;
    }

    std::string proxyBase = StripTrailingSlash(Trim(ReadStringSetting(kTone3000ProxyBaseKey)));

    if (proxyBase.empty())
    {
        proxyBase = kDefaultTone3000ProxyBase;
    }

    const std::string oauthToken = Trim(ReadStringSetting(controller_detail::kTone3000OAuthAccessTokenSettingKey));
    const std::string pubKey = mCallbacks.getTone3000PublishableKey ? Trim(mCallbacks.getTone3000PublishableKey()) : "";

    EnsureWorkers();
    auto alive = mAlive;
    auto workersPtr = mWorkers.get();
    nlohmann::json captured = msg;

    mWorkers->Run([this, alive, workersPtr, proxyBase, oauthToken, pubKey, action, requestId, captured]() {
        const auto fetchT3k = [&](const std::string& relPath, bool requireOAuth, const std::string& method = "GET") {
            net::HttpRequest req;
            req.method = method;
            req.timeoutMs = 20000;
            req.headers.emplace_back("Accept", "application/json");

            if (requireOAuth)
            {
                req.url = std::string(kTone3000DirectBase) + relPath;

                if (!oauthToken.empty())
                {
                    req.headers.emplace_back("Authorization", "Bearer " + oauthToken);
                }

                if (!pubKey.empty())
                {
                    req.headers.emplace_back("X-Publishable-Key", pubKey);
                }

                return workersPtr->Perform(req);
            }

            // Try proxy first; fallback to direct OAuth on 403/404 if signed in.
            req.url = proxyBase + relPath;
            auto res = workersPtr->Perform(req);

            if ((res.status == 403 || res.status == 404 || res.status == 0) && !oauthToken.empty())
            {
                req.url = std::string(kTone3000DirectBase) + relPath;
                req.headers.emplace_back("Authorization", "Bearer " + oauthToken);

                if (!pubKey.empty())
                {
                    req.headers.emplace_back("X-Publishable-Key", pubKey);
                }

                res = workersPtr->Perform(req);
            }

            return res;
        };

        nlohmann::json reply{
            {"type", "tone3000Result"},
            {"action", action},
            {"ok", false},
            {"status", 0},
        };

        if (!requestId.is_null())
        {
            reply["requestId"] = requestId;
        }

        if (action == "search" || action == "creatorTones")
        {
            const int page = std::max(1, captured.value("page", 1));
            const int pageSize = std::clamp(captured.value("pageSize", 24), 1, 60);
            const std::string query = Trim(captured.value("query", ""));
            const std::string gear = Trim(captured.value("gear", ""));
            const std::string platform = Trim(captured.value("platform", ""));
            const std::string creators = Trim(captured.value("creators", captured.value("username", "")));
            const std::string sort =
                CanonicalTone3000Sort(captured.value("sort", query.empty() ? "trending" : "best-match"));

            std::string path = "/tones/search?page=" + std::to_string(page) + "&page_size=" + std::to_string(pageSize) +
                               "&sort=" + UrlEncode(sort);

            if (!query.empty())
            {
                path += "&query=" + UrlEncode(query);
            }

            if (!gear.empty() && gear != "all")
            {
                path += "&gear=" + UrlEncode(gear);
            }

            if (!platform.empty() && platform != "all")
            {
                path += "&platform=" + UrlEncode(platform);
            }

            if (!creators.empty())
            {
                path += "&creators=" + UrlEncode(creators);
            }

            const auto res = fetchT3k(path, false);
            reply["status"] = res.status;
            reply["data"] = ParseJsonBody(res.body);
            reply["ok"] = res.status >= 200 && res.status < 300;

            if (!reply["ok"].get<bool>())
            {
                reply["error"] = res.error.empty() ? (Tr("common.http", {{"status", res.status}})) : res.error;
            }
        }
        else if (action == "discover")
        {
            const std::string gear = Trim(captured.value("gear", ""));
            const std::string trendPath =
                gear.empty() ? std::string("/tones/trending") : ("/tones/trending?gear=" + UrlEncode(gear));
            const auto trendRes = fetchT3k(trendPath, false);
            const auto creatorsRes = fetchT3k("/users?sort=downloads&page=1&page_size=12", false);
            reply["status"] = trendRes.status;
            reply["ok"] = trendRes.status >= 200 && trendRes.status < 300;
            reply["data"] = {
                {"trending", ParseJsonBody(trendRes.body)},
                {"creators", ParseJsonBody(creatorsRes.body)},
            };

            if (!reply["ok"].get<bool>())
            {
                reply["error"] =
                    trendRes.error.empty() ? (Tr("common.http", {{"status", trendRes.status}})) : trendRes.error;
            }
        }
        else if (action == "favorites")
        {
            const int page = std::max(1, captured.value("page", 1));
            const int pageSize = std::clamp(captured.value("pageSize", 24), 1, 60);
            const auto res = fetchT3k(
                "/tones/favorited?page=" + std::to_string(page) + "&page_size=" + std::to_string(pageSize), true);
            reply["status"] = res.status;
            reply["data"] = ParseJsonBody(res.body);
            reply["ok"] = res.status >= 200 && res.status < 300;

            if (!reply["ok"].get<bool>())
            {
                reply["error"] = oauthToken.empty()
                                     ? Tr("engine.signInToTone3000In")
                                     : (res.error.empty() ? (Tr("common.http", {{"status", res.status}})) : res.error);
            }
        }
        else if (action == "getToneModels")
        {
            const std::string toneId = Trim(captured.value("toneId", ""));
            const auto res = fetchT3k("/tones/" + UrlEncode(toneId), false);
            reply["toneId"] = toneId;
            reply["status"] = res.status;
            reply["data"] = ParseJsonBody(res.body);
            reply["ok"] = res.status >= 200 && res.status < 300;
        }
        else if (action == "similarTones")
        {
            const std::string toneId = Trim(captured.value("toneId", ""));
            const auto res = fetchT3k("/tones/" + UrlEncode(toneId) + "/similar", false);
            reply["toneId"] = toneId;
            reply["status"] = res.status;
            reply["data"] = ParseJsonBody(res.body);
            reply["ok"] = res.status >= 200 && res.status < 300;
        }
        else if (action == "toggleFavorite")
        {
            const std::string toneId = Trim(captured.value("toneId", ""));
            const bool favorited = captured.value("favorited", true);
            const auto res = fetchT3k("/tones/" + UrlEncode(toneId) + "/favorite", true, favorited ? "POST" : "DELETE");
            reply["toneId"] = toneId;
            reply["status"] = res.status;
            reply["data"] = ParseJsonBody(res.body);
            reply["ok"] = res.status >= 200 && res.status < 300;
        }
        else
        {
            reply["error"] = Tr("engine.unknownTone3000action", {{"action", action}});
        }

        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        auto finish = [this, alive, reply = std::move(reply)]() {
            if (alive->load(std::memory_order_acquire) && mCallbacks.sendToUI)
            {
                mCallbacks.sendToUI(reply.dump());
            }
        };

        if (mCallbacks.runOnMainThread)
        {
            mCallbacks.runOnMainThread(std::move(finish));
        }
        else
        {
            finish();
        }
    });
}

void RemoteDiscoveryBackendService::HandleJamBackingAction(const nlohmann::json& msg)
{
    if (!msg.is_object())
    {
        return;
    }

    const std::string action = msg.value("action", "");
    const nlohmann::json requestId = msg.contains("requestId") ? msg["requestId"] : nlohmann::json();

    if (action == "toggleFavorite" || action == "removeFavorite")
    {
        if (!mCallbacks.readSetting || !mCallbacks.writeSetting)
        {
            return;
        }

        const std::string videoId = Trim(msg.value("videoId", ""));

        if (videoId.empty())
        {
            return;
        }

        nlohmann::json favs = nlohmann::json::array();

        if (const auto stored = mCallbacks.readSetting(kJamFavoritesKey); stored && stored->is_array())
        {
            favs = *stored;
        }

        bool existed = false;
        nlohmann::json next = nlohmann::json::array();

        for (const auto& item : favs)
        {
            if (item.is_object() && item.value("videoId", "") == videoId)
            {
                existed = true;
                continue;
            }

            next.push_back(item);
        }

        if (action == "toggleFavorite" && !existed)
        {
            next.insert(next.begin(), nlohmann::json{
                                          {"videoId", videoId},
                                          {"title", Trim(msg.value("title", ""))},
                                          {"channelTitle", Trim(msg.value("channelTitle", msg.value("channel", "")))},
                                          {"thumbnailUrl", Trim(msg.value("thumbnailUrl", ""))},
                                      });
        }

        mCallbacks.writeSetting(kJamFavoritesKey, next);

        if (mCallbacks.sendToUI)
        {
            nlohmann::json reply{
                {"type", "jamBackingResult"},
                {"action", action},
                {"ok", true},
                {"favorites", std::move(next)},
            };

            if (!requestId.is_null())
            {
                reply["requestId"] = requestId;
            }

            mCallbacks.sendToUI(reply.dump());
        }

        return;
    }

    if (action != "search")
    {
        return;
    }

    const std::string query = Trim(msg.value("query", ""));
    const std::string pageToken = Trim(msg.value("pageToken", ""));
    std::string apiKey = Trim(ReadStringSetting(kJamApiKeySetting));

    if (apiKey.empty() && mCallbacks.getYouTubeApiKey)
    {
        apiKey = Trim(mCallbacks.getYouTubeApiKey());
    }

    EnsureWorkers();
    auto alive = mAlive;
    auto workersPtr = mWorkers.get();

    mWorkers->Run([this, alive, workersPtr, query, pageToken, apiKey, requestId]() {
        nlohmann::json reply{
            {"type", "jamBackingResult"},       {"action", "search"}, {"query", query}, {"ok", false},
            {"items", nlohmann::json::array()},
        };

        if (!requestId.is_null())
        {
            reply["requestId"] = requestId;
        }

        if (apiKey.empty())
        {
            reply["error"] = Tr("engine.youtubeApiKeyNotConfigured");
        }
        else if (!query.empty())
        {
            std::string url = std::string(links::kYoutubeSearchApi) +
                              "?part=snippet&type=video&videoEmbeddable=true&maxResults=16&q=" + UrlEncode(query) +
                              "&key=" + UrlEncode(apiKey);

            if (!pageToken.empty())
            {
                url += "&pageToken=" + UrlEncode(pageToken);
            }

            net::HttpRequest req;
            req.method = "GET";
            req.url = url;
            req.headers = {{"Accept", "application/json"}};
            req.timeoutMs = 15000;
            const auto res = workersPtr->Perform(req);
            reply["status"] = res.status;

            if (res.status >= 200 && res.status < 300)
            {
                const auto body = ParseJsonBody(res.body);
                nlohmann::json items = nlohmann::json::array();

                if (body.contains("items") && body["items"].is_array())
                {
                    for (const auto& raw : body["items"])
                    {
                        if (!raw.is_object())
                        {
                            continue;
                        }

                        const auto idObj = raw.value("id", nlohmann::json::object());
                        const auto snip = raw.value("snippet", nlohmann::json::object());
                        const std::string vid = idObj.value("videoId", "");

                        if (vid.empty())
                        {
                            continue;
                        }

                        std::string thumb;

                        if (snip.contains("thumbnails") && snip["thumbnails"].is_object())
                        {
                            for (const char* sz : {"medium", "high", "default"})
                            {
                                if (snip["thumbnails"].contains(sz) && snip["thumbnails"][sz].is_object())
                                {
                                    thumb = snip["thumbnails"][sz].value("url", "");

                                    if (!thumb.empty())
                                    {
                                        break;
                                    }
                                }
                            }
                        }

                        items.push_back({
                            {"videoId", vid},
                            {"title", snip.value("title", "")},
                            {"channelTitle", snip.value("channelTitle", "")},
                            {"thumbnailUrl", thumb},
                            {"publishedAt", snip.value("publishedAt", "")},
                        });
                    }
                }

                reply["ok"] = true;
                reply["items"] = std::move(items);
                reply["nextPageToken"] = body.value("nextPageToken", "");
            }
            else
            {
                reply["error"] = res.error.empty() ? (Tr("common.http", {{"status", res.status}})) : res.error;
            }
        }

        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        auto finish = [this, alive, reply = std::move(reply), query]() {
            if (!alive->load(std::memory_order_acquire))
            {
                return;
            }

            if (reply.value("ok", false) && !query.empty() && mCallbacks.writeSetting)
            {
                nlohmann::json cache = nlohmann::json::object();

                if (mCallbacks.readSetting)
                {
                    if (const auto existing = mCallbacks.readSetting(kJamSearchCacheKey);
                        existing && existing->is_object())
                    {
                        cache = *existing;
                    }
                }

                cache[query] = reply["items"];
                mCallbacks.writeSetting(kJamSearchCacheKey, cache);
            }

            if (mCallbacks.sendToUI)
            {
                mCallbacks.sendToUI(reply.dump());
            }
        };

        if (mCallbacks.runOnMainThread)
        {
            mCallbacks.runOnMainThread(std::move(finish));
        }
        else
        {
            finish();
        }
    });
}
} // namespace guitarfx
