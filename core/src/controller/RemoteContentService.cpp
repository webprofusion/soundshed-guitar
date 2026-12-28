#include "controller/RemoteContentService.h"
#include "config/AppConfig.generated.h"

#include "MessageHandlerRegistry.h"
#include "controller/internal/RemoteContentSupport.h"
#include "controller/internal/SettingsKeys.h"
#include "uiclient/UpdateCheck.h"
#include "util/Base64.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cctype>
#include <random>
#include <sstream>
#include <iomanip>

namespace guitarfx
{
using namespace controller_detail;

namespace
{
constexpr const char* kDefaultTone3000ProxyBase = links::kSoundshedTone3000Proxy;
constexpr const char* kTone3000OfficialPrefix = links::kTone3000Api;
constexpr const char* kTone3000OfficialAltPrefix = "https://tone3000.com/api/v1";
constexpr const char* kUpdateCheckEnabledKey = settings::kAppUpdateCheckEnabled;
constexpr const char* kInstanceIdKey = settings::kAppInstanceId;
constexpr const char* kTone3000ProxyBaseKey = settings::kTone3000ProxyApiBaseUrl;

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

    // Before the member is cleared: a job still running reads it.
    if (mWorkers)
    {
        mWorkers->Stop();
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
                    const std::string latest = uiclient::TextField(d, "latest_version");
                    const bool newer = !latest.empty() && IsVersionNewer(latest, currentVersion);
                    out["available"] = newer;
                    out["latestVersion"] = latest;
                    out["downloadUrl"] = uiclient::TextField(d, "download_url");
                    out["releaseNotes"] = uiclient::TextField(d, "release_notes");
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

RemoteContentService::Tone3000Access RemoteContentService::ReadTone3000Access() const
{
    return {ReadStringSetting(kTone3000ProxyBaseKey),
            ReadStringSetting(controller_detail::kTone3000OAuthAccessTokenSettingKey)};
}

net::HttpResponse RemoteContentService::GetFromTone3000(const std::string& pathOrUrl, const Tone3000Access& access)
{
    const std::string url = pathOrUrl.starts_with('/') ? kTone3000OfficialPrefix + pathOrUrl : pathOrUrl;
    const std::string proxiedUrl = NormalizeTone3000Url(url, access.proxyBase);

    if (proxiedUrl == url)
    {
        return {};
    }

    return PerformTone3000Get(url, proxiedUrl, access.oauthToken, {});
}

net::HttpResponse RemoteContentService::PerformTone3000Get(const std::string& url, const std::string& proxiedUrl,
                                                           const std::string& oauthToken,
                                                           const std::shared_ptr<net::CancelToken>& cancel)
{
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

    return res;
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

            const auto res = PerformTone3000Get(url, proxiedUrl, oauthToken, cancel);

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
