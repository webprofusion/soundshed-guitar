#pragma once

#include "dsp/MultiPresetMixer.h"
#include "dsp/TransportClock.h"
#include "IPluginHost.h"

#include <atomic>
#include <cstddef>
#include <functional>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class DemoPreviewService
{
  public:
    DemoPreviewService(IPluginHost& host, MultiPresetMixer& mixer, std::mutex& dspMutex,
                       std::atomic<bool>& signalTestActive,
                       std::function<void(const std::string&, const std::string&)> reportError,
                       std::function<void(const std::string&)> sendMessage);

    void MixIntoInput(float** inputs, int numSamples);

    /// `payload["audio"]` is the clip; an optional `payload["region"]`
    /// (`{startSec, endSec, looping}`) confines playback to a sub-range and
    /// optionally repeats it.
    void StartPreview(const nlohmann::json& payload);

    /// Plays audio file bytes (WAV, AIFF or MP3) into the input; with `loop` it repeats
    /// seamlessly until stopped, rather than completing.
    void StartPreviewFromBytes(const std::vector<std::uint8_t>& bytes, const std::string& id, const std::string& title,
                               bool loop);
    /// Plays a mono signal rendered at `sampleRate` into the input once. With `announce` the UI hears
    /// that it started and finished, as for any preview; without, it is a sound too short to report,
    /// such as one note. Whatever was playing gives way, its last moment fading under the new start.
    /// With `barClock`, and its metronome clicking, the signal waits for the next bar line so it is
    /// in time with the click; what was playing then stops at once. Returns the wait, in seconds.
    /// `gain` is the initial live playback gain (can be updated while playing via SetPlaybackGain).
    /// When `excludeFromTuner` is true, the tuner / Scale Guide LISTEN reads the raw user input
    /// ahead of this playback so synthetic tones are never heard as guitar input.
    double StartPreviewFromSamples(std::vector<float> samples, double sampleRate, const std::string& id,
                                   const std::string& title, bool announce, const TransportClock* barClock = nullptr,
                                   float gain = 1.0f, bool excludeFromTuner = false);
    /// Live playback gain applied on the audio thread (smoothly ramped to avoid zipper noise).
    void SetPlaybackGain(float gain);
    void StopPreview();
    void OnIdle();
    [[nodiscard]] bool IsPreviewActive() const;
    [[nodiscard]] bool IsExcludedFromTuner() const noexcept;

    /// Retargets the region of the *currently playing* preview, so dragging a
    /// pair of trim markers retunes the loop without restarting the clip. When
    /// the start moves, playback jumps to it (over a short crossfade), for the
    /// user to hear where the clip now starts; true then.
    /// Message-thread only: it re-renders the wrap crossfade, which must never
    /// happen on the audio thread. An inverted or degenerate pair clears the
    /// region (whole clip, played once). No-op with nothing playing.
    bool SetPreviewRegion(double startSec, double endSec, bool looping);

    /// Like SetPreviewRegion, but specified in [0, 1] ratios of the currently
    /// loaded preview buffer so it works for both captured takes and library takes.
    bool SetPreviewRegionByRatio(double startRatio, double endRatio, bool looping);

  private:
    // Grants DemoPreviewServiceTestAccess (core/tests/DemoPreviewLoopTests.cpp)
    // the private surface needed to drive the loop wrap synchronously against a
    // synthetic buffer — no base64, no decode, no audio device.
    friend struct DemoPreviewServiceTestAccess;

    struct DemoAudioBuffer
    {
        std::string id;
        std::string title;
        double sampleRate = 0.0;
        int channels = 0;
        std::vector<std::vector<float>> channelSamples;
        bool announce = true;
    };

    /// The slice of the clip to play, whether to repeat it, and the wrap
    /// crossfade — precomputed together so the audio thread only ever copies.
    ///
    /// Repeating a clip by seeking back to the start puts a discontinuity at
    /// the wrap, which reads as a click every cycle — the one artefact you
    /// cannot un-hear when a riff repeats. `carryL/R` hold an equal-power blend
    /// of the frames either side of the seam, computed once on the message
    /// thread; the audio thread plays them out across the wrap and resumes at
    /// `startFrame + carry size`. Empty when not looping. Bundled into one
    /// immutable object so bounds, the repeat flag and the crossfade can never
    /// be observed half-updated: a change builds a new one and swaps the
    /// pointer.
    struct PreviewRegion
    {
        std::size_t startFrame = 0;
        std::size_t endFrame = 0; // exclusive
        bool looping = false;
        std::vector<float> carryL;
        std::vector<float> carryR;
    };

    /// Builds the region bounds and, when looping, their wrap crossfade.
    /// Returns null when the range is degenerate or falls outside the clip —
    /// the caller treats that as "play the whole thing once" rather than an
    /// error, because it is reachable just by dragging a marker past its
    /// partner.
    void StartDecodedPreview(const std::vector<std::uint8_t>& bytes, const std::string& id, const std::string& title,
                             const nlohmann::json* region, bool loopWhole);

    [[nodiscard]] static std::shared_ptr<const PreviewRegion> BuildRegion(
        const std::shared_ptr<DemoAudioBuffer>& buffer, double startSec, double endSec, bool looping);

    IPluginHost& mHost;
    MultiPresetMixer& mPresetMixer;
    std::mutex& mDSPMutex;
    std::atomic<bool>& mSignalTestActive;
    std::function<void(const std::string&, const std::string&)> mReportError;
    std::function<void(const std::string&)> mSendMessage;

    std::shared_ptr<DemoAudioBuffer> mDemoAudioBuffer;
    std::atomic<size_t> mDemoAudioCursor{0};
    std::atomic<bool> mDemoAudioActive{false};
    std::atomic<bool> mExcludeFromTuner{false};

    // Null unless the current preview is confined to a range. Read on the audio
    // thread via an atomic load of the shared_ptr, so a swap can never tear.
    std::shared_ptr<const PreviewRegion> mPreviewRegion;

    // Audio-thread only: how far through the wrap crossfade we are. Past the
    // carry's size means "not currently crossfading".
    std::size_t mCarryPos = 0;

    // The crossfade from where playback was to a start marker that moved, and how much of it has
    // played. Under the DSP lock, which the audio thread holds in MixIntoInput.
    std::vector<float> mJumpL;
    std::vector<float> mJumpR;
    std::size_t mJumpPos = 0;

    // Audio-thread only, set under the DSP lock with the buffer: frames of silence still to go
    // before a preview that is waiting for the metronome's bar line.
    std::size_t mStartDelay = 0;

    // Live playback gain (written on message thread, smoothly ramped on audio thread).
    std::atomic<float> mTargetGain{1.0f};
    float mCurrentGain = 1.0f;
};
} // namespace guitarfx
