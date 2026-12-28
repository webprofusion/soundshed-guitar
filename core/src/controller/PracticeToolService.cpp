// PracticeToolService.cpp — lifecycle, file loading, transport, and the
// audio-thread mix. The background render thread's half of the class lives in
// PracticeToolServiceRender.cpp; the two share only what
// internal/PracticeToolSupport.h holds.

#include "controller/PracticeToolService.h"

#include "controller/internal/OfflineRenderSupport.h"
#include "controller/internal/PracticeToolSupport.h"
#include "util/AudioDecoder.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"
#include "util/Sha256.h"
#include "util/Wav.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <filesystem>
#include <limits>
#include <utility>

namespace guitarfx
{
using namespace controller_detail;

namespace
{
constexpr double kMinPitchSemitones = -12.0;
constexpr double kMaxPitchSemitones = 12.0;

// Per-channel peaks (not combined) so the UI can draw a real stereo (two-lane
// L/R) waveform instead of a single collapsed trace: the shared two-channel
// helper, handed the same channel twice.
[[nodiscard]] nlohmann::json BuildChannelPeaks(const std::vector<float>& channel, std::size_t bins)
{
    return BuildWaveformPeaks(channel, channel, bins);
}

[[nodiscard]] std::vector<float> BuildStemPeakBins(const std::vector<float>& left, const std::vector<float>& right,
                                                   std::size_t bins)
{
    const std::size_t total = std::max(left.size(), right.size());

    if (total == 0 || bins == 0)
    {
        return {};
    }

    std::vector<float> out(bins, 0.0f);

    for (std::size_t b = 0; b < bins; ++b)
    {
        const std::size_t start = (b * total) / bins;
        const std::size_t end = std::max(start + 1, ((b + 1) * total) / bins);
        float peak = 0.0f;

        for (std::size_t i = start; i < end && i < total; ++i)
        {
            const float l = i < left.size() ? std::abs(left[i]) : 0.0f;
            const float r = i < right.size() ? std::abs(right[i]) : 0.0f;
            peak = std::max(peak, std::max(l, r));
        }

        out[b] = std::clamp(peak, 0.0f, 1.0f);
    }

    return out;
}
} // namespace

PracticeToolService::PracticeToolService(IPluginHost& host, std::mutex& dspMutex,
                                         std::function<void(const std::string&, const std::string&)> reportError,
                                         std::function<void(const std::string&)> sendMessage)
    : mHost(host), mDSPMutex(dspMutex), mReportError(std::move(reportError)), mSendMessage(std::move(sendMessage))
{
    for (int i = 0; i < kStemCount; ++i)
    {
        mStemGain[static_cast<std::size_t>(i)].store(1.0f, std::memory_order_relaxed);
        mStemMute[static_cast<std::size_t>(i)].store(false, std::memory_order_relaxed);
        mStemSolo[static_cast<std::size_t>(i)].store(false, std::memory_order_relaxed);
    }
}

PracticeToolService::~PracticeToolService()
{
    Shutdown();
}

void PracticeToolService::Prepare(double sampleRate, int maxBlockSize)
{
    mSampleRate.store(sampleRate, std::memory_order_release);
    mMaxBlockSize = std::max(maxBlockSize, 0);
    mPopScratch.assign(static_cast<std::size_t>(std::max(mMaxBlockSize, 1)), StereoFrame{});
    mEqScratchL.assign(mPopScratch.size(), 0.0f);
    mEqScratchR.assign(mPopScratch.size(), 0.0f);
    mEq.Prepare(sampleRate, std::max(mMaxBlockSize, 1));

    if (!mOutputRing)
    {
        // Sized once, generously, and never resized afterward: the render
        // thread (producer) and audio thread (consumer) both hold a raw
        // pointer/reference into this ring for the service's whole lifetime,
        // so recreating it while either thread might be mid-access would be
        // unsafe. ~1.5s at the prepared rate comfortably covers the plan's
        // 500ms-1s lookahead target even after rounding up to a power of two;
        // a later sample-rate change is absorbed by the render thread
        // reconfiguring signalsmith-stretch in place, not by resizing this.
        const double sizingRate = sampleRate > 0.0 ? sampleRate : 48000.0;
        const std::size_t framesForLookahead = static_cast<std::size_t>(sizingRate * 1.5);
        mOutputRing =
            std::make_unique<util::SpscRingBuffer<StereoFrame>>(std::max<std::size_t>(framesForLookahead, 4096));
    }

    if (!mRenderThreadRunning.exchange(true, std::memory_order_acq_rel))
    {
        mRenderThreadQuit.store(false, std::memory_order_release);
        mRenderThread = std::thread([this]() { RenderThreadLoop(); });
    }

    FollowSampleRate(sampleRate);

    // Force the render thread to re-check the sample rate / reconfigure
    // signalsmith-stretch even if nothing else changed.
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
}

void PracticeToolService::FollowSampleRate(double sampleRate)
{
    auto buffer = std::atomic_load_explicit(&mBuffer, std::memory_order_acquire);

    if (!buffer || sampleRate <= 0.0 || buffer->sampleRate <= 0.0 || buffer->sampleRate == sampleRate)
    {
        return;
    }

    // The track was resampled to the host rate as it was loaded, so at a new rate (a device
    // switched, a project at another rate) it played at the wrong speed and pitch, and a loop
    // set in seconds landed elsewhere. Resampled again here; the position and the loop follow
    // it as times. Prepare() is called with the controller's DSP lock already held, so nothing
    // here may take mDSPMutex: a same-thread relock of std::mutex hangs on libc++ and libstdc++
    // (MSVC happens to let the owning thread through).
    util::DecodedWav source;
    source.sampleRate = buffer->sampleRate;
    source.channels = buffer->channels;
    source.channelSamples.reserve(buffer->channelSamples.size());

    for (const auto& channel : buffer->channelSamples)
    {
        source.channelSamples.emplace_back(channel.begin(), channel.end());
    }

    auto resampled = util::ConvertToSampleRate(source, sampleRate);

    if (resampled.empty() || resampled.front().empty())
    {
        return;
    }

    std::size_t minFrames = resampled.front().size();

    for (const auto& channel : resampled)
    {
        minFrames = std::min(minFrames, channel.size());
    }

    if (minFrames == 0)
    {
        return;
    }

    for (auto& channel : resampled)
    {
        channel.resize(minFrames);
    }

    auto converted = std::make_shared<TrackBuffer>();
    converted->path = buffer->path;
    converted->title = buffer->title;
    converted->contentHashHex = buffer->contentHashHex;
    converted->sampleRate = sampleRate;
    converted->channels = static_cast<int>(resampled.size());
    converted->totalFrames = minFrames;
    converted->channelSamples = std::move(resampled);

    const double ratio = sampleRate / buffer->sampleRate;
    std::shared_ptr<ActiveLoopBounds> loop;

    if (const auto current = std::atomic_load_explicit(&mActiveLoop, std::memory_order_acquire))
    {
        loop = std::make_shared<ActiveLoopBounds>();
        loop->startFrame = std::min(
            static_cast<std::size_t>(std::llround(static_cast<double>(current->startFrame) * ratio)), minFrames - 1);
        loop->endFrame =
            std::min(static_cast<std::size_t>(std::llround(static_cast<double>(current->endFrame) * ratio)), minFrames);
    }

    const double positionSec =
        static_cast<double>(mReadCursorFrames.load(std::memory_order_relaxed)) / buffer->sampleRate;

    std::atomic_store_explicit(&mBuffer, converted, std::memory_order_release);
    std::atomic_store_explicit(&mActiveLoop, loop, std::memory_order_release);
    mBufferSampleRate.store(sampleRate, std::memory_order_release);
    mBufferTotalFrames.store(minFrames, std::memory_order_release);
    mLoopStartFrame.store(loop ? loop->startFrame : 0, std::memory_order_release);
    mLoopEndFrame.store(loop ? loop->endFrame : 0, std::memory_order_release);
    // Drop rate-mismatched stems (if cached on disk, user can re-load instantly).
    std::atomic_store_explicit(&mStems, std::shared_ptr<SeparatedStems>{}, std::memory_order_release);

    // A separation still running sets the status itself when it finds the track replaced.
    if (int ready = static_cast<int>(StemStatus::Ready);
        mStemStatus.compare_exchange_strong(ready, static_cast<int>(StemStatus::Idle), std::memory_order_acq_rel))
    {
        mStemPeaksPending.store(false, std::memory_order_release);
        mStemStateDirty.store(true, std::memory_order_release);
    }

    mEq.Reset();

    // The render thread takes the new buffer as a jump to where playback was, at the new rate.
    mPendingSeekSeconds.store(positionSec, std::memory_order_relaxed);
    mSeekPending.store(true, std::memory_order_release);
}

void PracticeToolService::Shutdown()
{
    CancelStemSeparation();

    if (mStemThread.joinable())
    {
        mStemThread.join();
    }

    mRenderThreadQuit.store(true, std::memory_order_release);
    mRenderWake.notify_all();

    if (mRenderThread.joinable())
    {
        mRenderThread.join();
    }

    mRenderThreadRunning.store(false, std::memory_order_release);
}

void PracticeToolService::LoadFile(const std::string& path)
{
    const auto bytes = util::ReadFileBytes(util::PathFromUtf8(path));

    if (bytes.empty())
    {
        mReportError(Tr("engine.unableToLoadAudioFile"), Tr("engine.fileIsEmptyOrCould", {{"path", path}}));
        return;
    }

    LoadDecodedBytes(bytes, path);
}

void PracticeToolService::LoadFileFromBytes(const std::vector<std::uint8_t>& bytes, const std::string& displayName)
{
    if (bytes.empty())
    {
        mReportError(Tr("engine.unableToLoadAudioFile"), Tr("engine.droppedFileWasEmpty", {{"name", displayName}}));
        return;
    }

    LoadDecodedBytes(bytes, displayName);
}

void PracticeToolService::LoadDecodedBytes(const std::vector<std::uint8_t>& bytes, const std::string& displayPath)
{
    const auto decoded = util::DecodeAudioBytes(bytes);

    if (!decoded)
    {
        mReportError(Tr("engine.unableToLoadAudioFile"),
                     Tr("engine.unsupportedAudioFormatExpectedWavAiff", {{"path", displayPath}}));
        return;
    }

    const double hostSampleRate = mSampleRate.load(std::memory_order_acquire);
    const double targetSampleRate = hostSampleRate > 0.0 ? hostSampleRate : decoded->sampleRate;

    if (targetSampleRate <= 0.0)
    {
        mReportError(Tr("engine.unableToLoadAudioFile"), Tr("engine.targetSampleRateIsInvalid"));
        return;
    }

    auto resampled = util::ConvertToSampleRate(*decoded, targetSampleRate);

    if (resampled.empty() || resampled.front().empty())
    {
        mReportError(Tr("engine.unableToLoadAudioFile"),
                     Tr("engine.decodedAudioBufferIsEmpty", {{"path", displayPath}}));
        return;
    }

    std::size_t minFrames = resampled.front().size();

    for (const auto& channel : resampled)
    {
        if (channel.empty())
        {
            mReportError(Tr("engine.unableToLoadAudioFile"),
                         Tr("engine.decodedAudioBufferIsEmpty", {{"path", displayPath}}));
            return;
        }

        minFrames = std::min(minFrames, channel.size());
    }

    if (minFrames == 0)
    {
        mReportError(Tr("engine.unableToLoadAudioFile"),
                     Tr("engine.decodedAudioBufferIsEmpty", {{"path", displayPath}}));
        return;
    }

    for (auto& channel : resampled)
    {
        if (channel.size() > minFrames)
        {
            channel.resize(minFrames);
        }
    }

    // Peaks are built from the pre-move samples (BuildChannelPeaks only
    // reads, so this is just a plain pass over the vectors we're about to
    // move into the TrackBuffer). Mono files get identical L/R peaks so the
    // UI's two-lane renderer works unconditionally.
    const auto peaksJsonL = BuildChannelPeaks(resampled[0], 256);
    const auto peaksJsonR = BuildChannelPeaks(resampled.size() > 1 ? resampled[1] : resampled[0], 256);

    auto buffer = std::make_shared<TrackBuffer>();
    buffer->path = displayPath;
    // UTF-8, not path::string(): that is the ANSI code page on Windows, which the JSON
    // serialiser rejects ("Beyoncé") or cannot even convert to (a Japanese title).
    buffer->title = util::PathToUtf8(util::PathFromUtf8(displayPath).filename());
    buffer->contentHashHex = util::Sha256Hex(bytes);
    buffer->sampleRate = targetSampleRate;
    buffer->channels = static_cast<int>(resampled.size());
    buffer->totalFrames = minFrames;
    buffer->channelSamples = std::move(resampled);

    // Cancel any previous stem separation job before swapping the track.
    CancelStemSeparation();

    if (mStemThread.joinable())
    {
        mStemThread.join();
    }

    std::atomic_store_explicit(&mStems, std::shared_ptr<SeparatedStems>{}, std::memory_order_release);

    for (int i = 0; i < kStemCount; ++i)
    {
        mStemGain[static_cast<std::size_t>(i)].store(1.0f, std::memory_order_relaxed);
        mStemMute[static_cast<std::size_t>(i)].store(false, std::memory_order_relaxed);
        mStemSolo[static_cast<std::size_t>(i)].store(false, std::memory_order_relaxed);
    }

    mStemStatus.store(static_cast<int>(StemStatus::Idle), std::memory_order_release);
    mStemProgress.store(0.0f, std::memory_order_relaxed);
    mStemCachedAvailable.store(StemSeparator::HasCachedStems(mHost.GetUserDataPath(), buffer->contentHashHex),
                               std::memory_order_release);
    {
        std::lock_guard<std::mutex> uiLock(mStemUiMutex);
        mStemStage.clear();
        mStemError.clear();

        for (auto& peaks : mStemPeaks)
        {
            peaks.clear();
        }
    }
    mStemPeaksPending.store(false, std::memory_order_release);

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        std::atomic_store_explicit(&mBuffer, buffer, std::memory_order_release);
        mEq.Reset(); // a whole new track is the discontinuity the delay lines must not carry across
    }

    mBufferSampleRate.store(targetSampleRate, std::memory_order_release);
    mBufferTotalFrames.store(minFrames, std::memory_order_release);
    mLoopStartFrame.store(0, std::memory_order_release);
    mLoopEndFrame.store(0, std::memory_order_release);

    std::atomic_store_explicit(&mActiveLoop, std::shared_ptr<ActiveLoopBounds>{}, std::memory_order_release);
    mLoopingEnabled.store(false, std::memory_order_relaxed);
    mReadCursorFrames.store(0, std::memory_order_relaxed);
    mPendingSeekSeconds.store(0.0, std::memory_order_relaxed);
    mSeekPending.store(true, std::memory_order_release); // render thread starts this fresh file at 0
    mState.store(static_cast<int>(PlaybackState::Stopped), std::memory_order_release);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();

    // Quick offline beat/BPM/time-signature analysis on the loaded track for Smart Metronome.
    const auto& chL = buffer->channelSamples[0];
    const auto& chR = buffer->channelSamples.size() > 1 ? buffer->channelSamples[1] : buffer->channelSamples[0];
    const BeatGridAnalysis grid = BeatGridAnalyzer::Analyze(chL, chR, targetSampleRate, false);
    mBeatGridValid.store(grid.valid, std::memory_order_release);

    if (grid.valid)
    {
        mGridBpm.store(grid.bpm, std::memory_order_release);
        mGridTimeSigNum.store(grid.timeSigNum, std::memory_order_release);
        mGridTimeSigDen.store(grid.timeSigDen, std::memory_order_release);
        mGridOffsetSec.store(grid.firstDownbeatSec, std::memory_order_release);
        mGridConfidence.store(grid.confidence, std::memory_order_release);
        mGridFromDrums.store(false, std::memory_order_release);

        if (mSmartMetronomeEnabled.load(std::memory_order_relaxed))
        {
            ApplyMetronomeSyncNow();
        }
    }

    const double durationSec =
        buffer->sampleRate > 0.0 ? static_cast<double>(buffer->totalFrames) / buffer->sampleRate : 0.0;

    nlohmann::json msg;
    msg["type"] = "practiceToolFileLoaded";
    msg["path"] = displayPath;
    msg["title"] = buffer->title;
    msg["durationSec"] = durationSec;
    msg["waveformPeaksL"] = peaksJsonL;
    msg["waveformPeaksR"] = peaksJsonR;
    mSendMessage(msg.dump());

    SendTransportStateToUI();
    SendStemsStateToUI();
    SendSmartMetronomeStateToUI();
}

void PracticeToolService::Play()
{
    if (!std::atomic_load_explicit(&mBuffer, std::memory_order_acquire))
    {
        return;
    }

    mState.store(static_cast<int>(PlaybackState::Playing), std::memory_order_release);
    mRenderWake.notify_all(); // wake the render thread immediately rather than waiting out its poll interval
    SendTransportStateToUI();
}

void PracticeToolService::Pause()
{
    mState.store(static_cast<int>(PlaybackState::Paused), std::memory_order_release);
    mRenderWake.notify_all();
    SendTransportStateToUI();
}

void PracticeToolService::Stop()
{
    // Stop rewinds to the top of whatever is playing: the loop when one is
    // on, otherwise the track. Rewinding to 0 under a loop left the next Play
    // running through everything before the loop to reach it.
    double rewindToSec = 0.0;
    auto buffer = std::atomic_load_explicit(&mBuffer, std::memory_order_acquire);
    auto loop = std::atomic_load_explicit(&mActiveLoop, std::memory_order_acquire);

    if (buffer && buffer->sampleRate > 0.0 && loop && mLoopingEnabled.load(std::memory_order_relaxed))
    {
        rewindToSec = static_cast<double>(loop->startFrame) / buffer->sampleRate;
    }

    mState.store(static_cast<int>(PlaybackState::Stopped), std::memory_order_release);
    mPendingSeekSeconds.store(rewindToSec, std::memory_order_relaxed);
    mSeekPending.store(true, std::memory_order_release);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
    SendTransportStateToUI();
}

void PracticeToolService::SeekSeconds(double seconds)
{
    mPendingSeekSeconds.store(std::max(0.0, seconds), std::memory_order_relaxed);
    mSeekPending.store(true, std::memory_order_release);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
}

void PracticeToolService::SetSpeed(double ratio)
{
    mSpeed.store(std::clamp(ratio, kPracticeToolMinSpeed, kPracticeToolMaxSpeed), std::memory_order_relaxed);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();

    if (mSmartMetronomeEnabled.load(std::memory_order_relaxed))
    {
        ApplyMetronomeSyncNow();
        SendSmartMetronomeStateToUI();
    }
}

void PracticeToolService::SetPitchSemitones(double semitones)
{
    mPitchSemitones.store(std::clamp(semitones, kMinPitchSemitones, kMaxPitchSemitones), std::memory_order_relaxed);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
}

void PracticeToolService::SetGain(double linearGain)
{
    // Deliberately does NOT bump mParamGeneration / flush the ring: gain is
    // applied at mix time on the audio thread (RenderPostChain), so a
    // volume-slider drag is instant rather than lagging by a whole ring
    // buffer's worth of already-rendered lookahead.
    mGain.store(std::max(0.0, linearGain), std::memory_order_relaxed);
}

void PracticeToolService::SetBalance(double balance)
{
    // Same rationale as SetGain: applied directly at mix time, no flush.
    mBalance.store(std::clamp(balance, -1.0, 1.0), std::memory_order_relaxed);
}

void PracticeToolService::SetLoopRegion(double startSec, double endSec, bool restart)
{
    auto buffer = std::atomic_load_explicit(&mBuffer, std::memory_order_acquire);
    // The track's own rate, which is what the render thread counts its frames in.
    const double sr =
        buffer && buffer->sampleRate > 0.0 ? buffer->sampleRate : mSampleRate.load(std::memory_order_relaxed);

    auto bounds = std::make_shared<ActiveLoopBounds>();
    bounds->startFrame = PracticeToolSecondsToFrames(startSec, sr);
    bounds->endFrame = PracticeToolSecondsToFrames(endSec, sr);

    if (buffer && buffer->totalFrames > 0)
    {
        bounds->startFrame = std::min(bounds->startFrame, buffer->totalFrames - 1);
        bounds->endFrame = std::min(bounds->endFrame, buffer->totalFrames);
    }

    if (bounds->endFrame <= bounds->startFrame)
    {
        return; // ignore degenerate/invalid region rather than looping nothing
    }

    std::atomic_store_explicit(&mActiveLoop, std::shared_ptr<ActiveLoopBounds>(bounds), std::memory_order_release);
    mLoopStartFrame.store(bounds->startFrame, std::memory_order_release);
    mLoopEndFrame.store(bounds->endFrame, std::memory_order_release);

    if (restart)
    {
        // All before the one generation bump below, which is what the render
        // thread resyncs on: it sees the bounds, looping and the seek together.
        mLoopingEnabled.store(true, std::memory_order_relaxed);
        mPendingSeekSeconds.store(std::max(0.0, startSec), std::memory_order_relaxed);
        mSeekPending.store(true, std::memory_order_release);
    }

    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
}

void PracticeToolService::ClearLoopRegion()
{
    std::atomic_store_explicit(&mActiveLoop, std::shared_ptr<ActiveLoopBounds>{}, std::memory_order_release);
    mLoopStartFrame.store(0, std::memory_order_release);
    mLoopEndFrame.store(0, std::memory_order_release);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
}

void PracticeToolService::SetLoopingEnabled(bool enabled)
{
    mLoopingEnabled.store(enabled, std::memory_order_release);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
}

void PracticeToolService::SetEqEnabled(bool enabled)
{
    std::lock_guard<std::mutex> lock(mDSPMutex);

    if (mEqEnabled == enabled)
    {
        return;
    }

    mEqEnabled = enabled;

    // Switching back on must not replay the delay lines from whenever it was
    // last switched off — that stale state is a click at best.
    if (enabled)
    {
        mEq.Reset();
    }
}

void PracticeToolService::SetEqParam(const std::string& key, double value)
{
    std::lock_guard<std::mutex> lock(mDSPMutex);
    mEq.SetParam(key, value);
}

bool PracticeToolService::IsLoaded() const
{
    return std::atomic_load_explicit(&mBuffer, std::memory_order_acquire) != nullptr;
}

// ════════════════════════════════════════════════════════════════════
// Audio thread
// ════════════════════════════════════════════════════════════════════

void PracticeToolService::RenderPostChain(float** outputs, int numSamples)
{
    // A mono output bus has no right channel: the track is summed into the left.
    if (!outputs || !outputs[0] || numSamples <= 0)
    {
        return;
    }

    if (mPopScratch.empty()) // Prepare() not called yet
    {
        return;
    }

    if (mState.load(std::memory_order_acquire) != static_cast<int>(PlaybackState::Playing))
    {
        return;
    }

    if (!mOutputRing)
    {
        return;
    }

    numSamples = std::min(numSamples, static_cast<int>(mPopScratch.size()));

    const std::size_t popped = mOutputRing->Pop(mPopScratch.data(), static_cast<std::size_t>(numSamples));

    // The track's end was queued and the ring has now played out: playback is over. Rewound to the
    // top, as Stop() does, so the next Play starts there through a fresh jump.
    if (popped < static_cast<std::size_t>(numSamples) && mEndOfTrackQueued.exchange(false, std::memory_order_acq_rel))
    {
        mState.store(static_cast<int>(PlaybackState::Stopped), std::memory_order_release);
        mPendingSeekSeconds.store(0.0, std::memory_order_relaxed);
        mSeekPending.store(true, std::memory_order_release);
        mParamGeneration.fetch_add(1, std::memory_order_release);
        mPlaybackEndedPending.store(true, std::memory_order_release);
    }

    const float gain = static_cast<float>(mGain.load(std::memory_order_relaxed));
    const double balance = mBalance.load(std::memory_order_relaxed);
    // A "balance" control, not a full pan law: the favored channel always
    // stays at unity gain and only the other channel is attenuated, matching
    // a standard stereo-mixer balance knob rather than mono-source panning.
    const float gainL = gain * static_cast<float>(balance <= 0.0 ? 1.0 : 1.0 - balance);
    const float gainR = gain * static_cast<float>(balance >= 0.0 ? 1.0 : 1.0 + balance);

    // EQ runs on the backing track alone, before gain/balance: outputs[]
    // already holds the guitar signal, so the popped frames are filtered in
    // their own scratch buffers and written back before the one mix loop
    // below. ParametricEQEffect works on planar channels, hence the split.
    // Both the scratch buffers and the filter state are audio-thread-only,
    // and this whole function runs under mDSPMutex (see the header), so the
    // setters can never mutate coefficients mid-block.
    if (mEqEnabled && popped > 0 && mEqScratchL.size() >= popped)
    {
        for (std::size_t i = 0; i < popped; ++i)
        {
            mEqScratchL[i] = mPopScratch[i].l;
            mEqScratchR[i] = mPopScratch[i].r;
        }

        // In place: Process() reads both samples of a frame before writing them.
        float* channels[2] = {mEqScratchL.data(), mEqScratchR.data()};
        mEq.Process(channels, channels, static_cast<int>(popped));

        for (std::size_t i = 0; i < popped; ++i)
        {
            mPopScratch[i].l = mEqScratchL[i];
            mPopScratch[i].r = mEqScratchR[i];
        }
    }

    if (outputs[1])
    {
        for (std::size_t i = 0; i < popped; ++i)
        {
            outputs[0][i] += mPopScratch[i].l * gainL;
            outputs[1][i] += mPopScratch[i].r * gainR;
        }
    }
    else
    {
        for (std::size_t i = 0; i < popped; ++i)
        {
            outputs[0][i] += 0.5f * (mPopScratch[i].l * gainL + mPopScratch[i].r * gainR);
        }
    }

    // Underrun (popped < numSamples): per the priority principle, the
    // shortfall is left as silence rather than blocking or computing
    // anything inline here — outputs[] already holds the guitar signal for
    // those sample indices, so simply adding nothing further is correct.
    // No lock, no allocation, and (deliberately) no condition_variable
    // notify from this thread — the render thread re-checks for free ring
    // space on its own short poll interval instead, so the audio thread
    // never has to touch anything that could involve a kernel wait/wake.
}

// ════════════════════════════════════════════════════════════════════
// Message thread — idle polling
// ════════════════════════════════════════════════════════════════════

void PracticeToolService::OnIdle()
{
    if (mStemStateDirty.exchange(false, std::memory_order_acq_rel))
    {
        SendStemsStateToUI();
    }

    if (mSmartMetronomeDirty.exchange(false, std::memory_order_acq_rel))
    {
        if (mSmartMetronomeEnabled.load(std::memory_order_relaxed))
        {
            ApplyMetronomeSyncNow();
        }

        SendSmartMetronomeStateToUI();
    }

    const bool endedPending = mPlaybackEndedPending.exchange(false, std::memory_order_acq_rel);

    if (endedPending)
    {
        nlohmann::json msg;
        msg["type"] = "practiceToolPlaybackEnded";
        mSendMessage(msg.dump());
    }

    if (!endedPending && mState.load(std::memory_order_acquire) != static_cast<int>(PlaybackState::Playing))
    {
        return;
    }

    SendTransportStateToUI();
}

double PracticeToolService::ComputeAudiblePositionSeconds() const noexcept
{
    const double sr = mBufferSampleRate.load(std::memory_order_acquire);
    const std::size_t totalFrames = mBufferTotalFrames.load(std::memory_order_acquire);

    if (sr <= 0.0 || totalFrames == 0)
    {
        return 0.0;
    }

    const double durationSec = static_cast<double>(totalFrames) / sr;

    if (mSeekPending.load(std::memory_order_acquire))
    {
        return std::min(mPendingSeekSeconds.load(std::memory_order_relaxed), durationSec);
    }

    const double speed = mSpeed.load(std::memory_order_relaxed);
    const double cursorFrames = static_cast<double>(mReadCursorFrames.load(std::memory_order_relaxed));
    const double aheadOutFrames = mOutputRing ? static_cast<double>(mOutputRing->AvailableToRead()) : 0.0;
    const double aheadInFrames = (aheadOutFrames + mStretchOutputLatency.load(std::memory_order_relaxed)) * speed +
                                 mStretchInputLatency.load(std::memory_order_relaxed);

    double approxFrames = 0.0;
    const bool loopingEnabled = mLoopingEnabled.load(std::memory_order_relaxed);
    const std::size_t loopStartFrame = mLoopStartFrame.load(std::memory_order_acquire);
    const std::size_t loopEndFrame = mLoopEndFrame.load(std::memory_order_acquire);

    if (loopingEnabled && loopEndFrame > loopStartFrame)
    {
        const double loopStart = static_cast<double>(loopStartFrame);
        const double loopLen = static_cast<double>(loopEndFrame - loopStartFrame);
        double offsetIntoLoop = std::fmod(cursorFrames - loopStart, loopLen);

        if (offsetIntoLoop < 0.0)
        {
            offsetIntoLoop += loopLen;
        }

        const double aheadInLoop = std::fmod(aheadInFrames, loopLen);
        double adjusted = offsetIntoLoop - aheadInLoop;

        if (adjusted < 0.0)
        {
            adjusted += loopLen;
        }

        approxFrames = loopStart + adjusted;
    }
    else
    {
        approxFrames = std::max(0.0, cursorFrames - aheadInFrames);
    }

    return std::min(approxFrames / sr, durationSec);
}

void PracticeToolService::FlushForStemMixChange()
{
    if (!IsLoaded())
    {
        return;
    }

    const double pos = ComputeAudiblePositionSeconds();
    mPendingSeekSeconds.store(pos, std::memory_order_relaxed);
    mSeekPending.store(true, std::memory_order_release);
    mParamGeneration.fetch_add(1, std::memory_order_release);
    mRenderWake.notify_all();
}

void PracticeToolService::StartStemSeparation()
{
    auto buffer = std::atomic_load_explicit(&mBuffer, std::memory_order_acquire);

    if (!buffer || buffer->totalFrames == 0 || buffer->channelSamples.empty())
    {
        mReportError(Tr("engine.stemSeparation"), Tr("practice.loadABackingTrackFirst"));
        return;
    }

    if (!StemSeparator::IsEngineAvailable())
    {
        mReportError(Tr("engine.stemSeparation"), Tr("practice.localStemSeparationEngineIs"));
        return;
    }

    // Join any previous job cleanly before starting a new one.
    CancelStemSeparation();

    if (mStemThread.joinable())
    {
        mStemThread.join();
    }

    mStemCancel.store(false, std::memory_order_release);
    auto downloadCancel = std::make_shared<net::CancelToken>();
    {
        std::lock_guard<std::mutex> lock(mStemUiMutex);
        mStemDownloadCancel = downloadCancel;
        mStemError.clear();
        mStemStage = Tr("engine.startingStemSeparation");
    }

    const auto userDataRoot = mHost.GetUserDataPath();
    const bool cached = StemSeparator::HasCachedStems(userDataRoot, buffer->contentHashHex);
    const bool modelReady = StemSeparator::IsModelDownloaded(userDataRoot);

    mStemStatus.store(static_cast<int>(cached || modelReady ? StemStatus::Separating : StemStatus::Downloading),
                      std::memory_order_release);
    mStemProgress.store(0.0f, std::memory_order_relaxed);
    SendStemsStateToUI();

    mStemThread = std::thread([this, buffer, userDataRoot, downloadCancel, cached]() {
        auto reportProgress = [this](StemStatus status, float progress, const std::string& stage) {
            mStemStatus.store(static_cast<int>(status), std::memory_order_release);
            mStemProgress.store(std::clamp(progress, 0.0f, 1.0f), std::memory_order_relaxed);
            {
                std::lock_guard<std::mutex> lock(mStemUiMutex);
                mStemStage = stage;
            }
            mStemStateDirty.store(true, std::memory_order_release);
        };

        std::string err;

        if (!cached && !StemSeparator::IsModelDownloaded(userDataRoot))
        {
            const bool ok = StemSeparator::EnsureModelDownloaded(
                userDataRoot, *downloadCancel,
                [&](float p, const std::string& stage) { reportProgress(StemStatus::Downloading, p, stage); }, err);

            if (!ok)
            {
                const bool wasCancelled = mStemCancel.load(std::memory_order_acquire) || downloadCancel->IsCancelled();
                mStemStatus.store(static_cast<int>(wasCancelled ? StemStatus::Idle : StemStatus::Error),
                                  std::memory_order_release);
                {
                    std::lock_guard<std::mutex> lock(mStemUiMutex);
                    mStemError = wasCancelled ? std::string() : err;
                    mStemStage.clear();
                }
                mStemStateDirty.store(true, std::memory_order_release);
                return;
            }
        }

        const auto& chL = buffer->channelSamples[0];
        const auto& chR = buffer->channelSamples.size() > 1 ? buffer->channelSamples[1] : buffer->channelSamples[0];

        SeparatedStems result;
        const bool ok = StemSeparator::Separate(
            userDataRoot, buffer->contentHashHex, chL, chR, buffer->sampleRate, mStemCancel,
            [&](float p, const std::string& stage) { reportProgress(StemStatus::Separating, p, stage); }, result, err);

        if (!ok)
        {
            const bool wasCancelled = mStemCancel.load(std::memory_order_acquire);
            mStemStatus.store(static_cast<int>(wasCancelled ? StemStatus::Idle : StemStatus::Error),
                              std::memory_order_release);
            {
                std::lock_guard<std::mutex> lock(mStemUiMutex);
                mStemError = wasCancelled ? std::string() : err;
                mStemStage.clear();
            }
            mStemStateDirty.store(true, std::memory_order_release);
            return;
        }

        // Only publish if the same track is still loaded.
        const auto current = std::atomic_load_explicit(&mBuffer, std::memory_order_acquire);

        if (!current || current.get() != buffer.get())
        {
            // Separated at the old sample rate: on disk now, to load again.
            mStemCachedAvailable.store(StemSeparator::HasCachedStems(userDataRoot, buffer->contentHashHex),
                                       std::memory_order_release);
            mStemStatus.store(static_cast<int>(StemStatus::Idle), std::memory_order_release);
            mStemStateDirty.store(true, std::memory_order_release);
            return;
        }

        auto stemsPtr = std::make_shared<SeparatedStems>(std::move(result));
        std::array<std::vector<float>, kStemCount> computedPeaks;

        for (int i = 0; i < kStemCount; ++i)
        {
            const auto& stemAudio = stemsPtr->stems[static_cast<std::size_t>(i)];
            computedPeaks[static_cast<std::size_t>(i)] = BuildStemPeakBins(stemAudio.left, stemAudio.right, 256);
        }

        std::atomic_store_explicit(&mStems, stemsPtr, std::memory_order_release);
        mStemCachedAvailable.store(true, std::memory_order_release);
        mStemStatus.store(static_cast<int>(StemStatus::Ready), std::memory_order_release);
        mStemProgress.store(1.0f, std::memory_order_relaxed);
        {
            std::lock_guard<std::mutex> lock(mStemUiMutex);
            mStemStage = Tr("engine.stemsReady");
            mStemError.clear();
            mStemPeaks = std::move(computedPeaks);
        }
        mStemPeaksPending.store(true, std::memory_order_release);
        mStemStateDirty.store(true, std::memory_order_release);

        // Upgrade the Smart Metronome beat grid using the isolated Drums stem!
        const auto& drums = stemsPtr->stems[static_cast<std::size_t>(StemId::Drums)];

        if (!drums.left.empty())
        {
            const BeatGridAnalysis drumGrid =
                BeatGridAnalyzer::Analyze(drums.left, drums.right, stemsPtr->sampleRate, true);

            if (drumGrid.valid)
            {
                mBeatGridValid.store(true, std::memory_order_release);
                mGridBpm.store(drumGrid.bpm, std::memory_order_release);
                mGridTimeSigNum.store(drumGrid.timeSigNum, std::memory_order_release);
                mGridTimeSigDen.store(drumGrid.timeSigDen, std::memory_order_release);
                mGridOffsetSec.store(drumGrid.firstDownbeatSec, std::memory_order_release);
                mGridConfidence.store(drumGrid.confidence, std::memory_order_release);
                mGridFromDrums.store(true, std::memory_order_release);
                mSmartMetronomeDirty.store(true, std::memory_order_release);
            }
        }
    });
}

void PracticeToolService::CancelStemSeparation()
{
    mStemCancel.store(true, std::memory_order_release);
    std::shared_ptr<net::CancelToken> token;
    {
        std::lock_guard<std::mutex> lock(mStemUiMutex);
        token = mStemDownloadCancel;
    }

    if (token)
    {
        token->Cancel();
    }
}

void PracticeToolService::SetStemMix(int stemIndex, std::optional<float> gain, std::optional<bool> muted,
                                     std::optional<bool> solo)
{
    if (stemIndex < 0 || stemIndex >= kStemCount)
    {
        return;
    }

    const auto idx = static_cast<std::size_t>(stemIndex);
    bool changed = false;

    if (gain.has_value())
    {
        const float clamped = std::clamp(*gain, 0.0f, 2.0f);

        if (std::abs(mStemGain[idx].load(std::memory_order_relaxed) - clamped) > 1.0e-4f)
        {
            mStemGain[idx].store(clamped, std::memory_order_relaxed);
            changed = true;
        }
    }

    if (muted.has_value())
    {
        if (mStemMute[idx].exchange(*muted, std::memory_order_relaxed) != *muted)
        {
            changed = true;
        }
    }

    if (solo.has_value())
    {
        if (mStemSolo[idx].exchange(*solo, std::memory_order_relaxed) != *solo)
        {
            changed = true;
        }
    }

    if (changed)
    {
        FlushForStemMixChange();
        SendStemsStateToUI();
    }
}

void PracticeToolService::ResetStemMix()
{
    for (int i = 0; i < kStemCount; ++i)
    {
        const auto idx = static_cast<std::size_t>(i);
        mStemGain[idx].store(1.0f, std::memory_order_relaxed);
        mStemMute[idx].store(false, std::memory_order_relaxed);
        mStemSolo[idx].store(false, std::memory_order_relaxed);
    }

    FlushForStemMixChange();
    SendStemsStateToUI();
}

void PracticeToolService::SetMetronomeSyncCallback(std::function<void(double, int, int)> cb)
{
    mOnSyncMetronome = std::move(cb);
}

void PracticeToolService::ApplyMetronomeSyncNow()
{
    if (!mSmartMetronomeEnabled.load(std::memory_order_relaxed) || !mOnSyncMetronome)
    {
        return;
    }

    const double baseBpm = mGridBpm.load(std::memory_order_relaxed);
    const double speed =
        std::clamp(mSpeed.load(std::memory_order_relaxed), kPracticeToolMinSpeed, kPracticeToolMaxSpeed);
    const double effectiveBpm = std::clamp(baseBpm * speed, 20.0, 300.0);
    const int num = mGridTimeSigNum.load(std::memory_order_relaxed);
    const int den = mGridTimeSigDen.load(std::memory_order_relaxed);
    mOnSyncMetronome(effectiveBpm, num, den);
}

void PracticeToolService::SetSmartMetronomeEnabled(bool enabled)
{
    mSmartMetronomeEnabled.store(enabled, std::memory_order_release);

    if (enabled)
    {
        ApplyMetronomeSyncNow();
    }

    SendSmartMetronomeStateToUI();
}

void PracticeToolService::SetSmartMetronomeParams(std::optional<double> bpm, std::optional<int> timeSigNum,
                                                  std::optional<int> timeSigDen, std::optional<double> offsetSec)
{
    if (bpm.has_value())
    {
        mGridBpm.store(std::clamp(*bpm, 30.0, 300.0), std::memory_order_release);
        mBeatGridValid.store(true, std::memory_order_release);
    }

    if (timeSigNum.has_value())
    {
        mGridTimeSigNum.store(std::clamp(*timeSigNum, 1, 16), std::memory_order_release);
    }

    if (timeSigDen.has_value())
    {
        const int d = *timeSigDen;

        if (d == 2 || d == 4 || d == 8 || d == 16)
        {
            mGridTimeSigDen.store(d, std::memory_order_release);
        }
    }

    if (offsetSec.has_value())
    {
        const double currentBpm = std::max(30.0, mGridBpm.load(std::memory_order_relaxed));
        const int num = std::max(1, mGridTimeSigNum.load(std::memory_order_relaxed));
        const int den = std::max(1, mGridTimeSigDen.load(std::memory_order_relaxed));
        const double barSec = (60.0 / currentBpm) * (4.0 / static_cast<double>(den)) * static_cast<double>(num);
        double wrapped = std::fmod(*offsetSec, barSec);

        if (wrapped < 0.0)
        {
            wrapped += barSec;
        }

        mGridOffsetSec.store(wrapped, std::memory_order_release);
    }

    if (mSmartMetronomeEnabled.load(std::memory_order_relaxed))
    {
        ApplyMetronomeSyncNow();
    }

    SendSmartMetronomeStateToUI();
}

void PracticeToolService::ReanalyzeBeatGrid()
{
    const auto stems = std::atomic_load_explicit(&mStems, std::memory_order_acquire);
    const auto buffer = std::atomic_load_explicit(&mBuffer, std::memory_order_acquire);

    if (!buffer || buffer->channelSamples.empty())
    {
        return;
    }

    BeatGridAnalysis grid;

    if (stems && !stems->stems[static_cast<std::size_t>(StemId::Drums)].left.empty())
    {
        const auto& drums = stems->stems[static_cast<std::size_t>(StemId::Drums)];
        grid = BeatGridAnalyzer::Analyze(drums.left, drums.right, stems->sampleRate, true);
    }
    else
    {
        const auto& chL = buffer->channelSamples[0];
        const auto& chR = buffer->channelSamples.size() > 1 ? buffer->channelSamples[1] : buffer->channelSamples[0];
        grid = BeatGridAnalyzer::Analyze(chL, chR, buffer->sampleRate, false);
    }

    mBeatGridValid.store(grid.valid, std::memory_order_release);

    if (grid.valid)
    {
        mGridBpm.store(grid.bpm, std::memory_order_release);
        mGridTimeSigNum.store(grid.timeSigNum, std::memory_order_release);
        mGridTimeSigDen.store(grid.timeSigDen, std::memory_order_release);
        mGridOffsetSec.store(grid.firstDownbeatSec, std::memory_order_release);
        mGridConfidence.store(grid.confidence, std::memory_order_release);
        mGridFromDrums.store(grid.fromDrumsStem, std::memory_order_release);

        if (mSmartMetronomeEnabled.load(std::memory_order_relaxed))
        {
            ApplyMetronomeSyncNow();
        }
    }

    SendSmartMetronomeStateToUI();
}

LoopClickSync PracticeToolService::BuildClickSync() const noexcept
{
    LoopClickSync sync;

    if (!mSmartMetronomeEnabled.load(std::memory_order_relaxed))
    {
        return sync;
    }

    if (mBufferTotalFrames.load(std::memory_order_acquire) == 0 || !mBeatGridValid.load(std::memory_order_acquire))
    {
        return sync;
    }

    const int state = mState.load(std::memory_order_acquire);

    if (state != static_cast<int>(PlaybackState::Playing))
    {
        sync.following = true;
        sync.silentUntil = (std::numeric_limits<int>::max)();
        return sync;
    }

    const double bpm = std::max(30.0, mGridBpm.load(std::memory_order_relaxed));
    const int num = std::max(1, mGridTimeSigNum.load(std::memory_order_relaxed));
    const int den = std::max(1, mGridTimeSigDen.load(std::memory_order_relaxed));
    const double offsetSec = mGridOffsetSec.load(std::memory_order_relaxed);

    const double beatSec = 60.0 / bpm;
    const double beatScale = 4.0 / static_cast<double>(den);
    const double barSec = beatSec * beatScale * static_cast<double>(num);

    if (barSec <= 1.0e-4)
    {
        return sync;
    }

    const double audibleSec = ComputeAudiblePositionSeconds();
    double phaseSec = std::fmod(audibleSec - offsetSec, barSec);

    if (phaseSec < 0.0)
    {
        phaseSec += barSec;
    }

    sync.following = true;
    sync.barAtStart = std::clamp(phaseSec / barSec, 0.0, 0.999999);
    return sync;
}

void PracticeToolService::SendStemsStateToUI()
{
    static const char* kStatusNames[] = {"idle", "downloading", "separating", "ready", "error"};
    const int statusIdx = std::clamp(mStemStatus.load(std::memory_order_acquire), 0, 4);

    std::string stage;
    std::string error;
    std::array<std::vector<float>, kStemCount> peaksSnapshot;
    const bool includePeaks = statusIdx == static_cast<int>(StemStatus::Ready) &&
                              mStemPeaksPending.exchange(false, std::memory_order_acq_rel);
    {
        std::lock_guard<std::mutex> lock(mStemUiMutex);
        stage = mStemStage;
        error = mStemError;

        if (includePeaks)
        {
            peaksSnapshot = mStemPeaks;
        }
    }

    nlohmann::json stemsArr = nlohmann::json::array();

    for (int i = 0; i < kStemCount; ++i)
    {
        const auto idx = static_cast<std::size_t>(i);
        nlohmann::json s;
        s["id"] = StemIdKey(i);
        s["label"] = StemDisplayName(i);
        s["gain"] = mStemGain[idx].load(std::memory_order_relaxed);
        s["muted"] = mStemMute[idx].load(std::memory_order_relaxed);
        s["solo"] = mStemSolo[idx].load(std::memory_order_relaxed);

        if (includePeaks && !peaksSnapshot[idx].empty())
        {
            s["waveformPeaks"] = peaksSnapshot[idx];
        }

        stemsArr.push_back(std::move(s));
    }

    nlohmann::json msg;
    msg["type"] = "practiceToolStemsState";
    msg["engineAvailable"] = StemSeparator::IsEngineAvailable();
    msg["modelDownloaded"] = StemSeparator::IsModelDownloaded(mHost.GetUserDataPath());
    msg["cachedAvailable"] = mStemCachedAvailable.load(std::memory_order_acquire);
    msg["status"] = kStatusNames[statusIdx];
    msg["progress"] = mStemProgress.load(std::memory_order_relaxed);
    msg["stage"] = stage;
    msg["error"] = error;
    msg["stems"] = std::move(stemsArr);
    mSendMessage(msg.dump());
}

void PracticeToolService::SendSmartMetronomeStateToUI()
{
    const double baseBpm = mGridBpm.load(std::memory_order_relaxed);
    const double speed =
        std::clamp(mSpeed.load(std::memory_order_relaxed), kPracticeToolMinSpeed, kPracticeToolMaxSpeed);

    nlohmann::json msg;
    msg["type"] = "practiceToolSmartMetronomeState";
    msg["enabled"] = mSmartMetronomeEnabled.load(std::memory_order_acquire);
    msg["valid"] = mBeatGridValid.load(std::memory_order_acquire);
    msg["bpm"] = baseBpm;
    msg["effectiveBpm"] = std::clamp(baseBpm * speed, 20.0, 300.0);
    msg["timeSigNum"] = mGridTimeSigNum.load(std::memory_order_relaxed);
    msg["timeSigDen"] = mGridTimeSigDen.load(std::memory_order_relaxed);
    msg["offsetSec"] = mGridOffsetSec.load(std::memory_order_relaxed);
    msg["confidence"] = mGridConfidence.load(std::memory_order_relaxed);
    msg["fromDrums"] = mGridFromDrums.load(std::memory_order_relaxed);
    mSendMessage(msg.dump());
}

void PracticeToolService::SendTransportStateToUI()
{
    const int state = mState.load(std::memory_order_acquire);
    const double positionSec = ComputeAudiblePositionSeconds();

    static const char* kStateNames[] = {"stopped", "playing", "paused"};
    const int clampedState = std::clamp(state, 0, 2);

    nlohmann::json msg;
    msg["type"] = "practiceToolTransportState";
    msg["state"] = kStateNames[clampedState];
    msg["positionSec"] = positionSec;
    mSendMessage(msg.dump());
}
} // namespace guitarfx
