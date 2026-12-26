/**
 * @file ChordPathTests.cpp
 * @brief Smooth Chords: the Low Latency transpose engine's spectral path for held chords (ChordPath,
 *        ChordShifter), and the effects that offer it.
 *
 *   - a held chord shifted 3 st or more is played by it, with less stray sound than the splices leave
 *   - up to 2 st, on a single note and when off, the output is the splicer's, sample for sample
 *   - a pick over a held chord still arrives on time, and brings the tap back
 *   - turning it on or off, or moving the shift, in the middle of a chord makes no step and no hole
 *   - stereo channels stay proportional, whether or not they are the same signal
 *   - engines sharing one analysis sound as clean as on their own, and analyse each frame once
 *   - extreme and non-finite input stays finite, and nothing allocates on the audio thread
 *   - Transpose, Pitch Shift, Octave and the Harmonizer have it, off by default
 *   - the global transpose stores it, runs it, and keeps it through a rebuild
 */

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <functional>
#include <iostream>
#include <memory>
#include <set>
#include <string>
#include <vector>

#include "dsp/ChordAnalyser.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "dsp/GlobalChainEditor.h"
#include "dsp/SignalGraphExecutor.h"
#include "dsp/SpliceTransposer.h"
#include "dsp/effects/BuiltinEffects.h"
#include "helpers/AudioThreadAllocations.h"
#include "helpers/GuitarPhraseSynth.h"
#include "NonFiniteInputs.h"

namespace
{
constexpr double kPi = 3.14159265358979323846;
constexpr double kSampleRate = 48000.0;
constexpr const char* kKey = "smoothChords";

using guitarfx::SpliceTransposer;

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

std::string Num(double v, int precision = 1)
{
    char buffer[64];
    std::snprintf(buffer, sizeof(buffer), "%.*f", precision, v);
    return std::string(buffer);
}

/// Aadd9 (A2 E3 B3 C#4), equal tempered: four strings with no common period a splice could use.
const std::vector<double> kChord = {110.0, 164.814, 246.942, 277.183};
constexpr int kHarmonics = 6;

/// Steady strings sounding together, starting with a pick-like edge.
std::vector<float> Chord(const std::vector<double>& strings, double seconds)
{
    std::vector<float> out(static_cast<size_t>(seconds * kSampleRate));

    for (size_t i = 0; i < out.size(); ++i)
    {
        double sum = 0.0;
        int partial = 0;

        for (const double f0 : strings)
        {
            for (int h = 1; h <= kHarmonics; ++h, ++partial)
            {
                sum += std::sin(2.0 * kPi * f0 * h * static_cast<double>(i) / kSampleRate + 0.7 * partial) / h;
            }
        }

        out[i] = static_cast<float>(0.25 * sum / static_cast<double>(strings.size()));
    }

    return out;
}

struct Rendered
{
    std::vector<float> left;
    std::vector<float> right;
    long long chords = 0;
    long long chordSamples = 0;
};

Rendered Render(const std::vector<float>& input, double semitones, bool on, float rightGain = 1.0f,
                const std::function<void(SpliceTransposer&, size_t)>& atSample = {})
{
    auto engine = std::make_unique<SpliceTransposer>();
    engine->SetSemitones(semitones, false);
    engine->Prepare(kSampleRate, true);
    engine->SetChordPath(on);
    engine->Engage();
    Rendered out;
    out.left.resize(input.size());
    out.right.resize(input.size());

    for (size_t i = 0; i < input.size(); ++i)
    {
        if (atSample)
        {
            atSample(*engine, i);
        }

        engine->Write(input[i], input[i] * rightGain);
        engine->Process(out.left[i], out.right[i]);
    }

    out.chords = engine->ChordCount();
    out.chordSamples = engine->ChordSamples();
    return out;
}

/// Power off the shifted partials against power on them, in dB, over x's last second: what splices
/// add to a chord. A Hann-windowed tone sits in three bins of a one-second transform; five allow for
/// its phase wandering a little, and partials that share bins count them once.
double StrayDb(const std::vector<float>& x, const std::vector<double>& strings, double semitones)
{
    const double ratio = std::exp2(semitones / 12.0);
    const auto n = static_cast<size_t>(kSampleRate);
    const size_t from = x.size() - n;
    std::vector<double> windowed(n);
    double total = 0.0;

    for (size_t i = 0; i < n; ++i)
    {
        const double phase = 2.0 * kPi * (static_cast<double>(i) + 0.5) / static_cast<double>(n);
        windowed[i] = x[from + i] * (0.5 - 0.5 * std::cos(phase));
        total += windowed[i] * windowed[i];
    }

    std::set<int> bins;

    for (const double f0 : strings)
    {
        for (int h = 1; h <= kHarmonics; ++h)
        {
            const int nearest = static_cast<int>(std::lround(f0 * h * ratio));

            for (int bin = nearest - 2; bin <= nearest + 2; ++bin)
            {
                bins.insert(bin);
            }
        }
    }

    double on = 0.0;

    for (const int bin : bins)
    {
        const double w = 2.0 * kPi * bin / static_cast<double>(n);
        const double c = 2.0 * std::cos(w);
        double s1 = 0.0;
        double s2 = 0.0;

        for (const double v : windowed)
        {
            const double s0 = v + c * s1 - s2;
            s2 = s1;
            s1 = s0;
        }

        on += 2.0 * (s1 * s1 + s2 * s2 - c * s1 * s2) / static_cast<double>(n);
    }

    return 10.0 * std::log10(std::max(total - on, total * 1.0e-9) / on);
}

double Rms(const std::vector<float>& x, size_t from, size_t to)
{
    double sum = 0.0;

    for (size_t i = from; i < to; ++i)
    {
        sum += static_cast<double>(x[i]) * x[i];
    }

    return std::sqrt(sum / static_cast<double>(to - from));
}

double MaxStep(const std::vector<float>& x, size_t from, size_t to)
{
    double worst = 0.0;

    for (size_t i = from + 1; i < to; ++i)
    {
        worst = std::max(worst, static_cast<double>(std::abs(x[i] - x[i - 1])));
    }

    return worst;
}

void TestChordIsCleaner()
{
    std::cout << "\n--- A held chord ---\n";
    const auto input = Chord(kChord, 3.0);

    for (const double semitones : {-12.0, -5.0, -3.0, 3.0, 5.0, 12.0})
    {
        const auto splices = Render(input, semitones, false);
        const auto smooth = Render(input, semitones, true);
        const double before = StrayDb(splices.left, kChord, semitones);
        const double after = StrayDb(smooth.left, kChord, semitones);
        const double level = 20.0 * std::log10(Rms(smooth.left, input.size() / 2, input.size()) /
                                               Rms(input, input.size() / 2, input.size()));
        const double share = static_cast<double>(smooth.chordSamples) / static_cast<double>(input.size());
        Check(after < before - 5.0 && after < -11.0 && share > 0.7 && std::abs(level) < 1.5,
              Num(semitones, 0) + " st: less stray sound, at the same level",
              Num(before) + " to " + Num(after) + " dB, level " + Num(level) + " dB, " + Num(100.0 * share, 0) + "%");
    }
}

void TestLeftToTheSplices()
{
    std::cout << "\n--- What stays with the splices ---\n";
    const auto chord = Chord(kChord, 2.0);

    for (const double semitones : {-2.0, -1.0, 1.0, 2.0})
    {
        const auto on = Render(chord, semitones, true);
        Check(on.chords == 0 && on.left == Render(chord, semitones, false).left,
              Num(semitones, 0) + " st: the same output on and off");
    }

    for (const double note : {82.407, 110.0, 329.628})
    {
        const auto tone = Chord({note}, 2.0);
        const auto on = Render(tone, -5.0, true);
        Check(on.chords == 0 && on.left == Render(tone, -5.0, false).left,
              "one string at " + Num(note, 0) + " Hz: the same output on and off");
    }

    SpliceTransposer engine;
    engine.Prepare(kSampleRate);
    engine.SetChordPath(true);
    engine.SetSemitones(-5.0, false);
    engine.Engage();
    const auto plain = Render(chord, -5.0, false);
    bool same = true;

    for (size_t i = 0; i < chord.size(); ++i)
    {
        float left = 0.0f;
        float right = 0.0f;
        engine.Write(chord[i], chord[i]);
        engine.Process(left, right);
        same = same && left == plain.left[i];
    }

    Check(same && engine.ChordCount() == 0, "prepared without it, turning it on does nothing");
}

void TestPickOverChord()
{
    std::cout << "\n--- A pick over a held chord ---\n";
    auto input = Chord(kChord, 2.0);
    const auto pickAt = static_cast<size_t>(1.2 * kSampleRate);
    const auto note = guitarfx::test::RenderPhrase({{0.0, 0.6, 329.628, 0.5}}, 0.8, kSampleRate, 3);

    for (size_t i = 0; i < note.size() && pickAt + i < input.size(); ++i)
    {
        input[pickAt + i] = 0.4f * input[pickAt + i] + note[i];
    }

    for (const double semitones : {-5.0, 5.0})
    {
        bool heardBefore = false;
        long long samplesAtPick = 0;
        long long samplesAfter = 0;
        const auto smooth = Render(input, semitones, true, 1.0f, [&](SpliceTransposer& engine, size_t i) {
            heardBefore = heardBefore || (i == pickAt && engine.ChordSamples() > 0);
            samplesAtPick = i == pickAt ? engine.ChordSamples() : samplesAtPick;
            samplesAfter = i == pickAt + 960 ? engine.ChordSamples() : samplesAfter;
        });
        // The tap is alone again within 10 ms of the pick, so of the next 20 ms at most half is the chord's.
        Check(heardBefore && samplesAfter - samplesAtPick < 480,
              Num(semitones, 0) + " st: the pick brings back the tap",
              std::to_string(samplesAfter - samplesAtPick) + " samples later");

        const auto splices = Render(input, semitones, false);
        const double sharp = MaxStep(smooth.left, pickAt, pickAt + 1200);
        const double wanted = MaxStep(splices.left, pickAt, pickAt + 1200);
        Check(sharp > 0.7 * wanted, Num(semitones, 0) + " st: and is as sharp as without it",
              Num(sharp, 3) + " against " + Num(wanted, 3));
    }
}

void TestChangesMidChord()
{
    std::cout << "\n--- Changes in the middle of a chord ---\n";
    const auto input = Chord(kChord, 3.0);
    const auto at = static_cast<size_t>(1.5 * kSampleRate);
    const double level = Rms(input, 0, input.size());

    struct Case
    {
        const char* name;
        double semitones;
        bool on;
        std::function<void(SpliceTransposer&)> change;
        bool chordAfter;
    };

    const std::vector<Case> cases = {
        {"turned off", -5.0, true, [](SpliceTransposer& e) { e.SetChordPath(false); }, false},
        {"turned on", -5.0, false, [](SpliceTransposer& e) { e.SetChordPath(true); }, true},
        {"moved from -5 to -2 st", -5.0, true, [](SpliceTransposer& e) { e.SetSemitones(-2.0, false); }, false},
        {"moved from -2 to -5 st", -2.0, true, [](SpliceTransposer& e) { e.SetSemitones(-5.0, false); }, true},
        {"moved from -5 to -7 st", -5.0, true, [](SpliceTransposer& e) { e.SetSemitones(-7.0, false); }, true},
        {"moved from -5 to +5 st", -5.0, true, [](SpliceTransposer& e) { e.SetSemitones(5.0, false); }, true},
        {"swept from -12 to +12 st", -12.0, true, [](SpliceTransposer& e) { e.SetSemitones(12.0, true); }, true},
    };

    for (const Case& c : cases)
    {
        long long atTheEnd = 0;
        const auto out = Render(input, c.semitones, c.on, 1.0f, [&](SpliceTransposer& engine, size_t i) {
            if (i == at)
            {
                c.change(engine);
            }

            atTheEnd = i == input.size() - 4800 ? engine.ChordSamples() : atTheEnd;
        });
        const bool chordAfter = out.chordSamples > atTheEnd;
        const double usual = std::max(MaxStep(out.left, at - 24000, at), MaxStep(out.left, at + 24000, at + 60000));
        const double step = MaxStep(out.left, at, at + 24000);
        double quietest = 1.0e9;

        for (size_t from = at; from + 960 <= at + 24000; from += 480)
        {
            quietest = std::min(quietest, Rms(out.left, from, from + 960));
        }

        Check(chordAfter == c.chordAfter && step < 1.35 * usual && quietest > 0.3 * level, c.name,
              "step " + Num(step, 3) + " against " + Num(usual, 3) + ", quietest 20 ms " +
                  Num(20.0 * std::log10(quietest / level)) + " dB");
    }
}

void TestStereo()
{
    std::cout << "\n--- Stereo ---\n";
    const auto input = Chord(kChord, 2.0);

    for (const float gain : {1.0f, 0.5f, -0.25f})
    {
        const auto out = Render(input, -5.0, true, gain);
        double worst = 0.0;

        for (size_t i = 0; i < input.size(); ++i)
        {
            worst = std::max(worst, static_cast<double>(std::abs(out.right[i] - gain * out.left[i])));
        }

        Check(out.chords > 0 && worst < 1.0e-5, "the right channel stays " + Num(gain, 2) + " of the left",
              "worst " + Num(worst, 8));
    }
}

/// Several engines on one input, sharing an analyser as the Harmonizer's voices do.
struct SharedEngines
{
    explicit SharedEngines(const std::vector<double>& shifts)
    {
        analyser.Prepare(kSampleRate, true);

        for (const double semitones : shifts)
        {
            auto& engine = engines.emplace_back(std::make_unique<SpliceTransposer>());
            engine->SetSemitones(semitones, false);
            engine->Prepare(kSampleRate, true, &analyser);
            engine->SetChordPath(true);
            engine->Engage();
        }
    }

    void Process(float left, float right, std::vector<float>& out)
    {
        analyser.Write(left, right);

        for (size_t e = 0; e < engines.size(); ++e)
        {
            float shiftedRight = 0.0f;
            engines[e]->Write(left, right);
            engines[e]->Process(out[e], shiftedRight);
        }
    }

    guitarfx::ChordAnalyser analyser;
    std::vector<std::unique_ptr<SpliceTransposer>> engines;
};

void TestSharedAnalysis()
{
    std::cout << "\n--- Engines sharing one analysis ---\n";
    const auto input = Chord(kChord, 3.0);
    const std::vector<double> shifts = {-12.0, -5.0, 4.0, 7.0};
    std::vector<std::vector<float>> outputs(shifts.size(), std::vector<float>(input.size()));
    std::vector<float> now(shifts.size());
    SharedEngines four(shifts);

    for (size_t i = 0; i < input.size(); ++i)
    {
        four.Process(input[i], 0.9f * input[i], now);

        for (size_t e = 0; e < shifts.size(); ++e)
        {
            outputs[e][i] = now[e];
        }
    }

    for (size_t e = 0; e < shifts.size(); ++e)
    {
        const auto own = Render(input, shifts[e], true, 0.9f);
        const double shared = StrayDb(outputs[e], kChord, shifts[e]);
        const double alone = StrayDb(own.left, kChord, shifts[e]);
        Check(four.engines[e]->ChordCount() > 0 && shared < alone + 1.5, Num(shifts[e], 0) + " st: as clean as alone",
              Num(shared) + " against " + Num(alone) + " dB");
    }

    const double hops = static_cast<double>(input.size()) / four.analyser.Hop();
    const double frames = static_cast<double>(four.analyser.FrameCount());
    Check(frames > 0.5 * hops && frames < 1.1 * hops, "each frame is analysed once for all four",
          Num(frames, 0) + " frames in " + Num(hops, 0) + " hops");

    // Alone on a shared analyser, an engine keeps its own time.
    SharedEngines one({-5.0});
    const auto own = Render(input, -5.0, true, 0.9f);
    bool same = true;

    for (size_t i = 0; i < input.size(); ++i)
    {
        one.Process(input[i], 0.9f * input[i], now);
        same = same && now[0] == own.left[i];
    }

    Check(same && own.chords > 0, "one engine on a shared analyser plays exactly as with its own");
}

void TestHostileInput()
{
    std::cout << "\n--- Hostile input ---\n";
    auto input = Chord(kChord, 2.0);
    const size_t at = input.size() / 2;
    input[at] = test_support::RuntimeNaNf();
    input[at + 100] = 1.0e30f;
    input[at + 200] = test_support::RuntimeInfinityf();
    input[at + 300] = 1.0e-42f;
    std::fill(input.begin() + static_cast<std::ptrdiff_t>(at) + 4800,
              input.begin() + static_cast<std::ptrdiff_t>(at) + 14400, 0.0f);

    for (const double semitones : {-36.0, -12.0, 3.0, 12.0, 24.0})
    {
        const auto out = Render(input, semitones, true);
        const auto finite = [](float v) { return guitarfx::IsFinite(v); };
        const double tail = Rms(out.left, input.size() - 9600, input.size());
        Check(std::all_of(out.left.begin(), out.left.end(), finite) &&
                  std::all_of(out.right.begin(), out.right.end(), finite) && tail > 0.01 && tail < 1.0,
              Num(semitones, 0) + " st: finite, and playing again after it", "level " + Num(tail, 3));
    }
}

void TestNoAllocations()
{
    std::cout << "\n--- Audio thread allocations ---\n";
    const auto input = Chord(kChord, 1.5);
    SpliceTransposer engine;
    engine.Prepare(kSampleRate, true);
    engine.SetSemitones(-5.0, false);
    engine.Engage();
    const auto allocations = audio_thread_allocations::CountOnAudioThread([&] {
        for (size_t i = 0; i < input.size(); ++i)
        {
            if (i % 24000 == 0)
            {
                engine.SetChordPath(i != 48000);
            }

            float left = 0.0f;
            float right = 0.0f;
            engine.Write(input[i], 0.9f * input[i]);
            engine.Process(left, right);
        }
    });

    Check(allocations.count == 0 && engine.ChordCount() > 0,
          "taking up chords and turning it on and off allocate nothing",
          audio_thread_allocations::Describe(allocations));

    SharedEngines four({-12.0, -5.0, 4.0, 7.0});
    std::vector<float> out(4);
    const auto shared = audio_thread_allocations::CountOnAudioThread([&] {
        for (const float v : input)
        {
            four.Process(v, 0.9f * v, out);
        }
    });

    Check(shared.count == 0 && four.engines[0]->ChordCount() > 0, "nor does sharing an analysis",
          audio_thread_allocations::Describe(shared));
}

std::vector<float> RenderEffect(guitarfx::EffectProcessor& effect, const std::vector<float>& input, int blockSize)
{
    std::vector<float> out(input.size());
    std::vector<float> right(input.size());

    for (size_t pos = 0; pos < input.size(); pos += static_cast<size_t>(blockSize))
    {
        const int n = static_cast<int>(std::min(static_cast<size_t>(blockSize), input.size() - pos));
        auto* in = const_cast<float*>(input.data() + pos);
        float* inputs[2] = {in, in};
        float* outputs[2] = {out.data() + pos, right.data() + pos};
        effect.Process(inputs, outputs, n);
    }

    return out;
}

void TestEffects()
{
    std::cout << "\n--- The effects that offer it ---\n";
    const auto input = Chord(kChord, 1.0);

    struct Case
    {
        const char* name;
        const char* type;
        std::vector<std::pair<std::string, double>> params;
    };

    const std::vector<Case> cases = {
        {"Transpose", guitarfx::EffectGuids::kTranspose, {{"engine", 1.0}, {"semitones", -5.0}}},
        {"Pitch Shift", guitarfx::EffectGuids::kPitchShift, {{"engine", 1.0}, {"semitones", 5.0}}},
        {"Octave", guitarfx::EffectGuids::kOctave, {{"engine", 1.0}}},
        {"Harmonizer",
         guitarfx::EffectGuids::kHarmonizer,
         {{"mode", 1.0}, {"voice1Semitones", 4.0}, {"humanize", 1.0}}},
        {"Harmonizer, 4 voices",
         guitarfx::EffectGuids::kHarmonizer,
         {{"mode", 1.0},
          {"voice1Semitones", 4.0},
          {"voice2On", 1.0},
          {"voice2Semitones", 7.0},
          {"voice3On", 1.0},
          {"voice3Semitones", -5.0},
          {"voice4On", 1.0},
          {"voice4Semitones", -12.0}}},
    };

    for (const Case& c : cases)
    {
        const auto info = guitarfx::EffectRegistry::Instance().GetTypeInfo(c.type);
        const auto declared =
            std::find_if(info->parameters.begin(), info->parameters.end(), [](const auto& p) { return p.id == kKey; });
        const auto render = [&](double value, bool beforePrepare, int blockSize) {
            auto effect = guitarfx::EffectRegistry::Instance().Create(c.type);

            if (beforePrepare)
            {
                effect->SetParam(kKey, value);
            }

            effect->Prepare(kSampleRate, 512);

            for (const auto& [key, v] : c.params)
            {
                effect->SetParam(key, v);
            }

            if (!beforePrepare)
            {
                effect->SetParam(kKey, value);
            }

            effect->SetParam(kKey, test_support::RuntimeNaN());
            Check(effect->GetParam(kKey) == value, std::string(c.name) + " keeps its setting through a NaN");
            return RenderEffect(*effect, input, blockSize);
        };

        Check(declared != info->parameters.end() && declared->defaultValue == 0.0 && declared->unit == "toggle",
              std::string(c.name) + " declares it, off by default");
        const auto off = render(0.0, false, 64);
        const auto on = render(1.0, false, 64);
        Check(on != off, std::string(c.name) + " sounds different with it on");
        Check(render(1.0, true, 64) == on, std::string(c.name) + ": set before Prepare, the same");
        Check(render(1.0, false, 1) == on && render(1.0, false, 512) == on,
              std::string(c.name) + ": blocks of 64, 1 and 512 give the same output");
    }
}

void TestGlobalTranspose()
{
    std::cout << "\n--- The global transpose ---\n";
    guitarfx::GlobalSignalChainConfig config;
    guitarfx::SignalGraphExecutor pre;
    guitarfx::SignalGraphExecutor post;
    guitarfx::GlobalChainEditor editor{config, pre, post};
    guitarfx::GlobalChainEditor::NormalizeConfig(config);
    pre.SetGraph(guitarfx::GlobalChainEditor::LivePreChain(config.preChainGraph));
    pre.Prepare(kSampleRate, 64);
    const auto running = [&] { return pre.GetNodeProcessor("global_transpose")->GetParam(kKey); };
    Check(running() == 0.0, "it is off to begin with");

    editor.SetTransposeSmoothChords(true);
    editor.SetTranspose(-5);
    Check(running() == 1.0 && config.preChainGraph.FindNode("global_transpose")->params.at(kKey) == 1.0,
          "turned on, it is stored and running");

    editor.SetTranspose(0);
    guitarfx::GlobalChainEditor::NormalizeConfig(config);
    pre.SetGraph(guitarfx::GlobalChainEditor::LivePreChain(config.preChainGraph));
    pre.Prepare(kSampleRate, 64);
    Check(running() == 1.0, "and stays on through 0 st and a rebuild");

    editor.SetTransposeSmoothChords(false);
    Check(running() == 0.0 && config.preChainGraph.FindNode("global_transpose")->params.at(kKey) == 0.0,
          "turned off, it is off in both");
}
} // namespace

int main()
{
    guitarfx::RegisterAllEffects();
    std::cout << "=== Smooth Chords ===\n";
    TestChordIsCleaner();
    TestLeftToTheSplices();
    TestPickOverChord();
    TestChangesMidChord();
    TestStereo();
    TestSharedAnalysis();
    TestHostileInput();
    TestNoAllocations();
    TestEffects();
    TestGlobalTranspose();
    std::cout << "\n" << (gFailures == 0 ? "All tests passed" : std::to_string(gFailures) + " failure(s)") << std::endl;
    return gFailures == 0 ? 0 : 1;
}
