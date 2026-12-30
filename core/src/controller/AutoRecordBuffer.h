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
/// Where a block starts in the click's bar, and that bar, in samples. No bar: no click.
struct ClickPosition
{
    double sinceLine = 0.0;
    double bar = 0.0;
};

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
    /// How far the click may drift from where its bar lines were and still be the same click.
    static constexpr double kClickDriftSeconds = 0.02;

    using InputFold = RiffRecorder::InputFold;

    /// A stretch of playing in Recording's samples: where it starts, and where the last sound in it
    /// was (with its ring-out). The rest is what BarCut.h finds its bars by.
    struct Segment
    {
        std::int64_t start = 0;
        std::int64_t end = 0;
        /// Its first note, or the bar line the last riff was cut at when it goes on from there.
        /// Before 0 when that has been overwritten.
        std::int64_t firstNote = 0;
        std::int64_t lastSound = 0;
        /// Going on from a cut: the first note after a silence, and where that silence began. -1: none.
        std::int64_t nextNote = -1;
        std::int64_t nextNoteAfter = 0;
        /// A bar line of the click and its bar, when one ran unbroken through the playing. 0: none did.
        double clickLine = 0.0;
        double clickBar = 0.0;
    };

    struct Recording
    {
        std::vector<float> left;
        std::vector<float> right; ///< Empty for a mono input
        double sampleRate = 0.0;
        std::vector<Segment> segments; ///< Oldest first; never empty when there is audio
        std::size_t performance = 0;   ///< The segment that is the last thing played
        std::int64_t end = 0;          ///< Where it ends, for ClearTo()
    };

    struct Status
    {
        std::int64_t filled = 0;      ///< Samples a Read() would give
        std::int64_t performance = 0; ///< Samples in the last thing played
        bool paused = true;           ///< In silence: waiting for the next note
        std::int64_t end = 0;         ///< As a Recording's
        std::int64_t lastSound = 0;   ///< The newest there is, counted as `end` is
        Segment segment;              ///< The last thing played, as Read() would give it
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
    /// Forgets everything up to `end`, a Recording's: it has been saved or thrown away. What was
    /// played after it stays, and is a recording of its own. `onBarLine`: a riff was cut to its bars
    /// there, and what goes on from it counts its own from the same line.
    void ClearTo(std::int64_t end, bool onBarLine = false);

    /// Bytes Configure() would allocate.
    [[nodiscard]] static std::size_t BytesFor(double sampleRate, std::int64_t windowSamples, bool stereo) noexcept;

    // ── Audio thread ─────────────────────────────────────────────────────────────────
    /// One block of the device input (`inputs[1]` may be null), and the click it was played to.
    void Process(const float* const* inputs, int numSamples, InputFold fold, ClickPosition click = {}) noexcept;

  private:
    struct Ring;

    /// What the window has at `end`, a count of samples: from where, and the segments in it.
    struct Held
    {
        std::int64_t from = 0;
        std::vector<Segment> segments;
    };

    [[nodiscard]] static Held HeldAt(const Ring& ring, std::int64_t end);
    [[nodiscard]] static std::vector<Segment> SegmentsIn(const Ring& ring, std::int64_t from, std::int64_t to);
    [[nodiscard]] static std::size_t PickPerformance(const std::vector<Segment>& segments, double sampleRate);

    std::unique_ptr<Ring> mRing; ///< Owned by the message side
    std::atomic<Ring*> mLive{nullptr};
    std::atomic<bool> mInBlock{false};
    std::int64_t mWrittenBefore = 0; ///< Samples recorded into the rings before this one
};
} // namespace guitarfx
