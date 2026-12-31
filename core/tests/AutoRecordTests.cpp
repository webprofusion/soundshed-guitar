/**
 * @file AutoRecordTests.cpp
 * @brief Auto Record: the last minutes of dry guitar, kept in memory and made into a riff take after
 *        they were played (controller/AutoRecordBuffer.h, AutoRecordService.h).
 *
 *  - the buffer keeps the newest window of playing, sample for sample, across its wrap
 *  - it pauses after a silence and starts again with the moment before the note; a rest shorter
 *    than that is kept as long as it was
 *  - the last performance is found past a short knock after it, and ends with its ring-out
 *  - what was saved or thrown away is forgotten: what is played after it is a recording of its own
 *  - the audio thread allocates nothing, and a copy taken while it records has no torn samples
 *  - in the app: on by default, keeping makes a riff take marked round the performance, saving that
 *    crops it, the footswitch saves straight to the library, and off holds nothing
 *  - a block the engine gives up because the DSP lock is held is recorded all the same
 *  - a plugin never records
 *
 * Keep and Continue, which saves whole bars, is in AutoRecordBarsTests.cpp.
 */

#include "controller/AutoRecordService.h"
#include "dsp/effects/BuiltinEffects.h"

#include "AudioThreadAllocations.h"
#include "LooperControllerSession.h"
#include "MessageThreadTestHost.h"

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <functional>
#include <iostream>
#include <string>
#include <thread>
#include <vector>

namespace fs = std::filesystem;
using namespace guitarfx;
using looper_session::Check;
using looper_session::kBlock;
using looper_session::LooperHost;
using looper_session::Session;
using Fold = AutoRecordBuffer::InputFold;

namespace
{
/// Low, so that minutes are cheap.
constexpr double kRate = 8000.0;

std::int64_t Seconds(double seconds)
{
    return static_cast<std::int64_t>(seconds * kRate);
}

/// Plays into a buffer: a loud signal whose every sample says where it is, or silence.
struct Player
{
    AutoRecordBuffer& buffer;
    int block = 100;
    std::int64_t played = 0;

    static float Note(std::int64_t at)
    {
        return 0.25f + 0.5f * static_cast<float>(at % 100003) / 100003.0f;
    }

    void Run(double seconds, bool sound, float level = 1.0f)
    {
        std::vector<float> left(static_cast<std::size_t>(block));
        std::vector<float> right(static_cast<std::size_t>(block));

        for (std::int64_t end = played + Seconds(seconds); played < end;)
        {
            const int count = static_cast<int>(std::min<std::int64_t>(block, end - played));

            for (int i = 0; i < count; ++i, ++played)
            {
                left[static_cast<std::size_t>(i)] = sound ? level * Note(played) : 0.0f;
                right[static_cast<std::size_t>(i)] = -left[static_cast<std::size_t>(i)];
            }

            const float* inputs[2] = {left.data(), right.data()};
            buffer.Process(inputs, count, fold);
        }
    }

    Fold fold = Fold::Left;
};

/// Calls `underLock` where the engine asks for the device's channels: in Prepare(), holding the DSP
/// lock.
class LockProbeHost : public LooperHost
{
  public:
    using LooperHost::LooperHost;

    [[nodiscard]] AudioChannelCounts GetAudioChannelCounts() const override
    {
        if (underLock)
        {
            underLock();
        }

        return LooperHost::GetAudioChannelCounts();
    }

    std::function<void()> underLock;
};

bool Near(std::int64_t value, double seconds, double tolerance)
{
    return std::abs(static_cast<double>(value) / kRate - seconds) <= tolerance;
}

void TestRollsOver()
{
    AutoRecordBuffer buffer;
    buffer.Configure(kRate, Seconds(10), false);
    Player player{buffer, 333};
    AutoRecordBuffer::Recording take;
    Check(!buffer.Read(take), "an empty buffer has nothing to read");
    player.Run(37.3, true);

    Check(buffer.Read(take), "a full buffer reads");
    Check(static_cast<std::int64_t>(take.left.size()) == Seconds(10), "it holds exactly its window");
    Check(take.right.empty(), "a mono input is one channel");
    bool exact = true;

    for (std::size_t i = 0; i < take.left.size(); ++i)
    {
        exact = exact && take.left[i] == Player::Note(player.played - static_cast<std::int64_t>(take.left.size() - i));
    }

    Check(exact, "the window is the newest playing, in order, across the wrap");
}

void TestPausesInSilence()
{
    AutoRecordBuffer buffer;
    buffer.Configure(kRate, Seconds(60), false);
    Player player{buffer};
    player.Run(5, true);
    player.Run(4, false);
    player.Run(5, true);
    Check(Near(buffer.Poll().filled, 14, 0.01), "a rest is kept as long as it was");
    player.Run(300, false);
    Check(Near(buffer.Poll().filled, 14 + AutoRecordBuffer::kPauseAfterSeconds, 0.05),
          "a long silence stops the recording");
    Check(buffer.Poll().paused, "and it says so");
    player.Run(4, true);
    AutoRecordBuffer::Recording take;
    Check(buffer.Read(take) && take.segments.size() == 2, "playing again starts a second segment");
    Check(!buffer.Poll().paused, "and it records again");

    if (take.segments.size() == 2)
    {
        const auto& last = take.segments[1];
        Check(take.performance == 1, "the newest is the last performance");
        Check(Near(last.end - last.start, 4 + AutoRecordBuffer::kLeadInSeconds, 0.05),
              "it starts with the moment before the note");
        const auto start = static_cast<std::size_t>(last.start);
        Check(take.left[start] == 0.0f && take.left[start + static_cast<std::size_t>(Seconds(0.3))] != 0.0f,
              "the lead-in is the silence, then the note");
        Check(take.left.back() == Player::Note(player.played - 1), "and it runs to the last sample");
    }
}

void TestFindsThePerformance()
{
    AutoRecordBuffer buffer;
    buffer.Configure(kRate, Seconds(120), false);
    Player player{buffer};
    player.Run(20, true);
    player.Run(30, false);
    player.Run(0.2, true); // the guitar put down
    player.Run(30, false);
    AutoRecordBuffer::Recording take;
    Check(buffer.Read(take) && take.segments.size() == 2 && take.performance == 0,
          "a knock after the performance is not the last performance");
    Check(!take.segments.empty() && Near(take.segments[0].end, 20 + AutoRecordBuffer::kRingOutSeconds, 0.05),
          "a performance ends with its ring-out, not with the silence after");
    Check(buffer.Poll().performance == take.segments[0].end - take.segments[0].start,
          "the length told to the UI is the length kept");

    // Only the knock's silence left in the window: still something, never an empty list.
    AutoRecordBuffer tiny;
    tiny.Configure(kRate, Seconds(5), false);
    Player other{tiny};
    other.Run(4, true);
    other.Run(20, false);
    Check(tiny.Read(take) && !take.segments.empty(), "a window of silence still reads");
}

void TestClears()
{
    AutoRecordBuffer buffer;
    buffer.Configure(kRate, Seconds(60), false);
    Player player{buffer};
    AutoRecordBuffer::Recording take;

    // Cleared at once, as by the footswitch, and played again before the pause.
    player.Run(10, true);
    player.Run(2, false);
    Check(buffer.Read(take), "there is something to clear");
    buffer.ClearTo(take.end);
    Check(buffer.Poll().filled == 0 && buffer.Poll().performance == 0, "clearing empties it");
    player.Run(3, false);
    Check(buffer.Poll().filled == 0 && !buffer.Read(take), "the silence after it is not a recording");
    player.Run(5, true);
    Check(buffer.Read(take) && take.segments.size() == 1 &&
              Near(static_cast<std::int64_t>(take.left.size()), 5 + AutoRecordBuffer::kLeadInSeconds, 0.05),
          "the next recording starts with its own first note");
    Check(take.left.back() == Player::Note(player.played - 1) && take.segments[0].start == 0, "and holds only that");

    // Cleared once the pause has come, as after a while in New Riff.
    player.Run(2, false);
    Check(buffer.Read(take), "a second take");
    const auto second = take.end;
    player.Run(30, false);
    buffer.ClearTo(second);
    Check(buffer.Poll().filled == 0, "the rest of the pause goes with it");
    player.Run(4, true);
    Check(Near(buffer.Poll().filled, 4 + AutoRecordBuffer::kLeadInSeconds, 0.05), "and is not in the next");

    // Played on while the take waited: that is kept.
    Check(buffer.Read(take), "a third take");
    player.Run(6, true);
    buffer.ClearTo(take.end);
    Check(Near(buffer.Poll().filled, 6, 0.01) && !buffer.Poll().paused, "what was played since the take stays");
    buffer.ClearTo(second);
    Check(Near(buffer.Poll().filled, 6, 0.01), "an older take clears nothing more");

    // A take from before the length changed says nothing about the new buffer.
    Check(buffer.Read(take), "a fourth take");
    buffer.Configure(kRate, Seconds(30), false);
    player.Run(5, true);
    buffer.ClearTo(take.end);
    Check(Near(buffer.Poll().filled, 5, 0.01), "a take of the old buffer clears nothing in the new one");
}

void TestNoiseFloor()
{
    // Hiss at -52 dBFS, above the quietest threshold: it is learnt as the floor, and pauses.
    AutoRecordBuffer buffer;
    buffer.Configure(kRate, Seconds(60), false);
    Player player{buffer};
    player.Run(40, true, 0.0033f);
    Check(buffer.Poll().paused, "steady noise is not playing");
    player.Run(5, true);
    Check(!buffer.Poll().paused, "a note over the noise is");
    player.Run(50, true);
    Check(!buffer.Poll().paused && Near(buffer.Poll().filled, 60, 0.01), "playing without a gap never pauses");
}

void TestChannels()
{
    AutoRecordBuffer buffer;
    AutoRecordBuffer::Recording take;
    buffer.Configure(kRate, Seconds(10), true);
    Player player{buffer};
    player.fold = Fold::Stereo;
    player.Run(3, true);
    Check(buffer.Read(take) && take.right.size() == take.left.size() && take.right.back() == -take.left.back(),
          "stereo keeps both inputs");

    buffer.Configure(kRate, Seconds(10), false);
    Check(!buffer.Read(take), "a new shape starts empty");
    player.fold = Fold::Right;
    player.Run(3, true);
    Check(buffer.Read(take) && take.right.empty() && take.left.back() == -Player::Note(player.played - 1),
          "input 2 is the one channel");

    const float left[4] = {0.5f, 0.5f, 0.5f, 0.5f};
    const float* one[2] = {left, nullptr};
    buffer.Process(one, 4, Fold::Stereo);
    Check(buffer.Read(take) && take.left.back() == 0.5f, "a device with one input is read once");

    buffer.Configure(0.0, 0, false);
    player.Run(1, true);
    Check(!buffer.Read(take) && buffer.Poll().filled == 0, "off holds nothing");
}

/// The writer runs as fast as it can, far faster than an audio device, while the reader copies.
void TestThreads()
{
    AutoRecordBuffer buffer;
    buffer.Configure(kRate, Seconds(30), false);
    std::atomic<bool> stop{false};
    std::atomic<std::size_t> allocated{0};
    Player player{buffer, 64};
    std::thread audio([&]() {
        while (!stop.load())
        {
            player.Run(0.05, true);
            std::this_thread::sleep_for(std::chrono::microseconds(200));
        }
    });
    int reads = 0;
    bool whole = true;

    const auto until = std::chrono::steady_clock::now() + std::chrono::seconds(20);

    for (int n = 0; reads < 300 && std::chrono::steady_clock::now() < until; ++n)
    {
        AutoRecordBuffer::Recording take;

        if (n % 50 == 49)
        {
            buffer.Configure(kRate, Seconds(20 + n % 7), false);
        }

        if (!buffer.Read(take))
        {
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
            continue;
        }

        ++reads;

        // Every sample is the one after the one before it.
        for (std::size_t i = static_cast<std::size_t>(Seconds(0.5)); i < take.left.size(); ++i)
        {
            const float step = take.left[i] - take.left[i - 1];
            whole = whole && ((step > 0.0f && step < 0.0001f) || step < -0.4f);
        }
    }

    stop = true;
    audio.join();
    Check(reads == 300, "a copy can be taken while recording");
    Check(whole, "and has no torn samples");
    std::vector<float> input(512, 0.5f);
    const float* inputs[2] = {input.data(), nullptr};
    const auto allocations = audio_thread_allocations::CountOnAudioThread([&]() {
        for (int n = 0; n < 2000; ++n)
        {
            std::fill(input.begin(), input.end(), n % 1000 < 300 ? 0.5f : 0.0f);
            buffer.Process(inputs, 512, Fold::Left);
        }
    });
    Check(allocations.count == 0, "the audio thread allocates nothing");
}

void TestInTheApp(const fs::path& root)
{
    LockProbeHost host(root / "data", std::this_thread::get_id(), looper_session::kSampleRate, kBlock);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(looper_session::kSampleRate, kBlock);
    Session session{host, controller};
    session.Send({{"type", "getAutoRecordState"}});
    auto state = host.Last("autoRecordState");
    Check(state.value("available", false) && state.value("enabled", false) && state.value("seconds", 0) == 120,
          "on by default, for two minutes: " + state.dump());

    session.Send({{"type", "keepAutoRecord"}});
    Check(host.Count("riffCaptureStopped") == 0, "nothing played, nothing to keep");

    session.playing = true;
    session.Run(6.0);
    session.playing = false;
    session.Run(3.0);
    session.Send({{"type", "getAutoRecordState"}});
    state = host.Last("autoRecordState");
    Check(state.value("performanceSeconds", 0) == 7, "the state says how much was played: " + state.dump());

    session.Send({{"type", "keepAutoRecord"}});
    auto take = host.Last("riffCaptureStopped");
    const double rate = looper_session::kSampleRate;
    const double length = take.value("capturedSamples", 0) / rate;
    Check(take.value("source", "") == "autoRecord" && take.value("hasAudio", false), "keeping offers a riff take");
    Check(std::abs(length - 9.0) < 0.1, "of everything held: " + std::to_string(length));
    Check(std::abs(take.value("trimEndRatio", 0.0) * length - 7.0) < 0.1 && take.value("trimStartRatio", 1.0) < 0.01,
          "marked round the performance");
    session.Send({{"type", "getAutoRecordState"}});
    Check(host.Last("autoRecordState").value("filledSeconds", 0) >= 9, "keeping does not empty the buffer");

    // A second of blocks while the DSP lock is held elsewhere: the engine gives them up.
    bool gaveUp = false;
    host.underLock = [&]() {
        std::thread([&]() {
            std::vector<float> in(kBlock, 0.3f);
            std::vector<float> out(kBlock);
            float* inputs[2] = {in.data(), in.data()};
            float* outputs[2] = {out.data(), out.data()};

            for (int n = 0; n < static_cast<int>(rate) / kBlock; ++n)
            {
                gaveUp = !controller.ProcessAudio(inputs, outputs, kBlock);
            }
        }).join();
    };
    controller.Prepare(rate, kBlock);
    host.underLock = nullptr;
    session.Send({{"type", "getAutoRecordState"}});
    Check(gaveUp && host.Last("autoRecordState").value("filledSeconds", 0) == 10,
          "blocks the engine gives up are recorded, and the same device again keeps the buffer");

    session.Send({{"type", "saveRiffTake"},
                  {"title", "Kept"},
                  {"trimStartRatio", 3.0 / length},
                  {"trimEndRatio", 4.0 / length}});
    const auto saved = host.Last("riffSaved");
    const auto& riffs = saved["library"]["riffs"];
    Check(riffs.size() == 1, "the take is saved");

    if (riffs.size() == 1)
    {
        const auto& entry = riffs[0]["takes"][0];
        Check(std::abs(entry.value("fullDurationSec", 0.0) - 5.0) < 0.01, "cropped to the marks and 2 s either side");
        Check(std::abs(entry.value("durationSec", 0.0) - 1.0) < 0.01, "with the marks where they were");
        Check(std::abs(entry.value("trimStartRatio", 0.0) - 0.4) < 0.001, "in the file's own terms");
    }

    const auto filled = [&]() { return host.Last("autoRecordState").value("filledSeconds", 99); };
    Check(filled() == 1, "saving forgets the take, and keeps the second played since: " + std::to_string(filled()));

    // Thrown away, here after cropping it.
    session.Send({{"type", "keepAutoRecord"}});
    const std::string offered = host.Last("riffCaptureStopped").value("takeId", "");
    session.Send({{"type", "trimCapturedRiff"}, {"startRatio", 0.1}, {"endRatio", 0.9}});
    session.Send({{"type", "discardRiffTake"}, {"takeId", "another"}});
    session.Send({{"type", "getAutoRecordState"}});
    Check(filled() == 1 && host.Count("riffCaptureCanceled") == 0, "another take's discard is not this one's");
    session.Send({{"type", "discardRiffTake"}, {"takeId", offered}});
    Check(filled() == 0 && host.Last("riffCaptureCanceled").value("source", "") == "autoRecord",
          "throwing the take away forgets it");
    const int savedCount = host.Count("riffSaved");
    session.Send({{"type", "saveRiffTake"}, {"title", "Gone"}});
    Check(host.Count("riffSaved") == savedCount, "and it no longer waits to be saved");

    // The footswitch: a MIDI-mapped trigger, parked and drained.
    session.Send({{"type", "setAutoRecord"}, {"seconds", 30}});
    Check(host.Last("autoRecordState").value("seconds", 0) == 30 &&
              host.Last("autoRecordState").value("filledSeconds", 99) == 0,
          "a new length starts empty");
    session.playing = true;
    session.Run(4.5);
    const int stopped = host.Count("riffCaptureStopped");
    session.Send({{"type", "setAutomationSlot"},
                  {"slotId", "custom.keep"},
                  {"label", "Keep"},
                  {"address", "riffs.keepAutoRecord"}});
    session.Send({{"type", "setAutomationValue"}, {"slotId", "custom.keep"}, {"value", 1.0}});
    controller.DrainControlSurfaceRequests();
    const auto direct = host.Last("riffSaved");
    Check(direct.value("source", "") == "autoRecord" && direct["library"]["riffs"].size() == 2,
          "the footswitch saves to the library");
    Check(host.Count("riffCaptureStopped") == stopped, "without touching the take waiting to be saved");
    const std::string title = direct["library"]["riffs"].back().value("title", "");
    Check(filled() == 0, "and the buffer starts again");
    session.Send({{"type", "setAutomationValue"}, {"slotId", "custom.keep"}, {"value", 0.0}});
    session.Send({{"type", "setAutomationValue"}, {"slotId", "custom.keep"}, {"value", 1.0}});
    controller.DrainControlSurfaceRequests();
    Check(host.Count("riffSaved") == savedCount + 1, "a second press saves nothing twice");
    Check(title.rfind("Auto Record 20", 0) == 0 && title.find(':') == std::string::npos, "titled by when: " + title);

    session.Send({{"type", "setAutoRecord"}, {"enabled", false}});
    state = host.Last("autoRecordState");
    Check(!state.value("enabled", true) && state.value("seconds", 0) == 30 && state.value("effectiveSeconds", 9) == 0,
          "off keeps the length chosen and holds nothing");
    session.Send({{"type", "setAutoRecord"}, {"enabled", true}});
    session.Send({{"type", "setSetting"}, {"key", "features.recording.enabled"}, {"value", false}});
    session.Send({{"type", "getAutoRecordState"}});
    state = host.Last("autoRecordState");
    Check(!state.value("available", true) && state.value("effectiveSeconds", 9) == 0,
          "with Recording switched off there is no Auto Record");
}

void TestInAPlugin(const fs::path& root)
{
    test::PumpedTestHost host(root / "plugin", std::this_thread::get_id(), looper_session::kSampleRate, kBlock);
    nlohmann::json settings = nlohmann::json::object();
    AutoRecordService service(host, settings, []() {}, []() {}, [](const std::string&) {});
    service.ApplySettingsFromAppSettings();
    service.Prepare(looper_session::kSampleRate);
    std::vector<float> input(kBlock, 0.5f);
    const float* inputs[2] = {input.data(), input.data()};

    for (int n = 0; n < 1000; ++n)
    {
        service.Process(inputs, kBlock);
    }

    AutoRecordBuffer::Recording take;
    Check(!service.Read(take), "a plugin never records");
}

/// The standalone app's setting, read and left alone by a plugin.
void TestAPluginLeavesTheSetting(const fs::path& root)
{
    test::PumpedTestHost host(root / "plugin", std::this_thread::get_id(), looper_session::kSampleRate, kBlock);
    nlohmann::json settings = {{settings::kRiffLibraryAutoRecordEnabled, true},
                               {settings::kRiffLibraryAutoRecordSeconds, 60}};
    const auto saved = settings;
    int saves = 0;
    nlohmann::json state;
    MessageHandlerRegistry registry;
    AutoRecordService service(
        host, settings, [&]() { ++saves; }, []() {},
        [&](const std::string& message) { state = nlohmann::json::parse(message); });
    service.RegisterMessageHandlers(registry);
    service.ApplySettingsFromAppSettings();
    service.Prepare(looper_session::kSampleRate);
    const auto send = [&](const nlohmann::json& message) {
        registry.Dispatch(message.value("type", std::string()), message);
    };
    send({{"type", "getAutoRecordState"}});
    Check(!state.value("available", true) && state.value("effectiveSeconds", 1) == 0 &&
              state.value("filledSeconds", 1) == 0,
          "on in the settings, a plugin has no Auto Record and no buffer: " + state.dump());
    send({{"type", "setAutoRecord"}, {"enabled", false}, {"seconds", 120}});
    Check(settings == saved && saves == 0, "and does not change the setting: " + settings.dump());
}

/// A plugin that counts the errors it is told to show.
class PluginAppHost : public LooperHost
{
  public:
    using LooperHost::LooperHost;

    [[nodiscard]] bool IsStandalone() const override
    {
        return false;
    }

    void SendMessageToUI(const std::string& message) override
    {
        errors += nlohmann::json::parse(message, nullptr, false).value("type", std::string()) == "error" ? 1 : 0;
        LooperHost::SendMessageToUI(message);
    }

    int errors = 0;
};

/// A footswitch mapped to Keep in the app, then pressed in a DAW.
void TestAFootswitchInAPlugin(const fs::path& root)
{
    PluginAppHost host(root / "plugin-app", std::this_thread::get_id(), looper_session::kSampleRate, kBlock);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(looper_session::kSampleRate, kBlock);
    Session session{host, controller};
    session.playing = true;
    session.Run(5.0);
    session.Send({{"type", "setAutomationSlot"},
                  {"slotId", "custom.keep"},
                  {"label", "Keep"},
                  {"address", "riffs.keepAutoRecord"}});
    session.Send({{"type", "setAutomationValue"}, {"slotId", "custom.keep"}, {"value", 1.0}});
    controller.DrainControlSurfaceRequests();
    Check(host.Count("riffSaved") == 0 && host.errors == 0,
          "a footswitch keeps nothing in a plugin, and raises no error");
}
} // namespace

int main()
{
    const auto root = fs::temp_directory_path() /
                      ("auto_record_" + std::to_string(std::chrono::steady_clock::now().time_since_epoch().count()));
    fs::create_directories(root / "data");
    test::SetSettingsEnvRoot(root / "settings");
    RegisterAllEffects();
    TestRollsOver();
    TestPausesInSilence();
    TestFindsThePerformance();
    TestClears();
    TestNoiseFloor();
    TestChannels();
    TestThreads();
    TestInTheApp(root);
    TestInAPlugin(root);
    TestAPluginLeavesTheSetting(root);
    TestAFootswitchInAPlugin(root);
    std::error_code ec;
    fs::remove_all(root, ec);

    if (looper_session::gFailures > 0)
    {
        std::cerr << looper_session::gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "Auto Record: all checks passed\n";
    return 0;
}
