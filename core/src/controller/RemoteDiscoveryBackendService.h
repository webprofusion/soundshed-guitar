#pragma once

/**
 * RemoteDiscoveryBackendService.h — Shared backend HTTP flows for TONE3000 discovery/search
 * and Jam Backing Tracks (YouTube search + canonical `jam.favorites`).
 *
 * Keeps WebView, Nano Q, and Rust Rune thin and eliminates query-param and settings-schema drift:
 *   - `tone3000Action`   -> `tone3000Result`   (discover, search, favorites, getToneModels, creatorTones, similarTones)
 *   - `jamBackingAction` -> `jamBackingResult` (search, toggleFavorite, removeFavorite)
 */

#include "net/Http.h"

#include <atomic>
#include <functional>
#include <memory>
#include <optional>
#include <string>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class MessageHandlerRegistry;

class RemoteDiscoveryBackendService
{
  public:
    struct Callbacks
    {
        std::function<void(std::function<void()>)> runOnMainThread;
        std::function<void(const std::string&)> sendToUI;
        std::function<std::optional<nlohmann::json>(const std::string& key)> readSetting;
        std::function<void(const std::string& key, const nlohmann::json& value)> writeSetting;
        std::function<std::string()> getYouTubeApiKey;
        std::function<std::string()> getTone3000PublishableKey;
    };

    explicit RemoteDiscoveryBackendService(Callbacks callbacks, std::shared_ptr<net::HttpTransport> transport = {});
    ~RemoteDiscoveryBackendService();

    RemoteDiscoveryBackendService(const RemoteDiscoveryBackendService&) = delete;
    RemoteDiscoveryBackendService& operator=(const RemoteDiscoveryBackendService&) = delete;

    void Shutdown();
    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

  private:
    void EnsureWorkers();
    void HandleTone3000Action(const nlohmann::json& msg);
    void HandleJamBackingAction(const nlohmann::json& msg);
    std::string ReadStringSetting(const std::string& key) const;

    Callbacks mCallbacks;
    std::shared_ptr<net::HttpTransport> mTransport;
    std::unique_ptr<net::HttpWorkers> mWorkers;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
};
} // namespace guitarfx
