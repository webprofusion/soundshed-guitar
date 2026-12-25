#pragma once

#include "dsp/FiniteCheck.h"

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>

namespace guitarfx
{
/**
 * Watches both raw hardware inputs when the standalone app is in single-channel Mono mode
 * (Mono In 1 or Mono In 2) on a device with at least two inputs. If sustained audio arrives
 * on the unselected channel while the selected channel is quiet, publishes that channel index
 * (0 or 1) for the message thread so the UI can offer to switch, and takes it back once the
 * signal has stopped for a while or the selected channel is played.
 *
 * Audio thread only for Feed(); message thread polls ActiveChannel(). Prepare() and
 * Reset() run under the DSP lock. Allocation- and lock-free, block-size invariant.
 */
class OtherInputDetector
{
  public:
    static constexpr double kDcCutoffHz = 20.0;
    static constexpr double kEnvelopeReleaseSeconds = 0.025; // bridges 82 Hz half-cycles, decays pops fast
    static constexpr double kTriggerSeconds = 0.40;
    static constexpr double kEndedSeconds = 10.0; // quiet for this long: the player stopped
    static constexpr double kSelectedGraceSeconds = 10.0;

    static constexpr float kOtherActiveLevel = 0.018f;    // ~ -34.9 dBFS
    static constexpr float kSelectedActiveLevel = 0.025f; // ~ -32.0 dBFS
    static constexpr float kDominanceRatio = 6.0f;        // ~ +15.6 dB over selected channel

    void Prepare(double sampleRate) noexcept
    {
        const double sr = (IsFinite(sampleRate) && sampleRate > 1.0) ? sampleRate : 48000.0;
        constexpr double kTwoPi = 6.28318530717958647692;
        mDcAlpha = static_cast<float>(std::exp(-kTwoPi * kDcCutoffHz / sr));
        mReleaseCoeff = static_cast<float>(std::exp(-1.0 / (kEnvelopeReleaseSeconds * sr)));
        mTriggerSamples = std::max<std::int64_t>(1, static_cast<std::int64_t>(std::llround(sr * kTriggerSeconds)));
        mEndedSamples = std::max<std::int64_t>(1, static_cast<std::int64_t>(std::llround(sr * kEndedSeconds)));
        mSelectedGraceSamples =
            std::max<std::int64_t>(0, static_cast<std::int64_t>(std::llround(sr * kSelectedGraceSeconds)));
        Reset();
    }

    void Reset() noexcept
    {
        mPrevIn[0] = 0.0f;
        mPrevIn[1] = 0.0f;
        mPrevOut[0] = 0.0f;
        mPrevOut[1] = 0.0f;
        mEnvelope[0] = 0.0f;
        mEnvelope[1] = 0.0f;
        mActiveSamples = 0;
        mQuietSamples = 0;
        mSelectedGraceRemaining = 0;
        mLastSelectedChannel = -1;
        mActiveChannel.store(-1, std::memory_order_release);
    }

    /// Audio thread: inspects raw hardware left/right inputs before any synthetic audio mix-in.
    /// `selectedChannel` must be 0 (Input 1) or 1 (Input 2).
    void Feed(const float* left, const float* right, int numSamples, int selectedChannel) noexcept
    {
        if (!left || !right || numSamples <= 0 || (selectedChannel != 0 && selectedChannel != 1))
        {
            return;
        }

        if (selectedChannel != mLastSelectedChannel)
        {
            Reset();
            mLastSelectedChannel = selectedChannel;
        }

        const int otherChannel = selectedChannel == 0 ? 1 : 0;
        const float dcAlpha = mDcAlpha;
        const float release = mReleaseCoeff;

        float prevIn0 = mPrevIn[0];
        float prevIn1 = mPrevIn[1];
        float prevOut0 = mPrevOut[0];
        float prevOut1 = mPrevOut[1];
        float env0 = mEnvelope[0];
        float env1 = mEnvelope[1];
        std::int64_t active = mActiveSamples;
        std::int64_t quiet = mQuietSamples;
        bool reported = mActiveChannel.load(std::memory_order_relaxed) >= 0;
        std::int64_t grace = mSelectedGraceRemaining;

        for (int i = 0; i < numSamples; ++i)
        {
            const float x0 = IsFinite(left[i]) ? left[i] : 0.0f;
            const float x1 = IsFinite(right[i]) ? right[i] : 0.0f;

            const float y0 = x0 - prevIn0 + dcAlpha * prevOut0;
            prevIn0 = x0;
            prevOut0 = y0;

            const float y1 = x1 - prevIn1 + dcAlpha * prevOut1;
            prevIn1 = x1;
            prevOut1 = y1;

            const float abs0 = std::fabs(y0);
            const float abs1 = std::fabs(y1);

            env0 = abs0 > env0 ? abs0 : env0 * release;
            env1 = abs1 > env1 ? abs1 : env1 * release;

            const float selectedEnv = selectedChannel == 0 ? env0 : env1;
            const float otherEnv = selectedChannel == 0 ? env1 : env0;

            if (selectedEnv >= kSelectedActiveLevel)
            {
                active = 0;
                grace = mSelectedGraceSamples;

                if (reported)
                {
                    reported = false;
                    mActiveChannel.store(-1, std::memory_order_release);
                }

                continue;
            }

            if (grace > 0)
            {
                --grace;
                continue;
            }

            const bool otherPlaying = otherEnv >= kOtherActiveLevel && otherEnv >= selectedEnv * kDominanceRatio;

            if (reported)
            {
                quiet = otherPlaying ? 0 : quiet + 1;

                if (quiet >= mEndedSamples)
                {
                    reported = false;
                    mActiveChannel.store(-1, std::memory_order_release);
                }

                continue;
            }

            if (otherPlaying)
            {
                ++active;

                if (active >= mTriggerSamples)
                {
                    reported = true;
                    mActiveChannel.store(otherChannel, std::memory_order_release);
                    active = 0;
                    quiet = 0;
                }
            }
            else if (active > 0)
            {
                --active;
            }
        }

        mPrevIn[0] = prevIn0;
        mPrevIn[1] = prevIn1;
        mPrevOut[0] = prevOut0;
        mPrevOut[1] = prevOut1;
        mEnvelope[0] = env0;
        mEnvelope[1] = env1;
        mActiveSamples = active;
        mQuietSamples = quiet;
        mSelectedGraceRemaining = grace;
    }

    /// Message thread: 0 or 1 while sustained audio arrives on the other input, else -1.
    [[nodiscard]] int ActiveChannel() const noexcept
    {
        return mActiveChannel.load(std::memory_order_acquire);
    }

  private:
    float mDcAlpha = 0.997385f;
    float mReleaseCoeff = 0.999167f;
    std::int64_t mTriggerSamples = 19200;
    std::int64_t mEndedSamples = 480000;
    std::int64_t mSelectedGraceSamples = 480000;

    float mPrevIn[2]{0.0f, 0.0f};
    float mPrevOut[2]{0.0f, 0.0f};
    float mEnvelope[2]{0.0f, 0.0f};
    std::int64_t mActiveSamples = 0;
    std::int64_t mQuietSamples = 0;
    std::int64_t mSelectedGraceRemaining = 0;
    int mLastSelectedChannel = -1;

    std::atomic<int> mActiveChannel{-1};
};
} // namespace guitarfx
