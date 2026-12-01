#pragma once

// BeatGridAnalyzer — offline tempo (BPM), time signature, and downbeat phase estimator
// for the Practice Tool's Smart Metronome.
//
// Runs on either the full backing track or (preferably, when stems are separated) the
// isolated Drums stem, producing a regular bar/beat grid that PracticeToolService uses
// to phase-lock MetronomeService and sync all tempo-aware effects.

#include <cstddef>
#include <vector>

namespace guitarfx
{
struct BeatGridAnalysis
{
    bool valid = false;
    double bpm = 120.0;            // detected native track BPM (at 1.0x speed)
    int timeSigNum = 4;            // numerator (e.g. 4, 3, 6)
    int timeSigDen = 4;            // denominator (e.g. 4, 8)
    double firstDownbeatSec = 0.0; // offset in seconds of bar 1 beat 1 (in [0, barSec))
    double confidence = 0.0;       // 0..1 heuristic confidence
    bool fromDrumsStem = false;    // true when analyzed from the isolated Drums stem
};

class BeatGridAnalyzer
{
  public:
    /// Analyzes stereo (or mono, if right is empty) audio at `sampleRate` Hz.
    /// Fast enough to run offline in ~50-200 ms for a typical 3-5 minute song.
    [[nodiscard]] static BeatGridAnalysis Analyze(const std::vector<float>& left, const std::vector<float>& right,
                                                  double sampleRate, bool fromDrumsStem = false);
};
} // namespace guitarfx
