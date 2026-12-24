#pragma once

namespace soundshed::rune_host
{
/// A screen reader is running, on Windows (Narrator too, which does not set the system's own flag)
/// or macOS. The Rune UI gives it nothing to read, so the editor offers the standard UI. Always
/// false on Linux, where there is no other UI to offer.
[[nodiscard]] bool isScreenReaderRunning();
} // namespace soundshed::rune_host
