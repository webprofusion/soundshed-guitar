/**
 * @file HallReverbTests.cpp
 * @brief Hall Reverb (`reverb_hall`, core/src/dsp/reverb/HallReverbEffect.h).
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
#include "dsp/reverb/HallReverbEffect.h"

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
Render Run(guitarfx::HallReverbEffect& fx, double seconds, Input input, Automation automate, double sr = kSampleRate,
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

auto Burst(double at = 0.0, double length = 0.05)
{
    return [at, length](std::size_t n) {
        const auto start = static_cast<std::size_t>(at * kSampleRate);
        const auto end = start + static_cast<std::size_t>(length * kSampleRate);

        if (n < start || n >= end)
        {
            return 0.0f;
        }

        std::uint32_t seed = static_cast<std::uint32_t>(n) * 2654435761u + 12345u;
        seed ^= seed >> 13;
        seed *= 1274126177u;
        return 0.25f * 1.7320508f * (static_cast<float>(seed >> 8) / 8388608.0f - 1.0f);
    };
}

void NoAuto(double)
{
}

std::unique_ptr<guitarfx::HallReverbEffect> Make(const std::map<std::string, double>& params, double sr = kSampleRate)
{
    auto fx = std::make_unique<guitarfx::HallReverbEffect>();
    fx->SetParam("mix", 1.0);

    for (const auto& [k, v] : params)
    {
        fx->SetParam(k, v);
    }

    fx->Prepare(sr, kBlockSize);
    return fx;
}

double MeasureT30(const Render& out)
{
    std::vector<double> edc(out.l.size());
    double acc = 0.0;

    for (std::size_t i = out.l.size(); i-- > 0;)
    {
        acc += static_cast<double>(out.l[i]) * out.l[i] + static_cast<double>(out.r[i]) * out.r[i];
        edc[i] = acc;
    }

    const double total = edc[0];
    const auto at = [&](double db) {
        const double target = total * std::pow(10.0, db / 10.0);

        for (std::size_t i = 0; i < edc.size(); ++i)
        {
            if (edc[i] <= target)
            {
                return static_cast<double>(i) / kSampleRate;
            }
        }

        return static_cast<double>(edc.size()) / kSampleRate;
    };

    return 2.0 * (at(-35.0) - at(-5.0));
}

void TestHallsAndDecorrelation()
{
    std::cout << "\nHalls, silence, decay and stereo decorrelation" << std::endl;

    for (int h = 0; h < 4; ++h)
    {
        const std::string name = guitarfx::hall_reverb::kHallLabels[h];
        auto fx = Make({{"hall", h}, {"decay", 1.8}, {"preDelay", 10.0}});
        const auto silent = Run(*fx, 0.2, [](std::size_t) { return 0.0f; }, NoAuto);
        Check(silent.Energy(0.0, 0.2) == 0.0, name + ": silence in, silence out");

        fx->Reset();
        const auto out = Run(*fx, 3.2, Burst(), NoAuto);
        const double early = out.Energy(0.06, 0.4);
        const double late = out.Energy(2.6, 3.2);
        Check(out.Finite() && early > 1e-6, name + ": responds to burst");
        Check(late < early * 1e-3, name + ": decays cleanly");

        double lr = 0.0, ll = 0.0, rr = 0.0;

        for (std::size_t i = static_cast<std::size_t>(0.12 * kSampleRate); i < out.l.size(); ++i)
        {
            lr += static_cast<double>(out.l[i]) * out.r[i];
            ll += static_cast<double>(out.l[i]) * out.l[i];
            rr += static_cast<double>(out.r[i]) * out.r[i];
        }

        const double corr = lr / std::sqrt(ll * rr + 1e-30);
        Check(std::abs(corr) < 0.35, name + ": stereo sides uncorrelated", "corr " + std::to_string(corr));
    }
}

void TestDecayAndDucking()
{
    std::cout << "\nDecay calibration and envelope ducking" << std::endl;

    for (const double decay : {1.2, 3.5, 8.0})
    {
        auto fx = Make({{"hall", 0}, {"decay", decay}, {"preDelay", 5.0}, {"damping", 0.35}});
        const auto out = Run(*fx, decay * 1.5 + 0.8, [](std::size_t n) { return n == 0 ? 0.5f : 0.0f; }, NoAuto);
        const double t30 = MeasureT30(out);
        Check(std::abs(t30 / decay - 1.0) < 0.2, "Decay " + std::to_string(decay) + " s",
              "T30 " + std::to_string(t30) + " s");
    }

    // Ducking attenuates the wet tail while playing, then lets it recover after the input stops.
    const auto sustained = [](std::size_t n) {
        return n < static_cast<std::size_t>(0.6 * kSampleRate)
                   ? 0.4f * static_cast<float>(
                                std::sin(2.0 * 3.14159265358979 * 220.0 * static_cast<double>(n) / kSampleRate))
                   : 0.0f;
    };
    auto dryDuck = Make({{"decay", 5.0}, {"ducking", 0.0}});
    auto wetDuck = Make({{"decay", 5.0}, {"ducking", 0.9}});
    const auto noDuckOut = Run(*dryDuck, 1.4, sustained, NoAuto);
    const auto duckOut = Run(*wetDuck, 1.4, sustained, NoAuto);
    const double ratioDuring = duckOut.Energy(0.25, 0.55) / (noDuckOut.Energy(0.25, 0.55) + 1e-30);
    const double ratioAfter = duckOut.Energy(0.95, 1.3) / (noDuckOut.Energy(0.95, 1.3) + 1e-30);
    Check(ratioDuring < 0.35 && ratioAfter > 0.7, "Ducking lowers tail during playing and recovers after",
          "during=" + std::to_string(ratioDuring) + " after=" + std::to_string(ratioAfter));
}

void TestControlMovesAndSafety()
{
    std::cout << "\nSmooth control moves, sample rates and NaN recovery" << std::endl;
    const auto tone = [](std::size_t n) {
        return 0.25f *
               static_cast<float>(std::sin(2.0 * 3.14159265358979 * 220.0 * static_cast<double>(n) / kSampleRate));
    };

    for (const auto& [key, from, to] :
         {std::tuple{"hall", 0.0, 2.0}, std::tuple{"size", 0.1, 0.9}, std::tuple{"damping", 0.1, 0.9},
          std::tuple{"lowEnd", 0.1, 0.9}, std::tuple{"preDelay", 5.0, 90.0}, std::tuple{"ducking", 0.0, 0.8}})
    {
        auto fx = Make({{key, from}, {"decay", 3.5}});
        const auto out = Run(*fx, 1.2, tone, [&](double t) { fx->SetParam(key, t >= 0.8 ? to : from); });
        const auto idx = static_cast<std::size_t>(0.8 * kSampleRate);
        double before = 0.0, atStep = 0.0;

        for (std::size_t k = idx - 8000; k < idx - 240; ++k)
        {
            before = std::max(before, std::abs(static_cast<double>(out.l[k]) - 2.0 * out.l[k - 1] + out.l[k - 2]));
        }

        for (std::size_t k = idx - 240; k < idx + 240; ++k)
        {
            atStep = std::max(atStep, std::abs(static_cast<double>(out.l[k]) - 2.0 * out.l[k - 1] + out.l[k - 2]));
        }

        Check(out.Finite() && atStep < before * 3.0 + 1e-4, std::string("Smooth move on ") + key);
    }

    auto nanFx = Make({{"decay", 2.0}});
    const auto nanOut = Run(
        *nanFx, 0.8, [](std::size_t n) { return n == 500 ? std::bit_cast<float>(0x7fc00000u) : Burst(0.1)(n); },
        NoAuto);
    Check(nanOut.Finite() && nanOut.Energy(0.3, 0.6) > 1e-8, "Scrubs NaN input and recovers");

    for (const double sr : {44100.0, 96000.0, 192000.0})
    {
        auto fx = Make({{"decay", 2.0}}, sr);
        const auto out = Run(*fx, 0.4, [](std::size_t n) { return n < 200 ? 0.25f : 0.0f; }, NoAuto, sr);
        Check(out.Finite() && out.Energy(0.05, 0.3, sr) > 1e-8, "Runs cleanly at " + std::to_string(int(sr)) + " Hz");
    }
}
} // namespace

int main()
{
    std::cout << "=== HallReverbTests ===" << std::endl;
    guitarfx::RegisterHallReverbEffect();
    TestHallsAndDecorrelation();
    TestDecayAndDucking();
    TestControlMovesAndSafety();
    std::cout << "\n" << (gChecks - gFailures) << "/" << gChecks << " checks passed" << std::endl;
    return gFailures == 0 ? 0 : 1;
}
