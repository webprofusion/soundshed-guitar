#pragma once

/**
 * UiCompareEditor — every UI this build has, in tabs, for comparing them (a debug setting).
 *
 * Built in place of a single editor when "ui.compareEditors" is on, in the desktop app only
 * (PluginProcessorAdapter::wantsEditorComparison). Each tab is one of the real editors, the
 * WebView's PluginEditor, NanoQUiEditor or RuneUiEditor, built the first time its tab is opened
 * and then kept, so each UI stays on the screen it was left on while another is in front. All of
 * them run on the one engine: every message the engine sends goes to each open editor
 * (PluginProcessorAdapter::setWebMessageCallback), so a change made in one shows in the others.
 *
 * This is the window's editor, and does what only one editor may: it drives OnIdle(), says
 * whether a UI is on screen and remembers the size. The tabs are told to leave those alone
 * (SoundshedEditorBase::setHostedInComparison).
 */

#include "editor/SoundshedEditorBase.h"

#include <cstddef>
#include <memory>
#include <vector>

class UiCompareEditor final : public soundshed::editor::SoundshedEditorBase
{
  public:
    explicit UiCompareEditor(PluginProcessorAdapter& processor);
    ~UiCompareEditor() override;

    void paint(juce::Graphics& g) override;
    void resized() override;

    void openSettings() override;
    void handleDeepLinkFromAnotherInstance(const juce::String& deepLinkQuery) override;

  private:
    using EditorKind = PluginProcessorAdapter::EditorKind;
    class BarButton;

    struct Tab
    {
        EditorKind kind = EditorKind::WebView;
        std::unique_ptr<BarButton> button;
        // Null until the tab is first opened, and for good if its UI could not start.
        std::unique_ptr<soundshed::editor::SoundshedEditorBase> editor;
    };

    void idleTick() override;

    void addTab(EditorKind kind, const juce::String& name);
    void showTab(std::size_t index);
    [[nodiscard]] std::unique_ptr<soundshed::editor::SoundshedEditorBase> makeEditor(EditorKind kind);
    [[nodiscard]] soundshed::editor::SoundshedEditorBase* shownEditor() const;
    [[nodiscard]] juce::Rectangle<int> editorArea() const;

    std::vector<Tab> mTabs;
    std::unique_ptr<BarButton> mCloseButton;
    std::size_t mShown = 0;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(UiCompareEditor)
};
