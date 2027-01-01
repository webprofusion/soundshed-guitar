#pragma once

#include "../../../nano-rune/include/soundshed_rune_ui.h"
#include "net/Http.h"

#include <juce_core/juce_core.h>

#include <memory>
#include <string>

namespace soundshed::rune_host
{
/// Resolved C ABI function table for the dynamically loaded Rune UI library.
struct RuneApi
{
    RuneUiFnAbiVersion abiVersion = nullptr;
    RuneUiFnPrewarm prewarm = nullptr;
    RuneUiFnCreate create = nullptr;
    RuneUiFnDestroy destroy = nullptr;
    RuneUiFnPushMessage pushMessage = nullptr;
    RuneUiFnResize resize = nullptr;
    RuneUiFnSetOrigin setOrigin = nullptr;
    RuneUiFnFrame frame = nullptr;
    RuneUiFnWakeAfter wakeAfter = nullptr;
    RuneUiFnPointerMove pointerMove = nullptr;
    RuneUiFnPointerButton pointerButton = nullptr;
    RuneUiFnPointerLeave pointerLeave = nullptr;
    RuneUiFnPointerCancel pointerCancel = nullptr;
    RuneUiFnWheel wheel = nullptr;
    RuneUiFnKey key = nullptr;
    RuneUiFnChar onChar = nullptr;
    RuneUiFnTakesKey takesKey = nullptr;
    RuneUiFnFocus focus = nullptr;
    RuneUiFnGetCursor getCursor = nullptr;

    bool loadFrom(juce::DynamicLibrary& lib, const juce::File& dllFile);
};

/// Locates the Rune UI shared library on disk (env override, sibling, dev target, or system install).
juce::File findRuneUiDll();

/// Loads the Rune DLL once for the process (pinned in memory) and returns its resolved API table.
bool acquireSharedRuneApi(RuneApi& outApi);

/// Process-wide sticky failure flag set when Rune could not load or initialize its GPU surface.
bool isRuneMarkedUnavailable();
void markRuneUnavailable();

/// True on a Windows PC with no GPU that Rune can use, where it draws in software. Asked once.
bool drawsInSoftwareOnly();

/// True if WebView2 can start. Its own loader answers, as the registry can name a version whose files
/// are gone. Asked once; false where the app is built without it.
bool webView2CanStart();

/// Builds the platform HTTP transport used by Rune's async HTTP callback worker pool.
std::shared_ptr<guitarfx::net::HttpTransport> makeHttpTransport();

/// True when a requestId belongs to a Tone Sharing session request whose x-session-id should be forwarded.
bool isToneSharingSessionRequest(const std::string& requestId);
} // namespace soundshed::rune_host
