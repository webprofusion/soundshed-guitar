#pragma once

// PracticeToolService — plays a local backing-track audio file, mixed
// into the main output bus so a guitarist can jam along with it.
//
// Mirrors DemoPreviewService's structure (full-buffer-preload playback,
// atomic shared_ptr buffer swap) but differs in two important ways:
//   1. It mixes POST-chain (after the guitar effects, like RenderMetronome),
//      never touching the guitar input — the backing track is not the
//      player's guitar signal and must never go through the amp/cab chain.
//   2. It supports independent tempo/pitch control via signalsmith-stretch,
//      which is far too expensive to run inline in the realtime audio
//      callback. That work happens on a dedicated background thread
//      (normal OS priority — never elevated, so it can never compete with
//      the audio thread) that renders ahead into a lock-free ring buffer.
//      RenderPostChain() (the audio-thread entry point) only ever pops
//      already-computed frames from that ring: cheap, bounded-time, no
//      locks, no allocation, no blocking, and — deliberately — no
//      condition-variable signalling either (see RenderPostChain). On
//      underrun it outputs silence for the backing track rather than
//      stalling — the guitar path's timing must never depend on how the
//      render thread is doing.
//
// The engine intentionally has NO concept of a "loop library": naming,
// persistence, and multiple saved loop regions are pure UI/app-settings
// bookkeeping (see the design plan). The engine only ever knows the
// currently *active* loop's sample bounds (or none = whole track) and an
// on/off flag.
//
// COST WHEN THE FEATURE IS NOT IN USE. The service is constructed
// unconditionally and Prepare()d with the audio device, so keep the idle
// path free for a player who never opens the panel:
//   - Audio thread: RenderPostChain() returns after one acquire load of
//     mState on anything but Playing. No lock, no allocation, no branch
//     into the mix loop.
//   - Message thread: OnIdle() sends nothing unless playing (or a
//     playback-end is pending) — see the note there. Reinstating an
//     unconditional send costs ~12 msgs/sec of JSON + WebView IPC + a UI
//     render pass, forever, for a dormant feature.
//   - Render thread: exists but parks on a condition_variable, waking on a
//     200ms timeout while no file is loaded. It does not spin.
//   - signalsmith-stretch is left unconfigured (and so unallocated) until a
//     file is actually loaded; presetDefault() is deliberately called after
//     the no-buffer early-continue in RenderThreadLoop().
// The one unconditional cost is mOutputRing: ~1MiB at 48kHz (2MiB at
// 96kHz), allocated in Prepare() whether or not a track is ever loaded,
// because it must not be resized while the audio/render threads hold
// references into it.

#include "IPluginHost.h"
#include "dsp/BeatGridAnalyzer.h"
#include "dsp/StemSeparator.h"
#include "dsp/TransportClock.h"
#include "dsp/effects/ParametricEQEffect.h"
#include "util/SpscRingBuffer.h"

#include "signalsmith-stretch.h"

#include <array>
#include <atomic>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class MessageHandlerRegistry;

class PracticeToolService
{
  public:
    PracticeToolService(IPluginHost& host, std::mutex& dspMutex,
                        std::function<void(const std::string&, const std::string&)> reportError,
                        std::function<void(const std::string&)> sendMessage);
    ~PracticeToolService();

    PracticeToolService(const PracticeToolService&) = delete;
    PracticeToolService& operator=(const PracticeToolService&) = delete;

    /// Starts the background render thread (once) and creates the ring
    /// buffer (once, sized generously so it never needs to be resized while
    /// the render/audio threads might be touching it concurrently). Safe to
    /// call again on sample-rate changes: the render thread notices via
    /// mSampleRate and reconfigures signalsmith-stretch itself.
    void Prepare(double sampleRate, int maxBlockSize);

    /// Joins the background render thread. Called from the destructor; safe
    /// to call more than once.
    void Shutdown();

    /// Reads the file directly from a native path (NOT base64-over-JSON —
    /// backing tracks can be multi-minute, unlike the short clips
    /// DemoPreviewService/riff preview send inline). Message-thread only.
    void LoadFile(const std::string& path);

    /// Loads audio already sitting in memory — used for a WebView2 file
    /// drop, whose real filesystem path is never available to the browser
    /// (standard Chromium doesn't expose File.path; see the "Dropped-file
    /// paths" note in .github/copilot-instructions.md). Shares all
    /// decode/resample/mix-buffer logic with LoadFile() via
    /// LoadDecodedBytes(); the resulting track's displayed "path" is just
    /// displayName since there is no real path to record. Message-thread
    /// only.
    void LoadFileFromBytes(const std::vector<std::uint8_t>& bytes, const std::string& displayName);

    void Play();
    void Pause();
    void Stop();
    void SeekSeconds(double seconds);
    void SetSpeed(double ratio);              // clamped to [0.25, 2.0]
    void SetPitchSemitones(double semitones); // clamped to [-12, 12]
    void SetGain(double linearGain);          // applied on the audio thread — instant, no flush needed
    void SetBalance(double balance);          // clamped to [-1 (full left), 1 (full right)]; instant, no flush needed

    // The active loop region. No bounds set = loop the whole track. Without
    // `restart` these only change which bounds a *future* wrap respects and
    // leave the play cursor alone (a loop handle being dragged). With it, the
    // region, looping on and a seek to its start land as one change, so the
    // render thread can never act on half of them: as three separate messages
    // it could seek to the new start while the previous loop's bounds were
    // still live, wrap straight back into that loop, and play from there.
    void SetLoopRegion(double startSec, double endSec, bool restart = false);
    void ClearLoopRegion();
    void SetLoopingEnabled(bool enabled);

    // Backing-track EQ: the same 4-band ParametricEQEffect the signal path
    // uses, applied to this stream only (the guitar never passes through it).
    // Both are message-thread entry points and take mDSPMutex, because the EQ
    // runs on the audio thread in RenderPostChain() — see the members below.
    // Neither bumps mParamGeneration: like gain and balance, the EQ is applied
    // at mix time rather than baked into already-rendered lookahead, so a knob
    // drag is heard immediately and no ring flush is needed.
    void SetEqEnabled(bool enabled);
    /// `key` is a ParametricEQEffect parameter name ("lowGain", "highFreq", …);
    /// anything else is ignored by the effect. The effect clamps to its own
    /// documented ranges.
    void SetEqParam(const std::string& key, double value);

    // ── Experimental: Stem Separation & Mixing ───────────────────────
    /// Starts offline 6-stem separation (downloading the model on first use if needed,
    /// or loading from disk cache if already separated). Message-thread only.
    void StartStemSeparation();
    /// Cancels an in-flight model download or separation job. Message-thread only.
    void CancelStemSeparation();
    /// Updates one stem's mixer settings (gain 0..2, muted, solo) and immediately
    /// refreshes playback from the current audible position. Message-thread only.
    void SetStemMix(int stemIndex, std::optional<float> gain, std::optional<bool> muted, std::optional<bool> solo);
    /// Resets all 6 stems to unity gain, unmuted, unsoloed. Message-thread only.
    void ResetStemMix();

    // ── Experimental: Smart Metronome Sync ───────────────────────────
    /// Callback invoked on the message thread whenever Smart Metronome wants to update
    /// the app metronome's BPM and time signature (e.g. sync toggled, speed changed,
    /// beat grid detected or edited).
    void SetMetronomeSyncCallback(std::function<void(double bpm, int timeSigNum, int timeSigDen)> cb);
    void SetSmartMetronomeEnabled(bool enabled);
    void SetSmartMetronomeParams(std::optional<double> bpm, std::optional<int> timeSigNum,
                                  std::optional<int> timeSigDen, std::optional<double> offsetSec);
    void ReanalyzeBeatGrid();
    /// AUDIO THREAD (lock-free, zero allocations): returns a LoopClickSync that phase-locks
    /// MetronomeService to the backing track's beat grid while Smart Metronome sync is active.
    [[nodiscard]] LoopClickSync BuildClickSync() const noexcept;

    /// AUDIO THREAD. Additive mix into outputs[] — never touches inputs[].
    /// Pops already-rendered frames from the ring buffer; on underrun, adds
    /// silence for the missing frames rather than blocking or computing
    /// anything inline. Allocation-free (mPopScratch is pre-sized in
    /// Prepare()) and never touches a mutex or condition_variable.
    void RenderPostChain(float** outputs, int numSamples);

    /// Message thread, called from the OnIdle() hub at a divided-down rate
    /// (~10-15 Hz). Sends practiceToolTransportState / practiceToolPlaybackEnded.
    void OnIdle();

    [[nodiscard]] bool IsLoaded() const;

    /// Registers the Practice Tool's UI messages ("browsePracticeToolFile", "loadPracticeToolFile",
    /// "setPracticeTool*"...) with the dispatcher, so they reach this service without a forwarding
    /// method on PluginController. Defined in PracticeToolServiceMessages.cpp.
    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

  private:
    // Grants the unit test (PracticeToolCrossfadeTests.cpp) direct access
    // to ReadSourceWindow()/BeginCrossfade() and the private TrackBuffer type
    // so the loop-wrap/seek crossfade logic can be exercised synchronously
    // with a synthetic buffer, without needing real file I/O or the
    // background render thread running.
    friend struct PracticeToolServiceTestAccess;

    /// "loadPracticeToolFile", and where a browsed file lands: a path to load, or an error.
    void HandleLoadFileRequest(const nlohmann::json& payload);

    struct StereoFrame
    {
        float l = 0.0f;
        float r = 0.0f;
    };

    struct TrackBuffer
    {
        std::string path;
        std::string title;
        std::string contentHashHex;
        double sampleRate = 0.0;
        int channels = 0;
        std::vector<std::vector<float>> channelSamples; // resampled to host rate
        std::size_t totalFrames = 0;
    };

    enum class StemStatus : int
    {
        Idle = 0,
        Downloading = 1,
        Separating = 2,
        Ready = 3,
        Error = 4
    };

    struct ActiveLoopBounds
    {
        std::size_t startFrame = 0;
        std::size_t endFrame = 0; // exclusive
    };

    enum class PlaybackState : int
    {
        Stopped = 0,
        Playing = 1,
        Paused = 2
    };

    /// Message thread, from Prepare() and so under the DSP lock its caller holds: a loaded track
    /// is resampled to a new host rate, with its loop and position carried over, rather than
    /// playing at the wrong speed and pitch.
    void FollowSampleRate(double sampleRate);

    // ── Background render thread (everything below is render-thread-only
    // unless noted) ─────────────────────────────────────────────────────
    void RenderThreadLoop();
    void RenderChunk(const std::shared_ptr<TrackBuffer>& buffer, std::size_t& cursor);

    /// Reads up to numFrames of source audio into outL/outR starting at
    /// *cursor*, advancing it, honoring the active loop region when looping
    /// is enabled. Returns the number of frames actually written; fewer
    /// than requested means the end of a non-looping track/region was
    /// reached (the caller pads the remainder with silence). When looping,
    /// a wrap never returns short — it transparently crossfades via
    /// BeginCrossfade()/DrainFadeCarry() so the stretch engine downstream
    /// always sees a continuous stream and is never reset.
    int ReadSourceWindow(const std::shared_ptr<TrackBuffer>& buffer, float* outL, float* outR, std::size_t& cursor,
                         int numFrames);

    /// Prepares an equal-power crossfade between the track audio at
    /// [fromFrame, fromFrame+len) (fading out) and [toFrame, toFrame+len)
    /// (fading in) into the fade-carry buffer, where len is chosen
    /// automatically (~8ms, clamped to available source samples on both
    /// sides and to half the active region length). Used for BOTH loop
    /// wraps (from = old loop end, to = loop start) and manual seeks/loop
    /// jumps (from = position before the jump, to = the new target) so
    /// neither causes a hard click. If no room exists to blend (e.g. right
    /// at end-of-file) it leaves the carry empty — callers then fall back
    /// to a hard cut, which is the best available option in that corner
    /// case.
    void BeginCrossfade(const std::shared_ptr<TrackBuffer>& buffer, std::size_t fromFrame, std::size_t toFrame);
    /// A deliberate jump (a seek, a loop selected, a new file): restarts the
    /// stretch engine at `target` with its output pre-rolled, so the next
    /// frame out is the target itself. Streaming the jump through instead
    /// left ~120 ms of the stretcher's history (the audio from before the
    /// jump) to play out first, heard as a glitch at the top of a loop.
    /// Leaves `cursor` past the pre-roll it consumed, and arms a short
    /// fade-in, since the jump itself is a cut.
    void JumpTo(const std::shared_ptr<TrackBuffer>& buffer, std::size_t& cursor, std::size_t target);
    /// Drains up to maxCount frames from the fade-carry buffer into
    /// outL/outR (written at index 0). Returns the count drained.
    std::size_t DrainFadeCarry(float* outL, float* outR, std::size_t maxCount);
    void EnsureFadeCarryCapacity(std::size_t frames);
    void EnsureRenderScratchCapacity(int numInFrames, int numOutFrames);
    /// Applies the current pitch to the stretch engine (setTransposeSemitones
    /// only — never reset()).
    void ApplyPitchToStretch(double semitones);

    /// Computes source-domain frames [startFrame, startFrame + count) from either the active
    /// 6-stem mix (when separated stems are loaded) or the original TrackBuffer. Render-thread only.
    void MixSourceFrames(const TrackBuffer& buffer, const SeparatedStems* stems, std::size_t startFrame,
                         std::size_t count, float* outL, float* outR) const;

    /// Audible playback position in source-track seconds (wait-free, safe from audio & message threads).
    [[nodiscard]] double ComputeAudiblePositionSeconds() const noexcept;
    void FlushForStemMixChange();
    void ApplyMetronomeSyncNow();
    void SendStemsStateToUI();
    void SendSmartMetronomeStateToUI();

    void SendTransportStateToUI(); // message thread

    /// Shared tail of LoadFile()/LoadFileFromBytes(): decode, resample to
    /// the host rate, trim channels to a common length, build peaks, swap
    /// in the new TrackBuffer, reset playback/loop state, and notify the UI.
    /// `displayPath` becomes TrackBuffer::path and the "path" field sent to
    /// the UI — a real path for LoadFile(), just a display name for a drop.
    void LoadDecodedBytes(const std::vector<std::uint8_t>& bytes, const std::string& displayPath);

    IPluginHost& mHost;
    std::mutex& mDSPMutex;
    std::function<void(const std::string&, const std::string&)> mReportError;
    std::function<void(const std::string&)> mSendMessage;

    std::atomic<double> mSampleRate{0.0}; // written by Prepare() (message thread), read by the render thread
    int mMaxBlockSize = 0; // only touched under mDSPMutex (Prepare / RenderPostChain via ProcessAudioLocked)

    std::shared_ptr<TrackBuffer> mBuffer; // atomic load/store (message thread writes, render thread reads)

    std::atomic<std::size_t> mReadCursorFrames{0}; // owned by the render thread; read by OnIdle for position reporting
    std::atomic<int> mState{static_cast<int>(PlaybackState::Stopped)};
    std::atomic<double> mSpeed{1.0};
    std::atomic<double> mPitchSemitones{0.0};
    std::atomic<double> mGain{1.0};
    std::atomic<double> mBalance{0.0}; // -1 = full left, 0 = center, +1 = full right
    std::atomic<bool> mLoopingEnabled{false};
    std::shared_ptr<ActiveLoopBounds> mActiveLoop; // null = whole track; atomic load/store

    // Fade-in after a JumpTo(), in output frames. Render-thread only.
    std::size_t mJumpFadeLen = 0;
    std::size_t mJumpFadePos = 0;

    // The stretch engine's own delay (input frames, output frames), published
    // by the render thread for the position readout: the audible frame trails
    // the read cursor by this as well as by the ring's lookahead.
    std::atomic<int> mStretchInputLatency{0};
    std::atomic<int> mStretchOutputLatency{0};

    std::atomic<bool> mSeekPending{false};
    std::atomic<double> mPendingSeekSeconds{0.0};
    std::atomic<bool> mPlaybackEndedPending{false};
    // A non-looping track's last audio is in the ring. The render thread stops rendering; the audio
    // thread stops playback once it has played the ring out (RenderPostChain). Stopping at the
    // render thread's end-of-file cut off the ring's ~2.7 s of lookahead, which the next Play then
    // played before the start of the track.
    std::atomic<bool> mEndOfTrackQueued{false};

    // Bumped whenever any state that can invalidate in-flight rendered audio
    // changes (seek, loop region/enable, speed, pitch, new file, stop). The
    // render thread compares this to its own local snapshot each chunk; on
    // mismatch it flushes the ring and re-syncs to the new position/settings
    // before producing further audio. Gain deliberately does NOT bump this —
    // it's applied at mix time on the audio thread instead (see
    // RenderPostChain), so a volume change is instant rather than lagging by
    // a whole ring-buffer's worth of lookahead.
    std::atomic<std::uint64_t> mParamGeneration{0};

    signalsmith::stretch::SignalsmithStretch<float> mStretch; // background-thread only
    bool mStretchConfigured = false;
    // Input frames of silence still to feed the stretcher at a track's end, so its last moments (held
    // for its latency) come out; -1 while not at an end. Render-thread only.
    int mTailFlushInFrames = -1;

    std::vector<float> mSourceScratchL, mSourceScratchR; // background-thread only
    std::vector<float> mStretchOutL, mStretchOutR;       // background-thread only
    std::vector<StereoFrame> mPushScratch;               // background-thread only

    // Crossfade "carry" buffer: BeginCrossfade() can compute more faded
    // frames than fit in the caller's current request; the remainder is
    // stashed here and drained first on the next ReadSourceWindow() call.
    // Background-thread only.
    std::vector<float> mFadeCarryL, mFadeCarryR;
    std::size_t mFadeCarryCount = 0;
    std::size_t mFadeCarryPos = 0;

    // SPSC ring: background thread (producer) writes stretched stereo
    // frames (NOT gain-scaled — gain is applied on the audio thread); the
    // audio thread (consumer) reads them in RenderPostChain(). Sized for
    // a generous ~1.5s of lookahead so transient render-thread slowness
    // (system load, first fill after loading a large file) never becomes
    // an audible gap. Created once in Prepare() and never resized, so the
    // two threads never race a buffer swap.
    std::unique_ptr<util::SpscRingBuffer<StereoFrame>> mOutputRing;
    std::vector<StereoFrame> mPopScratch; // audio-thread-only; sized in Prepare()

    // Backing-track EQ. Guarded by mDSPMutex rather than an atomic handoff:
    // RenderPostChain() already runs inside that lock (ProcessAudio try_locks
    // it before calling ProcessAudioLocked), so the message-thread setters can
    // simply take it, exactly as Prepare() does for mMaxBlockSize.
    //
    // ParametricEQEffect works on planar channel pointers, so the popped
    // interleaved frames are split into these scratch buffers, filtered in
    // place, and mixed back — both are pre-sized in Prepare() alongside
    // mPopScratch, keeping the audio thread allocation-free.
    ParametricEQEffect mEq;
    bool mEqEnabled = false;
    std::vector<float> mEqScratchL, mEqScratchR; // audio-thread-only; sized in Prepare()

    std::thread mRenderThread;
    std::atomic<bool> mRenderThreadRunning{false};
    std::atomic<bool> mRenderThreadQuit{false};
    std::condition_variable mRenderWake;
    std::mutex mRenderWakeMutex;

    // Wait-free mirror of buffer & loop geometry for ComputeAudiblePositionSeconds / BuildClickSync.
    std::atomic<double> mBufferSampleRate{0.0};
    std::atomic<std::size_t> mBufferTotalFrames{0};
    std::atomic<std::size_t> mLoopStartFrame{0};
    std::atomic<std::size_t> mLoopEndFrame{0};

    // ── Stem separation & 6-channel stem mix ─────────────────────────
    std::shared_ptr<SeparatedStems> mStems; // atomic load/store (worker writes, render thread reads)
    std::array<std::atomic<float>, kStemCount> mStemGain;
    std::array<std::atomic<bool>, kStemCount> mStemMute;
    std::array<std::atomic<bool>, kStemCount> mStemSolo;
    std::atomic<int> mStemStatus{static_cast<int>(StemStatus::Idle)};
    std::atomic<float> mStemProgress{0.0f};
    std::atomic<bool> mStemCachedAvailable{false};
    std::atomic<bool> mStemCancel{false};
    std::mutex mStemUiMutex;
    std::string mStemStage;
    std::string mStemError;
    std::array<std::vector<float>, kStemCount> mStemPeaks;
    std::atomic<bool> mStemPeaksPending{false};
    std::atomic<bool> mStemStateDirty{false};
    std::shared_ptr<net::CancelToken> mStemDownloadCancel;
    std::thread mStemThread;

    // ── Smart Metronome beat grid & sync ─────────────────────────────
    std::atomic<bool> mSmartMetronomeEnabled{false};
    std::atomic<bool> mBeatGridValid{false};
    std::atomic<double> mGridBpm{120.0};
    std::atomic<int> mGridTimeSigNum{4};
    std::atomic<int> mGridTimeSigDen{4};
    std::atomic<double> mGridOffsetSec{0.0};
    std::atomic<double> mGridConfidence{0.0};
    std::atomic<bool> mGridFromDrums{false};
    std::atomic<bool> mSmartMetronomeDirty{false};
    std::function<void(double bpm, int timeSigNum, int timeSigDen)> mOnSyncMetronome;
};
} // namespace guitarfx
