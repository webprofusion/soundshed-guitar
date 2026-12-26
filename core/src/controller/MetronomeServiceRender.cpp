// MetronomeService: the audio thread's half, the click itself (Render) and the bar grid it
// publishes for the looper. See MetronomeService.h.

#include "controller/MetronomeService.h"

#include "IPluginHost.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/MetronomeSupport.h"

#include <algorithm>
#include <cmath>
#include <utility>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
/// How far the click may stray from a loop it follows before it is put back (a millisecond): beyond
/// rounding, it was switched on or retimed mid-loop. Also how recently a tick must have played for a
/// re-phase onto it not to play it again.
constexpr double kLoopChaseSamples = 48.0;

/// Pitch offset for the synthesised fallback beep, so accents still read as
/// accents on an install whose samples are missing.
double FallbackClickFrequency(ClickVoice voice)
{
    switch (voice)
    {
    case ClickVoice::High:
        return kMetronomeClickFrequencyHz * 1.5;
    case ClickVoice::Sub:
        return kMetronomeClickFrequencyHz * 1.25;
    case ClickVoice::Low:
    default:
        return kMetronomeClickFrequencyHz;
    }
}

/// One sample of that beep, `index` into its `length`.
float FallbackClickSample(ClickVoice voice, int index, int length, double sampleRate)
{
    const double envelope = static_cast<double>(length - index) / static_cast<double>(length);
    return static_cast<float>(std::sin(kTwoPi * FallbackClickFrequency(voice) * index / sampleRate) * envelope);
}
} // namespace

std::pair<float, float> MetronomeService::ClickGains() const
{
    const double volumeDb =
        ClampValue(mVolumeDb.load(std::memory_order_relaxed), kMetronomeMinVolumeDb, kMetronomeMaxVolumeDb);
    const double volume = ClampValue(LinearFromDb(volumeDb), 0.0, LinearFromDb(kMetronomeMaxVolumeDb));
    const double pan = ClampValue(mPan.load(std::memory_order_relaxed), -1.0, 1.0);
    const double panAngle = (pan + 1.0) * (kTwoPi / 8.0);
    return {static_cast<float>(volume * std::cos(panAngle)), static_cast<float>(volume * std::sin(panAngle))};
}

std::function<std::vector<std::vector<float>>()> MetronomeService::LoopClickRenderer(std::int64_t length,
                                                                                     double clickBar, double gain) const
{
    const auto plan = std::atomic_load_explicit(&mBarPlan, std::memory_order_acquire);
    const auto samples = std::atomic_load_explicit(&mClickSamples, std::memory_order_acquire);
    const double sampleRate = mHost.GetSampleRate();

    if (!plan || plan->beats.empty() || sampleRate <= 0.0 || length <= 0)
    {
        return {};
    }

    const auto gains = ClickGains();
    const double bpm = EffectiveTempoBpm();

    return [plan, samples, sampleRate, length, clickBar, bpm, left = static_cast<float>(gains.first * gain),
            right = static_cast<float>(gains.second * gain)] {
        struct Tick
        {
            std::int64_t at = 0;
            ClickVoice voice = ClickVoice::Low;
            float gain = 0.0f; ///< 0: a silent beat, which still ends the click before it
        };

        // The grid as Render() lays it out.
        const int ticksPerBeat = std::max(1, plan->ticksPerBeat);
        const auto beatsPerBar = static_cast<long long>(plan->beats.size());
        const long long ticksPerBar = beatsPerBar * ticksPerBeat;
        const double samplesPerTick =
            sampleRate * (60.0 / std::max(1.0, bpm)) * std::max(0.125, plan->beatScale) / ticksPerBeat;
        const double start = clickBar * samplesPerTick * static_cast<double>(ticksPerBar);
        std::vector<Tick> ticks;

        for (auto k = static_cast<long long>(std::ceil(start / samplesPerTick - 1.0e-9));; ++k)
        {
            Tick tick;
            tick.at = std::max<std::int64_t>(
                0, static_cast<std::int64_t>(std::ceil(static_cast<double>(k) * samplesPerTick - start - 1.0e-6)));

            if (tick.at >= length)
            {
                break;
            }

            const long long inBar = k % ticksPerBar;
            const auto& beat = plan->beats[static_cast<std::size_t>(inBar / ticksPerBeat)];
            const bool onBeat = inBar % ticksPerBeat == 0;
            tick.voice = onBeat ? beat.voice : ClickVoice::Sub;
            tick.gain = !onBeat ? plan->subGain : beat.silent ? 0.0f : beat.gain;
            ticks.push_back(tick);
        }

        // One due as the loop comes round is the one at its start (kLoopChaseSamples).
        if (ticks.size() > 1 && ticks.front().at == 0 &&
            static_cast<double>(length - ticks.back().at) < kLoopChaseSamples)
        {
            ticks.pop_back();
        }

        std::vector<std::vector<float>> out(2, std::vector<float>(static_cast<std::size_t>(length)));
        const bool sampled = samples && !samples->Empty();
        const int beepLength = std::max(1, static_cast<int>(sampleRate * kMetronomeClickSeconds));

        for (std::size_t t = 0; t < ticks.size(); ++t)
        {
            // A click sounds until the next tick, which the last one meets at the loop's start.
            const Tick& tick = ticks[t];
            const std::int64_t next = t + 1 < ticks.size() ? ticks[t + 1].at : ticks.front().at + length;
            const auto* voice = sampled ? samples->Voice(tick.voice) : nullptr;
            const std::int64_t sounds = voice     ? static_cast<std::int64_t>(voice->front().size())
                                        : sampled ? 0
                                                  : beepLength;

            for (std::int64_t i = 0; i < std::min(sounds, next - tick.at) && tick.gain > 0.0f; ++i)
            {
                const auto from = static_cast<std::size_t>(i);
                const auto to = static_cast<std::size_t>((tick.at + i) % length);
                const float l = voice ? (*voice)[0][from]
                                      : FallbackClickSample(tick.voice, static_cast<int>(i), beepLength, sampleRate);
                const float r = voice && voice->size() > 1 ? (*voice)[1][from] : l;
                out[0][to] += l * tick.gain * left;
                out[1][to] += r * tick.gain * right;
            }
        }

        return out;
    };
}

void MetronomeService::Render(float** outputs, int numSamples)
{
    if (!outputs || !outputs[0] || !outputs[1])
    {
        return;
    }

    if (!mHost.IsStandalone())
    {
        return;
    }

    const bool guidanceActive = mGuidanceActive;
    const bool running = guidanceActive || mEnabled.load(std::memory_order_relaxed);
    const LoopClickSync sync = std::exchange(mLoopSync, LoopClickSync{});
    const auto plan =
        guidanceActive ? mGuidanceBarPlan : std::atomic_load_explicit(&mBarPlan, std::memory_order_acquire);
    const double sampleRate = mHost.GetSampleRate();

    if (!plan || plan->beats.empty() || sampleRate <= 0.0)
    {
        mClock.running.store(false, std::memory_order_relaxed);
        return;
    }

    const double bpm =
        guidanceActive ? ClampValue(mGuidanceBpm, kMetronomeMinBpm, kMetronomeMaxBpm) : EffectiveTempoBpm();
    const auto beatsPerBar = static_cast<int>(plan->beats.size());
    const int ticksPerBeat = std::max(1, plan->ticksPerBeat);
    const double samplesPerBeat = sampleRate * (60.0 / std::max(1.0, bpm)) * std::max(0.125, plan->beatScale);
    const double samplesPerTick = samplesPerBeat / static_cast<double>(ticksPerBeat);
    const double samplesPerBar = samplesPerBeat * static_cast<double>(beatsPerBar);

    // The tempo is published whether or not the click runs: a Bars loop is sized by it.
    mClock.samplesPerBeat.store(samplesPerBeat, std::memory_order_relaxed);
    mClock.samplesPerBar.store(samplesPerBar, std::memory_order_relaxed);

    // Off, or held silent by a stopped loop: nothing plays, and nothing is in phase with the grid.
    if (!running || (sync.following && sync.silentUntil >= numSamples))
    {
        mClickSamplesRemaining = 0;
        mSamplesSinceTick = 1.0e9; // so the first tick when it plays again is not taken as played

        mClock.running.store(false, std::memory_order_relaxed);
        return;
    }

    // A restart lands on the sample it was asked for; one past this block waits for the next.
    int resetAt = -1;
    double resetBar = -1.0; // -1: bar 1, beat 1
    const bool reset = mResetPending.exchange(false, std::memory_order_acq_rel);

    // A loop decides where the bar is; the metronome's own restarts (on enable, on a tempo change)
    // give way to it, and its place in the bar is kept every block.
    if (sync.following)
    {
        if (sync.barAtStart >= 0.0)
        {
            const double cursor = CursorSamplesIntoBar(samplesPerTick, ticksPerBeat, samplesPerBar);
            const double target = sync.barAtStart * samplesPerBar;
            const double apart = std::abs(cursor - target);

            if (std::min(apart, samplesPerBar - apart) > kLoopChaseSamples)
            {
                ResetCursorAt(target, samplesPerTick, ticksPerBeat, beatsPerBar);
            }
        }

        resetAt = sync.resetAt;
        resetBar = sync.resetBar;
    }
    else if (sync.resetAt >= 0)
    {
        resetAt = sync.resetAt;
        resetBar = sync.resetBar;
    }
    else if (reset)
    {
        const int offset = mResetOffset.load(std::memory_order_relaxed);

        if (offset >= numSamples)
        {
            RequestReset(offset - numSamples);
        }
        else
        {
            resetAt = offset;
        }
    }

    const int silentUntil = sync.following ? std::max(0, sync.silentUntil) : 0;
    const int clickSamples = std::max(1, static_cast<int>(sampleRate * kMetronomeClickSeconds));

    const auto clickGains = ClickGains();

    const auto clickSampleSet =
        guidanceActive ? mGuidanceClickSamples : std::atomic_load_explicit(&mClickSamples, std::memory_order_acquire);
    const bool hasSampleClick = clickSampleSet && !clickSampleSet->Empty();

    const float audible = mClickSuppressed.load(std::memory_order_relaxed) ? 0.0f : 1.0f;
    const auto gainLeft = clickGains.first * audible;
    const auto gainRight = clickGains.second * audible;

    for (int frame = 0; frame < numSamples; ++frame)
    {
        if (frame == resetAt)
        {
            if (resetBar < 0.0)
            {
                ResetCursor();
            }
            else
            {
                ResetCursorAt(resetBar * samplesPerBar, samplesPerTick, ticksPerBeat, beatsPerBar);
            }
        }

        // A loop starting mid-block: silent until it does.
        if (frame < silentUntil)
        {
            continue;
        }

        if (mSamplesUntilTick <= 0.0)
        {
            const bool onBeat = (mTickIndex == 0);
            const int beatIndex = std::min(mBeatIndex, beatsPerBar - 1);
            const auto& beat = plan->beats[static_cast<std::size_t>(beatIndex)];
            const bool silent = onBeat && beat.silent;

            mTickVoice = onBeat ? beat.voice : ClickVoice::Sub;
            mTickGain = onBeat ? beat.gain : plan->subGain;

            mSamplesSinceTick = 0.0;

            if (onBeat)
            {
                mBeatPulse.store(PackBeatPulse(++mBeatPulseSeq, beatIndex, beatsPerBar, beat.level),
                                 std::memory_order_release);
            }

            if (silent)
            {
                mClickSamplesRemaining = 0;
            }
            else if (hasSampleClick)
            {
                const auto* selected = clickSampleSet->Voice(mTickVoice);
                mClickSamplesRemaining = selected ? static_cast<int>(selected->front().size()) : 0;
                mClickSamplePosition = 0;
            }
            else
            {
                mClickSamplesRemaining = clickSamples;
                mClickPhase = 0.0;
                mClickPhaseIncrement = kTwoPi * FallbackClickFrequency(mTickVoice) / sampleRate;
            }

            ++mTickIndex;

            if (mTickIndex >= ticksPerBeat)
            {
                mTickIndex = 0;
                mBeatIndex = (beatIndex + 1) % beatsPerBar;
            }

            mSamplesUntilTick += samplesPerTick;
        }

        float clickSampleL = 0.0f;
        float clickSampleR = 0.0f;

        if (mClickSamplesRemaining > 0)
        {
            if (hasSampleClick)
            {
                const auto* selected = clickSampleSet->Voice(mTickVoice);

                if (selected != nullptr)
                {
                    const auto index = static_cast<std::size_t>(mClickSamplePosition);

                    if (mClickSamplePosition >= 0 && index < selected->front().size())
                    {
                        clickSampleL = (*selected)[0][index];
                        clickSampleR = selected->size() > 1 ? (*selected)[1][index] : clickSampleL;
                    }
                }

                ++mClickSamplePosition;
                --mClickSamplesRemaining;
            }
            else
            {
                const double envelope = static_cast<double>(mClickSamplesRemaining) / static_cast<double>(clickSamples);
                const auto clickSample = static_cast<float>(std::sin(mClickPhase) * envelope);
                clickSampleL = clickSample;
                clickSampleR = clickSample;
                mClickPhase += mClickPhaseIncrement;

                if (mClickPhase >= kTwoPi)
                {
                    mClickPhase -= kTwoPi;
                }

                --mClickSamplesRemaining;
            }

            clickSampleL *= mTickGain;
            clickSampleR *= mTickGain;
        }

        outputs[0][frame] += clickSampleL * gainLeft;
        outputs[1][frame] += clickSampleR * gainRight;
        mSamplesUntilTick -= 1.0;
        mSamplesSinceTick += 1.0;
    }

    // Where the next block starts in the bar.
    mClock.samplesSinceBar.store(CursorSamplesIntoBar(samplesPerTick, ticksPerBeat, samplesPerBar),
                                 std::memory_order_relaxed);
    mClock.running.store(true, std::memory_order_relaxed);
}

double MetronomeService::CursorSamplesIntoBar(double samplesPerTick, int ticksPerBeat, double samplesPerBar) const
{
    // The next tick's place, less the time until it.
    const double nextTick = static_cast<double>(mBeatIndex * ticksPerBeat + mTickIndex) * samplesPerTick;
    return std::fmod(std::fmod(nextTick - mSamplesUntilTick, samplesPerBar) + samplesPerBar, samplesPerBar);
}

void MetronomeService::ResetCursorAt(double samplesIntoBar, double samplesPerTick, int ticksPerBeat, int beatsPerBar)
{
    // The next tick at or after the place asked for; the one on this very sample counts.
    const auto next = static_cast<long long>(std::ceil(samplesIntoBar / samplesPerTick - 1.0e-9));
    double until = std::max(0.0, static_cast<double>(next) * samplesPerTick - samplesIntoBar);
    long long tick = next;

    // A tick due now that the old cursor played a moment ago (a re-phase onto where it already was).
    if (until < 1.0 && mSamplesSinceTick < kLoopChaseSamples)
    {
        ++tick;
        until += samplesPerTick;
    }

    const long long ticksPerBar = static_cast<long long>(ticksPerBeat) * beatsPerBar;
    const long long inBar = ((tick % ticksPerBar) + ticksPerBar) % ticksPerBar;
    mBeatIndex = static_cast<int>(inBar / ticksPerBeat);
    mTickIndex = static_cast<int>(inBar % ticksPerBeat);
    mSamplesUntilTick = until;
}

void MetronomeService::ResetCursor()
{
    mSamplesUntilTick = 0.0;
    mClickSamplesRemaining = 0;
    mClickPhase = 0.0;
    mBeatIndex = 0;
    mTickIndex = 0;
    mClickSamplePosition = 0;
    mTickVoice = ClickVoice::Low;
    mTickGain = 1.0f;
}
} // namespace guitarfx
