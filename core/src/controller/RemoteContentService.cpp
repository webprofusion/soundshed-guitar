#include "controller/RemoteContentService.h"
#include "config/AppConfig.generated.h"

#include "MessageHandlerRegistry.h"
#include "controller/internal/SettingsKeys.h"
#include "util/Base64.h"
#include "i18n/Strings.h"

#include <miniz.h>

#include <algorithm>
#include <array>
#include <cctype>
#include <random>
#include <sstream>
#include <iomanip>

namespace guitarfx
{
namespace
{
constexpr const char* kDefaultApiBaseUrl = links::kSoundshedApi;
constexpr const char* kDefaultTone3000ProxyBase = links::kSoundshedTone3000Proxy;
constexpr const char* kTone3000OfficialPrefix = links::kTone3000Api;
constexpr const char* kTone3000OfficialAltPrefix = "https://tone3000.com/api/v1";
constexpr const char* kUpdateCheckEnabledKey = settings::kAppUpdateCheckEnabled;
constexpr const char* kInstanceIdKey = settings::kAppInstanceId;
constexpr const char* kToneSharingSessionKey = settings::kToneSharingSessionId;
constexpr const char* kTone3000ProxyBaseKey = settings::kTone3000ProxyApiBaseUrl;

std::string Trim(std::string s)
{
    const auto isSpace = [](unsigned char ch) { return std::isspace(ch) != 0; };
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

std::string GenerateUuidV4()
{
    std::random_device rd;
    std::mt19937_64 gen(rd());
    std::uniform_int_distribution<std::uint32_t> dist(0, 255);
    std::array<std::uint8_t, 16> b{};

    for (auto& v : b)
    {
        v = static_cast<std::uint8_t>(dist(gen));
    }

    b[6] = static_cast<std::uint8_t>((b[6] & 0x0Fu) | 0x40u);
    b[8] = static_cast<std::uint8_t>((b[8] & 0x3Fu) | 0x80u);

    std::ostringstream oss;
    oss << std::hex << std::setfill('0');

    for (std::size_t i = 0; i < b.size(); ++i)
    {
        if (i == 4 || i == 6 || i == 8 || i == 10)
        {
            oss << '-';
        }

        oss << std::setw(2) << static_cast<unsigned>(b[i]);
    }

    return oss.str();
}

struct Semver
{
    int major = 0;
    int minor = 0;
    int patch = 0;
    bool valid = false;
};

Semver ParseSemver(const std::string& raw)
{
    Semver out;
    std::size_t i = 0;

    while (i < raw.size() && !std::isdigit(static_cast<unsigned char>(raw[i])))
    {
        ++i;
    }

    if (i >= raw.size())
    {
        return out;
    }

    int parts[3] = {0, 0, 0};
    int count = 0;

    while (i < raw.size() && count < 3)
    {
        if (!std::isdigit(static_cast<unsigned char>(raw[i])))
        {
            break;
        }

        int val = 0;

        while (i < raw.size() && std::isdigit(static_cast<unsigned char>(raw[i])))
        {
            val = val * 10 + (raw[i] - '0');
            ++i;
        }

        parts[count++] = val;

        if (i < raw.size() && raw[i] == '.')
        {
            ++i;
        }
        else
        {
            break;
        }
    }

    if (count > 0)
    {
        out.major = parts[0];
        out.minor = parts[1];
        out.patch = parts[2];
        out.valid = true;
    }

    return out;
}

bool IsVersionNewer(const std::string& candidate, const std::string& current)
{
    const auto a = ParseSemver(candidate);
    const auto b = ParseSemver(current);

    if (!a.valid || !b.valid)
    {
        return false;
    }

    if (a.major != b.major)
    {
        return a.major > b.major;
    }

    if (a.minor != b.minor)
    {
        return a.minor > b.minor;
    }

    return a.patch > b.patch;
}

bool IsZipBytes(const std::string& bytes)
{
    return bytes.size() >= 4 && static_cast<unsigned char>(bytes[0]) == 0x50 &&
           static_cast<unsigned char>(bytes[1]) == 0x4B && static_cast<unsigned char>(bytes[2]) == 0x03 &&
           static_cast<unsigned char>(bytes[3]) == 0x04;
}

/// Wraps a bare preset JSON payload into a valid `.soundshed.preset` ZIP containing `preset.json`.
std::vector<std::uint8_t> EnsureArchiveZipBytes(const std::string& rawBody)
{
    if (IsZipBytes(rawBody))
    {
        return std::vector<std::uint8_t>(rawBody.begin(), rawBody.end());
    }

    // Wrap bare preset JSON as { formatVersion: 1, preset, resources: [], blends: [] }
    std::string presetJsonText;
    try
    {
        auto parsed = nlohmann::json::parse(rawBody);

        if (parsed.is_object() && (parsed.contains("preset") || parsed.contains("presets")))
        {
            presetJsonText = parsed.dump();
        }
        else
        {
            nlohmann::json envelope = {
                {"formatVersion", 1},
                {"preset", std::move(parsed)},
                {"resources", nlohmann::json::array()},
                {"blends", nlohmann::json::array()},
            };
            presetJsonText = envelope.dump();
        }
    }
    catch (...)
    {
        return {};
    }

    mz_zip_archive zip{};

    if (!mz_zip_writer_init_heap(&zip, 0, presetJsonText.size() + 256))
    {
        return {};
    }

    const mz_bool added = mz_zip_writer_add_mem(&zip, "preset.json", presetJsonText.data(), presetJsonText.size(),
                                                MZ_DEFAULT_COMPRESSION);
    void* buf = nullptr;
    std::size_t size = 0;
    const mz_bool finalized = added && mz_zip_writer_finalize_heap_archive(&zip, &buf, &size);
    mz_zip_writer_end(&zip);

    std::vector<std::uint8_t> out;

    if (finalized && buf != nullptr && size > 0)
    {
        const auto* ptr = static_cast<const std::uint8_t*>(buf);
        out.assign(ptr, ptr + size);
    }

    if (buf != nullptr)
    {
        mz_free(buf);
    }

    return out;
}

std::string NormalizeTone3000Url(const std::string& url, const std::string& proxyBase)
{
    const std::string cleanProxy =
        StripTrailingSlash(proxyBase.empty() ? std::string(kDefaultTone3000ProxyBase) : proxyBase);

    for (const char* prefix : {kTone3000OfficialPrefix, kTone3000OfficialAltPrefix})
    {
        const std::string p(prefix);

        if (url.rfind(p, 0) == 0)
        {
            return cleanProxy + url.substr(p.size());
        }
    }

    return url;
}
} // namespace

RemoteContentService::RemoteContentService(Callbacks callbacks, std::shared_ptr<net::HttpTransport> transport)
    : mCallbacks(std::move(callbacks)), mTransport(std::move(transport))
{
}

RemoteContentService::~RemoteContentService()
{
    Shutdown();
}

void RemoteContentService::Shutdown()
{
    if (mAlive)
    {
        mAlive->store(false, std::memory_order_release);
    }

    mWorkers.reset();
}

void RemoteContentService::EnsureWorkers()
{
    if (!mWorkers)
    {
        auto transport = mTransport ? mTransport : net::MakePlatformTransport();
        mWorkers = std::make_unique<net::HttpWorkers>(std::move(transport), 4);
    }
}

std::string RemoteContentService::ReadStringSetting(const std::string& key) const
{
    if (!mCallbacks.readSetting)
    {
        return {};
    }

    const auto val = mCallbacks.readSetting(key);

    if (!val || !val->is_string())
    {
        return {};
    }

    return Trim(val->get<std::string>());
}

bool RemoteContentService::ReadBoolSetting(const std::string& key, bool fallback) const
{
    if (!mCallbacks.readSetting)
    {
        return fallback;
    }

    const auto val = mCallbacks.readSetting(key);

    if (!val)
    {
        return fallback;
    }

    if (val->is_boolean())
    {
        return val->get<bool>();
    }

    if (val->is_string())
    {
        return val->get<std::string>() == "true";
    }

    return fallback;
}

void RemoteContentService::MaybeRotateSession(const std::string& newSessionId)
{
    const std::string trimmed = Trim(newSessionId);

    if (trimmed.empty() || !mCallbacks.runOnMainThread || !mCallbacks.writeSetting)
    {
        return;
    }

    auto alive = mAlive;
    mCallbacks.runOnMainThread([this, alive, trimmed]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        mCallbacks.writeSetting(kToneSharingSessionKey, trimmed);
    });
}

void RemoteContentService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("checkForUpdates", [this](const nlohmann::json& msg) { HandleCheckForUpdates(msg); });
    registry.Register("previewCommunityItem", [this](const nlohmann::json& msg) { HandlePreviewCommunityItem(msg); });
    registry.Register("installCommunityItem", [this](const nlohmann::json& msg) { HandleInstallCommunityItem(msg); });
    registry.Register("installCommunityPack", [this](const nlohmann::json& msg) { HandleInstallCommunityPack(msg); });
}

void RemoteContentService::HandleCheckForUpdates(const nlohmann::json& msg)
{
    const bool force = msg.value("force", false);

    if (!force && !ReadBoolSetting(kUpdateCheckEnabledKey, true))
    {
        return;
    }

    const std::string currentVersion = mCallbacks.getAppVersion ? Trim(mCallbacks.getAppVersion()) : std::string();

    if (currentVersion.empty())
    {
        return;
    }

    std::string instanceId = ReadStringSetting(kInstanceIdKey);

    if (instanceId.empty())
    {
        instanceId = GenerateUuidV4();

        if (mCallbacks.writeSetting)
        {
            mCallbacks.writeSetting(kInstanceIdKey, instanceId);
        }
    }

    const std::string os = mCallbacks.getOsName ? mCallbacks.getOsName() : "Unknown";
    const std::string cpu = mCallbacks.getCpuArch ? mCallbacks.getCpuArch() : "x64";
    const bool isStandalone = mCallbacks.isStandalone ? mCallbacks.isStandalone() : false;

    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run([this, alive, currentVersion, os, cpu, isStandalone, instanceId, force]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        net::HttpRequest req;
        req.method = "POST";
        req.url = std::string(kDefaultApiBaseUrl) + "/app/updatecheck";
        req.headers.emplace_back("Content-Type", "application/json");
        req.timeoutMs = 12000;
        req.body =
            nlohmann::json{
                {"current_version", currentVersion}, {"os", os}, {"cpu", cpu}, {"is_standalone", isStandalone},
                {"instance_id", instanceId},
            }
                .dump();

        const auto res = mWorkers->Perform(req);

        if (!alive->load(std::memory_order_acquire) || res.cancelled)
        {
            return;
        }

        nlohmann::json out = {
            {"type", "updateCheckResult"},
            {"checked", true},
            {"force", force},
            {"available", false},
            {"currentVersion", currentVersion},
            {"latestVersion", ""},
            {"downloadUrl", ""},
            {"releaseNotes", ""},
            {"error", ""},
        };

        if (res.status < 200 || res.status >= 300)
        {
            out["error"] = res.error.empty() ? (Tr("common.http", {{"status", res.status}})) : res.error;
        }
        else
        {
            try
            {
                const auto body = nlohmann::json::parse(res.body);

                if (body.value("ok", false) && body.contains("data") && body["data"].is_object())
                {
                    const auto& d = body["data"];
                    const std::string latest = d.value("latest_version", "");
                    const bool newer = !latest.empty() && IsVersionNewer(latest, currentVersion);
                    out["available"] = newer;
                    out["latestVersion"] = latest;
                    out["downloadUrl"] = d.value("download_url", "");
                    out["releaseNotes"] = d.value("release_notes", "");
                }
            }
            catch (...)
            {
                out["error"] = Tr("engine.invalidUpdateResponse");
            }
        }

        if (mCallbacks.runOnMainThread && mCallbacks.sendToUI)
        {
            std::string dumped = out.dump();
            mCallbacks.runOnMainThread([this, alive, dumped = std::move(dumped)]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.sendToUI(dumped);
                }
            });
        }
    });
}

void RemoteContentService::HandlePreviewCommunityItem(const nlohmann::json& msg)
{
    const std::string itemId = Trim(msg.contains("itemId") ? msg.value("itemId", "") : msg.value("id", ""));
    const std::string title = msg.value("title", itemId);
    const std::string reqId = msg.value("requestId", "tone-preview-" + std::to_string(mNextReqId.fetch_add(1)));

    if (itemId.empty())
    {
        return;
    }

    const std::string sessionId = ReadStringSetting(kToneSharingSessionKey);
    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run([this, alive, itemId, title, reqId, sessionId]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        net::HttpRequest req;
        req.method = "GET";
        req.url = std::string(kDefaultApiBaseUrl) + "/items/" + itemId + "/download";
        req.timeoutMs = 20000;

        if (!sessionId.empty())
        {
            req.headers.emplace_back("x-session-id", sessionId);
        }

        auto res = mWorkers->Perform(req);

        if (res.status == 401 && !sessionId.empty())
        {
            req.headers.clear();
            res = mWorkers->Perform(req);
        }

        if (!alive->load(std::memory_order_acquire) || res.cancelled)
        {
            return;
        }

        MaybeRotateSession(res.Header("x-session-id"));

        auto failOnMain = [this, alive, reqId, itemId](const std::string& detail) {
            if (!mCallbacks.runOnMainThread || !mCallbacks.sendToUI)
            {
                return;
            }

            const std::string dumped =
                nlohmann::json{
                    {"type", "presetArchivePreviewFailed"},  {"requestId", reqId}, {"itemId", itemId},
                    {"message", Tr("common.previewFailed")}, {"detail", detail},
                }
                    .dump();
            mCallbacks.runOnMainThread([this, alive, dumped]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.sendToUI(dumped);
                }
            });
        };

        if (res.status < 200 || res.status >= 300)
        {
            failOnMain(res.error.empty() ? (Tr("engine.downloadFailedHttp", {{"status", res.status}})) : res.error);
            return;
        }

        const auto zipBytes = EnsureArchiveZipBytes(res.body);

        if (zipBytes.empty())
        {
            failOnMain(Tr("engine.downloadedItemWasNotA"));
            return;
        }

        nlohmann::json archivePayload = {
            {"type", "previewPresetArchive"},
            {"requestId", reqId},
            {"itemId", itemId},
            {"presetId", "preview-" + itemId},
            {"title", title},
            {"data", util::EncodeBase64(zipBytes)},
            {"fetchedResources", nlohmann::json::array()},
        };

        if (mCallbacks.runOnMainThread && mCallbacks.previewPresetArchive)
        {
            mCallbacks.runOnMainThread([this, alive, archivePayload = std::move(archivePayload)]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.previewPresetArchive(archivePayload);
                }
            });
        }
    });
}

void RemoteContentService::HandleInstallCommunityItem(const nlohmann::json& msg)
{
    const std::string itemId = Trim(msg.contains("itemId") ? msg.value("itemId", "") : msg.value("id", ""));
    const std::string title = msg.value("title", itemId);
    const std::string reqId = msg.value("requestId", "tone-install-" + std::to_string(mNextReqId.fetch_add(1)));

    if (itemId.empty())
    {
        return;
    }

    const std::string sessionId = ReadStringSetting(kToneSharingSessionKey);
    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run([this, alive, itemId, title, reqId, sessionId]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        const std::string entryId = "tone-sharing-api:item:" + itemId;
        net::HttpRequest req;
        req.method = "GET";
        req.url = std::string(kDefaultApiBaseUrl) + "/items/" + itemId + "/download";
        req.timeoutMs = 20000;

        if (!sessionId.empty())
        {
            req.headers.emplace_back("x-session-id", sessionId);
        }

        auto res = mWorkers->Perform(req);

        if (res.status == 401 && !sessionId.empty())
        {
            req.headers.clear();
            res = mWorkers->Perform(req);
        }

        if (!alive->load(std::memory_order_acquire) || res.cancelled)
        {
            return;
        }

        MaybeRotateSession(res.Header("x-session-id"));

        auto failOnMain = [this, alive, reqId, entryId](const std::string& detail) {
            if (!mCallbacks.runOnMainThread || !mCallbacks.sendToUI)
            {
                return;
            }

            const std::string dumped =
                nlohmann::json{
                    {"type", "presetArchivesInstallFailed"},      {"requestId", reqId}, {"entryId", entryId},
                    {"message", Tr("toneSharing.installFailed")}, {"detail", detail},
                }
                    .dump();
            mCallbacks.runOnMainThread([this, alive, dumped]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.sendToUI(dumped);
                }
            });
        };

        if (res.status < 200 || res.status >= 300)
        {
            failOnMain(res.error.empty() ? (Tr("engine.downloadFailedHttp", {{"status", res.status}})) : res.error);
            return;
        }

        const auto zipBytes = EnsureArchiveZipBytes(res.body);

        if (zipBytes.empty())
        {
            failOnMain(Tr("engine.downloadedItemWasNotA"));
            return;
        }

        nlohmann::json installPayload = {
            {"type", "installPresetArchives"},
            {"requestId", reqId},
            {"entry",
             {
                 {"id", entryId},
                 {"title", title},
                 {"source", "toneSharingApi"},
             }},
            {"archives", nlohmann::json::array({
                             {{"title", title}, {"data", util::EncodeBase64(zipBytes)}, {"itemId", itemId}},
                         })},
            {"allowMissingRemote", true},
            {"fetchedResources", nlohmann::json::array()},
        };

        if (mCallbacks.runOnMainThread && mCallbacks.installPresetArchives)
        {
            mCallbacks.runOnMainThread([this, alive, installPayload = std::move(installPayload)]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.installPresetArchives(installPayload);
                }
            });
        }
    });
}

void RemoteContentService::HandleInstallCommunityPack(const nlohmann::json& msg)
{
    const std::string packId = Trim(msg.contains("packId") ? msg.value("packId", "") : msg.value("id", ""));
    const std::string title = msg.value("title", packId);
    const std::string reqId = msg.value("requestId", "tone-pack-install-" + std::to_string(mNextReqId.fetch_add(1)));

    if (packId.empty())
    {
        return;
    }

    const std::string sessionId = ReadStringSetting(kToneSharingSessionKey);
    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run([this, alive, packId, title, reqId, sessionId]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        const std::string entryId = "tone-sharing-api:" + packId;
        auto doGet = [&](const std::string& url) {
            net::HttpRequest req;
            req.method = "GET";
            req.url = url;
            req.timeoutMs = 25000;

            if (!sessionId.empty())
            {
                req.headers.emplace_back("x-session-id", sessionId);
            }

            auto res = mWorkers->Perform(req);

            if (res.status == 401 && !sessionId.empty())
            {
                req.headers.clear();
                res = mWorkers->Perform(req);
            }

            MaybeRotateSession(res.Header("x-session-id"));
            return res;
        };

        auto failOnMain = [this, alive, reqId, entryId](const std::string& detail) {
            if (!mCallbacks.runOnMainThread || !mCallbacks.sendToUI)
            {
                return;
            }

            const std::string dumped =
                nlohmann::json{
                    {"type", "presetArchivesInstallFailed"},     {"requestId", reqId}, {"entryId", entryId},
                    {"message", Tr("engine.packInstallFailed")}, {"detail", detail},
                }
                    .dump();
            mCallbacks.runOnMainThread([this, alive, dumped]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.sendToUI(dumped);
                }
            });
        };

        nlohmann::json archives = nlohmann::json::array();
        const auto packRes = doGet(std::string(kDefaultApiBaseUrl) + "/packs/" + packId + "/download");

        if (!alive->load(std::memory_order_acquire) || packRes.cancelled)
        {
            return;
        }

        if (packRes.status >= 200 && packRes.status < 300)
        {
            const auto zipBytes = EnsureArchiveZipBytes(packRes.body);

            if (!zipBytes.empty())
            {
                archives.push_back({{"title", title}, {"data", util::EncodeBase64(zipBytes)}});
            }
        }
        else if (packRes.status == 409)
        {
            // Pack has no single combined archive — fetch pack manifest and download each item in sort order.
            const auto metaRes = doGet(std::string(kDefaultApiBaseUrl) + "/packs/" + packId);

            if (!alive->load(std::memory_order_acquire) || metaRes.cancelled)
            {
                return;
            }

            if (metaRes.status < 200 || metaRes.status >= 300)
            {
                failOnMain(Tr("engine.failedToLoadPackDetails", {{"status", metaRes.status}}));
                return;
            }

            try
            {
                const auto parsed = nlohmann::json::parse(metaRes.body);
                const auto& data = parsed.contains("data") ? parsed["data"] : parsed;
                struct ItemRef
                {
                    std::string id;
                    std::string title;
                    int order = 0;
                };
                std::vector<ItemRef> items;

                if (data.contains("items") && data["items"].is_array())
                {
                    for (const auto& it : data["items"])
                    {
                        const std::string iid = it.value("itemId", it.value("id", ""));

                        if (!iid.empty())
                        {
                            items.push_back({iid, it.value("title", iid), it.value("sortOrder", 0)});
                        }
                    }
                }

                std::sort(items.begin(), items.end(),
                          [](const ItemRef& a, const ItemRef& b) { return a.order < b.order; });

                for (const auto& it : items)
                {
                    if (!alive->load(std::memory_order_acquire))
                    {
                        return;
                    }

                    const auto itemRes = doGet(std::string(kDefaultApiBaseUrl) + "/items/" + it.id + "/download");

                    if (itemRes.status >= 200 && itemRes.status < 300)
                    {
                        const auto zb = EnsureArchiveZipBytes(itemRes.body);

                        if (!zb.empty())
                        {
                            archives.push_back(
                                {{"title", it.title}, {"data", util::EncodeBase64(zb)}, {"itemId", it.id}});
                        }
                    }
                }
            }
            catch (...)
            {
                failOnMain(Tr("engine.invalidPackMetadataResponse"));
                return;
            }
        }
        else
        {
            failOnMain(packRes.error.empty() ? (Tr("engine.downloadFailedHttp", {{"status", packRes.status}}))
                                             : packRes.error);
            return;
        }

        if (archives.empty())
        {
            failOnMain(Tr("engine.noDownloadablePresetsFoundIn"));
            return;
        }

        nlohmann::json installPayload = {
            {"type", "installPresetArchives"},
            {"requestId", reqId},
            {"entry",
             {
                 {"id", entryId},
                 {"title", title},
                 {"source", "toneSharingApi"},
                 {"packId", packId},
             }},
            {"folder", title},
            {"archives", std::move(archives)},
            {"allowMissingRemote", true},
            {"fetchedResources", nlohmann::json::array()},
        };

        if (mCallbacks.runOnMainThread && mCallbacks.installPresetArchives)
        {
            mCallbacks.runOnMainThread([this, alive, installPayload = std::move(installPayload)]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.installPresetArchives(installPayload);
                }
            });
        }
    });
}

void RemoteContentService::FetchTone3000Url(const std::string& url, std::function<void(FetchResult)> done,
                                            std::shared_ptr<net::CancelToken> cancel)
{
    const std::string proxyBase = ReadStringSetting(kTone3000ProxyBaseKey);
    const std::string oauthToken = ReadStringSetting(controller_detail::kTone3000OAuthAccessTokenSettingKey);
    const std::string proxiedUrl = NormalizeTone3000Url(url, proxyBase);

    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run(
        [this, alive, url, proxiedUrl, oauthToken, cancel = std::move(cancel), done = std::move(done)]() mutable {
            if (!alive->load(std::memory_order_acquire) || (cancel && cancel->IsCancelled()))
            {
                return;
            }

            net::HttpRequest req;
            req.method = "GET";
            req.url = proxiedUrl;
            req.timeoutMs = 15000;

            auto res = mWorkers->Perform(req, cancel);

            // Private Tone3000 fallback: retry direct official API with OAuth Bearer on 403/404.
            if (!res.cancelled && !(cancel && cancel->IsCancelled()) && (res.status == 403 || res.status == 404) &&
                !oauthToken.empty() && proxiedUrl != url)
            {
                net::HttpRequest directReq;
                directReq.method = "GET";
                directReq.url = url;
                directReq.timeoutMs = 15000;
                directReq.headers.emplace_back("Authorization", "Bearer " + oauthToken);
                res = mWorkers->Perform(directReq, cancel);
            }

            if (!alive->load(std::memory_order_acquire) || res.cancelled || (cancel && cancel->IsCancelled()))
            {
                return;
            }

            FetchResult out;
            out.status = res.status;
            out.contentType = res.Header("content-type");
            out.error = res.error;
            out.bytes.assign(res.body.begin(), res.body.end());

            if (mCallbacks.runOnMainThread && done)
            {
                mCallbacks.runOnMainThread([alive, cancel, done = std::move(done), out = std::move(out)]() mutable {
                    if (alive->load(std::memory_order_acquire) && !(cancel && cancel->IsCancelled()))
                    {
                        done(std::move(out));
                    }
                });
            }
        });
}
} // namespace guitarfx
