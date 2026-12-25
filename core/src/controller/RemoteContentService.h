#pragma once

/**
 * RemoteContentService.h — Shared backend HTTP flows for all UI clients (WebView, Nano Q, Rune).
 *
 * Centralises network-backed actions that every UI needs so clients don't each reimplement
 * archive downloads, update checks, or Tone3000 proxy/OAuth URL fetching:
 *   - `checkForUpdates`       -> `updateCheckResult`
 *   - `previewCommunityItem`  -> downloads archive, and the models it names -> HandlePreviewPresetArchiveRequest
 *   - `installCommunityItem`  -> downloads archive, and the models it names -> HandleInstallPresetArchivesRequest
 *   - `installCommunityPack`  -> downloads pack (with 409 per-item fallback) -> HandleInstallPresetArchivesRequest
 *   - `FetchTone3000Url(...)` -> helper for URL-backed previewRemoteResource / importRemoteResource
 */

#include "net/Http.h"

#include <atomic>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class MessageHandlerRegistry;

class RemoteContentService
{
  public:
    struct Callbacks
    {
        std::function<void(std::function<void()>)> runOnMainThread;
        std::function<void(const std::string&)> sendToUI;
        std::function<std::optional<nlohmann::json>(const std::string& key)> readSetting;
        std::function<void(const std::string& key, const nlohmann::json& value)> writeSetting;
        std::function<void(const nlohmann::json& payload)> previewPresetArchive;
        std::function<void(const nlohmann::json& payload)> installPresetArchives;
        std::function<std::string()> getAppVersion;
        std::function<std::string()> getOsName;
        std::function<std::string()> getCpuArch;
        std::function<bool()> isStandalone;
        /// Whether the library has the model or IR an archive's reference names.
        std::function<bool(const nlohmann::json& reference)> hasRemoteResource;
        /// Imports a model or IR handed over with its bytes (`importRemoteResource`).
        std::function<void(const nlohmann::json& payload)> importRemoteResource;
    };

    struct FetchResult
    {
        int status = 0;
        std::vector<std::uint8_t> bytes;
        std::string contentType;
        std::string error;
        bool cancelled = false;
    };

    explicit RemoteContentService(Callbacks callbacks, std::shared_ptr<net::HttpTransport> transport = {});
    ~RemoteContentService();

    RemoteContentService(const RemoteContentService&) = delete;
    RemoteContentService& operator=(const RemoteContentService&) = delete;

    void Shutdown();
    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

    /// Downloads a Tone3000 resource URL asynchronously through the configured proxy
    /// (falling back to direct OAuth Bearer on 403/404 when signed in) and invokes `done` on the main thread.
    /// Pass `cancel` to abort an in-flight download from another thread.
    void FetchTone3000Url(const std::string& url, std::function<void(FetchResult)> done,
                          std::shared_ptr<net::CancelToken> cancel = {});

  private:
    /// Where Tone3000 is asked, and the player's token when they are signed in.
    struct Tone3000Access
    {
        std::string proxyBase;
        std::string oauthToken;
    };

    /// A model an archive names (its reference), and the file.
    struct FetchedModel
    {
        nlohmann::json reference;
        std::string base64;
    };

    struct ModelFetch;
    using ModelsCallback = std::function<void(std::vector<FetchedModel>)>;

    void EnsureWorkers();
    [[nodiscard]] Tone3000Access ReadTone3000Access() const;

    /// Blocking, on a worker: a Tone3000 API path, or one of its URLs, through the proxy, then with
    /// the player's token where the proxy may not see it. A URL elsewhere is not requested.
    [[nodiscard]] net::HttpResponse GetFromTone3000(const std::string& pathOrUrl, const Tone3000Access& access);

    [[nodiscard]] net::HttpResponse PerformTone3000Get(const std::string& url, const std::string& proxiedUrl,
                                                       const std::string& oauthToken,
                                                       const std::shared_ptr<net::CancelToken>& cancel);

    /// The models and IRs an archive names rather than carries.
    [[nodiscard]] static nlohmann::json ReadRemoteReferences(const std::vector<std::uint8_t>& archive);
    [[nodiscard]] static nlohmann::json ModelImportPayload(const FetchedModel& model);
    [[nodiscard]] std::string FindModelUrl(const nlohmann::json& reference, const Tone3000Access& access);
    [[nodiscard]] std::vector<std::uint8_t> DownloadModel(const nlohmann::json& reference,
                                                          const Tone3000Access& access);

    /// On the main thread: fetches those of `references` the library lacks and hands `done` the ones
    /// that could be had, on the main thread too. `done` is not called once `cancel` is cancelled.
    void FetchMissingModels(const nlohmann::json& references, std::shared_ptr<net::CancelToken> cancel,
                            ModelsCallback done);
    /// Imports the models the archives name, then installs them. From a worker.
    void InstallWithModels(nlohmann::json installPayload, nlohmann::json references);
    void HandleCheckForUpdates(const nlohmann::json& msg);
    void HandlePreviewCommunityItem(const nlohmann::json& msg);
    void HandleInstallCommunityItem(const nlohmann::json& msg);
    void HandleInstallCommunityPack(const nlohmann::json& msg);

    std::string ReadStringSetting(const std::string& key) const;
    bool ReadBoolSetting(const std::string& key, bool fallback) const;
    void MaybeRotateSession(const std::string& newSessionId);

    Callbacks mCallbacks;
    std::shared_ptr<net::HttpTransport> mTransport;
    std::unique_ptr<net::HttpWorkers> mWorkers;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
    std::atomic<std::uint64_t> mNextReqId{1};
    std::shared_ptr<net::CancelToken> mPreviewCancel; // the latest preview's; main thread
};
} // namespace guitarfx
