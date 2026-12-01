#include "dsp/BeatGridAnalyzer.h"

#include <algorithm>
#include <cmath>
#include <complex>
#include <numeric>

namespace guitarfx
{
namespace
{
constexpr double kPi = 3.14159265358979323846;
constexpr int kFftSize = 1024;
constexpr int kHopSize = 256;
constexpr double kMinBpm = 60.0;
constexpr double kMaxBpm = 190.0;
constexpr double kPreferredBpm = 116.0;

/// In-place iterative radix-2 Cooley-Tukey FFT (power-of-two N).
void Radix2Fft(std::vector<std::complex<float>>& a)
{
    const std::size_t n = a.size();

    for (std::size_t i = 1, j = 0; i < n; ++i)
    {
        std::size_t bit = n >> 1;

        for (; j & bit; bit >>= 1)
        {
            j ^= bit;
        }

        j ^= bit;

        if (i < j)
        {
            std::swap(a[i], a[j]);
        }
    }

    for (std::size_t len = 2; len <= n; len <<= 1)
    {
        const double ang = -2.0 * kPi / static_cast<double>(len);
        const std::complex<float> wlen(static_cast<float>(std::cos(ang)), static_cast<float>(std::sin(ang)));

        for (std::size_t i = 0; i < n; i += len)
        {
            std::complex<float> w(1.0f, 0.0f);
            const std::size_t half = len >> 1;

            for (std::size_t j = 0; j < half; ++j)
            {
                const auto u = a[i + j];
                const auto v = a[i + j + half] * w;
                a[i + j] = u + v;
                a[i + j + half] = u - v;
                w *= wlen;
            }
        }
    }
}

void SubtractLocalMean(std::vector<float>& env, int radius)
{
    const int n = static_cast<int>(env.size());

    if (n == 0)
    {
        return;
    }

    std::vector<double> prefix(static_cast<std::size_t>(n) + 1, 0.0);

    for (int i = 0; i < n; ++i)
    {
        prefix[static_cast<std::size_t>(i + 1)] =
            prefix[static_cast<std::size_t>(i)] + env[static_cast<std::size_t>(i)];
    }

    for (int i = 0; i < n; ++i)
    {
        const int lo = std::max(0, i - radius);
        const int hi = std::min(n, i + radius + 1);
        const double mean = (prefix[static_cast<std::size_t>(hi)] - prefix[static_cast<std::size_t>(lo)]) /
                            static_cast<double>(std::max(1, hi - lo));
        const double diff = static_cast<double>(env[static_cast<std::size_t>(i)]) - mean;
        env[static_cast<std::size_t>(i)] = diff > 0.0 ? static_cast<float>(diff) : 0.0f;
    }
}
} // namespace

BeatGridAnalysis BeatGridAnalyzer::Analyze(const std::vector<float>& left, const std::vector<float>& right,
                                           double sampleRate, bool fromDrumsStem)
{
    BeatGridAnalysis result;
    result.fromDrumsStem = fromDrumsStem;

    if (left.empty() || sampleRate < 8000.0)
    {
        return result;
    }

    const std::size_t totalFrames = left.size();
    const double durationSec = static_cast<double>(totalFrames) / sampleRate;

    if (durationSec < 1.5)
    {
        return result;
    }

    // Cap analysis window to first 180 seconds for speed on very long tracks.
    const std::size_t maxFrames = std::min<std::size_t>(totalFrames, static_cast<std::size_t>(sampleRate * 180.0));

    if (maxFrames < static_cast<std::size_t>(kFftSize * 4))
    {
        return result;
    }

    const bool hasRight = right.size() >= maxFrames;
    const std::size_t numHops = (maxFrames - kFftSize) / kHopSize + 1;

    if (numHops < 32)
    {
        return result;
    }

    // Precompute Hann window.
    std::vector<float> window(kFftSize);

    for (int i = 0; i < kFftSize; ++i)
    {
        window[static_cast<std::size_t>(i)] =
            static_cast<float>(0.5 * (1.0 - std::cos(2.0 * kPi * static_cast<double>(i) / (kFftSize - 1))));
    }

    const int halfBins = kFftSize / 2 + 1;
    const double binHz = sampleRate / static_cast<double>(kFftSize);
    const int lowStart = std::max(1, static_cast<int>(std::floor(35.0 / binHz)));
    const int lowEnd = std::min(halfBins - 1, static_cast<int>(std::ceil(250.0 / binHz)));
    const int highEnd = std::min(halfBins - 1, static_cast<int>(std::ceil(8000.0 / binHz)));

    std::vector<float> prevMag(static_cast<std::size_t>(halfBins), 0.0f);
    std::vector<float> oss(numHops, 0.0f);
    std::vector<float> ossLow(numHops, 0.0f);
    std::vector<std::complex<float>> fftBuf(kFftSize);

    for (std::size_t hop = 0; hop < numHops; ++hop)
    {
        const std::size_t offset = hop * kHopSize;

        for (int i = 0; i < kFftSize; ++i)
        {
            const float s =
                hasRight
                    ? 0.5f * (left[offset + static_cast<std::size_t>(i)] + right[offset + static_cast<std::size_t>(i)])
                    : left[offset + static_cast<std::size_t>(i)];
            fftBuf[static_cast<std::size_t>(i)] = std::complex<float>(s * window[static_cast<std::size_t>(i)], 0.0f);
        }

        Radix2Fft(fftBuf);

        float fluxAll = 0.0f;
        float fluxLow = 0.0f;

        for (int b = lowStart; b <= highEnd; ++b)
        {
            const auto& c = fftBuf[static_cast<std::size_t>(b)];
            const float mag = std::log1pf(10.0f * std::hypot(c.real(), c.imag()));
            const float diff = mag - prevMag[static_cast<std::size_t>(b)];
            prevMag[static_cast<std::size_t>(b)] = mag;

            if (diff > 0.0f)
            {
                if (b <= lowEnd)
                {
                    fluxLow += diff;
                    fluxAll += diff * 1.4f;
                }
                else
                {
                    fluxAll += diff;
                }
            }
        }

        oss[hop] = fluxAll;
        ossLow[hop] = fluxLow;
    }

    const double fps = sampleRate / static_cast<double>(kHopSize);
    const int meanRadius = std::max(4, static_cast<int>(std::round(0.25 * fps)));
    SubtractLocalMean(oss, meanRadius);
    SubtractLocalMean(ossLow, meanRadius);

    // Check if audio is essentially silent.
    const double ossSum = std::accumulate(oss.begin(), oss.end(), 0.0);

    if (ossSum <= 1.0e-5)
    {
        return result;
    }

    // Autocorrelation over tempo lags.
    const int minLag = std::max(4, static_cast<int>(std::floor((60.0 / kMaxBpm) * fps)));
    const int maxLag =
        std::min<int>(static_cast<int>(numHops / 3), static_cast<int>(std::ceil((60.0 / kMinBpm) * fps)));

    if (maxLag <= minLag + 2)
    {
        return result;
    }

    const int acfMax = std::min<int>(static_cast<int>(numHops - 1), maxLag * 3 + 2);
    std::vector<double> acf(static_cast<std::size_t>(acfMax + 1), 0.0);

    for (int lag = minLag; lag <= acfMax; ++lag)
    {
        double sum = 0.0;
        const std::size_t limit = numHops - static_cast<std::size_t>(lag);

        for (std::size_t i = 0; i < limit; ++i)
        {
            sum += static_cast<double>(oss[i]) * static_cast<double>(oss[i + static_cast<std::size_t>(lag)]);
        }

        acf[static_cast<std::size_t>(lag)] = sum / static_cast<double>(std::max<std::size_t>(1, limit));
    }

    double bestScore = -1.0;
    double meanScore = 0.0;
    int bestLag = minLag;
    int scoreCount = 0;

    std::vector<double> combScores(static_cast<std::size_t>(maxLag + 1), 0.0);

    for (int lag = minLag; lag <= maxLag; ++lag)
    {
        const double bpm = 60.0 * fps / static_cast<double>(lag);
        const double logDist = std::log2(bpm / kPreferredBpm);
        const double prior = std::exp(-0.5 * (logDist * logDist) / (0.68 * 0.68));

        double c = acf[static_cast<std::size_t>(lag)];

        if (lag * 2 <= acfMax)
        {
            c += 0.50 * acf[static_cast<std::size_t>(lag * 2)];
        }

        if (lag * 3 <= acfMax)
        {
            c += 0.25 * acf[static_cast<std::size_t>(lag * 3)];
        }

        const double score = c * prior;
        combScores[static_cast<std::size_t>(lag)] = score;
        meanScore += score;
        ++scoreCount;

        if (score > bestScore)
        {
            bestScore = score;
            bestLag = lag;
        }
    }

    meanScore /= static_cast<double>(std::max(1, scoreCount));

    // Parabolic interpolation around bestLag for sub-frame BPM accuracy.
    double refinedLag = static_cast<double>(bestLag);

    if (bestLag > minLag && bestLag < maxLag)
    {
        const double y0 = combScores[static_cast<std::size_t>(bestLag - 1)];
        const double y1 = combScores[static_cast<std::size_t>(bestLag)];
        const double y2 = combScores[static_cast<std::size_t>(bestLag + 1)];
        const double denom = (y0 - 2.0 * y1 + y2);

        if (std::abs(denom) > 1.0e-12)
        {
            const double delta = std::clamp(0.5 * (y0 - y2) / denom, -0.5, 0.5);
            refinedLag += delta;
        }
    }

    double bpm = 60.0 * fps / refinedLag;
    // Snap to exact integer BPM when very close (most recorded tracks are exact integer BPM).
    const double nearestInt = std::round(bpm);

    if (std::abs(bpm - nearestInt) <= 0.18)
    {
        bpm = nearestInt;
    }
    else
    {
        bpm = std::round(bpm * 10.0) / 10.0;
    }

    bpm = std::clamp(bpm, kMinBpm, kMaxBpm);

    // Beat phase alignment: find offset phi in [0, beatPeriodFrames) maximizing onset energy.
    const double beatPeriodFrames = (60.0 / bpm) * fps;
    const int phaseSteps = std::max(8, static_cast<int>(std::round(beatPeriodFrames)));
    double bestPhaseScore = -1.0;
    double bestPhaseFrames = 0.0;

    for (int p = 0; p < phaseSteps; ++p)
    {
        const double phi = (static_cast<double>(p) / static_cast<double>(phaseSteps)) * beatPeriodFrames;
        double score = 0.0;
        int count = 0;

        for (double pos = phi; pos < static_cast<double>(numHops - 1); pos += beatPeriodFrames)
        {
            const int idx = static_cast<int>(std::round(pos));
            // Small +-1 frame tolerance for natural groove.
            float localPeak = oss[static_cast<std::size_t>(idx)];

            if (idx > 0)
            {
                localPeak = std::max(localPeak, 0.85f * oss[static_cast<std::size_t>(idx - 1)]);
            }

            if (idx + 1 < static_cast<int>(numHops))
            {
                localPeak = std::max(localPeak, 0.85f * oss[static_cast<std::size_t>(idx + 1)]);
            }

            score += static_cast<double>(localPeak);
            ++count;
        }

        if (count > 0)
        {
            score /= static_cast<double>(count);
        }

        if (score > bestPhaseScore)
        {
            bestPhaseScore = score;
            bestPhaseFrames = phi;
        }
    }

    // Collect beat-synchronous accent strengths for meter (4/4 vs 3/4) & downbeat estimation.
    std::vector<double> beatStrengths;

    for (double pos = bestPhaseFrames; pos < static_cast<double>(numHops - 1); pos += beatPeriodFrames)
    {
        const int idx = static_cast<int>(std::round(pos));
        double acc = static_cast<double>(oss[static_cast<std::size_t>(idx)]) +
                     1.5 * static_cast<double>(ossLow[static_cast<std::size_t>(idx)]);

        if (idx > 0)
        {
            acc = std::max(acc, 0.8 * (static_cast<double>(oss[static_cast<std::size_t>(idx - 1)]) +
                                       1.5 * static_cast<double>(ossLow[static_cast<std::size_t>(idx - 1)])));
        }

        if (idx + 1 < static_cast<int>(numHops))
        {
            acc = std::max(acc, 0.8 * (static_cast<double>(oss[static_cast<std::size_t>(idx + 1)]) +
                                       1.5 * static_cast<double>(ossLow[static_cast<std::size_t>(idx + 1)])));
        }

        beatStrengths.push_back(acc);
    }

    auto meterContrast = [&](int beatsPerBar, int& outBestDownbeat) -> double {
        outBestDownbeat = 0;

        if (static_cast<int>(beatStrengths.size()) < beatsPerBar * 2)
        {
            return 0.0;
        }

        std::vector<double> phaseAvg(static_cast<std::size_t>(beatsPerBar), 0.0);
        std::vector<int> phaseCnt(static_cast<std::size_t>(beatsPerBar), 0);

        for (std::size_t i = 0; i < beatStrengths.size(); ++i)
        {
            const std::size_t m = i % static_cast<std::size_t>(beatsPerBar);
            phaseAvg[m] += beatStrengths[i];
            phaseCnt[m] += 1;
        }

        double meanAll = 0.0;
        double maxAvg = -1.0;

        for (int m = 0; m < beatsPerBar; ++m)
        {
            phaseAvg[static_cast<std::size_t>(m)] /=
                static_cast<double>(std::max(1, phaseCnt[static_cast<std::size_t>(m)]));
            meanAll += phaseAvg[static_cast<std::size_t>(m)];

            if (phaseAvg[static_cast<std::size_t>(m)] > maxAvg)
            {
                maxAvg = phaseAvg[static_cast<std::size_t>(m)];
                outBestDownbeat = m;
            }
        }

        meanAll /= static_cast<double>(beatsPerBar);
        return meanAll > 1.0e-9 ? (maxAvg / meanAll) : 0.0;
    };

    int downbeat4 = 0;
    int downbeat3 = 0;
    const double contrast4 = meterContrast(4, downbeat4);
    const double contrast3 = meterContrast(3, downbeat3);

    int timeSigNum = 4;
    int timeSigDen = 4;
    int downbeatIdx = downbeat4;

    // Prefer 4/4 unless 3/4 has substantially clearer bar-1 periodicity.
    if (contrast3 > contrast4 * 1.18 && contrast3 > 1.15)
    {
        timeSigNum = 3;
        timeSigDen = 4;
        downbeatIdx = downbeat3;
    }

    const double beatSec = 60.0 / bpm;
    const double barSec = beatSec * static_cast<double>(timeSigNum);
    const double firstBeatSec = bestPhaseFrames / fps;
    double firstDownbeatSec = std::fmod(firstBeatSec + static_cast<double>(downbeatIdx) * beatSec, barSec);

    if (firstDownbeatSec < 0.0)
    {
        firstDownbeatSec += barSec;
    }

    const double confidence = meanScore > 1.0e-12 ? std::clamp((bestScore / meanScore - 1.0) / 3.0, 0.0, 1.0) : 0.0;

    result.valid = true;
    result.bpm = bpm;
    result.timeSigNum = timeSigNum;
    result.timeSigDen = timeSigDen;
    result.firstDownbeatSec = firstDownbeatSec;
    result.confidence = confidence;
    return result;
}
} // namespace guitarfx
