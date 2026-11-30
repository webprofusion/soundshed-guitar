// Headless CLAP host that reports process memory while the plugin runs with no editor.
//
//   plugin-memory.exe <plugin.clap> [--instances N] [--seconds S] [--rate HZ] [--block N]
//                     [--state FILE] [--save-state FILE]
//
// It loads the plugin, creates N instances one after another, activates each, runs audio
// through it on its own thread and prints private bytes, working set, a committed-memory split
// and the thread count at every stage. It never asks for the GUI extension, so the numbers are
// the plugin as a DAW holds it with the editor closed. Windows only. See README.md.
#define NOMINMAX
#include <windows.h>
#include <psapi.h>
#include <tlhelp32.h>

#include <clap/clap.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <thread>
#include <vector>

namespace
{
std::atomic<bool> gCallbackRequested{false};

const void* HostGetExtension(const clap_host*, const char*) { return nullptr; }
void HostRequestRestart(const clap_host*) {}
void HostRequestProcess(const clap_host*) {}
void HostRequestCallback(const clap_host*) { gCallbackRequested = true; }

clap_host gHost = {CLAP_VERSION,       nullptr,           "plugin-memory",     "Soundshed", "", "1.0",
                   HostGetExtension, HostRequestRestart, HostRequestProcess, HostRequestCallback};

struct Options
{
    const char* plugin = nullptr;
    int instances = 2;
    double seconds = 20.0;
    double rate = 48000.0;
    uint32_t block = 64;
    const char* loadState = nullptr;
    const char* saveState = nullptr;
};

int ThreadCount()
{
    const DWORD pid = GetCurrentProcessId();
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    THREADENTRY32 te{sizeof(te)};
    int n = 0;
    if (Thread32First(snap, &te))
    {
        do
        {
            if (te.th32OwnerProcessID == pid)
                ++n;
        } while (Thread32Next(snap, &te));
    }
    CloseHandle(snap);
    return n;
}

double ProcessCpuSeconds()
{
    FILETIME created, exited, kernel, user;
    GetProcessTimes(GetCurrentProcess(), &created, &exited, &kernel, &user);
    auto toU64 = [](const FILETIME& f) { return (uint64_t(f.dwHighDateTime) << 32) | f.dwLowDateTime; };
    return double(toU64(kernel) + toU64(user)) / 1e7;
}

// One line per stage. "cpu" is the process's CPU time since the previous line, as a share of one core.
void Report(const char* stage)
{
    static double lastCpu = ProcessCpuSeconds();
    static auto lastWall = std::chrono::steady_clock::now();

    PROCESS_MEMORY_COUNTERS_EX pmc{};
    pmc.cb = sizeof(pmc);
    GetProcessMemoryInfo(GetCurrentProcess(), reinterpret_cast<PROCESS_MEMORY_COUNTERS*>(&pmc), sizeof(pmc));

    // Committed memory by type: private (heap, stacks, driver allocations), image (DLLs, mostly
    // shared and backed by the file), mapped (file mappings and shared sections).
    size_t priv = 0, image = 0, mapped = 0;
    MEMORY_BASIC_INFORMATION mbi;
    for (char* p = nullptr; VirtualQuery(p, &mbi, sizeof(mbi)); p = static_cast<char*>(mbi.BaseAddress) + mbi.RegionSize)
    {
        if (mbi.State != MEM_COMMIT)
            continue;
        if (mbi.Type == MEM_PRIVATE)
            priv += mbi.RegionSize;
        else if (mbi.Type == MEM_IMAGE)
            image += mbi.RegionSize;
        else if (mbi.Type == MEM_MAPPED)
            mapped += mbi.RegionSize;
    }

    const double cpu = ProcessCpuSeconds();
    const auto now = std::chrono::steady_clock::now();
    const double wall = std::chrono::duration<double>(now - lastWall).count();
    const double load = wall > 0.05 ? 100.0 * (cpu - lastCpu) / wall : 0.0;
    lastCpu = cpu;
    lastWall = now;

    constexpr double MB = 1048576.0;
    printf("%-36s private %7.1f MB  ws %7.1f MB | commit priv %7.1f  image %6.1f  mapped %6.1f MB | threads %3d | cpu %5.1f%%\n",
           stage, pmc.PrivateUsage / MB, pmc.WorkingSetSize / MB, priv / MB, image / MB, mapped / MB, ThreadCount(), load);
    fflush(stdout);
}

struct Instance
{
    const clap_plugin* plugin = nullptr;
    uint32_t inChannels = 2;
    uint32_t outChannels = 2;
    std::thread audio;
    std::atomic<bool> run{false};
    std::atomic<uint64_t> blocks{0};
    double inSquares = 0.0; // written by the audio thread, read after it joins
    double outSquares = 0.0;
};

// Pumps the Win32 queue (JUCE's message thread is the thread that created the instance) and
// answers request_callback, for `seconds`.
void PumpMainThread(double seconds, const std::vector<Instance>& instances)
{
    const auto end = std::chrono::steady_clock::now() + std::chrono::duration<double>(seconds);
    while (std::chrono::steady_clock::now() < end)
    {
        MSG msg;
        while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE))
        {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if (gCallbackRequested.exchange(false))
        {
            for (const auto& inst : instances)
                if (inst.plugin)
                    inst.plugin->on_main_thread(inst.plugin);
        }
        MsgWaitForMultipleObjects(0, nullptr, FALSE, 5, QS_ALLINPUT);
    }
}

const clap_input_events_t kNoInputEvents = {
    nullptr, [](const clap_input_events*) -> uint32_t { return 0; },
    [](const clap_input_events*, uint32_t) -> const clap_event_header_t* { return nullptr; }};
const clap_output_events_t kDiscardOutputEvents = {nullptr,
                                                   [](const clap_output_events*, const clap_event_header_t*) { return true; }};

// Runs blocks in real time. The input is a 110 Hz sawtooth at about -17 dBFS RMS, so the
// mixer's silence sleep never kicks in and every node in the chain runs.
void AudioThread(Instance* inst, const Options* opt)
{
    const uint32_t n = opt->block;
    std::vector<std::vector<float>> in(inst->inChannels, std::vector<float>(n));
    std::vector<std::vector<float>> out(inst->outChannels, std::vector<float>(n));
    std::vector<float*> inPtrs, outPtrs;
    for (auto& c : in)
        inPtrs.push_back(c.data());
    for (auto& c : out)
        outPtrs.push_back(c.data());

    inst->plugin->start_processing(inst->plugin);
    double phase = 0.0;
    int64_t steadyTime = 0;
    const auto period = std::chrono::duration_cast<std::chrono::steady_clock::duration>(std::chrono::duration<double>(n / opt->rate));
    auto next = std::chrono::steady_clock::now();
    while (inst->run)
    {
        for (uint32_t i = 0; i < n; ++i)
        {
            const float v = 0.25f * float(2.0 * phase - 1.0);
            phase += 110.0 / opt->rate;
            if (phase >= 1.0)
                phase -= 1.0;
            for (auto& c : in)
                c[i] = v;
        }
        clap_audio_buffer_t inBuf{inPtrs.data(), nullptr, inst->inChannels, 0, 0};
        clap_audio_buffer_t outBuf{outPtrs.data(), nullptr, inst->outChannels, 0, 0};
        clap_process_t process{};
        process.steady_time = steadyTime;
        process.frames_count = n;
        process.audio_inputs = &inBuf;
        process.audio_inputs_count = inst->inChannels ? 1 : 0;
        process.audio_outputs = &outBuf;
        process.audio_outputs_count = inst->outChannels ? 1 : 0;
        process.in_events = &kNoInputEvents;
        process.out_events = &kDiscardOutputEvents;
        inst->plugin->process(inst->plugin, &process);

        for (uint32_t i = 0; i < n; ++i)
        {
            if (inst->inChannels)
                inst->inSquares += double(in[0][i]) * in[0][i];
            if (inst->outChannels)
                inst->outSquares += double(out[0][i]) * out[0][i];
        }
        steadyTime += n;
        ++inst->blocks;
        next += period;
        std::this_thread::sleep_until(next);
    }
    inst->plugin->stop_processing(inst->plugin);
}

bool LoadState(const clap_plugin* plugin, const char* path)
{
    auto state = static_cast<const clap_plugin_state_t*>(plugin->get_extension(plugin, CLAP_EXT_STATE));
    FILE* f = fopen(path, "rb");
    if (!state || !f)
    {
        if (f)
            fclose(f);
        return false;
    }
    clap_istream_t is{f, [](const clap_istream* s, void* buf, uint64_t size) -> int64_t {
                          return int64_t(fread(buf, 1, size_t(size), static_cast<FILE*>(s->ctx)));
                      }};
    const bool ok = state->load(plugin, &is);
    fclose(f);
    return ok;
}

bool SaveState(const clap_plugin* plugin, const char* path)
{
    auto state = static_cast<const clap_plugin_state_t*>(plugin->get_extension(plugin, CLAP_EXT_STATE));
    FILE* f = fopen(path, "wb");
    if (!state || !f)
    {
        if (f)
            fclose(f);
        return false;
    }
    clap_ostream_t os{f, [](const clap_ostream* s, const void* buf, uint64_t size) -> int64_t {
                          return int64_t(fwrite(buf, 1, size_t(size), static_cast<FILE*>(s->ctx)));
                      }};
    const bool ok = state->save(plugin, &os);
    fclose(f);
    return ok;
}

bool ParseOptions(int argc, char** argv, Options& opt)
{
    for (int i = 1; i < argc; ++i)
    {
        const std::string a = argv[i];
        const bool hasValue = i + 1 < argc;
        if (a == "--instances" && hasValue)
            opt.instances = std::max(1, atoi(argv[++i]));
        else if (a == "--seconds" && hasValue)
            opt.seconds = std::max(1.0, atof(argv[++i]));
        else if (a == "--rate" && hasValue)
            opt.rate = atof(argv[++i]);
        else if (a == "--block" && hasValue)
            opt.block = uint32_t(std::max(1, atoi(argv[++i])));
        else if (a == "--state" && hasValue)
            opt.loadState = argv[++i];
        else if (a == "--save-state" && hasValue)
            opt.saveState = argv[++i];
        else if (!a.empty() && a[0] != '-' && !opt.plugin)
            opt.plugin = argv[i];
        else
            return false;
    }
    return opt.plugin != nullptr;
}
} // namespace

int main(int argc, char** argv)
{
    Options opt;
    if (!ParseOptions(argc, argv, opt))
    {
        printf("usage: plugin-memory <plugin.clap> [--instances N] [--seconds S] [--rate HZ] [--block N]\n"
               "                     [--state FILE] [--save-state FILE]\n");
        return 2;
    }
    timeBeginPeriod(1);

    Report("0 host only");
    HMODULE dll = LoadLibraryA(opt.plugin);
    if (!dll)
    {
        printf("LoadLibrary failed (%lu): %s\n", GetLastError(), opt.plugin);
        return 1;
    }
    Report("1 DLL loaded");
    auto entry = reinterpret_cast<const clap_plugin_entry_t*>(GetProcAddress(dll, "clap_entry"));
    if (!entry || !entry->init(opt.plugin))
    {
        printf("clap_entry init failed\n");
        return 1;
    }
    Report("2 clap_entry init");
    auto factory = static_cast<const clap_plugin_factory_t*>(entry->get_factory(CLAP_PLUGIN_FACTORY_ID));
    if (!factory || factory->get_plugin_count(factory) == 0)
    {
        printf("no plugin factory\n");
        return 1;
    }
    const clap_plugin_descriptor_t* desc = factory->get_plugin_descriptor(factory, 0);
    printf("plugin: %s %s (%s); %d instance(s), %.0f s each, %.0f Hz / %u\n", desc->name, desc->version, desc->id,
           opt.instances, opt.seconds, opt.rate, opt.block);

    std::vector<Instance> instances(opt.instances);
    char label[96];
    for (int k = 0; k < opt.instances; ++k)
    {
        Instance& inst = instances[k];
        inst.plugin = factory->create_plugin(factory, &gHost, desc->id);
        if (!inst.plugin || !inst.plugin->init(inst.plugin))
        {
            printf("create_plugin/init failed\n");
            return 1;
        }
        // Let posted work (preset build, deferred restore) run before measuring.
        PumpMainThread(2.0, instances);
        snprintf(label, sizeof label, "3.%d created + init", k + 1);
        Report(label);

        if (opt.loadState)
        {
            if (!LoadState(inst.plugin, opt.loadState))
                printf("state load failed: %s\n", opt.loadState);
            PumpMainThread(2.0, instances);
            snprintf(label, sizeof label, "3.%d state loaded", k + 1);
            Report(label);
        }

        if (auto ports = static_cast<const clap_plugin_audio_ports_t*>(inst.plugin->get_extension(inst.plugin, CLAP_EXT_AUDIO_PORTS)))
        {
            clap_audio_port_info_t info{};
            inst.inChannels = ports->count(inst.plugin, true) && ports->get(inst.plugin, 0, true, &info) ? info.channel_count : 0;
            inst.outChannels = ports->count(inst.plugin, false) && ports->get(inst.plugin, 0, false, &info) ? info.channel_count : 0;
        }
        if (!inst.plugin->activate(inst.plugin, opt.rate, opt.block, opt.block))
        {
            printf("activate failed\n");
            return 1;
        }
        snprintf(label, sizeof label, "4.%d activated (%u in, %u out)", k + 1, inst.inChannels, inst.outChannels);
        Report(label);

        inst.run = true;
        inst.audio = std::thread(AudioThread, &inst, &opt);
        PumpMainThread(opt.seconds / 2, instances);
        snprintf(label, sizeof label, "5.%d processing, %.0f s", k + 1, opt.seconds / 2);
        Report(label);
        PumpMainThread(opt.seconds / 2, instances);
        snprintf(label, sizeof label, "6.%d processing, %.0f s", k + 1, opt.seconds);
        Report(label);
    }

    for (auto& inst : instances)
    {
        inst.run = false;
        inst.audio.join();
    }
    for (int k = 0; k < opt.instances; ++k)
    {
        const Instance& inst = instances[k];
        const double frames = double(inst.blocks.load()) * opt.block;
        auto dbfs = [&](double squares) { return 10.0 * std::log10(squares / std::max(frames, 1.0) + 1e-30); };
        printf("instance %d: %llu blocks, input %.1f dBFS RMS, output %.1f dBFS RMS\n", k + 1,
               static_cast<unsigned long long>(inst.blocks.load()), dbfs(inst.inSquares), dbfs(inst.outSquares));
    }
    if (opt.saveState && !SaveState(instances[0].plugin, opt.saveState))
        printf("state save failed: %s\n", opt.saveState);

    for (auto& inst : instances)
    {
        inst.plugin->deactivate(inst.plugin);
        inst.plugin->destroy(inst.plugin);
        inst.plugin = nullptr;
    }
    PumpMainThread(1.0, instances);
    Report("7 all destroyed");
    entry->deinit();
    return 0;
}
