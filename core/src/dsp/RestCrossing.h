#pragma once

#include "dsp/SpliceTransposer.h"

#include <algorithm>
#include <cmath>

namespace guitarfx
{
/**
 * How an effect at 0 st gets from its input to a SpliceTransposer and back without the level
 * dipping. The two are the same sound at different delays, so a crossfade between them wherever
 * they happen to be cancels whatever is in opposite phase: over 15 dB on a steady note.
 *
 *  - Leaving rest, the tap starts on the newest input (or, shifting up, where it is in step with
 *    it: SpliceTransposer::EngageFromInput) and is faded in over kLeaveSeconds, before the shift
 *    can carry it out of step.
 *  - Coming back, the tap is left at whatever delay it had, now at the input's own pitch. It goes
 *    on playing until a pick, which hides the change, or until it is in step with the input
 *    (kReturnMatch). Meanwhile it creeps towards the input, too slowly to be heard as out of
 *    tune, so on a steady note it comes into step too.
 *  - Either way the crossfade's level is corrected for how well the two match.
 *
 * Decided sample by sample, so the block size does not matter. Nothing allocates.
 */
class RestCrossing
{
  public:
    static constexpr double kLeaveSeconds = 0.002;
    static constexpr double kReturnSeconds = 0.010;
    static constexpr double kPickReturnSeconds = 0.002;
    static constexpr double kReturnMatch = 0.7;
    /// How much faster than the input the tap plays while it waits to return: 4 cents.
    static constexpr double kCreep = 0.0023;
    /// The match is looked at this often.
    static constexpr double kCheckSeconds = 0.001;

    void Prepare(double sampleRate) noexcept
    {
        mSampleRate = sampleRate;
        mCheckEvery = std::max(1, static_cast<int>(kCheckSeconds * sampleRate));
        Reset();
    }

    void Reset() noexcept
    {
        Shifting();
        mMatch = 1.0;
        mStep = StepFor(kReturnSeconds);
    }

    /// Starts `engine` in place of the input, which is what is playing.
    void Leave(SpliceTransposer& engine) noexcept
    {
        BeginFade(kLeaveSeconds, engine.EngageFromInput(kLeaveSeconds * mSampleRate));
    }

    /// The effect is shifting, or wants to.
    void Shifting() noexcept
    {
        mUntilCheck = 0;
        mReturning = false;
    }

    /// Whether to fade back to the input yet. Call it between the engine's Write() and Process()
    /// for each sample the effect is at 0 st with the engine still playing. `alone`: nothing else is.
    [[nodiscard]] bool MayReturn(SpliceTransposer& engine, bool alone) noexcept
    {
        if (mReturning)
        {
            return true;
        }

        if (!alone)
        {
            // Back before the fade away from rest was over: the same fade, turned round.
            mReturning = true;
            return true;
        }

        if (engine.IsAttackPending())
        {
            // The input has the pick already, so the tap need not jump to it.
            engine.SkipAttack();
            BeginFade(kPickReturnSeconds, engine.MatchWithInput());
            mReturning = true;
            return true;
        }

        if (!engine.IsSteadyAtInputPitch())
        {
            return false;
        }

        engine.MoveTowardsInput(kCreep);

        if (--mUntilCheck > 0)
        {
            return false;
        }

        mUntilCheck = mCheckEvery;
        const double match = engine.MatchWithInput();

        if (match >= kReturnMatch)
        {
            BeginFade(kReturnSeconds, match);
            mReturning = true;
        }

        return mReturning;
    }

    /// The change of gain per sample of the crossfade under way.
    [[nodiscard]] float Step() const noexcept
    {
        return mStep;
    }

    /// What to multiply the mix of the two by, at gains that add up to one, to hold its level.
    [[nodiscard]] float Level(float inputGain, float engineGain) const noexcept
    {
        const double in = inputGain;
        const double out = engineGain;
        return static_cast<float>(1.0 / std::sqrt(in * in + out * out + 2.0 * in * out * mMatch));
    }

  private:
    void BeginFade(double seconds, double match) noexcept
    {
        // No poorer than unrelated: raising what is left of two signals in opposite phase would
        // raise a new pick with it.
        mMatch = std::clamp(match, 0.0, 1.0);
        mStep = StepFor(seconds);
    }

    [[nodiscard]] float StepFor(double seconds) const noexcept
    {
        return 1.0f / std::max(1.0f, static_cast<float>(seconds * mSampleRate));
    }

    double mSampleRate = 48000.0;
    int mCheckEvery = 48;
    int mUntilCheck = 0;
    bool mReturning = false;
    double mMatch = 1.0;
    float mStep = 1.0f / 480.0f;
};
} // namespace guitarfx
