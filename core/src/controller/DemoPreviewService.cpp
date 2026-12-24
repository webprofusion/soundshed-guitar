#include "controller/DemoPreviewService.h"

#include "util/AudioDecoder.h"
#include "util/Base64.h"
#include "util/Wav.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cmath>
#include <mutex>
#include <utility>

namespace guitarfx
{
namespace
{
// Matches PracticeToolService's loop wrap (kCrossfadeSeconds there) — the two
// features loop the same way and should sound the same doing it.
constexpr double kPreviewCrossfadeSeconds = 0.008;
constexpr std::size_t kMaxPreviewCrossfadeFrames = 16384; // ~340ms @ 48kHz; safety ceiling
constexpr double kJumpFadeSeconds = 0.015;                // a moved start marker
/// A start that moved less than this is the same one, converted from another length.
constexpr double kSameStartSeconds = 0.001;
constexpr double kHalfPi = 1.5707963267948966;
} // namespace

std::shared_ptr<const DemoPreviewService::PreviewRegion> DemoPreviewService::BuildRegion(
    const std::shared_ptr<DemoAudioBuffer>& buffer, double startSec, double endSec, bool looping)
{
    if (!buffer || buffer->channelSamples.empty() || buffer->sampleRate <= 0.0)
    {
        return nullptr;
    }

    const std::size_t total = buffer->channelSamples[0].size();

    if (total == 0)
    {
        return nullptr;
    }

    // endSec <= 0 means "to the end of the clip", which is how a caller asks to
    // loop the whole thing without having to know its length.
    const double clipSec = static_cast<double>(total) / buffer->sampleRate;
    const double resolvedEndSec = endSec > 0.0 ? endSec : clipSec;

    if (!(resolvedEndSec > startSec))
    {
        return nullptr;
    }

    const auto toFrame = [&](double seconds) -> std::size_t {
        const double frame = std::max(0.0, seconds) * buffer->sampleRate;
        return static_cast<std::size_t>(std::min(frame, static_cast<double>(total)));
    };

    auto region = std::make_shared<PreviewRegion>();
    region->startFrame = std::min(toFrame(startSec), total - 1);
    region->endFrame = std::min(toFrame(resolvedEndSec), total);
    region->looping = looping;

    if (region->endFrame <= region->startFrame)
    {
        return nullptr;
    }

    if (!looping)
    {
        return region; // played once — no seam, so no crossfade to build
    }

    // The blend reads forward from both the seam and the loop start, so it can
    // only be as long as the shortest of: the nominal fade, what is left after
    // each of those two points, and the loop itself (a very short loop must not
    // crossfade over more than it plays).
    const std::size_t regionLength = region->endFrame - region->startFrame;
    const std::size_t nominal = static_cast<std::size_t>(std::max(1.0, buffer->sampleRate * kPreviewCrossfadeSeconds));
    const std::size_t fadeLength = std::min(
        {nominal, total - region->endFrame, total - region->startFrame, regionLength, kMaxPreviewCrossfadeFrames});

    if (fadeLength > 0)
    {
        const auto& ch0 = buffer->channelSamples[0];
        const auto& ch1 = buffer->channelSamples.size() > 1 ? buffer->channelSamples[1] : buffer->channelSamples[0];

        region->carryL.resize(fadeLength);
        region->carryR.resize(fadeLength);

        for (std::size_t i = 0; i < fadeLength; ++i)
        {
            const double t = (static_cast<double>(i) + 0.5) / static_cast<double>(fadeLength);
            const float fadeOut = static_cast<float>(std::cos(t * kHalfPi));
            const float fadeIn = static_cast<float>(std::sin(t * kHalfPi));
            region->carryL[i] = ch0[region->endFrame + i] * fadeOut + ch0[region->startFrame + i] * fadeIn;
            region->carryR[i] = ch1[region->endFrame + i] * fadeOut + ch1[region->startFrame + i] * fadeIn;
        }
    }

    return region;
}

DemoPreviewService::DemoPreviewService(IPluginHost& host, MultiPresetMixer& mixer, std::mutex& dspMutex,
                                       std::atomic<bool>& signalTestActive,
                                       std::function<void(const std::string&, const std::string&)> reportError,
                                       std::function<void(const std::string&)> sendMessage)
    : mHost(host), mPresetMixer(mixer), mDSPMutex(dspMutex), mSignalTestActive(signalTestActive),
      mReportError(std::move(reportError)), mSendMessage(std::move(sendMessage))
{
}

void DemoPreviewService::MixIntoInput(float** inputs, int numSamples)
{
    if (!mDemoAudioActive.load(std::memory_order_acquire))
    {
        return;
    }

    if (!inputs || !inputs[0] || numSamples <= 0)
    {
        return;
    }

    auto buf = std::atomic_load_explicit(&mDemoAudioBuffer, std::memory_order_acquire);

    if (!buf || buf->channels < 1)
    {
        return;
    }

    size_t cursor = mDemoAudioCursor.load(std::memory_order_relaxed);
    const size_t totalSamples = buf->channelSamples[0].size();
    const auto& ch0 = buf->channelSamples[0];
    const auto& ch1 = (buf->channels > 1) ? buf->channelSamples[1] : buf->channelSamples[0];

    auto region = std::atomic_load_explicit(&mPreviewRegion, std::memory_order_acquire);
    const bool looping = region && region->looping;
    const size_t regionEnd = region ? std::min(region->endFrame, totalSamples) : totalSamples;

    // On a mono bus the host hands us a null right pointer — see how
    // PluginProcessorAdapter::processBlock builds `inputs` — so every write here
    // has to survive one. Fold the clip down rather than drop its right channel,
    // or a riff panned right would preview as silence; when the clip is itself
    // mono `ch1` aliases `ch0`, which makes the average exact and leaves the
    // level alone. The branch is hoisted out of the per-sample loop.
    float* const left = inputs[0];
    float* const right = inputs[1];
    const float targetGain = mTargetGain.load(std::memory_order_relaxed);
    // ~5ms ramp (or immediate when already settled) so live volume drags never click.
    const float gainStep = (buf->sampleRate > 0.0) ? static_cast<float>(1.0 / (0.005 * buf->sampleRate)) : 0.005f;
    float& currentGain = mCurrentGain;

    const auto mixRun = [left, right, targetGain, gainStep, &currentGain](int at, const float* l, const float* r,
                                                                          size_t count) {
        const bool settled = std::abs(currentGain - targetGain) < 1e-6f;

        if (settled)
        {
            const float g = targetGain;

            if (g <= 0.0f)
            {
                return;
            }

            if (right)
            {
                for (size_t n = 0; n < count; ++n)
                {
                    left[at + static_cast<int>(n)] += l[n] * g;
                    right[at + static_cast<int>(n)] += r[n] * g;
                }

                return;
            }

            for (size_t n = 0; n < count; ++n)
            {
                left[at + static_cast<int>(n)] += 0.5f * (l[n] + r[n]) * g;
            }

            return;
        }

        if (right)
        {
            for (size_t n = 0; n < count; ++n)
            {
                const float diff = targetGain - currentGain;
                currentGain =
                    std::abs(diff) <= gainStep ? targetGain : currentGain + (diff > 0.0f ? gainStep : -gainStep);
                left[at + static_cast<int>(n)] += l[n] * currentGain;
                right[at + static_cast<int>(n)] += r[n] * currentGain;
            }

            return;
        }

        for (size_t n = 0; n < count; ++n)
        {
            const float diff = targetGain - currentGain;
            currentGain = std::abs(diff) <= gainStep ? targetGain : currentGain + (diff > 0.0f ? gainStep : -gainStep);
            left[at + static_cast<int>(n)] += 0.5f * (l[n] + r[n]) * currentGain;
        }
    };

    // Waiting for the bar line: nothing yet, then the clip from the frame the line falls on.
    const auto waited = static_cast<int>(std::min(mStartDelay, static_cast<std::size_t>(numSamples)));
    mStartDelay -= static_cast<std::size_t>(waited);
    int i = waited;

    while (i < numSamples)
    {
        if (mJumpPos < mJumpL.size())
        {
            const size_t take = std::min(mJumpL.size() - mJumpPos, static_cast<size_t>(numSamples - i));
            mixRun(i, mJumpL.data() + mJumpPos, mJumpR.data() + mJumpPos, take);
            mJumpPos += take;
            i += static_cast<int>(take);
            continue;
        }

        // Play out the wrap crossfade first when one is in flight. It was
        // computed on the message thread; here it is only a copy.
        if (looping && mCarryPos < region->carryL.size())
        {
            const size_t take = std::min(region->carryL.size() - mCarryPos, static_cast<size_t>(numSamples - i));

            mixRun(i, region->carryL.data() + mCarryPos, region->carryR.data() + mCarryPos, take);

            mCarryPos += take;
            i += static_cast<int>(take);
            continue;
        }

        if (cursor >= regionEnd || cursor >= totalSamples)
        {
            if (!looping)
            {
                break;
            }

            // Wrap: emit the crossfade, then resume just past the frames it
            // already covered so the seam is not played twice.
            mCarryPos = 0;
            cursor = region->carryL.empty() ? region->startFrame // no room for a fade — hard cut
                                            : region->startFrame + region->carryL.size();

            continue;
        }

        const size_t run = std::min(regionEnd - cursor, static_cast<size_t>(numSamples - i));

        mixRun(i, ch0.data() + cursor, ch1.data() + cursor, run);

        cursor += run;
        i += static_cast<int>(run);
    }

    mDemoAudioCursor.store(cursor, std::memory_order_relaxed);

    // A looping preview never completes on its own — it runs until the UI stops
    // it, which is the whole point of looping in the engine. A one-shot finishes
    // at the end of its *region*, which is the end of the clip only when no
    // region is set: a trimmed preview that waited for the clip end would go
    // silent and then never report completion.
    if (!looping && cursor >= regionEnd)
    {
        mDemoAudioActive.store(false, std::memory_order_release);
    }
}

bool DemoPreviewService::SetPreviewRegion(double startSec, double endSec, bool looping)
{
    auto buffer = std::atomic_load_explicit(&mDemoAudioBuffer, std::memory_order_acquire);

    if (!buffer || buffer->channelSamples.empty())
    {
        return false;
    }

    auto region = BuildRegion(buffer, startSec, endSec, looping);
    const auto previous = std::atomic_load_explicit(&mPreviewRegion, std::memory_order_acquire);
    const auto& left = buffer->channelSamples.front();
    const auto& right = buffer->channelSamples.size() > 1 ? buffer->channelSamples[1] : left;
    const std::size_t start = region ? region->startFrame : 0;
    const std::size_t end = region ? region->endFrame : left.size();
    const double moved =
        std::abs(static_cast<double>(start) - (previous ? static_cast<double>(previous->startFrame) : 0.0));
    const bool jump =
        moved > kSameStartSeconds * buffer->sampleRate && mDemoAudioActive.load(std::memory_order_acquire);
    // Allocated ahead of the lock, and the old ones freed after it.
    const std::size_t fade =
        jump ? std::min(end - start, static_cast<std::size_t>(kJumpFadeSeconds * buffer->sampleRate)) : 0;
    std::vector<float> jumpL(fade), jumpR(fade);

    // Taking the DSP lock keeps the swap off the audio thread's toes for the
    // same reason StartPreview does; the audio thread itself still only does an
    // atomic load and never blocks.
    std::lock_guard<std::mutex> lock(mDSPMutex);
    // The new region's crossfade is not in flight: left where the old one's was, a Repeat
    // switched on mid-play put the new seam into the next block.
    mCarryPos = region ? region->carryL.size() : 0;
    std::atomic_store_explicit(&mPreviewRegion, region, std::memory_order_release);

    if (jump)
    {
        const std::size_t from = mDemoAudioCursor.load(std::memory_order_relaxed);

        for (std::size_t n = 0; n < fade; ++n)
        {
            const double t = (static_cast<double>(n) + 0.5) / static_cast<double>(fade);
            const float fadeOut = from + n < left.size() ? static_cast<float>(std::cos(t * kHalfPi)) : 0.0f;
            const float fadeIn = static_cast<float>(std::sin(t * kHalfPi));
            const std::size_t old = std::min(from + n, left.size() - 1);
            jumpL[n] = left[old] * fadeOut + left[start + n] * fadeIn;
            jumpR[n] = right[old] * fadeOut + right[start + n] * fadeIn;
        }

        mJumpL.swap(jumpL);
        mJumpR.swap(jumpR);
        mJumpPos = 0;
        mDemoAudioCursor.store(start + fade, std::memory_order_release);
    }

    return jump;
}

bool DemoPreviewService::SetPreviewRegionByRatio(double startRatio, double endRatio, bool looping)
{
    auto buffer = std::atomic_load_explicit(&mDemoAudioBuffer, std::memory_order_acquire);

    if (!buffer || buffer->channelSamples.empty() || buffer->sampleRate <= 0.0)
    {
        return false;
    }

    const double totalSec = static_cast<double>(buffer->channelSamples[0].size()) / buffer->sampleRate;

    if (totalSec <= 0.0)
    {
        return false;
    }

    const double clampedStart = std::clamp(startRatio, 0.0, 1.0);
    const double clampedEnd = std::clamp(endRatio, 0.0, 1.0);
    return SetPreviewRegion(clampedStart * totalSec, clampedEnd * totalSec, looping);
}

void DemoPreviewService::StartPreview(const nlohmann::json& payload)
{
    if (mSignalTestActive.load(std::memory_order_acquire))
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.signalPathTestIsCurrently"));
        return;
    }

    const auto audioIter = payload.find("audio");

    if (audioIter == payload.end() || !audioIter->is_object())
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.audioPayloadIsMissing"));
        return;
    }

    const std::string dataEncoded = audioIter->value("data", "");

    if (dataEncoded.empty())
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.audioPayloadDidNotInclude"));
        return;
    }

    const auto decodedBytes = util::DecodeBase64(dataEncoded);

    if (decodedBytes.empty())
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.unableToDecodeAudioData"));
        return;
    }

    const auto id = audioIter->value("id", "");
    const auto regionIter = payload.find("region");
    const nlohmann::json* region = regionIter != payload.end() && regionIter->is_object() ? &*regionIter : nullptr;
    StartDecodedPreview(decodedBytes, id, audioIter->value("title", id), region, false);
}

void DemoPreviewService::StartPreviewFromBytes(const std::vector<std::uint8_t>& bytes, const std::string& id,
                                               const std::string& title, bool loop)
{
    if (mSignalTestActive.load(std::memory_order_acquire))
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.signalPathTestIsCurrently"));
        return;
    }

    StartDecodedPreview(bytes, id, title, nullptr, loop);
}

void DemoPreviewService::StartDecodedPreview(const std::vector<std::uint8_t>& decodedBytes, const std::string& id,
                                             const std::string& title, const nlohmann::json* regionJson, bool loopWhole)
{
    auto wavData = util::DecodeAudioBytes(decodedBytes);

    if (!wavData)
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.unsupportedAudioFormatExpectedWav"));
        return;
    }

    // Legacy mono takes captured into 2-channel WAVs with one silent/crosstalk side (and
    // identical dual-mono takes) collapse to 1 channel so preview plays centered on both sides
    // without forcing the mixer into stereo override.
    util::CollapseMonoStereoWav(*wavData);

    const double hostSampleRate = mHost.GetSampleRate();
    const double targetSampleRate = hostSampleRate > 0.0 ? hostSampleRate : wavData->sampleRate;

    if (targetSampleRate <= 0.0)
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.targetSampleRateIsInvalid"));
        return;
    }

    auto resampled = util::ConvertToSampleRate(*wavData, targetSampleRate);

    if (resampled.empty() || resampled.front().empty())
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.audioBufferIsEmpty"));
        return;
    }

    std::size_t minFrames = resampled.front().size();

    for (const auto& channel : resampled)
    {
        if (channel.empty())
        {
            mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.audioBufferIsEmpty"));
            return;
        }

        minFrames = std::min(minFrames, channel.size());
    }

    if (minFrames == 0)
    {
        mReportError(Tr("engine.demoPreviewUnavailable"), Tr("engine.audioBufferIsEmpty"));
        return;
    }

    for (auto& channel : resampled)
    {
        if (channel.size() > minFrames)
        {
            channel.resize(minFrames);
        }
    }

    auto buffer = std::make_shared<DemoAudioBuffer>();
    buffer->id = id;
    buffer->title = title.empty() ? id : title;
    buffer->sampleRate = targetSampleRate;
    buffer->channels = static_cast<int>(resampled.size());
    buffer->channelSamples = std::move(resampled);

    // An optional sub-range. Absent (the demo/preset previews) means the whole
    // clip plays once and completes, exactly as before.
    std::shared_ptr<const PreviewRegion> region;

    if (regionJson != nullptr)
    {
        region = BuildRegion(buffer, regionJson->value("startSec", 0.0), regionJson->value("endSec", 0.0),
                             regionJson->value("looping", false));
    }
    else if (loopWhole)
    {
        // Repeat is the whole clip as a looping region: the engine wraps it in place, so the
        // clip goes round without the gap a restart after "previewComplete" left.
        region = BuildRegion(buffer, 0.0, static_cast<double>(minFrames) / targetSampleRate, true);
    }

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        mDemoAudioCursor.store(region ? region->startFrame : 0, std::memory_order_release);
        // Past the carry: the wrap crossfade is for the seam, and a preview that opened with
        // it smeared the end of the loop over its start and then played that start again.
        mCarryPos = region ? region->carryL.size() : 0;
        mJumpPos = mJumpL.size();
        mStartDelay = 0;
        mTargetGain.store(1.0f, std::memory_order_relaxed);
        mCurrentGain = 1.0f;
        std::atomic_store_explicit(&mPreviewRegion, region, std::memory_order_release);
        std::atomic_store_explicit(&mDemoAudioBuffer, buffer, std::memory_order_release);
        mPresetMixer.SetStereoDemoOverride(buffer->channels >= 2);
        mExcludeFromTuner.store(false, std::memory_order_release);
        mDemoAudioActive.store(true, std::memory_order_release);
    }

    nlohmann::json startMsg;
    startMsg["type"] = "previewStarted";
    startMsg["id"] = buffer->id;
    startMsg["title"] = buffer->title;
    mSendMessage(startMsg.dump());
}

double DemoPreviewService::StartPreviewFromSamples(std::vector<float> samples, double sampleRate, const std::string& id,
                                                   const std::string& title, bool announce,
                                                   const TransportClock* barClock, float gain, bool excludeFromTuner)
{
    if (samples.empty() || sampleRate <= 0.0)
    {
        return 0.0;
    }

    const float clampedGain = std::clamp(gain, 0.0f, 2.0f);

    const bool waits = barClock != nullptr && barClock->running.load(std::memory_order_relaxed) &&
                       barClock->samplesPerBar.load(std::memory_order_relaxed) > 0.0;

    // Cut dead, what was playing would click, and a high-gain preset makes a loud thing of a click.
    const auto previous = std::atomic_load_explicit(&mDemoAudioBuffer, std::memory_order_acquire);
    const bool interrupting = previous && mDemoAudioActive.load(std::memory_order_acquire);

    // Not under a start that waits: the old sound's tail would come out late, on the bar line.
    if (interrupting && previous->channels > 0 && !waits)
    {
        constexpr double kFadeSeconds = 0.015;
        const auto& left = previous->channelSamples[0];
        const std::size_t cursor = mDemoAudioCursor.load(std::memory_order_relaxed);
        const std::size_t fade = std::min(samples.size(), static_cast<std::size_t>(kFadeSeconds * sampleRate));

        for (std::size_t n = 0; n < fade && cursor + n < left.size(); ++n)
        {
            samples[n] += left[cursor + n] * (1.0f - static_cast<float>(n) / static_cast<float>(fade));
        }
    }

    auto buffer = std::make_shared<DemoAudioBuffer>();
    buffer->id = id;
    buffer->title = title.empty() ? id : title;
    buffer->sampleRate = sampleRate;
    buffer->channels = 1;
    buffer->announce = announce;
    buffer->channelSamples.push_back(std::move(samples));

    std::size_t delay = 0;

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);

        if (waits)
        {
            // Between blocks the clock says where in the bar the next one starts, which is where
            // this clip's first frame would otherwise fall.
            const double bar = barClock->samplesPerBar.load(std::memory_order_relaxed);
            const double into = barClock->samplesSinceBar.load(std::memory_order_relaxed);
            delay = into >= 1.0 && into < bar ? static_cast<std::size_t>(std::llround(bar - into)) : 0;
        }

        mStartDelay = delay;
        mTargetGain.store(clampedGain, std::memory_order_relaxed);
        mCurrentGain = clampedGain;
        mDemoAudioCursor.store(0, std::memory_order_release);
        mCarryPos = 0;
        mJumpPos = mJumpL.size();
        std::atomic_store_explicit(&mPreviewRegion, std::shared_ptr<const PreviewRegion>{}, std::memory_order_release);
        std::atomic_store_explicit(&mDemoAudioBuffer, buffer, std::memory_order_release);
        mPresetMixer.SetStereoDemoOverride(false);
        mExcludeFromTuner.store(excludeFromTuner, std::memory_order_release);
        mDemoAudioActive.store(true, std::memory_order_release);
    }

    // Replaced, the old one never reaches OnIdle, so its listeners must hear it ended here.
    if (interrupting && previous->announce)
    {
        nlohmann::json stopped;
        stopped["type"] = "previewStopped";
        stopped["id"] = previous->id;
        stopped["title"] = previous->title;
        mSendMessage(stopped.dump());
    }

    if (announce)
    {
        nlohmann::json started;
        started["type"] = "previewStarted";
        started["id"] = buffer->id;
        started["title"] = buffer->title;
        mSendMessage(started.dump());
    }

    return static_cast<double>(delay) / sampleRate;
}

void DemoPreviewService::SetPlaybackGain(float gain)
{
    mTargetGain.store(std::clamp(gain, 0.0f, 2.0f), std::memory_order_relaxed);
}

void DemoPreviewService::StopPreview()
{
    mDemoAudioActive.store(false, std::memory_order_release);
    mExcludeFromTuner.store(false, std::memory_order_release);
    std::atomic_store_explicit(&mPreviewRegion, std::shared_ptr<const PreviewRegion>{}, std::memory_order_release);
    auto stopped =
        std::atomic_exchange_explicit(&mDemoAudioBuffer, std::shared_ptr<DemoAudioBuffer>{}, std::memory_order_acq_rel);

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        mPresetMixer.SetStereoDemoOverride(false);
    }
    nlohmann::json msg;
    msg["type"] = "previewStopped";

    if (stopped)
    {
        msg["id"] = stopped->id;
        msg["title"] = stopped->title;
    }

    mSendMessage(msg.dump());
}

void DemoPreviewService::OnIdle()
{
    auto demoBuffer = std::atomic_load_explicit(&mDemoAudioBuffer, std::memory_order_acquire);

    if (!demoBuffer || mDemoAudioActive.load(std::memory_order_acquire))
    {
        return;
    }

    if (demoBuffer->announce)
    {
        nlohmann::json msg;
        msg["type"] = "previewComplete";
        msg["id"] = demoBuffer->id;
        msg["title"] = demoBuffer->title;
        mSendMessage(msg.dump());
    }

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        mPresetMixer.SetStereoDemoOverride(false);
    }

    std::atomic_store_explicit(&mDemoAudioBuffer, std::shared_ptr<DemoAudioBuffer>{}, std::memory_order_release);
}

bool DemoPreviewService::IsPreviewActive() const
{
    return mDemoAudioActive.load(std::memory_order_acquire);
}

bool DemoPreviewService::IsExcludedFromTuner() const noexcept
{
    return mExcludeFromTuner.load(std::memory_order_acquire);
}
} // namespace guitarfx
