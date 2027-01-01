#pragma once

/**
 * RuneUiEditor — the native UI, "Nano": the Rust + Rune GPU editor hosted inside JUCE.
 *
 * Loaded dynamically from the Rune UI library (`soundshed_nano_rune_ui.dll`,
 * `libsoundshed_nano_rune_ui.dylib` or `.so`, built by tools/build-rune-ui.mjs) when `ui.nativeEditor`
 * is on. Without the library, or where it cannot start, the WebView stands in (or NanoQUiEditor, in a build with
 * SOUNDSHED_NANOQ_UI on, where the native UI was chosen). Audio processing, MIDI, audio device
 * settings, and hosted plugins remain 100% inside JUCE (`PluginProcessorAdapter`); this editor only renders the UI into
 * a child window over the editor area and exchanges JSON messages with the controller. That window takes its own input
 * on Windows; on macOS and Linux (RuneUiSurface) JUCE passes it on.
 */

#include "editor/SoundshedEditorBase.h"

#include <atomic>
#include <memory>

class RuneUiEditor final : public soundshed::editor::SoundshedEditorBase
#if !JUCE_WINDOWS
    ,
                           public juce::FileDragAndDropTarget
#endif
{
  public:
    /// True if the Rune UI library can be located on disk and has not already failed to start.
    [[nodiscard]] static bool isLibraryAvailable();

    /// Loads the Rune UI library and warms its shared GPU device / shaders on a background
    /// thread while the engine and audio device initialise (parallel to LaunchWebViewWarmup).
    static void prewarmAsync();

    /// Loads the Rune UI library and builds a RuneUiEditor, or returns nullptr if the
    /// library is missing or incompatible (allowing clean fallback to another editor).
    [[nodiscard]] static RuneUiEditor* tryCreate(PluginProcessorAdapter& processor);

    ~RuneUiEditor() override;

    void paint(juce::Graphics& g) override;
    void resized() override;
    void idleTick() override;
    void openSettings() override;
    void handleDeepLinkFromAnotherInstance(const juce::String& url) override;

    bool keyPressed(const juce::KeyPress& key) override;
    void focusGained(FocusChangeType cause) override;
#if !JUCE_WINDOWS
    void mouseMove(const juce::MouseEvent& e) override;
    void mouseDrag(const juce::MouseEvent& e) override;
    void mouseDown(const juce::MouseEvent& e) override;
    void mouseUp(const juce::MouseEvent& e) override;
    void mouseExit(const juce::MouseEvent& e) override;
    void mouseWheelMove(const juce::MouseEvent& e, const juce::MouseWheelDetails& wheel) override;
    bool keyStateChanged(bool isKeyDown) override;
    void focusLost(FocusChangeType cause) override;
    bool isInterestedInFileDrag(const juce::StringArray& files) override;
    void filesDropped(const juce::StringArray& files, int x, int y) override;
#endif

  private:
    struct Impl;
    class Placement;

    RuneUiEditor(PluginProcessorAdapter& processor, std::unique_ptr<Impl> impl);

    void attachToPeer();
    void detachFromPeer();
    void createChildWindow();
    void destroyChildWindow();
    void placeChildWindow();
    /// `window` and `display` as rune_ui_create takes them.
    void startRune(void* window, void* display, int pixelWidth, int pixelHeight);
    void runeFailedToStart();
    /// Rune cannot draw any more, nor start again in this process: see RuneUiEditor::idleTick().
    void gpuWasLost();
    /// Asks, once in this process, whether to go back to the standard UI when a screen reader is
    /// running. In the system's own dialog, which it can read.
    void offerStandardUiToScreenReader();
    /// The display shows a new frame. Draws the next one if anything changed.
    void displayRefreshed();
    /// Draws what changed, now or at the next refresh: at most one frame for each, as another would
    /// hold the message thread until the display had taken the last.
    void requestFrame();
    void drawFrame();
#if !JUCE_WINDOWS
    void placeSurface();
    void movePointer(const juce::MouseEvent& e);
    void pressPointer(const juce::MouseEvent& e, bool down);
    void setRuneFocus(bool focused);
    void showRuneCursor();
#endif

    std::unique_ptr<Impl> mImpl;
    juce::ComponentPeer* mPeer = nullptr;
    /// Rune did not start: paint() says so, and the next idle tick asks for another editor.
    bool mStartFailed = false;
    bool mSwitchEditor = false;
    bool mGpuLost = false;
    std::unique_ptr<Placement> mPlacement;
    std::unique_ptr<juce::VBlankAttachment> mRefresh;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(RuneUiEditor)
};
