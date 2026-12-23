/**
 * @file ConcurrentInstancesTests.cpp
 * @brief Several plugin instances may start, run and go at the same time in one process.
 *
 * A DAW can load a project's plugin instances on several threads, or add one while others play.
 * They share what is process-wide, above all the EffectRegistry: every controller's constructor
 * registers the built-in effects, and a composite comes and goes as it is saved or reloaded.
 *  - Controllers constructed and destroyed together, from the very first one in the process.
 *  - The same with a whole start-up in between: one profile opened, prepared and played by all.
 *  - The registry read on some threads while others register and unregister types.
 *  - Built-ins are registered once: a later instance changes nothing the others have looked up.
 *  - What a lookup returned stays valid once its type has been unregistered.
 */

#include <algorithm>
#include <atomic>
#include <barrier>
#include <chrono>
#include <cstdlib>
#include <exception>
#include <filesystem>
#include <functional>
#include <iostream>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#if defined(_WIN32) && defined(_DEBUG)
    #include <crtdbg.h>
#endif

#include "MessageThreadTestHost.h"
#include "PluginController.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectProcessor.h"
#include "dsp/EffectRegistry.h"
#include "dsp/effects/BuiltinEffects.h"

namespace fs = std::filesystem;
using namespace guitarfx;
using namespace std::chrono_literals;

namespace
{
constexpr int kInstances = 8;
constexpr double kSampleRate = 48000.0;
constexpr int kBlock = 128;

bool Check(bool condition, const std::string& what)
{
    std::cout << (condition ? "[PASS] " : "[FAIL] ") << what << "\n";
    return condition;
}

/// Runs `action(thread, round)` on `threads` threads, every round released together so that the
/// calls overlap. Answers what the first one to throw said, or an empty string.
std::string RunTogether(int threads, int rounds, const std::function<void(int, int)>& action)
{
    std::barrier start(threads);
    std::mutex errorMutex;
    std::string error;
    std::vector<std::thread> workers;

    for (int thread = 0; thread < threads; ++thread)
    {
        workers.emplace_back([&, thread] {
            for (int round = 0; round < rounds; ++round)
            {
                start.arrive_and_wait();

                try
                {
                    action(thread, round);
                }
                catch (const std::exception& e)
                {
                    const std::lock_guard<std::mutex> lock(errorMutex);
                    error = error.empty() ? e.what() : error;
                }
            }
        });
    }

    for (auto& worker : workers)
    {
        worker.join();
    }

    return error;
}

/// First, while nothing is registered yet: the constructors are what register the built-ins.
bool TestConstructedTogether(const fs::path& sandbox)
{
    std::atomic<int> incomplete{0};
    const auto error = RunTogether(kInstances, 25, [&](int, int) {
        test::PumpedTestHost host(sandbox, std::this_thread::get_id(), kSampleRate, kBlock);
        const PluginController controller(host);

        // The last built-in to be registered: whoever returns from the constructor has them all.
        if (!EffectRegistry::Instance().HasType(EffectGuids::kGuitarToMidi))
        {
            incomplete.fetch_add(1);
        }
    });

    bool passed = Check(error.empty(), "instances constructed and destroyed together " + error);
    passed = Check(incomplete.load() == 0, "every one of them had all the built-in effects") && passed;
    return passed;
}

/// Each thread is its instance's message thread, and all of them open the one profile, which the
/// first round has to create.
bool TestStartedTogether(const fs::path& sandbox)
{
    std::atomic<int> silent{0};
    const auto error = RunTogether(kInstances, 3, [&](int, int) {
        test::PumpedTestHost host(sandbox, std::this_thread::get_id(), kSampleRate, kBlock);
        PluginController controller(host);
        controller.Initialize();
        controller.Prepare(kSampleRate, kBlock);
        host.Pump();

        std::vector<float> inL(kBlock, 0.05f), inR(kBlock, 0.05f), outL(kBlock), outR(kBlock);
        float* inputs[] = {inL.data(), inR.data()};
        float* outputs[] = {outL.data(), outR.data()};
        bool processed = false;

        for (int block = 0; block < 20; ++block)
        {
            processed = controller.ProcessAudio(inputs, outputs, kBlock) || processed;
        }

        if (!processed || controller.SerializeState().empty())
        {
            silent.fetch_add(1);
        }

        controller.OnIdle();
        host.Pump();
    });

    bool passed = Check(error.empty(), "instances started, played and closed together " + error);
    passed = Check(silent.load() == 0, "every one of them processed audio and saved its state") && passed;
    return passed;
}

/// Two threads register and unregister a type each, as saving a composite does, and the rest read.
bool TestRegistryReadWhileItChanges()
{
    constexpr int kWriters = 2;
    constexpr int kChanges = 200; // about as long as one round of reading takes
    std::atomic<int> wrong{0};
    const auto error = RunTogether(kInstances, 10, [&](int thread, int) {
        auto& registry = EffectRegistry::Instance();

        if (thread < kWriters)
        {
            const std::string type = "concurrent-test-type-" + std::to_string(thread);
            EffectTypeInfo info;
            info.type = type;
            info.displayName = type;
            info.category = "utility";
            info.aliases = {type + "-alias"};
            info.parameters = {{"amount", "Amount", 0.5, 0.0, 1.0}};

            for (int i = 0; i < kChanges; ++i)
            {
                registry.Register(type, info, [] { return std::make_unique<PassthroughProcessor>(); });
                registry.Unregister(type);
            }

            return;
        }

        const auto info = registry.GetTypeInfo("concurrent-test-type-0-alias");
        const auto amount = registry.FindParameter("concurrent-test-type-1-alias", "amount");
        const auto gain = registry.Create(EffectGuids::kGain);
        const bool right = (!info || info->parameters.size() == 1) && (!amount || amount->maxValue == 1.0) && gain &&
                           registry.Resolve("gain") == EffectGuids::kGain && !registry.GetAllTypes().empty() &&
                           !registry.GetCategories().empty() && !registry.GetTypesByCategory("utility").empty();

        if (!right)
        {
            wrong.fetch_add(1);
        }
    });

    bool passed = Check(error.empty(), "the registry read while types come and go " + error);
    passed = Check(wrong.load() == 0, "every lookup was right") && passed;
    return passed;
}

/// An open instance re-resolves its automation whenever the registry changes.
bool TestBuiltinsRegisteredOnce(const fs::path& sandbox)
{
    auto& registry = EffectRegistry::Instance();
    const auto before = registry.GetGeneration();
    test::PumpedTestHost host(sandbox, std::this_thread::get_id(), kSampleRate, kBlock);
    const PluginController controller(host);
    return Check(registry.GetGeneration() == before, "another instance leaves the registry as it was");
}

bool TestLookupOutlivesItsType()
{
    auto& registry = EffectRegistry::Instance();
    EffectTypeInfo info;
    info.type = "concurrent-test-short-lived";
    info.parameters = {{"a parameter id too long to be stored in place", "Amount", 0.5, 0.0, 1.0}};
    const auto paramId = info.parameters.front().id;
    registry.Register(info.type, info, [] { return std::make_unique<PassthroughProcessor>(); });
    const auto found = registry.FindParameter(info.type, paramId);
    registry.Unregister(info.type);

    bool passed = Check(found && found->id == paramId, "a parameter looked up outlives its type");
    passed = Check(!registry.FindParameter(info.type, paramId), "and is no longer found") && passed;
    return passed;
}

bool Run()
{
    const fs::path sandbox = fs::temp_directory_path() / "guitarfx-concurrent-instances-tests";
    std::error_code ec;
    fs::remove_all(sandbox, ec);
    fs::create_directories(sandbox, ec);
    test::SetSettingsEnvRoot(sandbox);

    bool passed = TestConstructedTogether(sandbox);
    passed = TestStartedTogether(sandbox) && passed;
    passed = TestRegistryReadWhileItChanges() && passed;
    passed = TestBuiltinsRegisteredOnce(sandbox) && passed;
    passed = TestLookupOutlivesItsType() && passed;

    fs::remove_all(sandbox, ec);
    return passed;
}
} // namespace

int main()
{
    // A race this test exists to catch can abort the process; show how far it got, and send
    // a Debug CRT assertion to stderr rather than to a dialog nobody will click.
    std::cout << std::unitbuf;
#if defined(_WIN32) && defined(_DEBUG)

    for (const int report : {_CRT_ERROR, _CRT_ASSERT})
    {
        _CrtSetReportMode(report, _CRTDBG_MODE_FILE);
        _CrtSetReportFile(report, _CRTDBG_FILE_STDERR);
    }

#endif

    // A corrupted map can also loop for ever, which would otherwise hang ctest.
    std::atomic<bool> finished{false};
    std::thread watchdog([&finished] {
        const auto deadline = std::chrono::steady_clock::now() + 180s;

        while (!finished.load())
        {
            if (std::chrono::steady_clock::now() >= deadline)
            {
                std::cout << "[FAIL] watchdog: still running after 180 s\n";
                std::_Exit(3);
            }

            std::this_thread::sleep_for(100ms);
        }
    });

    const bool passed = Run();
    finished.store(true);
    watchdog.join();
    std::cout << (passed ? "ConcurrentInstancesTests PASSED\n" : "ConcurrentInstancesTests FAILED\n");
    return passed ? 0 : 1;
}
