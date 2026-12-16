#pragma once

/**
 * RiffSupport.h — Where riff takes live on disk.
 *
 * Takes are stored relative to the riff library folder so a library can be
 * moved or synced between machines; they are resolved back to absolute paths
 * at playback time. Both directions are here so they cannot disagree.
 */

#include "config/AppConfig.generated.h"
#include <cstddef>
#include <filesystem>
#include <utility>

#include <nlohmann/json.hpp>

namespace guitarfx::controller_detail
{
inline constexpr const char* kRiffLibraryPathSettingKey = settings::kRiffLibraryPath;
inline constexpr const char* kRiffLibraryDefaultFolder = "riff-library";
inline constexpr const char* kRiffLibraryDocumentId = "riff-library";
/// The looper's projects in the riff library, apart from the riff index so its schema is unchanged.
inline constexpr const char* kLooperProjectsDocumentId = "looper-projects";
/// Shortest non-destructive trim span allowed, as a fraction of the take (matches UI MIN_TRIM_SPAN_RATIO).
inline constexpr double kMinRiffTrimSpanRatio = 0.001;

struct RiffTrimRange
{
    double startRatio = 0.0;
    double endRatio = 1.0;
};

/// Clamps, orders, and enforces the minimum span for a [0, 1] trim ratio pair.
[[nodiscard]] RiffTrimRange NormalizeRiffTrimRange(double startRatio, double endRatio);

/// Reads optional non-destructive `trimStartRatio`/`trimEndRatio` fields from a take JSON object.
[[nodiscard]] RiffTrimRange ReadTakeTrimRange(const nlohmann::json& take);

/// True when the range actually trims the start or end away from [0, 1].
[[nodiscard]] bool IsRiffTrimmed(const RiffTrimRange& range);

/// Converts a normalized trim range into a valid [startFrame, endFrame) frame window for `totalFrames`.
[[nodiscard]] std::pair<std::size_t, std::size_t> ResolveRiffTrimFrames(std::size_t totalFrames,
                                                                        const RiffTrimRange& range);

/// Resolves a stored (usually library-relative) take path to an absolute one.
[[nodiscard]] std::filesystem::path ResolveRiffTakePathForRuntime(const std::filesystem::path& storedPath,
                                                                  const std::filesystem::path& libraryPath);

/// Converts a runtime path back to the library-relative form written to the index.
[[nodiscard]] std::filesystem::path BuildRiffTakePathForStorage(const std::filesystem::path& runtimePath,
                                                                const std::filesystem::path& libraryPath);
} // namespace guitarfx::controller_detail
