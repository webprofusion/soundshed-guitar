/**
 * @file ReverseReverbTests.cpp
 * @brief Reverse & Gated Reverb (`reverb_reverse`, core/src/dsp/reverb/ReverseReverbEffect.h).
 */

#include <algorithm>
#include <bit>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <map>
#include <memory>
#include <string>
#include <vector>

#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "dsp/FiniteCheck.h"
#include "dsp/reverb/ReverseReverbEffect.h"

namespace
{
constexpr double kSampleRate = 48000.0;
constexpr int kBlockSize = 128;

int gFailures = 0;
int gChecks = 0;

void Check(bool condition, const std::string& what, const std::string& detail = "")
{
    ++gChecks;
    gFailures += condition ? 0 : 1;
    std::cout << (condition ? "  [PASS] " : "  [FAIL] ") << what;

    if (!detail.empty())
    {
        std::cout << "  (" << detail << ")";
    }

    std::cout << std::endl;
}

struct Render
{
    std::vector<float> l;
    std::vector<float> r;

    [[nodiscard]] double Energy(double fromS, double toS, double sr = kSampleRate) const
    {
        const auto a = static_cast<std::size_t>(fromS * sr);
        const auto b = std::min(l.size(), static_cast<std::size_t>(toS * sr));
        double e = 0.0;

        for (std::size_t i = a; i < b; ++i)
        {
            e += 0.5 * (static_cast<double>(l[i]) * l[i] + static_cast<double>(r[i]) * r[i]);
        }

        return e / std::max<std::size_t>(1, b - a);
    }

    [[nodiscard]] bool Finite() const
    {
        return std::all_of(l.begin(), l.end(), [](float v) { return guitarfx::IsFinite(v); }) &&
               std::all_of(r.begin(), r.end(), [](float v) { return guitarfx::IsFinite(v); });
    }
};

template <typename Input, typename Automation>
Render Run(guitarfx::ReverseReverbEffect& fx, double seconds, Input input, Automation automate, double sr = kSampleRate,
           int blockSize = kBlockSize)
{
    const auto total = static_cast<std::size_t>(seconds * sr);
    std::vector<float> inL(blockSize), inR(blockSize), outL(blockSize), outR(blockSize);
    float* ins[2] = {inL.data(), inR.data()};
    float* outs[2] = {outL.data(), outR.data()};
    Render out;
    out.l.reserve(total);
    out.r.reserve(total);

    for (std::size_t start = 0; start < total; start += static_cast<std::size_t>(blockSize))
    {
        automate(static_cast<double>(start) / sr);
        const int n = static_cast<int>(std::min<std::size_t>(static_cast<std::size_t>(blockSize), total - start));

        for (int i = 0; i < n; ++i)
        {
            const float v = input(start + static_cast<std::size_t>(i));
            inL[i] = v;
            inR[i] = v;
        }

        fx.Process(ins, outs, n);
        out.l.insert(out.l.end(), outL.begin(), outL.begin() + n);
        out.r.insert(out.r.end(), outR.begin(), outR.begin() + n);
    }

    return out;
}

auto Burst(double at = 0.0, double length = 0.05, float level = 0.25f)
{
    return [at, length, level](std::size_t n) {
        const auto start = static_cast<std::size_t>(at * kSampleRate);
        const auto end = start + static_cast<std::size_t>(length * kSampleRate);

        if (n < start || n >= end)
        {
            return 0.0f;
        }

        std::uint32_t seed = static_cast<std::uint32_t>(n) * 2654435761u + 12345u;
        seed ^= seed >> 13;
        seed *= 1274126177u;
        return level * 1.7320508f * (static_cast<float>(seed >> 8) / 8388608.0f - 1.0f);
    };
}

void NoAuto(double)
{
}

std::unique_ptr<guitarfx::ReverseReverbEffect> Make(const std::map<std::string, double>& params,
                                                    double sr = kSampleRate)
{
    auto fx = std::make_unique<guitarfx::ReverseReverbEffect>();
    fx->SetParam("mix", 1.0);

    for (const auto& [k, v] : params)
    {
        fx->SetParam(k, v);
    }

    fx->Prepare(sr, kBlockSize);
    return fx;
}

void TestAllModesAndFeedbackStability()
{
    std::cout << "\nAll modes: silence, response and bounded feedback" << std::endl;

    for (int m = 0; m < 4; ++m)
    {
        const std::string name = guitarfx::reverse_reverb::kModeLabels[m];
        auto fx = Make({{"mode", m}, {"time", 350.0}, {"feedback", 0.5}, {"threshold", -40.0}});
        const auto silent = Run(*fx, 0.25, [](std::size_t) { return 0.0f; }, NoAuto);
        Check(silent.Energy(0.0, 0.25) == 0.0, name + ": silence in, silence out");

        fx->Reset();
        const auto out = Run(*fx, 4.0, Burst(0.0, 0.06, 0.35f), NoAuto);
        const double early = out.Energy(0.05, 0.55);
        const double late = out.Energy(3.3, 4.0);
        Check(out.Finite() && early > 1e-6, name + ": responds to burst");
        Check(late < early * 1e-2, name + ": dies away cleanly even with Feedback up");
    }

    // Extreme Feedback = 1.0 must still decay cleanly in every mode.
    for (int m = 0; m < 4; ++m)
    {
        auto fx = Make({{"mode", m}, {"time", 300.0}, {"feedback", 1.0}, {"threshold", -40.0}});
        const auto out = Run(*fx, 8.0, Burst(0.0, 0.05, 0.3f), NoAuto);
        Check(out.Finite() && out.Energy(7.0, 8.0) < out.Energy(0.1, 0.6) * 1e-2,
              std::string(guitarfx::reverse_reverb::kModeLabels[m]) + ": bounded at Feedback 1.0");
    }
}

void TestReverseEnvelopeAndDynamicGate()
{
    std::cout << "\nReverse Swell shape, Dynamic Gate threshold & Tempo Sync" << std::endl;

    // Reverse Swell builds energy toward Time then cuts off after Time.
    {
        auto fx = Make({{"mode", 0}, {"time", 500.0}, {"feedback", 0.0}, {"diffusion", 0.5}});
        const auto out = Run(*fx, 1.0, Burst(0.0, 0.03, 0.3f), NoAuto);
        const double startE = out.Energy(0.05, 0.18);
        const double buildE = out.Energy(0.35, 0.49);
        const double afterE = out.Energy(0.62, 0.95);
        Check(buildE > startE * 1.4 && afterE < buildE * 0.1, "Reverse Swell rises toward Time and drops after",
              "start=" + std::to_string(startE) + " build=" + std::to_string(buildE) +
                  " after=" + std::to_string(afterE));
    }

    // Dynamic Gated mode: quiet input below threshold stays gated shut; loud input opens for Hold
    // then slams closed over Release.
    {
        auto fx = Make({{"mode", 2}, {"time", 250.0}, {"threshold", -24.0}, {"release", 20.0}, {"feedback", 0.0}});
        const auto quietOut = Run(*fx, 0.8, Burst(0.0, 0.05, 0.01f), NoAuto); // -40 dBFS < -24 dB threshold
        fx->Reset();
        const auto loudOut = Run(*fx, 0.9, Burst(0.0, 0.05, 0.35f), NoAuto); // -9 dBFS > -24 dB threshold
        const double quietE = quietOut.Energy(0.05, 0.3);
        const double holdE = loudOut.Energy(0.06, 0.26);
        const double shutE = loudOut.Energy(0.55, 0.85);
        Check(holdE > quietE * 50.0, "Gated mode stays closed below threshold and opens above it");
        Check(shutE < holdE * 1e-3, "Gated mode closes sharply after Hold + Release");
    }

    // Tempo Sync resolves effectiveTimeMs from host BPM and division.
    {
        auto fx = Make({{"syncMode", 1}, {"syncDivision", 4}, {"bpm", 120.0}}); // 1/4 @ 120 bpm = 500 ms
        Check(std::abs(fx->GetParam("effectiveTimeMs") - 500.0) < 0.01, "Tempo Sync 1/4 @ 120 bpm = 500 ms");
        fx->SetParam("bpm", 150.0); // 1/4 @ 150 bpm = 400 ms
        Check(std::abs(fx->GetParam("effectiveTimeMs") - 400.0) < 0.01, "Tempo Sync tracks BPM change to 400 ms");
    }
}

void TestSafetyAndVisibility()
{
    std::cout << "\nNaN recovery, sample rates and visibility metadata" << std::endl;

    auto nanFx = Make({{"mode", 1}, {"time", 300.0}});
    const auto nanOut = Run(
        *nanFx, 0.9,
        [](std::size_t n) { return n == 500 ? std::bit_cast<float>(0x7fc00000u) : Burst(0.1, 0.05, 0.3f)(n); }, NoAuto);
    Check(nanOut.Finite() && nanOut.Energy(0.2, 0.7) > 1e-8, "Scrubs NaN input and recovers");

    for (const double sr : {44100.0, 96000.0, 192000.0})
    {
        auto fx = Make({{"mode", 0}, {"time", 250.0}}, sr);
        const auto out = Run(*fx, 0.45, [](std::size_t n) { return n < 200 ? 0.25f : 0.0f; }, NoAuto, sr);
        Check(out.Finite() && out.Energy(0.05, 0.3, sr) > 1e-8, "Runs cleanly at " + std::to_string(int(sr)) + " Hz");
    }

    guitarfx::RegisterReverseReverbEffect();
    const auto info = guitarfx::EffectRegistry::Instance().GetTypeInfo(guitarfx::EffectGuids::kReverbReverse);
    Check(info.has_value() && info->requiresTempo, "Registered with requiresTempo = true");
}
} // namespace

int main()
{
    std::cout << "=== ReverseReverbTests ===" << std::endl;
    guitarfx::RegisterReverseReverbEffect();
    TestAllModesAndFeedbackStability();
    TestReverseEnvelopeAndDynamicGate();
    TestSafetyAndVisibility();
    std::cout << "\n" << (gChecks - gFailures) << "/" << gChecks << " checks passed" << std::endl;
    return gFailures == 0 ? 0 : 1;
}
