#include "UiCompareEditor.h"

#include "PluginEditor.h"

#if SOUNDSHED_NANOQ_UI
    #include "NanoQUiEditor.h"
#endif

#if SOUNDSHED_RUNE_UI
    #include "RuneUiEditor.h"
#endif

#include "IPluginHost.h"

namespace
{
constexpr int kBarHeight = 32;
constexpr int kTabWidth = 104;
constexpr int kCaptionWidth = 124;
constexpr int kCloseWidth = 132;

const juce::Colour kBarColour{0xff16171b};
const juce::Colour kBarRule{0xff2c2e36};
const juce::Colour kTabShown{0xff24262d};
const juce::Colour kTabHover{0xff1e2026};
const juce::Colour kAccent{0xff4da3ff};
const juce::Colour kText{0xffe8e9ee};
const juce::Colour kTextDim{0xff9a9dab};
} // namespace

/// A tab, or the button that closes the comparison: text on the bar, marked when it is the tab
/// in front.
class UiCompareEditor::BarButton final : public juce::Button
{
  public:
    explicit BarButton(const juce::String& text) : juce::Button(text)
    {
        setMouseCursor(juce::MouseCursor::PointingHandCursor);
    }

    void paintButton(juce::Graphics& g, bool over, bool down) override
    {
        auto area = getLocalBounds();
        const bool shown = getToggleState();

        if (shown || over || down)
        {
            g.setColour(shown ? kTabShown : kTabHover);
            g.fillRect(area);
        }

        if (shown)
        {
            g.setColour(kAccent);
            g.fillRect(area.removeFromBottom(2));
        }

        g.setColour(!isEnabled() ? kTextDim.withAlpha(0.5f) : (shown || over ? kText : kTextDim));
        g.setFont(juce::FontOptions(13.0f, shown ? juce::Font::bold : juce::Font::plain));
        g.drawText(getButtonText(), getLocalBounds(), juce::Justification::centred);
    }
};

UiCompareEditor::UiCompareEditor(PluginProcessorAdapter& processor)
    : SoundshedEditorBase(processor, SizeLimits{640, 400 + kBarHeight, 8192, 8192, 1280, 800 + kBarHeight})
{
    setOpaque(true);

    addTab(EditorKind::WebView, "Web");
#if SOUNDSHED_NANOQ_UI
    addTab(EditorKind::NanoQ, "Nano Q");
#endif
#if SOUNDSHED_RUNE_UI

    if (RuneUiEditor::isLibraryAvailable())
    {
        addTab(EditorKind::Rune, "Rune");
    }

#endif

    // Switches the setting off as Settings would; the window then swaps this editor for the one
    // the App UI choice asks for (PluginProcessorAdapter::editorChoiceChanged, later, not from here).
    mCloseButton = std::make_unique<BarButton>("Close comparison");
    mCloseButton->onClick = [this] {
        soundshed::editor::sendUiMessage(processorRef, "setSetting",
                                         {{"key", guitarfx::kCompareEditorsSettingKey}, {"value", false}});
    };
    addAndMakeVisible(*mCloseButton);

    applyInitialEditorSize();

    // The UI the app would have opened with comes first; the others are built when their tabs are.
    std::size_t first = 0;

    for (std::size_t i = 0; i < mTabs.size(); ++i)
    {
        if (mTabs[i].kind == processor.chosenSingleEditorKind())
        {
            first = i;
        }
    }

    showTab(first);

    if (shownEditor() == nullptr)
    {
        // That one would not start. The web UI, the first tab, always can.
        showTab(0);
    }

    if (auto* editor = shownEditor())
    {
        // The standalone's launch curtain waits for the first tab, as it would for that editor alone.
        editor->whenReadyToShow([this] { notifyReadyToShow(); });
    }
    else
    {
        notifyReadyToShow();
    }
}

UiCompareEditor::~UiCompareEditor()
{
    // Before the base says the UI has gone and the editor closed.
    for (auto& tab : mTabs)
    {
        tab.editor.reset();
    }
}

void UiCompareEditor::addTab(EditorKind kind, const juce::String& name)
{
    const auto index = mTabs.size();
    auto button = std::make_unique<BarButton>(name);
    button->onClick = [this, index] { showTab(index); };
    addAndMakeVisible(*button);
    mTabs.push_back(Tab{kind, std::move(button), nullptr});
}

std::unique_ptr<soundshed::editor::SoundshedEditorBase> UiCompareEditor::makeEditor(EditorKind kind)
{
    switch (kind)
    {
#if SOUNDSHED_NANOQ_UI
    case EditorKind::NanoQ:
        return std::make_unique<NanoQUiEditor>(processorRef);
#endif
#if SOUNDSHED_RUNE_UI
    case EditorKind::Rune:
        // Null when the library would not load or start.
        return std::unique_ptr<soundshed::editor::SoundshedEditorBase>(RuneUiEditor::tryCreate(processorRef));
#endif
    case EditorKind::WebView:
        return std::make_unique<PluginEditor>(processorRef);
    default:
        return nullptr;
    }
}

void UiCompareEditor::showTab(std::size_t index)
{
    if (index >= mTabs.size())
    {
        return;
    }

    auto& tab = mTabs[index];

    if (tab.editor == nullptr)
    {
        tab.editor = makeEditor(tab.kind);

        if (tab.editor == nullptr)
        {
            tab.button->setEnabled(false);
            return;
        }

        tab.editor->setHostedInComparison(true);
        tab.editor->setBounds(editorArea());
        addChildComponent(*tab.editor);
    }

    // The one in front goes first, so two native views are never on screen together.
    for (std::size_t i = 0; i < mTabs.size(); ++i)
    {
        if (i != index && mTabs[i].editor != nullptr)
        {
            mTabs[i].editor->setVisible(false);
        }

        mTabs[i].button->setToggleState(i == index, juce::dontSendNotification);
    }

    mShown = index;
    tab.editor->setVisible(true);
}

soundshed::editor::SoundshedEditorBase* UiCompareEditor::shownEditor() const
{
    return mShown < mTabs.size() ? mTabs[mShown].editor.get() : nullptr;
}

juce::Rectangle<int> UiCompareEditor::editorArea() const
{
    return getLocalBounds().withTrimmedTop(kBarHeight);
}

void UiCompareEditor::paint(juce::Graphics& g)
{
    // Below the bar this is seen only until the tab's own view covers it.
    g.fillAll(kBarColour);

    auto bar = getLocalBounds().removeFromTop(kBarHeight);
    g.setColour(kBarRule);
    g.fillRect(bar.removeFromBottom(1));

    g.setColour(kTextDim);
    g.setFont(juce::FontOptions(11.0f, juce::Font::plain));
    g.drawText("UI COMPARISON", bar.removeFromLeft(kCaptionWidth).withTrimmedLeft(14),
               juce::Justification::centredLeft);
}

void UiCompareEditor::resized()
{
    rememberEditorSize();

    auto bar = getLocalBounds().removeFromTop(kBarHeight).withTrimmedBottom(1);
    bar.removeFromLeft(kCaptionWidth);

    if (mCloseButton != nullptr)
    {
        mCloseButton->setBounds(bar.removeFromRight(kCloseWidth));
    }

    for (auto& tab : mTabs)
    {
        tab.button->setBounds(bar.removeFromLeft(kTabWidth));

        // The hidden ones too, so a tab comes to the front already the right size.
        if (tab.editor != nullptr)
        {
            tab.editor->setBounds(editorArea());
        }
    }
}

void UiCompareEditor::idleTick()
{
    // For every tab: the web page reports itself hidden while another tab is in front.
    reportUiVisible(isShowing());
}

void UiCompareEditor::openSettings()
{
    if (auto* editor = shownEditor())
    {
        editor->openSettings();
    }
}

void UiCompareEditor::handleDeepLinkFromAnotherInstance(const juce::String& deepLinkQuery)
{
    if (auto* editor = shownEditor())
    {
        editor->handleDeepLinkFromAnotherInstance(deepLinkQuery);
        return;
    }

    SoundshedEditorBase::handleDeepLinkFromAnotherInstance(deepLinkQuery);
}
