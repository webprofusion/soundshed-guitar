/**
 * @file ToneCorrectionTests.cpp
 * @brief Tone Correction: the fixed guitar tone correction after Transpose's shifters (ToneCorrection).
 *
 *   - its response is the guitar curve over the shifted curve at every sample rate, closely to an
 *     octave either way and roughly in the bass below that
 *   - a signal with the curve's tone keeps its level, and gets its own tone back
 *   - more of it always corrects more, evenly, and moving the amount makes no zipper noise
 *   - at a shift of 0 it returns its input, sample for sample
 *   - a new shift, or turning it on or off, makes no click
 *   - both sides get the same filter, bad input does not stay in it, and nothing allocates
 *   - Transpose has it on both engines, at 30% by default, and leaves 0 st and its latency alone
 *   - the global transpose stores it, runs it, and keeps it through a rebuild
 *   - a preset saved before it plays without it
 */

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <functional>
#include <iostream>
#include <memory>
#include <random>
#include <string>
#include <vector>

#include "NonFiniteInputs.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "dsp/GlobalChainEditor.h"
#include "dsp/SignalGraphExecutor.h"
#include "dsp/ToneCorrection.h"
#include "dsp/effects/BuiltinEffects.h"
#include "helpers/AudioThreadAllocations.h"
#include "presets/PresetTypesJson.h"

namespace
{
constexpr double kPi = 3.14159265358979323846;
constexpr double kSampleRate = 48000.0;
constexpr const char* kKey = "toneCorrection";

using guitarfx::ToneCorrection;

int gFailures = 0;

void Check(bool condition, const std::string& what, const std::string& detail = "")
{
    gFailures += condition ? 0 : 1;
    std::cout << (condition ? "  [PASS] " : "  [FAIL] ") << what;

    if (!detail.empty())
    {
        std::cout << "  (" << detail << ")";
    }

    std::cout << std::endl;
}

std::string Num(double v, int precision = 2)
{
    char buffer[64];
    std::snprintf(buffer, sizeof(buffer), "%.*f", precision, v);
    return std::string(buffer);
}

std::unique_ptr<ToneCorrection> Settled(double sampleRate, int semitones, double amount)
{
    auto tone = std::make_unique<ToneCorrection>();
    tone->Prepare(sampleRate);
    tone->SetShift(semitones, amount);

    for (int i = 0; i < static_cast<int>(sampleRate * 0.02); ++i)
    {
        float left = 0.0f;
        float right = 0.0f;
        tone->Process(left, right);
    }

    return tone;
}

std::vector<double> Impulse(double sampleRate, int semitones, double amount = 1.0)
{
    const auto tone = Settled(sampleRate, semitones, amount);
    std::vector<double> h(static_cast<size_t>(sampleRate * 0.04));

    for (size_t i = 0; i < h.size(); ++i)
    {
        float left = i == 0 ? 1.0f : 0.0f;
        float right = 0.0f;
        tone->Process(left, right);
        h[i] = left;
    }

    return h;
}

double GainDb(const std::vector<double>& h, double sampleRate, double hz)
{
    double re = 0.0;
    double im = 0.0;

    for (size_t i = 0; i < h.size(); ++i)
    {
        const double at = 2.0 * kPi * hz * static_cast<double>(i) / sampleRate;
        re += h[i] * std::cos(at);
        im += h[i] * std::sin(at);
    }

    return 10.0 * std::log10(re * re + im * im + 1.0e-30);
}

double CurveAt(double hz)
{
    return ToneCorrection::CurveDb(std::log2(hz / ToneCorrection::kCurveLowHz));
}

/// What the filter is for, apart from its overall level.
double WantedDb(double hz, int semitones)
{
    const double home = CurveAt(hz);
    return home - std::max(CurveAt(hz / std::exp2(semitones / 12.0)), home - ToneCorrection::kMostLiftDb);
}

void TestResponse()
{
    std::cout << "\n--- Response ---\n";

    for (const double rate : {44100.0, 48000.0, 88200.0, 96000.0, 192000.0})
    {
        // Within an octave, and further down, where the curve's knee is too low for the filter's order.
        double worst[2] = {};
        double levelError[2] = {};
        double highest = -100.0;

        for (int semitones = -36; semitones <= 12; ++semitones)
        {
            if (semitones == 0 || (rate != kSampleRate && semitones % 5 != 0 && std::abs(semitones) != 12))
            {
                continue;
            }

            const size_t deep = semitones < -12 ? 1 : 0;
            const auto h = Impulse(rate, semitones);
            std::vector<double> error;
            double before = 0.0;
            double after = 0.0;

            for (double hz = 70.0; hz < 12000.0; hz *= 1.2)
            {
                const double gain = GainDb(h, rate, hz);
                error.push_back(gain - WantedDb(hz, semitones));
                highest = std::max(highest, gain);
            }

            // The level is set over the spectrum of a shifted guitar, from its low E up.
            for (double hz = ToneCorrection::kLowestNoteHz * std::exp2(semitones / 12.0); hz < 8000.0; hz += 20.0)
            {
                const double power = std::pow(10.0, CurveAt(hz / std::exp2(semitones / 12.0)) / 10.0);
                before += power;
                after += power * std::pow(10.0, GainDb(h, rate, hz) / 10.0);
            }

            double mean = 0.0;

            for (const double e : error)
            {
                mean += e / static_cast<double>(error.size());
            }

            for (const double e : error)
            {
                worst[deep] = std::max(worst[deep], std::abs(e - mean));
            }

            levelError[deep] = std::max(levelError[deep], std::abs(10.0 * std::log10(after / before)));
        }

        const std::string at = Num(rate / 1000.0, 1) + " kHz: ";
        Check(worst[0] < 1.2 && worst[1] < 4.5, at + "it follows the curve",
              "worst " + Num(worst[0]) + " dB within an octave, " + Num(worst[1]) + " below");
        Check(levelError[0] < 0.4 && levelError[1] < 2.0, at + "it keeps a guitar's level",
              "worst " + Num(levelError[0]) + " dB within an octave, " + Num(levelError[1]) + " below");
        Check(highest < ToneCorrection::kMostLiftDb, at + "it lifts nothing without limit",
              Num(highest) + " dB at most");
    }

    const auto down = Impulse(kSampleRate, -5);
    const auto up = Impulse(kSampleRate, 5);
    Check(GainDb(down, kSampleRate, 2000.0) > 3.0 && GainDb(up, kSampleRate, 2000.0) < -3.0,
          "tuned down it is brighter, tuned up darker",
          Num(GainDb(down, kSampleRate, 2000.0)) + " and " + Num(GainDb(up, kSampleRate, 2000.0)) + " dB at 2 kHz");
}

void TestAmount()
{
    std::cout << "\n--- Amount ---\n";
    // The highest treble against the bass: what a player hears as more or less of it.
    const auto slope = [](int semitones, double amount) {
        const auto h = Impulse(kSampleRate, semitones, amount);
        return GainDb(h, kSampleRate, 3000.0) - GainDb(h, kSampleRate, 100.0);
    };

    for (const int semitones : {-12, -5, -1, 5, 12})
    {
        const double whole = slope(semitones, 1.0);
        double worst = 0.0;

        for (const double amount : {0.25, 0.5, 1.5, 2.0})
        {
            worst = std::max(worst, std::abs(slope(semitones, amount) - amount * whole));
        }

        // The filter's fit gives way a little on the deepest cut, at +12.
        Check(worst < 0.4 + 0.1 * std::abs(whole) && whole * semitones < 0.0,
              "at " + std::to_string(semitones) + " st the amount scales it",
              Num(whole) + " dB at 100%, " + Num(slope(semitones, 2.0)) + " at 200%");
    }

    Check(slope(-5, 9.0) == slope(-5, ToneCorrection::kMostAmount), "it stops at its most");
}

std::vector<float> Tone(double hz, double seconds, float level = 0.25f)
{
    std::vector<float> out(static_cast<size_t>(seconds * kSampleRate));

    for (size_t i = 0; i < out.size(); ++i)
    {
        out[i] = level * static_cast<float>(std::sin(2.0 * kPi * hz * static_cast<double>(i) / kSampleRate));
    }

    return out;
}

double LargestStep(const std::vector<float>& x, size_t from = 1)
{
    double most = 0.0;

    for (size_t i = std::max<size_t>(from, 2); i < x.size(); ++i)
    {
        most = std::max(most, std::abs(static_cast<double>(x[i]) - 2.0 * x[i - 1] + x[i - 2]));
    }

    return most;
}

void TestChanges()
{
    std::cout << "\n--- Changes ---\n";
    const auto input = Tone(220.0, 1.0);
    ToneCorrection tone;
    tone.Prepare(kSampleRate);
    std::vector<float> left = input;
    std::vector<float> right = input;
    bool same = true;

    for (size_t i = 0; i < input.size(); ++i)
    {
        tone.Process(left[i], right[i]);
        same = same && left[i] == input[i] && right[i] == input[i];
    }

    Check(same, "at a shift of 0 it returns its input, sample for sample");

    left = input;
    right = input;
    bool sides = true;
    const std::vector<int> shifts = {0, -5, -12, 12, 0, -1, -2, -3, 7, 0};

    for (size_t i = 0; i < input.size(); ++i)
    {
        // Every 100 ms, and three in a row faster than it can fade.
        tone.SetShift(i > 24000 && i < 24400 ? static_cast<int>(i / 100 % 3) - 6 : shifts[i / 4800 % shifts.size()],
                      1.0);
        tone.Process(left[i], right[i]);
        sides = sides && left[i] == right[i];
    }

    // Little more than the largest lift there is on a steady tone.
    Check(LargestStep(left) < 1.6 * LargestStep(input), "moving between shifts makes no click",
          Num(LargestStep(left) / LargestStep(input)) + " x the tone's own largest bend");
    Check(sides, "both sides get the same filter");
    Check(left.back() == input.back(), "back at 0 it returns its input again");

    tone.SetShift(-5, 1.0);
    bool finite = true;
    const auto allocations = audio_thread_allocations::CountOnAudioThread([&] {
        for (size_t i = 0; i < input.size(); ++i)
        {
            float l = i == 5000 ? test_support::RuntimeNaN() : input[i];
            float r = i == 6000 ? 1.0e30f : input[i];

            if (i == 20000)
            {
                tone.SetShift(3, 2.0);
            }

            tone.Process(l, r);
            finite = finite && (i < 40000 || (guitarfx::IsFinite(l) && guitarfx::IsFinite(r) && std::abs(l) < 1.0f));
        }
    });
    Check(finite, "a bad sample does not stay in it");
    Check(allocations.count == 0, "nothing allocates, a new shift included",
          audio_thread_allocations::Describe(allocations));
}

struct Setting
{
    size_t at;
    std::string key;
    double value;
};

std::vector<float> RenderTranspose(const std::vector<float>& input, double engine, double semitones, double percent,
                                   int blockSize, const std::vector<Setting>& changes = {})
{
    auto effect = guitarfx::EffectRegistry::Instance().Create(guitarfx::EffectGuids::kTranspose);
    effect->SetParam("engine", engine);
    effect->SetParam("semitones", semitones);
    effect->SetParam(kKey, percent);
    effect->Prepare(kSampleRate, 512);
    std::vector<float> left = input;
    std::vector<float> right = input;

    for (size_t i = 0; i < input.size(); i += static_cast<size_t>(blockSize))
    {
        for (const Setting& change : changes)
        {
            if (change.at == i)
            {
                effect->SetParam(change.key, change.value);
            }
        }

        const int n = static_cast<int>(std::min(input.size() - i, static_cast<size_t>(blockSize)));
        std::vector<float> inL(input.begin() + static_cast<long>(i), input.begin() + static_cast<long>(i) + n);
        std::vector<float> inR = inL;
        float* in[2] = {inL.data(), inR.data()};
        float* out[2] = {left.data() + i, right.data() + i};
        effect->Process(in, out, n);
    }

    return left;
}

/// Noise with a guitar's falling tone, so both directions of shift have something to correct.
std::vector<float> DullNoise(double seconds)
{
    std::mt19937 random(7);
    std::normal_distribution<float> normal(0.0f, 0.3f);
    std::vector<float> out(static_cast<size_t>(seconds * kSampleRate));
    float low = 0.0f;

    for (float& v : out)
    {
        low += 0.1f * (normal(random) - low);
        v = low;
    }

    return out;
}

double BandDb(const std::vector<float>& x, double hz)
{
    // Mean of short transforms at one frequency.
    const size_t n = 512;
    double sum = 0.0;
    int count = 0;

    for (size_t at = x.size() / 2; at + n <= x.size(); at += n / 2, ++count)
    {
        double re = 0.0;
        double im = 0.0;

        for (size_t i = 0; i < n; ++i)
        {
            const double w = 0.5 - 0.5 * std::cos(2.0 * kPi * static_cast<double>(i) / static_cast<double>(n));
            const double phase = 2.0 * kPi * hz * static_cast<double>(i) / kSampleRate;
            re += w * x[at + i] * std::cos(phase);
            im += w * x[at + i] * std::sin(phase);
        }

        sum += re * re + im * im;
    }

    return 10.0 * std::log10(sum / count);
}

void TestTranspose()
{
    std::cout << "\n--- Transpose ---\n";
    const auto info = guitarfx::EffectRegistry::Instance().GetTypeInfo(guitarfx::EffectGuids::kTranspose);
    const auto declared =
        std::find_if(info->parameters.begin(), info->parameters.end(), [](const auto& p) { return p.id == kKey; });
    Check(declared != info->parameters.end() && declared->defaultValue == 30.0 && declared->maxValue == 200.0 &&
              declared->unit == "%",
          "it is declared, 0 to 200%, 30% by default");

    const auto input = DullNoise(1.5);

    for (const double engine : {0.0, 1.0})
    {
        const std::string name = engine > 0.5 ? "Low Latency: " : "High Quality: ";
        const auto off = RenderTranspose(input, engine, -5.0, 0.0, 64);
        const auto on = RenderTranspose(input, engine, -5.0, 100.0, 64);
        const double lift = BandDb(on, 2000.0) - BandDb(off, 2000.0);
        const double wanted = GainDb(Impulse(kSampleRate, -5), kSampleRate, 2000.0);
        Check(std::abs(lift - wanted) < 0.5, name + "the shifted sound goes through it",
              Num(lift) + " dB at 2 kHz, " + Num(wanted) + " wanted");
        Check(RenderTranspose(input, engine, 0.0, 200.0, 64) == input, name + "at 0 st the input is untouched");

        const auto steady = Tone(330.0, 1.5);
        const std::vector<Setting> flips = {{19200, kKey, 100.0}, {38400, kKey, 0.0}};
        const auto flipped = RenderTranspose(steady, engine, -5.0, 0.0, 64, flips);
        const auto plain = RenderTranspose(steady, engine, -5.0, 0.0, 64);
        const auto kept = RenderTranspose(steady, engine, -5.0, 100.0, 64);
        const double limit = 1.5 * std::max(LargestStep(plain, 9600), LargestStep(kept, 9600));
        Check(LargestStep(flipped, 9600) < limit, name + "turning it on and off makes no click");

        // A knob swept over a second, a step a block.
        std::vector<Setting> sweep;

        for (size_t block = 0; block < 750; ++block)
        {
            sweep.push_back({9600 + 64 * block, kKey, std::round(static_cast<double>(block) * 200.0 / 750.0)});
        }

        const auto swept = RenderTranspose(steady, engine, -5.0, 0.0, 64, sweep);
        const auto most = RenderTranspose(steady, engine, -5.0, 200.0, 64);
        Check(LargestStep(swept, 9600) < 1.1 * std::max(LargestStep(plain, 9600), LargestStep(most, 9600)),
              name + "sweeping the amount is as smooth as holding it");
        Check(std::equal(flipped.end() - 9600, flipped.end(), plain.end() - 9600),
              name + "turned off again, it leaves no trace");
    }

    Check(RenderTranspose(input, 1.0, -5.0, 100.0, 1) == RenderTranspose(input, 1.0, -5.0, 100.0, 512),
          "blocks of 1 and 512 give the same output");

    // Out of rest and back on a steady note, which a clash between the filter and the input would dent.
    // The engine waits for a match before it lets the input back, which a steady tone gives in time.
    const auto steady = Tone(220.0, 4.0);
    const auto moved =
        RenderTranspose(steady, 1.0, 0.0, 100.0, 64, {{24000, "semitones", -5.0}, {48000, "semitones", 0.0}});
    const double held = GainDb(Impulse(kSampleRate, -5), kSampleRate, 220.0 * std::exp2(-5.0 / 12.0));
    double quietest = 100.0;

    for (size_t at = 12000; at + 480 < moved.size(); at += 120)
    {
        double peak = 0.0;

        for (size_t i = at; i < at + 480; ++i)
        {
            peak = std::max(peak, std::abs(static_cast<double>(moved[i])));
        }

        quietest = std::min(quietest, 20.0 * std::log10(peak / 0.25));
    }

    Check(quietest > std::min(0.0, held) - 1.0, "the level holds from 0 st to a shift and back",
          "quietest " + Num(quietest) + " dB, " + Num(held) + " while shifted");
    Check(std::equal(moved.end() - 4800, moved.end(), steady.end() - 4800), "and the input is back at the end");

    auto effect = guitarfx::EffectRegistry::Instance().Create(guitarfx::EffectGuids::kTranspose);
    effect->SetParam("engine", 1.0);
    effect->SetParam("semitones", -5.0);
    effect->Prepare(kSampleRate, 512);
    const int latency = effect->GetLatencySamples();
    effect->SetParam(kKey, 150.0);
    effect->SetParam(kKey, test_support::RuntimeNaN());
    Check(effect->GetLatencySamples() == latency && effect->GetParam(kKey) == 150.0,
          "it adds no latency, and keeps its setting through a NaN");
    effect->SetParam(kKey, 900.0);
    Check(effect->GetParam(kKey) == 200.0, "it is held to its range");
}

void TestGlobalTranspose()
{
    std::cout << "\n--- The global transpose ---\n";
    guitarfx::GlobalSignalChainConfig config;
    guitarfx::SignalGraphExecutor pre;
    guitarfx::SignalGraphExecutor post;
    guitarfx::GlobalChainEditor editor{config, pre, post};
    guitarfx::GlobalChainEditor::NormalizeConfig(config);
    const auto rebuild = [&] {
        guitarfx::GlobalChainEditor::NormalizeConfig(config);
        pre.SetGraph(guitarfx::GlobalChainEditor::LivePreChain(config.preChainGraph));
        pre.Prepare(kSampleRate, 64);
    };
    const auto running = [&](const char* key) { return pre.GetNodeProcessor("global_transpose")->GetParam(key); };
    const auto stored = [&] { return config.preChainGraph.FindNode("global_transpose")->params.at(kKey); };
    rebuild();
    Check(running(kKey) == 30.0 && stored() == 30.0, "it starts at 30%");

    editor.SetTransposeToneCorrection(150.0);
    editor.SetTranspose(-5);
    Check(running(kKey) == 150.0 && stored() == 150.0 && running("smoothChords") == 0.0,
          "changed, it is stored and running, and Smooth Chords is not");

    editor.SetTranspose(0);
    rebuild();
    Check(running(kKey) == 150.0, "and stays on through 0 st and a rebuild");

    editor.SetTransposeToneCorrection(0.0);
    Check(running(kKey) == 0.0 && stored() == 0.0, "turned off, it is off in both");
}

/// A transpose node as an older version saved it, without the key, read back.
double ReadBack(const std::string& id, const std::string& type, bool enabled, double semitones)
{
    const nlohmann::json saved = {
        {"id", id}, {"type", type}, {"enabled", enabled}, {"params", {{"semitones", semitones}, {"mix", 1.0}}}};
    return guitarfx::DeserializeNode(saved).params.at(kKey);
}

void TestDefaultAndOlderPresets()
{
    std::cout << "\n--- The default, and presets from before it ---\n";
    const std::string type = guitarfx::EffectGuids::kTranspose;
    const auto effect = guitarfx::EffectRegistry::Instance().Create(type);
    Check(effect->GetParam(kKey) == 30.0, "a new Transpose starts at 30%");

    Check(ReadBack("node-1", type, true, -5.0) == 0.0 && ReadBack("node-1", "transpose", true, 0.0) == 0.0,
          "one saved before it plays without it");
    Check(ReadBack("global_transpose", type, true, -5.0) == 0.0, "and so does a global transpose saved shifting");
    Check(ReadBack("global_transpose", type, false, 0.0) == 30.0, "one saved at rest gets the default");

    nlohmann::json saved = {{"id", "node-1"}, {"type", type}, {"params", {{"semitones", -5.0}, {kKey, 80.0}}}};
    Check(guitarfx::DeserializeNode(saved).params.at(kKey) == 80.0, "a saved amount is kept");
}
} // namespace

int main()
{
    guitarfx::RegisterAllEffects();
    std::cout << "=== Tone Correction ===\n";
    TestResponse();
    TestAmount();
    TestChanges();
    TestTranspose();
    TestGlobalTranspose();
    TestDefaultAndOlderPresets();
    std::cout << "\n" << (gFailures == 0 ? "All tests passed" : std::to_string(gFailures) + " failure(s)") << std::endl;
    return gFailures == 0 ? 0 : 1;
}
