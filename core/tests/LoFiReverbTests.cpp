/**
 * @file LoFiReverbTests.cpp
 * @brief Vintage Digital / Lo-Fi Reverb (`reverb_lofi`, core/src/dsp/reverb/LoFiReverbEffect.h).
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
#include "dsp/reverb/LoFiReverbEffect.h"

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

    [[nodiscard]] double HighShare(double fromS, double toS) const
    {
        const auto a = static_cast<std::size_t>(fromS * kSampleRate);
        const auto b = std::min(l.size(), static_cast<std::size_t>(toS * kSampleRate));
        double all = 1e-30, high = 0.0;

        for (std::size_t i = a + 1; i < b; ++i)
        {
            const double d = static_cast<double>(l[i]) - l[i - 1];
            high += d * d;
            all += static_cast<double>(l[i]) * l[i];
        }

        return high / all;
    }
};

template <typename Input, typename Automation>
Render Run(guitarfx::LoFiReverbEffect& fx, double seconds, Input input, Automation automate, double sr = kSampleRate,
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

std::unique_ptr<guitarfx::LoFiReverbEffect> Make(const std::map<std::string, double>& params, double sr = kSampleRate)
{
    auto fx = std::make_unique<guitarfx::LoFiReverbEffect>();
    fx->SetParam("mix", 1.0);

    for (const auto& [k, v] : params)
    {
        fx->SetParam(k, v);
    }

    fx->Prepare(sr, kBlockSize);
    return fx;
}

void TestModelsAndDecorrelation()
{
    std::cout << "\nModels, silence, decay and stereo decorrelation" << std::endl;

    for (int m = 0; m < 4; ++m)
    {
        const std::string name = guitarfx::lofi_reverb::kModelLabels[m];
        auto fx = Make({{"model", m}, {"decay", 1.6}});
        const auto silent = Run(*fx, 0.25, [](std::size_t) { return 0.0f; }, NoAuto);
        Check(silent.Energy(0.0, 0.25) == 0.0, name + ": silence in, silence out");

        fx->Reset();
        const auto out = Run(*fx, 3.2, Burst(), NoAuto);
        const double early = out.Energy(0.06, 0.45);
        const double late = out.Energy(2.6, 3.2);
        Check(out.Finite() && early > 1e-6, name + ": responds to burst");
        Check(late < early * 1e-2, name + ": decays cleanly");

        double lr = 0.0, ll = 0.0, rr = 0.0;

        for (std::size_t i = static_cast<std::size_t>(0.1 * kSampleRate); i < out.l.size(); ++i)
        {
            lr += static_cast<double>(out.l[i]) * out.r[i];
            ll += static_cast<double>(out.l[i]) * out.l[i];
            rr += static_cast<double>(out.r[i]) * out.r[i];
        }

        const double corr = lr / std::sqrt(ll * rr + 1e-30);
        Check(std::abs(corr) < 0.45, name + ": stereo sides decorrelated", "corr " + std::to_string(corr));
    }
}

void TestClockAndGritCharacter()
{
    std::cout << "\nClock-rate bandwidth coupling and DAC grit" << std::endl;
    auto hiClock = Make({{"clock", 32000.0}, {"tone", 1.0}, {"grit", 0.0}, {"decay", 2.0}});
    auto loClock = Make({{"clock", 6000.0}, {"tone", 1.0}, {"grit", 0.0}, {"decay", 2.0}});
    const auto hiOut = Run(*hiClock, 1.2, Burst(), NoAuto);
    const auto loOut = Run(*loClock, 1.2, Burst(), NoAuto);
    Check(hiOut.HighShare(0.15, 0.9) > loOut.HighShare(0.15, 0.9) * 2.0,
          "Lowering Clock rolls off high-frequency bandwidth");

    auto clean = Make({{"clock", 24000.0}, {"grit", 0.0}, {"decay", 2.0}});
    auto gritty = Make({{"clock", 24000.0}, {"grit", 0.95}, {"decay", 2.0}});
    const auto cOut = Run(*clean, 1.0, Burst(), NoAuto);
    const auto gOut = Run(*gritty, 1.0, Burst(), NoAuto);
    double diffE = 0.0;

    for (std::size_t i = 0; i < cOut.l.size(); ++i)
    {
        const double d = static_cast<double>(cOut.l[i]) - gOut.l[i];
        diffE += d * d;
    }

    const double refE = cOut.Energy(0.0, 1.0) * static_cast<double>(cOut.l.size()) + 1e-30;
    Check(diffE / refE > 1e-3 && gOut.Finite(), "Grit measurably alters DAC character while staying bounded");
}

void TestControlMovesAndSafety()
{
    std::cout << "\nSmooth control moves, sample rates and NaN recovery" << std::endl;
    const auto tone = [](std::size_t n) {
        return 0.25f *
               static_cast<float>(std::sin(2.0 * 3.14159265358979 * 220.0 * static_cast<double>(n) / kSampleRate));
    };

    for (const auto& [key, from, to] :
         {std::tuple{"model", 0.0, 3.0}, std::tuple{"clock", 28000.0, 7000.0}, std::tuple{"tone", 0.1, 0.9},
          std::tuple{"grit", 0.0, 0.9}, std::tuple{"preDelay", 5.0, 80.0}, std::tuple{"mod", 0.0, 0.9}})
    {
        auto fx = Make({{key, from}, {"decay", 3.0}});
        const auto out = Run(*fx, 1.2, tone, [&](double t) { fx->SetParam(key, t >= 0.8 ? to : from); });
        Check(out.Finite(), std::string("Finite smooth move on ") + key);
    }

    auto nanFx = Make({{"decay", 2.0}});
    const auto nanOut = Run(
        *nanFx, 0.8, [](std::size_t n) { return n == 500 ? std::bit_cast<float>(0x7fc00000u) : Burst(0.1)(n); },
        NoAuto);
    Check(nanOut.Finite() && nanOut.Energy(0.25, 0.6) > 1e-8, "Scrubs NaN input and recovers");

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
    std::cout << "=== LoFiReverbTests ===" << std::endl;
    guitarfx::RegisterLoFiReverbEffect();
    TestModelsAndDecorrelation();
    TestClockAndGritCharacter();
    TestControlMovesAndSafety();
    std::cout << "\n" << (gChecks - gFailures) << "/" << gChecks << " checks passed" << std::endl;
    return gFailures == 0 ? 0 : 1;
}
