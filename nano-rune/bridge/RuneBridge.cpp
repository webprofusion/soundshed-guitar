#define SOUNDSHED_RUNE_BRIDGE_EXPORTS
#include "RuneBridge.h"

#include "IPluginHost.h"
#include "PluginController.h"
#include "UiBridge.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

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

namespace
{
constexpr auto kEngineTick = std::chrono::milliseconds(33);
constexpr size_t kMaxOutbox = 4096;
constexpr double kSampleRate = 48000.0;
constexpr int kBlockSize = 512;

char* DupString(const std::string& s)
{
    auto* out = new char[s.size() + 1];
    std::memcpy(out, s.data(), s.size());
    out[s.size()] = '\0';
    return out;
}
} // namespace

struct SsgRuneBridge final : public guitarfx::IPluginHost
{
    SsgRuneBridge(std::string profileDir, std::string assetRoot)
        : mAssetRoot(std::move(assetRoot))
    {
        if (!profileDir.empty())
        {
            guitarfx::FileSystem::SetPlatformRootOverride(guitarfx::util::PathFromUtf8(profileDir));
        }

        if (mAssetRoot.empty())
        {
            mAssetRoot = guitarfx::util::PathToUtf8(guitarfx::ui::ResolveResourceRoot());
        }

        std::promise<void> ready;
        auto future = ready.get_future();
        mEngineThread = std::thread([this, ready = std::move(ready)]() mutable { RunEngine(std::move(ready)); });
        future.wait();

        mAudioThread = std::thread([this] { RunAudioPump(); });
    }

    ~SsgRuneBridge() override
    {
        mStopping.store(true, std::memory_order_release);
        mWake.notify_all();

        if (mAudioThread.joinable())
        {
            mAudioThread.join();
        }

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
        {
            std::lock_guard<std::mutex> lock(mTaskMutex);
            if (mStopping.load(std::memory_order_acquire))
            {
                return;
            }
            mTasks.push_back(std::move(fn));
        }
        mWake.notify_one();
    }

    void Send(std::string json)
    {
        Post([this, json = std::move(json)] {
            if (mController)
            {
                mController->HandleUIMessage(json);
            }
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

        SsgWakeCallback cb = nullptr;
        void* ud = nullptr;
        {
            std::lock_guard<std::mutex> lock(mWakeCbMutex);
            cb = mWakeCb;
            ud = mWakeUserData;
        }
        if (cb != nullptr)
        {
            cb(ud);
        }
    }

    void BrowseFileAsync(guitarfx::BrowseFileType /*type*/, const std::string& /*title*/,
                         std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        if (callback)
        {
            Post([cb = std::move(callback)] { cb({}); });
        }
    }

    void SaveFileAsync(guitarfx::BrowseFileType /*type*/, const std::string& /*title*/,
                       const std::string& /*defaultName*/,
                       std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        if (callback)
        {
            Post([cb = std::move(callback)] { cb({}); });
        }
    }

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
        return kSampleRate;
    }

    [[nodiscard]] int GetBlockSize() const override
    {
        return kBlockSize;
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

  private:
    void RunEngine(std::promise<void> ready)
    {
        mEngineThreadId = std::this_thread::get_id();
        mController = std::make_unique<guitarfx::PluginController>(*this);
        mController->Initialize();
        mController->Prepare(kSampleRate, kBlockSize);
        mReady.store(true, std::memory_order_release);
        ready.set_value();

        std::unique_lock<std::mutex> lock(mTaskMutex);
        while (!mStopping.load(std::memory_order_acquire))
        {
            mWake.wait_for(lock, kEngineTick,
                           [this] { return mStopping.load(std::memory_order_acquire) || !mTasks.empty(); });

            while (!mTasks.empty())
            {
                auto task = std::move(mTasks.front());
                mTasks.pop_front();
                lock.unlock();
                task();
                lock.lock();
            }

            if (mStopping.load(std::memory_order_acquire))
            {
                break;
            }

            lock.unlock();
            mController->OnIdle();
            lock.lock();
        }

        lock.unlock();
        mReady.store(false, std::memory_order_release);
        mTasks.clear();
        mController.reset();
    }

    /// Drives the DSP graph in real-time cadence (~10.6 ms per 512-sample block at 48 kHz)
    /// so demo clips, telemetry meters, and FFT spectrum work live without needing an audio driver.
    void RunAudioPump()
    {
        std::vector<float> inL(kBlockSize, 0.0f);
        std::vector<float> inR(kBlockSize, 0.0f);
        std::vector<float> outL(kBlockSize, 0.0f);
        std::vector<float> outR(kBlockSize, 0.0f);
        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};

        const auto blockDuration = std::chrono::microseconds(
            static_cast<int64_t>((static_cast<double>(kBlockSize) / kSampleRate) * 1'000'000.0));
        auto nextTick = std::chrono::steady_clock::now();

        while (!mStopping.load(std::memory_order_acquire))
        {
            if (mReady.load(std::memory_order_acquire) && mController)
            {
                std::fill(inL.begin(), inL.end(), 0.0f);
                std::fill(inR.begin(), inR.end(), 0.0f);
                std::fill(outL.begin(), outL.end(), 0.0f);
                std::fill(outR.begin(), outR.end(), 0.0f);
                mController->ProcessAudio(inputs, outputs, kBlockSize);
            }
            nextTick += blockDuration;
            const auto now = std::chrono::steady_clock::now();
            if (nextTick < now)
            {
                nextTick = now;
            }
            std::this_thread::sleep_until(nextTick);
        }
    }

    std::string mAssetRoot;
    std::unique_ptr<guitarfx::PluginController> mController;

    std::thread mEngineThread;
    std::thread mAudioThread;
    std::thread::id mEngineThreadId;
    std::atomic<bool> mReady{false};
    std::atomic<bool> mStopping{false};

    std::mutex mTaskMutex;
    std::condition_variable mWake;
    std::deque<std::function<void()>> mTasks;

    std::mutex mOutboxMutex;
    std::deque<std::string> mOutbox;

    std::mutex mWakeCbMutex;
    SsgWakeCallback mWakeCb = nullptr;
    void* mWakeUserData = nullptr;
};

extern "C"
{
    SsgRuneBridge* ssg_bridge_create(const char* profile_dir, const char* asset_root)
    {
        return new SsgRuneBridge(profile_dir ? std::string(profile_dir) : std::string(),
                                 asset_root ? std::string(asset_root) : std::string());
    }

    void ssg_bridge_destroy(SsgRuneBridge* bridge)
    {
        delete bridge;
    }

    void ssg_bridge_set_wake_callback(SsgRuneBridge* bridge, SsgWakeCallback cb, void* user_data)
    {
        if (bridge != nullptr)
        {
            bridge->SetWakeCallback(cb, user_data);
        }
    }

    void ssg_bridge_send(SsgRuneBridge* bridge, const char* json_utf8)
    {
        if (bridge != nullptr && json_utf8 != nullptr)
        {
            bridge->Send(json_utf8);
        }
    }

    int32_t ssg_bridge_poll(SsgRuneBridge* bridge, char** out_json_utf8)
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

    void ssg_bridge_free_str(char* ptr)
    {
        delete[] ptr;
    }

    char* ssg_bridge_resolve_layout_image(SsgRuneBridge* bridge, const char* image_id)
    {
        if (bridge == nullptr || image_id == nullptr)
        {
            return nullptr;
        }
        const auto path = bridge->ResolveLayoutImage(image_id);
        return path.empty() ? nullptr : DupString(path);
    }
}
