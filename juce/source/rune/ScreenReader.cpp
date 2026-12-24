#include "ScreenReader.h"

#include <juce_core/juce_core.h>

#if JUCE_WINDOWS
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #include <windows.h>
#elif JUCE_MAC
    #include <objc/message.h>
    #include <objc/runtime.h>
#endif

namespace soundshed::rune_host
{
bool isScreenReaderRunning()
{
#if JUCE_WINDOWS
    BOOL running = FALSE;

    if (SystemParametersInfoW(SPI_GETSCREENREADER, 0, &running, 0) != 0 && running != FALSE)
    {
        return true;
    }

    // Narrator says it is running with this mutex instead.
    if (const HANDLE narrator = OpenMutexW(SYNCHRONIZE, FALSE, L"NarratorRunning"); narrator != nullptr)
    {
        CloseHandle(narrator);
        return true;
    }

    return false;
#elif JUCE_MAC
    // [[NSWorkspace sharedWorkspace] isVoiceOverEnabled], through the runtime: this file is C++.
    const auto cls = reinterpret_cast<id>(objc_getClass("NSWorkspace"));

    if (cls == nullptr)
    {
        return false;
    }

    const auto workspace = reinterpret_cast<id (*)(id, SEL)>(objc_msgSend)(cls, sel_registerName("sharedWorkspace"));
    const SEL voiceOver = sel_registerName("isVoiceOverEnabled");

    if (workspace == nullptr || !class_respondsToSelector(object_getClass(workspace), voiceOver))
    {
        return false;
    }

    return reinterpret_cast<BOOL (*)(id, SEL)>(objc_msgSend)(workspace, voiceOver);
#else
    return false;
#endif
}
} // namespace soundshed::rune_host
