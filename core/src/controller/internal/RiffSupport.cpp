#include "controller/internal/RiffSupport.h"

#include "controller/internal/ControllerUtils.h"

#include <algorithm>
#include <cmath>
#include <system_error>

namespace guitarfx::controller_detail
{
RiffTrimRange NormalizeRiffTrimRange(double startRatio, double endRatio)
{
    double start = std::isfinite(startRatio) ? std::clamp(startRatio, 0.0, 1.0) : 0.0;
    double end = std::isfinite(endRatio) ? std::clamp(endRatio, 0.0, 1.0) : 1.0;

    if (start > end)
    {
        std::swap(start, end);
    }

    if (end - start < kMinRiffTrimSpanRatio)
    {
        if (start + kMinRiffTrimSpanRatio <= 1.0)
        {
            end = start + kMinRiffTrimSpanRatio;
        }
        else
        {
            end = 1.0;
            start = std::max(0.0, 1.0 - kMinRiffTrimSpanRatio);
        }
    }

    return {start, end};
}

RiffTrimRange ReadTakeTrimRange(const nlohmann::json& take)
{
    if (!take.is_object())
    {
        return {};
    }

    const double start = take.contains("trimStartRatio") && take["trimStartRatio"].is_number()
                             ? take["trimStartRatio"].get<double>()
                             : 0.0;
    const double end =
        take.contains("trimEndRatio") && take["trimEndRatio"].is_number() ? take["trimEndRatio"].get<double>() : 1.0;
    return NormalizeRiffTrimRange(start, end);
}

bool IsRiffTrimmed(const RiffTrimRange& range)
{
    return range.startRatio > 1e-6 || range.endRatio < 1.0 - 1e-6;
}

std::pair<std::size_t, std::size_t> ResolveRiffTrimFrames(std::size_t totalFrames, const RiffTrimRange& range)
{
    if (totalFrames == 0)
    {
        return {0, 0};
    }

    const auto normalized = NormalizeRiffTrimRange(range.startRatio, range.endRatio);
    std::size_t startFrame =
        static_cast<std::size_t>(std::floor(normalized.startRatio * static_cast<double>(totalFrames)));
    std::size_t endFrame = static_cast<std::size_t>(std::ceil(normalized.endRatio * static_cast<double>(totalFrames)));
    startFrame = std::min(startFrame, totalFrames - 1);
    endFrame = std::clamp(endFrame, startFrame + 1, totalFrames);
    return {startFrame, endFrame};
}

std::filesystem::path ResolveRiffTakePathForRuntime(const std::filesystem::path& storedPath,
                                                    const std::filesystem::path& libraryPath)
{
    if (storedPath.empty() || storedPath.is_absolute())
    {
        return storedPath;
    }

    if (HasUnsafeRelativeSegments(storedPath))
    {
        return storedPath;
    }

    return (libraryPath / storedPath).lexically_normal();
}

std::filesystem::path BuildRiffTakePathForStorage(const std::filesystem::path& runtimePath,
                                                  const std::filesystem::path& libraryPath)
{
    if (runtimePath.empty())
    {
        return runtimePath;
    }

    std::error_code ec;
    auto normalizedRuntimePath = std::filesystem::weakly_canonical(runtimePath, ec);

    if (ec)
    {
        normalizedRuntimePath = runtimePath.lexically_normal();
    }

    ec.clear();
    auto normalizedLibraryPath = std::filesystem::weakly_canonical(libraryPath, ec);

    if (ec)
    {
        normalizedLibraryPath = libraryPath.lexically_normal();
    }

    const auto relativePath = normalizedRuntimePath.lexically_relative(normalizedLibraryPath);

    if (!relativePath.empty() && !relativePath.is_absolute() && !HasUnsafeRelativeSegments(relativePath))
    {
        return relativePath;
    }

    return runtimePath;
}
} // namespace guitarfx::controller_detail
