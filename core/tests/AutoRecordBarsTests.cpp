/**
 * @file AutoRecordBarsTests.cpp
 * @brief Auto Record's Keep and Continue, which saves whole bars (controller/BarCut.h). The rest of
 *        Auto Record is in AutoRecordTests.cpp.
 *
 *  - the bars are the click's when it ran through the performance, or counted from the first note
 *  - the click is followed sample for sample, and one that stopped or started again half way is not
 *    one click
 *  - it waits for a bar line still ahead, and the next one goes on from the same sample
 */

#include "controller/AutoRecordService.h"
#include "controller/BarCut.h"
#include "dsp/effects/BuiltinEffects.h"

#include "util/PathEncoding.h"
#include "util/Wav.h"

#include "LooperControllerSession.h"
#include "MessageThreadTestHost.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <iterator>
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

/// Bars of 1000 samples, four beats; playing that started at 100 and last sounded at `sound`.
BarCut Cut(std::int64_t sound, std::int64_t now, const std::function<void(AutoRecordBuffer::Segment&)>& change = {},
           BarMeter meter = {1000.0, 4, 0.0})
{
    AutoRecordBuffer::Segment segment;
    segment.start = 50;
    segment.firstNote = 100;
    segment.lastSound = sound;
    segment.end = now;

    if (change)
    {
        change(segment);
    }

    return CutToBars(segment, meter, now, 500);
}

void TestCutsToBars()
{
    const auto is = [](const BarCut& cut, std::int64_t start, std::int64_t end, int bars, const std::string& what) {
        Check(cut.start == start && cut.end == end && cut.bars == bars, what + ": " + std::to_string(cut.start) +
                                                                            " to " + std::to_string(cut.end) + ", " +
                                                                            std::to_string(cut.bars) + " bars");
    };

    // Without a click: from the first note.
    is(Cut(4200, 4200), 100, 4100, 4, "just past a line, the bars before it");
    is(Cut(4000, 4000), 100, 4100, 4, "just short of one, that line, still ahead");
    Check(Cut(4000, 4000).playing && !Cut(4000, 4600).playing, "a second after the last sound it is over");
    is(Cut(4000, 9000), 100, 4100, 4, "the silence after it does not count");
    is(Cut(500, 500), 100, 100, 0, "under half a bar is nothing");
    is(Cut(650, 650), 100, 1100, 1, "over half is one");
    is(Cut(9000, 9000, [](auto& s) { s.start = 0, s.firstNote = -2300; }), 700, 8700, 8,
       "with the beginning overwritten, the first line still held");

    // Bars that are not whole samples do not drift: 90 BPM in 6/8 and in 3/4, at 44.1 kHz.
    const double eighths = 44100.0 * 60.0 / 90.0 * 0.5 * 6.0;
    is(Cut(8821000, 8821000, {}, {eighths + 0.3, 6, 0.0}), 100,
       static_cast<std::int64_t>(std::llround(100 + 100 * (eighths + 0.3))), 100, "a hundred bars of 6/8");
    is(Cut(882000, 882000, {}, {44100.0 * 2.0, 3, 0.0}), 100, 882100, 10, "ten of 3/4");

    // With a click: on its lines, moved by the round trip.
    const auto click = [](double line) {
        return [line](AutoRecordBuffer::Segment& s) { s.clickLine = line, s.clickBar = 1000.0; };
    };
    is(Cut(4300, 4300, click(80)), 80, 4080, 4, "a note a little late is on the click's line");
    is(Cut(4300, 4300, click(160)), 160, 4160, 4, "and so is one a little early");
    is(Cut(4300, 4300, click(-9500)), 500, 4500, 4, "a pickup is outside");
    is(Cut(4300, 4300, click(80), {1000.0, 4, 30.0}), 110, 4110, 4, "the round trip is added");
    Check(Cut(4300, 4300, click(80)).onClick && !Cut(4300, 4300, click(80), {1200.0, 4, 0.0}).onClick,
          "a click at another tempo is not these bars'");

    // Going on from a cut at 0, with what was left of a note.
    const auto left = [](std::int64_t after) {
        return [after](AutoRecordBuffer::Segment& s) {
            s.start = 0, s.firstNote = 0, s.nextNote = 1700, s.nextNoteAfter = after;
        };
    };
    is(Cut(4600, 4600, left(200)), 1700, 4700, 3, "the end of a note is not the next performance");
    is(Cut(4600, 4600, left(800)), 0, 5000, 5, "most of a bar is");
    is(Cut(4600, 4600, {}, {0.0, 4, 0.0}), 0, 0, 0, "no tempo, no bars");
}

/// Bars counted by the service while a clock clicks: the click is followed sample for sample.
void TestFollowsTheClick()
{
    constexpr double kBar = 16000.0; // 2 s
    const auto last = [](AutoRecordBuffer& buffer) { return buffer.Poll().segment; };
    std::vector<float> input(100);
    const float* inputs[2] = {input.data(), nullptr};
    std::int64_t at = 0;
    const auto run = [&](AutoRecordBuffer& buffer, double seconds, bool sound, double bar, std::int64_t line) {
        for (const auto end = at + Seconds(seconds); at < end; at += 100)
        {
            std::fill(input.begin(), input.end(), sound ? 0.5f : 0.0f);
            buffer.Process(inputs, 100, Fold::Left,
                           {bar > 0.0 ? std::fmod(static_cast<double>(at - line), bar) : 0.0, bar});
        }
    };

    AutoRecordBuffer buffer;
    buffer.Configure(kRate, Seconds(60), false);
    run(buffer, 3, false, kBar, 0);
    run(buffer, 9, true, kBar, 0);
    auto segment = last(buffer);
    // Recording started kLeadInSeconds before the note, in the step it was heard.
    const double firstLine = static_cast<double>(segment.firstNote) + 8000.0; // the note at 3 s, the line at 4 s
    Check(segment.clickBar == kBar && std::abs(std::remainder(segment.clickLine - firstLine, kBar)) < 0.001,
          "the click's bar lines are where they were played");
    Check(segment.firstNote == Seconds(AutoRecordBuffer::kLeadInSeconds) - 100, "and the first note is to the sample");

    run(buffer, 1, true, 0.0, 0);
    Check(last(buffer).clickBar == kBar, "turned off as the last notes ring, it still counts");
    run(buffer, 3, true, 0.0, 0);
    Check(last(buffer).clickBar == 0.0, "but not when playing went on without it");
    run(buffer, 20, false, kBar, 0);
    run(buffer, 5, true, kBar, 0);
    Check(last(buffer).clickBar == kBar, "another performance has a click of its own");
    run(buffer, 2, true, kBar, 1000);
    Check(last(buffer).clickBar == 0.0, "a click that started again half way is not one click");

    // Cut just before now, what goes on is played to the new one.
    const auto cut = buffer.Poll().end - 50;
    buffer.ClearTo(cut, true);
    run(buffer, 4, true, kBar, 1000);
    segment = last(buffer);
    Check(segment.clickBar == kBar && segment.firstNote == 0 && segment.start == 0, "from a cut on, it is");
    run(buffer, 2, false, kBar, 1000);
    run(buffer, 2, true, kBar, 1000);
    segment = last(buffer);
    Check(segment.nextNote == Seconds(6) + 50 && segment.nextNoteAfter == Seconds(4) + 50,
          "and the first note after a silence is known: " + std::to_string(segment.nextNote));
}

/// Keep and Continue in the app at 120 BPM in 4/4: bars of 2 s.
void TestKeepAndContinue(const fs::path& root)
{
    test::SetSettingsEnvRoot(root / "bars-settings");
    LooperHost host(root / "bars", std::this_thread::get_id(), looper_session::kSampleRate, kBlock);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(looper_session::kSampleRate, kBlock);
    Session session{host, controller};
    const double rate = looper_session::kSampleRate;
    const auto state = [&]() {
        session.Send({{"type", "getAutoRecordState"}});
        return host.Last("autoRecordState");
    };
    const auto saves = [&]() { return host.Count("riffSaved"); };
    const auto newest = [&]() { return host.Last("riffSaved")["library"]["riffs"].back()["takes"][0]; };
    // The audio between the marks, from the file.
    const auto audio = [&](const nlohmann::json& take) {
        std::ifstream file(util::PathFromUtf8(take.value("filePath", std::string())), std::ios::binary);
        const std::vector<std::uint8_t> bytes{std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
        const auto wav = util::DecodePcmWav(bytes);

        if (!wav || wav->channelSamples.empty())
        {
            Check(false, "the riff reads");
            return std::vector<float>{};
        }

        const auto& samples = wav->channelSamples[0];
        const auto size = static_cast<double>(samples.size());
        const auto from = std::llround(take.value("trimStartRatio", 0.0) * size);
        const auto to = std::llround(take.value("trimEndRatio", 1.0) * size);
        std::vector<float> marked(static_cast<std::size_t>(to - from));
        std::transform(samples.begin() + from, samples.begin() + to, marked.begin(),
                       [](double sample) { return static_cast<float>(sample); });
        return marked;
    };
    const auto bar = static_cast<std::size_t>(2.0 * rate);

    session.Send({{"type", "saveAutoRecord"}});
    Check(saves() == 0, "nothing played, nothing to keep");

    // Just past the second bar.
    session.playing = true;
    session.Run(4.3);
    Check(state().value("performanceBars", 0) == 2, "the state says how many bars: " + state().dump());
    session.Send({{"type", "saveAutoRecord"}});
    Check(saves() == 1, "past a bar line it saves at once");
    const auto first = newest();
    const auto firstAudio = audio(first);
    Check(first.value("bars", 0) == 2 && std::abs(first.value("durationSec", 0.0) - 4.0) < 0.001,
          "two bars: " + first.dump());
    Check(!first.value("metronomeClickEnabled", true), "without a click when none played");
    Check(std::abs(static_cast<double>(firstAudio.size()) - 2.0 * static_cast<double>(bar)) <= 1.0,
          "of the length of two bars");
    Check(host.Count("riffCaptureStopped") == 0, "and New Riff has no part in it");

    // Short of the fourth: waited for, and a second press meanwhile is the same one.
    session.Run(3.4);
    session.Send({{"type", "saveAutoRecord"}});
    session.Send({{"type", "saveAutoRecord"}});
    Check(saves() == 1, "short of a bar line it waits");
    session.Run(0.6);
    Check(saves() == 2, "and saves once when it comes");
    const auto secondAudio = audio(newest());
    Check(newest().value("bars", 0) == 2, "the next two bars");
    // The tone's phase runs on from one riff to the next: no sample is lost or repeated.
    bool joined = !firstAudio.empty() && secondAudio.size() > 100;

    for (std::size_t i = 0; joined && i < 100; ++i)
    {
        const auto n = firstAudio.size() + i;
        // The first riff starts on the first sample over the threshold, sample 1 of the tone.
        joined = std::abs(secondAudio[i] - 0.3f * std::sin(static_cast<float>(n + 1) * 0.03f)) < 0.002f;
    }

    Check(joined, "which start on the sample the last riff ended at");

    // Stopped just short of a bar, and pressed: the line comes in the silence.
    session.Run(1.5);
    session.playing = false;
    session.Run(1.1);
    session.Send({{"type", "saveAutoRecord"}});
    Check(saves() == 3 && newest().value("bars", 0) == 1, "a performance that is over ends at the nearest line");
    Check(state().value("filledSeconds", 9) == 0 && state().value("performanceBars", 9) == 0,
          "and nothing of it is left: " + state().dump());

    // To the click, started half way through a bar's worth of silence: the riff starts on its line.
    session.Send({{"type", "setMetronome"}, {"enabled", true}, {"bpm", 100}});
    session.Run(1.0);
    session.playing = true;
    session.Run(2.4 * 3 + 0.5);
    Check(state().value("performanceBars", 0) == 3, "bars at the tempo of the click: " + state().dump());
    session.Send({{"type", "saveAutoRecord"}});
    session.Run(1.3);
    Check(saves() == 4, "the click's bars are saved");
    const auto clicked = newest();
    Check(clicked.value("bars", 0) == 3 && clicked.value("metronomeClickEnabled", false) &&
              std::abs(clicked.value("durationSec", 0.0) - 7.2) < 0.001 && clicked.value("tempoBpm", 0.0) == 100.0,
          "with the click: " + clicked.dump());
    const double marked = clicked.value("trimStartRatio", 0.0) * clicked.value("fullDurationSec", 0.0);
    Check(std::abs(marked - (AutoRecordBuffer::kLeadInSeconds + 1.4)) < 0.01,
          "from the click's first line after the first note: " + std::to_string(marked));

    // The tempo changed since: bars are counted from the cut at the tempo there is now.
    session.Send({{"type", "setMetronome"}, {"enabled", false}, {"bpm", 120}});
    session.Run(4.0);
    session.Send({{"type", "saveAutoRecord"}});
    session.Run(1.1);
    Check(saves() == 5 && !newest().value("metronomeClickEnabled", true) &&
              std::abs(newest().value("durationSec", 0.0) - 2.0 * newest().value("bars", 0)) < 0.001,
          "whole bars at the new tempo: " + newest().dump());

    // A length chosen while one waits empties the buffer: there is nothing left to save.
    session.Run(3.9);
    session.Send({{"type", "saveAutoRecord"}});
    session.Send({{"type", "setAutoRecord"}, {"seconds", 30}});
    session.Run(1.0);
    Check(saves() == 5, "a buffer emptied meanwhile saves nothing");

    // Playing for longer than is held: the oldest bar line still held, on the first note's bars.
    session.Run(40.3);
    session.Send({{"type", "saveAutoRecord"}});
    session.Run(1.1);
    Check(saves() == 6 && newest().value("bars", 0) >= 14 &&
              std::abs(newest().value("durationSec", 0.0) - 2.0 * newest().value("bars", 0)) < 0.001,
          "a full buffer still gives whole bars: " + newest().dump());
}
} // namespace

int main()
{
    const auto root =
        fs::temp_directory_path() /
        ("auto_record_bars_" + std::to_string(std::chrono::steady_clock::now().time_since_epoch().count()));
    fs::create_directories(root);
    test::SetSettingsEnvRoot(root / "settings");
    RegisterAllEffects();
    TestCutsToBars();
    TestFollowsTheClick();
    TestKeepAndContinue(root);
    std::error_code ec;
    fs::remove_all(root, ec);

    if (looper_session::gFailures > 0)
    {
        std::cerr << looper_session::gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "Auto Record bars: all checks passed\n";
    return 0;
}
