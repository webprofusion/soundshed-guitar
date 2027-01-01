#include "RuneUiLibrary.h"

#include "../JuceHttpTransport.h"

#include <atomic>
#include <mutex>

#if JUCE_WINDOWS
    #include <windows.h>
    #include <shlobj.h>
    #include <d3d12.h>
    #include <dxgi1_4.h>
    #include <wrl/client.h>
    #if defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
        #include <WebView2.h>
    #endif
#else
    #include <dlfcn.h>
#endif

namespace soundshed::rune_host
{
namespace
{
/// Keeps a loaded library in memory until the process ends. Rune leaves threads of its own running
/// for a moment after its window is gone, and unloading the code under them is a crash.
void keepLoaded(const juce::File& library)
{
#if JUCE_WINDOWS
    HMODULE module = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN, library.getFullPathName().toWideCharPointer(), &module);
#else
    dlopen(library.getFullPathName().toRawUTF8(), RTLD_NOW | RTLD_NODELETE);
#endif
}

#if JUCE_WINDOWS
/// Rune passes over the GPUs of Intel's fourth-generation (Haswell) chips, as Intel withdrew their
/// Direct3D 12 support.
bool isHaswellGpu(const DXGI_ADAPTER_DESC1& desc)
{
    const UINT family = desc.DeviceId >> 8;
    return desc.VendorId == 0x8086 && (family == 0x04 || family == 0x0A || family == 0x0C || family == 0x0D);
}

/// Windows' software renderer, which without a GPU is also listed as if it were one.
bool isSoftwareAdapter(const DXGI_ADAPTER_DESC1& desc)
{
    return (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE) != 0 || (desc.VendorId == 0x1414 && desc.DeviceId == 0x8C);
}

bool findUsableGpu()
{
    const auto dxgi = LoadLibraryExW(L"dxgi.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    const auto d3d12 = LoadLibraryExW(L"d3d12.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);

    if (dxgi == nullptr || d3d12 == nullptr)
    {
        return false;
    }

    using CreateFactory = HRESULT(WINAPI*)(REFIID, void**);
    const auto createFactory = reinterpret_cast<CreateFactory>(GetProcAddress(dxgi, "CreateDXGIFactory1"));
    const auto createDevice = reinterpret_cast<PFN_D3D12_CREATE_DEVICE>(GetProcAddress(d3d12, "D3D12CreateDevice"));
    Microsoft::WRL::ComPtr<IDXGIFactory4> factory;

    if (createFactory == nullptr || createDevice == nullptr || FAILED(createFactory(IID_PPV_ARGS(&factory))))
    {
        return false;
    }

    Microsoft::WRL::ComPtr<IDXGIAdapter1> adapter;

    for (UINT i = 0; SUCCEEDED(factory->EnumAdapters1(i, adapter.ReleaseAndGetAddressOf())); ++i)
    {
        DXGI_ADAPTER_DESC1 desc{};

        // With nowhere to put the device, this only asks whether one could be made.
        if (SUCCEEDED(adapter->GetDesc1(&desc)) && !isSoftwareAdapter(desc) && !isHaswellGpu(desc) &&
            SUCCEEDED(createDevice(adapter.Get(), D3D_FEATURE_LEVEL_11_0, __uuidof(ID3D12Device), nullptr)))
        {
            return true;
        }
    }

    return false;
}
#endif

struct SharedRuneApi
{
    std::mutex mutex;
    juce::DynamicLibrary lib;
    bool attempted = false;
    bool loaded = false;
    RuneApi api;
};

SharedRuneApi& sharedRuneApi()
{
    static SharedRuneApi instance;
    return instance;
}

#if JUCE_WINDOWS
constexpr const char* kRuneUiLibraryName = "soundshed_nano_rune_ui.dll";
#elif JUCE_MAC
constexpr const char* kRuneUiLibraryName = "libsoundshed_nano_rune_ui.dylib";
#else
constexpr const char* kRuneUiLibraryName = "libsoundshed_nano_rune_ui.so";
#endif

/// Where the installer puts the one copy that the app and every plugin format load. Only an
/// administrator can write to these folders, as code loaded into a host has to be.
juce::File installedRuneUiFolder()
{
#if JUCE_WINDOWS
    PWSTR path = nullptr;
    juce::File folder;

    if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_ProgramFilesCommon, 0, nullptr, &path)))
    {
        folder = juce::File(juce::String(path)).getChildFile("Soundshed").getChildFile(PRODUCT_NAME_WITHOUT_VERSION);
    }

    CoTaskMemFree(path);
    #if defined(_M_ARM64EC)
    // Beside the ARM64 one. An ARM64EC process loads x64 libraries, and not ARM64 ones.
    return folder == juce::File() ? folder : folder.getChildFile("x64");
    #else
    return folder;
    #endif
#elif JUCE_MAC
    return juce::File("/Library/Application Support")
        .getChildFile(PRODUCT_NAME_WITHOUT_VERSION)
        .getChildFile("resources");
#else
    return juce::File("/opt/Soundshed/soundshed-guitar");
#endif
}

/// Set when Rune could not load or start, for want of a GPU, say. It would fail again, so
/// the rest of this process uses another UI. The user's choice stays stored, for a later run to try.
std::atomic<bool> gRuneCannotStart{false};
} // namespace

bool RuneApi::loadFrom(juce::DynamicLibrary& lib, const juce::File& dllFile)
{
    if (!dllFile.existsAsFile() || !lib.open(dllFile.getFullPathName()))
    {
        return false;
    }

    keepLoaded(dllFile);
    abiVersion = reinterpret_cast<RuneUiFnAbiVersion>(lib.getFunction("rune_ui_abi_version"));
    prewarm = reinterpret_cast<RuneUiFnPrewarm>(lib.getFunction("rune_ui_prewarm"));
    create = reinterpret_cast<RuneUiFnCreate>(lib.getFunction("rune_ui_create"));
    destroy = reinterpret_cast<RuneUiFnDestroy>(lib.getFunction("rune_ui_destroy"));
    pushMessage = reinterpret_cast<RuneUiFnPushMessage>(lib.getFunction("rune_ui_push_message"));
    resize = reinterpret_cast<RuneUiFnResize>(lib.getFunction("rune_ui_resize"));
    setOrigin = reinterpret_cast<RuneUiFnSetOrigin>(lib.getFunction("rune_ui_set_window_origin"));
    frame = reinterpret_cast<RuneUiFnFrame>(lib.getFunction("rune_ui_frame"));
    wakeAfter = reinterpret_cast<RuneUiFnWakeAfter>(lib.getFunction("rune_ui_wake_after"));
    pointerMove = reinterpret_cast<RuneUiFnPointerMove>(lib.getFunction("rune_ui_pointer_move"));
    pointerButton = reinterpret_cast<RuneUiFnPointerButton>(lib.getFunction("rune_ui_pointer_button"));
    pointerLeave = reinterpret_cast<RuneUiFnPointerLeave>(lib.getFunction("rune_ui_pointer_leave"));
    pointerCancel = reinterpret_cast<RuneUiFnPointerCancel>(lib.getFunction("rune_ui_pointer_cancel"));
    wheel = reinterpret_cast<RuneUiFnWheel>(lib.getFunction("rune_ui_wheel"));
    key = reinterpret_cast<RuneUiFnKey>(lib.getFunction("rune_ui_key"));
    onChar = reinterpret_cast<RuneUiFnChar>(lib.getFunction("rune_ui_char"));
    takesKey = reinterpret_cast<RuneUiFnTakesKey>(lib.getFunction("rune_ui_takes_key"));
    focus = reinterpret_cast<RuneUiFnFocus>(lib.getFunction("rune_ui_focus"));
    getCursor = reinterpret_cast<RuneUiFnGetCursor>(lib.getFunction("rune_ui_get_cursor"));
    return abiVersion != nullptr && abiVersion() == RUNE_UI_ABI_VERSION && create != nullptr && destroy != nullptr &&
           pushMessage != nullptr && resize != nullptr && frame != nullptr && wakeAfter != nullptr &&
           pointerMove != nullptr && pointerButton != nullptr && pointerLeave != nullptr && pointerCancel != nullptr &&
           wheel != nullptr && key != nullptr && onChar != nullptr && takesKey != nullptr && focus != nullptr &&
           getCursor != nullptr;
}

juce::File findRuneUiDll()
{
    if (const auto envPath = juce::SystemStats::getEnvironmentVariable("SOUNDSHED_RUNE_UI_DLL", {});
        juce::File::isAbsolutePath(envPath))
    {
        if (const juce::File f(envPath); f.existsAsFile())
        {
            return f;
        }
    }

    const auto binary = juce::File::getSpecialLocation(juce::File::currentExecutableFile);

    if (auto f = binary.getSiblingFile(kRuneUiLibraryName); f.existsAsFile())
    {
        return f;
    }

#ifdef SOUNDSHED_RUNE_UI_DEV_CRATE_DIR

    // A build run from the repository it was made in takes what cargo last built there. An
    // installed one never looks: on another PC anyone might have made that folder.
    if (const juce::File crate(juce::String::fromUTF8(SOUNDSHED_RUNE_UI_DEV_CRATE_DIR));
        binary.isAChildOf(crate.getParentDirectory()))
    {
        for (const auto* profile : {"release", "debug"})
        {
            if (auto f = crate.getChildFile("target").getChildFile(profile).getChildFile(kRuneUiLibraryName);
                f.existsAsFile())
            {
                return f;
            }
        }
    }

#endif

    const auto installed = installedRuneUiFolder();
    return installed == juce::File() ? installed : installed.getChildFile(kRuneUiLibraryName);
}

bool acquireSharedRuneApi(RuneApi& outApi)
{
    auto& shared = sharedRuneApi();
    std::lock_guard<std::mutex> lock(shared.mutex);

    if (!shared.attempted)
    {
        shared.attempted = true;
        const auto dll = findRuneUiDll();
        shared.loaded = dll.existsAsFile() && shared.api.loadFrom(shared.lib, dll);
    }

    if (!shared.loaded)
    {
        return false;
    }

    outApi = shared.api;
    return true;
}

bool isRuneMarkedUnavailable()
{
    return gRuneCannotStart.load(std::memory_order_relaxed);
}

void markRuneUnavailable()
{
    gRuneCannotStart.store(true, std::memory_order_relaxed);
}

bool drawsInSoftwareOnly()
{
#if JUCE_WINDOWS
    static const bool softwareOnly = !findUsableGpu();
    return softwareOnly;
#else
    return false;
#endif
}

bool webView2CanStart()
{
#if JUCE_WINDOWS && defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
    static const bool canStart = [] {
        LPWSTR version = nullptr;
        const bool found =
            SUCCEEDED(GetAvailableCoreWebView2BrowserVersionString(nullptr, &version)) && version != nullptr;
        CoTaskMemFree(version);
        return found;
    }();
    return canStart;
#else
    return false;
#endif
}

std::shared_ptr<guitarfx::net::HttpTransport> makeHttpTransport()
{
#if JUCE_WINDOWS || JUCE_MAC || JUCE_IOS || JUCE_LINUX
    return guitarfx::net::MakePlatformTransport();
#else
    return std::make_shared<JuceHttpTransport>();
#endif
}

bool isToneSharingSessionRequest(const std::string& requestId)
{
    return requestId.rfind("ts-pub:put-", 0) != 0 &&
           (requestId.rfind("ts-", 0) == 0 || requestId.rfind("community-", 0) == 0);
}
} // namespace soundshed::rune_host
