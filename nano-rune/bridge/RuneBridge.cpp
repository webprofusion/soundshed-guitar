#define SOUNDSHED_RUNE_BRIDGE_EXPORTS
#include "RuneBridge.h"

#include "IPluginHost.h"
#include "PluginController.h"
#include "UiBridge.h"
#include "net/Http.h"
#include "util/Base64.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

#include <nlohmann/json.hpp>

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

#ifdef _WIN32
#include <windows.h>
#include <mmsystem.h>
#include <shellapi.h>
#include <shobjidl.h>
#ifdef SOUNDSHED_RUNE_WEBVIEW2
#include <wrl.h>
#include <WebView2.h>
#include <WebView2EnvironmentOptions.h>
#endif
#endif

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

#ifdef _WIN32
std::wstring Utf8ToWide(const std::string& s)
{
    if (s.empty())
    {
        return {};
    }
    const int n = MultiByteToWideChar(CP_UTF8, 0, s.data(), static_cast<int>(s.size()), nullptr, 0);
    if (n <= 0)
    {
        return {};
    }
    std::wstring out(static_cast<size_t>(n), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, s.data(), static_cast<int>(s.size()), out.data(), n);
    return out;
}

std::string WideToUtf8(const std::wstring& w)
{
    if (w.empty())
    {
        return {};
    }
    const int n = WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);
    if (n <= 0)
    {
        return {};
    }
    std::string out(static_cast<size_t>(n), '\0');
    WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), out.data(), n, nullptr, nullptr);
    return out;
}

std::vector<COMDLG_FILTERSPEC> FiltersFor(guitarfx::BrowseFileType type)
{
    switch (type)
    {
        case guitarfx::BrowseFileType::NAMModel:
            return {{L"NAM Models (*.nam;*.namz)", L"*.nam;*.namz"}, {L"All Files (*.*)", L"*.*"}};
        case guitarfx::BrowseFileType::IRFile:
            return {{L"Impulse Responses (*.wav;*.ir;*.flac;*.aiff)", L"*.wav;*.ir;*.flac;*.aiff"},
                    {L"All Files (*.*)", L"*.*"}};
        case guitarfx::BrowseFileType::PresetFile:
            return {{L"Soundshed Presets (*.soundshed.preset;*.soundshed.presets;*.zip;*.json)",
                     L"*.preset;*.presets;*.zip;*.json"},
                    {L"All Files (*.*)", L"*.*"}};
        case guitarfx::BrowseFileType::ImageFile:
            return {{L"Images (*.png;*.jpg;*.jpeg;*.webp;*.svg)", L"*.png;*.jpg;*.jpeg;*.webp;*.svg"},
                    {L"All Files (*.*)", L"*.*"}};
        case guitarfx::BrowseFileType::AudioFile:
            return {{L"Audio Files (*.wav;*.mp3;*.flac;*.aiff;*.ogg;*.m4a)", L"*.wav;*.mp3;*.flac;*.aiff;*.ogg;*.m4a"},
                    {L"All Files (*.*)", L"*.*"}};
        case guitarfx::BrowseFileType::ArchiveFile:
            return {{L"Archives (*.zip;*.preset;*.presets;*.namz)", L"*.zip;*.preset;*.presets;*.namz"},
                    {L"All Files (*.*)", L"*.*"}};
        case guitarfx::BrowseFileType::PluginFile:
            return {{L"Audio Plugins (*.vst3;*.clap)", L"*.vst3;*.clap"}, {L"All Files (*.*)", L"*.*"}};
        case guitarfx::BrowseFileType::TablatureFile:
            return {{L"Tablature (*.gp;*.gp3;*.gp4;*.gp5;*.gpx;*.xml;*.mxl;*.cap;*.tex)",
                     L"*.gp;*.gp3;*.gp4;*.gp5;*.gpx;*.xml;*.mxl;*.cap;*.tex"},
                    {L"All Files (*.*)", L"*.*"}};
        default:
            return {{L"All Files (*.*)", L"*.*"}};
    }
}

guitarfx::BrowseFileResult RunWin32OpenDialog(guitarfx::BrowseFileType type, const std::string& title)
{
    guitarfx::BrowseFileResult result;
    const HRESULT hrInit = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    IFileOpenDialog* dlg = nullptr;
    if (SUCCEEDED(CoCreateInstance(CLSID_FileOpenDialog, nullptr, CLSCTX_ALL, IID_IFileOpenDialog,
                                   reinterpret_cast<void**>(&dlg))))
    {
        if (!title.empty())
        {
            dlg->SetTitle(Utf8ToWide(title).c_str());
        }
        DWORD opts = 0;
        if (SUCCEEDED(dlg->GetOptions(&opts)))
        {
            if (type == guitarfx::BrowseFileType::Folder)
            {
                dlg->SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
            }
            else
            {
                dlg->SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST);
            }
        }
        if (type != guitarfx::BrowseFileType::Folder)
        {
            auto filters = FiltersFor(type);
            dlg->SetFileTypes(static_cast<UINT>(filters.size()), filters.data());
        }
        if (SUCCEEDED(dlg->Show(nullptr)))
        {
            IShellItem* item = nullptr;
            if (SUCCEEDED(dlg->GetResult(&item)) && item != nullptr)
            {
                PWSTR pathW = nullptr;
                if (SUCCEEDED(item->GetDisplayName(SIGDN_FILESYSPATH, &pathW)) && pathW != nullptr)
                {
                    result.success = true;
                    result.path = guitarfx::util::PathFromUtf8(WideToUtf8(pathW));
                    CoTaskMemFree(pathW);
                }
                item->Release();
            }
        }
        dlg->Release();
    }
    if (SUCCEEDED(hrInit))
    {
        CoUninitialize();
    }
    return result;
}

guitarfx::BrowseFileResult RunWin32SaveDialog(guitarfx::BrowseFileType type, const std::string& title,
                                              const std::string& defaultName)
{
    guitarfx::BrowseFileResult result;
    const HRESULT hrInit = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    IFileSaveDialog* dlg = nullptr;
    if (SUCCEEDED(CoCreateInstance(CLSID_FileSaveDialog, nullptr, CLSCTX_ALL, IID_IFileSaveDialog,
                                   reinterpret_cast<void**>(&dlg))))
    {
        if (!title.empty())
        {
            dlg->SetTitle(Utf8ToWide(title).c_str());
        }
        if (!defaultName.empty())
        {
            dlg->SetFileName(Utf8ToWide(defaultName).c_str());
        }
        DWORD opts = 0;
        if (SUCCEEDED(dlg->GetOptions(&opts)))
        {
            dlg->SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT);
        }
        auto filters = FiltersFor(type);
        dlg->SetFileTypes(static_cast<UINT>(filters.size()), filters.data());
        if (SUCCEEDED(dlg->Show(nullptr)))
        {
            IShellItem* item = nullptr;
            if (SUCCEEDED(dlg->GetResult(&item)) && item != nullptr)
            {
                PWSTR pathW = nullptr;
                if (SUCCEEDED(item->GetDisplayName(SIGDN_FILESYSPATH, &pathW)) && pathW != nullptr)
                {
                    result.success = true;
                    result.path = guitarfx::util::PathFromUtf8(WideToUtf8(pathW));
                    CoTaskMemFree(pathW);
                }
                item->Release();
            }
        }
        dlg->Release();
    }
    if (SUCCEEDED(hrInit))
    {
        CoUninitialize();
    }
    return result;
}

void OpenExternalUrl(const std::string& url)
{
    if (url.rfind("https://", 0) != 0 && url.rfind("http://", 0) != 0)
    {
        return;
    }
    const auto w = Utf8ToWide(url);
    ShellExecuteW(nullptr, L"open", w.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
}
#else
void OpenExternalUrl(const std::string&) {}
#endif
} // namespace

struct SsgRuneBridge final : public guitarfx::IPluginHost
{
    SsgRuneBridge(std::string profileDir, std::string assetRoot)
        : mAssetRoot(std::move(assetRoot)),
          mHttpWorkers(std::make_unique<guitarfx::net::HttpWorkers>(guitarfx::net::MakePlatformTransport(), 4))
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

        mAudioThread = std::thread([this] { RunAudioPump(); });
    }

    ~SsgRuneBridge() override
    {
        mStopping.store(true, std::memory_order_release);
        mAlive->store(false, std::memory_order_release);
        mHttpWorkers.reset();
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
        // Intercept host-only messages (e.g. openUrl) before handing to PluginController.
        try
        {
            if (json.find("\"openUrl\"") != std::string::npos)
            {
                const auto parsed = nlohmann::json::parse(json);
                if (parsed.is_object() && parsed.value("type", "") == "openUrl")
                {
                    OpenExternalUrl(parsed.value("url", ""));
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
        if (!mHttpWorkers || mStopping.load(std::memory_order_acquire))
        {
            return;
        }
        mHttpWorkers->Run([this, requestId = std::move(requestId), method = std::move(method), url = std::move(url),
                           headersJson = std::move(headersJson), body = std::move(body), asBinary]() {
            guitarfx::net::HttpRequest req;
            req.method = method.empty() ? "GET" : method;
            req.url = url;
            req.body = body;
            req.timeoutMs = 20000;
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

            const auto res = mHttpWorkers->Perform(req);
            if (mStopping.load(std::memory_order_acquire))
            {
                return;
            }
            nlohmann::json msg = {
                {"type", "runeHttpResponse"},
                {"requestId", requestId},
                {"status", res.status},
                {"contentType", res.Header("content-type")},
                {"sessionId", res.Header("x-session-id")},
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
            SendMessageToUI(msg.dump());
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

    void BrowseFileAsync(guitarfx::BrowseFileType type, const std::string& title,
                         std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        if (!callback)
        {
            return;
        }
#ifdef _WIN32
        auto alive = mAlive;
        std::thread([this, alive, type, title, cb = std::move(callback)]() mutable {
            const auto res = RunWin32OpenDialog(type, title);
            if (alive->load(std::memory_order_acquire) && !mStopping.load(std::memory_order_acquire))
            {
                Post([cb = std::move(cb), res]() { cb(res); });
            }
        }).detach();
#else
        Post([cb = std::move(callback)] { cb({}); });
#endif
    }

    void SaveFileAsync(guitarfx::BrowseFileType type, const std::string& title, const std::string& defaultName,
                       std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        if (!callback)
        {
            return;
        }
#ifdef _WIN32
        auto alive = mAlive;
        std::thread([this, alive, type, title, defaultName, cb = std::move(callback)]() mutable {
            const auto res = RunWin32SaveDialog(type, title, defaultName);
            if (alive->load(std::memory_order_acquire) && !mStopping.load(std::memory_order_acquire))
            {
                Post([cb = std::move(cb), res]() { cb(res); });
            }
        }).detach();
#else
        Post([cb = std::move(callback)] { cb({}); });
#endif
    }

    void HandleAudioDeviceRequest(const std::string& /*requestJson*/) override
    {
        SendMessageToUI(nlohmann::json{
            {"type", "audioDeviceState"},
            {"available", false},
            {"error", "Audio device configuration is managed by the host or Standalone audio backend."},
        }.dump());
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

    void RunAudioPump()
    {
        std::vector<float> inL(kBlockSize, 0.0f);
        std::vector<float> inR(kBlockSize, 0.0f);
        std::vector<float> outL(kBlockSize, 0.0f);
        std::vector<float> outR(kBlockSize, 0.0f);
        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};

#ifdef _WIN32
        const bool disableAudio = std::getenv("SOUNDSHED_RUNE_NO_AUDIO") != nullptr;
        HWAVEOUT hWaveOut = nullptr;
        HANDLE hWaveEvent = nullptr;
        constexpr int kNumBufs = 4;
        std::vector<std::vector<int16_t>> pcmBufs(kNumBufs, std::vector<int16_t>(kBlockSize * 2, 0));
        WAVEHDR hdrs[kNumBufs]{};

        if (!disableAudio)
        {
            hWaveEvent = CreateEventW(nullptr, FALSE, FALSE, nullptr);
            WAVEFORMATEX wfx{};
            wfx.wFormatTag = WAVE_FORMAT_PCM;
            wfx.nChannels = 2;
            wfx.nSamplesPerSec = static_cast<DWORD>(kSampleRate);
            wfx.wBitsPerSample = 16;
            wfx.nBlockAlign = wfx.nChannels * (wfx.wBitsPerSample / 8);
            wfx.nAvgBytesPerSec = wfx.nSamplesPerSec * wfx.nBlockAlign;
            if (hWaveEvent &&
                waveOutOpen(&hWaveOut, WAVE_MAPPER, &wfx, reinterpret_cast<DWORD_PTR>(hWaveEvent), 0, CALLBACK_EVENT) ==
                    MMSYSERR_NOERROR)
            {
                for (int i = 0; i < kNumBufs; ++i)
                {
                    hdrs[i].lpData = reinterpret_cast<LPSTR>(pcmBufs[i].data());
                    hdrs[i].dwBufferLength = static_cast<DWORD>(pcmBufs[i].size() * sizeof(int16_t));
                    waveOutPrepareHeader(hWaveOut, &hdrs[i], sizeof(WAVEHDR));
                    hdrs[i].dwFlags |= WHDR_DONE;
                }
            }
            else
            {
                hWaveOut = nullptr;
                if (hWaveEvent)
                {
                    CloseHandle(hWaveEvent);
                    hWaveEvent = nullptr;
                }
            }
        }

        if (hWaveOut != nullptr)
        {
            while (!mStopping.load(std::memory_order_acquire))
            {
                bool submittedAny = false;
                for (int i = 0; i < kNumBufs && !mStopping.load(std::memory_order_acquire); ++i)
                {
                    if ((hdrs[i].dwFlags & WHDR_DONE) == 0)
                    {
                        continue;
                    }
                    std::fill(inL.begin(), inL.end(), 0.0f);
                    std::fill(inR.begin(), inR.end(), 0.0f);
                    std::fill(outL.begin(), outL.end(), 0.0f);
                    std::fill(outR.begin(), outR.end(), 0.0f);
                    if (mReady.load(std::memory_order_acquire) && mController)
                    {
                        mController->ProcessAudio(inputs, outputs, kBlockSize);
                    }
                    auto& pcm = pcmBufs[i];
                    for (int s = 0; s < kBlockSize; ++s)
                    {
                        const float l = std::clamp(outL[s], -1.0f, 1.0f);
                        const float r = std::clamp(outR[s], -1.0f, 1.0f);
                        pcm[s * 2] = static_cast<int16_t>(l * 32767.0f);
                        pcm[s * 2 + 1] = static_cast<int16_t>(r * 32767.0f);
                    }
                    hdrs[i].dwFlags &= ~WHDR_DONE;
                    waveOutWrite(hWaveOut, &hdrs[i], sizeof(WAVEHDR));
                    submittedAny = true;
                }
                if (!submittedAny)
                {
                    WaitForSingleObject(hWaveEvent, 15);
                }
            }
            waveOutReset(hWaveOut);
            for (int i = 0; i < kNumBufs; ++i)
            {
                waveOutUnprepareHeader(hWaveOut, &hdrs[i], sizeof(WAVEHDR));
            }
            waveOutClose(hWaveOut);
            CloseHandle(hWaveEvent);
            return;
        }
#endif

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
    std::unique_ptr<guitarfx::net::HttpWorkers> mHttpWorkers;
    std::unique_ptr<guitarfx::PluginController> mController;

    std::thread mEngineThread;
    std::thread mAudioThread;
    std::thread::id mEngineThreadId;
    std::atomic<bool> mReady{false};
    std::atomic<bool> mStopping{false};
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);

    std::mutex mTaskMutex;
    std::condition_variable mWake;
    std::deque<std::function<void()>> mTasks;

public:
    void OpenUrl(const char* url)
    {
        if (url != nullptr)
        {
            OpenExternalUrl(url);
        }
    }

    void UpdateYouTubePlayer(const std::string& url, float x, float y, float w, float h, bool visible)
    {
#if defined(_WIN32) && defined(SOUNDSHED_RUNE_WEBVIEW2)
        if (!mYouTubePlayer)
        {
            if (url.empty())
            {
                return;
            }
            HWND host = FindMainVisibleWindow();
            if (host == nullptr)
            {
                return;
            }
            mYouTubePlayer = std::make_unique<Win32YouTubeWebView>(host, GetUserDataPath() / "RuneWebView2");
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

private:
#if defined(_WIN32) && defined(SOUNDSHED_RUNE_WEBVIEW2)
    static HWND FindMainVisibleWindow()
    {
        struct Search
        {
            DWORD pid;
            HWND found = nullptr;
        } s{GetCurrentProcessId(), nullptr};
        EnumWindows(
            [](HWND hwnd, LPARAM lp) -> BOOL {
                auto* st = reinterpret_cast<Search*>(lp);
                DWORD pid = 0;
                GetWindowThreadProcessId(hwnd, &pid);
                if (pid != st->pid || !IsWindowVisible(hwnd) || GetWindow(hwnd, GW_OWNER) != nullptr)
                {
                    return TRUE;
                }
                RECT r{};
                if (GetClientRect(hwnd, &r) && (r.right - r.left) >= 320 && (r.bottom - r.top) >= 200)
                {
                    st->found = hwnd;
                    return FALSE;
                }
                return TRUE;
            },
            reinterpret_cast<LPARAM>(&s));
        return s.found;
    }

    class Win32YouTubeWebView
    {
    public:
        Win32YouTubeWebView(HWND parent, const std::filesystem::path& dataFolder) : mParent(parent)
        {
            using Microsoft::WRL::Callback;
            SetWindowLongPtrW(mParent, GWL_STYLE, GetWindowLongPtrW(mParent, GWL_STYLE) | WS_CLIPCHILDREN);
            const HRESULT co = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
            mUninit = (co == S_OK || co == S_FALSE);

            auto opts = Microsoft::WRL::Make<CoreWebView2EnvironmentOptions>();
            opts->put_AdditionalBrowserArguments(L"--autoplay-policy=no-user-gesture-required");

            std::error_code ec;
            std::filesystem::create_directories(dataFolder, ec);

            auto alive = mAlive;
            const HRESULT hr = CreateCoreWebView2EnvironmentWithOptions(
                nullptr, dataFolder.wstring().c_str(), opts.Get(),
                Callback<ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler>(
                    [this, alive](HRESULT res, ICoreWebView2Environment* env) -> HRESULT {
                        if (!*alive || FAILED(res) || env == nullptr)
                        {
                            return S_OK;
                        }
                        env->CreateCoreWebView2Controller(
                            mParent,
                            Callback<ICoreWebView2CreateCoreWebView2ControllerCompletedHandler>(
                                [this, alive](HRESULT made, ICoreWebView2Controller* ctrl) -> HRESULT {
                                    if (!*alive)
                                    {
                                        if (ctrl != nullptr)
                                            ctrl->Close();
                                        return S_OK;
                                    }
                                    if (FAILED(made) || ctrl == nullptr)
                                    {
                                        return S_OK;
                                    }
                                    mController = ctrl;
                                    mController->get_CoreWebView2(&mWebView);
                                    if (mWebView != nullptr)
                                    {
                                        Microsoft::WRL::ComPtr<ICoreWebView2Settings> settings;
                                        if (SUCCEEDED(mWebView->get_Settings(&settings)) && settings != nullptr)
                                        {
                                            settings->put_AreDefaultContextMenusEnabled(FALSE);
                                            settings->put_AreDevToolsEnabled(FALSE);
                                            settings->put_IsStatusBarEnabled(FALSE);
                                        }
                                        EventRegistrationToken tok{};
                                        mWebView->add_NewWindowRequested(
                                            Callback<ICoreWebView2NewWindowRequestedEventHandler>(
                                                [](ICoreWebView2*, ICoreWebView2NewWindowRequestedEventArgs* args) -> HRESULT {
                                                    LPWSTR uri = nullptr;
                                                    if (SUCCEEDED(args->get_Uri(&uri)) && uri != nullptr)
                                                    {
                                                        OpenExternalUrl(WideToUtf8(uri));
                                                        CoTaskMemFree(uri);
                                                    }
                                                    args->put_Handled(TRUE);
                                                    return S_OK;
                                                })
                                                .Get(),
                                            &tok);
                                    }
                                    ApplyState();
                                    return S_OK;
                                })
                                .Get());
                        return S_OK;
                    })
                    .Get());
            (void)hr;
        }

        ~Win32YouTubeWebView()
        {
            *mAlive = false;
            if (mController != nullptr)
            {
                mController->Close();
                mController.Reset();
            }
            mWebView.Reset();
            if (mUninit)
            {
                CoUninitialize();
            }
        }

        void Update(const std::string& url, float x, float y, float w, float h, bool visible)
        {
            mUrl = url;
            mX = x;
            mY = y;
            mW = w;
            mH = h;
            mVisible = visible && !url.empty();
            ApplyState();
        }

    private:
        void ApplyState()
        {
            if (mController == nullptr || mWebView == nullptr)
            {
                return;
            }
            const float dpi = static_cast<float>(GetDpiForWindow(mParent)) / 96.0f;
            const float scale = dpi > 0.5f ? dpi : 1.0f;
            RECT bounds{};
            bounds.left = static_cast<LONG>(mX * scale);
            bounds.top = static_cast<LONG>(mY * scale);
            bounds.right = static_cast<LONG>((mX + std::max(1.0f, mW)) * scale);
            bounds.bottom = static_cast<LONG>((mY + std::max(1.0f, mH)) * scale);
            mController->put_Bounds(bounds);
            mController->put_IsVisible(mVisible ? TRUE : FALSE);

            const std::string target = mUrl.empty() ? "about:blank" : mUrl;
            if (target != mNavigatedUrl)
            {
                mNavigatedUrl = target;
                mWebView->Navigate(Utf8ToWide(target).c_str());
            }
        }

        HWND mParent = nullptr;
        bool mUninit = false;
        std::shared_ptr<bool> mAlive = std::make_shared<bool>(true);
        Microsoft::WRL::ComPtr<ICoreWebView2Controller> mController;
        Microsoft::WRL::ComPtr<ICoreWebView2> mWebView;
        std::string mUrl;
        std::string mNavigatedUrl;
        float mX = 0.0f;
        float mY = 0.0f;
        float mW = 360.0f;
        float mH = 202.0f;
        bool mVisible = false;
    };

    std::unique_ptr<Win32YouTubeWebView> mYouTubePlayer;
#endif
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
        const auto resolved = bridge->ResolveLayoutImage(image_id);
        return resolved.empty() ? nullptr : DupString(resolved);
    }

    void ssg_bridge_http_request(SsgRuneBridge* bridge, const char* request_id, const char* method, const char* url,
                                 const char* headers_json, const char* body, int32_t body_len, int32_t as_binary)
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

    void ssg_bridge_open_url(const char* url_utf8)
    {
        if (url_utf8 != nullptr)
        {
            OpenExternalUrl(url_utf8);
        }
    }

    void ssg_bridge_youtube_player(SsgRuneBridge* bridge, const char* url_utf8, float x, float y, float w, float h,
                                   int32_t visible)
    {
        if (bridge == nullptr)
        {
            return;
        }
        bridge->UpdateYouTubePlayer(url_utf8 ? std::string(url_utf8) : std::string(), x, y, w, h, visible != 0);
    }
}
