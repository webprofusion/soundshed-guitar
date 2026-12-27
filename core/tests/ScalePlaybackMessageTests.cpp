/**
 * @file ScalePlaybackMessageTests.cpp
 * @brief The Scale Guide's Play as the UI asks for it: the scaleGuide messages (play, playNote,
 * playScale, playChord, stop) through RegisterScaleGuideMessages, rendered at the host's rate,
 * waiting for the metronome's bar where Play should, and reported back as scaleGuidePlayback.
 * What each view sounds and the voice itself are ScalePlaybackTests.cpp.
 */

#include "MessageHandlerRegistry.h"
#include "PluginController.h"
#include "controller/ScaleGuideMessages.h"
#include "helpers/MessageThreadTestHost.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstddef>
#include <filesystem>
#include <initializer_list>
#include <iostream>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

using namespace guitarfx;
using nlohmann::json;

namespace
{
int gFailures = 0;

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        std::cerr << "FAILED: " << what << std::endl;
        ++gFailures;
    }
}

double Peak(const std::vector<float>& samples, std::size_t from, std::size_t to)
{
    double peak = 0.0;

    for (std::size_t i = from; i < std::min(to, samples.size()); ++i)
    {
        peak = std::max(peak, std::abs(static_cast<double>(samples[i])));
    }

    return peak;
}

void TestMessages()
{
    guitarfx::MessageHandlerRegistry registry;
    std::vector<json> sent;
    int announced = 0;
    int unannounced = 0;
    int stops = 0;
    double renderedAt = 0.0;
    std::size_t lastLength = 0;

    guitarfx::ScaleGuideAudio audio;
    audio.sampleRate = [] { return 44100.0; };
    audio.tempoBpm = [] { return 120.0; };
    int onBars = 0;
    float lastPeak = 0.0f;
    audio.barSeconds = [] { return 2.0; };
    audio.play = [&](std::vector<float> samples, double rate, bool announce, bool onBar, float gain) {
        ++(announce ? announced : unannounced);
        onBars += onBar ? 1 : 0;
        renderedAt = rate;
        lastLength = samples.size();
        lastPeak = static_cast<float>(Peak(samples, 0, samples.size())) * gain;
        return onBar ? 0.5 : 0.0;
    };
    audio.stop = [&stops] { ++stops; };
    guitarfx::RegisterScaleGuideMessages(
        registry, [&sent](const std::string& text) { sent.push_back(json::parse(text)); }, audio);

    json play = {{"type", "scaleGuide"},
                 {"action", "play"},
                 {"request", {{"mode", "arpeggio"}, {"key", 9}, {"chord", "m"}, {"tuning", "std"}, {"position", 1}}}};
    registry.Dispatch("scaleGuide", play);
    Expect(announced == 1 && lastLength > 44100 && renderedAt == 44100.0, "Play renders at the host's rate");
    Expect(sent.size() == 1 && sent[0]["type"] == "scaleGuidePlayback" && sent[0]["notes"].size() > 5,
           "and says when each note falls");
    Expect(onBars == 1 && sent[0]["delayMs"] == 500.0, "starting on the metronome's bar, and saying how long that is");

    play["request"]["position"] = 0;
    registry.Dispatch("scaleGuide", play);
    Expect(announced == 1 && sent.size() == 1, "the whole neck has nothing to play");

    registry.Dispatch("scaleGuide", {{"type", "scaleGuide"}, {"action", "playNote"}, {"midi", 64}});
    Expect(unannounced == 1 && sent.size() == 1, "a clicked note plays without a report");
    const float full = lastPeak;
    registry.Dispatch("scaleGuide", {{"type", "scaleGuide"}, {"action", "playNote"}, {"midi", 64}, {"volume", 0.5}});
    Expect(std::abs(lastPeak - 0.25f * full) < 1e-4f, "at half volume it is a quarter of the level");
    registry.Dispatch("scaleGuide", {{"type", "scaleGuide"}, {"action", "playNote"}, {"midi", 64}, {"volume", 7}});
    Expect(lastPeak == full, "and never louder than full");
    unannounced = 1;

    json example = {
        {"type", "scaleGuide"},
        {"action", "playScale"},
        {"request", {{"mode", "scale"}, {"key", 9}, {"scale", "minpent"}, {"tuning", "std"}, {"position", 0}}}};
    registry.Dispatch("scaleGuide", example);
    Expect(announced == 2 && sent.size() == 2 && sent[1]["notes"].size() == 11,
           "a scale's example plays from the first position when the whole neck shows");

    json strum = {{"type", "scaleGuide"},
                  {"action", "playChord"},
                  {"request", {{"mode", "chord"}, {"key", 0}, {"chord", "maj"}, {"tuning", "std"}}},
                  {"frets", {-1, 3, 2, 0, 1, 0}}};
    registry.Dispatch("scaleGuide", strum);
    Expect(announced == 3 && sent.size() == 3 && sent[2]["notes"].size() == 5, "a chord box strums its shape");
    Expect(onBars == 2 && sent[2]["delayMs"] == 0.0, "at once: only Play waits for the bar");

    json whole = {
        {"type", "scaleGuide"},
        {"action", "play"},
        {"request", {{"mode", "arpeggio"}, {"key", 0}, {"progression", "pop"}, {"tuning", "std"}, {"position", 1}}}};
    registry.Dispatch("scaleGuide", whole);
    const auto all = sent.back()["notes"];
    whole["bar"] = 2;
    registry.Dispatch("scaleGuide", whole);
    const auto one = sent.back()["notes"];
    Expect(one.size() < all.size() && one[0]["chord"] == 2 && one[0]["startMs"] == 0.0 && one.back()["chord"] == 2,
           "a bar asked for plays alone, from its first note");

    registry.Dispatch("scaleGuide", {{"type", "scaleGuide"}, {"action", "stop"}});
    Expect(stops == 1, "stop stops");
}

class ListenTestHost : public guitarfx::test::PumpedTestHost
{
  public:
    using guitarfx::test::PumpedTestHost::PumpedTestHost;

    [[nodiscard]] bool IsStandalone() const override
    {
        return true;
    }

    void SendMessageToUI(const std::string& message) override
    {
        const auto parsed = json::parse(message, nullptr, false);

        if (!parsed.is_object() || parsed.value("type", std::string{}) != "tunerUpdate")
        {
            return;
        }

        const std::lock_guard<std::mutex> lock(mMutex);
        mTunerUpdates.push_back(parsed);
    }

    std::vector<json> TakeTunerUpdates()
    {
        const std::lock_guard<std::mutex> lock(mMutex);
        std::vector<json> out;
        out.swap(mTunerUpdates);
        return out;
    }

  private:
    std::mutex mMutex;
    std::vector<json> mTunerUpdates;
};

void TestListenIgnoresSyntheticPlayback()
{
    namespace fs = std::filesystem;
    const auto tempRoot = fs::temp_directory_path() / "soundshed-scale-listen-test";
    fs::remove_all(tempRoot);
    guitarfx::test::SetSettingsEnvRoot(tempRoot);

    constexpr double kSampleRate = 48000.0;
    constexpr int kBlock = 128;
    constexpr double kPi = 3.14159265358979323846;

    {
        ListenTestHost host(tempRoot, std::this_thread::get_id(), kSampleRate, kBlock);
        PluginController controller(host);
        controller.Initialize();
        controller.Prepare(kSampleRate, kBlock);
        host.Pump();

        controller.HandleUIMessage(
            json{{"type", "tuner"}, {"action", "listen"}, {"enabled", true}, {"chroma", false}}.dump());
        controller.HandleUIMessage(
            json{{"type", "scaleGuide"}, {"action", "playNote"}, {"midi", 69}, {"volume", 1.0}}.dump());

        std::vector<float> inL(kBlock, 0.0f);
        std::vector<float> inR(kBlock, 0.0f);
        std::vector<float> outL(kBlock, 0.0f);
        std::vector<float> outR(kBlock, 0.0f);
        float* ins[2] = {inL.data(), inR.data()};
        float* outs[2] = {outL.data(), outR.data()};

        double outputPeak = 0.0;
        const int blocks = static_cast<int>(std::ceil(0.6 * kSampleRate / kBlock));

        for (int b = 0; b < blocks; ++b)
        {
            std::fill(inL.begin(), inL.end(), 0.0f);
            std::fill(inR.begin(), inR.end(), 0.0f);
            controller.ProcessAudio(ins, outs, kBlock);

            for (int i = 0; i < kBlock; ++i)
            {
                outputPeak = std::max(outputPeak, std::abs(static_cast<double>(outL[static_cast<std::size_t>(i)])));
            }

            if (b % 4 == 3)
            {
                controller.OnIdle();
                host.Pump();
            }
        }

        const auto silentUpdates = host.TakeTunerUpdates();
        bool detectedDuringSilence = false;

        for (const auto& u : silentUpdates)
        {
            if (u.value("detected", false))
            {
                detectedDuringSilence = true;
            }
        }

        Expect(outputPeak > 0.01, "synthetic Scale Guide playback is audible through the preset");
        Expect(!detectedDuringSilence,
               "LISTEN does not hear synthetic Scale Guide playback when guitar input is silent");

        // Plays these tones on the guitar input, with the tuner's worker given the time to read each
        // stretch (2048 samples) however busy the machine is; the readings it made.
        std::size_t phase = 0;
        const auto feed = [&](std::initializer_list<double> frequencies, double amplitude, int count) {
            constexpr int kReadingBlocks = 2048 / kBlock;
            std::vector<json> updates;

            for (int b = 0; b < count; ++b)
            {
                for (int i = 0; i < kBlock; ++i, ++phase)
                {
                    double sample = 0.0;

                    for (const double hz : frequencies)
                    {
                        sample += amplitude * std::sin(2.0 * kPi * hz * static_cast<double>(phase) / kSampleRate);
                    }

                    inL[static_cast<std::size_t>(i)] = inR[static_cast<std::size_t>(i)] = static_cast<float>(sample);
                }

                controller.ProcessAudio(ins, outs, kBlock);

                if (b % kReadingBlocks != kReadingBlocks - 1)
                {
                    continue;
                }

                std::vector<json> read;
                const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(2);

                while (read.empty() && std::chrono::steady_clock::now() < deadline)
                {
                    controller.OnIdle();
                    host.Pump();
                    read = host.TakeTunerUpdates();

                    if (read.empty())
                    {
                        std::this_thread::sleep_for(std::chrono::milliseconds(1));
                    }
                }

                updates.insert(updates.end(), read.begin(), read.end());
            }

            return updates;
        };

        // Now play E4 (329.63 Hz) on the user's guitar input while A4 (MIDI 69, 440 Hz) plays synthetically.
        controller.HandleUIMessage(
            json{{"type", "scaleGuide"}, {"action", "playNote"}, {"midi", 69}, {"volume", 1.0}}.dump());
        const auto guitarUpdates = feed({329.6275569}, 0.25, blocks);
        bool sawUserE4 = false;
        bool sawSyntheticA4 = false;

        for (const auto& u : guitarUpdates)
        {
            if (u.value("detected", false))
            {
                const auto note = u.value("noteName", std::string{});
                const int oct = u.value("octave", 0);

                if (note == "E" && oct == 4)
                {
                    sawUserE4 = true;
                }

                if (note == "A" && oct == 4)
                {
                    sawSyntheticA4 = true;
                }
            }
        }

        Expect(sawUserE4, "LISTEN still hears the user's own guitar input (E4) while synthetic playback runs");
        Expect(!sawSyntheticA4, "LISTEN does not confuse synthetic A4 playback with the user's guitar input");

        // In Chords, mains hum with the guitar silent reads as silence: an all-zero chroma, no chord.
        controller.HandleUIMessage(
            json{{"type", "tuner"}, {"action", "listen"}, {"enabled", true}, {"chroma", true}}.dump());
        host.TakeTunerUpdates();
        const auto sounding = [](const json& update) {
            const auto chroma = update.value("chroma", std::vector<float>{});
            return std::any_of(chroma.begin(), chroma.end(), [](float v) { return v > 0.0f; });
        };
        // The E4 above has just stopped dead: the hum behind it is not taken for a chord as it goes.
        const std::initializer_list<double> humHz{100.0, 150.0, 200.0, 250.0};
        const auto damped = feed(humHz, 0.0035, blocks / 2);
        const auto hum = feed(humHz, 0.0035, blocks);
        const auto noChord = [](const json& update) { return update["heard"]["chord"].is_null(); };
        Expect(!hum.empty() && std::none_of(hum.begin(), hum.end(), sounding),
               "a silent guitar's hum sends an all-zero chroma");
        Expect(!hum.empty() && hum.back()["levelDb"] > -52.0 && std::all_of(damped.begin(), damped.end(), noChord) &&
                   std::all_of(hum.begin(), hum.end(), noChord),
               "and names no chord, right after a damped note either");
        const auto strum = feed({130.81, 164.81, 196.0}, 0.08, blocks);
        Expect(!strum.empty() && sounding(strum.back()) && strum.back()["heard"]["chord"].value("name", "") == "C",
               "a C chord over the hum is heard");
    }

    fs::remove_all(tempRoot);
}
} // namespace

int main()
{
    TestMessages();
    TestListenIgnoresSyntheticPlayback();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)" << std::endl;
        return 1;
    }

    std::cout << "ScalePlaybackMessageTests passed" << std::endl;
    return 0;
}
