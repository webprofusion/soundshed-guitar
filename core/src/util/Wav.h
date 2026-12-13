#pragma once

#include <cstdint>
#include <filesystem>
#include <optional>
#include <span>
#include <vector>

namespace guitarfx
{
enum class SampleRateConversionQuality;
}

namespace guitarfx::util
{
struct DecodedWav
{
    double sampleRate = 0.0;
    int channels = 0;
    int bitsPerSample = 0;
    std::vector<std::vector<double>> channelSamples;
};

[[nodiscard]] std::optional<DecodedWav> DecodePcmWav(const std::vector<std::uint8_t>& bytes);

/// Detects a 2-channel recording that is actually mono — either one channel is
/// silent / hardware noise floor (an unplugged second input), one channel is
/// heavily attenuated correlated crosstalk from the other, or (when
/// `collapseIdentical` is true) both channels are bit-identical dual-mono — and
/// collapses `wav` to 1 channel holding the active signal. Genuine stereo
/// recordings are left untouched. Returns true if collapsed.
bool CollapseMonoStereoWav(DecodedWav& wav, bool collapseIdentical = true);

/// Detects a stereo buffer where one side is effectively silent / noise floor
/// or heavily attenuated correlated crosstalk, and copies the active channel
/// onto the silent channel in place. Leaves identical L/R and genuine stereo
/// untouched. Returns true if folded.
bool FoldSilentStereoChannel(std::vector<float>& left, std::vector<float>& right);

[[nodiscard]] std::vector<std::vector<float>> ConvertToSampleRate(const DecodedWav& wav, double targetRate);
[[nodiscard]] std::vector<std::vector<float>> ConvertToSampleRate(const DecodedWav& wav, double targetRate,
                                                                  guitarfx::SampleRateConversionQuality quality);

/// Encodes interleaved stereo 16-bit PCM WAV bytes. Samples are clamped to
/// [-1, 1]. Returns an empty vector if the channels are empty, mismatched in
/// length, or the sample rate is not positive.
[[nodiscard]] std::vector<std::uint8_t> EncodeStereo16BitWav(const std::vector<float>& left,
                                                             const std::vector<float>& right, int sampleRate);

/// EncodeStereo16BitWav for any number of channels from 1 to 8, interleaved in the order
/// given. Same clamping and the same empty result for empty or mismatched channels.
[[nodiscard]] std::vector<std::uint8_t> Encode16BitWav(std::span<const std::vector<float>* const> channels,
                                                       int sampleRate);

/// 32-bit IEEE float WAV bytes, 1 to 8 channels, samples as they are (not clamped): a looper
/// project keeps its headroom and nothing is dithered. Empty for empty or mismatched channels.
[[nodiscard]] std::vector<std::uint8_t> Encode32BitFloatWav(std::span<const std::vector<float>* const> channels,
                                                            int sampleRate);

/// Mono 24-bit signed little-endian PCM WAV bytes (clamped to [-1, 1]; non-finite values become 0).
/// Empty when `samples` is empty or `sampleRate` is not positive.
[[nodiscard]] std::vector<std::uint8_t> EncodeMono24BitWav(const std::vector<float>& samples, int sampleRate);

/// Writes the bytes produced by EncodeStereo16BitWav to disk, creating parent
/// directories as needed. Returns false on invalid input or any I/O failure.
[[nodiscard]] bool WriteStereo16BitWav(const std::filesystem::path& path, const std::vector<float>& left,
                                       const std::vector<float>& right, int sampleRate);

/// Header fields of a WAV file, read without decoding sample data. Used by
/// the folder browser to surface IR/cab metadata cheaply.
struct WavHeaderInfo
{
    std::uint32_t sampleRate = 0;
    std::uint16_t channels = 0;
    std::uint16_t bitsPerSample = 0;
    double durationSec = 0.0;
    bool valid = false;
};

/// Reads just the header of a WAV file. `valid` is false when the file is
/// missing or is not a readable RIFF/WAVE container.
[[nodiscard]] WavHeaderInfo ProbeWavHeader(const std::filesystem::path& wavFilePath);
} // namespace guitarfx::util
