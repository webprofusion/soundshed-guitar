#include "RuneBridgePlatform.h"

#include "util/PathEncoding.h"

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <thread>
#include <vector>

#ifdef _WIN32
#include "Win32WebView2Base.h"
#include <mmsystem.h>
#include <shellapi.h>
#include <shobjidl.h>
#else
#if defined(__APPLE__)
#include <TargetConditionals.h>
#endif
#if defined(__ANDROID__)
#include "AndroidHost.h"
#endif
#include <sys/wait.h>
#include <unistd.h>
#endif

namespace soundshed::rune_bridge
{

#ifdef _WIN32
namespace
{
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
} // namespace

bool HasNativeFileDialogs()
{
    return true;
}

guitarfx::BrowseFileResult RunPlatformOpenDialog(guitarfx::BrowseFileType type, const std::string& title)
{
    guitarfx::BrowseFileResult result;
    const HRESULT hrInit = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    IFileOpenDialog* dlg = nullptr;
    if (SUCCEEDED(CoCreateInstance(CLSID_FileOpenDialog, nullptr, CLSCTX_ALL, IID_IFileOpenDialog,
                                   reinterpret_cast<void**>(&dlg))))
    {
        if (!title.empty())
        {
            dlg->SetTitle(win32_wv2::Utf8ToWide(title).c_str());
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
                    result.path = guitarfx::util::PathFromUtf8(win32_wv2::WideToUtf8(pathW));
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

guitarfx::BrowseFileResult RunPlatformSaveDialog(guitarfx::BrowseFileType type, const std::string& title,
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
            dlg->SetTitle(win32_wv2::Utf8ToWide(title).c_str());
        }
        if (!defaultName.empty())
        {
            dlg->SetFileName(win32_wv2::Utf8ToWide(defaultName).c_str());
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
                    result.path = guitarfx::util::PathFromUtf8(win32_wv2::WideToUtf8(pathW));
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
    const auto w = win32_wv2::Utf8ToWide(url);
    ShellExecuteW(nullptr, L"open", w.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
}

HWND FindMainVisibleWindow()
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

bool RunWin32WaveOutPump(double sampleRate, int blockSize, const std::atomic<bool>& stopping,
                         const std::function<void(float**, float**, int)>& processBlock)
{
    if (std::getenv("SOUNDSHED_RUNE_NO_AUDIO") != nullptr)
    {
        return false;
    }

    HWAVEOUT hWaveOut = nullptr;
    HANDLE hWaveEvent = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    constexpr int kNumBufs = 4;
    std::vector<std::vector<int16_t>> pcmBufs(kNumBufs, std::vector<int16_t>(static_cast<size_t>(blockSize) * 2, 0));
    WAVEHDR hdrs[kNumBufs]{};

    WAVEFORMATEX wfx{};
    wfx.wFormatTag = WAVE_FORMAT_PCM;
    wfx.nChannels = 2;
    wfx.nSamplesPerSec = static_cast<DWORD>(sampleRate);
    wfx.wBitsPerSample = 16;
    wfx.nBlockAlign = wfx.nChannels * (wfx.wBitsPerSample / 8);
    wfx.nAvgBytesPerSec = wfx.nSamplesPerSec * wfx.nBlockAlign;

    if (!hWaveEvent || waveOutOpen(&hWaveOut, WAVE_MAPPER, &wfx, reinterpret_cast<DWORD_PTR>(hWaveEvent), 0,
                                   CALLBACK_EVENT) != MMSYSERR_NOERROR)
    {
        if (hWaveEvent)
        {
            CloseHandle(hWaveEvent);
        }
        return false;
    }

    for (int i = 0; i < kNumBufs; ++i)
    {
        hdrs[i].lpData = reinterpret_cast<LPSTR>(pcmBufs[i].data());
        hdrs[i].dwBufferLength = static_cast<DWORD>(pcmBufs[i].size() * sizeof(int16_t));
        waveOutPrepareHeader(hWaveOut, &hdrs[i], sizeof(WAVEHDR));
        hdrs[i].dwFlags |= WHDR_DONE;
    }

    std::vector<float> inL(static_cast<size_t>(blockSize), 0.0f);
    std::vector<float> inR(static_cast<size_t>(blockSize), 0.0f);
    std::vector<float> outL(static_cast<size_t>(blockSize), 0.0f);
    std::vector<float> outR(static_cast<size_t>(blockSize), 0.0f);
    float* inputs[2] = {inL.data(), inR.data()};
    float* outputs[2] = {outL.data(), outR.data()};

    while (!stopping.load(std::memory_order_acquire))
    {
        bool submittedAny = false;
        for (int i = 0; i < kNumBufs && !stopping.load(std::memory_order_acquire); ++i)
        {
            if ((hdrs[i].dwFlags & WHDR_DONE) == 0)
            {
                continue;
            }
            std::fill(inL.begin(), inL.end(), 0.0f);
            std::fill(inR.begin(), inR.end(), 0.0f);
            std::fill(outL.begin(), outL.end(), 0.0f);
            std::fill(outR.begin(), outR.end(), 0.0f);
            processBlock(inputs, outputs, blockSize);
            auto& pcm = pcmBufs[i];
            for (int s = 0; s < blockSize; ++s)
            {
                const float l = std::clamp(outL[static_cast<size_t>(s)], -1.0f, 1.0f);
                const float r = std::clamp(outR[static_cast<size_t>(s)], -1.0f, 1.0f);
                pcm[static_cast<size_t>(s) * 2] = static_cast<int16_t>(l * 32767.0f);
                pcm[static_cast<size_t>(s) * 2 + 1] = static_cast<int16_t>(r * 32767.0f);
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
    return true;
}

#else

#if defined(__APPLE__) && !TARGET_OS_IPHONE
namespace
{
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
} // namespace

bool HasNativeFileDialogs()
{
    return true;
}

guitarfx::BrowseFileResult RunPlatformOpenDialog(guitarfx::BrowseFileType type, const std::string& title)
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

guitarfx::BrowseFileResult RunPlatformSaveDialog(guitarfx::BrowseFileType /*type*/, const std::string& title,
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
#else
bool HasNativeFileDialogs()
{
    return false;
}

guitarfx::BrowseFileResult RunPlatformOpenDialog(guitarfx::BrowseFileType, const std::string&)
{
    return {};
}

guitarfx::BrowseFileResult RunPlatformSaveDialog(guitarfx::BrowseFileType, const std::string&, const std::string&)
{
    return {};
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
#elif defined(__ANDROID__)
    android::OpenUrl(url);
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

void RunSilentPump(double sampleRate, int blockSize, const std::atomic<bool>& stopping,
                   const std::function<void(float**, float**, int)>& processBlock)
{
    const auto samples = static_cast<size_t>(blockSize);
    std::vector<float> inL(samples);
    std::vector<float> inR(samples);
    std::vector<float> outL(samples);
    std::vector<float> outR(samples);
    float* inputs[2] = {inL.data(), inR.data()};
    float* outputs[2] = {outL.data(), outR.data()};

    const auto blockDuration =
        std::chrono::microseconds(static_cast<int64_t>(static_cast<double>(blockSize) / sampleRate * 1'000'000.0));
    auto nextTick = std::chrono::steady_clock::now();

    while (!stopping.load(std::memory_order_acquire))
    {
        for (auto* channel : {&inL, &inR, &outL, &outR})
        {
            std::fill(channel->begin(), channel->end(), 0.0f);
        }

        processBlock(inputs, outputs, blockSize);
        nextTick = std::max(nextTick + blockDuration, std::chrono::steady_clock::now());
        std::this_thread::sleep_until(nextTick);
    }
}

} // namespace soundshed::rune_bridge
