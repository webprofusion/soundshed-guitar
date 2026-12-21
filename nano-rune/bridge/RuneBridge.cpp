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
#include "Win32PracticeTabWebView.h"
#include "Win32YouTubeWebView.h"
#endif
#else
#if defined(__APPLE__)
#include <TargetConditionals.h>
#endif
#include <sys/wait.h>
#include <unistd.h>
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
std::string EscapeAppleScript(const std::string& raw)
{
    std::string out;
    out.reserve(raw.size() + 8);
    for (char c : raw)
    {
        if (c == '"' || c == '\\')
        {
            out.push_back('\\');
        }
        if (c != '\n' && c != '\r')
        {
            out.push_back(c);
        }
    }
    return out;
}

#if defined(__APPLE__) && !TARGET_OS_IPHONE
std::string RunPosixCapture(const std::vector<std::string>& args)
{
    if (args.empty())
    {
        return {};
    }
    int fds[2]{-1, -1};
    if (pipe(fds) != 0)
    {
        return {};
    }
    const pid_t pid = fork();
    if (pid == 0)
    {
        close(fds[0]);
        dup2(fds[1], STDOUT_FILENO);
        close(fds[1]);
        std::vector<char*> argv;
        argv.reserve(args.size() + 1);
        for (const auto& a : args)
        {
            argv.push_back(const_cast<char*>(a.c_str()));
        }
        argv.push_back(nullptr);
        execv(argv[0], argv.data());
        _exit(127);
    }
    close(fds[1]);
    std::string out;
    if (pid > 0)
    {
        char buf[512];
        ssize_t n = 0;
        while ((n = read(fds[0], buf, sizeof(buf))) > 0)
        {
            out.append(buf, static_cast<size_t>(n));
        }
        int status = 0;
        waitpid(pid, &status, 0);
        if (!WIFEXITED(status) || WEXITSTATUS(status) != 0)
        {
            out.clear();
        }
    }
    close(fds[0]);
    while (!out.empty() && (out.back() == '\n' || out.back() == '\r'))
    {
        out.pop_back();
    }
    return out;
}

guitarfx::BrowseFileResult RunMacOpenDialog(guitarfx::BrowseFileType type, const std::string& title)
{
    guitarfx::BrowseFileResult result;
    const std::string prompt = EscapeAppleScript(title.empty() ? "Select File" : title);
    std::string script = (type == guitarfx::BrowseFileType::Folder)
                             ? ("POSIX path of (choose folder with prompt \"" + prompt + "\")")
                             : ("POSIX path of (choose file with prompt \"" + prompt + "\")");
    const std::string chosen = RunPosixCapture({"/usr/bin/osascript", "-e", script});
    if (!chosen.empty())
    {
        result.success = true;
        result.path = guitarfx::util::PathFromUtf8(chosen);
    }
    return result;
}

guitarfx::BrowseFileResult RunMacSaveDialog(guitarfx::BrowseFileType /*type*/, const std::string& title,
                                            const std::string& defaultName)
{
    guitarfx::BrowseFileResult result;
    const std::string prompt = EscapeAppleScript(title.empty() ? "Save File" : title);
    std::string script = "POSIX path of (choose file name with prompt \"" + prompt + "\"";
    if (!defaultName.empty())
    {
        script += " default name \"" + EscapeAppleScript(defaultName) + "\"";
    }
    script += ")";
    const std::string chosen = RunPosixCapture({"/usr/bin/osascript", "-e", script});
    if (!chosen.empty())
    {
        result.success = true;
        result.path = guitarfx::util::PathFromUtf8(chosen);
    }
    return result;
}
#endif

void OpenExternalUrl(const std::string& url)
{
    if (url.rfind("https://", 0) != 0 && url.rfind("http://", 0) != 0)
    {
        return;
    }
#if defined(__APPLE__) && TARGET_OS_IPHONE
    (void)url;
#else
    // Double-fork and reap the immediate child so the launched helper never leaves a zombie process.
    const pid_t pid = fork();
    if (pid == 0)
    {
        const pid_t grand = fork();
        if (grand == 0)
        {
#if defined(__APPLE__)
            execl("/usr/bin/open", "open", url.c_str(), static_cast<char*>(nullptr));
#else
            execlp("xdg-open", "xdg-open", url.c_str(), static_cast<char*>(nullptr));
#endif
            _exit(127);
        }
        _exit(0);
    }
    if (pid > 0)
    {
        int status = 0;
        waitpid(pid, &status, 0);
    }
#endif
}
#endif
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
                    OpenExternalUrl(parsed.value("url", ""));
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
        mHttpWorkers->Run([this, requestId = std::move(requestId), method = std::move(method), url = std::move(url),
                           headersJson = std::move(headersJson), body = std::move(body), asBinary]() {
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

            const auto res = mHttpWorkers->Perform(req);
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
#ifdef _WIN32
        auto queue = mQueue;
        std::thread([queue, type, title, cb = std::move(callback)]() mutable {
            const auto res = RunWin32OpenDialog(type, title);
            queue->Post([cb = std::move(cb), res]() { cb(res); });
        }).detach();
#elif defined(__APPLE__) && !TARGET_OS_IPHONE
        auto queue = mQueue;
        std::thread([queue, type, title, cb = std::move(callback)]() mutable {
            const auto res = RunMacOpenDialog(type, title);
            queue->Post([cb = std::move(cb), res]() { cb(res); });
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
        auto queue = mQueue;
        std::thread([queue, type, title, defaultName, cb = std::move(callback)]() mutable {
            const auto res = RunWin32SaveDialog(type, title, defaultName);
            queue->Post([cb = std::move(cb), res]() { cb(res); });
        }).detach();
#elif defined(__APPLE__) && !TARGET_OS_IPHONE
        auto queue = mQueue;
        std::thread([queue, type, title, defaultName, cb = std::move(callback)]() mutable {
            const auto res = RunMacSaveDialog(type, title, defaultName);
            queue->Post([cb = std::move(cb), res]() { cb(res); });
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
            while (!mAudioStopping.load(std::memory_order_acquire))
            {
                bool submittedAny = false;
                for (int i = 0; i < kNumBufs && !mAudioStopping.load(std::memory_order_acquire); ++i)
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

        while (!mAudioStopping.load(std::memory_order_acquire))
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
    std::mutex mControllerMutex;
    std::unique_ptr<guitarfx::PluginController> mController;

    std::thread mEngineThread;
    std::thread mAudioThread;
    std::thread::id mEngineThreadId;
    std::atomic<bool> mReady{false};
    std::atomic<bool> mAudioStopping{false};
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
    std::shared_ptr<TaskQueue> mQueue = std::make_shared<TaskQueue>();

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
            mYouTubePlayer = std::make_unique<soundshed::Win32YouTubeWebView>(
                host, GetUserDataPath() / "RuneWebView2" / "youtube", [](const std::string& u) { OpenExternalUrl(u); },
                true);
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
            HWND host = FindMainVisibleWindow();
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
                OpenExternalUrl(url_utf8);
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
