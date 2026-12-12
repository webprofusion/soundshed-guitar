#pragma once

/**
 * Tone3000Audio.h - Pure audio-file decoding, waveform peak calculation, snippet range
 * picking, silence validation, and 48 kHz mono 24-bit WAV encoding for Tone3000 Tone2Vec
 * Search by Audio in native UIs (mirroring core/ui/ts/tone3000WavEncoder.ts).
 */

#include "util/Wav.h"

#include <filesystem>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient::tone3000
{
inline constexpr int kTone2VecSampleRate = 48000;
inline constexpr double kTone2VecMinSeconds = 2.0;
inline constexpr double kTone2VecMaxSeconds = 60.0;
inline constexpr double kTone2VecDefaultSnippetSeconds = 6.0;
inline constexpr float kTone2VecSilenceRmsThreshold = 0.0005f;
inline constexpr std::size_t kTone2VecWaveformBins = 240;

struct Tone2VecGearFilter
{
    const char* id;
    const char* label;
    const char* apiGear; // empty means all NAM gear
};

[[nodiscard]] const std::vector<Tone2VecGearFilter>& Tone2VecGearFilters();
[[nodiscard]] const Tone2VecGearFilter& Tone2VecGearFilterById(const std::string& id);
[[nodiscard]] std::vector<std::string> MapTone2VecGearFilterToApi(const std::string& filterId);

struct DecodedSnippetSource
{
    std::string path;
    std::string fileName;
    int sampleRate = 0;
    int channels = 0;
    double durationSec = 0.0;
    double startSec = 0.0;
    double endSec = 0.0;
    std::vector<float> monoSamples;
    std::vector<float> peaks;
};

[[nodiscard]] std::vector<float> ComputePeakTrace(const std::vector<float>& samples, std::size_t bins);
[[nodiscard]] float ComputeRms(const std::vector<float>& samples);
[[nodiscard]] std::pair<double, double> PickInitialSnippetRange(double durationSec,
                                                                const std::vector<float>& monoSamples, int sampleRate);

/// Reads and decodes a WAV, AIFF, or MP3 file into a mono source with waveform peaks and an
/// initial 2-60 s active snippet window. Returns nullopt and populates `error` on failure.
[[nodiscard]] std::optional<DecodedSnippetSource> LoadAudioFileForTone2Vec(const std::filesystem::path& path,
                                                                           std::string& error);

/// Slices `[startSec, endSec]` from `source`, resamples to 48 kHz mono, validates duration and
/// non-silence, and returns 24-bit PCM WAV bytes ready for Tone3000's `/uploads` -> `/embeddings`.
[[nodiscard]] std::string BuildTone2VecSnippetWav(const DecodedSnippetSource& source, double startSec, double endSec,
                                                  std::string& error);
} // namespace guitarfx::uiclient::tone3000
