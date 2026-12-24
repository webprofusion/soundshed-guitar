#include "controller/AutoRecordBuffer.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <limits>
#include <thread>

namespace guitarfx
{
namespace
{
/// The input is taken in steps of at most this, each judged loud or quiet as a whole.
constexpr int kStep = 256;
constexpr std::size_t kMaxSegments = 64;
/// The ring's margin over the window: how far the writer may run on while Read() copies.
constexpr double kMarginSeconds = 2.0;

/// The noise floor is the quietest 50 ms of the last 4 s.
constexpr double kFloorWindowSeconds = 0.05;
constexpr std::size_t kFloorWindows = 80;
/// Sound is 6 dB over the floor, from riff capture's -60 dBFS up to -40 dBFS: a floor above that is
/// playing, not noise.
constexpr float kOverFloor = 2.0f;
constexpr float kMaxThreshold = 0.01f;

std::int64_t Samples(double seconds, double sampleRate)
{
    return static_cast<std::int64_t>(std::llround(seconds * sampleRate));
}
} // namespace

struct AutoRecordBuffer::Ring
{
    Ring(double rate, std::int64_t windowSamples, bool isStereo)
        : sampleRate(rate), window(windowSamples), capacity(windowSamples + Samples(kMarginSeconds, rate)),
          leadIn(std::max<std::int64_t>(kStep, Samples(kLeadInSeconds, rate))),
          pauseAfter(Samples(kPauseAfterSeconds, rate)), ringOut(Samples(kRingOutSeconds, rate)),
          floorWindow(std::max<std::int64_t>(1, Samples(kFloorWindowSeconds, rate))), stereo(isStereo)
    {
        const std::size_t channels = stereo ? 2 : 1;

        for (std::size_t c = 0; c < channels; ++c)
        {
            audio[c].assign(static_cast<std::size_t>(capacity), 0.0f);
            lead[c].assign(static_cast<std::size_t>(leadIn), 0.0f);
        }

        floors.fill(0.0f);
    }

    // ── Audio thread ──
    void Step(const float* const* channels, int count) noexcept
    {
        const std::size_t channelCount = stereo ? 2 : 1;
        float peak = 0.0f;

        for (std::size_t c = 0; c < channelCount; ++c)
        {
            for (int i = 0; i < count; ++i)
            {
                peak = std::max(peak, std::abs(channels[c][i]));
            }
        }

        const std::int64_t cleared = restartAfter.load(std::memory_order_relaxed);

        if (cleared != kNone)
        {
            restartAfter.store(kNone, std::memory_order_relaxed);
            const std::size_t last = segmentCount.load(std::memory_order_relaxed) - 1;

            // Silent since what was cleared: the next note starts a segment, as after a pause.
            if (!paused.load(std::memory_order_relaxed) &&
                sounds[last % kMaxSegments].load(std::memory_order_relaxed) <= cleared)
            {
                paused.store(true, std::memory_order_relaxed);
                leadAt = 0;
            }
        }

        const bool loud = peak > Threshold();
        NoteFloor(peak, count);
        std::int64_t at = written.load(std::memory_order_relaxed);

        if (paused.load(std::memory_order_relaxed))
        {
            for (std::size_t c = 0; c < channelCount; ++c)
            {
                Copy(channels[c], count, lead[c], leadIn, leadAt);
            }

            leadAt += count;

            if (!loud)
            {
                return;
            }

            // The note that ends the pause, and what led up to it.
            const std::size_t segment = segmentCount.load(std::memory_order_relaxed);
            starts[segment % kMaxSegments].store(at, std::memory_order_relaxed);
            const std::int64_t held = std::min(leadAt, leadIn);

            for (std::size_t c = 0; c < channelCount; ++c)
            {
                for (std::int64_t i = 0; i < held; ++i)
                {
                    audio[c][static_cast<std::size_t>((at + i) % capacity)] =
                        lead[c][static_cast<std::size_t>((leadAt - held + i) % leadIn)];
                }
            }

            at += held;
            sounds[segment % kMaxSegments].store(at, std::memory_order_relaxed);
            segmentCount.store(segment + 1, std::memory_order_release);
            paused.store(false, std::memory_order_relaxed);
            quiet = 0;
            written.store(at, std::memory_order_release);
            return;
        }

        for (std::size_t c = 0; c < channelCount; ++c)
        {
            Copy(channels[c], count, audio[c], capacity, at);
        }

        at += count;

        if (loud)
        {
            quiet = 0;
            sounds[(segmentCount.load(std::memory_order_relaxed) - 1) % kMaxSegments].store(at,
                                                                                            std::memory_order_relaxed);
        }
        else
        {
            quiet += count;

            if (quiet >= pauseAfter)
            {
                paused.store(true, std::memory_order_relaxed);
                leadAt = 0;
            }
        }

        written.store(at, std::memory_order_release);
    }

    static void Copy(const float* source, int count, std::vector<float>& target, std::int64_t size,
                     std::int64_t at) noexcept
    {
        const std::int64_t offset = at % size;
        const std::int64_t first = std::min<std::int64_t>(count, size - offset);
        std::copy_n(source, first, target.data() + offset);
        std::copy_n(source + first, count - first, target.data());
    }

    [[nodiscard]] float Threshold() const noexcept
    {
        return std::clamp(floor * kOverFloor, RiffRecorder::kArmThreshold, kMaxThreshold);
    }

    void NoteFloor(float peak, int count) noexcept
    {
        floorPeak = std::max(floorPeak, peak);
        floorSamples += count;

        if (floorSamples < floorWindow)
        {
            return;
        }

        floors[floorAt] = floorPeak;
        floorAt = (floorAt + 1) % kFloorWindows;
        floorPeak = 0.0f;
        floorSamples = 0;
        floor = *std::min_element(floors.begin(), floors.end());
    }

    const double sampleRate;
    const std::int64_t window;
    const std::int64_t capacity;
    const std::int64_t leadIn;
    const std::int64_t pauseAfter;
    const std::int64_t ringOut;
    const std::int64_t floorWindow;
    const bool stereo;

    std::array<std::vector<float>, 2> audio;
    /// Samples ever recorded; the ring holds the last `capacity`. Goes on from the ring before it, so
    /// that a Recording's end means nothing in a later ring.
    std::atomic<std::int64_t> written{0};
    static constexpr std::int64_t kNone = -1;
    std::atomic<std::int64_t> restartAfter{kNone}; ///< ClearTo()'s word to the audio thread
    std::atomic<bool> paused{true};
    /// Segment n is at n % kMaxSegments: where it starts, and the end of its last sound.
    std::array<std::atomic<std::int64_t>, kMaxSegments> starts{};
    std::array<std::atomic<std::int64_t>, kMaxSegments> sounds{};
    std::atomic<std::size_t> segmentCount{0};

    std::int64_t clearedTo = 0; ///< Message side only: nothing before this is held

    // Audio thread only.
    std::array<std::vector<float>, 2> lead; ///< The last moments of a pause
    std::int64_t leadAt = 0;
    std::int64_t quiet = 0;
    std::array<float, kFloorWindows> floors{}; ///< Zero at first: a floor is known after 4 s
    std::size_t floorAt = 0;
    std::int64_t floorSamples = 0;
    float floorPeak = 0.0f;
    float floor = 0.0f;
};

AutoRecordBuffer::AutoRecordBuffer() = default;

AutoRecordBuffer::~AutoRecordBuffer()
{
    Configure(0.0, 0, false);
}

std::size_t AutoRecordBuffer::BytesFor(double sampleRate, std::int64_t windowSamples, bool stereo) noexcept
{
    const std::int64_t samples = windowSamples + Samples(kMarginSeconds + kLeadInSeconds, sampleRate);
    return static_cast<std::size_t>(std::max<std::int64_t>(0, samples)) * (stereo ? 2 : 1) * sizeof(float);
}

void AutoRecordBuffer::Configure(double sampleRate, std::int64_t windowSamples, bool stereo)
{
    std::unique_ptr<Ring> next;

    if (sampleRate > 0.0 && windowSamples > 0)
    {
        next = std::make_unique<Ring>(sampleRate, windowSamples, stereo);
    }

    // Both this pair and Process()'s are sequentially consistent, so either the audio thread's next
    // block sees that the ring is gone, or the block still using it shows here as mInBlock.
    mLive.store(nullptr);

    while (mInBlock.load())
    {
        std::this_thread::yield();
    }

    if (mRing)
    {
        mWrittenBefore = mRing->written.load(std::memory_order_acquire);
    }

    mRing = std::move(next);

    if (mRing)
    {
        mRing->written.store(mWrittenBefore, std::memory_order_relaxed);
        mRing->clearedTo = mWrittenBefore;
        mLive.store(mRing.get());
    }
}

void AutoRecordBuffer::Process(const float* const* inputs, int numSamples, InputFold fold) noexcept
{
    if (!inputs || !inputs[0] || numSamples <= 0)
    {
        return;
    }

    mInBlock.store(true);
    Ring* const ring = mLive.load();

    if (ring)
    {
        const float* const left = inputs[0];
        const float* const right = inputs[1] ? inputs[1] : left;
        std::array<float, kStep> mixed{};

        for (int at = 0; at < numSamples; at += kStep)
        {
            const int count = std::min(kStep, numSamples - at);
            const float* channels[2] = {left + at, right + at};

            if (fold == InputFold::Right)
            {
                channels[0] = right + at;
            }
            else if (fold == InputFold::Left)
            {
                channels[1] = left + at;
            }
            else if (fold == InputFold::Sum || !ring->stereo)
            {
                // Stereo input into a mono ring: only until the service has swapped the ring.
                for (int i = 0; i < count; ++i)
                {
                    mixed[static_cast<std::size_t>(i)] = 0.5f * (left[at + i] + right[at + i]);
                }

                channels[0] = mixed.data();
                channels[1] = mixed.data();
            }

            ring->Step(channels, count);
        }
    }

    mInBlock.store(false);
}

std::vector<AutoRecordBuffer::Segment> AutoRecordBuffer::SegmentsIn(const Ring& ring, std::int64_t from,
                                                                    std::int64_t to)
{
    std::vector<Segment> segments;
    const std::size_t count = ring.segmentCount.load(std::memory_order_acquire);
    const std::size_t first = count > kMaxSegments ? count - kMaxSegments : 0;

    for (std::size_t n = first; n < count; ++n)
    {
        const std::int64_t start = ring.starts[n % kMaxSegments].load(std::memory_order_relaxed);
        const std::int64_t next = n + 1 < count ? ring.starts[(n + 1) % kMaxSegments].load(std::memory_order_relaxed)
                                                : std::numeric_limits<std::int64_t>::max();
        const std::int64_t sound = ring.sounds[n % kMaxSegments].load(std::memory_order_relaxed);
        const std::int64_t begin = std::max(start, from);
        const std::int64_t end = std::min({sound + ring.ringOut, next, to});

        // One whose playing has all been overwritten has only its silence left.
        if (end > begin && sound > from)
        {
            segments.push_back({begin - from, end - from});
        }
    }

    return segments;
}

AutoRecordBuffer::Held AutoRecordBuffer::HeldAt(const Ring& ring, std::int64_t end)
{
    Held held;
    held.from = std::max(end - ring.window, ring.clearedTo);
    held.segments = SegmentsIn(ring, held.from, end);

    // Only the silence after what was cleared, or that silence ahead of the first note since.
    if (held.from == ring.clearedTo)
    {
        const std::int64_t silence = held.segments.empty() ? end - held.from : held.segments.front().start;
        held.from += silence;

        for (Segment& segment : held.segments)
        {
            segment.start -= silence;
            segment.end -= silence;
        }
    }

    return held;
}

std::size_t AutoRecordBuffer::PickPerformance(const std::vector<Segment>& segments, double sampleRate)
{
    const std::int64_t enough = Samples(kPerformanceSeconds + kRingOutSeconds, sampleRate);

    for (std::size_t n = segments.size(); n-- > 0;)
    {
        if (segments[n].end - segments[n].start >= enough)
        {
            return n;
        }
    }

    return segments.empty() ? 0 : segments.size() - 1;
}

AutoRecordBuffer::Status AutoRecordBuffer::Poll() const
{
    Status status;

    if (!mRing)
    {
        return status;
    }

    const std::int64_t end = mRing->written.load(std::memory_order_acquire);
    const Held held = HeldAt(*mRing, end);
    status.filled = end - held.from;
    status.paused = mRing->paused.load(std::memory_order_relaxed);

    if (!held.segments.empty())
    {
        const Segment& segment = held.segments[PickPerformance(held.segments, mRing->sampleRate)];
        status.performance = segment.end - segment.start;
    }

    return status;
}

bool AutoRecordBuffer::Read(Recording& out) const
{
    if (!mRing)
    {
        return false;
    }

    const Ring& ring = *mRing;
    // What the writer may have touched beyond what it has published: one step, or a pause's lead-in.
    const std::int64_t unpublished = ring.leadIn + kStep;

    for (int attempt = 0; attempt < 4; ++attempt)
    {
        const std::int64_t end = ring.written.load(std::memory_order_acquire);
        Held held = HeldAt(ring, end);
        const std::int64_t begin = held.from;
        const std::int64_t length = end - begin;

        if (length <= 0)
        {
            return false;
        }

        const auto copy = [&](const std::vector<float>& source, std::vector<float>& target) {
            target.resize(static_cast<std::size_t>(length));
            const std::int64_t offset = begin % ring.capacity;
            const std::int64_t first = std::min(length, ring.capacity - offset);
            std::copy_n(source.data() + offset, first, target.data());
            std::copy_n(source.data(), length - first, target.data() + first);
        };

        copy(ring.audio[0], out.left);
        out.right.clear();

        if (ring.stereo)
        {
            copy(ring.audio[1], out.right);
        }

        out.sampleRate = ring.sampleRate;
        out.segments = std::move(held.segments);
        out.end = end;

        if (ring.written.load(std::memory_order_acquire) + unpublished - begin <= ring.capacity)
        {
            if (out.segments.empty())
            {
                out.segments.push_back({0, length});
            }

            out.performance = PickPerformance(out.segments, out.sampleRate);
            return true;
        }
    }

    return false;
}

void AutoRecordBuffer::ClearTo(std::int64_t end)
{
    if (!mRing || end <= mRing->clearedTo)
    {
        return;
    }

    mRing->clearedTo = end;
    mRing->restartAfter.store(end, std::memory_order_relaxed);
}
} // namespace guitarfx
