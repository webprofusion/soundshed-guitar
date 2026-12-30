#pragma once

#include <cstdint>

namespace guitarfx::util
{
/// Physical memory, in bytes, that this process could use now without pushing others out to disk.
/// 0 when the platform does not say. Not for the audio thread: it asks the system each time.
[[nodiscard]] std::uint64_t AvailableMemoryBytes() noexcept;
} // namespace guitarfx::util
