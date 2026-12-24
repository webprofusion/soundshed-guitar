#pragma once

// AutoRecordBuffer — the last stretch of dry guitar, kept in memory so it can be saved after it was
// played (docs/plans/auto-record.md).
//
// It holds seconds of playing, not of clock time. After kPauseAfterSeconds of silence it pauses, so
// putting the guitar down does not push the performance out. Playing again starts a new segment,
// from kLeadInSeconds before the note. Rests shorter than the pause are recorded as they were, so
// the timing inside a performance is never altered.
//
// Threads. Process() runs on the audio thread, outside the DSP lock: a block the engine gives up
// because the lock is held is still recorded. It never locks, waits or allocates. Everything else is
// the message side; its calls must not overlap one another (AutoRecordService holds a mutex).
// Configure() swaps the storage through an atomic pointer and frees the old one once the audio
// thread is out of it. Read() copies while recording goes on: the ring is longer than the window it
// answers for, and a copy the writer has caught up with is thrown away and taken again.

#include "controller/RiffRecorder.h"

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <vector>

namespace guitarfx
{
class AutoRecordBuffer
{
  public:
    static constexpr double kPauseAfterSeconds = 8.0;
    static constexpr double kLeadInSeconds = 0.25;
    /// A segment sounding for less than this is a knock or a tuning pluck: a longer one is
    /// preferred as "the last thing played".
    static constexpr double kPerformanceSeconds = 3.0;
    /// Kept after the last sound, for the notes to ring out.
    static constexpr double kRingOutSeconds = 1.0;

    using InputFold = RiffRecorder::InputFold;

    /// A stretch of playing in Recording's samples: where it starts, and where the last sound in it
    /// was (with its ring-out).
    struct Segment
    {
        std::int64_t start = 0;
        std::int64_t end = 0;
    };

    struct Recording
    {
        std::vector<float> left;
        std::vector<float> right; ///< Empty for a mono input
        double sampleRate = 0.0;
        std::vector<Segment> segments; ///< Oldest first; never empty when there is audio
        std::size_t performance = 0;   ///< The segment that is the last thing played
    };

    struct Status
    {
        std::int64_t filled = 0;      ///< Samples a Read() would give
        std::int64_t performance = 0; ///< Samples in the last thing played
        bool paused = true;           ///< In silence: waiting for the next note
    };

    AutoRecordBuffer();
    ~AutoRecordBuffer();
    AutoRecordBuffer(const AutoRecordBuffer&) = delete;
    AutoRecordBuffer& operator=(const AutoRecordBuffer&) = delete;

    // ── Message side ─────────────────────────────────────────────────────────────────
    /// Storage for `windowSamples` of one or two channels, empty. 0 samples: off, all memory freed.
    void Configure(double sampleRate, std::int64_t windowSamples, bool stereo);
    [[nodiscard]] Status Poll() const;
    /// Everything in the window. False when there is nothing in it.
    [[nodiscard]] bool Read(Recording& out) const;

    /// Bytes Configure() would allocate.
    [[nodiscard]] static std::size_t BytesFor(double sampleRate, std::int64_t windowSamples, bool stereo) noexcept;

    // ── Audio thread ─────────────────────────────────────────────────────────────────
    /// One block of the device input (`inputs[1]` may be null).
    void Process(const float* const* inputs, int numSamples, InputFold fold) noexcept;

  private:
    struct Ring;

    [[nodiscard]] static std::vector<Segment> SegmentsIn(const Ring& ring, std::int64_t from, std::int64_t to);
    [[nodiscard]] static std::size_t PickPerformance(const std::vector<Segment>& segments, double sampleRate);

    std::unique_ptr<Ring> mRing; ///< Owned by the message side
    std::atomic<Ring*> mLive{nullptr};
    std::atomic<bool> mInBlock{false};
};
} // namespace guitarfx
