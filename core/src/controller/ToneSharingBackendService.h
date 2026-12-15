#pragma once

/**
 * ToneSharingBackendService.h — Shared backend Tone Sharing API service for all UI clients
 * (WebView, Nano Q, Rust Rune).
 *
 * Handles `toneSharingAction` -> `toneSharingResult` off the UI thread via net::HttpWorkers:
 *   - `fetchFeed`      (home, items, packs, mine, pending)
 *   - `authRequestCode` / `authVerify` / `authSignOut`
 *   - `getProfile` / `updateProfile`
 *   - `getConsent` / `acceptConsent`
 *   - `fetchItemDetail` (metadata + parsed preset.json from public .sgpreset archive)
 *   - `fetchPackDetail` / `savePack` / `deletePack` / `publishPack`
 *   - `toggleFavorite` / `rateItem`
 *   - `adminModerate`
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

class ToneSharingBackendService
{
  public:
    struct Callbacks
    {
        std::function<void(std::function<void()>)> runOnMainThread;
        std::function<void(const std::string&)> sendToUI;
        std::function<std::optional<nlohmann::json>(const std::string& key)> readSetting;
        std::function<void(const std::string& key, const nlohmann::json& value)> writeSetting;
    };

    explicit ToneSharingBackendService(Callbacks callbacks, std::shared_ptr<net::HttpTransport> transport = {});
    ~ToneSharingBackendService();

    ToneSharingBackendService(const ToneSharingBackendService&) = delete;
    ToneSharingBackendService& operator=(const ToneSharingBackendService&) = delete;

    void Shutdown();
    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

  private:
    void EnsureWorkers();
    void HandleAction(const nlohmann::json& msg);
    std::string ReadStringSetting(const std::string& key) const;
    void MaybeRotateSession(const std::string& newSessionId);

    Callbacks mCallbacks;
    std::shared_ptr<net::HttpTransport> mTransport;
    std::unique_ptr<net::HttpWorkers> mWorkers;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
};
} // namespace guitarfx
