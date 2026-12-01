#pragma once

// StemSeparator — offline 6-stem neural audio separation (HTDemucs 6s via demucs.cpp)
// for the Practice Tool's experimental stem-mixing workflow.
//
// Runs strictly off the audio thread (on a dedicated background worker). Downloads the
// ~55 MB fp16 GGML weight file on first use into <userData>/models/stems/ with SHA-256
// verification, and caches separated stems on disk under <userData>/cache/stems/<hash>/
// so revisiting a song does not re-run neural inference.

#include "net/Http.h"

#include <array>
#include <atomic>
#include <cstdint>
#include <filesystem>
#include <functional>
#include <string>
#include <vector>

namespace guitarfx
{
inline constexpr int kStemCount = 6;

enum class StemId : int
{
    Drums = 0,
    Bass = 1,
    Other = 2,
    Vocals = 3,
    Guitar = 4,
    Piano = 5
};

[[nodiscard]] const char* StemIdKey(int index) noexcept;
[[nodiscard]] const char* StemDisplayName(int index) noexcept;
[[nodiscard]] int StemIndexFromKey(const std::string& key) noexcept;

struct StemBuffer
{
    std::vector<float> left;
    std::vector<float> right;
};

struct SeparatedStems
{
    double sampleRate = 0.0;
    std::size_t totalFrames = 0;
    std::array<StemBuffer, kStemCount> stems;
};

struct StemModelInfo
{
    static constexpr const char* kModelFileName = "ggml-model-htdemucs-6s-f16.bin";
    static constexpr const char* kModelUrl =
        "https://huggingface.co/datasets/Retrobear/demucs.cpp/resolve/main/ggml-model-htdemucs-6s-f16.bin";
    static constexpr const char* kModelSha256 =
        "09704f4ceae204e56e77d5eefd6ac71d7275be81fd507e6913371d59abcee856";
    static constexpr std::uint64_t kModelBytes = 54855129ULL;
};

class StemSeparator
{
  public:
    /// Progress callback: (fraction 0..1, human-readable stage message).
    using ProgressFn = std::function<void(float progress, const std::string& stage)>;

    /// Whether the core was built with local Demucs inference enabled.
    [[nodiscard]] static bool IsEngineAvailable() noexcept;

    /// Canonical path to the downloaded HTDemucs-6s weight file.
    [[nodiscard]] static std::filesystem::path ModelPath(const std::filesystem::path& userDataRoot);

    /// True if the weight file is already present on disk with the expected size.
    [[nodiscard]] static bool IsModelDownloaded(const std::filesystem::path& userDataRoot);

    /// Downloads the weight file if missing, verifying SHA-256 before moving into place.
    /// Blocking; call from a worker thread. Returns false on error or cancellation.
    static bool EnsureModelDownloaded(const std::filesystem::path& userDataRoot, net::CancelToken& cancel,
                                      const ProgressFn& onProgress, std::string& outError);

    /// Directory where cached 6-stem WAVs for a track content hash are stored.
    [[nodiscard]] static std::filesystem::path TrackCacheDir(const std::filesystem::path& userDataRoot,
                                                             const std::string& trackHashHex);

    /// True if all 6 cached stems exist for `trackHashHex`.
    [[nodiscard]] static bool HasCachedStems(const std::filesystem::path& userDataRoot,
                                             const std::string& trackHashHex);

    /// Loads cached 6-stem WAVs and resamples them to `targetSampleRate` / `expectedFrames`.
    static bool LoadCachedStems(const std::filesystem::path& userDataRoot, const std::string& trackHashHex,
                                double targetSampleRate, std::size_t expectedFrames, SeparatedStems& outStems,
                                std::string& outError);

    /// Saves separated 44.1 kHz stems into the per-track disk cache (best-effort).
    static bool SaveCachedStems(const std::filesystem::path& userDataRoot, const std::string& trackHashHex,
                                const SeparatedStems& stems44k);

    /// Runs HTDemucs-6s separation on stereo audio at `inputSampleRate`.
    /// Produces 6 stems resampled to `inputSampleRate` with exact frame count `inputL.size()`.
    /// If `trackHashHex` is non-empty and `userDataRoot` is non-empty, caches the 44.1 kHz
    /// stems on disk after inference.
    static bool Separate(const std::filesystem::path& userDataRoot, const std::string& trackHashHex,
                         const std::vector<float>& inputL, const std::vector<float>& inputR, double inputSampleRate,
                         const std::atomic<bool>& cancelFlag, const ProgressFn& onProgress, SeparatedStems& outStems,
                         std::string& outError);
};
} // namespace guitarfx
