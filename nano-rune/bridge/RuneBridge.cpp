#define SOUNDSHED_RUNE_BRIDGE_EXPORTS
#include "RuneBridge.h"
#include "RuneBridgePlatform.h"

#include "IPluginHost.h"
#include "PluginController.h"
#include "UiBridge.h"
#include "net/Http.h"
#include "util/Base64.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstring>
#include <deque>
#include <filesystem>
#include <functional>
#include <future>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#if defined(_WIN32) && defined(SOUNDSHED_RUNE_WEBVIEW2)
#include "Win32PracticeTabWebView.h"
#include "Win32YouTubeWebView.h"
#endif

#if defined(__ANDROID__)
#include "AndroidHost.h"
using PluginHostBase = soundshed::rune_bridge::android::PluginHost;
#else
using PluginHostBase = guitarfx::IPluginHost;
#endif

namespace
{
constexpr auto kEngineTick = std::chrono::milliseconds(33);
constexpr size_t kMaxOutbox = 4096;
// Until there is an audio device, and for good where the pump below stands in for one.
constexpr double kSampleRate = 48000.0;
constexpr int kBlockSize = 512;

/// The app's own HTTP where the core has none for the platform.
std::shared_ptr<guitarfx::net::HttpTransport> MakeTransport()
{
#if defined(__ANDROID__)
    return soundshed::rune_bridge::android::MakeHttpTransport();
#else
    return guitarfx::net::MakePlatformTransport();
#endif
}

char* DupString(const std::string& s)
{
    auto* out = new char[s.size() + 1];
    std::memcpy(out, s.data(), s.size());
    out[s.size()] = '\0';
    return out;
}

struct TaskQueue
{
    std::mutex mutex;
    std::condition_variable wake;
    std::deque<std::function<void()>> tasks;
    std::atomic<bool> stopping{false};

    void Post(std::function<void()> fn)
    {
        {
            std::lock_guard<std::mutex> lock(mutex);
            if (stopping.load(std::memory_order_acquire))
            {
                return;
            }
            tasks.push_back(std::move(fn));
        }
        wake.notify_one();
    }

    void Stop()
    {
        {
            std::lock_guard<std::mutex> lock(mutex);
            stopping.store(true, std::memory_order_release);
        }
        wake.notify_all();
    }
};
} // namespace

struct SsgRuneBridge final : public PluginHostBase
{
    SsgRuneBridge(std::string profileDir, std::string assetRoot)
        : mAssetRoot(std::move(assetRoot)),
          mHttpWorkers(std::make_unique<guitarfx::net::HttpWorkers>(MakeTransport(), 4))
    {
        if (!profileDir.empty())
        {
            guitarfx::FileSystem::SetPlatformRootOverride(guitarfx::util::PathFromUtf8(profileDir));
        }

        if (mAssetRoot.empty())
        {
            mAssetRoot = guitarfx::util::PathToUtf8(guitarfx::ui::ResolveResourceRoot());
        }
        else
        {
            // Normalize: callers may pass ".../core/ui", while PluginController expects the parent
            // directory containing "ui/" (so GetBundledAssetsPath() / "ui" / "demo" / "clips.json" works).
            std::error_code ec;
            auto p = guitarfx::util::PathFromUtf8(mAssetRoot);
            if (!std::filesystem::exists(p / "ui" / "demo" / "clips.json", ec) &&
                std::filesystem::exists(p / "demo" / "clips.json", ec) && p.has_parent_path())
            {
                mAssetRoot = guitarfx::util::PathToUtf8(p.parent_path());
            }
        }

        std::promise<void> ready;
        auto future = ready.get_future();
        mEngineThread = std::thread([this, ready = std::move(ready)]() mutable { RunEngine(std::move(ready)); });
        future.wait();

#if defined(__ANDROID__)
        // The app plays the engine through the phone's audio device (nano-rune/android/native).
        soundshed::rune_bridge::android::AttachEngine({
            .prepare = [this](double sampleRate, int maxFrames) { PrepareForDevice(sampleRate, maxFrames); },
            .reset = [this] { RunOnEngineAndWait([this] { mController->Reset(); }); },
            .controller = mController.get(),
            .devices = &mDevices,
        });
#else
        mAudioThread = std::thread([this] { RunAudioPump(); });
#endif
    }

    ~SsgRuneBridge() override
    {
#if defined(__ANDROID__)
        // First, while the engine thread is still there to reset the audio path.
        soundshed::rune_bridge::android::DetachEngine();
#endif
        mAudioStopping.store(true, std::memory_order_release);
        mAlive->store(false, std::memory_order_release);
#if defined(_WIN32) && defined(SOUNDSHED_RUNE_WEBVIEW2)
        mPracticeTab.reset();
        mYouTubePlayer.reset();
#endif
        mHttpWorkers.reset();

        // Join the audio pump before signalling the engine thread to destroy mController.
        if (mAudioThread.joinable())
        {
            mAudioThread.join();
        }

        mQueue->Stop();

        if (mEngineThread.joinable())
        {
            mEngineThread.join();
        }
    }

    void SetWakeCallback(SsgWakeCallback cb, void* userData)
    {
        std::lock_guard<std::mutex> lock(mWakeCbMutex);
        mWakeCb = cb;
        mWakeUserData = userData;
    }

    void Post(std::function<void()> fn)
    {
        mQueue->Post(std::move(fn));
    }

    void Send(std::string json)
    {
        // Intercept host-only messages (e.g. openUrl) before handing to PluginController.
        try
        {
            if (json.find("\"openUrl\"") != std::string::npos)
            {
                const auto parsed = nlohmann::json::parse(json);
                if (parsed.is_object() && parsed.value("type", "") == "openUrl")
                {
                    soundshed::rune_bridge::OpenExternalUrl(parsed.value("url", ""));
                    return;
                }
            }
            if (json.find("\"runePracticeTab\"") != std::string::npos)
            {
                const auto parsed = nlohmann::json::parse(json);
                if (parsed.is_object() && parsed.value("type", "") == "runePracticeTab")
                {
                    HandlePracticeTab(parsed);
                    return;
                }
            }
        }
        catch (...)
        {
        }

        Post([this, json = std::move(json)] {
            if (mController)
            {
                mController->HandleUIMessage(json);
            }
        });
    }

    void HttpRequestAsync(std::string requestId, std::string method, std::string url, std::string headersJson,
                          std::string body, bool asBinary)
    {
        if (!mHttpWorkers || mQueue->stopping.load(std::memory_order_acquire))
        {
            return;
        }
        // The pool itself, not the member: destroying it clears the member while a job still runs.
        auto* workers = mHttpWorkers.get();
        workers->Run([this, workers, requestId = std::move(requestId), method = std::move(method),
                      url = std::move(url), headersJson = std::move(headersJson), body = std::move(body),
                      asBinary]() {
            guitarfx::net::HttpRequest req;
            req.method = method.empty() ? "GET" : method;
            req.url = url;
            req.body = body;
            req.timeoutMs = req.method == "PUT" ? 60000 : 20000;
            if (!headersJson.empty())
            {
                try
                {
                    const auto hj = nlohmann::json::parse(headersJson);
                    if (hj.is_object())
                    {
                        for (auto it = hj.begin(); it != hj.end(); ++it)
                        {
                            if (it.value().is_string())
                            {
                                req.headers.emplace_back(it.key(), it.value().get<std::string>());
                            }
                        }
                    }
                }
                catch (...)
                {
                }
            }

            const auto res = workers->Perform(req);
            if (mQueue->stopping.load(std::memory_order_acquire))
            {
                return;
            }
            const bool isToneSharingReq = requestId.rfind("ts-pub:put-", 0) != 0 &&
                                          (requestId.rfind("ts-", 0) == 0 || requestId.rfind("community-", 0) == 0);
            nlohmann::json msg = {
                {"type", "runeHttpResponse"},
                {"requestId", requestId},
                {"status", res.status},
                {"contentType", res.Header("content-type")},
                {"sessionId", isToneSharingReq ? res.Header("x-session-id") : std::string{}},
                {"contentDisposition", res.Header("content-disposition")},
                {"error", res.error},
                {"cancelled", res.cancelled},
            };
            if (asBinary)
            {
                std::vector<std::uint8_t> bytes(res.body.begin(), res.body.end());
                msg["bodyBase64"] = guitarfx::util::EncodeBase64(bytes);
            }
            else
            {
                msg["bodyText"] = res.body;
            }
            // Replacing bad bytes: a page from a proxy can be in any encoding, and dump() throws on
            // text that is not UTF-8.
            SendMessageToUI(msg.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace));
        });
    }

    bool Poll(std::string& out)
    {
        std::lock_guard<std::mutex> lock(mOutboxMutex);
        if (mOutbox.empty())
        {
            return false;
        }
        out = std::move(mOutbox.front());
        mOutbox.pop_front();
        return true;
    }

    std::string ResolveLayoutImage(const std::string& imageId)
    {
        if (imageId.rfind("ui-backgrounds/", 0) == 0)
        {
            const std::string fileName = imageId.substr(std::strlen("ui-backgrounds/"));
            if (!fileName.empty() && fileName.find('/') == std::string::npos && fileName.find('\\') == std::string::npos
                && fileName.find("..") == std::string::npos)
            {
                const auto p = guitarfx::FileSystem{}.ResolveDataV1Directory() / "ui-backgrounds" / fileName;
                std::error_code ec;
                if (std::filesystem::is_regular_file(p, ec))
                {
                    return guitarfx::util::PathToUtf8(p);
                }
            }
            return {};
        }
        std::lock_guard<std::mutex> lock(mControllerMutex);
        if (!mController)
        {
            return {};
        }
        const auto resolved = mController->ResolveLayoutImageFile(imageId);
        return resolved ? guitarfx::util::PathToUtf8(*resolved) : std::string{};
    }

    // ── IPluginHost ─────────────────────────────────────────────────────────────
    void SendMessageToUI(const std::string& jsonMessage) override
    {
        {
            std::lock_guard<std::mutex> lock(mOutboxMutex);
            if (mOutbox.size() >= kMaxOutbox)
            {
                mOutbox.pop_front();
            }
            mOutbox.push_back(jsonMessage);
        }

        // Hold mWakeCbMutex across the callback invocation so SetWakeCallback(nullptr, nullptr)
        // guarantees no in-flight call can dereference a freed waker.
        std::lock_guard<std::mutex> lock(mWakeCbMutex);
        if (mWakeCb != nullptr)
        {
            mWakeCb(mWakeUserData);
        }
    }

    void BrowseFileAsync(guitarfx::BrowseFileType type, const std::string& title,
                         std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        if (!callback)
        {
            return;
        }
        if (soundshed::rune_bridge::HasNativeFileDialogs())
        {
            auto queue = mQueue;
            std::thread([queue, type, title, cb = std::move(callback)]() mutable {
                const auto res = soundshed::rune_bridge::RunPlatformOpenDialog(type, title);
                queue->Post([cb = std::move(cb), res]() { cb(res); });
            }).detach();
        }
        else
        {
            Post([cb = std::move(callback)] { cb({}); });
        }
    }

    void SaveFileAsync(guitarfx::BrowseFileType type, const std::string& title, const std::string& defaultName,
                       std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        if (!callback)
        {
            return;
        }
        if (soundshed::rune_bridge::HasNativeFileDialogs())
        {
            auto queue = mQueue;
            std::thread([queue, type, title, defaultName, cb = std::move(callback)]() mutable {
                const auto res = soundshed::rune_bridge::RunPlatformSaveDialog(type, title, defaultName);
                queue->Post([cb = std::move(cb), res]() { cb(res); });
            }).detach();
        }
        else
        {
            Post([cb = std::move(callback)] { cb({}); });
        }
    }

#if !defined(__ANDROID__)
    void HandleAudioDeviceRequest(const std::string& /*requestJson*/) override
    {
        SendMessageToUI(nlohmann::json{
            {"type", "audioDeviceState"},
            {"available", false},
            {"error", "Audio device configuration is managed by the host or Standalone audio backend."},
        }.dump());
    }
#endif

    void RunOnMainThread(std::function<void()> fn) override
    {
        Post(std::move(fn));
    }

    [[nodiscard]] bool IsMessageThread() const override
    {
        return std::this_thread::get_id() == mEngineThreadId;
    }

    [[nodiscard]] std::filesystem::path GetUserDataPath() const override
    {
        return guitarfx::FileSystem().ResolvePlatformRootDirectory();
    }

    [[nodiscard]] std::filesystem::path GetBundledAssetsPath() const override
    {
        return guitarfx::util::PathFromUtf8(mAssetRoot);
    }

    [[nodiscard]] double GetSampleRate() const override
    {
        return mSampleRate.load(std::memory_order_acquire);
    }

    [[nodiscard]] int GetBlockSize() const override
    {
        return mBlockSize.load(std::memory_order_acquire);
    }

    [[nodiscard]] bool IsStandalone() const override
    {
        return true;
    }

    [[nodiscard]] double GetHostTempo() const override
    {
        return 120.0;
    }

    [[nodiscard]] bool IsHostPlaying() const override
    {
        return false;
    }

    [[nodiscard]] AudioChannelCounts GetAudioChannelCounts() const override
    {
        return {2, 2};
    }

#if defined(__ANDROID__)
    [[nodiscard]] std::shared_ptr<guitarfx::net::HttpTransport> MakeHttpTransport() const override
    {
        return MakeTransport();
    }
#endif

  private:
#if defined(__ANDROID__)
    /// Runs `fn` on the engine thread and waits for it. Not from the engine thread, nor from one the
    /// engine thread waits for.
    void RunOnEngineAndWait(const std::function<void()>& fn)
    {
        std::promise<void> done;
        Post([&] {
            fn();
            done.set_value();
        });
        done.get_future().wait();
    }

    void PrepareForDevice(double sampleRate, int maxFrames)
    {
        RunOnEngineAndWait([&] {
            mSampleRate.store(sampleRate, std::memory_order_release);
            mBlockSize.store(maxFrames, std::memory_order_release);
            mController->Prepare(sampleRate, maxFrames);
        });
    }
#endif

    void RunEngine(std::promise<void> ready)
    {
        mEngineThreadId = std::this_thread::get_id();
        mController = std::make_unique<guitarfx::PluginController>(*this);
        mController->Initialize();
        mController->Prepare(kSampleRate, kBlockSize);
        mReady.store(true, std::memory_order_release);
        ready.set_value();

        std::unique_lock<std::mutex> lock(mQueue->mutex);
        while (!mQueue->stopping.load(std::memory_order_acquire))
        {
            mQueue->wake.wait_for(lock, kEngineTick, [this] {
                return mQueue->stopping.load(std::memory_order_acquire) || !mQueue->tasks.empty();
            });

            while (!mQueue->tasks.empty())
            {
                auto task = std::move(mQueue->tasks.front());
                mQueue->tasks.pop_front();
                lock.unlock();
                task();
                lock.lock();
            }

            if (mQueue->stopping.load(std::memory_order_acquire))
            {
                break;
            }

            lock.unlock();
            mController->OnIdle();
            lock.lock();
        }

        mQueue->tasks.clear();
        lock.unlock();
        mReady.store(false, std::memory_order_release);
        {
            std::lock_guard<std::mutex> ctrlLock(mControllerMutex);
            mController.reset();
        }
    }

    void RunAudioPump()
    {
        const auto play = [this](float** inputs, float** outputs, int numSamples) {
            if (mReady.load(std::memory_order_acquire) && mController)
            {
                mController->ProcessAudio(inputs, outputs, numSamples);
            }
        };
#ifdef _WIN32
        if (soundshed::rune_bridge::RunWin32WaveOutPump(kSampleRate, kBlockSize, mAudioStopping, play))
        {
            return;
        }
#endif
        soundshed::rune_bridge::RunSilentPump(kSampleRate, kBlockSize, mAudioStopping, play);
    }

    std::string mAssetRoot;
    std::unique_ptr<guitarfx::net::HttpWorkers> mHttpWorkers;
    std::mutex mControllerMutex;
    std::unique_ptr<guitarfx::PluginController> mController;

    std::thread mEngineThread;
    std::thread mAudioThread;
    std::thread::id mEngineThreadId;
    std::atomic<bool> mReady{false};
    std::atomic<bool> mAudioStopping{false};
    std::atomic<double> mSampleRate{kSampleRate};
    std::atomic<int> mBlockSize{kBlockSize};
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
    std::shared_ptr<TaskQueue> mQueue = std::make_shared<TaskQueue>();

public:
    void UpdateYouTubePlayer(const std::string& url, float x, float y, float w, float h, bool visible)
    {
#if defined(_WIN32) && defined(SOUNDSHED_RUNE_WEBVIEW2)
        if (!mYouTubePlayer)
        {
            if (url.empty())
            {
                return;
            }
            HWND host = soundshed::rune_bridge::FindMainVisibleWindow();
            if (host == nullptr)
            {
                return;
            }
            mYouTubePlayer = std::make_unique<soundshed::Win32YouTubeWebView>(
                host, GetUserDataPath() / "RuneWebView2" / "youtube",
                [](const std::string& u) { soundshed::rune_bridge::OpenExternalUrl(u); }, true);
        }
        mYouTubePlayer->Update(url, x, y, w, h, visible);
#else
        (void)url;
        (void)x;
        (void)y;
        (void)w;
        (void)h;
        (void)visible;
#endif
    }

    void HandlePracticeTab(const nlohmann::json& cmd)
    {
#if defined(_WIN32) && defined(SOUNDSHED_RUNE_WEBVIEW2)
        const std::string action = cmd.value("action", std::string{});
        if (!mPracticeTab)
        {
            if (action == "clear" || (action == "bounds" && !cmd.value("visible", false)))
            {
                return;
            }
            HWND host = soundshed::rune_bridge::FindMainVisibleWindow();
            if (host == nullptr)
            {
                return;
            }
            const auto alphaTabDir =
                soundshed::Win32PracticeTabWebView::FindAlphaTabDir(guitarfx::util::PathFromUtf8(mAssetRoot));
            mPracticeTab = std::make_unique<soundshed::Win32PracticeTabWebView>(
                host, GetUserDataPath() / "RuneWebView2" / "practicetab", alphaTabDir,
                [this](const std::string& msg) { SendMessageToUI(msg); }, true);
        }
        mPracticeTab->HandleCommand(cmd);
#else
        if (cmd.value("action", "") == "load")
        {
            SendMessageToUI(R"({"type":"runePracticeTabEvent","event":"unavailable"})");
        }
#endif
    }

private:
#if defined(_WIN32) && defined(SOUNDSHED_RUNE_WEBVIEW2)
    std::unique_ptr<soundshed::Win32YouTubeWebView> mYouTubePlayer;
    std::unique_ptr<soundshed::Win32PracticeTabWebView> mPracticeTab;
#endif
    std::mutex mOutboxMutex;
    std::deque<std::string> mOutbox;

    std::mutex mWakeCbMutex;
    SsgWakeCallback mWakeCb = nullptr;
    void* mWakeUserData = nullptr;
};

extern "C"
{
    uint32_t ssg_bridge_abi_version(void)
    {
        return 1u;
    }

    SsgRuneBridge* ssg_bridge_create(const char* profile_dir, const char* asset_root)
    {
        try
        {
            return new SsgRuneBridge(profile_dir ? std::string(profile_dir) : std::string(),
                                     asset_root ? std::string(asset_root) : std::string());
        }
        catch (...)
        {
            return nullptr;
        }
    }

    void ssg_bridge_destroy(SsgRuneBridge* bridge)
    {
        try
        {
            delete bridge;
        }
        catch (...)
        {
        }
    }

    void ssg_bridge_set_wake_callback(SsgRuneBridge* bridge, SsgWakeCallback cb, void* user_data)
    {
        try
        {
            if (bridge != nullptr)
            {
                bridge->SetWakeCallback(cb, user_data);
            }
        }
        catch (...)
        {
        }
    }

    void ssg_bridge_send(SsgRuneBridge* bridge, const char* json_utf8)
    {
        try
        {
            if (bridge != nullptr && json_utf8 != nullptr)
            {
                bridge->Send(json_utf8);
            }
        }
        catch (...)
        {
        }
    }

    int32_t ssg_bridge_poll(SsgRuneBridge* bridge, char** out_json_utf8)
    {
        try
        {
            if (bridge == nullptr || out_json_utf8 == nullptr)
            {
                return 0;
            }
            std::string msg;
            if (!bridge->Poll(msg))
            {
                *out_json_utf8 = nullptr;
                return 0;
            }
            *out_json_utf8 = DupString(msg);
            return 1;
        }
        catch (...)
        {
            if (out_json_utf8 != nullptr)
            {
                *out_json_utf8 = nullptr;
            }
            return 0;
        }
    }

    void ssg_bridge_free_str(char* ptr)
    {
        try
        {
            delete[] ptr;
        }
        catch (...)
        {
        }
    }

    char* ssg_bridge_resolve_layout_image(SsgRuneBridge* bridge, const char* image_id)
    {
        try
        {
            if (bridge == nullptr || image_id == nullptr)
            {
                return nullptr;
            }
            const auto resolved = bridge->ResolveLayoutImage(image_id);
            return resolved.empty() ? nullptr : DupString(resolved);
        }
        catch (...)
        {
            return nullptr;
        }
    }

    void ssg_bridge_http_request(SsgRuneBridge* bridge, const char* request_id, const char* method, const char* url,
                                 const char* headers_json, const char* body, int32_t body_len, int32_t as_binary)
    {
        try
        {
            if (bridge == nullptr || request_id == nullptr || url == nullptr)
            {
                return;
            }
            std::string bodyStr;
            if (body != nullptr && body_len > 0)
            {
                bodyStr.assign(body, static_cast<size_t>(body_len));
            }
            bridge->HttpRequestAsync(request_id, method ? std::string(method) : "GET", url,
                                     headers_json ? std::string(headers_json) : std::string(), std::move(bodyStr),
                                     as_binary != 0);
        }
        catch (...)
        {
        }
    }

    void ssg_bridge_open_url(const char* url_utf8)
    {
        try
        {
            if (url_utf8 != nullptr)
            {
                soundshed::rune_bridge::OpenExternalUrl(url_utf8);
            }
        }
        catch (...)
        {
        }
    }

    void ssg_bridge_youtube_player(SsgRuneBridge* bridge, const char* url_utf8, float x, float y, float w, float h,
                                   int32_t visible)
    {
        try
        {
            if (bridge == nullptr)
            {
                return;
            }
            bridge->UpdateYouTubePlayer(url_utf8 ? std::string(url_utf8) : std::string(), x, y, w, h, visible != 0);
        }
        catch (...)
        {
        }
    }
}
