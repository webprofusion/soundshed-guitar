#include "controller/ToneSharingBackendService.h"
#include "config/AppConfig.generated.h"

#include "MessageHandlerRegistry.h"
#include "i18n/Strings.h"

#include <miniz.h>

#include <algorithm>
#include <cctype>
#include <iomanip>
#include <sstream>

namespace guitarfx
{
namespace
{
constexpr const char* kDefaultApiBase = links::kSoundshedApi;
constexpr const char* kApiBaseSettingKey = settings::kToneSharingApiBaseUrl;
constexpr const char* kSessionSettingKey = settings::kToneSharingSessionId;
constexpr const char* kUserSettingKey = settings::kToneSharingUser;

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

std::string TextField(const nlohmann::json& object, const char* key)
{
    if (object.is_object())
    {
        if (const auto it = object.find(key); it != object.end() && it->is_string())
        {
            return it->get<std::string>();
        }
    }

    return {};
}

/// What a reply holds: the service wraps it as {"ok":true,"data":{...}}.
const nlohmann::json& ReplyData(const nlohmann::json& reply)
{
    if (reply.is_object())
    {
        if (const auto it = reply.find("data"); it != reply.end() && it->is_object())
        {
            return *it;
        }
    }

    return reply;
}

/// Why a request was refused. The service answers {"error":{"code","message"}}; a proxy in front
/// of it can answer with anything.
std::string RefusalText(const nlohmann::json& reply, const net::HttpResponse& response, const char* fallback)
{
    std::string text = TextField(reply, "error");

    if (text.empty() && reply.is_object() && reply.contains("error"))
    {
        text = TextField(reply["error"], "message");
    }

    if (text.empty())
    {
        text = response.error;
    }

    return text.empty() ? std::string(fallback) : text;
}

std::optional<nlohmann::json> ExtractPresetJsonFromZip(const std::string& zipBytes)
{
    if (zipBytes.size() < 4)
    {
        return std::nullopt;
    }

    // Some downloads may return raw preset JSON directly rather than a ZIP archive.
    if (static_cast<unsigned char>(zipBytes[0]) != 0x50 || static_cast<unsigned char>(zipBytes[1]) != 0x4b)
    {
        auto parsed = nlohmann::json::parse(zipBytes, nullptr, false);

        if (!parsed.is_discarded() && parsed.is_object())
        {
            return parsed;
        }

        return std::nullopt;
    }

    mz_zip_archive zip{};

    if (!mz_zip_reader_init_mem(&zip, zipBytes.data(), zipBytes.size(), 0))
    {
        return std::nullopt;
    }

    std::optional<nlohmann::json> result;
    const mz_uint count = mz_zip_reader_get_num_files(&zip);

    for (mz_uint i = 0; i < count; ++i)
    {
        mz_zip_archive_file_stat st{};

        if (!mz_zip_reader_file_stat(&zip, i, &st) || st.m_is_directory)
        {
            continue;
        }

        const std::string name(st.m_filename);
        const bool isPresetFile = name == "preset.json" || name == "presets.json" ||
                                  (name.size() > 12 && name.ends_with("/preset.json")) ||
                                  (name.size() > 13 && name.ends_with("/presets.json"));

        if (isPresetFile)
        {
            std::size_t outSize = 0;
            void* raw = mz_zip_reader_extract_to_heap(&zip, i, &outSize, 0);

            if (raw != nullptr)
            {
                const std::string text(static_cast<const char*>(raw), outSize);
                mz_free(raw);
                auto parsed = nlohmann::json::parse(text, nullptr, false);

                if (!parsed.is_discarded() && parsed.is_object())
                {
                    result = std::move(parsed);
                }
            }

            break;
        }
    }

    mz_zip_reader_end(&zip);
    return result;
}
} // namespace

ToneSharingBackendService::ToneSharingBackendService(Callbacks callbacks, std::shared_ptr<net::HttpTransport> transport)
    : mCallbacks(std::move(callbacks)), mTransport(std::move(transport))
{
}

ToneSharingBackendService::~ToneSharingBackendService()
{
    Shutdown();
}

void ToneSharingBackendService::Shutdown()
{
    mAlive->store(false, std::memory_order_release);
    mWorkers.reset();
}

void ToneSharingBackendService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("toneSharingAction", [this](const nlohmann::json& msg) { HandleAction(msg); });
}

void ToneSharingBackendService::EnsureWorkers()
{
    if (!mWorkers)
    {
        auto transport = mTransport ? mTransport : net::MakePlatformTransport();
        mWorkers = std::make_unique<net::HttpWorkers>(std::move(transport), 2);
    }
}

std::string ToneSharingBackendService::ReadStringSetting(const std::string& key) const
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

void ToneSharingBackendService::MaybeRotateSession(const std::string& newSessionId)
{
    const std::string trimmed = Trim(newSessionId);

    if (!trimmed.empty() && mCallbacks.writeSetting)
    {
        mCallbacks.writeSetting(kSessionSettingKey, trimmed);
    }
}

void ToneSharingBackendService::HandleAction(const nlohmann::json& msg)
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

    std::string apiBase = StripTrailingSlash(Trim(ReadStringSetting(kApiBaseSettingKey)));

    if (apiBase.empty())
    {
        apiBase = kDefaultApiBase;
    }

    const std::string sessionId = Trim(ReadStringSetting(kSessionSettingKey));
    EnsureWorkers();

    auto alive = mAlive;
    auto workersPtr = mWorkers.get();
    nlohmann::json capturedMsg = msg;

    mWorkers->Run([this, alive, workersPtr, apiBase, sessionId, action, requestId, capturedMsg]() {
        const auto makeHeaders = [&](bool jsonBody) {
            std::vector<std::pair<std::string, std::string>> h = {{"Accept", "application/json"}};

            if (jsonBody)
            {
                h.emplace_back("Content-Type", "application/json");
            }

            if (!sessionId.empty())
            {
                h.emplace_back("x-session-id", sessionId);
            }

            return h;
        };

        auto readSessionHeader = [](const net::HttpResponse& response) {
            if (auto sid = response.Header("x-session-id"); !sid.empty())
            {
                return sid;
            }

            return response.Header("x-soundshed-session");
        };

        auto doReq = [&](const std::string& method, const std::string& path, const std::string& body = {},
                         bool jsonBody = false) {
            net::HttpRequest req;
            req.method = method;
            req.url = (path.rfind("http://", 0) == 0 || path.rfind("https://", 0) == 0) ? path : (apiBase + path);
            req.headers = makeHeaders(jsonBody);
            req.body = body;
            req.timeoutMs = 20000;
            return workersPtr->Perform(req);
        };

        nlohmann::json result{
            {"type", "toneSharingResult"},
            {"action", action},
            {"ok", false},
            {"status", 0},
        };

        if (!requestId.is_null())
        {
            result["requestId"] = requestId;
        }

        std::string rotatedSession;
        std::optional<nlohmann::json> newSessionToPersist;
        std::optional<nlohmann::json> newUserToPersist;
        bool clearAuth = false;

        if (action == "fetchFeed")
        {
            const std::string section = capturedMsg.value("section", "items");
            const std::string query = Trim(capturedMsg.value("query", ""));
            const std::string tag = Trim(capturedMsg.value("tag", ""));
            const std::string sort = Trim(capturedMsg.value("sort", "newest"));
            const int page = std::max(1, capturedMsg.value("page", 1));
            const int pageSize = std::clamp(capturedMsg.value("pageSize", 24), 1, 100);

            std::string path;

            if (section == "home")
            {
                path = "/home";
            }
            else if (section == "packs")
            {
                path = "/packs?page=" + std::to_string(page) + "&pageSize=" + std::to_string(pageSize);
            }
            else if (section == "mine")
            {
                path = "/items/me/list?page=" + std::to_string(page) + "&pageSize=" + std::to_string(pageSize);
            }
            else if (section == "pending")
            {
                path = "/items/pending/list?page=" + std::to_string(page) + "&pageSize=" + std::to_string(pageSize);
            }
            else
            {
                path = "/items?page=" + std::to_string(page) + "&pageSize=" + std::to_string(pageSize);
            }

            // The packs come a page at a time, without a search.
            if (section != "home" && section != "packs")
            {
                if (!query.empty())
                {
                    path += "&q=" + UrlEncode(query);
                }

                if (!tag.empty())
                {
                    path += "&tag=" + UrlEncode(tag);
                }

                if (!sort.empty())
                {
                    path += "&sort=" + UrlEncode(sort);
                }
            }

            const auto res = doReq("GET", path);
            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            result["section"] = section;

            if (res.status >= 200 && res.status < 300)
            {
                result["ok"] = true;
                result["data"] = ParseJsonBody(res.body);
            }
            else
            {
                result["error"] = res.error.empty() ? (Tr("common.http", {{"status", res.status}})) : res.error;
            }
        }
        else if (action == "authRequestCode")
        {
            const std::string email = Trim(capturedMsg.value("email", ""));
            const auto res = doReq("POST", "/auth/start", nlohmann::json{{"email", email}}.dump(), true);
            result["status"] = res.status;
            result["ok"] = res.status >= 200 && res.status < 300;
            result["data"] = ParseJsonBody(res.body);

            if (!result["ok"].get<bool>())
            {
                result["error"] = RefusalText(result["data"], res, "Code request failed");
            }
        }
        else if (action == "authVerify")
        {
            const nlohmann::json body{
                {"email", Trim(capturedMsg.value("email", ""))},
                {"code", Trim(capturedMsg.value("code", ""))},
            };
            const auto res = doReq("POST", "/auth/verify", body.dump(), true);
            result["status"] = res.status;
            const auto data = ParseJsonBody(res.body);
            result["data"] = data;

            if (res.status >= 200 && res.status < 300)
            {
                result["ok"] = true;
                const nlohmann::json& account = ReplyData(data);
                std::string sid = TextField(account, "sessionId");

                if (sid.empty())
                {
                    sid = readSessionHeader(res);
                }

                if (!sid.empty())
                {
                    newSessionToPersist = sid;
                }

                if (account.contains("user") && account["user"].is_object())
                {
                    newUserToPersist = account["user"];
                }
            }
            else
            {
                result["error"] = RefusalText(data, res, "Verification failed");
            }
        }
        else if (action == "authSignOut")
        {
            const auto res = doReq("POST", "/auth/logout", "{}", true);
            result["status"] = res.status;
            result["ok"] = true;
            clearAuth = true;
        }
        else if (action == "getProfile" || action == "updateProfile")
        {
            const bool isUpdate = action == "updateProfile";
            const auto payload = capturedMsg.contains("profile") && capturedMsg["profile"].is_object()
                                     ? capturedMsg["profile"]
                                     : nlohmann::json::object();
            const auto res =
                isUpdate ? doReq("PATCH", "/auth/profile", payload.dump(), true) : doReq("GET", "/auth/me");
            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            const auto data = ParseJsonBody(res.body);
            result["data"] = data;
            result["ok"] = res.status >= 200 && res.status < 300;

            const nlohmann::json& account = ReplyData(data);

            if (result["ok"].get<bool>() && account.contains("user") && account["user"].is_object())
            {
                newUserToPersist = account["user"];
            }
            else if (!result["ok"].get<bool>())
            {
                result["error"] = RefusalText(data, res, "Profile request failed");
            }
        }
        else if (action == "getConsent" || action == "acceptConsent")
        {
            const bool isAccept = action == "acceptConsent";
            const nlohmann::json accepted{{"version", capturedMsg.value("version", 1)}};
            const auto res = isAccept ? doReq("POST", "/share-consent/accept", accepted.dump(), true)
                                      : doReq("GET", "/share-consent/status");
            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            result["data"] = ParseJsonBody(res.body);
            result["ok"] = res.status >= 200 && res.status < 300;

            if (!result["ok"].get<bool>())
            {
                result["error"] = RefusalText(result["data"], res, "Consent request failed");
            }
        }
        else if (action == "fetchItemDetail")
        {
            const std::string itemId = Trim(capturedMsg.value("itemId", ""));
            const auto res = doReq("GET", "/items/" + UrlEncode(itemId));
            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            result["itemId"] = itemId;

            if (res.status >= 200 && res.status < 300)
            {
                auto data = ParseJsonBody(res.body);
                const auto dlRes = doReq("GET", "/items/" + UrlEncode(itemId) + "/download?variant=public");

                if (dlRes.status >= 200 && dlRes.status < 300)
                {
                    if (const auto presetJson = ExtractPresetJsonFromZip(dlRes.body))
                    {
                        data["parsedPreset"] = *presetJson;
                    }
                }

                result["ok"] = true;
                result["data"] = std::move(data);
            }
            else
            {
                result["error"] = res.error.empty() ? (Tr("common.http", {{"status", res.status}})) : res.error;
            }
        }
        else if (action == "fetchPackDetail")
        {
            const std::string packId = Trim(capturedMsg.value("packId", ""));
            const auto res = doReq("GET", "/packs/" + UrlEncode(packId));
            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            result["packId"] = packId;
            result["data"] = ParseJsonBody(res.body);
            result["ok"] = res.status >= 200 && res.status < 300;
        }
        else if (action == "savePack" || action == "deletePack" || action == "publishPack")
        {
            std::string packId = Trim(capturedMsg.value("packId", ""));
            const auto body =
                capturedMsg.contains("pack") && capturedMsg["pack"].is_object() ? capturedMsg["pack"].dump() : "{}";
            net::HttpResponse res;

            // A pack that is not on the service yet is made before it is published.
            const bool createFirst = action == "publishPack" && packId.empty();

            if (createFirst)
            {
                res = doReq("POST", "/packs", body, true);
                const auto created = ParseJsonBody(res.body);
                const nlohmann::json& reply = ReplyData(created);
                packId = reply.is_object() && reply.contains("pack") ? TextField(reply["pack"], "id") : std::string{};
                result["packId"] = packId;
            }

            if (action == "deletePack")
            {
                res = doReq("DELETE", "/packs/" + UrlEncode(packId));
            }
            else if (action == "publishPack")
            {
                if (!packId.empty())
                {
                    res = doReq("POST", "/packs/" + UrlEncode(packId) + "/publish", "{}", true);
                }
            }
            else
            {
                res = packId.empty() ? doReq("POST", "/packs", body, true)
                                     : doReq("PATCH", "/packs/" + UrlEncode(packId), body, true);
            }

            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            result["data"] = ParseJsonBody(res.body);
            result["ok"] = res.status >= 200 && res.status < 300 && !(createFirst && packId.empty());

            if (!result["ok"].get<bool>())
            {
                result["error"] = RefusalText(result["data"], res, "Pack request failed");
            }
        }
        else if (action == "toggleFavorite" || action == "rateItem")
        {
            const std::string itemId = Trim(capturedMsg.value("itemId", ""));
            const std::string path = "/items/" + UrlEncode(itemId);
            net::HttpResponse res;

            if (action == "toggleFavorite")
            {
                res = doReq(capturedMsg.value("favorite", true) ? "PUT" : "DELETE", path + "/favorite");
            }
            else if (const int rating = capturedMsg.value("rating", 0); rating > 0)
            {
                res = doReq("PUT", path + "/rating", nlohmann::json{{"rating", rating}}.dump(), true);
            }
            else
            {
                res = doReq("DELETE", path + "/rating");
            }

            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            result["itemId"] = itemId;
            result["data"] = ParseJsonBody(res.body);
            result["ok"] = res.status >= 200 && res.status < 300;
        }
        else if (action == "adminModerate")
        {
            const std::string kind = capturedMsg.value("kind", "item");
            const std::string id = Trim(capturedMsg.value("id", ""));
            const std::string decision = capturedMsg.value("decision", "");
            const std::string prefix = kind == "pack" ? "/packs/" : "/items/";
            net::HttpResponse res;

            if (decision == "delete")
            {
                res = doReq("DELETE", prefix + UrlEncode(id));
            }
            else if (decision == "edit" && capturedMsg.contains("patch"))
            {
                res = doReq("PATCH", prefix + UrlEncode(id), capturedMsg["patch"].dump(), true);
            }
            else
            {
                nlohmann::json body{{"action", decision}, {"notifyAuthor", capturedMsg.value("notifyAuthor", true)}};

                if (capturedMsg.contains("reason"))
                {
                    body["notes"] = capturedMsg["reason"];
                }

                res = doReq("POST", prefix + UrlEncode(id) + "/moderate", body.dump(), true);
            }

            rotatedSession = readSessionHeader(res);
            result["status"] = res.status;
            result["data"] = ParseJsonBody(res.body);
            result["ok"] = res.status >= 200 && res.status < 300;
        }
        else
        {
            result["error"] = Tr("engine.unknownTonesharingaction", {{"action", action}});
        }

        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        auto finish = [this, alive, result = std::move(result), rotatedSession = std::move(rotatedSession),
                       newSessionToPersist = std::move(newSessionToPersist),
                       newUserToPersist = std::move(newUserToPersist), clearAuth]() {
            if (!alive->load(std::memory_order_acquire))
            {
                return;
            }

            if (clearAuth && mCallbacks.writeSetting)
            {
                mCallbacks.writeSetting(kSessionSettingKey, nullptr);
                mCallbacks.writeSetting(kUserSettingKey, nullptr);
            }
            else
            {
                if (newSessionToPersist && mCallbacks.writeSetting)
                {
                    mCallbacks.writeSetting(kSessionSettingKey, *newSessionToPersist);
                }
                else
                {
                    MaybeRotateSession(rotatedSession);
                }

                if (newUserToPersist && mCallbacks.writeSetting)
                {
                    mCallbacks.writeSetting(kUserSettingKey, *newUserToPersist);
                }
            }

            if (mCallbacks.sendToUI)
            {
                mCallbacks.sendToUI(result.dump());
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
