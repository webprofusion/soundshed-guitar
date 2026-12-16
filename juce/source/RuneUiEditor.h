#pragma once

/**
 * RuneUiEditor — Experimental Rust + Rune GPU native editor hosted inside JUCE.
 *
 * Loaded dynamically from `soundshed_nano_rune_ui.dll` when both `ui.nativeEditor` and
 * `ui.runeNativeEditor` are enabled. Audio processing, MIDI, audio device settings, and hosted
 * plugins remain 100% inside JUCE (`PluginProcessorAdapter`); this editor only renders the UI
 * into a child native HWND over the editor area and exchanges JSON messages with the controller.
 */

#include "editor/SoundshedEditorBase.h"

#include <atomic>
#include <memory>

class RuneUiEditor final : public soundshed::editor::SoundshedEditorBase
{
  public:
    /// True if `soundshed_nano_rune_ui.dll` can be located on disk.
    [[nodiscard]] static bool isLibraryAvailable();

    /// Loads `soundshed_nano_rune_ui.dll` and builds a RuneUiEditor, or returns nullptr if the
    /// library is missing or incompatible (allowing clean fallback to NanoQUiEditor).
    [[nodiscard]] static RuneUiEditor* tryCreate(PluginProcessorAdapter& processor);

    ~RuneUiEditor() override;

    void paint(juce::Graphics& g) override;
    void resized() override;
    void idleTick() override;
    void openSettings() override;
    void handleDeepLinkFromAnotherInstance(const juce::String& url) override;

  private:
    struct Impl;
    class Placement;

    RuneUiEditor(PluginProcessorAdapter& processor, std::unique_ptr<Impl> impl);

    void attachToPeer();
    void detachFromPeer();
    void placeChildWindow();
    void pumpFrame();

    std::unique_ptr<Impl> mImpl;
    juce::ComponentPeer* mPeer = nullptr;
    std::unique_ptr<Placement> mPlacement;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(RuneUiEditor)
};
