#pragma once

#include "IPluginHost.h"

#include <atomic>
#include <functional>
#include <string>

#ifdef _WIN32
#include <windows.h>
#endif

namespace soundshed::rune_bridge
{

/// Opens an http/https URL in the user's default browser (no-op on iOS).
void OpenExternalUrl(const std::string& url);

/// Runs a native open file/folder dialog on platforms that support it (Win32, macOS).
guitarfx::BrowseFileResult RunPlatformOpenDialog(guitarfx::BrowseFileType type, const std::string& title);

/// Runs a native save file dialog on platforms that support it (Win32, macOS).
guitarfx::BrowseFileResult RunPlatformSaveDialog(guitarfx::BrowseFileType type, const std::string& title,
                                                 const std::string& defaultName);

/// True when RunPlatformOpenDialog / RunPlatformSaveDialog are implemented for this platform.
bool HasNativeFileDialogs();

/// Runs blocks of silence through `processBlock` in real time, their output unheard, until `stopping`
/// is set.
void RunSilentPump(double sampleRate, int blockSize, const std::atomic<bool>& stopping,
                   const std::function<void(float**, float**, int)>& processBlock);

#ifdef _WIN32
/// Finds the main top-level visible window belonging to the current process (for WebView2 parenting).
HWND FindMainVisibleWindow();

/// Runs the Windows waveOut audio pump until `stopping` is set. Returns true if waveOut was opened
/// and ran to completion, or false to fall back to the timed silent pump.
bool RunWin32WaveOutPump(double sampleRate, int blockSize, const std::atomic<bool>& stopping,
                         const std::function<void(float**, float**, int)>& processBlock);
#endif

} // namespace soundshed::rune_bridge
