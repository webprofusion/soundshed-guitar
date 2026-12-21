#pragma once

#include <juce_gui_basics/juce_gui_basics.h>

#include <cstdint>

namespace soundshed::rune_host
{
/// Converts JUCE's modifier flags into the bitmask expected by `rune_ui_key` / `rune_ui_wheel`.
uint8_t runeMods(const juce::ModifierKeys& mods);

/// Converts a JUCE key code into the Windows virtual-key code expected by `rune_ui_key`, or 0.
uint32_t virtualKeyFor(int keyCode);
} // namespace soundshed::rune_host
