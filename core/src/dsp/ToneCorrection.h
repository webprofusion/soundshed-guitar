#pragma once

#include "dsp/FiniteCheck.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <vector>

namespace guitarfx
{
/**
 * Keeps a guitar sounding like itself through a pitch shift.
 *
 * A shifter moves everything, the tone of the guitar's body and pickups included: tuned down it
 * turns dull, tuned up thin. This filter goes after the shifter. It takes out an average electric
 * guitar's tone curve where the shift has left it, and puts the same curve back where it belongs.
 *
 *  - The curve is one fixed average (kCurve), not learned from the player. It is deliberately
 *    smooth: finer detail belongs to one guitar and makes another one worse.
 *  - Each side of the correction is a 12th-order linear prediction of the curve at 48 kHz (more at
 *    higher rates), so the filter is stable and adds no latency.
 *  - The amount scales the correction in dB: 1 is the whole of it, and up to kMostAmount goes past.
 *  - At an amount of 1 it lifts by at most kMostLiftDb more than its overall level, so a deep shift
 *    does not bring up hiss without limit, and it is set to leave a guitar's level alone. The limit
 *    scales with the amount: held still, it made a deep shift's correction weaker past 1.
 *  - Every setting shares the half that puts the curve back, and with it the filter's memory. A new
 *    shift or amount only glides the other half, over kFadeSeconds, so nothing has to settle and a
 *    swept amount makes no zipper noise. (Two filters crossfaded did, 46 dB under the note.)
 *  - At a shift or an amount of 0 it passes its input through untouched, sample for sample.
 *
 * Decided sample by sample, so the block size does not matter. Only Prepare allocates; working out a
 * filter for a new shift takes a few microseconds, on the audio thread.
 */
class ToneCorrection
{
  public:
    static constexpr double kFadeSeconds = 0.010;
    static constexpr double kMostLiftDb = 9.0;
    static constexpr double kMostAmount = 2.0;
    static constexpr double kDefaultAmount = 0.3;
    static constexpr double kLowestNoteHz = 80.0;

    /// Long-term level in dB at half octaves from kCurveLowHz: eight guitars' direct recordings,
    /// averaged and smoothed over two octaves. docs/transpose-engine.md, "Tone Correction".
    static constexpr double kCurveLowHz = 50.0;
    static constexpr std::array<double, 18> kCurve = {0.0,   0.0,   -0.1,  -0.4,  -1.0,  -2.3,  -4.4,  -7.6,  -11.7,
                                                      -16.7, -22.3, -28.4, -34.4, -40.0, -44.6, -48.2, -50.8, -52.0};

    /// The curve's level at `octaves` above kCurveLowHz, flat beyond its ends.
    [[nodiscard]] static double CurveDb(double octaves) noexcept
    {
        const double at = std::clamp(2.0 * octaves, 0.0, static_cast<double>(kCurve.size() - 1));
        const auto below = std::min(static_cast<std::size_t>(at), kCurve.size() - 2);
        const double part = at - static_cast<double>(below);
        return kCurve[below] + part * (kCurve[below + 1] - kCurve[below]);
    }

    void Prepare(double sampleRate)
    {
        // One order and one grid per 48 kHz, so the curve is followed as closely at any rate.
        const std::size_t scale = sampleRate > 144000.0 ? 4 : sampleRate > 72000.0 ? 2 : 1;
        mOrder = kOrder * scale;
        mBins = kBins * scale;
        mFadeStep = 1.0 / std::max(1.0, kFadeSeconds * sampleRate);

        mCos.resize(2 * mBins);

        for (std::size_t n = 0; n < mCos.size(); ++n)
        {
            mCos[n] = std::cos(kPi * static_cast<double>(n) / static_cast<double>(mBins));
        }

        mOctave.resize(mBins + 1);
        mPower.resize(mBins + 1);
        mHomeShape.resize(mBins + 1);

        for (std::size_t bin = 0; bin <= mBins; ++bin)
        {
            const double hz = 0.5 * sampleRate * static_cast<double>(bin) / static_cast<double>(mBins);
            mOctave[bin] = std::log2(std::max(hz, 1.0) / kCurveLowHz);
            mPower[bin] = PowerOf(CurveDb(mOctave[bin]));
        }

        Predict(mHome);

        for (std::size_t bin = 0; bin <= mBins; ++bin)
        {
            double re = 0.0;
            double im = 0.0;

            for (std::size_t k = 0; k <= mOrder; ++k)
            {
                re += mHome[k] * CosAt(k, bin);
                // sin(x) = cos(x - pi/2), a quarter of the table back.
                im += mHome[k] * mCos[(k * bin + mCos.size() - mBins / 2) % mCos.size()];
            }

            mHomeShape[bin] = 1.0 / (re * re + im * im);
        }

        Reset();
    }

    /// Back to passing the input through; the setting wanted fades in again from there.
    void Reset() noexcept
    {
        mTarget = {};
        mTo = mHome;
        mFading = false;
        mFade = 0.0;
        Clear();
    }

    /// The shift to correct for, and how much of the correction to make. 0 of either passes the input through.
    void SetShift(int semitones, double amount) noexcept
    {
        const double held = std::clamp(amount, 0.0, kMostAmount);
        mWanted = semitones == 0 || held <= 0.0 ? Setting{} : Setting{semitones, held};
    }

    void Process(float& left, float& right) noexcept
    {
        if (!mFading)
        {
            if (mTarget != mWanted)
            {
                if (mTarget == Setting{})
                {
                    Clear();
                }

                mFrom = mTo;
                mTarget = mWanted;
                Design(mTo, mTarget);
                mFading = true;
                mFade = 0.0;
            }
            else if (mTarget == Setting{})
            {
                return;
            }
        }

        // Eased at both ends, so the glide itself has no corners to hear.
        const double part = mFade * mFade * (3.0 - 2.0 * mFade);
        mNewest = mNewest == 0 ? mOrder : mNewest - 1;
        left = Side(mMemory[0], left, part);
        right = Side(mMemory[1], right, part);

        if (mFading)
        {
            mFade += mFadeStep;
            mFading = mFade < 1.0;
        }
    }

  private:
    static constexpr double kPi = 3.14159265358979323846;
    static constexpr std::size_t kOrder = 12;
    static constexpr std::size_t kBins = 256;
    static constexpr std::size_t kMostOrder = kOrder * 4;

    using Taps = std::array<double, kMostOrder + 1>;

    struct Setting
    {
        int semitones = 0;
        double amount = 0.0;
        [[nodiscard]] bool operator==(const Setting&) const = default;
    };

    /// What went into the shared half's delays, newest first from mNewest, written twice so that a
    /// whole order of it can always be read in one run.
    using Memory = std::array<double, 2 * (kMostOrder + 1)>;

    [[nodiscard]] static double PowerOf(double db) noexcept
    {
        return std::exp(db * 0.23025850929940457);
    }

    [[nodiscard]] double CosAt(std::size_t lag, std::size_t bin) const noexcept
    {
        return mCos[(lag * bin) & (mCos.size() - 1)];
    }

    void Clear() noexcept
    {
        mMemory = {};
        mNewest = 0;
    }

    [[nodiscard]] double Dot(const Taps& taps, const double* memory, std::size_t from) const noexcept
    {
        double sum = 0.0;

        for (std::size_t i = from; i <= mOrder; ++i)
        {
            sum += taps[i] * memory[i];
        }

        return sum;
    }

    [[nodiscard]] float Side(Memory& memory, float input, double part) const noexcept
    {
        double* now = memory.data() + mNewest;
        const double in = input - Dot(mHome, now, 1);

        if (!IsFinite(in))
        {
            // A bad input would stay in the memory for good.
            memory.fill(0.0);
            return input;
        }

        now[0] = in;
        now[mOrder + 1] = in;
        const double to = Dot(mTo, now, 0);

        if (!mFading)
        {
            return static_cast<float>(to);
        }

        const double from = Dot(mFrom, now, 0);
        return static_cast<float>(from + part * (to - from));
    }

    /// The autocorrelation of a spectrum with powers mPower, up to the order.
    void Correlate(Taps& r) const noexcept
    {
        for (std::size_t k = 0; k <= mOrder; ++k)
        {
            double sum = 0.5 * (mPower[0] + mPower[mBins] * CosAt(k, mBins));

            for (std::size_t bin = 1; bin < mBins; ++bin)
            {
                sum += mPower[bin] * CosAt(k, bin);
            }

            r[k] = sum;
        }
    }

    /// The linear prediction of mPower: 1 / |a|^2 follows it (Levinson-Durbin).
    void Predict(Taps& a) const noexcept
    {
        Taps r{};
        Correlate(r);
        a.fill(0.0);
        a[0] = 1.0;
        double error = r[0] * (1.0 + 1.0e-6);

        for (std::size_t m = 1; m <= mOrder; ++m)
        {
            double sum = r[m];

            for (std::size_t k = 1; k < m; ++k)
            {
                sum += a[k] * r[m - k];
            }

            const double reflection = -sum / error;

            for (std::size_t k = 1; k <= m / 2; ++k)
            {
                const double low = a[k];
                const double high = a[m - k];
                a[k] = low + reflection * high;
                a[m - k] = high + reflection * low;
            }

            a[m] = reflection;
            error *= 1.0 - reflection * reflection;
        }
    }

    /// The half that takes the shifted curve out, with the level.
    void Design(Taps& takeOut, const Setting& setting) noexcept
    {
        if (setting == Setting{})
        {
            // Takes out just what the other half puts back.
            takeOut = mHome;
            return;
        }

        const double octaves = setting.semitones / 12.0;

        for (std::size_t bin = 0; bin <= mBins; ++bin)
        {
            const double home = CurveDb(mOctave[bin]);
            const double lift = std::min(home - CurveDb(mOctave[bin] - octaves), kMostLiftDb);
            mPower[bin] = PowerOf(home - setting.amount * lift);
        }

        Predict(takeOut);

        // The level: a guitar with this curve, shifted, comes out of the filter as strong as it went in.
        // Only from the low E up, since there is nothing under it to balance.
        const double lowest = std::log2(kLowestNoteHz / kCurveLowHz) + octaves;
        double before = 0.0;

        for (std::size_t bin = 0; bin <= mBins; ++bin)
        {
            mPower[bin] = mOctave[bin] < lowest ? 0.0 : PowerOf(CurveDb(mOctave[bin] - octaves));
            before += bin == 0 || bin == mBins ? 0.5 * mPower[bin] : mPower[bin];
            mPower[bin] *= mHomeShape[bin];
        }

        Taps r{};
        Correlate(r);
        double after = 0.0;

        for (std::size_t i = 0; i <= mOrder; ++i)
        {
            for (std::size_t k = 0; k <= mOrder; ++k)
            {
                after += takeOut[i] * takeOut[k] * r[i > k ? i - k : k - i];
            }
        }

        const double level = std::sqrt(before / std::max(after, 1.0e-30));

        for (double& tap : takeOut)
        {
            tap *= level;
        }
    }

    std::size_t mOrder = kOrder;
    std::size_t mBins = kBins;
    double mFadeStep = 1.0 / 480.0;

    std::vector<double> mCos;       ///< One turn of a cosine.
    std::vector<double> mOctave;    ///< Each bin's place on the curve.
    std::vector<double> mPower;     ///< Working spectrum.
    std::vector<double> mHomeShape; ///< What putting the curve back does to each bin's power.
    Taps mHome{};                   ///< Puts the curve back: the same for every shift.

    Taps mFrom{};
    Taps mTo{};
    std::array<Memory, 2> mMemory{};
    std::size_t mNewest = 0;
    bool mFading = false;
    double mFade = 0.0;
    Setting mTarget;
    Setting mWanted;
};
} // namespace guitarfx
