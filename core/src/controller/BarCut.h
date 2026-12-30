#pragma once

// BarCut — which whole bars of a performance Keep and Continue saves (docs/plans/auto-record.md).
//
// Bar lines are `origin + n * bar`. With a click that ran through the performance the origin is a line
// of the click; without one it is the first note, or the line an earlier riff was cut at. Positions
// are samples in AutoRecordBuffer's Recording; one before 0 has been overwritten, and still says where
// the lines are.

#include "controller/AutoRecordBuffer.h"

#include <algorithm>
#include <cmath>
#include <cstdint>

namespace guitarfx
{
struct BarCut
{
    std::int64_t start = 0;
    std::int64_t end = 0; ///< May be ahead of what is recorded, by up to half a bar
    int bars = 0;         ///< 0: less than half a bar, nothing to keep
    bool playing = false; ///< The last sound is so recent that the performance goes on
    bool onClick = false; ///< The lines are the click's
};

struct BarMeter
{
    double bar = 0.0; ///< Samples in a bar at the tempo and meter set now
    int beats = 4;
    /// How much later than the click a note played on it is recorded: the device's round trip.
    double align = 0.0;
};

/// `now` is the end of the recording, and `quiet` how long after its last sound a performance is over.
[[nodiscard]] inline BarCut CutToBars(const AutoRecordBuffer::Segment& performance, const BarMeter& meter,
                                      std::int64_t now, std::int64_t quiet)
{
    BarCut cut;

    if (!(meter.bar >= 1.0))
    {
        return cut;
    }

    const auto held = static_cast<double>(performance.start);
    auto first = static_cast<double>(performance.firstNote);

    // The end of a note cut by the last riff, then silence: not where this performance starts.
    if (performance.nextNote >= 0 && static_cast<double>(performance.nextNoteAfter) - first < 0.5 * meter.bar)
    {
        first = static_cast<double>(performance.nextNote);
    }

    double line = first;
    double earliest = std::max(held, first);
    // Another tempo or meter set since: the click it was played to says nothing about these bars.
    cut.onClick = performance.clickBar > 0.0 && std::abs(performance.clickBar - meter.bar) < 0.5;

    if (cut.onClick)
    {
        // A pickup of more than half a beat is outside; a note a little early is in.
        line = performance.clickLine + meter.align;
        earliest = std::max(held, first - 0.5 * meter.bar / std::max(1, meter.beats));
    }

    // A sample's grace: the recording starts at a line rounded to one.
    const double start = line + std::ceil((earliest - 1.0 - line) / meter.bar) * meter.bar;
    cut.playing = now - performance.lastSound < quiet;
    const auto until = static_cast<double>(cut.playing ? now : performance.lastSound);
    cut.bars = std::max(0, static_cast<int>(std::floor((until - start) / meter.bar + 0.5)));
    cut.start = std::max(performance.start, static_cast<std::int64_t>(std::llround(start)));
    cut.end = static_cast<std::int64_t>(std::llround(start + cut.bars * meter.bar));
    return cut;
}
} // namespace guitarfx
