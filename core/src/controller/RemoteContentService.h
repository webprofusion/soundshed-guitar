#pragma once

/**
 * RemoteContentService.h — Shared backend HTTP flows for all UI clients (WebView, Nano Q, Rune).
 *
 * Centralises network-backed actions that every UI needs so clients don't each reimplement
 * archive downloads, update checks, or Tone3000 proxy/OAuth URL fetching:
 *   - `checkForUpdates`       -> `updateCheckResult`
 *   - `previewCommunityItem`  -> downloads archive -> HandlePreviewPresetArchiveRequest
 *   - `installCommunityItem`  -> downloads archive -> HandleInstallPresetArchivesRequest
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
    void EnsureWorkers();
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
};
} // namespace guitarfx
