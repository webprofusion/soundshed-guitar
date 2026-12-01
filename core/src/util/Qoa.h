#pragma once

#include <cstdint>
#include <filesystem>
#include <optional>
#include <vector>

namespace guitarfx::util
{
struct DecodedQoa
{
    int sampleRate = 0;
    int channels = 0;
    std::vector<std::vector<float>> channelSamples;
};

/// Encodes stereo floating-point audio (clamped to [-1, 1]) into standard QOA
/// (Quite OK Audio, ~3.2 bits/sample, sample-exact with zero encoder delay).
/// Returns an empty vector on invalid input.
[[nodiscard]] std::vector<std::uint8_t> EncodeStereoQoa(const std::vector<float>& left,
                                                        const std::vector<float>& right, int sampleRate);

/// Writes QOA bytes produced by EncodeStereoQoa to disk, creating parent
/// directories as needed. Returns false on invalid input or any I/O failure.
[[nodiscard]] bool WriteStereoQoa(const std::filesystem::path& path, const std::vector<float>& left,
                                  const std::vector<float>& right, int sampleRate);

/// Decodes a standard QOA byte stream into per-channel float samples in [-1, 1].
[[nodiscard]] std::optional<DecodedQoa> DecodeQoa(const std::vector<std::uint8_t>& bytes);
} // namespace guitarfx::util
