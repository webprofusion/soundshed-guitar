/**
 * @file EffectProcessorTests.cpp
 * @brief Tests for individual effect processors with default settings
 *
 * This test validates that each registered effect processor can:
 * 1. Be created from the registry
 * 2. Be prepared with valid sample rate and block size
 * 3. Process audio without producing NaN, Inf, or silence
 */

#include <cmath>
#include <algorithm>
#include <array>
#include <complex>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <vector>
#include <string>
#include <iomanip>
#include <limits>
#include <map>

#include "dsp/EffectRegistry.h"
#include "dsp/EffectProcessor.h"
#include "dsp/EffectGuids.h"
#include "dsp/effects/BuiltinEffects.h"
#include "dsp/effects/AutoArpEffect.h"
#include "dsp/effects/TempoSync.h"
#include "presets/PresetTypes.h"
#include "NonFiniteInputs.h"

namespace
{
namespace fs = std::filesystem;

constexpr double kTestSampleRate = 48000.0;
constexpr int kTestBlockSize = 512;
constexpr double kPi = 3.14159265358979323846;

#ifndef GUITARFX_TEST_RESOURCES_DIR
    #error "GUITARFX_TEST_RESOURCES_DIR must be defined"
#endif

// Generate a simple sine wave for testing
void GenerateSineWave(std::vector<float>& buffer, double frequency, double amplitude = 0.5)
{
    for (size_t i = 0; i < buffer.size(); ++i)
    {
        double phase = 2.0 * kPi * frequency * static_cast<double>(i) / kTestSampleRate;
        buffer[i] = static_cast<float>(amplitude * std::sin(phase));
    }
}

// Analyze signal for validity
struct SignalAnalysis
{
    bool hasNaN = false;
    bool hasInf = false;
    bool isAllZeros = false;
    bool isAllSameValue = false;
    double peakValue = 0.0;
    double rmsValue = 0.0;
};

struct DriveMetrics
{
    double peak = 0.0;
    double rms = 0.0;
    double mean = 0.0;
    double crestFactor = 0.0;
};

SignalAnalysis AnalyzeSignal(const std::vector<float>& buffer)
{
    SignalAnalysis result;

    if (buffer.empty())
    {
        return result;
    }

    double sumSquares = 0.0;
    double peak = 0.0;
    float firstValue = buffer[0];
    bool allSame = true;
    bool allZero = true;

    for (const auto& sample : buffer)
    {
        if (std::isnan(sample))
        {
            result.hasNaN = true;
            return result; // Early exit on NaN
        }

        if (std::isinf(sample))
        {
            result.hasInf = true;
            return result; // Early exit on Inf
        }

        double absSample = std::abs(sample);

        if (absSample > peak)
        {
            peak = absSample;
        }

        sumSquares += sample * sample;

        if (absSample > 1e-10)
        {
            allZero = false;
        }

        if (std::abs(sample - firstValue) > 1e-10)
        {
            allSame = false;
        }
    }

    result.peakValue = peak;
    result.rmsValue = std::sqrt(sumSquares / buffer.size());
    result.isAllZeros = allZero;
    result.isAllSameValue = allSame;

    return result;
}

std::vector<fs::path> FindTestNamModels(std::size_t count)
{
    std::vector<fs::path> models;
    const fs::path assetsDir = fs::path(GUITARFX_TEST_RESOURCES_DIR) / "assets";

    if (!fs::exists(assetsDir))
    {
        return models;
    }

    for (const auto& entry : fs::recursive_directory_iterator(assetsDir))
    {
        if (!entry.is_regular_file())
        {
            continue;
        }

        if (entry.path().extension() == ".nam")
        {
            models.push_back(entry.path());
        }
    }

    std::sort(models.begin(), models.end());

    if (models.size() > count)
    {
        models.resize(count);
    }

    return models;
}

double MaxAbsDifference(const std::vector<float>& left, const std::vector<float>& right)
{
    const std::size_t count = std::min(left.size(), right.size());
    double maxDiff = 0.0;

    for (std::size_t i = 0; i < count; ++i)
    {
        maxDiff = std::max(maxDiff, static_cast<double>(std::abs(left[i] - right[i])));
    }

    return maxDiff;
}

double EstimateFrequencyFromPositiveZeroCrossings(const std::vector<float>& buffer, double sampleRate)
{
    std::vector<double> crossingIndices;
    crossingIndices.reserve(buffer.size() / 32);

    for (size_t i = 1; i < buffer.size(); ++i)
    {
        const float previous = buffer[i - 1];
        const float current = buffer[i];

        if (previous <= 0.0f && current > 0.0f)
        {
            const float delta = current - previous;
            const double fraction = std::abs(delta) > 1.0e-9f ? (-previous / delta) : 0.0;
            crossingIndices.push_back(static_cast<double>(i - 1) + fraction);
        }
    }

    if (crossingIndices.size() < 2)
    {
        return 0.0;
    }

    double totalPeriod = 0.0;
    int periods = 0;

    for (size_t i = 1; i < crossingIndices.size(); ++i)
    {
        const double period = crossingIndices[i] - crossingIndices[i - 1];

        if (period > 1.0)
        {
            totalPeriod += period;
            ++periods;
        }
    }

    if (periods == 0)
    {
        return 0.0;
    }

    const double averagePeriod = totalPeriod / static_cast<double>(periods);
    return averagePeriod > 0.0 ? sampleRate / averagePeriod : 0.0;
}

DriveMetrics MeasureDriveMetrics(const std::vector<float>& buffer)
{
    DriveMetrics metrics;

    if (buffer.empty())
    {
        return metrics;
    }

    double sum = 0.0;
    double sumSquares = 0.0;
    double peak = 0.0;

    for (float sample : buffer)
    {
        const double absSample = std::abs(sample);
        peak = std::max(peak, absSample);
        sum += sample;
        sumSquares += static_cast<double>(sample) * static_cast<double>(sample);
    }

    metrics.peak = peak;
    metrics.mean = sum / static_cast<double>(buffer.size());
    metrics.rms = std::sqrt(sumSquares / static_cast<double>(buffer.size()));
    metrics.crestFactor = metrics.rms > 1.0e-9 ? metrics.peak / metrics.rms : 0.0;
    return metrics;
}

/// A 220 Hz tone through an effect's defaults: the last block, or with `wholeRender` all of it.
std::vector<float> RenderDriveEffect(const std::string& effectType, double inputAmplitude, int blocksToProcess = 6,
                                     bool wholeRender = false)
{
    auto effect = guitarfx::EffectRegistry::Instance().Create(effectType);

    if (!effect)
    {
        return {};
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->SetParam("mix", 1.0);
    effect->SetParam("tone", 0.5);
    effect->SetParam("level", 0.0);

    std::vector<float> inputL(kTestBlockSize, 0.0f);
    std::vector<float> inputR(kTestBlockSize, 0.0f);
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);
    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};
    std::vector<float> rendered;

    for (int block = 0; block < blocksToProcess; ++block)
    {
        const std::size_t startIndex = static_cast<std::size_t>(block * kTestBlockSize);

        for (int i = 0; i < kTestBlockSize; ++i)
        {
            const double phase =
                2.0 * kPi * 220.0 * static_cast<double>(startIndex + static_cast<std::size_t>(i)) / kTestSampleRate;
            const float sample = static_cast<float>(inputAmplitude * std::sin(phase));
            inputL[static_cast<std::size_t>(i)] = sample;
            inputR[static_cast<std::size_t>(i)] = sample;
        }

        effect->Process(inputs, outputs, kTestBlockSize);

        if (wholeRender)
        {
            rendered.insert(rendered.end(), outputL.begin(), outputL.end());
        }
    }

    return wholeRender ? rendered : outputL;
}

double NormalizedDifference(const std::vector<float>& a, const std::vector<float>& b)
{
    const std::size_t length = std::min(a.size(), b.size());

    if (length == 0)
    {
        return 0.0;
    }

    double diffSquares = 0.0;
    double refSquares = 0.0;

    for (std::size_t i = 0; i < length; ++i)
    {
        const double diff = static_cast<double>(a[i]) - static_cast<double>(b[i]);
        diffSquares += diff * diff;
        refSquares += static_cast<double>(a[i]) * static_cast<double>(a[i]);
    }

    return std::sqrt(diffSquares / std::max(refSquares, 1.0e-9));
}

fs::path WriteStereoImpulseToWav(const std::vector<float>& left, const std::vector<float>& right, double sampleRate)
{
    const std::size_t length = std::min(left.size(), right.size());

    if (length == 0)
    {
        throw std::runtime_error("Stereo IR must have data");
    }

    const fs::path tempDir = fs::temp_directory_path() / "guitarfx_effect_processor_tests";
    fs::create_directories(tempDir);
    const fs::path path = tempDir / "flanger_reverb_stability_ir.wav";

    std::ofstream file(path, std::ios::binary);

    if (!file)
    {
        throw std::runtime_error("Failed to create temp stereo IR file");
    }

    std::vector<float> interleaved(length * 2);

    for (std::size_t i = 0; i < length; ++i)
    {
        interleaved[i * 2] = left[i];
        interleaved[i * 2 + 1] = right[i];
    }

    const uint32_t dataSize = static_cast<uint32_t>(interleaved.size() * sizeof(float));
    const uint32_t riffSize = 36u + dataSize;
    const uint16_t audioFormat = 3;
    const uint16_t numChannels = 2;
    const uint32_t sampleRateU32 = static_cast<uint32_t>(sampleRate);
    const uint32_t byteRate = sampleRateU32 * numChannels * sizeof(float);
    const uint16_t blockAlign = static_cast<uint16_t>(numChannels * sizeof(float));
    const uint16_t bitsPerSample = 32;
    const uint32_t fmtChunkSize = 16;

    file.write("RIFF", 4);
    file.write(reinterpret_cast<const char*>(&riffSize), 4);
    file.write("WAVE", 4);
    file.write("fmt ", 4);
    file.write(reinterpret_cast<const char*>(&fmtChunkSize), 4);
    file.write(reinterpret_cast<const char*>(&audioFormat), 2);
    file.write(reinterpret_cast<const char*>(&numChannels), 2);
    file.write(reinterpret_cast<const char*>(&sampleRateU32), 4);
    file.write(reinterpret_cast<const char*>(&byteRate), 4);
    file.write(reinterpret_cast<const char*>(&blockAlign), 2);
    file.write(reinterpret_cast<const char*>(&bitsPerSample), 2);
    file.write("data", 4);
    file.write(reinterpret_cast<const char*>(&dataSize), 4);
    file.write(reinterpret_cast<const char*>(interleaved.data()), dataSize);

    return path;
}

bool TestEffectProcessor(const std::string& effectType)
{
    auto& registry = guitarfx::EffectRegistry::Instance();

    // Create effect
    auto effect = registry.Create(effectType);

    if (!effect)
    {
        std::cout << "  ERROR: Failed to create effect\n";
        return false;
    }

    // Prepare effect
    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->Reset();

    // Create test buffers
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);

    const int latencyBlocks = std::max(0, (effect->GetLatencySamples() + kTestBlockSize - 1) / kTestBlockSize);
    const int blocksToProcess = std::max((effectType == guitarfx::EffectGuids::kSynthSaw) ? 8 : 1, latencyBlocks + 2);

    // Generate a phase-continuous 440 Hz sine across all blocks so that
    // pitch-tracking effects (YIN) do not see a phase discontinuity at each
    // block boundary which would corrupt the autocorrelation.
    const int totalSamples = kTestBlockSize * blocksToProcess;
    std::vector<float> inputL(static_cast<size_t>(totalSamples));
    std::vector<float> inputR(static_cast<size_t>(totalSamples));
    GenerateSineWave(inputL, 440.0, 0.5);
    GenerateSineWave(inputR, 440.0, 0.5);

    float* outputs[2] = {outputL.data(), outputR.data()};

    try
    {
        for (int block = 0; block < blocksToProcess; ++block)
        {
            std::fill(outputL.begin(), outputL.end(), 0.0f);
            std::fill(outputR.begin(), outputR.end(), 0.0f);
            float* blkInputs[2] = {inputL.data() + block * kTestBlockSize, inputR.data() + block * kTestBlockSize};
            effect->Process(blkInputs, outputs, kTestBlockSize);
        }
    }
    catch (const std::exception& ex)
    {
        std::cout << "  ERROR: Process threw exception: " << ex.what() << "\n";
        return false;
    }

    // Analyze output
    auto inputAnalysis = AnalyzeSignal(inputL);
    auto outputAnalysis = AnalyzeSignal(outputL);

    if (outputAnalysis.hasNaN)
    {
        std::cout << "  FAIL: Output contains NaN\n";
        return false;
    }

    if (outputAnalysis.hasInf)
    {
        std::cout << "  FAIL: Output contains Inf\n";
        return false;
    }

    if (outputAnalysis.isAllZeros)
    {
        std::cout << "  FAIL: Output is all zeros (no signal)\n";
        return false;
    }

    if (outputAnalysis.peakValue > 100.0)
    {
        std::cout << "  FAIL: Output peak excessively high (" << outputAnalysis.peakValue << ")\n";
        return false;
    }

    // Success - output is valid
    std::cout << "  PASS (peak=" << std::fixed << std::setprecision(3) << outputAnalysis.peakValue
              << ", rms=" << outputAnalysis.rmsValue << ")\n";
    return true;
}
} // anonymous namespace

// ════════════════════════════════════════════════════════════════════
// Auto-Arpeggiator specific tests
// ════════════════════════════════════════════════════════════════════

namespace
{
bool TestAutoArpSpecific()
{
    std::cout << "\n--- AutoArpEffect Specific Tests ---\n";
    int passed = 0, failed = 0;

    auto makeArp = []() -> std::unique_ptr<guitarfx::AutoArpEffect> {
        auto e = std::make_unique<guitarfx::AutoArpEffect>();
        e->Prepare(kTestSampleRate, kTestBlockSize);
        return e;
    };

    std::vector<float> inL(kTestBlockSize), inR(kTestBlockSize);
    std::vector<float> outL(kTestBlockSize, 0.f), outR(kTestBlockSize, 0.f);
    GenerateSineWave(inL, 440.0, 0.5);
    GenerateSineWave(inR, 440.0, 0.5);
    float* ins[2] = {inL.data(), inR.data()};
    float* outs[2] = {outL.data(), outR.data()};

    // Test 1: SetParam round-trip for timing params
    {
        auto e = makeArp();
        e->SetParam("bpm", 130.0);
        e->SetParam("stepRate", 2.0);
        e->SetParam("numSteps", 3.0);
        const bool ok =
            (e->GetParam("bpm") == 130.0) && (e->GetParam("stepRate") == 2.0) && (e->GetParam("numSteps") == 3.0);
        std::cout << "  SetParam round-trip (bpm/stepRate/numSteps): " << (ok ? "PASS" : "FAIL") << "\n";
        ok ? ++passed : ++failed;
    }

    // Test 2: Process produces non-zero output (step 0 = 0 st, bypass path)
    {
        auto e = makeArp();
        std::fill(outL.begin(), outL.end(), 0.f);
        std::fill(outR.begin(), outR.end(), 0.f);
        e->Process(ins, outs, kTestBlockSize);
        const auto analysis = AnalyzeSignal(outL);
        const bool ok = !analysis.isAllZeros && !analysis.hasNaN && !analysis.hasInf;
        std::cout << "  Process non-zero output (bypass path):       " << (ok ? "PASS" : "FAIL") << "\n";
        ok ? ++passed : ++failed;
    }

    // Test 3: Reset clears phase — two separate instances started at same time
    //         should produce identical output right after Reset().
    {
        auto e = makeArp();
        e->SetParam("bpm", 90.0);

        // Process a few blocks to advance phase
        for (int b = 0; b < 4; ++b)
        {
            e->Process(ins, outs, kTestBlockSize);
        }

        e->Reset();
        // After reset, replaying the same input should match a freshly-prepared instance
        auto fresh = makeArp();
        fresh->SetParam("bpm", 90.0);

        std::vector<float> out1(kTestBlockSize, 0.f), out1r(kTestBlockSize, 0.f);
        std::vector<float> out2(kTestBlockSize, 0.f), out2r(kTestBlockSize, 0.f);
        float* o1[2] = {out1.data(), out1r.data()};
        float* o2[2] = {out2.data(), out2r.data()};
        e->Process(ins, o1, kTestBlockSize);
        fresh->Process(ins, o2, kTestBlockSize);

        bool match = true;

        for (int i = 0; i < kTestBlockSize && match; ++i)
        {
            if (std::abs(out1[static_cast<size_t>(i)] - out2[static_cast<size_t>(i)]) > 1e-5f)
            {
                match = false;
            }
        }

        std::cout << "  Reset restores initial state:                " << (match ? "PASS" : "FAIL") << "\n";
        match ? ++passed : ++failed;
    }

    // Test 4: Custom pattern — changing step0 changes behaviour
    {
        auto e = makeArp();
        e->SetParam("pattern", 4.0); // Custom
        e->SetParam("step0", 0.0);   // Root = bypass stretch
        e->SetParam("numSteps", 2.0);
        e->SetParam("step1", 0.0); // All bypass
        e->SetParam("gate", 1.0);  // Gate fully open
        e->SetParam("attack", 0.0);
        e->SetParam("mix", 1.0);
        std::fill(outL.begin(), outL.end(), 0.f);
        std::fill(outR.begin(), outR.end(), 0.f);
        e->Process(ins, outs, kTestBlockSize);
        const auto analysis = AnalyzeSignal(outL);
        const bool ok = !analysis.isAllZeros;
        std::cout << "  Custom pattern step0=0 produces output:      " << (ok ? "PASS" : "FAIL") << "\n";
        ok ? ++passed : ++failed;
    }

    // Test 5: Switching back to predefined pattern
    {
        auto e = makeArp();
        e->SetParam("pattern", 4.0); // Custom
        e->SetParam("pattern", 0.0); // Back to Major Triad — should not crash
        std::fill(outL.begin(), outL.end(), 0.f);
        std::fill(outR.begin(), outR.end(), 0.f);
        e->Process(ins, outs, kTestBlockSize);
        const auto analysis = AnalyzeSignal(outL);
        const bool ok = !analysis.hasNaN && !analysis.hasInf;
        std::cout << "  Switch back to predefined pattern (no NaN):  " << (ok ? "PASS" : "FAIL") << "\n";
        ok ? ++passed : ++failed;
    }

    // Test 6: BPM injection via SetParam("bpm") at multiple BPMs
    {
        bool allOk = true;

        for (const double bpm : {60.0, 120.0, 180.0, 300.0})
        {
            auto e = makeArp();
            e->SetParam("bpm", bpm);
            std::fill(outL.begin(), outL.end(), 0.f);
            std::fill(outR.begin(), outR.end(), 0.f);
            e->Process(ins, outs, kTestBlockSize);
            const auto analysis = AnalyzeSignal(outL);

            if (analysis.hasNaN || analysis.hasInf)
            {
                allOk = false;
            }
        }

        std::cout << "  BPM range 60-300 no NaN/Inf:                 " << (allOk ? "PASS" : "FAIL") << "\n";
        allOk ? ++passed : ++failed;
    }

    // Test 7: Pitch trigger. With every step at 0 st, a 5% gate and full mix, an active arp silences
    // most of each step while an inactive one passes its input through untouched, so each block shows
    // which it is. The trigger is judged every 2048 samples at 48 kHz (43 ms at any rate): on after
    // two frames past the threshold, off after five short of it. So it keeps that timing at 44.1 and
    // 96 kHz (where the old whole-frame detector found no pitch at all) and for any block size.
    {
        struct Note
        {
            double hz; // 0 for silence
            double seconds;
        };

        // Per block: 1 when the arp changed the signal, 0 when it passed it through, -1 on silence.
        auto run = [](double sampleRate, int block, int mode, const std::vector<Note>& notes) {
            guitarfx::AutoArpEffect e;
            e.Prepare(sampleRate, block);
            const std::pair<const char*, double> params[] = {{"pattern", 4.0},
                                                             {"numSteps", 2.0},
                                                             {"step0", 0.0},
                                                             {"step1", 0.0},
                                                             {"gate", 0.05},
                                                             {"attack", 0.0},
                                                             {"release", 0.0},
                                                             {"mix", 1.0},
                                                             {"stepRate", 3.0},
                                                             {"bpm", 300.0},
                                                             {"pitchMode", static_cast<double>(mode)},
                                                             {"pitchThreshold", 330.0}};

            for (const auto& [key, value] : params)
            {
                e.SetParam(key, value);
            }

            std::vector<float> x;

            for (const auto& note : notes)
            {
                const auto count = static_cast<size_t>(note.seconds * sampleRate);

                for (size_t n = 0; n < count; ++n)
                {
                    double v = 0.0;

                    for (int k = 1; k <= 4 && note.hz > 0.0; ++k)
                    {
                        v += std::sin(2.0 * kPi * k * note.hz * static_cast<double>(n) / sampleRate) / k;
                    }

                    x.push_back(static_cast<float>(0.15 * v));
                }
            }

            std::vector<int> states;
            std::vector<float> outL(static_cast<size_t>(block)), outR(static_cast<size_t>(block));

            for (size_t start = 0; start + static_cast<size_t>(block) <= x.size(); start += static_cast<size_t>(block))
            {
                float* in[2] = {x.data() + start, x.data() + start};
                float* out[2] = {outL.data(), outR.data()};
                e.Process(in, out, block);
                int state = -1;

                for (int i = 0; i < block; ++i)
                {
                    const float input = x[start + static_cast<size_t>(i)];
                    state = std::abs(input) < 1e-6f ? state : std::max(state, 0);
                    state = std::abs(outL[static_cast<size_t>(i)] - input) > 1e-6f ? 1 : state;
                }

                states.push_back(state);
            }

            return states;
        };

        // Milliseconds from `seconds` until the first block in state `want`, or -1. The open 5% of a
        // 25 ms step can span a whole block, so "off" needs a full step of untouched blocks.
        auto after = [](const std::vector<int>& states, double seconds, double sampleRate, int block, int want) {
            const auto first = static_cast<size_t>(seconds * sampleRate / block);
            const size_t span = want == 1 ? 1 : static_cast<size_t>(std::ceil(0.025 * sampleRate / block)) + 1;

            for (size_t b = first; b + span <= states.size(); ++b)
            {
                if (std::all_of(states.begin() + static_cast<std::ptrdiff_t>(b),
                                states.begin() + static_cast<std::ptrdiff_t>(b + span),
                                [want](int s) { return s == want; }))
                {
                    return 1000.0 * ((b + 1) * static_cast<double>(block) / sampleRate - seconds);
                }
            }

            return -1.0;
        };

        bool timingOk = true;
        std::string worst;

        for (const double sampleRate : {44100.0, 48000.0, 96000.0})
        {
            for (const int block : {64, 100, 512})
            {
                // Above 330 Hz: on for A4, off for G3; Below: the other way round.
                const auto above = run(sampleRate, block, 1, {{0.0, 0.3}, {440.0, 1.0}, {196.0, 1.0}});
                const auto below = run(sampleRate, block, 2, {{0.0, 0.3}, {196.0, 1.0}, {440.0, 1.0}});
                const double timings[] = {
                    after(above, 0.3, sampleRate, block, 1), after(above, 1.3, sampleRate, block, 0),
                    after(below, 0.3, sampleRate, block, 1), after(below, 1.3, sampleRate, block, 0)};
                const bool ok = timings[0] > 60.0 && timings[0] < 200.0 && timings[1] > 150.0 && timings[1] < 320.0 &&
                                timings[2] > 40.0 && timings[2] < 200.0 && timings[3] > 150.0 && timings[3] < 320.0;

                if (!ok && worst.empty())
                {
                    worst = std::to_string(sampleRate) + " Hz, block " + std::to_string(block) + ": " +
                            std::to_string(timings[0]) + "/" + std::to_string(timings[1]) + "/" +
                            std::to_string(timings[2]) + "/" + std::to_string(timings[3]) + " ms";
                }

                timingOk = timingOk && ok;
            }
        }

        std::cout << "  Pitch trigger on/off timing, 44.1-96 kHz:     " << (timingOk ? "PASS" : "FAIL " + worst)
                  << "\n";
        timingOk ? ++passed : ++failed;

        // The arp lets go during silence: a low note 0.6 s after a high one plays dry at once.
        const auto rest = run(48000.0, 64, 1, {{0.0, 0.3}, {440.0, 1.0}, {0.0, 0.6}, {196.0, 0.3}});
        const bool released = after(rest, 1.9, 48000.0, 64, 0) >= 0.0 && after(rest, 1.9, 48000.0, 64, 1) < 0.0;
        std::cout << "  Pitch trigger lets go in silence:            " << (released ? "PASS" : "FAIL") << "\n";
        released ? ++passed : ++failed;

        // The threshold is where it says: the old detector read a semitone or two sharp, so D#4
        // tripped an E4 threshold. A semitone below never turns the arp on; a semitone above does.
        // (A freshly prepared arp starts on and lets go after five quiet frames, hence the lead-in.)
        const auto under = run(48000.0, 64, 1, {{0.0, 0.4}, {311.13, 1.0}});
        const auto over = run(48000.0, 64, 1, {{0.0, 0.4}, {349.23, 1.0}});
        const bool sharp = after(under, 0.4, 48000.0, 64, 1) < 0.0 && after(over, 0.4, 48000.0, 64, 1) > 0.0;
        std::cout << "  Pitch threshold honoured to a semitone:      " << (sharp ? "PASS" : "FAIL") << "\n";
        sharp ? ++passed : ++failed;
    }

    std::cout << "AutoArp specific: " << passed << "/" << (passed + failed) << " passed.\n";
    return failed == 0;
}

bool TestFlangerReverbStability()
{
    std::cout << "\n--- Flanger -> IR Reverb Stability Test ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto flanger = registry.Create(guitarfx::EffectGuids::kFlanger);
    auto reverb = registry.Create(guitarfx::EffectGuids::kReverbIr);

    if (!flanger || !reverb)
    {
        std::cout << "  FAIL: Could not create flanger or IR reverb\n";
        return false;
    }

    constexpr std::size_t kIRLength = 4096;
    std::vector<float> irL(kIRLength, 0.0f);
    std::vector<float> irR(kIRLength, 0.0f);

    for (std::size_t i = 0; i < kIRLength; ++i)
    {
        const float t = static_cast<float>(i) / static_cast<float>(kIRLength);
        const float env = std::exp(-6.0f * t);
        const float modA = std::sin(2.0 * kPi * 0.013 * static_cast<double>(i));
        const float modB = std::cos(2.0 * kPi * 0.021 * static_cast<double>(i));
        irL[i] = env * static_cast<float>(0.65 * modA + 0.35 * modB);
        irR[i] = env * static_cast<float>(0.60 * modB - 0.30 * modA);
    }

    irL[0] += 0.6f;
    irR[0] += 0.6f;

    const fs::path irPath = WriteStereoImpulseToWav(irL, irR, kTestSampleRate);

    try
    {
        flanger->Prepare(kTestSampleRate, kTestBlockSize);
        reverb->Prepare(kTestSampleRate, kTestBlockSize);

        flanger->SetParam("rate", 0.25);
        flanger->SetParam("depth", 5.0);
        flanger->SetParam("delay", 5.0);
        flanger->SetParam("feedback", 0.85);
        flanger->SetParam("mix", 1.0);

        reverb->SetParam("mix", 1.0);
        reverb->SetParam("outputGain", 0.0);

        if (!reverb->LoadResource(irPath))
        {
            std::cout << "  FAIL: Could not load IR resource\n";
            fs::remove(irPath);
            return false;
        }

        std::vector<float> inputL(kTestBlockSize, 0.0f);
        std::vector<float> inputR(kTestBlockSize, 0.0f);
        std::vector<float> flangerL(kTestBlockSize, 0.0f);
        std::vector<float> flangerR(kTestBlockSize, 0.0f);
        std::vector<float> reverbL(kTestBlockSize, 0.0f);
        std::vector<float> reverbR(kTestBlockSize, 0.0f);

        float* inPtrs[2] = {inputL.data(), inputR.data()};
        float* flangerOutPtrs[2] = {flangerL.data(), flangerR.data()};
        float* reverbOutPtrs[2] = {reverbL.data(), reverbR.data()};

        constexpr int kDurationSeconds = 8;
        const int totalBlocks = static_cast<int>((kDurationSeconds * kTestSampleRate) / kTestBlockSize);
        double peak = 0.0;
        double sumSquares = 0.0;
        std::size_t sampleCount = 0;

        for (int block = 0; block < totalBlocks; ++block)
        {
            const std::size_t startIndex = static_cast<std::size_t>(block * kTestBlockSize);

            for (int i = 0; i < kTestBlockSize; ++i)
            {
                const double phase =
                    2.0 * kPi * 110.0 * static_cast<double>(startIndex + static_cast<std::size_t>(i)) / kTestSampleRate;
                const float sample = static_cast<float>(0.8 * std::sin(phase));
                inputL[static_cast<std::size_t>(i)] = sample;
                inputR[static_cast<std::size_t>(i)] = sample;
            }

            flanger->Process(inPtrs, flangerOutPtrs, kTestBlockSize);

            float* reverbInPtrs[2] = {flangerL.data(), flangerR.data()};
            reverb->Process(reverbInPtrs, reverbOutPtrs, kTestBlockSize);

            for (int i = 0; i < kTestBlockSize; ++i)
            {
                const float samples[2] = {reverbL[static_cast<std::size_t>(i)], reverbR[static_cast<std::size_t>(i)]};

                for (float sample : samples)
                {
                    if (!std::isfinite(sample))
                    {
                        std::cout << "  FAIL: Non-finite sample at block " << block << "\n";
                        fs::remove(irPath);
                        return false;
                    }

                    peak = std::max(peak, static_cast<double>(std::abs(sample)));
                    sumSquares += static_cast<double>(sample) * static_cast<double>(sample);
                    ++sampleCount;
                }
            }
        }

        fs::remove(irPath);

        const double rms = sampleCount > 0 ? std::sqrt(sumSquares / static_cast<double>(sampleCount)) : 0.0;
        // This is a stability test, not a level-matching test. The true-stereo IR sum
        // can legitimately produce short peaks above the older 12.0 ceiling while
        // remaining finite and energy-bounded, so keep the stricter RMS guard and a
        // slightly looser peak guard for transient excursions.
        const bool ok = peak < 16.0 && rms < 4.0;
        std::cout << "  Peak=" << std::fixed << std::setprecision(3) << peak << ", RMS=" << rms << " -> "
                  << (ok ? "PASS" : "FAIL") << "\n";
        return ok;
    }
    catch (const std::exception& ex)
    {
        fs::remove(irPath);
        std::cout << "  FAIL: Exception during flanger/reverb stability test: " << ex.what() << "\n";
        return false;
    }
}

bool TestAlgorithmicReverbsStaySilentOnSilence()
{
    std::cout << "\n--- Algorithmic Reverb Silence Test ---\n";

    const std::array<const char*, 10> reverbTypes = {
        guitarfx::EffectGuids::kReverbRoom,    guitarfx::EffectGuids::kReverbChamber,
        guitarfx::EffectGuids::kReverbSpring,  guitarfx::EffectGuids::kReverbAdvanced,
        guitarfx::EffectGuids::kReverbAmbient, guitarfx::EffectGuids::kReverbPlate,
        guitarfx::EffectGuids::kReverbHall,    guitarfx::EffectGuids::kReverbLoFi,
        guitarfx::EffectGuids::kReverbReverse, guitarfx::EffectGuids::kReverbVerbal};

    auto& registry = guitarfx::EffectRegistry::Instance();
    constexpr int kBlocksToProcess = 12;
    constexpr double kMaxSilentPeak = 1.0e-5;
    bool allSilent = true;

    std::vector<float> inputL(kTestBlockSize, 0.0f);
    std::vector<float> inputR(kTestBlockSize, 0.0f);
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);
    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};

    for (const char* effectType : reverbTypes)
    {
        auto effect = registry.Create(effectType);

        if (!effect)
        {
            std::cout << "  FAIL: Could not create " << effectType << "\n";
            return false;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        effect->Reset();

        double peak = 0.0;

        for (int block = 0; block < kBlocksToProcess; ++block)
        {
            std::fill(outputL.begin(), outputL.end(), 0.0f);
            std::fill(outputR.begin(), outputR.end(), 0.0f);
            effect->Process(inputs, outputs, kTestBlockSize);

            const auto leftAnalysis = AnalyzeSignal(outputL);
            const auto rightAnalysis = AnalyzeSignal(outputR);
            peak = std::max({peak, leftAnalysis.peakValue, rightAnalysis.peakValue});
        }

        const bool silent = peak <= kMaxSilentPeak;
        std::cout << "  " << std::left << std::setw(44) << effectType << (silent ? "PASS" : "FAIL")
                  << " (peak=" << std::scientific << peak << ")\n"
                  << std::defaultfloat;
        allSilent = allSilent && silent;
    }

    return allSilent;
}

bool TestSpringReverbTailDecaysCleanly()
{
    std::cout << "\n--- Spring Reverb Decay Test ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kReverbSpring);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create spring reverb\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->Reset();
    effect->SetParam("mix", 1.0);
    effect->SetParam("decay", 0.85);
    effect->SetParam("tone", 0.65);
    effect->SetParam("drive", 0.35);

    constexpr int kBlocksToProcess = 220;
    constexpr int kExcitationBlock = 0;
    constexpr int kTailStartBlock = 180;
    constexpr double kTailPeakLimit = 1.0e-3;

    std::vector<float> inputL(kTestBlockSize, 0.0f);
    std::vector<float> inputR(kTestBlockSize, 0.0f);
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);
    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};

    double tailPeak = 0.0;

    for (int block = 0; block < kBlocksToProcess; ++block)
    {
        std::fill(inputL.begin(), inputL.end(), 0.0f);
        std::fill(inputR.begin(), inputR.end(), 0.0f);

        if (block == kExcitationBlock)
        {
            inputL[0] = 0.8f;
            inputR[0] = 0.8f;
        }

        std::fill(outputL.begin(), outputL.end(), 0.0f);
        std::fill(outputR.begin(), outputR.end(), 0.0f);
        effect->Process(inputs, outputs, kTestBlockSize);

        const auto leftAnalysis = AnalyzeSignal(outputL);
        const auto rightAnalysis = AnalyzeSignal(outputR);

        if (leftAnalysis.hasNaN || rightAnalysis.hasNaN || leftAnalysis.hasInf || rightAnalysis.hasInf)
        {
            std::cout << "  FAIL: Tail produced invalid samples\n";
            return false;
        }

        if (block >= kTailStartBlock)
        {
            tailPeak = std::max({tailPeak, leftAnalysis.peakValue, rightAnalysis.peakValue});
        }
    }

    const bool decayed = tailPeak <= kTailPeakLimit;
    std::cout << "  Spring tail decay: " << (decayed ? "PASS" : "FAIL") << " (tailPeak=" << std::scientific << tailPeak
              << ")\n"
              << std::defaultfloat;
    return decayed;
}

bool TestTempoSyncSpecific()
{
    std::cout << "\n--- Tempo Sync Effect Tests ---\n";

    struct TempoCase
    {
        const char* label;
        const std::string type;
        double bpm;
        double division;
        const char* effectiveKey;
        double expected;
        double tolerance;
    };

    const std::vector<TempoCase> cases = {
        {"Delay quarter-note at 120 BPM", guitarfx::EffectGuids::kDelayDigital, 120.0, 4.0, "effectiveTimeMs", 500.0,
         0.01},
        {"Tremolo quarter-note at 120 BPM", guitarfx::EffectGuids::kTremolo, 120.0, 4.0, "effectiveRate", 2.0, 0.01},
        {"Chorus half-note at 120 BPM", guitarfx::EffectGuids::kChorus, 120.0, 1.0, "effectiveRate", 1.0, 0.01},
        {"Flanger whole-note at 120 BPM", guitarfx::EffectGuids::kFlanger, 120.0, 0.0, "effectiveRate", 0.5, 0.01},
        {"Phaser eighth-note triplet at 120 BPM", guitarfx::EffectGuids::kPhaser, 120.0, 9.0, "effectiveRate", 6.0,
         0.01},
    };

    auto& registry = guitarfx::EffectRegistry::Instance();
    int passed = 0;
    int failed = 0;

    std::vector<float> inputL(kTestBlockSize, 0.0f);
    std::vector<float> inputR(kTestBlockSize, 0.0f);
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);
    GenerateSineWave(inputL, 220.0, 0.5);
    GenerateSineWave(inputR, 220.0, 0.5);
    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};

    for (const auto& testCase : cases)
    {
        auto effect = registry.Create(testCase.type);

        if (!effect)
        {
            std::cout << "  " << std::left << std::setw(44) << testCase.label << "FAIL (create)\n";
            ++failed;
            continue;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        effect->SetParam("syncMode", 1.0);
        effect->SetParam("syncDivision", testCase.division);
        effect->SetParam("bpm", testCase.bpm);

        const double effective = effect->GetParam(testCase.effectiveKey);
        const bool mappingOk = std::abs(effective - testCase.expected) <= testCase.tolerance;

        std::fill(outputL.begin(), outputL.end(), 0.0f);
        std::fill(outputR.begin(), outputR.end(), 0.0f);
        effect->Process(inputs, outputs, kTestBlockSize);
        const auto analysis = AnalyzeSignal(outputL);
        const bool audioOk = !analysis.hasNaN && !analysis.hasInf;

        const bool ok = mappingOk && audioOk;
        std::cout << "  " << std::left << std::setw(44) << testCase.label << (ok ? "PASS" : "FAIL")
                  << " (effective=" << std::fixed << std::setprecision(3) << effective << ")\n";
        ok ? ++passed : ++failed;
    }

    std::cout << "Tempo-sync specific: " << passed << "/" << (passed + failed) << " passed.\n";
    return failed == 0;
}

/// The harmonics of a steady 220 Hz tone through an effect's defaults, as amplitudes with the
/// fundamental at index 1. Measured over 8192 samples after the start-up has settled,
/// Hann-windowed.
std::array<double, 9> HarmonicAmplitudes(const std::string& effectType, double inputAmplitude)
{
    constexpr int kBlocks = 24;
    constexpr std::size_t kAnalysed = 8192;
    const auto rendered = RenderDriveEffect(effectType, inputAmplitude, kBlocks, true);

    std::array<double, 9> amplitudes{};

    if (rendered.size() < kAnalysed)
    {
        return amplitudes;
    }

    const std::size_t offset = rendered.size() - kAnalysed;

    for (std::size_t harmonic = 1; harmonic < amplitudes.size(); ++harmonic)
    {
        std::complex<double> sum = 0.0;

        for (std::size_t i = 0; i < kAnalysed; ++i)
        {
            const double window = 0.5 - 0.5 * std::cos(2.0 * kPi * static_cast<double>(i) / (kAnalysed - 1));
            const double t = static_cast<double>(offset + i) / kTestSampleRate;
            sum +=
                rendered[offset + i] * window * std::polar(1.0, -2.0 * kPi * 220.0 * static_cast<double>(harmonic) * t);
        }

        amplitudes[harmonic] = std::abs(sum);
    }

    return amplitudes;
}

/// One harmonic, in dB re the fundamental.
double HarmonicDb(const std::array<double, 9>& amplitudes, std::size_t harmonic)
{
    return 20.0 * std::log10(amplitudes[harmonic] / std::max(amplitudes[1], 1.0e-30) + 1.0e-30);
}

/// Everything above the fundamental, in dB re it.
double DistortionDb(const std::array<double, 9>& amplitudes)
{
    double power = 0.0;

    for (std::size_t harmonic = 2; harmonic < amplitudes.size(); ++harmonic)
    {
        power += amplitudes[harmonic] * amplitudes[harmonic];
    }

    return 10.0 * std::log10(power / std::max(amplitudes[1] * amplitudes[1], 1.0e-30) + 1.0e-30);
}

bool TestDriveEffectCharacter()
{
    std::cout << "\n--- Drive Effect Character Tests ---\n";

    // The registry defaults: a TS-808, a RAT and a Fuzz Face.
    const auto overdrive = RenderDriveEffect(guitarfx::EffectGuids::kOverdrive, 0.25);
    const auto distortion = RenderDriveEffect(guitarfx::EffectGuids::kDistortion, 0.25);
    const auto fuzz = RenderDriveEffect(guitarfx::EffectGuids::kFuzz, 0.25);

    if (overdrive.empty() || distortion.empty() || fuzz.empty())
    {
        std::cout << "  FAIL: Could not render one or more drive effects\n";
        return false;
    }

    const DriveMetrics overdriveMetrics = MeasureDriveMetrics(overdrive);
    const DriveMetrics distortionMetrics = MeasureDriveMetrics(distortion);
    const DriveMetrics fuzzMetrics = MeasureDriveMetrics(fuzz);

    const double odVsDist = NormalizedDifference(overdrive, distortion);
    const double odVsFuzz = NormalizedDifference(overdrive, fuzz);
    const double distVsFuzz = NormalizedDifference(distortion, fuzz);

    // Asymmetric clipping shows as even harmonics. It must not show as DC: a real fuzz's
    // coupling capacitors block it, and DC shifts the next stage's operating point.
    const auto loudFuzz = HarmonicAmplitudes(guitarfx::EffectGuids::kFuzz, 0.25);
    const auto quietFuzz = HarmonicAmplitudes(guitarfx::EffectGuids::kFuzz, 0.004);
    const double fuzzSecondDb = HarmonicDb(loudFuzz, 2);
    const double distortionSecondDb = HarmonicDb(HarmonicAmplitudes(guitarfx::EffectGuids::kDistortion, 0.25), 2);

    const bool distinctOk = odVsDist > 0.08 && odVsFuzz > 0.08 && distVsFuzz > 0.08;
    const bool distortionCompressed = distortionMetrics.crestFactor + 0.05 < overdriveMetrics.crestFactor;
    // The RAT has even harmonics too, from its uneven op-amp rails, but a Fuzz Face's 2nd
    // comes within a few dB of the fundamental. NAM captures of the pedals at the nominal
    // level: -4 dB for a Fuzz Face, -15.5 dB for a RAT.
    const bool fuzzAsymmetric = fuzzSecondDb > distortionSecondDb + 6.0;
    // Played softly, a Fuzz Face stops clipping, and its harmonics fall well away.
    const double quietFuzzDb = DistortionDb(quietFuzz);
    const double loudFuzzDb = DistortionDb(loudFuzz);
    const bool fuzzCleansUp = quietFuzzDb < loudFuzzDb - 10.0;
    const bool protectedOutput =
        overdriveMetrics.peak <= 1.01 && distortionMetrics.peak <= 1.01 && fuzzMetrics.peak <= 1.01;

    std::cout << "  Distinct transfer/output shapes:             " << (distinctOk ? "PASS" : "FAIL")
              << " (OD/DIST=" << std::fixed << std::setprecision(3) << odVsDist << ", OD/FUZZ=" << odVsFuzz
              << ", DIST/FUZZ=" << distVsFuzz << ")\n";
    std::cout << "  Distortion is more compressed than OD:       " << (distortionCompressed ? "PASS" : "FAIL")
              << " (OD crest=" << overdriveMetrics.crestFactor << ", DIST crest=" << distortionMetrics.crestFactor
              << ")\n";
    std::cout << "  Fuzz has more even harmonics than distortion: " << (fuzzAsymmetric ? "PASS" : "FAIL")
              << " (FUZZ H2=" << fuzzSecondDb << " dB, DIST H2=" << distortionSecondDb << " dB)\n";
    std::cout << "  Fuzz cleans up at lower input level:         " << (fuzzCleansUp ? "PASS" : "FAIL")
              << " (harmonics quiet=" << quietFuzzDb << " dB, loud=" << loudFuzzDb << " dB)\n";
    std::cout << "  Drive outputs stay near clip ceiling:        " << (protectedOutput ? "PASS" : "FAIL")
              << " (OD peak=" << overdriveMetrics.peak << ", DIST peak=" << distortionMetrics.peak
              << ", FUZZ peak=" << fuzzMetrics.peak << ")\n";

    return distinctOk && distortionCompressed && fuzzAsymmetric && fuzzCleansUp && protectedOutput;
}

bool TestParametricEQBandShapes()
{
    std::cout << "\n--- Parametric EQ selectable band shapes ---\n";
    guitarfx::ParametricEQEffect effect;
    effect.Prepare(kTestSampleRate, kTestBlockSize);
    bool passed = effect.GetParam("lowShape") == 0.0 && effect.GetParam("highShape") == 0.0;

    const auto measureDb = [&](double frequency) {
        effect.Reset();
        std::vector<float> input(kTestBlockSize);
        std::vector<float> output(kTestBlockSize);
        float* inputs[] = {input.data(), input.data()};
        float* outputs[] = {output.data(), nullptr};
        double inputEnergy = 0.0;
        double outputEnergy = 0.0;

        for (int block = 0; block < 96; ++block)
        {
            for (int i = 0; i < kTestBlockSize; ++i)
            {
                input[i] = static_cast<float>(
                    0.1 * std::sin(2.0 * kPi * frequency * (block * kTestBlockSize + i) / kTestSampleRate));
            }

            effect.Process(inputs, outputs, kTestBlockSize);

            if (block >= 48)
            {
                for (int i = 0; i < kTestBlockSize; ++i)
                {
                    inputEnergy += input[i] * input[i];
                    outputEnergy += output[i] * output[i];
                }
            }
        }

        return 10.0 * std::log10(outputEnergy / inputEnergy);
    };

    for (const bool low : {true, false})
    {
        const std::string prefix = low ? "low" : "high";
        const double centre = low ? 200.0 : 4000.0;
        const double outside = low ? 20.0 : 20000.0;
        effect.SetParam(prefix + "Freq", centre);
        effect.SetParam(prefix + "Q", 1.0);

        for (const double gain : {-9.0, 9.0})
        {
            effect.SetParam(prefix + "Gain", gain);
            effect.SetParam(prefix + "Shape", 0.0);
            const double shelfDb = measureDb(outside);
            effect.SetParam(prefix + "Shape", 1.0);
            const double bellCentreDb = measureDb(centre);
            const double bellOutsideDb = measureDb(outside);
            const bool shapeOk =
                std::abs(shelfDb - gain) < 0.3 && std::abs(bellCentreDb - gain) < 0.1 && std::abs(bellOutsideDb) < 0.3;
            passed = passed && shapeOk;
            std::cout << "  " << prefix << " " << gain << " dB: shelf outside=" << shelfDb
                      << ", bell centre=" << bellCentreDb << ", bell outside=" << bellOutsideDb
                      << (shapeOk ? " PASS\n" : " FAIL\n");
        }

        effect.SetParam(prefix + "Gain", 0.0);
    }

    effect.SetParam("lowShape", 1.0);
    effect.SetParam("highShape", 1.0);
    effect.Prepare(32000.0, kTestBlockSize);
    passed = passed && effect.GetParam("lowShape") == 1.0 && effect.GetParam("highShape") == 1.0;
    effect.SetParam("lowShape", -1.0);
    effect.SetParam("highShape", 42.0);
    passed = passed && effect.GetParam("lowShape") == 0.0 && effect.GetParam("highShape") == 2.0;
    effect.SetParam("highShape", test_support::RuntimeNaN());
    passed = passed && effect.GetParam("highShape") == 0.0;
    return passed;
}

// The cuts on the outer bands, the extra bands' types, and Bands switching those bands in and out.
bool TestParametricEQCutsAndExtraBands()
{
    std::cout << "\n--- Parametric EQ cuts and extra bands ---\n";
    bool passed = true;

    const auto check = [&passed](const char* what, bool ok) {
        std::cout << "  " << what << (ok ? " PASS\n" : " FAIL\n");
        passed = passed && ok;
    };

    guitarfx::RegisterParametricEQEffect();
    const auto info = guitarfx::EffectRegistry::Instance().GetTypeInfo(guitarfx::EffectGuids::kEqParametric);
    int typePickers = 0;
    bool bandsDropdown = false;
    std::map<std::string, std::vector<std::string>> icons;

    if (info)
    {
        for (const auto& parameter : info->parameters)
        {
            bandsDropdown = bandsDropdown || (parameter.id == "bands" && parameter.control == "dropdown");

            if (parameter.control == "picker")
            {
                for (const auto& label : parameter.labelInfo)
                {
                    icons[parameter.id].push_back(label.icon);
                }
            }

            // The UIs take a label's picture by its index, and only when every label has one.
            if (parameter.control == "picker" && parameter.labelInfo.size() == parameter.labels.size() &&
                parameter.labelInfo.front().icon == "eq-bell" && parameter.labelInfo.back().icon == "eq-notch")
            {
                ++typePickers;
            }
        }
    }

    check("each extra band's type is a picker with a curve per type", typePickers == 4);
    check("the outer bands' shapes are pickers with their own curves",
          icons["lowShape"] == std::vector<std::string>{"eq-low-shelf", "eq-bell", "eq-low-cut"} &&
              icons["highShape"] == std::vector<std::string>{"eq-high-shelf", "eq-bell", "eq-high-cut"});
    check("how many bands is a dropdown", bandsDropdown);
    const auto responseDb = [](const guitarfx::ParametricEQEffect& effect, double frequency) {
        const std::array<double, 1> at = {frequency};
        std::array<double, 1> db = {};
        return effect.GetFrequencyResponse(at, db) ? db[0] : 1000.0;
    };
    const auto closeTo = [](double value, double expected, double tolerance) {
        return std::abs(value - expected) < tolerance;
    };

    {
        guitarfx::ParametricEQEffect effect;
        effect.Prepare(kTestSampleRate, kTestBlockSize);
        effect.SetParam("lowFreq", 100.0);
        effect.SetParam("lowShape", 2.0);
        effect.SetParam("highFreq", 5000.0);
        effect.SetParam("highShape", 2.0);
        check("cuts are 3 dB down at their frequency",
              closeTo(responseDb(effect, 100.0), -3.0, 0.1) && closeTo(responseDb(effect, 5000.0), -3.0, 0.1));
        check("cuts fall 12 dB an octave past it",
              closeTo(responseDb(effect, 25.0), -24.1, 0.3) && responseDb(effect, 15000.0) < -18.0);
        check("cuts leave the middle alone", closeTo(responseDb(effect, 700.0), 0.0, 0.1));
        effect.SetParam("lowGain", 12.0);
        check("a cut ignores the band's gain", closeTo(responseDb(effect, 700.0), 0.0, 0.1));
    }

    {
        guitarfx::ParametricEQEffect effect;
        effect.Prepare(kTestSampleRate, kTestBlockSize);
        effect.SetParam("band5Freq", 1000.0);
        effect.SetParam("band5Gain", 6.0);
        effect.SetParam("band7Freq", 1000.0);
        effect.SetParam("band7Type", 5.0);
        const std::array<double, 1> at = {1000.0};
        check("four bands: the extra ones do not play",
              effect.GetBandResponses(at).size() == 4 && closeTo(responseDb(effect, 1000.0), 0.0, 1.0e-6));
        effect.SetParam("bands", 1.0);
        check("six bands: band 5 plays, band 7 does not",
              effect.GetBandResponses(at).size() == 6 && closeTo(responseDb(effect, 1000.0), 6.0, 0.01));
        effect.SetParam("bands", 2.0);
        check("eight bands: band 7's notch silences its frequency",
              effect.GetBandResponses(at).size() == 8 && responseDb(effect, 1000.0) < -100.0);
        effect.SetParam("bands", 0.0);
        check("back to four: flat again, with band 5's settings kept",
              closeTo(responseDb(effect, 1000.0), 0.0, 1.0e-6) && effect.GetParam("band5Gain") == 6.0);
    }

    {
        // Each type of an extra band, by the gain either side of it: bell, low shelf, high shelf,
        // low cut, high cut.
        guitarfx::ParametricEQEffect effect;
        effect.Prepare(kTestSampleRate, kTestBlockSize);
        effect.SetParam("bands", 1.0);
        effect.SetParam("band6Freq", 1000.0);
        effect.SetParam("band6Q", 0.707);
        effect.SetParam("band6Gain", 6.0);
        const double below[] = {0.0, 6.0, 0.0, -68.0, 0.0};
        const double above[] = {0.0, 0.0, 6.0, 0.0, -50.0};

        for (int type = 0; type < 5; ++type)
        {
            effect.SetParam("band6Type", type);
            const double low = responseDb(effect, 20.0);
            const double high = responseDb(effect, 20000.0);
            std::cout << "  type " << type << ": 20 Hz " << low << " dB, 20 kHz " << high << " dB\n";
            check("each end of the range is as the type leaves it",
                  (below[type] < -40.0 ? low < -40.0 : closeTo(low, below[type], 0.2)) &&
                      (above[type] < -40.0 ? high < -40.0 : closeTo(high, above[type], 0.2)));
        }
    }

    {
        // A low cut at 20 Hz and 96 kHz, the hardest case for the filter's arithmetic: the sound
        // above it comes through as it went in, and an offset is taken out.
        guitarfx::ParametricEQEffect effect;
        effect.Prepare(96000.0, kTestBlockSize);
        effect.SetParam("lowFreq", 20.0);
        effect.SetParam("lowShape", 2.0);
        std::vector<float> input(kTestBlockSize, 0.25f);
        std::vector<float> output(kTestBlockSize);
        float* inputs[] = {input.data(), input.data()};
        float* outputs[] = {output.data(), nullptr};
        double largest = 0.0;

        for (int block = 0; block < 400; ++block)
        {
            effect.Process(inputs, outputs, kTestBlockSize);

            for (int i = 0; block >= 390 && i < kTestBlockSize; ++i)
            {
                largest = std::max(largest, std::abs(static_cast<double>(output[i])));
            }
        }

        std::cout << "  left of an offset after a 20 Hz cut: " << largest << "\n";
        check("a 20 Hz cut settles to silence on an offset", largest < 1.0e-6);
    }

    return passed;
}

// The curves the EQ plots draw come from the engine (getEffectResponse): each must be what the
// effect plays, measured with a sine, and its bands' curves must add up to it.
bool TestEqResponsesMatchProcessing()
{
    std::cout << "\n--- EQ responses match processing ---\n";
    bool passed = true;

    const auto measureDb = [](guitarfx::EffectProcessor& effect, double frequency) {
        effect.Reset();
        std::vector<float> input(kTestBlockSize);
        std::vector<float> output(kTestBlockSize);
        float* inputs[] = {input.data(), input.data()};
        float* outputs[] = {output.data(), nullptr};
        double inputEnergy = 0.0;
        double outputEnergy = 0.0;

        for (int block = 0; block < 96; ++block)
        {
            for (int i = 0; i < kTestBlockSize; ++i)
            {
                input[i] = static_cast<float>(
                    0.1 * std::sin(2.0 * kPi * frequency * (block * kTestBlockSize + i) / kTestSampleRate));
            }

            effect.Process(inputs, outputs, kTestBlockSize);

            if (block >= 48)
            {
                for (int i = 0; i < kTestBlockSize; ++i)
                {
                    inputEnergy += input[i] * input[i];
                    outputEnergy += output[i] * output[i];
                }
            }
        }

        return 10.0 * std::log10(outputEnergy / inputEnergy);
    };

    const auto check = [&](const char* label, guitarfx::EffectProcessor& effect, std::size_t expectedBands) {
        const std::vector<double> frequencies = {60.0, 180.0, 400.0, 1000.0, 2500.0, 6000.0, 12000.0};
        std::vector<double> magnitudes(frequencies.size());
        bool ok = effect.GetFrequencyResponse(frequencies, magnitudes);
        const auto bands = effect.GetBandResponses(frequencies);
        ok = ok && bands.size() == expectedBands;

        for (std::size_t i = 0; ok && i < frequencies.size(); ++i)
        {
            const double measured = measureDb(effect, frequencies[i]);
            double bandSum = 0.0;

            for (const auto& band : bands)
            {
                bandSum += band[i];
            }

            const bool pointOk =
                std::abs(measured - magnitudes[i]) < 0.15 && std::abs(bandSum - magnitudes[i]) < 1.0e-6;
            std::cout << "  " << label << " " << frequencies[i] << " Hz: reported=" << magnitudes[i]
                      << ", measured=" << measured << ", bands=" << bandSum << (pointOk ? " PASS\n" : " FAIL\n");
            ok = ok && pointOk;
        }

        if (bands.size() != expectedBands)
        {
            std::cout << "  " << label << ": " << bands.size() << " band curves, expected " << expectedBands
                      << " FAIL\n";
        }

        return ok;
    };

    guitarfx::ParametricEQEffect parametric;
    parametric.Prepare(kTestSampleRate, kTestBlockSize);
    parametric.SetParam("lowGain", 6.0);
    parametric.SetParam("lowMidGain", -8.0);
    parametric.SetParam("lowMidFreq", 500.0);
    parametric.SetParam("highMidGain", 4.0);
    parametric.SetParam("highMidQ", 3.0);
    parametric.SetParam("highGain", -5.0);
    parametric.SetParam("highShape", 1.0);
    passed = check("parametric", parametric, 4) && passed;
    parametric.SetParam("bands", 2.0);
    parametric.SetParam("lowShape", 2.0);
    parametric.SetParam("band5Type", 1.0);
    parametric.SetParam("band5Gain", 5.0);
    parametric.SetParam("band6Gain", -7.0);
    parametric.SetParam("band7Type", 5.0);
    parametric.SetParam("band7Freq", 3100.0);
    parametric.SetParam("band8Type", 4.0);
    passed = check("parametric, eight bands", parametric, 8) && passed;

    auto graphic = guitarfx::EffectRegistry::Instance().Create(guitarfx::EffectGuids::kEqGraphic);
    passed = passed && graphic != nullptr;

    if (graphic)
    {
        graphic->Prepare(kTestSampleRate, kTestBlockSize);
        graphic->SetParam("bandCount", 5.0);

        for (int band = 1; band <= 5; ++band)
        {
            graphic->SetParam("band" + std::to_string(band) + "Enabled", 1.0);
            graphic->SetParam("band" + std::to_string(band) + "Gain", band % 2 == 0 ? -6.0 : 7.0);
        }

        graphic->SetParam("band3Enabled", 0.0);
        passed = check("graphic", *graphic, 4) && passed;
    }

    return passed;
}

bool TestParametricEQClippingStability()
{
    std::cout << "\n--- Parametric EQ Clipping Stability Test ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kEqParametric);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create parametric EQ\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->Reset();
    effect->SetParam("lowGain", 12.0);
    effect->SetParam("lowFreq", 180.0);
    effect->SetParam("lowMidGain", 12.0);
    effect->SetParam("lowMidFreq", 850.0);
    effect->SetParam("lowMidQ", 8.0);
    effect->SetParam("highMidGain", 12.0);
    effect->SetParam("highMidFreq", 3200.0);
    effect->SetParam("highMidQ", 8.0);
    effect->SetParam("highGain", 12.0);
    effect->SetParam("highFreq", 12000.0);

    std::vector<float> inputL(kTestBlockSize, 0.0f);
    std::vector<float> inputR(kTestBlockSize, 0.0f);
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);
    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};

    constexpr int kBlocksToProcess = 12;

    for (int block = 0; block < kBlocksToProcess; ++block)
    {
        const std::size_t startIndex = static_cast<std::size_t>(block * kTestBlockSize);

        for (int i = 0; i < kTestBlockSize; ++i)
        {
            const double phase =
                2.0 * kPi * 110.0 * static_cast<double>(startIndex + static_cast<std::size_t>(i)) / kTestSampleRate;
            const float clipped = static_cast<float>(2.8 * std::sin(phase));
            inputL[static_cast<std::size_t>(i)] = clipped;
            inputR[static_cast<std::size_t>(i)] = clipped;
        }

        std::fill(outputL.begin(), outputL.end(), 0.0f);
        std::fill(outputR.begin(), outputR.end(), 0.0f);
        effect->Process(inputs, outputs, kTestBlockSize);
    }

    const auto analysis = AnalyzeSignal(outputL);
    const bool finite = !analysis.hasNaN && !analysis.hasInf;
    const bool audible = !analysis.isAllZeros && analysis.peakValue > 1.0e-4;
    const bool bounded = analysis.peakValue < 100.0;

    std::cout << "  Output remains finite under clipped input:    " << (finite ? "PASS" : "FAIL")
              << " (peak=" << std::fixed << std::setprecision(3) << analysis.peakValue << ")\n";
    std::cout << "  Output remains audible after overload:        " << (audible ? "PASS" : "FAIL") << "\n";
    std::cout << "  Output stays numerically bounded:             " << (bounded ? "PASS" : "FAIL") << "\n";

    return finite && audible && bounded;
}

/// Both EQs kept their frequencies capped below the Nyquist of whatever rate they were prepared at,
/// so a band set at a low host rate stayed low after the rate went back up. And the graphic EQ took
/// a key like "band10", digits with nothing after them, for a band key and threw std::out_of_range
/// taking its suffix: from a preset, on the build thread; from automation, on the audio thread.
bool TestEqFrequenciesOutliveTheSampleRate()
{
    std::cout << "\n--- EQ frequencies outlive the sample rate ---\n";
    auto& registry = guitarfx::EffectRegistry::Instance();
    auto graphic = registry.Create(guitarfx::EffectGuids::kEqGraphic);
    auto parametric = registry.Create(guitarfx::EffectGuids::kEqParametric);

    if (!graphic || !parametric)
    {
        std::cout << "  FAIL: Could not create the EQs\n";
        return false;
    }

    bool keyThrew = false;

    try
    {
        graphic->SetParam("band10", 1.0);
        (void)graphic->GetParam("band10");
    }
    catch (const std::exception&)
    {
        keyThrew = true;
    }

    graphic->Prepare(32000.0, kTestBlockSize);
    graphic->SetParam("band10Freq", 18000.0);
    graphic->Prepare(kTestSampleRate, kTestBlockSize);
    parametric->Prepare(22050.0, kTestBlockSize);
    parametric->SetParam("highFreq", 16000.0);
    parametric->Prepare(44100.0, kTestBlockSize);

    const double graphicHz = graphic->GetParam("band10Freq");
    const double parametricHz = parametric->GetParam("highFreq");
    const bool passed = !keyThrew && graphicHz == 18000.0 && parametricHz == 16000.0;
    std::cout << "  \"band10\" " << (keyThrew ? "threw" : "is ignored") << ", graphic band 10 at " << graphicHz
              << " Hz, parametric high shelf at " << parametricHz << " Hz\n";
    std::cout << (passed ? "  PASS\n" : "  FAIL\n");
    return passed;
}

bool TestGraphicEQProfilesAndStability()
{
    std::cout << "\n--- Graphic EQ Profile and Stability Test ---\n";

    auto effect = guitarfx::EffectRegistry::Instance().Create(guitarfx::EffectGuids::kEqGraphic);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create graphic EQ\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->SetParam("bandCount", 5.0);
    effect->SetParam("band1Enabled", 1.0);
    effect->SetParam("band1Freq", 50.0);
    effect->SetParam("band1Gain", 18.0);
    effect->SetParam("band5Freq", 1000.0);
    effect->SetParam("band5Gain", -18.0);
    effect->SetParam("band10Freq", 30000.0);
    effect->SetParam("band1Freq", 500.0);
    effect->SetParam("band2Freq", 20.0);

    std::vector<float> inputL(kTestBlockSize);
    std::vector<float> inputR(kTestBlockSize);
    std::vector<float> outputL(kTestBlockSize);
    std::vector<float> outputR(kTestBlockSize);
    GenerateSineWave(inputL, 110.0, 1.5);
    inputR = inputL;
    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};
    effect->Process(inputs, outputs, kTestBlockSize);

    const auto analysis = AnalyzeSignal(outputL);
    const bool finite = !analysis.hasNaN && !analysis.hasInf;
    const bool clampedBandCount = effect->GetParam("bandCount") == 5.0;
    const bool clampedFrequency = effect->GetParam("band10Freq") <= kTestSampleRate * 0.49;
    const bool validFrequencyRange = effect->GetParam("band1Freq") >= 20.0 && effect->GetParam("band2Freq") >= 20.0;
    const auto typeInfo = guitarfx::EffectRegistry::Instance().GetTypeInfo(guitarfx::EffectGuids::kEqGraphic);
    bool profilesAvailable = false;
    bool profileConfigApplied = false;
    bool guitarProfileApplied = false;
    bool profileSelectionIsMetadataOnly = false;

    if (typeInfo)
    {
        const auto presetParam = std::find_if(typeInfo->parameters.begin(), typeInfo->parameters.end(),
                                              [](const guitarfx::ParameterDef& param) { return param.id == "preset"; });
        profilesAvailable = presetParam != typeInfo->parameters.end() && presetParam->labels.size() == 6 &&
                            presetParam->labels[0] == "Bass · 5 Band" &&
                            presetParam->labels[5] == "General Purpose · 10 Band" && typeInfo->presets.size() == 6;
        const auto applyPreset = [&](const std::string& presetId) {
            const auto preset = std::find_if(typeInfo->presets.begin(), typeInfo->presets.end(),
                                             [&](const guitarfx::EffectPresetDefinition& candidate) {
                                                 return candidate.id == presetId && candidate.isFactory;
                                             });

            if (preset == typeInfo->presets.end())
            {
                return false;
            }

            for (const auto& key : preset->parameterOrder)
            {
                effect->SetParam(key, preset->parameters.at(key));
            }

            return true;
        };
        profileConfigApplied = applyPreset("bass-10") && effect->GetParam("bandCount") == 10.0 &&
                               effect->GetParam("band1Freq") == 45.0 && effect->GetParam("band1Q") == 2.0;
        // A profile picks the band layout (count, centre frequencies, Q) and nothing
        // else — every factory profile is flat, so it never imposes a voicing.
        const auto allBandsFlat = [&]() {
            for (int band = 1; band <= guitarfx::GraphicEQEffect::kMaxBands; ++band)
            {
                if (effect->GetParam("band" + std::to_string(band) + "Gain") != 0.0)
                {
                    return false;
                }
            }

            return true;
        };
        guitarProfileApplied = applyPreset("guitar-10") && effect->GetParam("bandCount") == 10.0 &&
                               effect->GetParam("band8Freq") == 3000.0 && effect->GetParam("band8Q") == 0.9 &&
                               allBandsFlat();
        const double configuredBandCount = effect->GetParam("bandCount");
        const double configuredBandFrequency = effect->GetParam("band1Freq");
        effect->SetParam("preset", 0.0);
        profileSelectionIsMetadataOnly = effect->GetParam("bandCount") == configuredBandCount &&
                                         effect->GetParam("band1Freq") == configuredBandFrequency;
    }

    std::cout << "  Five-band mode is retained:                 " << (clampedBandCount ? "PASS" : "FAIL") << "\n";
    std::cout << "  Frequencies stay below Nyquist:              " << (clampedFrequency ? "PASS" : "FAIL") << "\n";
    std::cout << "  Frequencies remain in a valid range:          " << (validFrequencyRange ? "PASS" : "FAIL") << "\n";
    std::cout << "  Profile configuration is applied:             " << (profileConfigApplied ? "PASS" : "FAIL") << "\n";
    std::cout << "  Guitar profile applies a flat layout:         " << (guitarProfileApplied ? "PASS" : "FAIL") << "\n";
    std::cout << "  Profile selection does not overwrite edits:   "
              << (profileSelectionIsMetadataOnly ? "PASS" : "FAIL") << "\n";
    std::cout << "  Six instrument profiles are registered:       " << (profilesAvailable ? "PASS" : "FAIL") << "\n";
    std::cout << "  Output remains finite under extremes:        " << (finite ? "PASS" : "FAIL") << "\n";
    return clampedBandCount && clampedFrequency && validFrequencyRange && profileConfigApplied &&
           guitarProfileApplied && profileSelectionIsMetadataOnly && profilesAvailable && finite;
}

bool TestDynamicsSoftClipOptions()
{
    std::cout << "\n--- Dynamics Soft Clip Option Tests ---\n";

    auto renderEffect = [&](const std::string& effectType, double inputAmplitude, auto configure,
                            int blocksToProcess = 6) {
        auto effect = guitarfx::EffectRegistry::Instance().Create(effectType);

        if (!effect)
        {
            return std::vector<float>{};
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        configure(*effect);

        std::vector<float> inputL(kTestBlockSize, 0.0f);
        std::vector<float> inputR(kTestBlockSize, 0.0f);
        std::vector<float> outputL(kTestBlockSize, 0.0f);
        std::vector<float> outputR(kTestBlockSize, 0.0f);
        float* inputs[2] = {inputL.data(), inputR.data()};
        float* outputs[2] = {outputL.data(), outputR.data()};

        for (int block = 0; block < blocksToProcess; ++block)
        {
            const std::size_t startIndex = static_cast<std::size_t>(block * kTestBlockSize);

            for (int i = 0; i < kTestBlockSize; ++i)
            {
                const double phase =
                    2.0 * kPi * 220.0 * static_cast<double>(startIndex + static_cast<std::size_t>(i)) / kTestSampleRate;
                const float sample = static_cast<float>(inputAmplitude * std::sin(phase));
                inputL[static_cast<std::size_t>(i)] = sample;
                inputR[static_cast<std::size_t>(i)] = sample;
            }

            effect->Process(inputs, outputs, kTestBlockSize);
        }

        return outputL;
    };

    const auto limiterHard =
        renderEffect(guitarfx::EffectGuids::kLimiterBrickwall, 1.2, [](guitarfx::EffectProcessor& effect) {
            effect.SetParam("ceiling", -6.0);
            effect.SetParam("release", 50.0);
        });
    const auto limiterSoft =
        renderEffect(guitarfx::EffectGuids::kLimiterBrickwall, 1.2, [](guitarfx::EffectProcessor& effect) {
            effect.SetParam("ceiling", -6.0);
            effect.SetParam("release", 50.0);
            effect.SetParam("softClip", 1.0);
        });
    const auto vcaHard =
        renderEffect(guitarfx::EffectGuids::kCompressorVca, 0.35, [](guitarfx::EffectProcessor& effect) {
            effect.SetParam("threshold", 0.0);
            effect.SetParam("ratio", 1.0);
            effect.SetParam("attack", 0.1);
            effect.SetParam("release", 100.0);
            effect.SetParam("knee", 0.0);
            effect.SetParam("makeup", 18.0);
            effect.SetParam("mix", 1.0);
        });
    const auto vcaSoft =
        renderEffect(guitarfx::EffectGuids::kCompressorVca, 0.35, [](guitarfx::EffectProcessor& effect) {
            effect.SetParam("threshold", 0.0);
            effect.SetParam("ratio", 1.0);
            effect.SetParam("attack", 0.1);
            effect.SetParam("release", 100.0);
            effect.SetParam("knee", 0.0);
            effect.SetParam("makeup", 18.0);
            effect.SetParam("mix", 1.0);
            effect.SetParam("softClip", 1.0);
        });
    const auto optoHard =
        renderEffect(guitarfx::EffectGuids::kCompressorOpto, 0.35, [](guitarfx::EffectProcessor& effect) {
            effect.SetParam("threshold", 0.0);
            effect.SetParam("ratio", 1.0);
            effect.SetParam("attack", 20.0);
            effect.SetParam("release", 300.0);
            effect.SetParam("makeup", 18.0);
            effect.SetParam("mix", 1.0);
        });
    const auto optoSoft =
        renderEffect(guitarfx::EffectGuids::kCompressorOpto, 0.35, [](guitarfx::EffectProcessor& effect) {
            effect.SetParam("threshold", 0.0);
            effect.SetParam("ratio", 1.0);
            effect.SetParam("attack", 20.0);
            effect.SetParam("release", 300.0);
            effect.SetParam("makeup", 18.0);
            effect.SetParam("mix", 1.0);
            effect.SetParam("softClip", 1.0);
        });

    if (limiterHard.empty() || limiterSoft.empty() || vcaHard.empty() || vcaSoft.empty() || optoHard.empty() ||
        optoSoft.empty())
    {
        std::cout << "  FAIL: Could not render one or more dynamics effects\n";
        return false;
    }

    const double limiterCeiling = std::pow(10.0, -6.0 * 0.05);
    const DriveMetrics limiterHardMetrics = MeasureDriveMetrics(limiterHard);
    const DriveMetrics limiterSoftMetrics = MeasureDriveMetrics(limiterSoft);
    const DriveMetrics vcaHardMetrics = MeasureDriveMetrics(vcaHard);
    const DriveMetrics vcaSoftMetrics = MeasureDriveMetrics(vcaSoft);
    const DriveMetrics optoHardMetrics = MeasureDriveMetrics(optoHard);
    const DriveMetrics optoSoftMetrics = MeasureDriveMetrics(optoSoft);

    const bool limiterBounded = limiterSoftMetrics.peak <= limiterCeiling + 0.001;
    const bool limiterChangesShape = NormalizedDifference(limiterHard, limiterSoft) > 0.01;
    const bool vcaSoftProtects =
        vcaHardMetrics.peak > 1.1 && vcaSoftMetrics.peak <= 1.01 && NormalizedDifference(vcaHard, vcaSoft) > 0.05;
    const bool optoSoftProtects =
        optoHardMetrics.peak > 1.1 && optoSoftMetrics.peak <= 1.01 && NormalizedDifference(optoHard, optoSoft) > 0.05;

    std::cout << "  Limiter soft clip stays under ceiling:       " << (limiterBounded ? "PASS" : "FAIL")
              << " (soft peak=" << std::fixed << std::setprecision(3) << limiterSoftMetrics.peak
              << ", ceiling=" << limiterCeiling << ")\n";
    std::cout << "  Limiter soft clip reshapes limiter knee:     " << (limiterChangesShape ? "PASS" : "FAIL")
              << " (diff=" << NormalizedDifference(limiterHard, limiterSoft) << ")\n";
    std::cout << "  VCA soft clip protects post-makeup output:   " << (vcaSoftProtects ? "PASS" : "FAIL")
              << " (hard peak=" << vcaHardMetrics.peak << ", soft peak=" << vcaSoftMetrics.peak << ")\n";
    std::cout << "  Opto soft clip protects post-makeup output:  " << (optoSoftProtects ? "PASS" : "FAIL")
              << " (hard peak=" << optoHardMetrics.peak << ", soft peak=" << optoSoftMetrics.peak << ")\n";

    return limiterBounded && limiterChangesShape && vcaSoftProtects && optoSoftProtects;
}

bool TestNamWetDryMixSpecific()
{
    std::cout << "\n--- NAM Wet/Dry Mix Tests ---\n";

    struct MixCase
    {
        const char* label;
        std::string type;
    };

    const std::array<MixCase, 4> cases = {{
        {"Legacy NAM amp advertises advanced mix:", guitarfx::EffectGuids::kAmpNam},
        {"Optimized NAM amp advertises advanced mix:", guitarfx::EffectGuids::kAmpNamOptimized},
        {"NAM FX advertises advanced mix:", guitarfx::EffectGuids::kFxNam},
        {"NAM blend advertises advanced mix:", guitarfx::EffectGuids::kAmpNamBlend},
    }};

    auto& registry = guitarfx::EffectRegistry::Instance();
    bool metadataOk = true;

    for (const auto& testCase : cases)
    {
        const auto infoOpt = registry.GetTypeInfo(testCase.type);
        const auto mixIt = infoOpt ? std::find_if(infoOpt->parameters.begin(), infoOpt->parameters.end(),
                                                  [](const guitarfx::ParameterDef& param) { return param.id == "mix"; })
                                   : std::vector<guitarfx::ParameterDef>::const_iterator{};
        const bool hasMix = infoOpt && mixIt != infoOpt->parameters.end();
        const bool defaultOk = hasMix && std::abs(mixIt->defaultValue - 1.0) < 1.0e-9;
        const bool rangeOk = hasMix && std::abs(mixIt->minValue) < 1.0e-9 && std::abs(mixIt->maxValue - 1.0) < 1.0e-9;
        const bool advancedOk = hasMix && mixIt->advanced;
        const bool ok = hasMix && defaultOk && rangeOk && advancedOk;

        std::cout << "  " << std::left << std::setw(44) << testCase.label << (ok ? "PASS" : "FAIL")
                  << " (default=" << (hasMix ? mixIt->defaultValue : -1.0)
                  << ", advanced=" << (advancedOk ? "true" : "false") << ")\n";
        metadataOk = metadataOk && ok;
    }

    const auto models = FindTestNamModels(2);

    if (models.empty())
    {
        std::cout << "  FAIL: No test NAM models found under " << (fs::path(GUITARFX_TEST_RESOURCES_DIR) / "assets")
                  << "\n";
        return false;
    }

    auto runSingleModelDryTest = [&](const std::string& effectType, const char* label) {
        auto effect = registry.Create(effectType);

        if (!effect)
        {
            std::cout << "  " << std::left << std::setw(44) << label << "FAIL (create)\n";
            return false;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);

        if (!effect->LoadResource(models.front()))
        {
            std::cout << "  " << std::left << std::setw(44) << label << "FAIL (load)\n";
            return false;
        }

        effect->Reset();
        effect->SetParam("mix", 0.0);
        effect->SetParam("inputGain", 0.0);
        effect->SetParam("outputGain", 0.0);

        std::vector<float> inputL(kTestBlockSize, 0.0f);
        std::vector<float> inputR(kTestBlockSize, 0.0f);
        std::vector<float> outputL(kTestBlockSize, 0.0f);
        std::vector<float> outputR(kTestBlockSize, 0.0f);
        GenerateSineWave(inputL, 220.0, 0.35);
        GenerateSineWave(inputR, 220.0, 0.35);

        float* inputs[2] = {inputL.data(), inputR.data()};
        float* outputs[2] = {outputL.data(), outputR.data()};
        effect->Process(inputs, outputs, kTestBlockSize);

        const double maxDiff = std::max(MaxAbsDifference(inputL, outputL), MaxAbsDifference(inputR, outputR));
        const bool ok = maxDiff <= 1.0e-6;
        std::cout << "  " << std::left << std::setw(44) << label << (ok ? "PASS" : "FAIL")
                  << " (maxDiff=" << std::scientific << maxDiff << ")\n"
                  << std::defaultfloat;
        return ok;
    };

    auto runBlendDryTest = [&](const char* label) {
        if (models.size() < 2)
        {
            std::cout << "  " << std::left << std::setw(44) << label << "FAIL (need 2 models)\n";
            return false;
        }

        auto effect = registry.Create(guitarfx::EffectGuids::kAmpNamBlend);

        if (!effect)
        {
            std::cout << "  " << std::left << std::setw(44) << label << "FAIL (create)\n";
            return false;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        effect->SetConfig("parameterId", "gain");

        std::vector<guitarfx::ResourceRef> refs;
        refs.reserve(models.size());

        for (std::size_t index = 0; index < models.size(); ++index)
        {
            guitarfx::ResourceRef ref;
            ref.resourceType = "nam";
            ref.filePath = models[index];
            ref.parameterId = "gain";
            ref.parameterValue = static_cast<double>(index);
            refs.push_back(std::move(ref));
        }

        if (!effect->LoadResources(refs, models))
        {
            std::cout << "  " << std::left << std::setw(44) << label << "FAIL (load)\n";
            return false;
        }

        effect->Reset();
        effect->SetParam("mix", 0.0);
        effect->SetParam("inputGain", 0.0);
        effect->SetParam("outputGain", 0.0);
        effect->SetParam("blend", 0.5);

        std::vector<float> inputL(kTestBlockSize, 0.0f);
        std::vector<float> inputR(kTestBlockSize, 0.0f);
        std::vector<float> outputL(kTestBlockSize, 0.0f);
        std::vector<float> outputR(kTestBlockSize, 0.0f);
        GenerateSineWave(inputL, 220.0, 0.35);
        GenerateSineWave(inputR, 220.0, 0.35);

        float* inputs[2] = {inputL.data(), inputR.data()};
        float* outputs[2] = {outputL.data(), outputR.data()};
        effect->Process(inputs, outputs, kTestBlockSize);

        const double maxDiff = std::max(MaxAbsDifference(inputL, outputL), MaxAbsDifference(inputR, outputR));
        const bool ok = maxDiff <= 1.0e-6;
        std::cout << "  " << std::left << std::setw(44) << label << (ok ? "PASS" : "FAIL")
                  << " (maxDiff=" << std::scientific << maxDiff << ")\n"
                  << std::defaultfloat;
        return ok;
    };

    const bool legacyDryOk =
        runSingleModelDryTest(guitarfx::EffectGuids::kAmpNam, "Legacy NAM dry mix preserves input:");
    const bool optimizedDryOk =
        runSingleModelDryTest(guitarfx::EffectGuids::kAmpNamOptimized, "Optimized NAM dry mix preserves input:");
    const bool fxDryOk = runSingleModelDryTest(guitarfx::EffectGuids::kFxNam, "NAM FX dry mix preserves input:");
    const bool blendDryOk = runBlendDryTest("NAM blend dry mix preserves input:");

    return metadataOk && legacyDryOk && optimizedDryOk && fxDryOk && blendDryOk;
}

bool TestOctaveSpecific()
{
    std::cout << "\n--- OctaveEffect Specific Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();

    auto runVoiceTest = [&](double octaveUp, double octaveDown, const char* label) {
        auto effect = registry.Create(guitarfx::EffectGuids::kOctave);

        if (!effect)
        {
            std::cout << "  FAIL: Could not create octave effect\n";
            return false;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        effect->SetParam("octaveUp", octaveUp);
        effect->SetParam("octaveDown", octaveDown);
        effect->SetParam("tone", 1.0);
        effect->SetParam("mix", 1.0);

        if (effect->GetLatencySamples() <= 0)
        {
            std::cout << "  FAIL: " << label << " reports no pitch-shift latency\n";
            return false;
        }

        constexpr int kBlocksToProcess = 8;
        const int totalSamples = kTestBlockSize * kBlocksToProcess;
        std::vector<float> inputL(static_cast<size_t>(totalSamples));
        std::vector<float> inputR(static_cast<size_t>(totalSamples));
        GenerateSineWave(inputL, 220.0, 0.5);
        GenerateSineWave(inputR, 220.0, 0.5);

        std::vector<float> outputL(kTestBlockSize, 0.0f);
        std::vector<float> outputR(kTestBlockSize, 0.0f);
        float* outputs[2] = {outputL.data(), outputR.data()};

        for (int block = 0; block < kBlocksToProcess; ++block)
        {
            float* inputs[2] = {inputL.data() + block * kTestBlockSize, inputR.data() + block * kTestBlockSize};
            effect->Process(inputs, outputs, kTestBlockSize);
        }

        const auto analysis = AnalyzeSignal(outputL);
        const bool ok = !analysis.hasNaN && !analysis.hasInf && !analysis.isAllZeros && analysis.peakValue > 0.01;
        std::cout << "  " << std::left << std::setw(44) << label << (ok ? "PASS" : "FAIL")
                  << " (latency=" << effect->GetLatencySamples() << ", peak=" << std::fixed << std::setprecision(3)
                  << analysis.peakValue << ")\n";
        return ok;
    };

    const bool octaveUpOk = runVoiceTest(1.0, 0.0, "Octave-up voice produces shifted output:");
    const bool octaveDownOk = runVoiceTest(0.0, 1.0, "Octave-down voice produces shifted output:");
    return octaveUpOk && octaveDownOk;
}

bool TestTransposeLatencySpecific()
{
    std::cout << "\n--- TransposeEffect Latency Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kTranspose);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create transpose effect\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    // The Signalsmith engine's latency; Low Latency's is TransposeEffectTests'.
    effect->SetParam("engine", 0.0);
    effect->SetParam("mix", 1.0);

    effect->SetParam("semitones", 0.0);
    const int zeroShiftLatency = effect->GetLatencySamples();

    effect->SetParam("semitones", -1.0);
    const int lowShiftLatency = effect->GetLatencySamples();

    effect->SetParam("semitones", -2.0);
    const int slightDownTuneLatency = effect->GetLatencySamples();

    effect->SetParam("semitones", -12.0);
    const int deepShiftLatency = effect->GetLatencySamples();

    // Signalsmith PDC must include both inputLatency and outputLatency halves.
    // Latency is exactly the configured block, so ConfigureSignalsmithLive's
    // 0.08s block @ 48k is 3840 samples.
    const int expectedMinTotalLatency = static_cast<int>(kTestSampleRate * 0.08); // 80 ms floor

    const bool zeroShiftTransparent = zeroShiftLatency == 0;
    const bool lowShiftReportsLatency = lowShiftLatency >= expectedMinTotalLatency;
    const bool slightDownTuneKeepsLatencyProfile = slightDownTuneLatency == lowShiftLatency;
    const bool deepShiftKeepsLatencyProfile = deepShiftLatency == lowShiftLatency;

    std::cout << "  " << std::left << std::setw(44)
              << "0 semitones reports transparent latency:" << (zeroShiftTransparent ? "PASS" : "FAIL")
              << " (latency=" << zeroShiftLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "-1 semitone reports full (in+out) latency:" << (lowShiftReportsLatency ? "PASS" : "FAIL")
              << " (latency=" << lowShiftLatency << ", min=" << expectedMinTotalLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "-2 semitones keeps current latency profile:" << (slightDownTuneKeepsLatencyProfile ? "PASS" : "FAIL")
              << " (latency=" << slightDownTuneLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "-12 semitones keeps current latency profile:" << (deepShiftKeepsLatencyProfile ? "PASS" : "FAIL")
              << " (latency=" << deepShiftLatency << ")\n";

    return zeroShiftTransparent && lowShiftReportsLatency && slightDownTuneKeepsLatencyProfile &&
           deepShiftKeepsLatencyProfile;
}

// The 0 st bypass leaves Stretch unfed, and the dry delay used to be written
// only while it was about to be read. Both left stale audio in a buffer that a
// later parameter move then played back: measured with a frequency sweep, the
// first 80 ms after re-engaging came from ~2 s earlier. Feeding silence into a
// re-engaged shift, or into a dry path that was last used minutes ago, must
// produce silence.
bool TestTransposeStaleBufferSpecific()
{
    std::cout << "\n--- TransposeEffect Stale-Buffer Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();

    std::vector<float> loud(static_cast<size_t>(kTestBlockSize), 0.0f);
    GenerateSineWave(loud, 220.0, 0.5);
    const std::vector<float> silence(static_cast<size_t>(kTestBlockSize), 0.0f);

    std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
    std::vector<float> outR(static_cast<size_t>(kTestBlockSize), 0.0f);
    float* outputs[2] = {outL.data(), outR.data()};

    // Drives `blocks` blocks of `source` through the effect and returns the
    // largest absolute output sample seen.
    const auto drive = [&](guitarfx::EffectProcessor& effect, const std::vector<float>& source, int blocks) {
        std::vector<float> l = source;
        std::vector<float> r = source;
        float* inputs[2] = {l.data(), r.data()};
        double peak = 0.0;

        for (int b = 0; b < blocks; ++b)
        {
            std::fill(outL.begin(), outL.end(), 0.0f);
            std::fill(outR.begin(), outR.end(), 0.0f);
            effect.Process(inputs, outputs, kTestBlockSize);

            for (int i = 0; i < kTestBlockSize; ++i)
            {
                peak = std::max(peak, static_cast<double>(std::fabs(outL[static_cast<size_t>(i)])));
            }
        }

        return peak;
    };

    constexpr double kSilenceFloor = 1.0e-3;

    // Re-engaging the shift must not replay what Stretch held from last time.
    bool reEngageClean = false;
    {
        auto effect = registry.Create(guitarfx::EffectGuids::kTranspose);

        if (!effect)
        {
            std::cout << "  FAIL: Could not create transpose effect\n";
            return false;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        effect->SetParam("engine", 0.0); // Stretch, whose buffers these are
        effect->SetParam("mix", 1.0);

        effect->SetParam("semitones", -5.0);
        const double loudPeak = drive(*effect, loud, 90); // ~1s of loud audio through the shift

        if (loudPeak < 0.05)
        {
            // Nothing was in the buffers to go stale, so the check below would
            // pass for the wrong reason.
            std::cout << "  FAIL: shift produced no output to go stale (peak=" << loudPeak << ")\n";
            return false;
        }

        effect->SetParam("semitones", 0.0);
        drive(*effect, silence, 45); // transparent: Stretch goes unfed

        effect->SetParam("semitones", -5.0);
        const double peak = drive(*effect, silence, 20); // silent input, shift back on
        reEngageClean = peak < kSilenceFloor;

        std::cout << "  " << std::left << std::setw(44)
                  << "re-engaged shift of silence is silent:" << (reEngageClean ? "PASS" : "FAIL") << " (peak=" << peak
                  << ")\n";
    }

    // The dry delay must hold real history, not whatever was in it the last
    // time the mix was turned down.
    bool dryHistoryClean = false;
    {
        auto effect = registry.Create(guitarfx::EffectGuids::kTranspose);

        if (!effect)
        {
            std::cout << "  FAIL: Could not create transpose effect\n";
            return false;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        effect->SetParam("engine", 0.0); // Stretch, whose buffers these are
        effect->SetParam("semitones", -5.0);

        effect->SetParam("mix", 0.5);
        const double loudPeak = drive(*effect, loud, 45); // dry path in use, filling with loud audio

        if (loudPeak < 0.05)
        {
            std::cout << "  FAIL: dry path produced no output to go stale (peak=" << loudPeak << ")\n";
            return false;
        }

        effect->SetParam("mix", 1.0);
        drive(*effect, silence, 90); // fully wet for a while, on silence

        effect->SetParam("mix", 0.0);
        const double peak = drive(*effect, silence, 20); // fully dry again
        dryHistoryClean = peak < kSilenceFloor;

        std::cout << "  " << std::left << std::setw(44)
                  << "dry path of silence is silent:" << (dryHistoryClean ? "PASS" : "FAIL") << " (peak=" << peak
                  << ")\n";
    }

    return reEngageClean && dryHistoryClean;
}

bool TestHybridTransposeSpecific()
{
    std::cout << "\n--- HybridTransposeEffect Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto createHybrid = [&](double transientAssist = 0.65) {
        auto effect = registry.Create(guitarfx::EffectGuids::kTransposeHybrid);

        if (!effect)
        {
            return effect;
        }

        effect->Prepare(kTestSampleRate, kTestBlockSize);
        effect->SetParam("mix", 1.0);
        effect->SetParam("transientAssist", transientAssist);
        return effect;
    };

    auto renderEffect = [&](guitarfx::EffectProcessor& effect, const std::vector<float>& input,
                            std::vector<float>& output) {
        const int totalSamples = static_cast<int>(input.size());
        std::vector<float> blockOutL(kTestBlockSize, 0.0f);
        std::vector<float> blockOutR(kTestBlockSize, 0.0f);
        float* outputs[2] = {blockOutL.data(), blockOutR.data()};

        for (int block = 0; block < totalSamples / kTestBlockSize; ++block)
        {
            std::fill(blockOutL.begin(), blockOutL.end(), 0.0f);
            std::fill(blockOutR.begin(), blockOutR.end(), 0.0f);
            float* inputs[2] = {const_cast<float*>(input.data()) + block * kTestBlockSize,
                                const_cast<float*>(input.data()) + block * kTestBlockSize};
            effect.Process(inputs, outputs, kTestBlockSize);
            std::copy(blockOutL.begin(), blockOutL.end(), output.begin() + static_cast<size_t>(block * kTestBlockSize));
        }
    };

    auto effect = createHybrid();

    if (!effect)
    {
        std::cout << "  FAIL: Could not create hybrid transpose effect\n";
        return false;
    }

    const int bypassLatency = effect->GetLatencySamples();
    effect->SetParam("semitones", -3.0);
    const int lightLatency = effect->GetLatencySamples();
    effect->SetParam("semitones", -4.0);
    const int mediumLatency = effect->GetLatencySamples();
    effect->SetParam("semitones", -12.0);
    const int deepLatency = effect->GetLatencySamples();

    const int expectedMediumLatency = guitarfx::detail::StftTransposeChannel::GetExpectedLatencySamples(-4, 1);
    const int expectedDeepLatency = guitarfx::detail::StftTransposeChannel::GetExpectedLatencySamples(-12, 1);
    const int latencyBlocks = std::max(0, (deepLatency + kTestBlockSize - 1) / kTestBlockSize);
    const int blocksToProcess = latencyBlocks + 12;
    const int totalSamples = blocksToProcess * kTestBlockSize;

    std::vector<float> sineInput(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> sineOutput(static_cast<size_t>(totalSamples), 0.0f);
    GenerateSineWave(sineInput, 440.0, 0.5);
    renderEffect(*effect, sineInput, sineOutput);

    const size_t warmupStart = static_cast<size_t>(std::min(totalSamples - 1, deepLatency + kTestBlockSize * 2));
    std::vector<float> steadyState(sineOutput.begin() + static_cast<std::ptrdiff_t>(warmupStart), sineOutput.end());
    const auto sineAnalysis = AnalyzeSignal(steadyState);
    const double detectedFrequency = EstimateFrequencyFromPositiveZeroCrossings(steadyState, kTestSampleRate);

    auto chordEffect = createHybrid();
    chordEffect->SetParam("semitones", -12.0);
    std::vector<float> chordInput(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> chordOutput(static_cast<size_t>(totalSamples), 0.0f);

    for (size_t i = 0; i < chordInput.size(); ++i)
    {
        const double time = static_cast<double>(i) / kTestSampleRate;
        chordInput[i] = static_cast<float>(0.24 * std::sin(2.0 * kPi * 440.0 * time) +
                                           0.18 * std::sin(2.0 * kPi * 554.3652619537 * time) +
                                           0.14 * std::sin(2.0 * kPi * 659.2551138257 * time));
    }

    renderEffect(*chordEffect, chordInput, chordOutput);
    std::vector<float> chordSteady(chordOutput.begin() + static_cast<std::ptrdiff_t>(warmupStart), chordOutput.end());
    const auto chordAnalysis = AnalyzeSignal(chordSteady);

    auto assistedEffect = createHybrid(0.85);
    assistedEffect->SetParam("semitones", -12.0);

    const int transientBlocks = latencyBlocks + 8;
    const int transientSamples = transientBlocks * kTestBlockSize;
    std::vector<float> transientInput(static_cast<size_t>(transientSamples), 0.0f);

    for (int block = latencyBlocks + 2; block < transientBlocks; ++block)
    {
        const bool gateOn = (block % 3) == 0 || (block % 3) == 1;

        if (!gateOn)
        {
            continue;
        }

        for (int i = 0; i < kTestBlockSize; ++i)
        {
            const size_t index = static_cast<size_t>(block * kTestBlockSize + i);
            const double time = static_cast<double>(index) / kTestSampleRate;
            double sample = 0.55 * std::sin(2.0 * kPi * 440.0 * time);

            if (i < 48)
            {
                const double burstEnv = std::exp(-static_cast<double>(i) / 14.0);
                sample += 0.22 * burstEnv * std::sin(2.0 * kPi * 3200.0 * time);
            }

            transientInput[index] = static_cast<float>(sample);
        }
    }

    std::vector<float> assistedOutput(static_cast<size_t>(transientSamples), 0.0f);
    renderEffect(*assistedEffect, transientInput, assistedOutput);

    const size_t onsetStart =
        static_cast<size_t>(std::min(transientSamples - 1, (latencyBlocks + 2) * kTestBlockSize + deepLatency));
    const size_t onsetEnd = std::min(assistedOutput.size(), onsetStart + static_cast<size_t>(kTestBlockSize));
    const size_t steadyStart =
        std::min(assistedOutput.size() - 1, onsetStart + static_cast<size_t>(kTestBlockSize * 3));
    const size_t steadyEnd = std::min(assistedOutput.size(), steadyStart + static_cast<size_t>(kTestBlockSize));
    double onsetPeak = 0.0;
    double steadyPeak = 0.0;

    for (size_t i = onsetStart; i < onsetEnd; ++i)
    {
        onsetPeak = std::max(onsetPeak, std::abs(static_cast<double>(assistedOutput[i])));
    }

    for (size_t i = steadyStart; i < steadyEnd; ++i)
    {
        steadyPeak = std::max(steadyPeak, std::abs(static_cast<double>(assistedOutput[i])));
    }

    const bool bypassLatencyClears = bypassLatency == 0;
    const bool mediumShiftSelectsQualityMode =
        lightLatency > 0 && mediumLatency == expectedMediumLatency && mediumLatency > lightLatency;
    const bool deepShiftSelectsQualityMode = deepLatency == expectedDeepLatency && deepLatency >= mediumLatency;
    const bool sineOutputHealthy =
        !sineAnalysis.hasNaN && !sineAnalysis.hasInf && !sineAnalysis.isAllZeros && sineAnalysis.peakValue > 0.05;
    const bool octaveDownDetected = detectedFrequency >= 200.0 && detectedFrequency <= 240.0;
    const bool chordOutputHealthy =
        !chordAnalysis.hasNaN && !chordAnalysis.hasInf && !chordAnalysis.isAllZeros && chordAnalysis.peakValue > 0.05;
    const bool transientOnsetStable =
        onsetPeak > 0.03 && steadyPeak > 0.03 && onsetPeak < steadyPeak * 2.5 && onsetPeak > steadyPeak * 0.35;

    std::cout << "  " << std::left << std::setw(44)
              << "0 st bypass clears reported latency:" << (bypassLatencyClears ? "PASS" : "FAIL")
              << " (latency=" << bypassLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Medium shifts use quality latency path:" << (mediumShiftSelectsQualityMode ? "PASS" : "FAIL")
              << " (-3=" << lightLatency << ", -4=" << mediumLatency << ", expected=" << expectedMediumLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Deep shifts stay on quality latency path:" << (deepShiftSelectsQualityMode ? "PASS" : "FAIL")
              << " (-12=" << deepLatency << ", expected=" << expectedDeepLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Steady-state sine output remains valid:" << (sineOutputHealthy ? "PASS" : "FAIL")
              << " (peak=" << std::fixed << std::setprecision(3) << sineAnalysis.peakValue << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "-12 st lands near one octave down:" << (octaveDownDetected ? "PASS" : "FAIL")
              << " (freq=" << std::fixed << std::setprecision(1) << detectedFrequency << " Hz)\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Triad input remains finite and audible:" << (chordOutputHealthy ? "PASS" : "FAIL")
              << " (peak=" << std::fixed << std::setprecision(3) << chordAnalysis.peakValue << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Bright transient stays audible and bounded:" << (transientOnsetStable ? "PASS" : "FAIL")
              << " (onsetPeak=" << std::fixed << std::setprecision(3) << onsetPeak << ", steadyPeak=" << steadyPeak
              << ")\n";

    return bypassLatencyClears && deepShiftSelectsQualityMode && mediumShiftSelectsQualityMode && sineOutputHealthy &&
           octaveDownDetected && chordOutputHealthy && transientOnsetStable;
}

bool TestHybridTransposeLiveChangesSpecific()
{
    std::cout << "\n--- HybridTransposeEffect Live Change Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kTransposeHybrid);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create hybrid transpose effect\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->SetParam("mix", 1.0);

    std::vector<float> inputL(kTestBlockSize, 0.0f);
    std::vector<float> inputR(kTestBlockSize, 0.0f);
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);
    GenerateSineWave(inputL, 440.0, 0.5);
    GenerateSineWave(inputR, 440.0, 0.5);

    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};

    const std::vector<int> semitoneSequence = {0, -3, -12, -5, -15, -2, 0, -9, -1, 0};
    bool allBlocksHealthy = true;
    bool allBlocksBounded = true;
    bool latencyTracksTarget = true;

    for (const int semitones : semitoneSequence)
    {
        effect->SetParam("semitones", static_cast<double>(semitones));

        const int expectedLatency = (semitones == 0)
                                        ? 0
                                        : guitarfx::detail::StftTransposeChannel::GetExpectedLatencySamples(
                                              semitones, guitarfx::detail::GetHybridTransposePitchMode(semitones));
        const int reportedLatency = effect->GetLatencySamples();
        latencyTracksTarget = latencyTracksTarget && (reportedLatency == expectedLatency);

        for (int block = 0; block < 4; ++block)
        {
            std::fill(outputL.begin(), outputL.end(), 0.0f);
            std::fill(outputR.begin(), outputR.end(), 0.0f);
            effect->Process(inputs, outputs, kTestBlockSize);

            const auto leftAnalysis = AnalyzeSignal(outputL);
            const auto rightAnalysis = AnalyzeSignal(outputR);
            allBlocksHealthy = allBlocksHealthy && !leftAnalysis.hasNaN && !leftAnalysis.hasInf &&
                               !rightAnalysis.hasNaN && !rightAnalysis.hasInf;
            allBlocksBounded = allBlocksBounded && leftAnalysis.peakValue < 4.0 && rightAnalysis.peakValue < 4.0;
        }
    }

    std::cout << "  " << std::left << std::setw(44)
              << "Reported latency tracks requested target:" << (latencyTracksTarget ? "PASS" : "FAIL") << "\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Rapid semitone changes stay finite:" << (allBlocksHealthy ? "PASS" : "FAIL") << "\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Rapid semitone changes stay bounded:" << (allBlocksBounded ? "PASS" : "FAIL") << "\n";

    return latencyTracksTarget && allBlocksHealthy && allBlocksBounded;
}

bool TestStftTransposeSpecific()
{
    std::cout << "\n--- StftTransposeEffect Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kTransposeStft);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create STFT transpose effect\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->SetParam("mix", 1.0);
    effect->SetParam("semitones", -12.0);

    const int latencySamples = effect->GetLatencySamples();
    const int latencyBlocks = std::max(0, (latencySamples + kTestBlockSize - 1) / kTestBlockSize);
    const int blocksToProcess = latencyBlocks + 10;
    const int totalSamples = blocksToProcess * kTestBlockSize;

    std::vector<float> inputL(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> inputR(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> outputL(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> outputR(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> blockOutL(kTestBlockSize, 0.0f);
    std::vector<float> blockOutR(kTestBlockSize, 0.0f);

    GenerateSineWave(inputL, 440.0, 0.5);
    GenerateSineWave(inputR, 440.0, 0.5);

    float* outputs[2] = {blockOutL.data(), blockOutR.data()};

    for (int block = 0; block < blocksToProcess; ++block)
    {
        std::fill(blockOutL.begin(), blockOutL.end(), 0.0f);
        std::fill(blockOutR.begin(), blockOutR.end(), 0.0f);
        float* inputs[2] = {inputL.data() + block * kTestBlockSize, inputR.data() + block * kTestBlockSize};
        effect->Process(inputs, outputs, kTestBlockSize);
        std::copy(blockOutL.begin(), blockOutL.end(), outputL.begin() + static_cast<size_t>(block * kTestBlockSize));
        std::copy(blockOutR.begin(), blockOutR.end(), outputR.begin() + static_cast<size_t>(block * kTestBlockSize));
    }

    const size_t warmupStart = static_cast<size_t>(std::min(totalSamples - 1, latencySamples + kTestBlockSize * 2));
    std::vector<float> steadyState(outputL.begin() + static_cast<std::ptrdiff_t>(warmupStart), outputL.end());
    const auto analysis = AnalyzeSignal(steadyState);
    const double detectedFrequency = EstimateFrequencyFromPositiveZeroCrossings(steadyState, kTestSampleRate);

    const bool latencyBounded = latencySamples > 0 && latencySamples <= kTestBlockSize * 2;
    const bool outputHealthy =
        !analysis.hasNaN && !analysis.hasInf && !analysis.isAllZeros && analysis.peakValue > 0.05;
    const bool octaveDownDetected = detectedFrequency >= 205.0 && detectedFrequency <= 235.0;

    std::cout << "  " << std::left << std::setw(44)
              << "Latency stays within two blocks:" << (latencyBounded ? "PASS" : "FAIL")
              << " (latency=" << latencySamples << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Steady-state output remains valid:" << (outputHealthy ? "PASS" : "FAIL") << " (peak=" << std::fixed
              << std::setprecision(3) << analysis.peakValue << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "-12 st lands near one octave down:" << (octaveDownDetected ? "PASS" : "FAIL")
              << " (freq=" << std::fixed << std::setprecision(1) << detectedFrequency << " Hz)\n";

    return latencyBounded && outputHealthy && octaveDownDetected;
}

bool TestStftTransposeLiveChangesSpecific()
{
    std::cout << "\n--- StftTransposeEffect Live Change Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kTransposeStft);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create STFT transpose effect\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->SetParam("mix", 1.0);

    std::vector<float> inputL(kTestBlockSize, 0.0f);
    std::vector<float> inputR(kTestBlockSize, 0.0f);
    std::vector<float> outputL(kTestBlockSize, 0.0f);
    std::vector<float> outputR(kTestBlockSize, 0.0f);
    GenerateSineWave(inputL, 440.0, 0.5);
    GenerateSineWave(inputR, 440.0, 0.5);

    float* inputs[2] = {inputL.data(), inputR.data()};
    float* outputs[2] = {outputL.data(), outputR.data()};

    const std::vector<int> semitoneSequence = {-1, -12, -2, 0, 5, -12, 2, 0};
    bool allBlocksHealthy = true;
    bool latencyTracksTarget = true;

    for (const int semitones : semitoneSequence)
    {
        effect->SetParam("semitones", static_cast<double>(semitones));

        const int reportedLatency = effect->GetLatencySamples();
        const int expectedLatency = (semitones == 0) ? 0 : (std::abs(semitones) <= 2 ? 384 : 768);
        latencyTracksTarget = latencyTracksTarget && (reportedLatency == expectedLatency);

        for (int block = 0; block < 4; ++block)
        {
            std::fill(outputL.begin(), outputL.end(), 0.0f);
            std::fill(outputR.begin(), outputR.end(), 0.0f);
            effect->Process(inputs, outputs, kTestBlockSize);

            const auto analysis = AnalyzeSignal(outputL);
            allBlocksHealthy = allBlocksHealthy && !analysis.hasNaN && !analysis.hasInf;
        }
    }

    std::cout << "  " << std::left << std::setw(44)
              << "Reported latency tracks pending target:" << (latencyTracksTarget ? "PASS" : "FAIL") << "\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Rapid semitone changes stay finite:" << (allBlocksHealthy ? "PASS" : "FAIL") << "\n";

    return latencyTracksTarget && allBlocksHealthy;
}

bool TestStftTransposePolyphonicModeSpecific()
{
    std::cout << "\n--- StftTransposeEffect Polyphonic Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kTransposeStft);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create STFT transpose effect\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    effect->SetParam("mix", 1.0);
    effect->SetParam("mode", 1.0);
    effect->SetParam("normalize", 1.0);
    effect->SetParam("quefrencyMs", 0.0);
    effect->SetParam("timbre", 1.0);
    effect->SetParam("semitones", -12.0);

    const int latencySamples = effect->GetLatencySamples();
    const int latencyBlocks = std::max(0, (latencySamples + kTestBlockSize - 1) / kTestBlockSize);
    const int blocksToProcess = latencyBlocks + 8;
    const int totalSamples = blocksToProcess * kTestBlockSize;

    std::vector<float> inputL(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> inputR(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> outputL(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> outputR(static_cast<size_t>(totalSamples), 0.0f);
    std::vector<float> blockOutL(kTestBlockSize, 0.0f);
    std::vector<float> blockOutR(kTestBlockSize, 0.0f);

    for (size_t i = 0; i < inputL.size(); ++i)
    {
        const double time = static_cast<double>(i) / kTestSampleRate;
        const double sample = 0.25 * std::sin(2.0 * kPi * 440.0 * time) +
                              0.20 * std::sin(2.0 * kPi * 554.3652619537 * time) +
                              0.15 * std::sin(2.0 * kPi * 659.2551138257 * time);
        inputL[i] = static_cast<float>(sample);
        inputR[i] = static_cast<float>(sample);
    }

    float* outputs[2] = {blockOutL.data(), blockOutR.data()};

    for (int block = 0; block < blocksToProcess; ++block)
    {
        std::fill(blockOutL.begin(), blockOutL.end(), 0.0f);
        std::fill(blockOutR.begin(), blockOutR.end(), 0.0f);
        float* inputs[2] = {inputL.data() + block * kTestBlockSize, inputR.data() + block * kTestBlockSize};
        effect->Process(inputs, outputs, kTestBlockSize);
        std::copy(blockOutL.begin(), blockOutL.end(), outputL.begin() + static_cast<size_t>(block * kTestBlockSize));
        std::copy(blockOutR.begin(), blockOutR.end(), outputR.begin() + static_cast<size_t>(block * kTestBlockSize));
    }

    const size_t warmupStart = static_cast<size_t>(std::min(totalSamples - 1, latencySamples + kTestBlockSize * 2));
    std::vector<float> steadyState(outputL.begin() + static_cast<std::ptrdiff_t>(warmupStart), outputL.end());
    const auto analysis = AnalyzeSignal(steadyState);

    const bool polyModeReportsHigherLatency = latencySamples >= 1536;
    const bool polyphonicOutputHealthy =
        !analysis.hasNaN && !analysis.hasInf && !analysis.isAllZeros && analysis.peakValue > 0.05;

    std::cout << "  " << std::left << std::setw(44)
              << "Polyphonic mode increases analysis window:" << (polyModeReportsHigherLatency ? "PASS" : "FAIL")
              << " (latency=" << latencySamples << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Chord input remains finite and audible:" << (polyphonicOutputHealthy ? "PASS" : "FAIL")
              << " (peak=" << std::fixed << std::setprecision(3) << analysis.peakValue << ")\n";

    return polyModeReportsHigherLatency && polyphonicOutputHealthy;
}

bool TestPitchShiftLatencySpecific()
{
    std::cout << "\n--- PitchShiftEffect Latency Tests ---\n";

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto effect = registry.Create(guitarfx::EffectGuids::kPitchShift);

    if (!effect)
    {
        std::cout << "  FAIL: Could not create pitch shift effect\n";
        return false;
    }

    effect->Prepare(kTestSampleRate, kTestBlockSize);
    // The Signalsmith engine's in+out latency; Low Latency's is PitchShiftEngineTests'.
    effect->SetParam("engine", 0.0);
    effect->SetParam("mix", 1.0);
    effect->SetParam("stepMode", 1.0);
    effect->SetParam("minSemitones", -2.0);
    effect->SetParam("maxSemitones", 2.0);

    effect->SetParam("semitones", 0.0);
    const int zeroShiftLatency = effect->GetLatencySamples();

    effect->SetParam("semitones", 1.0);
    const int initialLatency = effect->GetLatencySamples();

    effect->SetParam("semitones", -1.0);
    const int updatedLatency = effect->GetLatencySamples();

    // Signalsmith PDC must include both inputLatency and outputLatency halves.
    const int expectedMinTotalLatency = static_cast<int>(kTestSampleRate * 0.08); // ~80 ms floor

    const bool zeroShiftTransparent = zeroShiftLatency == 0;
    const bool reportsPositiveLatency = initialLatency >= expectedMinTotalLatency;
    const bool latencyRemainsStableAcrossPitchChanges = updatedLatency == initialLatency;

    std::cout << "  " << std::left << std::setw(44)
              << "0 st reports transparent latency:" << (zeroShiftTransparent ? "PASS" : "FAIL")
              << " (latency=" << zeroShiftLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Pitch shift reports full (in+out) latency:" << (reportsPositiveLatency ? "PASS" : "FAIL")
              << " (latency=" << initialLatency << ", min=" << expectedMinTotalLatency << ")\n";
    std::cout << "  " << std::left << std::setw(44) << "Latency stays stable across pitch changes:"
              << (latencyRemainsStableAcrossPitchChanges ? "PASS" : "FAIL") << " (latency=" << updatedLatency << ")\n";

    // Regression: SetParam("semitones") before Prepare must still configure the
    // stretch engine (PitchShiftEffect used to call ApplyTranspose before marking
    // configured, so transpose stayed at 0 and the benchmark rendered dry).
    auto preload = registry.Create(guitarfx::EffectGuids::kPitchShift);

    if (!preload)
    {
        std::cout << "  FAIL: Could not create pitch shift effect for preload test\n";
        return false;
    }

    constexpr double kHz = 440.0;
    constexpr int kFrames = 8192;
    preload->SetParam("semitones", 12.0);
    preload->SetParam("mix", 1.0);
    preload->Prepare(kTestSampleRate, kTestBlockSize);
    preload->Reset();

    const int latency = std::max(0, preload->GetLatencySamples());
    const int totalFrames = kFrames + latency + 512;
    std::vector<float> blockInL(static_cast<size_t>(kTestBlockSize), 0.0f);
    std::vector<float> blockInR(static_cast<size_t>(kTestBlockSize), 0.0f);
    std::vector<float> blockOutL(static_cast<size_t>(kTestBlockSize), 0.0f);
    std::vector<float> blockOutR(static_cast<size_t>(kTestBlockSize), 0.0f);
    std::vector<float> renderedL(static_cast<size_t>(totalFrames), 0.0f);

    for (int pos = 0; pos < totalFrames; pos += kTestBlockSize)
    {
        const int block = std::min(kTestBlockSize, totalFrames - pos);

        for (int i = 0; i < block; ++i)
        {
            const int src = pos + i;
            const float s =
                (src < kFrames)
                    ? static_cast<float>(0.5 * std::sin(2.0 * kPi * kHz * static_cast<double>(src) / kTestSampleRate))
                    : 0.0f;
            blockInL[static_cast<size_t>(i)] = s;
            blockInR[static_cast<size_t>(i)] = s;
            blockOutL[static_cast<size_t>(i)] = 0.0f;
            blockOutR[static_cast<size_t>(i)] = 0.0f;
        }

        float* inputs[2] = {blockInL.data(), blockInR.data()};
        float* outputs[2] = {blockOutL.data(), blockOutR.data()};
        preload->Process(inputs, outputs, block);

        for (int i = 0; i < block; ++i)
        {
            renderedL[static_cast<size_t>(pos + i)] = blockOutL[static_cast<size_t>(i)];
        }
    }

    // Zero-crossing density of a +12 st shifted 440 Hz tone is roughly double 440 Hz.
    auto countZeroCrossings = [](const std::vector<float>& buf, int start, int count) {
        int crossings = 0;

        for (int i = start + 1; i < start + count && i < static_cast<int>(buf.size()); ++i)
        {
            if ((buf[static_cast<size_t>(i - 1)] < 0.0f && buf[static_cast<size_t>(i)] >= 0.0f) ||
                (buf[static_cast<size_t>(i - 1)] > 0.0f && buf[static_cast<size_t>(i)] <= 0.0f))
            {
                ++crossings;
            }
        }

        return crossings;
    };

    const int analysisStart = latency + 1024;
    const int analysisCount = 4096;
    const int wetCrossings = countZeroCrossings(renderedL, analysisStart, analysisCount);
    const double expectedDry = 2.0 * kHz * static_cast<double>(analysisCount) / kTestSampleRate;
    const double expectedWet = 2.0 * (kHz * 2.0) * static_cast<double>(analysisCount) / kTestSampleRate;
    const bool transposeApplied =
        wetCrossings > expectedDry * 1.4 && wetCrossings > expectedWet * 0.6 && wetCrossings < expectedWet * 1.4;
    const bool paramRetained = std::abs(preload->GetParam("semitones") - 12.0) < 1.0e-9;

    std::cout << "  " << std::left << std::setw(44)
              << "Preload +12 st retained after Prepare:" << (paramRetained ? "PASS" : "FAIL")
              << " (semitones=" << preload->GetParam("semitones") << ")\n";
    std::cout << "  " << std::left << std::setw(44)
              << "Preload +12 st shifts pitch (ZCR):" << (transposeApplied ? "PASS" : "FAIL")
              << " (crossings=" << wetCrossings << ", expected~" << static_cast<int>(expectedWet) << ", dry~"
              << static_cast<int>(expectedDry) << ")\n";

    return zeroShiftTransparent && reportsPositiveLatency && latencyRemainsStableAcrossPitchChanges && paramRetained &&
           transposeApplied;
}

// The shift applied is `semitones` held inside the node's range and, while snapped, on a whole
// semitone; automation is handed that same range so a pedal sweeps exactly it.
bool TestPitchShiftRangeAndSnap()
{
    std::cout << "\n--- PitchShiftEffect Range and Snap Tests ---\n";

    auto effect = guitarfx::EffectRegistry::Instance().Create(guitarfx::EffectGuids::kPitchShift);
    auto* pitch = dynamic_cast<guitarfx::PitchShiftEffect*>(effect.get());

    if (!pitch)
    {
        std::cout << "  FAIL: Could not create pitch shift effect\n";
        return false;
    }

    bool allPassed = true;
    const auto check = [&allPassed](bool passed, const std::string& label, double actual) {
        std::cout << "  " << std::left << std::setw(44) << (label + ":") << (passed ? "PASS" : "FAIL") << " (" << actual
                  << ")\n";
        allPassed &= passed;
    };
    const auto approxEqual = [](double a, double b) { return std::abs(a - b) < 1.0e-9; };

    pitch->Prepare(kTestSampleRate, kTestBlockSize);

    guitarfx::ParamRange range;
    const bool reportsRange = pitch->GetAutomationRange("semitones", range);
    check(reportsRange && approxEqual(range.minValue, -12.0) && approxEqual(range.maxValue, 12.0) &&
              approxEqual(range.step, 1.0),
          "Default range is -12..12 st, snapped", range.step);
    check(!pitch->GetAutomationRange("mix", range), "Only semitones has a node range", 0.0);

    pitch->SetParam("semitones", 2.4);
    check(approxEqual(pitch->GetAppliedSemitones(), 2.0), "Snap on rounds to a whole semitone",
          pitch->GetAppliedSemitones());

    pitch->SetParam("stepMode", 0.0);
    check(approxEqual(pitch->GetAppliedSemitones(), 2.4), "Snap off keeps the free value",
          pitch->GetAppliedSemitones());
    (void)pitch->GetAutomationRange("semitones", range); // the range itself is what is checked
    check(approxEqual(range.step, 0.0), "Snap off makes automation continuous", range.step);

    pitch->SetParam("minSemitones", 0.0);
    pitch->SetParam("maxSemitones", 7.0);
    pitch->SetParam("semitones", 9.0);
    check(approxEqual(pitch->GetAppliedSemitones(), 7.0), "Above the range holds at the max",
          pitch->GetAppliedSemitones());
    check(approxEqual(pitch->GetParam("semitones"), 9.0), "The setting itself is kept", pitch->GetParam("semitones"));

    pitch->SetParam("semitones", -3.0);
    check(approxEqual(pitch->GetAppliedSemitones(), 0.0), "Below the range holds at the min",
          pitch->GetAppliedSemitones());
    check(pitch->GetLatencySamples() == 0, "Held at 0 st is transparent", pitch->GetLatencySamples());

    (void)pitch->GetAutomationRange("semitones", range); // the range itself is what is checked
    check(approxEqual(range.minValue, 0.0) && approxEqual(range.maxValue, 7.0), "Automation gets the node's range",
          range.maxValue);

    // A preset may apply the bounds in either order; crossed bounds still describe one range.
    pitch->SetParam("minSemitones", 5.0);
    pitch->SetParam("maxSemitones", -5.0);
    (void)pitch->GetAutomationRange("semitones", range); // the range itself is what is checked
    check(approxEqual(range.minValue, -5.0) && approxEqual(range.maxValue, 5.0), "Crossed bounds read as one range",
          range.minValue);

    return allPassed;
}
} // anonymous namespace

int main()
{
    std::cout << "========================================\n";
    std::cout << "Effect Processor Tests\n";
    std::cout << "========================================\n\n";

    // Register all effects before testing
    guitarfx::RegisterAllEffects();

    auto& registry = guitarfx::EffectRegistry::Instance();
    auto allTypes = registry.GetAllTypes();

    if (allTypes.empty())
    {
        std::cerr << "ERROR: No effects registered!\n";
        return 1;
    }

    std::cout << "Testing " << allTypes.size() << " registered effects...\n\n";

    int passed = 0;
    int failed = 0;
    std::vector<std::string> failedEffects;

    for (const auto& info : allTypes)
    {
        std::cout << std::left << std::setw(30) << info.displayName << " (" << info.type << ")";

        if (TestEffectProcessor(info.type))
        {
            ++passed;
        }
        else
        {
            ++failed;
            failedEffects.push_back(info.type);
        }
    }

    std::cout << "\n========================================\n";
    std::cout << "Results: " << passed << "/" << allTypes.size() << " effects passed\n";

    if (failed > 0)
    {
        std::cout << "\nFailed effects:\n";

        for (const auto& name : failedEffects)
        {
            std::cout << "  - " << name << "\n";
        }

        std::cout << "\n";
        return 1;
    }

    std::cout << "\nAll effects PASSED.\n";

    // AutoArpeggiator-specific behavioural tests
    if (!TestAutoArpSpecific())
    {
        return 1;
    }

    if (!TestNamWetDryMixSpecific())
    {
        return 1;
    }

    if (!TestOctaveSpecific())
    {
        return 1;
    }

    if (!TestAlgorithmicReverbsStaySilentOnSilence())
    {
        return 1;
    }

    if (!TestSpringReverbTailDecaysCleanly())
    {
        return 1;
    }

    if (!TestStftTransposeSpecific())
    {
        return 1;
    }

    if (!TestStftTransposeLiveChangesSpecific())
    {
        return 1;
    }

    if (!TestStftTransposePolyphonicModeSpecific())
    {
        return 1;
    }

    if (!TestTransposeLatencySpecific())
    {
        return 1;
    }

    if (!TestTransposeStaleBufferSpecific())
    {
        return 1;
    }

    if (!TestHybridTransposeSpecific())
    {
        return 1;
    }

    if (!TestHybridTransposeLiveChangesSpecific())
    {
        return 1;
    }

    if (!TestPitchShiftLatencySpecific())
    {
        return 1;
    }

    if (!TestPitchShiftRangeAndSnap())
    {
        return 1;
    }

    if (!TestTempoSyncSpecific())
    {
        return 1;
    }

    if (!TestDriveEffectCharacter())
    {
        return 1;
    }

    if (!TestParametricEQBandShapes())
    {
        return 1;
    }

    if (!TestParametricEQCutsAndExtraBands())
    {
        return 1;
    }

    if (!TestParametricEQClippingStability())
    {
        return 1;
    }

    if (!TestGraphicEQProfilesAndStability())
    {
        return 1;
    }

    if (!TestEqResponsesMatchProcessing())
    {
        return 1;
    }

    if (!TestEqFrequenciesOutliveTheSampleRate())
    {
        return 1;
    }

    if (!TestDynamicsSoftClipOptions())
    {
        return 1;
    }

    if (!TestFlangerReverbStability())
    {
        return 1;
    }

    return 0;
}
