#pragma once

// Shell - the frame every page sits in. At or below the web UI's compact breakpoint (980 x 620,
// core/ui/ts/compactMode.ts; the ui.density setting can force either) it is laid out as the web
// UI's compact landscape layout (html[data-compact-layout="rail"]): a rail at the left that switches between the Chain
// and Effect stages (the two halves of the Play tab, which take turns at this size) and opens Settings; the preset bar
// along the top; the stage; and the footer with its Options sheet. Presets and Settings take the stage's place when
// open.
//
// Above it, the full layout: the PLAY / TONES / PRESETS tabs along the top, the control bar
// (input, gate, transpose, the preset toolbar and selector, EQ, doubler, output), the chain with
// the selected effect's editor under it, and the full footer. The same regions are rebuilt; the
// frame around them is swapped when the window crosses the breakpoint.
//
// The UI is rebuilt from the client's state, region by region, rather than patched: what a
// region shows is a pure function of ClientState, so a change just marks the regions it
// touches and the next tick (on the UI thread, between events) rebuilds them. What moves on its
// own - knob and slider values, meters, lights, readouts - is bound as each region builds
// (mLive, Bindings.h) and patched in place each tick, since a rebuild would be visible and would
// drop a drag.

#include "WebView.h"
#include "ui/input/AccessBridge.h"
#include "ui/widgets/Bindings.h"
#include "ui/widgets/Graphics.h"
#include "ui/input/KeyRouter.h"
#include "ui/widgets/Layout.h"
#include "ui/widgets/RowMark.h"
#include "ui/effects/LayoutView.h"
#include "uiclient/LayoutEditing.h"
#include "ui/effects/MultibandPlot.h"
#include "ui/effects/ResponsePlot.h"
#include "ui/chain/EffectRows.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/StageZoom.h"
#include "ui/shell/FrameWidgets.h"
#include "ui/widgets/Buttons.h"
#include "ui/widgets/Panels.h"
#include "ui/UiSession.h"
#include "ui/widgets/SuggestedTags.h"
#include "ui/widgets/Widgets.h"
#include "uiclient/Automation.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/ChainDropRules.h"
#include "uiclient/ChainHistory.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/DspDiagnostics.h"
#include "uiclient/DspStatus.h"
#include "uiclient/FxLibrary.h"
#include "uiclient/PresetInspect.h"
#include "uiclient/SignalFlow.h"
#include "uiclient/UpdateCheck.h"
#include "uiclient/EffectPresentation.h"
#include "uiclient/Instruments.h"
#include "uiclient/PracticeTool.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/ScaleGuide.h"
#include "uiclient/TonesBrowse.h"
#include "ui/UiText.h"

#include <array>
#include <chrono>
#include <filesystem>
#include <functional>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

namespace nanoq::ui
{
enum class Page
{
    Chain,
    Effect,
    Tones,
    Jam,
    Pads, // the performance pads: under the chain in the full layout, a page of their own in the compact
    Settings,
    Tuner // in the small layouts; the full one has it as a dialog
};

/// One row of a pop-up list.
struct MenuItem
{
    std::string label;
    bool selected = false;
    bool heading = false;
    std::function<void()> onChoose;
    std::string detail; // muted, at the right
    std::string icon;   // an icon name (images/icons), drawn at the left in `tint`
    std::uint32_t tint = 0;
    std::string subtitle;  // a second, muted line under the label (a drop-down's description)
    bool disabled = false; // listed, greyed and not chosen (a drop-down's mode that cannot be had)
    bool note = false;     // a drop-down's closing remark: `label` wrapped, muted, over a rule
    std::string tooltip;   // a drop-down row's tooltip (the web UI's title)
};

/// What a dialog holds, for Shell::ShowDialog: the web UI's modal, with its title and a close
/// cross in the header band, the body, and the action buttons in a footer band.
struct DialogParts
{
    std::string title;
    Ptr body;
    /// The footer's buttons, left to right at the right edge. None: no footer band.
    std::vector<Ptr> actions;
    /// At the footer's left, before the buttons (a status, a secondary action).
    Ptr footerLeft;
    /// In the header, between the title and the close cross (a source label, an Enabled switch).
    std::vector<Ptr> headerExtras;
    float width = 460.0f;
    float height = 300.0f;
    /// As tall as its body, for a dialog that has more to show at a press; `height` is then the
    /// most it can be.
    bool fitsBody = false;
    /// The body's padding inside the card; 0 for a body that lays out its own edges.
    float padX = 20.0f;
    float padY = 18.0f;
    /// What the close cross does, when it is more than closing (Cancel undoing a preview).
    std::function<void()> onClose;
    /// What a screen reader says the dialog is about, after its title (a confirm's question).
    std::string description;
    /// The body takes the dialog's whole height (a list that scrolls in itself), rather than
    /// sitting at its top.
    bool stretch = false;
    /// Names a dialog that is a page in the small layouts: over the main view, with the navigation,
    /// the preset bar and the footer free round it. One of a name is open at a time.
    std::string page;
};

/// The Tones and Jam pages' sections (Shell::WithSectionNav): a side list in the full layout, chips
/// across the top at the compact size.
struct SectionNav
{
    struct Item
    {
        std::string label;
        bool active = false;
        std::function<void()> onClick;
    };

    std::string account; // the account pill's label; empty for none
    std::function<void(el::rect anchor)> onAccount;
    std::vector<Item> items;
    std::vector<Ptr> tools;         // under the sections, in the side list
    std::vector<Ptr> compactTools;  // at the right of the chips, at the compact size
    float compactToolsWidth = 0.0f; // their widths together, to tell whether the chips still fit
    std::string help;               // a help card under the side list
    float top = 24.0f;              // the side list's space above its first row
};

/// What a library details panel is given besides what it shows (Shell::DetailsHooks).
/// At namespace scope, not nested in Shell: Shell's declarations default it (`= {}`), and clang
/// rejects a default argument that needs a nested struct's member initializers before the
/// enclosing class is complete.
struct ShellDetailsHooks
{
    std::function<void()> onOpenTone; // to its tone on the Tone 3000 tab, where that can be had
    /// The list draws the panel again: a lookup started or ended, or All metadata was opened.
    std::function<void()> redraw;
    std::function<void(const std::string& resourceId, const std::string& toneId)> onMatched;
    std::function<void()> onEditTags; // "Edit tags" beside its tags, where the list has a tags dialog
    bool usageTab = false;            // show the Details / Used by tabs (Models & IRs page)
};

/// How tall the controls on a page bar are drawn (Shell::PageBar).
inline constexpr float kBarControl = 32.0f;

class WebViewSlot;     // JamPage.cpp
class PracticeTabSlot; // PracticeToolPage.cpp
class ScaleNeck;       // ScaleGuideDraw.h
class ChordWheelView;  // ScaleGuideDraw.h
class TonePill;        // ScaleGuideDraw.h
class RunTabView;
class ProgressionTabView;
class NodeCard;               // NodeCard.h
struct ResourceBrowserMemory; // ResourceBrowser.cpp
class PickerLibraryPane;      // library/ResourceBrowserLibrary.h
class ModelsIrsPage;          // library/ModelsIrsPage.h

/// What Tones > Models & IRs lists under Collections (LibrarySection.cpp).
enum class LibraryCollection
{
    Composites,
    Blends,
    Layouts
};

struct RiffForm; // performance/RiffForm.h

namespace riff_edit_detail
{
struct RiffEditDraft; // performance/RiffEditHelpers.h
} // namespace riff_edit_detail

namespace resource_browser
{
class ResourceRow; // library/ResourceRow.h
struct RowSpec;    // library/ResourceRow.h
} // namespace resource_browser
class Connector;          // ChainWires.h
struct LayoutEditorState; // LayoutEditor.h
class LayoutEditorCanvas; // LayoutEditor.h
struct LayoutStandardControls;
struct LayoutStandardRequest;
class LayoutForm;       // LayoutEditorForm.h
struct LayoutFormHost;  // LayoutEditorForm.h
struct LayoutImagePick; // LayoutEditorImagePicker.cpp

namespace chain
{
struct HitMap; // NodeCard.h
}

/// What LISTEN's readout says: something right, the prompt to play, or a note missed or out of place.
enum class ScaleGuideReadoutState
{
    Right,
    Prompt,
    Wrong,
};

class Shell
{
  public:
    explicit Shell(UiSession& session);
    ~Shell();

    Shell(const Shell&) = delete;
    Shell& operator=(const Shell&) = delete;

    [[nodiscard]] Ptr Root() const
    {
        return mRoot;
    }

    /// Rebuilds the regions the last messages touched and moves the meters. UI thread.
    void OnTick();

  private:
    enum Dirty : unsigned
    {
        kTopBar = 1u << 0,
        kScenes = 1u << 1,
        kChain = 1u << 2,
        kPage = 1u << 3,
        kTransport = 1u << 4,
        kValues = 1u << 5, // the effect page's sections drawn from its values (curve, IR alignment)
        kRail = 1u << 6,   // the compact rail, or the full layout's tab row
        kRebuilds = kTopBar | kScenes | kChain | kPage | kTransport | kRail,
        kAll = kRebuilds
    };

    void Mark(unsigned bits)
    {
        mDirty |= bits;
    }

    void Subscribe();
    void BuildRoot();
    void Rebuild();

    /// The keyboard shortcuts (Keys.cpp), as the web UI's: undo and redo, Space, Delete, Esc, F2.
    bool HandleKey(const el::key_info& k);
    /// Space with no effect picked out: a tap on the tempo.
    void TapTempo();
    /// A layer of the view's own (a dialog, a drop-down), which takes keys while it has focus,
    /// wrapped so the shortcuts (Esc above all) still reach HandleKey. A page's (not
    /// `focusContent`) puts no caret in its first text box.
    Ptr KeyLayer(Ptr layer, bool focusContent = true);
    /// A layer at the foot of the view that gives way to the on-screen keyboard.
    Ptr AvoidKeyboard(Ptr layer);
    void TickKeyboard();
    /// The standalone window's caption takes the colour of the bar under it (Windows).
    void SyncWindowChrome();

    // The window's size and which layout it gets (ShellFrame.cpp).
    /// The view's size in layout units: the zoom divided out.
    [[nodiscard]] el::extent ViewSize() const;
    [[nodiscard]] bool WantsWide() const;
    /// The compact frame's stage is tall enough for the chain over the editor (kCompactSplitMinHeight).
    [[nodiscard]] bool WantsSplit() const;
    /// The compact frame stacks its bars (a tab bar over the preset bar, no rail) in a window as
    /// tall as it is wide or taller, as the web UI's portrait layout.
    [[nodiscard]] bool WantsStack() const;
    /// Hit areas for a finger (metrics::Touch): the ui.touchControls setting, whose Auto follows
    /// TouchFirst().
    [[nodiscard]] bool TouchSizes() const;

    /// The chain and the editor share one play stage, the chain over the editor (the full
    /// layout, or the compact frame's split); false where they take turns as Chain and Effect.
    [[nodiscard]] bool Split() const
    {
        return mWide || mSplit;
    }

    // PageBar.cpp: a window the size of a phone. One bar goes over each page, and what has a row or a
    // pane of its own in a larger window opens from it.

    [[nodiscard]] bool Phone() const;
    /// Held upright: a bar's search is on a line of its own.
    [[nodiscard]] bool PhoneUpright() const;

    /// A bar's parts, in the order they stand: the page and which part of it is on show, what the list
    /// is searched and narrowed with, and what goes at the end of the line.
    struct PageBar
    {
        std::vector<Ptr> lead, find, tail;
    };

    [[nodiscard]] Ptr BuildPageBar(PageBar bar);
    /// How tall a bar is, with its rule; `search`: it has something in `find`.
    [[nodiscard]] float PageBarHeight(bool search) const;
    /// The name of the page on show (or the icon `wordmark` in place of it), over a menu of the others.
    [[nodiscard]] Ptr PageMenu(const std::string& name, const std::string& wordmark, const std::string& help,
                               std::function<std::vector<MenuItem>()> items);
    /// A drop-down on a bar, with how much is set in it. With `least` it gives way down to that width.
    [[nodiscard]] Ptr BarSelect(const std::string& label, std::function<void(el::rect anchor)> onOpen,
                                const std::string& help, int count = 0, float least = 0.0f);
    [[nodiscard]] std::shared_ptr<IconButton> BarIcon(const std::string& icon, const std::string& name);
    /// The "..." at the end of a bar.
    [[nodiscard]] Ptr BarMore(std::function<std::vector<MenuItem>()> items);
    /// A search field on a bar; `clear`, where there is something to clear, empties it.
    [[nodiscard]] Ptr BarField(Ptr input, std::function<void()> clear = {});

    /// Something in a panel, and how tall it is.
    struct PanelPart
    {
        Ptr content;
        float height = 0.0f;
    };

    /// What is in a panel `width` across.
    using PanelBuilder = std::function<std::vector<PanelPart>(float width)>;
    struct BarPanel;
    std::shared_ptr<BarPanel> mPanel;
    /// Opens a panel under a bar's button. It is built again after a choice in it and with the page,
    /// unless `refills` is off (a field in it would lose the caret).
    void ShowPanel(el::rect anchor, float width, PanelBuilder build, bool refills = true);
    void FillPanel(BarPanel& panel);
    void RefillPanel();
    [[nodiscard]] PanelPart PanelLegend(const std::string& legend);
    /// One of a few to choose from, under its name; `picked` is -1 for none.
    [[nodiscard]] PanelPart PanelChoices(float width, const std::string& legend, const std::vector<std::string>& labels,
                                         int picked, std::function<void(int index)> pick);
    [[nodiscard]] PanelPart PanelCheck(const std::string& label, bool on, const std::string& help,
                                       std::function<void()> toggle);
    [[nodiscard]] static PanelPart PanelRow(Ptr control);

    /// Where the stage starts and how wide it is: right of the rail when compact.
    [[nodiscard]] float StageLeft() const
    {
        return mWide || mStack ? 0.0f : metrics::kRailWidth;
    }

    [[nodiscard]] float StageWidth() const
    {
        return ViewSize().x - StageLeft();
    }

    /// An upright phone: the preset has a line of the bar to itself, over CONTROLS and its actions,
    /// and the footer leaves the metronome's buttons to Options.
    [[nodiscard]] bool TwoLineBar() const
    {
        return mStack && PhoneUpright();
    }

    /// The compact preset bar, whichever lines it has.
    [[nodiscard]] float PresetBarHeight() const
    {
        return metrics::TopBarHeight() * (TwoLineBar() ? 2.0f : 1.0f);
    }

    /// The looper strip's controls: a row of them, under the loop's readout on an upright phone.
    [[nodiscard]] float LooperRowHeight() const
    {
        return mWide ? metrics::kWideLooperStripHeight
                     : metrics::kLooperStripHeight + (TwoLineBar() ? metrics::kLooperReadoutHeight : 0.0f);
    }

    /// The looper's Layers panel under its row, while it is open (LooperStrip.cpp).
    [[nodiscard]] float LooperLayersHeight() const;

    [[nodiscard]] float LooperStripHeight() const
    {
        return LooperRowHeight() + (mLooperLayersOpen ? LooperLayersHeight() : 0.0f);
    }

    /// The page slot's height: the view less the frame's bars, and the looper strip when it is out.
    [[nodiscard]] float StageHeight() const
    {
        const float bars =
            mWide ? metrics::kTabBarHeight + 1.0f + WideHeaderHeight() + metrics::kWideFooterHeight
                  : PresetBarHeight() + metrics::FooterHeight() + (mStack ? metrics::kStackTabBarHeight : 0.0f);
        return ViewSize().y - bars - (mLooperOpen ? LooperStripHeight() : 0.0f) -
               (mBuiltDeviceNotice.empty() ? 0.0f : DeviceNoticeHeight());
    }

    /// Why the player is not heard (no input chosen), as a line under the top bar; "" when nothing
    /// is wrong.
    [[nodiscard]] std::string DeviceNotice() const;
    [[nodiscard]] Ptr BuildDeviceNotice();

    [[nodiscard]] static float DeviceNoticeHeight()
    {
        return metrics::Touch() ? 36.0f : 30.0f;
    }

    std::string mBuiltDeviceNotice;

    /// The scene chips over the chain, and the Multi-Rig tabs over them when there are two rigs
    /// or more (BuildScenes). Touch sizes give the chips a 40 px row.
    [[nodiscard]] float SceneRowHeight() const
    {
        return ((metrics::Touch() ? 40.0f : 24.0f) + (MultiRigShown() ? 26.0f : 0.0f)) * SceneZoom();
    }

    /// The scale the chain is drawn at in the full layout. Under 1 its cards' text is held at its own
    /// size (NodeCard::Look::textHold). Heights kept between it and the panel, such as
    /// mChainAreaHeight, are the view's.
    [[nodiscard]] float ChainZoom() const
    {
        return mWide ? StageZoomFor(ViewSize().x, ViewSize().y, LimitedZoom(kChainZoom, StageMaxZoomPercent())) : 1.0f;
    }

    /// The most a large window enlarges the chain and the effect's panel, as the player set it.
    [[nodiscard]] double StageMaxZoomPercent() const;

    /// The scale of what is read and pressed round the chain (the scenes, the rigs' mixer, a composite's
    /// banner): the chain's, never under 1.
    [[nodiscard]] float SceneZoom() const
    {
        return std::max(1.0f, ChainZoom());
    }

    /// The scale the window has room for the effect's panel at in the full layout. It may be drawn at
    /// less, to show all of it (BuildEffectPage).
    [[nodiscard]] float StageZoom() const
    {
        return mWide ? StageZoomFor(ViewSize().x, ViewSize().y, LimitedZoom(kPanelZoom, StageMaxZoomPercent())) : 1.0f;
    }

    /// What a page under its section chips (or beside its side list) shows of its body without
    /// scrolling: where an empty state centres its message.
    [[nodiscard]] float PageRoom() const
    {
        const float nav = mWide ? 0.0f : Phone() ? PageBarHeight(false) : (metrics::Touch() ? 50.0f : 46.0f) + 1.0f;
        return std::max(120.0f, StageHeight() - nav - metrics::kPagePadTop - 16.0f);
    }

    /// An empty page or section: one centred message and a line on what to do, the same on every
    /// page (Tones, Jam, Pads). `height` 0 takes what its column gives it.
    Ptr EmptyState(const std::string& title, const std::string& hint, float height = 0.0f);

    /// The compact split with touch sizes puts the chain's + at the end of the scene row, hit
    /// over 44 px, as the web UI does, instead of floating it over the chain's bottom right.
    [[nodiscard]] bool AddInSceneRow() const
    {
        return metrics::Touch() && mSplit && !mWide;
    }

    /// Where a dialog that is a page goes, in the small layouts: between the preset bar and the
    /// footer (or the looper strip over it), right of the rail. `full`: over the bars too.
    [[nodiscard]] el::rect PageArea(bool full = false) const;
    /// A phone on its side, which has the width for a page's buttons and tabs in its one line and not
    /// the height for rows of them.
    [[nodiscard]] bool LowPage() const;

    /// The frame for the layout in force, around the region slots.
    Ptr BuildFrame();

    /// Chain and Effect are one page where the play stage is split.
    [[nodiscard]] bool PlayShown() const
    {
        return mPage == Page::Effect || (Split() && mPage == Page::Chain);
    }

    /// The effect has the stage to itself, with a way back to the chain it was picked in.
    [[nodiscard]] bool EffectOverChain() const
    {
        return mPage == Page::Effect && !Split();
    }

    /// The button back to the chain; its label where there is width for it.
    [[nodiscard]] std::shared_ptr<IconButton> BackToChain();

    [[nodiscard]] float BackToChainWidth() const
    {
        return StageWidth() >= 440.0f ? 72.0f : kBarControl;
    }

    /// The play stage is up: the chain over the editor, or (the full layout's Perform tab) over
    /// the pads. The compact frame's Perform is a page of its own, split or not.
    [[nodiscard]] bool PlayStageShown() const
    {
        return Split() && (PlayShown() || (mWide && mPage == Page::Pads));
    }

    /// The compact footer's pads button: the pads, or back from them.
    void TogglePads()
    {
        ShowPage(mPage == Page::Pads ? (Split() ? Page::Effect : Page::Chain) : Page::Pads);
    }

    // Shell.cpp
    Ptr BuildRail();
    Ptr BuildTopBar();

    // PresetBar.cpp: the preset's own controls, the same seven in every layout (the heart is in the
    // name). `large`: the full control bar's, with New and Save spelt out.
    struct PresetBar
    {
        Ptr previous, name, next, create, save, more;
    };

    [[nodiscard]] PresetBar BuildPresetBar(bool large);
    Ptr BuildScenes();
    Ptr BuildTransport();
    Ptr BuildStarting();
    Ptr BuildChainStage();
    // ThemeFlyout.cpp: the footer's Theme button, its flyout (the zoom, and a tile per theme), and
    // the zoom, kept in uiSettings.zoom.
    /// The footer's Theme button, in either frame: it opens the flyout.
    [[nodiscard]] Ptr BuildStackTabs();
    [[nodiscard]] std::shared_ptr<IconButton> BuildThemeButton();
    void ToggleThemeFlyout(el::rect anchor);
    void OpenThemeFlyout(el::rect anchor);
    void CloseThemeFlyout();
    /// The flyout's zoom select (100%, ...), bound to the zoom.
    [[nodiscard]] Ptr BuildZoomPicker();
    [[nodiscard]] float CurrentZoom() const;
    /// A zoom chosen in the UI: applied and stored.
    void SetZoom(float zoom);
    /// The next zoom stop up (1) or down (-1) from the zoom in force, or 100% (0).
    void StepZoom(int direction);
    /// Puts `zoom` on the view, and places what is open (the flyout, the Options sheet) again.
    void ApplyZoom(float zoom);
    /// Each tick: a stored zoom the view has not applied yet is applied, and one the host changed
    /// (QPlug's zoom keys) is stored.
    void SyncZoom();
    /// The flyout's App UI choice, where Soundshed Guitar hosts this UI and can draw itself with
    /// either (environment.nativeEditor): this one, or the web UI. Null anywhere else.
    /// `height` is set to how tall it is.
    [[nodiscard]] Ptr BuildAppUiChoice(float& height);
    /// With a screen reader that cannot read this UI (AccessBridge::UnservedScreenReader), offers
    /// the standard (web) UI, which it can, once a session.
    void OfferStandardUiForScreenReader();
    /// Touch sizes' Auto, On or Off, in a drop-down (the Options popover, ShellFrame.cpp).
    [[nodiscard]] std::shared_ptr<IconButton> TouchControlsButton();

    // The full layout (WideFrame.cpp).
    Ptr BuildTabBar();
    Ptr BuildHeader();
    Ptr BuildPlayStage();
    Ptr BuildWideFooter();
    /// The demo clip chooser and its play button, as both footers show them.
    [[nodiscard]] Ptr BuildDemoControls(float chooserWidth);
    /// The tempo, tap and the metronome's switch, as both footers show them.
    [[nodiscard]] Ptr BuildTempoControls(bool withTap, bool alone = false);
    /// Undo, redo, the A/B pair and the copy between them: the full footer, and the compact
    /// frame's Options sheet (bound, so they follow an undo made in the sheet without a rebuild).
    [[nodiscard]] Ptr BuildHistoryControls();
    void PlayOrStopDemo();
    void SetDemoRepeat(bool repeat);

    /// The global chain's cells (Controls.cpp): the compact Controls sheet and the full
    /// layout's control bar lay out the same ones. Their values and meters are bound (mLive).
    struct ControlCells
    {
        Ptr in, gate, transpose, eq, doubler, out;
        std::shared_ptr<MeterBar> inMeter, outMeter;
        Ptr mute;
        Ptr levelling; // input levelling, under the input meter
    };

    /// `cellWidth`: each knob's cell, narrowed where the compact strip has less room (640 wide);
    /// 0 for the web UI's control bar, where each stack is as wide as its own (.control-stack).
    ControlCells BuildControlCells(float cellWidth = 0.0f);
    /// A small panel beside `anchor` (a control's bounds), closed by a tap anywhere else but
    /// `passThrough`, where a tap reaches what is under it and the panel stays.
    void ShowPopover(Ptr panel, el::rect anchor, float width, float height, bool above = false,
                     std::optional<el::rect> passThrough = std::nullopt);
    /// The panel placed beside `anchor`, over a layer that calls `onOutside` when tapped (but in
    /// `passThrough`, which it leaves to what is under it).
    [[nodiscard]] Ptr PlacePanel(Ptr panel, el::rect anchor, float width, float height, bool above,
                                 std::function<void()> onOutside, std::optional<el::rect> passThrough = std::nullopt);
    void CloseDropdown();
    /// A drop-down list under `anchor`, as the web UI's menus open from their buttons.
    /// `above`: open upwards (else upwards only near the window's foot).
    void OpenDropdown(el::rect anchor, std::vector<MenuItem> items, float width = 180.0f, bool above = false);
    /// A drop-down whose options sit in columns side by side, each `width` wide (the web UI's
    /// multi-column metro-select, for the meters).
    void OpenDropdownColumns(el::rect anchor, std::vector<std::vector<MenuItem>> columns, float width,
                             bool above = false);
    void OpenOptions(el::rect anchor);
    void OpenNewPresetMenu(el::rect anchor);
    /// "New preset" for a menu: it asks first if the preset has unsaved changes.
    /// New: an empty preset or the basic signal chain (the web's New menu), asking first when
    /// the preset shown has unsaved changes.
    [[nodiscard]] MenuItem NewPresetItem(const std::string& label = Tr("common.newPreset"),
                                         const std::string& configuration = "basic");
    void LoadRandomPreset();

    // The chain's undo/redo and A/B (ShellFrame.cpp), as the web UI's footer (history.ts).
    /// An edit happened, or may have: the chain is compared and recorded once it stays still.
    void NoteChainEdit();
    void CommitChainHistory();
    void ApplyChainSnapshot(const guitarfx::uiclient::ChainSnapshot& target);
    void UndoChain();
    void RedoChain();
    void SetChainSlot(guitarfx::uiclient::ChainHistory::Slot slot);
    void CopyChainSlot();
    /// Closes any dialog shown as a page first, asking what it asks.
    void ShowPage(Page page);
    /// The page alone, under whatever is over it.
    void SwitchPage(Page page);
    /// Leaves Settings for the page it was opened from, as the web UI's closeSettings (navigation.ts).
    void CloseSettings();
    void SelectNode(const std::string& nodeId);
    void EnsureSelection();
    void SelectAddedNode();
    [[nodiscard]] const guitarfx::GraphNode* SelectedNode() const;

    // ChainStrip.cpp
    Ptr BuildChain(bool dropStrip = false, const std::shared_ptr<chain::HitMap>& dropHits = nullptr);
    /// The floating signal chain drop strip shown over the top of hidden-chain pages (Tones)
    /// while a model or IR is dragged (web: signalPath/resourceDropStrip.ts).
    [[nodiscard]] bool ChainVisible() const;
    [[nodiscard]] Ptr BuildResourceDropStrip(const std::string& resourceType);
    void ShowResourceDropStrip(const std::string& resourceType);
    void HideResourceDropStrip();
    /// Whether the full layout's chain is drawn as icon tiles: the bar under it dragged up
    /// past the cards' height, as the web UI's splitter does (signalPath/layout.ts).
    [[nodiscard]] bool IconChain() const;
    /// The full layout's control bar, or the play stage's chain, folded to a labelled chevron
    /// (the web UI's control-bar and signal-path collapse; kept in Nano Q's own UI settings).
    [[nodiscard]] bool ControlsCollapsed() const;
    [[nodiscard]] bool ChainCollapsed() const;
    void SetControlsCollapsed(bool collapsed);
    void SetChainCollapsed(bool collapsed);

    /// The full layout's control bar's height: folded, only its chevron's row.
    [[nodiscard]] float WideHeaderHeight() const
    {
        return !PlayStageShown()     ? metrics::TopBarHeight()
               : ControlsCollapsed() ? metrics::kCollapsedBarHeight
                                     : metrics::HeaderHeight();
    }

    [[nodiscard]] std::string ChainSignature() const;
    /// Files dragged in from the desktop (ChainStrip.cpp): a .nam model or a .wav IR held over
    /// an effect that plays one lights its card; dropped, it joins the library where it is and
    /// loads into that effect, or into the one shown, as the web UI's file drop does.
    void TrackFileDrop(const el::drop_info& info, bool leaving);
    bool DropFiles(const el::drop_info& info);
    /// The effect a model or IR file dropped at `where` goes into, or empty.
    [[nodiscard]] std::string FileDropTarget(const std::string& resourceType, el::point where) const;
    /// A card being dragged: the drop target under `to` is lit, and on `done` the card moves
    /// there by the web UI's rules (ChainDropRules).
    void DragCard(const std::string& nodeId, el::point from, el::point to, bool done);
    /// What lies under `to` in the chain for a drop: a card (not `except`'s), else a cable.
    [[nodiscard]] guitarfx::uiclient::NodeDropTarget DropTargetAt(el::point to, const std::string& except);

    /// An effect dragged out of the FX Library: lights where it would land, and adds it there when
    /// let go.
    // ChainDrag.cpp: dragging a node card, an FX library item, or an individual resource onto the chain.
    struct ResourceDropSlot
    {
        int resourceIndex = 0;
        std::string exposedResourceId;
    };

    struct ResourceChainDrag
    {
        enum class Kind
        {
            Library,
            FolderFile,
            Tone3000Model,
            Tone3000Tone
        };
        Kind kind = Kind::Library;
        std::string resourceType; // "nam" or "ir"
        std::string name;
        std::string resourceId;
        std::string filePath;
        std::string category;
        std::vector<std::string> tags;
        nlohmann::json metadata = nlohmann::json::object();
        guitarfx::uiclient::tone3000::Tone tone;
        guitarfx::uiclient::tone3000::Model model;
    };

    [[nodiscard]] std::optional<ResourceDropSlot> ResourceDropSlotForNode(const std::string& nodeId,
                                                                          const std::string& resourceType) const;
    void DragResourceToChain(const ResourceChainDrag& drag, el::point to, bool done);
    /// One-click fallback for drag-to-chain: loads into the selected compatible node or the first compatible node.
    void QuickLoadResourceToChain(const ResourceChainDrag& drag);
    /// Where a click loads a model or IR: the selected node if it takes one, else the first node
    /// of the chain that does.
    [[nodiscard]] std::optional<std::pair<std::string, ResourceDropSlot>> FindResourceLoadTarget(
        const std::string& resourceType) const;

    // Audition.cpp: the play button on a model or IR loads it for a listen, and a bar at the foot
    // of the window offers to keep it, put back what was there, or step to its neighbours in the
    // list it was played from (the web UI's signalPath/resourceAudition.ts).
    /// The list an auditioned item was played from, to step through: each row's key (a library
    /// id, a file's path) in the order shown, and what to load for one.
    struct AuditionSteps
    {
        std::vector<std::string> keys;
        std::function<std::optional<ResourceChainDrag>(std::size_t index)> item;
    };

    struct AuditionSession
    {
        std::string presetId, nodeId, nodeLabel, resourceType;
        ResourceDropSlot slot;
        /// What the slot held before the first listen: an id, else a path, else it was empty.
        std::string originalId, originalPath, originalName;
        ResourceChainDrag current;
        AuditionSteps steps;
    };

    /// Loads `item` for a listen, into `explicitTarget`, the node being auditioned, or the one a
    /// click would load. A file not in the library plays from where it is; it is added only when kept.
    void AuditionResource(const ResourceChainDrag& item, AuditionSteps steps = {},
                          std::optional<std::pair<std::string, ResourceDropSlot>> explicitTarget = std::nullopt);
    /// The session, if the preset it began in is still loaded and its node is still there;
    /// otherwise it is over, and null.
    AuditionSession* LiveAudition();
    void StepAudition(int direction);
    void KeepAudition();
    void RevertAudition();
    /// Up and Down step, Enter keeps and Esc puts back, while the bar is up. False for any other.
    bool AuditionKey(const el::key_info& k);
    void LoadAudition(const ResourceChainDrag& item);
    void EndAudition();
    void ShowAuditionBar();
    std::optional<AuditionSession> mAudition;
    Ptr mAuditionBar; // its layer, over the page on every page
    /// Whether the library entry `resourceId`, or the file at `filePath`, is the one being
    /// listened to: its row is drawn marked (RowMark.h).
    [[nodiscard]] bool IsAuditioned(const std::string& resourceId, const std::string& filePath) const;
    /// The lists that mark the row being listened to draw it again: it moved, or the listen ended.
    void RefreshAuditionRows();
    /// The models and IRs in the chain, as one number: the lists' ACTIVE badges follow it.
    [[nodiscard]] std::size_t ChainResourceStamp() const;
    /// How far the lists leave their last rows clear of the bar while it is up.
    static constexpr float kAuditionFootPad = 68.0f;
    bool mAuditionReveal = false; // the marked row is scrolled into view when next drawn
    std::size_t mChainResourceStamp = 0;

    void DragLibraryEffect(const guitarfx::uiclient::FxLibraryItem& item, el::point to, bool done);

    // PresetDrag.cpp: dragging in the preset library (PresetDrag.h).
    /// What is dragged follows the pointer, the place it would land is lit, and on `done` it lands.
    void DragLibraryItem(const LibraryDrag& item, el::point to, bool done);
    /// `subject` wrapped so a library drag can land on it (`spot` says how).
    [[nodiscard]] Ptr DropTarget(DropSpot spot, Ptr subject);
    /// `subject` wrapped so it can be dragged as `item`.
    [[nodiscard]] Ptr LibraryDragSource(LibraryDrag item, Ptr subject);

    /// The round + over the chain, on a touch screen: Add FX... (the FX Library) or Add Scene.
    void OpenAddMenu(el::rect anchor);

    [[nodiscard]] std::string SceneSignature() const;
    /// What the preset bar (or the full control bar) shows that a rebuild would change.
    [[nodiscard]] std::string TopBarSignature() const;

    // EffectPage.cpp
    [[nodiscard]] std::string EffectPageSignature() const;
    Ptr BuildEffectPage();
    /// The page at a scale, and how much of the stage's height it would take there.
    /// With `standard`, it is not the page that is made but the standard controls its request asks
    /// for, and null is returned.
    Ptr BuildEffectPage(float zoom, float& height, LayoutStandardRequest* standard = nullptr);
    void SyncEffectValues();
    void OpenEffectPresets();
    /// An enum's flyout (EnumPicker.cpp): search, its groups as tiles, its choices; hung from `anchor`.
    void OpenEnumPicker(const std::string& nodeId, const guitarfx::uiclient::EffectParamInfo& info, el::rect anchor);
    /// The same flyout for any value: `onChoose` gets the label chosen. `overOverlay`: it opens over
    /// a flyout already up, as a drop-down list does, and only it closes.
    void OpenEnumChooser(const guitarfx::uiclient::EffectParamInfo& info, el::rect anchor, double value,
                         std::function<void(std::size_t index)> onChoose, bool overOverlay);
    /// With `bareWidth`, the row alone, its label left to the caller (a custom layout's): it is told
    /// how wide the row is with the whole name on it.
    [[nodiscard]] Ptr BuildResourceSlot(const guitarfx::GraphNode& node, const std::string& resourceType,
                                        int resourceIndex, const std::string& label, bool optional,
                                        bool stacked = false, bool allowBrowse = true, float* bareWidth = nullptr);
    [[nodiscard]] Ptr BuildSplitBranches(const guitarfx::GraphNode& splitter);
    /// A third-party plugin node's list, Open Plugin and Browse (NodeControls.cpp).
    [[nodiscard]] Ptr BuildPluginHost(const guitarfx::GraphNode& node);
    [[nodiscard]] float PluginHostHeight(const guitarfx::GraphNode& node) const;
    /// Why the node's plugin did not load, while it is still the one picked; empty otherwise.
    [[nodiscard]] std::string PluginLoadFailureText(const guitarfx::GraphNode& node) const;
    /// A blend node's blend and its mode (NodeControls.cpp).
    [[nodiscard]] Ptr BuildBlendInfo(const guitarfx::GraphNode& node);
    /// The IR Cabinet's IR list between its slots (NodeControls.cpp).
    [[nodiscard]] Ptr BuildIrList(const guitarfx::GraphNode& node);

    // EffectLayoutPage.cpp: an effect drawn with its custom layout (the web UI's layoutRenderer.ts).
    /// The layout as one element `width` wide at most, its drawn height in `height`. A backdrop
    /// layout carries `defaultControls`, the standard controls laid out `controlsSize` big and
    /// drawn at the layout's scale times `controlsFit` (under 1 when they shrink into their area).
    [[nodiscard]] Ptr BuildEffectLayout(const guitarfx::GraphNode& node, const guitarfx::uiclient::EffectLayout& layout,
                                        float width, float availableHeight, Ptr defaultControls,
                                        el::extent controlsSize, float& height, float zoom, float controlsFit = 1.0f);
    // LayoutPicker.cpp: choosing between the standard controls and the effect's layouts.
    /// The header's layout button (signalPath/layoutSwitch.ts): the icon of what is showing, opening
    /// OpenLayoutMenu. Null when the effect has no layouts to choose; `width` is what it takes.
    [[nodiscard]] Ptr BuildLayoutChooser(const guitarfx::GraphNode& node, bool usingLayout, float& width);

    /// The web's Effect layout picker (layoutPicker.ts), a popover under the toggle: the layout,
    /// how widely it sticks (this effect, this preset, or a make or model keyword), and the rules
    /// saved for the effect.
    struct LayoutPickerDraft
    {
        std::string nodeId;
        el::rect anchor; // the header button it hangs from
        bool rulesTab = false;
        std::string layoutId; // empty: the one in use
        std::string scope = "effectType";
        std::string keyword;
        bool keywordTyped = false; // the keyword was chosen, so a reopen keeps it
        bool listOpen = false;     // the custom layouts' list is dropped down
    };

    /// The header button's menu: the standard controls, the custom layout, and Choose…, the picker.
    void OpenLayoutMenu(const std::string& nodeId, el::rect anchor);
    void OpenLayoutPicker(LayoutPickerDraft draft);

    // EffectLayoutPage.cpp: what a layout's controls do on `nodeId`, and its model and IR slot
    // rows (called while the layout is built: the node is held by reference).
    [[nodiscard]] LayoutActions LayoutActionsFor(const std::string& nodeId);
    [[nodiscard]] std::function<LayoutSlotRow(const guitarfx::uiclient::LayoutResourceSlot&)> LayoutSlotRows(
        const guitarfx::GraphNode& node);

    // LayoutEditor*.cpp: the layout designer (layoutDesigner.ts), over the whole window.
    enum class LayoutEditorStart
    {
        Edit,      // the layout itself; a factory layout as a copy of the user's own
        Duplicate, // a copy of it, as a new layout
        New,       // a new layout of the effect's controls
    };
    void OpenLayoutEditor(const std::string& nodeId, LayoutEditorStart start, const std::string& layoutId = {});
    void OpenLayoutEditorForEffectType(const std::string& effectType, LayoutEditorStart start,
                                       const std::string& layoutId = {}, const std::string& targetNodeId = {});
    /// `ask`: unsaved changes are kept unless the user says to discard them.
    void CloseLayoutEditor(bool ask);
    /// Per tick: the engine's answers, and the parts an edit left to build again.
    void SyncLayoutEditor();
    /// The engine's answers to a save, an import, an export and a picture chosen from a file.
    void TakeLayoutImagePick();
    void TakeLayoutExport();
    void TakeLayoutImport();
    void TakeLayoutSave();
    bool LayoutEditorKey(const el::key_info& k);
    void RebuildLayoutEditorCanvas();
    /// What draws `layout` at `scale`: the effect as it is in preview, else a stand-in for it at
    /// its default values, with the standard controls of a backdrop.
    [[nodiscard]] LayoutViewInput LayoutEditorView(const guitarfx::uiclient::EffectLayout& layout, double scale);
    /// The draft's standard controls as the effect's panel draws them, built again when what they
    /// are drawn from changes.
    const LayoutStandardControls& LayoutEditorStandardControls(const guitarfx::uiclient::EffectLayout& layout);
    [[nodiscard]] std::string LayoutStandardFor() const;
    /// The size an element is drawn at, once the canvas has drawn it.
    [[nodiscard]] std::optional<guitarfx::uiclient::LayoutSize> DrawnLayoutSize(
        const guitarfx::uiclient::layout_edit::Ref& ref) const;
    /// Takes what is typed in the designer's fields and not yet entered.
    void CommitLayoutField();
    // LayoutEditorFrame.cpp
    /// Shares out the window again when its size, the preview, the tab or an error changes that.
    void SyncLayoutEditorFrame();
    [[nodiscard]] Ptr BuildLayoutNameField();
    [[nodiscard]] Ptr BuildLayoutEditorTitle();
    [[nodiscard]] Ptr BuildLayoutEditorToolbar();
    [[nodiscard]] Ptr LayoutSaveButton();
    [[nodiscard]] Ptr BuildLayoutEditorStatus();
    void SetLayoutEditorPreview(bool on);
    void StepLayoutEditorZoom(int step);
    void FitLayoutEditor();
    /// One edit of the draft: `edit` changes it and says whether it did. Recorded for undo under
    /// `key` (an edit with the key of the last within a second joins its step); `structural`: the
    /// panel is built again (an element added or gone), else it keeps its fields as typed in.
    void EditLayoutDraft(const std::string& key, const std::function<bool(nlohmann::json&)>& edit,
                         bool structural = false);
    void SelectLayoutElement(const guitarfx::uiclient::layout_edit::Ref& ref);
    void StepLayoutHistory(bool redo);
    void SaveLayoutDraft();
    void DeleteLayoutDraft();
    /// Asks, saying how many saved choices go with it, then deletes a saved layout and those choices.
    void AskDeleteLayout(const std::string& effectType, const std::string& blendId, const std::string& layoutId,
                         const std::string& name, std::function<void()> onDeleted = {});
    void ResetLayoutDraft();
    void DuplicateLayoutDraft();
    void ExportLayoutDraft();
    void ImportLayoutDraft();
    void SetLayoutEditorZoom(double zoom, bool fitted = false);
    void CopyLayoutElement(bool cut);
    void PasteLayoutElement();
    void DuplicateLayoutElement();
    void DeleteLayoutElement();
    void AlignLayoutElement(guitarfx::uiclient::layout_edit::AlignEdge edge);
    void OpenLayoutElementMenu(const guitarfx::uiclient::layout_edit::Ref& ref, el::point at);
    /// A small picture of the layout for the library's lists, as a PNG data URL ("" if it cannot).
    [[nodiscard]] std::string LayoutThumbnail(const nlohmann::json& layout);
    // LayoutEditorLists.cpp
    [[nodiscard]] std::vector<guitarfx::uiclient::layout_edit::ResourceCandidate> LayoutEditorSlots() const;
    [[nodiscard]] std::vector<MenuItem> LayoutAddRows();
    [[nodiscard]] Ptr BuildLayoutAddList(float width);
    /// The layers, and how tall they all are in `height`.
    [[nodiscard]] Ptr BuildLayoutLayersList(float& height);
    void OpenLayoutAddMenu(el::rect anchor);
    void AddLayoutControls(bool all, const std::string& key = {});
    void AddToLayout(const std::function<guitarfx::uiclient::layout_edit::Ref(nlohmann::json&)>& add);
    // LayoutEditorPanel.cpp, LayoutEditorElementPanel.cpp, LayoutEditorMediaPanel.cpp, LayoutEditorColours.cpp
    [[nodiscard]] LayoutFormHost LayoutEditorFormHost();
    [[nodiscard]] Ptr BuildLayoutEditorPanel();
    void BuildLayoutCanvasProperties(LayoutForm& form);
    void BuildLayoutBackgroundProperties(LayoutForm& form, const nlohmann::json& background);
    void ChangeLayoutBackgroundType(int layer, const std::string& type);
    void BuildLayoutStandardControlsProperties(LayoutForm& form);
    void BuildLayoutControlProperties(LayoutForm& form, const nlohmann::json& control);
    void BuildLayoutLabelProperties(LayoutForm& form, const nlohmann::json& label);
    void BuildLayoutOverlayProperties(LayoutForm& form, const nlohmann::json& overlay);
    void AddLayoutPositionRows(LayoutForm& form, const guitarfx::uiclient::layout_edit::Ref& ref);
    void BuildLayoutCanvasMediaSections(LayoutForm& form);
    void BuildLayoutAssetsSection(LayoutForm& form);
    void AddLayoutCreditRows(LayoutForm& form, const guitarfx::uiclient::LayoutImageRef& image,
                             const std::string& title);
    void BuildLayoutControlMediaSections(LayoutForm& form, const guitarfx::uiclient::layout_edit::Ref& ref,
                                         const std::string& kind);
    void OpenLayoutColours(el::rect anchor, const std::string& label, const std::string& key,
                           const std::function<std::string(const nlohmann::json&)>& read,
                           const std::function<bool(nlohmann::json&, const std::string&)>& write);
    // LayoutEditorImagePicker.cpp, LayoutEditorSizePreview.cpp
    void OpenLayoutImagePicker(const std::string& title, const std::string& purpose, const std::string& currentImageId,
                               std::function<void(const std::string& imageId)> onPick, bool allowClear = true);
    void ShowLayoutImagePicker(const std::shared_ptr<LayoutImagePick>& pick);
    [[nodiscard]] Ptr LayoutImagePickerRow(const std::shared_ptr<LayoutImagePick>& pick,
                                           const guitarfx::uiclient::LayoutImageRef& ref, const std::string& category);
    void FileLayoutImage(const std::shared_ptr<LayoutImagePick>& pick, const std::string& imageId,
                         const std::string& category);
    [[nodiscard]] Ptr LayoutImageThumb(const std::string& imageId, float side);
    void BrowseLayoutImageFor(const std::string& purpose, std::function<void(const std::string& imageId)> onPick);
    [[nodiscard]] Ptr BuildLayoutImagePickerRow(const std::string& label, const std::string& purpose,
                                                const std::string& currentImageId,
                                                std::function<void(const std::string& imageId)> onPick,
                                                bool allowClear = true);
    void OpenLayoutSizePreview();
    void CloseLayoutSizePreview();

    // EqPlot.cpp: the EQ curves, in the effect editor and the Global EQ dialog.
    struct EqPlotSource
    {
        std::string effectType;
        guitarfx::uiclient::NodeAddress address; // where the spectrum watch points
        std::vector<std::string> feedKeys;       // where its spectrum arrives (ClientState::analysis)
        std::function<std::map<std::string, double>()> read;
        std::function<void(const std::string& key, double value, bool commit)> write;
    };

    struct EqPlotState
    {
        std::shared_ptr<ResponsePlot> plot;
        EqPlotSource source;
        std::string lastQuery; // the parameters last asked about
    };

    /// What an EQ dialog shows (EqDialog.cpp): the Global EQ or the backing-track EQ.
    struct EqDialogSpec
    {
        std::string title;
        EqPlotSource source;
        std::function<bool()> enabled;
        std::function<void(bool)> setEnabled;
        std::function<void()> reset;                    // the header's Reset, when the dialog has one
        std::function<void()> onClosed;                 // after the dialog has gone
        std::optional<guitarfx::uiclient::Topic> topic; // what moves the knobs from outside
        bool bandChoice = false;                        // offers 4, 6 or 8 bands; without it, four
        std::string page = {};                          // DialogParts::page
    };

    /// The resource browser's: its page's area, or its dialog's.
    [[nodiscard]] float ResourceBrowserWidth() const;

    void OpenEqDialog(EqDialogSpec spec);
    /// Its content for the window as it is, and what brings its knobs up to date.
    /// The Publish and Pack forms on a low page (LowPage): two columns, and under them what is being
    /// done or went wrong. A column's width, and the height it has before the form scrolls.
    [[nodiscard]] DialogParts BuildLowForm(const std::string& title, Ptr left, Ptr right, Ptr status, Ptr progress,
                                           std::vector<Ptr> actions);
    [[nodiscard]] float LowFormColumn() const;
    [[nodiscard]] float LowFormHeight() const;
    [[nodiscard]] DialogParts BuildEqDialog(const EqDialogSpec& spec, std::function<void()>& sync);

    [[nodiscard]] static bool IsEqPlotType(const std::string& type);
    [[nodiscard]] Ptr MakeEqPlot(EqPlotSource source, bool overlay);
    void SyncEqPlot(EqPlotState& state);
    void SyncEqPlotFeeds();
    [[nodiscard]] EqPlotSource NodeEqPlotSource(const guitarfx::GraphNode& node);

    // GateLearn.cpp: the noise gate's Learn, in a gate node's editor and the global gate's settings,
    // and the Multi-band Gate's, one meter per band.
    struct GateLearnTarget
    {
        guitarfx::uiclient::NodeAddress address;
        std::function<double()> threshold, hysteresis;
        double minDb = -80.0, maxDb = 0.0; // the threshold's range: the meter's ends
        std::function<void(double thresholdDb)> apply;
        std::function<void()> ensureEnabled; // a bypassed gate hears nothing
        // A Multi-band Gate: its bands' labels, low band first, their thresholds as the gate
        // applies them, and what sets a finished listen's thresholds (each band has one).
        std::vector<std::string> bandLabels;
        std::function<std::vector<double>()> bandThresholds;
        std::function<void(const std::vector<guitarfx::uiclient::GateLearnBandStatus>&)> applyBands;
    };

    [[nodiscard]] Ptr BuildGateLearn(GateLearnTarget target);
    [[nodiscard]] static float GateLearnHeight(const GateLearnTarget& target);

    // FlyoutParams.cpp: a settings flyout's parameter rows (flyoutParamControls.ts).
    struct FlyoutBinding
    {
        std::function<double(const guitarfx::uiclient::EffectParamInfo&)> value;
        std::function<void(const std::string& key, double value, bool commit)> apply;
        /// What a parameter does, as its control's tooltip; empty leaves the control's name there.
        std::function<std::string(const guitarfx::uiclient::EffectParamInfo&)> hint = {};
    };

    /// One row per parameter: label | knob, switch or picker | value; the rows follow the values.
    [[nodiscard]] Ptr BuildFlyoutParamRows(const std::vector<guitarfx::uiclient::EffectParamInfo>& params,
                                           const FlyoutBinding& binding);
    /// The rows' height: 38 each, a picker's 46.
    [[nodiscard]] static float FlyoutParamRowsHeight(const std::vector<guitarfx::uiclient::EffectParamInfo>& params);
    [[nodiscard]] GateLearnTarget NodeGateLearnTarget(const guitarfx::GraphNode& node);
    [[nodiscard]] GateLearnTarget MultibandGateLearnTarget(const guitarfx::GraphNode& node);
    void OpenGlobalGate(el::rect anchor);
    void OpenGlobalTranspose(el::rect anchor);
    /// Shifts the guitar. The transpose is on only while it shifts.
    void SetGlobalTransposeSemitones(double value);
    // Each gate's Learn under way: what sets its threshold when the engine says it is done,
    // whether the editor is open then or not (ApplyFinishedGateLearns, on each analysis status).
    std::map<std::string, GateLearnTarget> mGateLearnPending;
    void ApplyFinishedGateLearns();
    // InputLevelling.cpp: input levelling (the web UI's settings/inputCalibration.ts): the button
    // under the input meter, its flyout of profiles, and the training dialog.
    [[nodiscard]] Ptr BuildInputLevellingButton();
    /// `pickupTab`: on its Pickup Match tab, where the feature flag shows one (PickupMatchTab.cpp).
    void OpenInputLevelling(el::rect anchor, bool pickupTab = false);
    void OpenInputLevellingTraining();
    // PickupMatchTab.cpp: the global chain's Pickup Match (the web UI's pickupMatchGlobal.ts): its
    // tab in the input levelling flyout, with My Guitars, and the control bar's indicator.
    /// The flyout's Levelling | Pickup Match strip, or null while the feature flag is off.
    [[nodiscard]] Ptr BuildInputLevellingTabs(el::rect anchor, bool pickupTab);
    void OpenPickupMatchFlyout(el::rect anchor);
    /// The indicator beside IN: the target pickup's picture while Pickup Match is on.
    [[nodiscard]] Ptr BuildPickupMatchIndicator();
    /// The global chain, the settings or the saved guitars changed: switches Pickup Match off while
    /// its flag is off, and brings an open tab up to date (rebuilt only when its layout changed).
    void SyncPickupMatch();
    struct PickupMatchFlyout;
    std::shared_ptr<PickupMatchFlyout> mPickupFlyout; // the tab while it is open
    // DevicePage.cpp: the standalone app's audio and MIDI devices, at the top of Settings (the web
    // UI's settings/audioDevice.ts). SyncDevicePage runs every tick: the level lease, and a redraw
    // when a new device snapshot arrives. The meter is bound (mLive).
    struct DevicePage;
    /// The audio device card's rows, or (`midi`) the MIDI Devices card's.
    [[nodiscard]] Ptr BuildDeviceSection(bool midi = false);
    [[nodiscard]] Ptr BuildDeviceContent(bool midi);
    void SyncDevicePage();
    void DeviceRequest(const std::string& action, nlohmann::json args = nlohmann::json::object());
    std::shared_ptr<DevicePage> mDevicePage;
    // PresetDetailsView.cpp: full read-only Preset Details modal for local and community presets,
    // with reused signal chain rendering, scene switching, and compact demo audio controls.
    struct PresetDetailViewState;
    void OpenLocalPresetDetail(const std::string& presetId);
    void OpenCommunityPresetDetail(const guitarfx::uiclient::tones::Tone& item);
    void ShowPresetDetailModal();
    [[nodiscard]] Ptr BuildPresetDetail();
    void SyncPresetDetailModal();
    [[nodiscard]] std::string PresetDetailSignature() const;
    [[nodiscard]] Ptr BuildReadOnlyChain(const guitarfx::SignalGraph& graph, bool showMissingBadges = true,
                                         const std::map<std::string, std::string>& resourceNames = {},
                                         const std::map<std::string, std::string>& blendNames = {});
    std::shared_ptr<PresetDetailViewState> mPresetDetail;
    Ptr mPresetDetailOverlay;
    std::string mPresetDetailSignature;
    int mPresetDetailGeneration = 0;

    // TonePreview.cpp: a shared preset auditioned before installing it (a bar over every page
    // while it plays), a pack's own view, and links that open the Tones page on a shared tone.
    void SyncTonePreview();
    [[nodiscard]] std::string TonePreviewSignature() const;
    void OpenToneLink(const guitarfx::uiclient::tones::LinkTarget& target);
    void ShowPackDetail(const guitarfx::uiclient::tones::PackDetail& detail);
    [[nodiscard]] DialogParts BuildPackDetail(const guitarfx::uiclient::tones::PackDetail& detail);
    Ptr mTonePreviewBar; // shown in mPreviewBarSlot
    std::string mTonePreviewBarShown;
    bool mToneLinkTaken = false;
    std::optional<guitarfx::uiclient::tones::PackDetail> mPackDetail; // the pack view last shown,
    Ptr mPackDetailOverlay;                                           // its overlay while open,
    std::string mPackDetailSignature;                                 // and what it showed
    std::weak_ptr<ScrollAnchor> mPackDetailScroll;                    // its list, kept across a redraw
    std::string mPackDetailScrollId;                                  // for this pack
    std::optional<guitarfx::uiclient::tones::Tone> mTonesShared;      // the tone a link opened the page on
    // Automation.cpp: MIDI and automation, as the web UI's midiLearnMenu.ts and automationPanel.ts.
    /// A control's right-click MIDI Learn menu, for the address it drives.
    void OpenMidiLearnMenu(const guitarfx::uiclient::MidiLearnTarget& target, el::point at);
    /// A control's onMenu that opens it for one registry address ("looper.stop").
    [[nodiscard]] std::function<void(el::point at)> LearnMenu(std::string address);
    /// The same, for one node's parameter (nothing for one a mapping cannot reach), for its on/off
    /// (its card's power, its panel's switch), and for the global input and output knobs
    /// ("input", "output").
    void OpenNodeParamMidiMenu(const guitarfx::GraphNode& node, const std::string& paramKey, el::point at);
    void OpenNodeBypassMidiMenu(const guitarfx::GraphNode& node, el::point at);
    void OpenGlobalKnobMidiMenu(const std::string& knob, el::point at);
    /// The MIDI & Automation dialog: Mappings, Keyboard and MIDI Log.
    void OpenMidiAutomation();
    [[nodiscard]] Ptr BuildMidiAutomationBody(); // AutomationMappings.cpp, with the rest of its tabs
    [[nodiscard]] Ptr BuildMappingRow(const guitarfx::uiclient::AutomationSlotInfo& slot);
    [[nodiscard]] Ptr RemoveMappingButton(const std::string& label, std::function<void()> onClick);
    [[nodiscard]] Ptr BuildMidiOutOptions();
    /// What a mapping can control, by section under a search box, over the MIDI & Automation dialog.
    void OpenTargetList(std::vector<guitarfx::uiclient::AutomationTargetOption> options, const std::string& current,
                        std::function<void(const guitarfx::uiclient::AutomationTargetOption&)> onChoose);
    void OpenAutomationTargetPicker(const std::string& slotId);
    void OpenAddMapping(bool byKey); // a target, then the control or key to give it
    /// After every automation change: announces a finished learn, redraws the dialog.
    void SyncAutomation();
    /// Passes a key on to the engine's keyboard mappings when it is mapped, or a key learn waits.
    bool RouteAutomationKey(const el::key_info& k);
    bool mMidiDialogOpen = false;
    bool mMidiRebuildPosted = false;
    int mMidiDialogTab = 0;                        // Mappings, Keyboard, MIDI Log
    bool mMidiOutShown = false;                    // what is sent to the MIDI device, unfolded on Mappings
    SlotPtr mMidiDialogBody, mMidiDialogTabs;      // the tabs apart, for a low page's one line
    std::string mMenuLearnSlotId, mMenuLearnLabel; // the learn the right-click menu armed
    // IrAlignment.cpp: the IR Cabinet's Alignment section, in its editor (the web UI's irAlignmentPanel.ts).
    struct IrAlignmentPanel;
    /// The section's height for this node: 0 for any other effect, or a cab with no IR.
    [[nodiscard]] static float IrAlignmentHeight(const guitarfx::GraphNode& node);
    /// `inverts`: its Invert A and B, which the IR A/B cards hold when they are shown.
    [[nodiscard]] Ptr BuildIrAlignment(const guitarfx::GraphNode& node, bool inverts = true);
    void SyncIrAlignment();
    std::shared_ptr<IrAlignmentPanel> mIrAlignment;

    // LiveSections.cpp: the 3D Spatial panner and the Signal Analyzer, fed live by the engine.
    /// The section for `node`, or null for an effect without one; `height` is what it needs at
    /// `width`, the section's inner width as the effect page lays it out.
    [[nodiscard]] Ptr BuildLiveSection(const guitarfx::GraphNode& node, float width, float& height);
    void SyncLiveSection();
    std::weak_ptr<el::element> mSpatialPanner, mAnalyzerPanel;
    std::string mLiveNodeId;

    /// A control's cell as the effect page builds it: its width and the cell, named `shown`.
    using ParamCellMaker =
        std::function<std::pair<float, Ptr>(const guitarfx::uiclient::EffectParamInfo& info, const std::string& shown)>;
    /// Pickup Match's design blocks (EqPlot.cpp): one per side set to Custom Design, its design
    /// controls made by `makeCell`, its summary from the curve's reply, and the note. Null when
    /// neither side is custom; `height` is what they take `width` wide.
    /// `makeRows`: the design controls as a flyout's rows (the input flyout's tab) in place of
    /// cells in their group's box; it gives their height. `overlay`: the flyout's, whose curve
    /// replies describe its own node.
    using PickupDesignRowMaker =
        std::function<Ptr(const std::vector<guitarfx::uiclient::EffectParamInfo>& params, float& height)>;
    [[nodiscard]] Ptr BuildPickupDesignBlocks(const guitarfx::GraphNode& node, float width,
                                              const ParamCellMaker& makeCell, float& height,
                                              const PickupDesignRowMaker& makeRows = nullptr, bool overlay = false);
    void NotePickupDesigns(const std::map<std::string, double>& summary, bool overlay = false);
    /// A Pickup Match parameter its design blocks show, so the knob groups leave it out.
    [[nodiscard]] static bool IsPickupDesignParam(const std::string& key);

    /// What the design blocks show of a node: each side's summary, and the pills drawing it.
    struct PickupDesignView
    {
        std::map<std::string, std::string> text;
        std::string nodeId;
        std::vector<std::weak_ptr<el::element>> pills;
    };

    PickupDesignView mPickupDesign;        // the effect page's
    PickupDesignView mOverlayPickupDesign; // the input flyout's Pickup Match tab
    /// The graphic EQ's sliders over its curve (GraphicEq.cpp), `width` wide; `height` is what it takes.
    [[nodiscard]] Ptr BuildGraphicEq(const guitarfx::GraphNode& node, float width, float& height);
    /// The width the graphic EQ's bands stand in one row at their narrowest.
    [[nodiscard]] static float GraphicEqNaturalWidth(const guitarfx::GraphNode& node);
    /// What the EQ sections' layout depends on (the graphic EQ's bands, Pickup Match's custom
    /// sides), for EffectPageSignature.
    [[nodiscard]] std::string EqSectionSignature(const guitarfx::GraphNode& node) const;

    // DspStatusView.cpp: the effect's and the output's DSP status readouts.
    struct DspStatusView
    {
        const guitarfx::uiclient::DspStatusReadout* readout = nullptr;
        guitarfx::uiclient::DspStatusMeter meter;
        guitarfx::uiclient::NodeAddress address; // where its loudness is measured; no scope: the output
        SlotPtr slot = MakeSlot();
        std::map<guitarfx::uiclient::DspStatusItem, std::weak_ptr<Text>> values;
        el::rect popoverAnchor;
    };

    void FillDspStatus(const std::shared_ptr<DspStatusView>& view);
    void SetDspStatusItems(const std::shared_ptr<DspStatusView>& view,
                           const std::vector<guitarfx::uiclient::DspStatusItem>& items);
    [[nodiscard]] Ptr BuildDspStatus(const guitarfx::uiclient::DspStatusReadout& readout, const std::string& nodeKey,
                                     const guitarfx::uiclient::NodeAddress& address, bool overlay);
    void SyncDspStatus();
    void OpenOutputStatus(el::rect anchor);
    std::shared_ptr<DspStatusView> mEffectDspStatus, mOutputDspStatus;
    bool mShowDspStatus = false; // the effect's readout, under its header

    // MultiRig.cpp: tabs over the chain, the inline mixer, saved Multi-Rigs.
    [[nodiscard]] bool MultiRigShown() const;
    [[nodiscard]] std::string MixerSignature() const;
    [[nodiscard]] Ptr BuildMixerTabs();
    [[nodiscard]] Ptr BuildInlineMixer();
    void SaveMultiRig();
    [[nodiscard]] Ptr BuildMultiRigList();
    // PresetChooser.cpp: the preset library as the web UI's popover under the preset selector.
    void OpenPresetChooser(el::rect anchor);
    [[nodiscard]] Ptr BuildPresetChooser();
    void RebuildPresetChooser();
    bool mMixTab = false;        // the Mix tab: the inline mixer in place of the chain
    bool mShowMultiRigs = false; // the preset chooser lists saved Multi-Rigs

    // SoftwareUpdate.cpp: the once-a-session update check and its Update button.
    void SyncUpdateCheck();
    [[nodiscard]] Ptr BuildUpdateButton();
    void OpenUpdateDialog();
    /// The banner over every Settings section while an update waits; null when none does.
    [[nodiscard]] Ptr BuildUpdateBanner(float width);

    // Tone3000Key.cpp: the player's own Tone3000 key, for when the relay is off. `required`: the
    // web UI's "Tone3000 API Key Required" over a shared preset's install, with Cancel Import and
    // Open Settings; else Settings' Save. A key is kept only once Tone3000 takes it.
    void OpenTone3000KeyDialog(bool required, std::function<void()> proceed = {}, std::function<void()> cancel = {});
    /// The relay's health as Settings shows it, and whether a check is under way.
    std::string mTone3000Health = Tr("settings.apiHealthNotChecked");
    bool mTone3000HealthChecking = false;
    // The effect panel's picture the Settings page was built with (Settings > User Interface).
    std::string mSettingsPanelBackground;
    bool mUpdateChecked = false;
    double mUpdateCheckAt = 0.0;
    std::optional<guitarfx::uiclient::AvailableUpdate> mUpdate;

    /// The Simple Cabinet's Match an IR and Export as IR.
    [[nodiscard]] Ptr BuildCabTools(const guitarfx::GraphNode& node);
    void SyncIrExport();
    /// The tools' buttons disabled and the status set while a match or an export runs.
    void ShowCabToolsState();
    std::string mPendingIrExport; // the request id of an export as IR still out
    bool mCabMatchPending = false;
    std::weak_ptr<Text> mIrExportStatus;
    std::weak_ptr<PlotToolButton> mCabMatchButton, mIrExportButton;
    std::optional<EqPlotState> mEffectPlot;  // the effect editor's
    std::optional<EqPlotState> mOverlayPlot; // a dialog's (the Global EQ)

    // MultibandSection.cpp: the Multi-band Compressor's and Distortion's Bands plot, fed with the
    // node's spectrum in and out and its band meters while no EQ plot has the spectrum watch.
    [[nodiscard]] Ptr BuildMultibandPlot(const guitarfx::GraphNode& node);
    /// Keeps the plot's feed going; false when there is no plot on show to feed.
    bool SyncMultibandFeed();
    std::shared_ptr<MultibandPlot> mMultibandPlot;
    EqPlotSource mMultibandSource;

    // PadsView.cpp
    [[nodiscard]] Ptr BuildPadsView();
    /// Puts a preset (`presetId`, else the one playing) on a pad of the active setlist, asking
    /// before it replaces another.
    /// Puts the preset playing on an empty pad of the active setlist. The message offers to take
    /// it off again.
    void FillEmptyPad(int index);
    void AssignSetlistPad(int index, const std::string& presetId = {});
    /// Empties a pad, asking first unless `confirm` is false (the setlist builder's ×).
    void ClearSetlistPad(int index, bool confirm = true);
    /// Pad `from` dragged onto pad `to` in the setlist builder: moved there in the setlist's order
    /// onto a pad with a preset, put there (the one it left emptied) onto an empty one.
    void MoveSetlistPad(int from, int to);
    /// Add bank: the next setlist, opened in the bank editor once the engine has made it.
    void AddSetlistBank();
    /// The setlist's steps and name in the middle of the pads' line, `withMode` when the mode
    /// switch is at its right, or the field to rename it.
    [[nodiscard]] std::vector<Ptr> BuildSetlistBar(bool withMode);
    /// Edit and Add, for the line's right end.
    [[nodiscard]] std::vector<Ptr> BuildSetlistActions();
    /// The setlist builder's bank strip: the bank before, this one or its editor, the bank after
    /// (TonesSetlist.cpp).
    [[nodiscard]] Ptr BuildSetlistBankStrip();

    /// What renames the active setlist: its name field, and Save, Cancel and Delete.
    struct BankEditor
    {
        Ptr field, save, cancel, remove;
    };

    [[nodiscard]] BankEditor BuildBankEditor(const guitarfx::uiclient::Setlist& setlist, float textSize);
    /// Opens the editor on a setlist just added, and closes it once another setlist is active.
    void SettleBankEditor();
    /// The active setlist's pads; the `builder`'s take dragged pads and clear with a × (TonesSetlist.cpp).
    [[nodiscard]] std::vector<Ptr> BuildSetlistPads(bool builder);
    /// A pad for each effect type in the chain, which switches every effect of that type.
    [[nodiscard]] std::vector<Ptr> BuildStomps();
    /// A pad for each scene of a preset that has several.
    [[nodiscard]] std::vector<Ptr> BuildScenePads();
    /// Before the page changes: the tuner stops with its page, and the pads give way to the editor
    /// (refill it, and unlight the footer's pads button).
    void LeavePage();

    // EffectPadsView.cpp: the pads' Effects mode (behind the Effects Performance Pads feature)
    /// The Active preset card, the effect pads `columns` across, and the assignment panel.
    [[nodiscard]] Ptr BuildEffectPadsBody(int columns, bool short_);
    void PressEffectPad(int padIndex);
    void AssignEffectPad();
    void ClearEffectPad();
    /// The Setlist / Effects switch, or null while the feature is off, which it also reads for
    /// turning off (the mode goes back to Setlist then, as the web UI's does).
    [[nodiscard]] Ptr BuildPadModeSwitch();

    // PresetBrowser.cpp: the parts of a list of the library's presets, in the chooser and in Tones >
    // Your Presets.
    /// What one of them keeps when it is rebuilt.
    struct PresetBrowser
    {
        std::shared_ptr<el::basic_input_box> searchBox; // with what was typed
        Ptr searchElement;
        SlotPtr list;
        std::weak_ptr<ScrollAnchor> folderScroll, listScroll;
        std::weak_ptr<el::port_base> tagScroll;
    };

    static constexpr float kPresetSourcesWidth = 134.0f;
    static constexpr float kPresetOrderWidth = 118.0f;
    PresetBrowser mChooser, mLocal;
    // What both show: these, the engine's folder, and the settings' source and order.
    std::string mPresetSearch;
    std::vector<std::string> mPresetTags;
    [[nodiscard]] std::string PresetFolderShown() const;
    [[nodiscard]] guitarfx::uiclient::PresetQuery ShownPresets() const;
    [[nodiscard]] std::size_t CountPresetsIn(const std::string& folderId) const;
    [[nodiscard]] Ptr BuildPresetSearch(PresetBrowser& browser);
    /// All / User / Factory.
    [[nodiscard]] Ptr BuildPresetSources();
    /// By name or the top rated first.
    [[nodiscard]] Ptr BuildPresetOrder();
    /// The tag filter and the tags that are on, which scroll sideways.
    [[nodiscard]] Ptr BuildPresetTags(PresetBrowser& browser);
    /// Turns a tag of the presets' filter on or off, and the list it is chosen from.
    void TogglePresetTag(const std::string& tag);
    /// Makes a folder inside the one on show, or at the top level from a list that is not one.
    [[nodiscard]] Ptr BuildNewFolderButton();
    /// The name of a new folder in `parentId` (none: the top level), asked for under the button.
    void OpenNewFolderFlyout(el::rect anchor, const std::string& parentId, const std::string& title);
    /// New folder and the tag filter, with the order at the right.
    [[nodiscard]] Ptr BuildPresetFilterRow(PresetBrowser& browser);
    [[nodiscard]] Ptr BuildFolderColumn(PresetBrowser& browser);
    /// Its rows alone. `picked`, where given, comes before a folder is shown or made.
    [[nodiscard]] std::vector<Ptr> BuildFolderRows(PresetBrowser& browser, std::function<void()> picked = {});
    void ShowPresetFolder(const std::string& folderId);
    [[nodiscard]] Ptr BuildPresetListContent(PresetBrowser& browser);
    [[nodiscard]] Ptr BuildNoPresets();
    /// One line of the preset list; `folder` is the path of the folders it is in.
    [[nodiscard]] Ptr BuildPresetRow(const PresetBrowser& browser, const guitarfx::uiclient::PresetSummary& preset,
                                     const std::string& folder, bool striped);
    void RebuildPresetList(PresetBrowser& browser);
    void RebuildPresetBrowsers();
    // PresetsPage.cpp
    /// Loads it, asking first when there are unsaved changes, and goes to the chain if `showChain`.
    void LoadWithConfirm(const std::string& presetId, bool showChain = true);
    /// Starts a community tone preview, asking first if the active non-preview preset has unsaved edits.
    void PreviewToneWithConfirm(const guitarfx::uiclient::tones::Tone& item, std::string sceneId = {},
                                std::function<void(bool ok)> onReady = {});
    // UnsavedChanges.cpp
    /// Runs `proceed` (a switch to another preset) once no change would be lost by it: at once when
    /// there is none, else when the player has saved them or said not to. With `rigId`, only that
    /// rig is going.
    void KeepChangesThen(std::function<void()> proceed, const std::string& rigId = {});
    /// Takes a rig out of the mix, asking first about its changes.
    void RemoveRig(const std::string& presetId);
    /// The next step of a save KeepChangesThen started: the next rig to save, or going on.
    void SyncKeptChanges();
    /// The Standalone's window was closed over unsaved changes: asks, then lets it close.
    void ConfirmAppClose();
    std::weak_ptr<Ptr::element_type> mCloseQuestion; // on screen while mOverlay is this

    /// Going on waits for changes that are being saved, one rig after another.
    struct KeptChanges
    {
        std::function<void()> proceed;
        std::string rigId;   // the rig that is going, or "" for every one playing
        std::string focused; // the rig asked to be the one edited, as only that one can be saved
        std::string saving;  // the one whose save is on its way, or in the save dialog
        double since = 0.0;  // when the wait for the engine began
    };

    std::optional<KeptChanges> mKeptChanges;

    /// Asks Save, Don't save or Cancel about work that is about to be lost. The question is gone,
    /// with the dialog it interrupted back, when the answer is heard; Cancel does nothing more.
    void AskToSave(const std::string& question, std::function<void()> save, std::function<void()> drop);

    /// Going on waits for something else that is being saved.
    struct OnceSaved
    {
        std::function<bool()> saved;
        std::function<void()> proceed;
        double since = 0.0;
    };

    std::optional<OnceSaved> mOnceSaved;
    /// The preset selector's previous and next, asking first about unsaved changes.
    void StepPresetWithConfirm(int direction);
    /// Plays a slot of the active setlist (a pad, a setlist row), asking first about unsaved
    /// changes when that loads another preset.
    void SelectSetlistSlot(int index);
    void DeleteWithConfirm(const std::string& presetId);
    void OpenPresetRowMenu(const guitarfx::uiclient::PresetSummary& preset, el::rect anchor);
    void OpenFolderMenu(const std::string& folderId, el::rect anchor);
    void OpenNewFolderPrompt(const std::string& parentId);

    /// How a prompt asks, as the web UI's showPrompt.
    struct PromptOptions
    {
        std::string message;                         // a line or two above the field, saying what to enter
        std::string placeholder = Tr("common.name"); // what the empty field reads
        bool multiline = false;                      // several lines, in a box where Enter starts a new one
        bool allowEmpty = false; // OK with nothing entered gives ""; otherwise it waits for something
        /// Tags offered under a one-line field as "+ tag" chips: a click adds one to what is
        /// typed, after a comma, and takes its chip away.
        std::vector<std::string> suggestedTags;
    };

    /// A menu or prompt opened from another menu's item, once that menu has closed.
    void PostMenu(const std::string& title, std::vector<MenuItem> items);
    void PostPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                    std::function<void(const std::string&)> onSubmit);
    void PostPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                    PromptOptions options, std::function<void(const std::string&)> onSubmit);

    // TonesPage.cpp: tone sharing, as the web UI's Tones tab
    enum class TonesTab
    {
        Presets,
        Packs,
        Installed,
        Mine // My Content: the account's own presets and packs
    };
    /// The Tones tab's sections, as the web UI's (tonesPanel/tabs.ts): Community Presets
    /// (tone sharing, the sections above), Your Presets, Tone 3000, and Models & IRs (the library
    /// and the saved folders as one page). Community follows Tone Sharing, Tone 3000 its own;
    /// Your Presets and Models & IRs are always there.
    enum class TonesSection
    {
        Community,
        Local,
        Tone3000,
        ModelsIrs
    };
    Ptr BuildTonesPage();
    /// Opens Tones > Models & IRs: on the library, or (`folders`) on the saved folders. What a
    /// link to either of the two tabs it replaced comes to.
    void OpenModelsIrs(bool folders);
    void OpenCollection(LibraryCollection collection);

    // Tones > Models & IRs (library/ModelsIrsPage.h): a part of the shell with its own state,
    // made the first time the page is shown.
    friend class ModelsIrsPage;
    friend class PickerLibraryPane;
    std::shared_ptr<ModelsIrsPage> mModelsIrs;
    [[nodiscard]] ModelsIrsPage& ModelsIrs();

    // ResourceRows.cpp: the one row a model or an IR is listed as (library/ResourceRow.h), on
    // the Models & IRs page and in a slot's dialog, and what its actions and its menu do.
    [[nodiscard]] std::shared_ptr<resource_browser::ResourceRow> MakeResourceRow(const resource_browser::RowSpec& spec);
    /// The row's menu, which is also its right-click menu: Edit, Add to library, Show in folder,
    /// Copy path, then Delete or Remove from index.
    void OpenResourceRowMenu(const resource_browser::RowSpec& spec, el::rect anchor);
    /// Makes a folder file a library entry, and says so (unless `quiet`: one of several, said
    /// once by what added them); with `favourite` it is starred once it is there.
    void AddFolderFileToLibrary(const guitarfx::uiclient::ResourceFolderListing::File& file,
                                const nlohmann::json* toneDetails, bool favourite, bool quiet = false);
    /// The category a folder file is filed under when it is added: an IR is a cab; a model takes
    /// its own, else the name of the folder it lies in (the web UI's folderFilePayload).
    [[nodiscard]] static std::string FolderImportCategory(const guitarfx::uiclient::ResourceFolderListing::File& file);
    /// Stars the files added with `favourite` whose entries have arrived.
    void ResolvePendingResourceStars();
    std::set<std::string> mPendingResourceStars; // their comparable paths
    /// Asks, then deletes library entries (type, id); the engine's answer says what it did. With
    /// everything chosen in use, says by what instead. `aside`: over a dialog that stays open.
    void ConfirmDeleteLibraryEntries(std::vector<std::pair<std::string, std::string>> entries, bool aside = false);
    /// Tones > Your presets, searching for `name`.
    void ShowYourPresets(const std::string& name);
    /// A toolbar's drop-down button: what is chosen and a caret, lit when it is not the default,
    /// with `count` as a badge. `onOpen` is told where the button is, for its list to hang from.
    [[nodiscard]] Ptr ToolSelect(const std::string& label, bool chosen, std::function<void(el::rect anchor)> onOpen,
                                 int count = 0, const std::string& tooltip = {});

    /// The tag filter of a list (tagFilterMenu.ts). Models & IRs, the model and IR picker, both preset
    /// lists, Community and the riff library all use it.
    struct TagFilter
    {
        /// The tags to offer, each with how many of the list carry it (0 shows no number).
        std::function<std::vector<std::pair<std::string, int>>()> tags;
        /// The tags that are on. One no longer offered is listed too, to be turned off.
        std::function<std::vector<std::string>()> chosen;
        std::function<void(const std::string&)> toggle;
        std::function<void()> manage; // opens the tag manager, where the list has one
        bool exact = false;           // tells "Lead" from "lead"
        std::size_t rows = 0;         // room for this many, where turning tags off can offer more
    };

    /// The presets' own (PresetBrowser.cpp).
    [[nodiscard]] TagFilter PresetTagFilter();
    /// Its button, with how many are on as a badge.
    [[nodiscard]] Ptr TagFilterButton(TagFilter filter);
    /// The searchable list the button opens, which stays open while tags are turned on and off.
    void OpenTagFilter(el::rect anchor, TagFilter filter);
    /// The tags that are on, each with a cross, ended by `clear` as Clear all where there is one.
    [[nodiscard]] Ptr TagFilterChips(const std::vector<std::string>& chosen,
                                     std::function<void(const std::string&)> toggle, std::function<void()> clear);
    /// The key of the details panel whose "All metadata" is open; none is, to begin with.
    std::string mDetailsMetadataOpen;
    /// The key of the details panel currently showing its "Used by" tab; none is, to begin with.
    std::string mDetailsTabUsedByKey;
    [[nodiscard]] bool TonesSectionOn(TonesSection section) const;
    /// The section to show for `wanted`: itself if it is on, else the first that is.
    [[nodiscard]] TonesSection ResolveTonesSection(TonesSection wanted) const;
    /// Opens the Tones page on Community Presets' `tab` (a link to tone sharing).
    void OpenTonesCommunity(TonesTab tab);
    Ptr BuildTonesCommunity();
    /// Shows a tab of Community Presets, and cards or a list on it.
    void PickTonesTab(TonesTab tab);
    void LayOutTones(bool asList);
    // TonesPhone.cpp: the Tones pages' bars in a phone-sized window, and Your Presets under its own.
    /// The bar with its menu of the Tones pages.
    [[nodiscard]] PageBar TonesBar();
    [[nodiscard]] Ptr BuildTonesCommunityBar(std::vector<Ptr> find);
    [[nodiscard]] Ptr BuildTonesLocalPhone(Ptr search);
    [[nodiscard]] Ptr BuildTone3000Bar(std::vector<Ptr> find);
    void OpenPresetFoldersPanel(el::rect anchor);
    void OpenPresetFiltersPanel(el::rect anchor);
    void OpenTone3000FiltersPanel(el::rect anchor);
    bool mPhoneSetlistOpen = false; // the setlist beside or under Your Presets on a phone
    // TonesLocal.cpp: Your Presets, the presets on this machine with the folders down the side
    // (tonesPanel/localPresets.ts).
    Ptr BuildTonesLocal();
    [[nodiscard]] std::string TonesLocalSignature() const;
    // TonesSetlist.cpp: the setlist builder down the right of Your Presets.
    [[nodiscard]] bool TonesSetlistShown() const;
    /// The Tones tab's setlist builder, the given width across (TonesSetlist.cpp).
    [[nodiscard]] Ptr BuildTonesSetlist(float width);
    [[nodiscard]] std::string TonesSetlistSignature() const;
    /// A card dropped on the builder but not on a pad: onto the first empty pad.
    void AddPresetToSetlistBank(const std::string& presetId);
    // TonesTone3000.cpp: the Tone 3000 browser (tone3000Browser.ts, tones-tone3000.html).
    Ptr BuildTonesTone3000();
    [[nodiscard]] std::string TonesTone3000Signature() const;
    /// Shows page `page` of the open category's results (or the favourites): from the hour's
    /// cache unless `refresh`, else from Tone3000.
    void BrowseTone3000(int page, bool refresh);
    /// Imports every model of a tone into the library (the card's Import).
    void ImportTone3000Tone(const guitarfx::uiclient::tone3000::Tone& tone);
    /// Imports a single matched model from Tone3000 into the library (By Audio card's Import Match).
    void ImportTone3000Model(const guitarfx::uiclient::tone3000::Tone& tone,
                             const guitarfx::uiclient::tone3000::Model& model);
    /// Switches to By Audio mode and searches for A2 captures similar to `model`.
    void FindSimilarTone3000Model(const guitarfx::uiclient::tone3000::Tone& tone,
                                  const guitarfx::uiclient::tone3000::Model& model);
    /// Discover, Search or Favourites; the same one again closes a tone page open over it.
    void SetTone3000Mode(guitarfx::uiclient::Tone3000Mode mode);
    /// Search kept to one creator's tones (Discover's creators, a tone page's "See all").
    void BrowseTone3000Creator(const std::string& username, const std::string& label);
    /// Search sorted by trending, from Discover's hot list.
    void BrowseTone3000Trending();
    /// A search from a tone page's tag, gear or Similar row, kept to the gear's category.
    void SearchTone3000For(const std::string& query, const std::string& gear);
    // TonesDiscover.cpp: Discover (tone3000Discover.ts): the trending hero and hot list, a
    // suggestion, the top creators. Fetched only when what it has is over an hour old.
    [[nodiscard]] Ptr BuildTone3000Discover(float width);
    void LoadTone3000Discover(bool refresh);
    /// Where a tone stands on this week's hot list (1 to 10), or 0.
    [[nodiscard]] int Tone3000HotListRank(const std::string& toneId) const;
    // TonesTonePage.cpp: a tone as a page of its own (tone3000TonePage.ts), over the list it was
    // opened from; Back steps down the pages to it.
    [[nodiscard]] Ptr BuildTone3000TonePage(float width);
    void OpenTone3000TonePage(const guitarfx::uiclient::tone3000::Tone& tone);
    void Tone3000TonePageBack();
    [[nodiscard]] bool HasTone3000TonePage() const;
    void CloseTone3000TonePages();
    void ImportTone3000PageSelection();
    void LoadTone3000PageRow(bool similar);
    // SectionNav.cpp
    [[nodiscard]] Ptr WithSectionNav(SectionNav nav, Ptr content);
    /// Says where publishing is (Soundshed Guitar), with a way to My Content.
    void OpenPublishInfo(bool pack = false);
    // TonesPublish.cpp: publishing presets, creating/editing packs, and CC0 consent.
    void OpenPublishPresetFlow();
    void OpenPublishPresetModal();
    std::string mPackFormId, mPackFormFolder; // what the pack form was opened for last
    void OpenPackFlow(const std::string& packId = {}, const std::string& preCheckItemId = {});
    void OpenFolderPackFlow(const std::string& folderId);
    void OpenPackModal(const std::string& packId = {}, const std::string& preCheckItemId = {},
                       const std::string& folderName = {}, std::vector<std::string> folderPresetIds = {});
    void EnsurePublishConsent(std::function<void()> onAccepted,
                              std::function<void(const std::string& reason)> onCancelled);
    [[nodiscard]] std::string TonesPageSignature() const;
    /// Asks the service for the open tab's tones: page 1 afresh, or with `more` the next page.
    void LoadTones(bool more);
    /// The account's profile (creator name and bio) and Sign Out, or signing in where there is none.
    void OpenToneAccount();

    /// Signing in to Community (TonesSignIn.cpp): what asked for it, and what to do once it is done.
    struct SignInRequest
    {
        bool publishing = false; // says it is to publish
        std::function<void()> then;
        std::string email; // typed before, on the way back from the code
    };

    /// Its first step, an email; or, with the address a code was sent to, the code.
    void OpenToneSignIn(SignInRequest request, const std::string& sentTo = {});
    /// A search typed into the Presets search runs this long after the last key (the web's 250 ms).
    void TickToneSearch();
    /// Deletes the account's own preset or pack from tone sharing, once confirmed (My Content).
    void DeleteMyTone(const guitarfx::uiclient::tones::Tone& tone);
    void OpenPackDetail(const guitarfx::uiclient::tones::Tone& pack);
    void ShareTone(const guitarfx::uiclient::tones::Tone& tone);
    [[nodiscard]] std::shared_ptr<artist::image> RemoteImage(const std::string& url);

    // JamPage.cpp: the Jam tab, as the web UI's (ui-components/panels/jam-panel.html): its
    // sections along the top, then the one open. PracticeToolPage.cpp: the Practice Tool section.
    enum class JamSection
    {
        BackingTracks,
        Scales,
        Riffs,
        Practice
    };
    [[nodiscard]] bool JamShown() const; // the feature is on
    [[nodiscard]] std::vector<JamSection> JamSections() const;
    Ptr BuildJamPage();
    [[nodiscard]] std::string JamPageSignature() const;
    /// Every tick: the Practice Tool's playhead and readouts, its sends that wait on a pause.
    void SyncJam();
    // On a phone these put what sets them in `bar`, and give back what is under it.
    [[nodiscard]] Ptr BuildRiffSection(PageBar* bar);
    [[nodiscard]] Ptr BuildPracticeTool(float width, PageBar* bar);
    [[nodiscard]] std::string PracticeToolSignature() const;
    void OpenPracticeProjects(el::rect anchor);
    /// The song sections a loop being named can take (the web's name datalist).
    void OpenPracticeLoopNames(el::rect anchor);
    void OpenPracticeMix();
    void OpenPracticeEq();
    [[nodiscard]] bool PracticeTabAvailable() const;
    [[nodiscard]] nanoq::WebView* EnsurePracticeTabWebView();
    void SyncPracticeTabWebView(bool covered, float scale, float dpi);
    void PushPracticeTabScore();
    /// The names of the open score's parts; none until its page has read it.
    [[nodiscard]] const std::vector<std::string>& PracticeTabParts() const;
    void OpenPracticeTabTrackMenu(el::rect anchor);
    void OpenPracticeTabStavesMenu(el::rect anchor);
    /// Save in the project bar: under the typed name, asking first over a project of that name.
    void SavePracticeProject();
    void DeletePracticeProject();
    /// A loop's row opened for its name and times; `focus` puts the keys in its name.
    void EditPracticeLoop(const std::string& loopId, bool focus);
    /// The open row's name and times kept (or dropped), and the row closed.
    void CommitPracticeLoopEdit(bool keep);
    void AddPracticeLinkInline();
    /// An audio file dropped on the Practice Tool loads as its track.
    bool DropPracticeTrack(const std::vector<std::string>& paths);
    /// A file dragged over the window (`leaving`: gone, or dropped): lights the Practice Tool's
    /// waveform while it is a track it would take.
    void TrackPracticeDrop(const std::vector<std::string>& paths, bool leaving);
    [[nodiscard]] Ptr BuildBackingTracks(float width, PageBar* bar);
    /// Before the first search: ready-made ones to press.
    [[nodiscard]] Ptr BuildJamStart(float width);
    // ScaleGuidePage.cpp: the Scales section, the Scale Guide drawn from the engine's view model
    // with the web UI's own settings (uiclient/ScaleGuide.h), and its LISTEN.
    [[nodiscard]] Ptr BuildScaleGuide(float width, PageBar* bar);
    [[nodiscard]] std::string ScaleGuideSignature() const;
    const nlohmann::json& ScaleGuideView();
    void ChangeScaleGuide(const std::function<void(guitarfx::uiclient::scaleguide::Settings&)>& edit);
    /// A choice that changes nothing about what is sounding: saved, and the page drawn again.
    void KeepScaleGuide(const std::function<void(guitarfx::uiclient::scaleguide::Settings&)>& edit);
    void SetScaleGuideVolume(int percent);
    /// Opens the progression chosen in the editor; a built-in as a copy of it.
    void EditScaleGuideProgression();
    // JamPhone.cpp: what the Jam sections open from their bars in a phone-sized window.
    /// The bar with its menu of the sections, the Scale Guide's three guides among them.
    [[nodiscard]] PageBar JamBar();
    void OpenScaleGuideNeckPanel(el::rect anchor);
    void OpenRiffFiltersPanel(el::rect anchor);
    void OpenPracticeProjectPanel(el::rect anchor);
    [[nodiscard]] TagFilter RiffTagFilter();
    void ToggleRiffUsePreset();
    /// What the project picked holds, or what there is to do about one.
    [[nodiscard]] std::string PracticeProjectHint() const;
    /// Steps a progression, the next chord led from the shape showing (or `fromFrets`).
    void ScaleGuideStep(int index, std::vector<int> fromFrets = {});
    /// Left or Right on the page: a progression showing steps back or on (the web's arrow keys).
    bool ScaleGuideArrow(bool forward);
    /// The progression being written (the web's draft): shown in place of the chosen one until it
    /// is saved or dropped. An empty id is a new one.
    std::optional<guitarfx::uiclient::scaleguide::UserProgression> mScaleGuideDraft;
    std::shared_ptr<el::basic_input_box> mScaleGuideDraftName;
    Ptr mScaleGuideDraftNameField;
    int mScaleGuideDraftDegree = 0;
    std::string mScaleGuideDraftQuality = "maj";
    [[nodiscard]] Ptr BuildScaleGuideEditor();
    void StartScaleGuideDraft(guitarfx::uiclient::scaleguide::UserProgression draft);
    std::vector<std::weak_ptr<TonePill>> mScaleGuidePills; // the formula, lit by LISTEN
    /// How LISTEN's readout reads: "idle", "in", "out" or "clean" (the web's sg-live states).
    /// Every tick: LISTEN on while the guide shows (it has no switch), and the readings it brings.
    void SyncScaleGuideListen();
    // What LISTEN heard whatever the guide shows (the engine's `heard`): the summary's Heard column,
    // rebuilt only when what it holds appears or goes, else its texts updated in place.
    void SyncScaleGuideHeard(const guitarfx::uiclient::scaleguide::Heard& reading, bool chordMode);
    [[nodiscard]] Ptr ScaleGuideHeardColumn(bool chordMode);
    /// Every tick: Play followed on the neck and in the tab, a progression's chords shown as they come.
    void SyncScaleGuidePlayback();
    [[nodiscard]] std::vector<int> ScaleGuideHeard() const;
    [[nodiscard]] bool ScaleGuidePlaying() const;
    nlohmann::json mScaleGuideView;
    std::string mScaleGuideViewKey;
    int mScaleGuideStep = 0;
    int mScaleGuideAnchor = 0;            // in Arpeggios: the progression chord whose run the position chooses
    std::vector<int> mScaleGuidePrevious; // the shape to lead the next chord from, sent once
    std::weak_ptr<ScaleNeck> mScaleNeck;
    std::weak_ptr<RunTabView> mScaleRunTab;
    std::weak_ptr<ProgressionTabView> mScaleProgressionTab;
    guitarfx::uiclient::scaleguide::PlaybackMoment mScaleGuideMoment; // what Play lights now
    std::weak_ptr<Text> mScaleGuideLive;
    std::string mScaleGuideReadout;
    ScaleGuideReadoutState mScaleGuideReadoutState = ScaleGuideReadoutState::Right;
    bool mScaleGuideListening = false, mScaleGuideChroma = false;
    std::uint64_t mScaleGuideReadings = 0;
    guitarfx::uiclient::scaleguide::NoteFollower mScaleGuideFollower;
    guitarfx::uiclient::scaleguide::StrumGate mScaleGuideStrums;
    guitarfx::uiclient::scaleguide::ChordEar mScaleGuideEar; // how closely a strum must match: set by the playing
    std::weak_ptr<ChordWheelView> mScaleGuideWheel;
    double mScaleGuideLandedUntil = 0.0; // the wheel's ring shows a chord landing until then
    int mScaleGuideRound = 1, mScaleGuideClean = 0;
    guitarfx::uiclient::scaleguide::Heard mScaleGuideHeard; // as the Heard column shows it
    std::weak_ptr<Text> mScaleGuideHeardChord, mScaleGuideHeardTrail, mScaleGuideHeardKey;
    // The YouTube player is a web page: it shows in a web view of its own (nanoq/src/WebView.h)
    // placed over an empty slot in the layout, or, where there is none, in the browser. It keeps
    // playing on other pages, with a bar over them to stop it.
    /// `besideWidth` > 0: the title and buttons go beside the video, not over it.
    [[nodiscard]] Ptr BuildJamPlayer(float width, float besideWidth = 0.0f);
    [[nodiscard]] nanoq::WebView* JamWebView();
    void CloseJamPlayer();
    void SyncJamWebViews();
    void SyncJamPlayerBar();
    std::optional<guitarfx::uiclient::jam::Video> mJamVideo; // what the player holds
    std::unique_ptr<nanoq::WebView> mJamPlayerView;
    bool mJamWebViewUnavailable = false;
    bool mJamPlayerAudible = false; // the player was making sound at the last tick
    std::weak_ptr<WebViewSlot> mJamPlayerSlot;
    Ptr mJamPlayerBar; // shown in mJamBarSlot
    std::string mJamPlayerBarShown;
    void RunJamSearch();
    void ToggleJamFavorite(const guitarfx::uiclient::jam::Video& video);
    void PlayJamVideo(const guitarfx::uiclient::jam::Video& video);
    JamSection mJamSection = JamSection::BackingTracks;
    std::string mJamQuery;
    std::vector<guitarfx::uiclient::jam::Video> mJamResults;
    bool mJamLoading = false;
    int mJamGeneration = 0; // answers to an older search are dropped
    std::string mJamError;
    std::shared_ptr<el::basic_input_box> mJamSearchBox;
    Ptr mJamSearchElement;
    std::weak_ptr<el::port_base> mJamScroll; // where the open section is scrolled to
    std::weak_ptr<el::port_base> mEffectPageScroll;
    std::string mEffectPageScrollNodeId;
    std::weak_ptr<el::port_base> mPluginHostScroll;
    std::string mPluginHostScrollNodeId;
    std::string mPluginHostOpenEditorAfterLoadNode;
    bool mPluginHostFavouritesOnly = false;
    std::unique_ptr<guitarfx::uiclient::PracticeTool> mPractice;
    bool mPracticeDragOver = false; // a track held over the Practice Tool (TrackPracticeDrop)
    // The Practice Tool's fields, kept over the section's rebuilds as the web's inputs are.
    std::shared_ptr<el::basic_input_box> mPracticeNameBox, mPracticeLoopName, mPracticeLoopStart, mPracticeLoopEnd,
        mPracticeLinkTitle, mPracticeLinkUrl;
    Ptr mPracticeNameField, mPracticeLoopNameField, mPracticeLoopStartField, mPracticeLoopEndField,
        mPracticeLinkTitleField, mPracticeLinkUrlField;
    enum class PracticeSubTab
    {
        Loops,
        Tab,
        Stems,
        Links,
    };
    PracticeSubTab mPracticeSubTab = PracticeSubTab::Loops;
    std::unique_ptr<nanoq::WebView> mPracticeTabView;
    std::weak_ptr<PracticeTabSlot> mPracticeTabSlot;
    bool mPracticeTabPageReady = false;
    int mPracticeTabLoadedGen = 0;
    std::vector<std::string> mPracticeTabTracks; // the parts the page found, read by PracticeTabParts
    int mPracticeTabTracksGen = 0;               // in this score (its generation)
    int mPracticeTabShownTrack = 0;              // the part the page has; PracticeTool::TabTrack is the one chosen
    std::string mPracticeTabStaves = "tab";
    long mPracticeTabLastPosMs = -1;
    bool mPracticeTabLastPlaying = false;
    int mPracticeTabSyncRevision = 0;   // of the sync points the page has
    std::string mPracticeNameFor = "-"; // the project the name box shows
    bool mPracticeIncludePreset = false;
    std::string mPracticeEditingLoop;
    bool mPracticeFocusLoopName = false; // the edited loop's name takes the focus once built
    std::string mJamSignature;
    double mPracticeDeletedAt = 0.0; // when the loop shown in the undo banner was deleted
    std::string mPracticeDeletedId;  // id of the deleted loop so a second delete resets the 10 s timer

    // ResourceBrowser.cpp: the model and IR chooser, as the web UI's resource browser
    void OpenResourceBrowser(const std::string& nodeId, const std::string& resourceType, int resourceIndex,
                             std::function<void(const std::string& resourceId)> onPick = {},
                             const std::string& title = {}, const std::string& category = {});
    /// A model or IR slot's previous and next (ResourceBrowser.cpp): through the list it was last
    /// picked from, the library as its browser filters it, the folder, or the Tone3000 results
    /// (importing as it goes, and stopping at their ends), as the web UI's resource arrows.
    void StepSlotResource(const std::string& nodeId, const std::string& resourceType, int resourceIndex, int delta);
    [[nodiscard]] bool CanStepSlotResource(const std::string& nodeId, const std::string& resourceType,
                                           int resourceIndex, int delta);
    /// What each slot's browser keeps between opens, by slot (the web UI's persistedStateBySlot).
    std::map<std::string, std::shared_ptr<ResourceBrowserMemory>> mResourceBrowserMemory;
    /// Cached Tone 3000 search/favourites pages for the Resource Browser (1-hour TTL).
    guitarfx::uiclient::Tone3000ResultsCache mResourceBrowserT3Cache;
    int mResourceBrowserT3FavInvalidation = 0;
    std::set<std::string> mResourceBrowserLookedUpHashes;

    /// What a details panel is given besides what it shows (ShellDetailsHooks, above the class).
    using DetailsHooks = ShellDetailsHooks;

    /// A library row's details under it: the curated facts first (its tone's picture, name, kind,
    /// path, size, what uses it, tags, then the capture's own), one Tone3000 action ("Open on
    /// Tone3000" when matched, else "Identify on Tone3000"), and everything else as stored under a
    /// closed "All metadata".
    [[nodiscard]] Ptr LibraryDetailsPanel(const std::string& resourceType, const std::string& resourceId, float width,
                                          DetailsHooks hooks = {});
    struct DetailsSubject; // ResourceMenus.cpp
    /// The panel both kinds of row share: `column` holds what stands first (the tone and its action).
    [[nodiscard]] Ptr BuildDetailsPanel(const DetailsSubject& subject, float width, const DetailsHooks& hooks,
                                        std::vector<Ptr> column);
    /// The Details tab inside an expanded Library pack group: pack-level Tone3000 card, link to
    /// Tone 3000, description, and shared metadata/tags.
    [[nodiscard]] Ptr LibraryPackDetailsPanel(const std::string& resourceType,
                                              const std::vector<std::string>& memberIds, float width,
                                              std::function<void()> onOpenTone = {});
    [[nodiscard]] Ptr LibraryPackDetailsPanel(const std::vector<std::pair<std::string, std::string>>& members,
                                              float width, std::function<void()> onOpenTone = {}, float indent = 16.0f);
    /// A library entry's name, category and tags (the web UI's row edit dialog).
    void EditLibraryResource(const std::string& resourceType, const std::string& resourceId, el::rect anchor);
    /// The Edit resource popover over `anchor`: name, category (an IR's offering cab and reverb) and
    /// tags, as given; Save hands back what was typed, trimmed, the tags split on commas.
    /// `suggestedTags` are offered under the tags as "+ tag" chips (LibraryManager's SuggestTags).
    void OpenResourceEditor(
        el::rect anchor, const std::string& resourceType, const std::string& name, const std::string& category,
        const std::vector<std::string>& tags,
        std::function<void(std::string name, std::string category, std::vector<std::string> tags)> onSave,
        std::vector<std::string> suggestedTags = {});
    /// Tags a file in a folder could carry, from its name, the folder it is in and its tags.
    [[nodiscard]] std::vector<std::string> SuggestFolderFileTags(const std::string& name, const std::string& path,
                                                                 const std::vector<std::string>& tags) const;
    /// A folder file's details under its row, laid out as a library entry's: the tone it matched
    /// (`tone`, may be null), its path, size, other copies, tags and the capture's facts.
    [[nodiscard]] Ptr FolderFileDetailsPanel(const guitarfx::uiclient::ResourceFolderListing::File& file,
                                             const nlohmann::json* tone, float width, DetailsHooks hooks = {});
    /// The Tone3000 card (tone3000Card.ts) for a tone's metadata, added to a details column, with
    /// its one action, "Open on Tone3000": `onOpen` when given, else the tone's page on the web.
    void AppendToneCard(std::vector<Ptr>& column, const nlohmann::json& metadata, float inner, bool packLevel = false,
                        std::function<void()> onOpen = {});

    /// Shared Manage Tags dialog (used by Tones > Models & IRs, the slot dialog and the effect picker).
    struct TagManagerAdapter
    {
        std::string title = Tr("common.manageTags2");
        std::string subtitle;
        std::function<std::vector<std::pair<std::string, int>>()> getTagCounts;
        std::function<bool(const std::string&)> isFilterActive;
        std::function<bool(const std::string&)> isBuiltInTag;
        std::function<void(const std::string&)> onToggleFilter;
        std::function<void()> onClearFilters;
        std::function<void(const std::string& oldTag, const std::string& newTag)> onRenameTag;
        std::function<void(const std::string& tag)> onDeleteTag;
    };

    void OpenTagManagerDialog(TagManagerAdapter adapter, std::string initialQuery = {});

    // SettingsPage.cpp
    enum class SettingsSection
    {
        General,
        Audio,
        Dsp,
        Ui,
        Help
    };
    std::optional<SettingsSection> mSettingsSection; // the section Settings shows; none until it opens
    int mDspSettingsTab = 0;                         // Performance: Processing, Diagnostics
    int mUiSettingsTab = 0;                          // UI: Interface, Features
    std::weak_ptr<ScrollAnchor> mSettingsScroll;     // kept across a rebuild (a device chosen or plugged in)
    std::string mSettingsScrollKey;                  // in this section and tab; another starts at the top
    Ptr BuildSettingsPage();
    /// A row of tabs inside a section; `tab` is the one shown, and a click shows another.
    [[nodiscard]] Ptr BuildSettingsTabs(std::initializer_list<const char*> labels, int& tab);

    // LibrarySection.cpp: Settings > Library's Advanced tabs (composites, blends, layouts), as the web UI's.
    struct CollectionsUi
    {
        std::string query;
        std::shared_ptr<el::basic_input_box> searchBox;
        Ptr searchElement;
        SlotPtr results;
        LibraryCollection shown = LibraryCollection::Composites;
    };

    CollectionsUi mCollections;
    /// Of the settings Models & IRs draws (saved filters, stars, saved folders, pack grouping).
    std::size_t mSavedFiltersStamp = 0;
    int mCompositeEditorTab = 0; // 0 = Signal Chain, 1 = Properties & Exposed
    void StartNewComposite();
    void OpenCompositeForEdit(const std::string& id);
    void CloneComposite(const std::string& id);
    void SaveCurrentPresetAsComposite();
    void SaveActiveCompositePreset(bool saveAsNew);
    void OpenCompositeEditorSettings();
    void OpenCompositeLayoutDesigner();
    [[nodiscard]] Ptr BuildMainEffectView();
    [[nodiscard]] Ptr BuildCompositeEditorView(float textWidth);
    /// The collections whose features are on, with their names.
    [[nodiscard]] std::vector<std::pair<LibraryCollection, std::string>> Collections() const;
    /// One of them, with its search; `lead` goes before the search (the compact source button).
    [[nodiscard]] Ptr BuildCollection(LibraryCollection collection, Ptr lead);
    [[nodiscard]] Ptr BuildCollectionResults();
    /// Its list again, where it shows: the search box keeps its focus.
    void RefillCollection();

    // DspPerformance.cpp: Settings → DSP Performance's live figures (the web UI's views.ts and
    // dspNodeTable.ts): the load over the tabs, and the Diagnostics tab's levels, load history and
    // per-node table.
    struct DspSnapshot
    {
        std::string load, peakLoad, latency;
        guitarfx::uiclient::DspLevelSummary input, output;
        std::string designedPeak, rawPeak; // the active preset's designed peak input, and the raw input's held peak
        std::vector<guitarfx::uiclient::DspDiagnosticsGroup> table;
    };

    [[nodiscard]] Ptr BuildDspFigures();
    [[nodiscard]] Ptr BuildDspDiagnostics(float width);
    /// Each tick: folds in the feeds, and refreshes what the page shows a few times a second.
    void SyncDspDiagnostics(bool refresh = false);
    guitarfx::uiclient::DspDiagnostics mDspDiagnostics;
    guitarfx::uiclient::PeakHold mDspRawPeak; // the raw input over ten seconds, beside the designed peak
    DspSnapshot mDspSnapshot;
    std::weak_ptr<el::element> mDspFiguresShown; // on screen: the snapshot is kept fresh
    std::string mDspTableShape;                  // the groups and rows the table was built with

    // Dialogs.cpp
    void ApplyElementsTheme();
    /// A dialog in the shared frame (ui/dialogs/DialogChrome.h), shown as the overlay. The height is
    /// clamped to the window, and the body scrolls when it is cut short.
    void ShowDialog(DialogParts parts);
    /// A panel as tall and wide as given, over the dimmed window.
    [[nodiscard]] Ptr PlaceCard(Ptr panel, float width, float height, std::function<float()> liveHeight = {});
    [[nodiscard]] Ptr BuildDialogCard(DialogParts parts);
    /// The same dialog as a page: one line for its title, its controls and the cross, then the body,
    /// and its buttons at the foot, or in the line where there is no height for them.
    [[nodiscard]] Ptr BuildDialogPage(DialogParts parts, std::weak_ptr<el::port_base>& scroll);
    /// The page's one line. `controls` are at its right, before the cross.
    [[nodiscard]] Ptr BuildDialogPageBar(const std::string& title, std::vector<Ptr> controls);
    /// What a screen reader is told the overlay is: a dialog, its title and message.
    void NameOverlay(const std::string& title, const std::string& description);
    /// `content` as a page of the area's size, in the pages' background.
    [[nodiscard]] Ptr PlacePage(Ptr content);

    // OverlayStack.cpp: the overlay on top, and those under it.

    /// How an overlay stands to the one under it.
    struct OverlayKind
    {
        std::string page;           // the name of a dialog that is a page in the small layouts
        bool asks = false;          // a confirm or prompt
        bool belongs = false;       // asked by the one under it, which goes with it
        std::function<Ptr()> dress; // what a page's layer shows, made again for another layout or size
        SlotPtr slot;               // where that is
        Ptr content;                // what is in it
    };

    struct UnderOverlay
    {
        Ptr layer;
        std::function<void()> cancel;
        std::function<void()> onClosed;
        std::vector<guitarfx::uiclient::Subscription> subs;
        OverlayKind kind;
    };

    OverlayKind mOverlayKind;
    std::vector<UnderOverlay> mUnderOverlays;
    /// The last press or key was in the frame (its bars) rather than in a page over it: what it asks
    /// or opens comes over the page and leaves it open.
    bool mFromFrame = false;

    /// The overlay on top is a page.
    [[nodiscard]] bool PageOnTop() const
    {
        return !mWide && mOverlay != nullptr && !mOverlayKind.page.empty();
    }

    /// The page view is covered: by a dialog shown as a page, or by the layout designer.
    [[nodiscard]] bool PageCovered() const;
    /// Puts `layer` over what is open: over a page, which stays; in place of anything else.
    void AddOverlay(Ptr layer, OverlayKind kind = {});
    /// A dialog whose content `dress` makes, for the layout in force, each time that changes.
    void ShowPageOverlay(const std::string& page, std::function<Ptr()> dress);
    /// The same in the dialogs' frame; its body, sizes and all, made anew each time.
    void ShowPageDialog(const std::string& page, std::function<DialogParts()> make);
    /// Closes what is open down to a page, before something that is to replace it.
    void MakeRoom();
    /// Makes the open page's content again, its layer as it was.
    void RedressOverlay();
    /// The same for every page, after a change of layout or size; anything else on top closes.
    void FitOverlaysToLayout();
    void RedressOverlay(OverlayKind& kind);
    void SuspendOverlay();
    /// The top overlay alone, and the one under it is on top again. False when what it told of closing
    /// put another in its place.
    bool PopOverlay();
    /// Which layers show and take the keys, after the stack changed.
    void SettleOverlays();
    /// Closes the overlay with this layer, wherever it is.
    void CloseOverlayLayer(const std::weak_ptr<el::element>& layer);
    /// Whether the page of this name is open; if so it is brought to the top.
    bool RaisePage(const std::string& page);
    /// Closes the dialogs shown as pages and the layout designer, each as its cross does, then runs
    /// `go`: once a question about unsaved changes has its answer, and not if that was to stay.
    void LeavePagesThen(std::function<void()> go);
    /// The navigation's gear and tuner: there, or back from there, unless a page is over it.
    void SettingsFromNav();
    void TunerFromNav();
    void ContinueLeaving();

    struct Leaving
    {
        std::function<void()> go;
        std::weak_ptr<el::element> asked; // the page asked to close last
    };

    std::optional<Leaving> mLeaving;
    /// A footer button for ShowDialog: Primary for the action that confirms, Plain for Cancel.
    [[nodiscard]] std::shared_ptr<Button> DialogButton(const std::string& label, std::function<void()> onClick,
                                                       bool primary);
    /// Keeps `button` pressable only while `box` holds a name: more than spaces.
    void NeedsName(const std::shared_ptr<el::basic_input_box>& box, const std::shared_ptr<Button>& button);
    /// Closes the overlay, and the dialog it was opened over, if any.
    void CloseOverlay();
    /// The cross, Esc or a tap outside: the dialog's own close (a Cancel that undoes a preview), else
    /// DismissOverlay.
    void CancelOverlay();
    /// Cancel: a confirm or prompt opened over a dialog goes back to that dialog; anything else
    /// closes.
    void DismissOverlay();

    // FilePicker.cpp
    /// The file dialog drawn in the view, for a host with none of its own (Linux, where a kiosk
    /// has no desktop): the whole window, over any dialog that asked for it, and made for touch.
    struct FilePickerState;
    void OpenFilePicker(FileDialogRequest request);
    void CloseFilePicker(const guitarfx::BrowseFileResult& result);
    /// Takes a request from the host; keeps an open picker's list of disks up to date.
    void TickFilePicker();
    void FilePickerGoTo(std::filesystem::path folder);
    void FilePickerConfirm();
    void FillFilePickerPlaces();

    /// Takes a layer (dialog, dropdown, toast, bar) out of the view once the current event is done,
    /// keeping the keyboard focus on the layer that has it.
    void RemoveLayer(Ptr layer);
    void OpenMenu(const std::string& title, std::vector<MenuItem> items);

    void OpenPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                    std::function<void(const std::string&)> onSubmit);
    void OpenPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                    PromptOptions options, std::function<void(const std::string&)> onSubmit);
    /// A notice with only OK, as the web UI's showAlert; `onClose` runs however it is closed.
    void OpenAlert(const std::string& title, const std::string& message, std::function<void()> onClose = {});
    // RiffDialogs.cpp / RiffEditDialog.cpp
    /// The riff capture dialog; `arm` starts counting in at once (the footer's Rec), and
    /// `imported` opens it as Import riff, on the take made of a file.
    void OpenRiffCapture(bool arm, bool imported = false);
    /// The fields every riff dialog shares (RiffForm.cpp); `withSong` adds Used and its song.
    [[nodiscard]] std::shared_ptr<RiffForm> BuildRiffForm(std::shared_ptr<riff_edit_detail::RiffEditDraft> draft,
                                                          bool withSong);
    /// A preset chosen from a searched list, over the dialog open; `none` is a first row for no
    /// preset, left out where it is empty.
    void OpenPresetPicker(const std::string& title, const std::string& none, const std::string& current,
                          std::function<void(const std::string& id, const std::string& name)> onChoose);
    // Auto Record's flyout on the footer's Rec button (RecordMenu.cpp).
    /// Rec: the flyout, or recording at once where there is no Auto Record.
    void PressFooterRecord(el::rect anchor);
    void OpenRecordMenu(el::rect anchor);
    [[nodiscard]] std::string FooterRecordTooltip() const;
    void SyncAutoRecord();
    void OpenKeptAutoRecord();
    std::weak_ptr<IconButton> mRecordButton;
    bool mAutoRecordOn = false;
    int mAutoRecordSerial = 0;     // the last kept take New Riff opened on
    std::string mAutoRecordTakeId; // and its id, which cropping it keeps
    /// Edits an existing library riff in place (metadata, timing, optional Advanced trim & export).
    void OpenRiffEdit(const std::string& riffId, const std::string& takeId = {});
    /// Shows the Jam page's Riff Library section (the riff library is inline there, as the web's).
    void OpenRiffLibrary();
    /// The Riff Library's saved riffs, a row each, and what it is built from.
    [[nodiscard]] Ptr BuildRiffRows();
    [[nodiscard]] std::string RiffSectionSignature() const;
    [[nodiscard]] bool RiffLooperOn() const;
    /// An audio file picked (the host's browser) and made the pending take, then Import riff
    /// opened to trim and save it.
    void ImportRiffAudio();
    void ExpectRiffImport();
    /// The same for an audio file dropped on the Riff Library.
    bool DropRiffAudio(const std::vector<std::string>& paths);

    // LooperStrip.cpp
    [[nodiscard]] bool LooperShown() const; // the feature is on and the app is the standalone one
    void ToggleLooper();
    /// What the looper is doing, for the buttons that open its strip: a pedal works it with the strip
    /// shut. The icon's colour (none with no loop, or one stopped), the button's name and its tooltip.
    [[nodiscard]] std::optional<el::color> LooperStateInk() const;
    [[nodiscard]] std::string LooperButtonName() const;
    [[nodiscard]] std::string LooperButtonTip() const;
    [[nodiscard]] std::string LooperShape() const;
    Ptr BuildLooperStrip();
    /// The footers' Rec and Loop buttons, or null where they are not offered. The compact frame has
    /// Loop on the rail instead.
    [[nodiscard]] std::shared_ptr<IconButton> BuildRecordButton(float size);
    [[nodiscard]] std::shared_ptr<IconButton> BuildLoopButton(float size);
    void SyncLooper();
    void SyncLooperLive();
    void RepaintLooperLive();
    void TickLooper();
    /// The Layers panel under the strip's row, as the web's inline .looper-layers.
    void ToggleLooperLayers();
    [[nodiscard]] Ptr BuildLooperLayers();
    [[nodiscard]] Ptr BuildLooperDrums();
    /// Loops and Options drop down from their buttons, as the web's <details> menus: the strip
    /// stays live under them, and a second press closes them.
    void OpenLooperLoops();
    void OpenLooperExport();
    /// The export buttons, for the strip's Export menu, or its Options where it has no room for that.
    std::vector<std::shared_ptr<Button>> LooperExportButtons();
    void OpenLooperOptions();
    /// Whether the drop-down open is the strip's `menu` (1 Loops, 2 Options, 3 Export): if so it is closed.
    bool CloseLooperMenu(int menu);
    void ShowLooperMenu(int menu, Ptr body, el::rect anchor, float width, float height);
    /// The strip's Clear and Save, shared with the Options dialog: Clear asks first when the
    /// loop is unsaved; Save asks for the loop's name.
    void ClearLooperWithConfirm();
    void SaveLooperWithPrompt();

    /// Over an open dialog it stacks, and its confirm closes that dialog too (what it confirmed
    /// may reopen it); an `aside` one (the engine's, not the dialog's own question) leaves it open.
    void OpenConfirm(const std::string& title, const std::string& detail, const std::string& confirmLabel,
                     std::function<void()> onYes, const std::string& cancelLabel = Tr("common.cancel"),
                     std::function<void()> onNo = {}, bool aside = false);
    /// The same question before something is gone for good, its button in the error colour.
    void OpenDelete(const std::string& title, const std::string& question, std::function<void()> onYes,
                    const std::string& confirmLabel = Tr("common.delete"), bool aside = false);
    void ShowQuestion(const std::string& title, const std::string& detail, std::shared_ptr<Button> confirm,
                      std::function<void()> onYes, const std::string& cancelLabel, std::function<void()> onNo,
                      bool aside);
    /// Adds the chosen effect after `afterNodeId`, or, with `replaceNodeId`, puts it in that
    /// node's place.
    /// From a cable's + (`plus`), the small Add Effect flyout there, as the web UI's
    /// addEffectDropdown.ts; otherwise the whole FX Library.
    void OpenEffectPicker(const std::string& afterNodeId, const std::string& replaceNodeId = {},
                          std::optional<el::rect> plus = std::nullopt);
    /// Adds the chosen effect on this edge of the graph.
    void OpenEffectPickerOnEdge(const guitarfx::GraphEdge& edge, std::optional<el::rect> plus = std::nullopt);
    void ExpectAddedNode();

    /// The one button a message can carry, such as the Undo of what it reports.
    struct ToastAction
    {
        std::string label;
        std::function<void()> run;
    };

    void ShowToast(const std::string& title, const std::string& detail, bool isError, ToastAction action = {});
    /// What the FX Library lists: the catalog's effects, then the blends and saved Custom Effects.
    [[nodiscard]] std::vector<guitarfx::uiclient::FxLibraryItem> OfferedEffects() const;

    // Instruments.cpp
    void OpenDemoClips();
    /// The demo's actions under the footer's more button: the render's rate and Render WAV.
    void OpenDemoActions(el::rect anchor);
    [[nodiscard]] const guitarfx::uiclient::DemoClip* SelectedDemoClip() const;
    [[nodiscard]] std::vector<const std::vector<guitarfx::uiclient::DemoClip>*> DemoClipLists() const;
    struct TunerParts;
    TunerParts MakeTuner(bool compactFace);
    /// The tuner as the small layouts have it, a page; the full layout's is a dialog.
    Ptr BuildTunerPage();
    void OpenTuner(bool sendStart = true);
    void ToggleTuner();
    void CloseTuner();
    void StopTuner(); // it has closed: tells the engine
    void OpenMetronome();
    void OpenControls();
    /// Shows or clears the temporary popover offering to switch to the other mono input channel
    /// when sustained signal is detected there (Controls.cpp).
    void SyncOtherInputHint();
    void ShowOtherInputHint(int activeChannel, int selectedChannel);
    void DismissOtherInputHint(bool suppressPair);
    void OpenGlobalEq(); // EqDialog.cpp
    /// Removes a node from the chain, or collapses the split it opens or closes (Keys.cpp): the
    /// Delete key and a card's cross.
    bool RemoveChainNode(const std::string& nodeId);
    /// The toolbar's Edit: the save dialog over the preset playing (Dialogs.cpp).
    void EditActivePreset();
    /// Imports a preset archive: `path`, or one the user picks when it is empty (Menus.cpp).
    void ImportPresetArchive(const std::string& path);
    /// A preset archive dropped on the window: imported, or opened as a session-only library
    /// (Menus.cpp).
    void OfferPresetArchiveDrop(const std::string& path);

    // Menus.cpp
    void OpenPresetMenu(el::rect anchor);
    /// A node's menu: its card's right click, or the editor header's "..." (`fromEditor`: no Show
    /// controls, as they are showing).
    void OpenNodeMenu(const std::string& nodeId, bool fromEditor = false);
    void RenameNodeWithPrompt(const std::string& nodeId);
    void SaveActivePreset(bool asNew);
    /// The save dialog: name, category, description, folder and tags (Dialogs.cpp).
    void OpenPresetDetails(bool asNew);
    [[nodiscard]] std::string MoveTarget(const std::string& nodeId, int direction) const;
    [[nodiscard]] std::string LastNodeBeforeOutput() const;

    UiSession& mSession;
    guitarfx::uiclient::ClientState& mState;
    Theme& mTheme;
    Icons mIcons;
    Images mImages;
    /// What every region moves in place, synced each tick; a binding goes with its widget.
    Bindings mLive{mSession};

    Ptr mRoot;
    std::shared_ptr<KeyRouter> mKeys;
    std::shared_ptr<OnScreenKeyboard> mKeyboard; // null unless the device needs one
    /// What a screen reader sees (AccessBridge.h): made at the first tick, once the view has its
    /// window.
    std::unique_ptr<AccessBridge> mAccess;
    bool mAccessTried = false;

    /// What a screen reader was last told of the rig (AnnounceRigChanges): changes from a
    /// footswitch, MIDI, the keys or another UI are said, as the web's live region says them.
    struct SaidRig
    {
        bool known = false;
        std::string presetId, sceneId;
        std::vector<std::pair<std::string, bool>> nodes; // id, enabled
    } mSaidRig;

    void AnnounceRigChanges();
    /// The last click picked a chain card: Space bypasses it and Delete removes it, as when
    /// a card has focus in the web UI. Any other click clears it.
    bool mChainFocused = false;
    SlotPtr mFrameSlot, mEffectSlot;
    SlotPtr mBgSlot, mRailSlot, mTopSlot, mDeviceNoticeSlot, mSceneSlot, mChainSlot, mPageSlot, mDropStripSlot,
        mTransportSlot;
    /// The bars over the bottom of the page (the tone preview's, the Jam player's). They sit
    /// inside the page's KeyRouter, so Tab reaches their buttons after the page's and a screen
    /// reader finds them with the page.
    SlotPtr mPreviewBarSlot, mJamBarSlot;
    /// Shows `bar` in `slot`, or nothing for null. Posted, as RemoveLayer is: the bar going may
    /// be the one whose button was pressed.
    void ShowBar(const SlotPtr& slot, Ptr bar);

    Page mPage = Page::Chain;
    Page mPageBeforeSettings = Page::Chain;
    Page mPageBeforeTuner = Page::Chain;
    bool mWide = false;               // the full layout is in force
    bool mSplit = false;              // compact, with the chain over the editor (WantsSplit)
    bool mStack = false;              // compact, its bars stacked with no rail (WantsStack)
    bool mTouch = false;              // touch sizes are in force (TouchSizes, metrics::Touch)
    bool mControlsOpen = false;       // the compact layout's Controls strip is out
    el::extent mLastSize{0.0f, 0.0f}; // the regions sized to the window are rebuilt when it changes
    bool mPlayStageShown = false;     // the full layout's page slot holds the chain and editor
    float mChainAreaHeight = 0.0f;    // the play stage's chain, as tall as its lines
    std::weak_ptr<el::port_base> mChainHScroll, mChainVScroll;
    bool mDemoRepeat = false;      // the demo clip repeats, for this session as in the web UI
    float mChainAreaLimit = 0.0f;  // how tall it may grow, once the bar under it is dragged
    float mChainDragStart = -1.0f; // the chain's room when that drag began
    // Riff capture's settings, kept while the app runs (RiffDialogs.cpp).
    double mRiffTempo = 0.0; // 0 until the dialog first opens, then the metronome's tempo
    int mRiffCountIn = 1;
    bool mRiffClick = false;
    // The looper strip over the footer (LooperStrip.cpp).
    SlotPtr mLooperSlot;
    bool mLooperOpen = false;
    bool mLooperButtonShown = false;
    std::string mLooperButtonState; // the state its button was last drawn with
    std::string mLooperShape;
    std::shared_ptr<class Waveform> mLooperWave;
    std::shared_ptr<Button> mLooperMain;
    std::shared_ptr<Text> mLooperStatus, mLooperTime, mLooperBar, mLooperDirtyDot;
    std::shared_ptr<class LooperDisplayFace> mLooperFace; // the progress bar and the count-in
    bool mLooperLayersOpen = false;
    std::vector<guitarfx::uiclient::Subscription> mLooperLayerSubs; // the Layers panel's feed
    el::rect mLooperStripRect, mLooperLoopsRect, mLooperExportRect, mLooperOptionsRect;
    int mLooperMenu = 0; // the drop-down open from the strip: 1 Loops, 2 Options, 3 Export
    std::weak_ptr<el::element> mLooperMenuLayer;
    // The loop's name, typed in the strip and kept while it is rebuilt (the web's
    // data-looper-title); Save names the loop with it.
    std::shared_ptr<el::basic_input_box> mLooperTitleBox;
    Ptr mLooperTitleField;
    std::string mLooperTitleShown;
    float mLooperBuiltHeight = 0.0f; // the strip's height as last built
    bool mLibraryExportAll = false;  // Settings > Library: the whole library, not only what presets use
    int mChainIcons = -1;            // the chain as icon tiles (1) or cards (0); -1 follows the setting
    bool mChainAutoIcons = false;    // compact split: the cards did not fit, so tiles (BuildChain)
    bool mChainAutoPass = false;     // BuildChain is building again as tiles
    bool mChainDragIcons = false;    // which it was when that drag began
    std::shared_ptr<guitarfx::uiclient::TapTempo> mTapTempo;
    bool mWrapChain = true;      // the web UI's signalPathWrapCompact, on unless turned off
    bool mSceneRenaming = false; // a scene chip's name field is open: the row is left as it is
    bool mBuiltControlsCollapsed = false, mBuiltChainCollapsed = false; // as the frame and stage were built

    // The Tones page: what it shows, and what the service last answered.
    TonesTab mTonesTab = TonesTab::Presets;
    std::string mTonesQuery, mTonesTag;
    int mTonesPage = 1;
    int mTonesPackStep = 0;  // Packs' Previous (-1) or Next (1), until that page arrives
    bool mTonesMore = false; // another page of presets to load, or of packs to step to
    bool mTonesLoading = false;
    bool mTonesLoaded = false; // the open tab has been asked for since it was opened
    int mTonesGeneration = 0;  // answers to an older request are dropped
    std::string mTonesError;
    std::vector<guitarfx::uiclient::tones::Tone> mToneItems, mTonePacks;
    std::vector<guitarfx::uiclient::tones::HomeRow> mToneHomeRows;          // /home's pack rows, a strip each
    std::vector<guitarfx::uiclient::tones::Tone> mToneMine, mToneMinePacks; // My Content
    bool mTonesList = false;     // List rather than Cards (the shared toneSharing.feedLayout setting)
    bool mTonesListRead = false; // read from the setting once
    std::string mTonesTyped;     // the search as typed, run once the keys stop (TickToneSearch)
    std::chrono::steady_clock::time_point mTonesSearchDue{};
    bool mTonesSearchPending = false;
    std::shared_ptr<el::basic_input_box> mTonesSearchBox;
    Ptr mTonesSearchElement;
    int mToneListener = 0;
    std::string mTonesSignature;
    // Where Community's list is scrolled: kept across a rebuild (a heart, Load More), reset for a
    // new list.
    std::weak_ptr<ScrollAnchor> mTonesScroll;
    TonesSection mTonesSection = TonesSection::Community;

    std::string mLocalScrollKey; // Your Presets: the list it is scrolled in; another starts at the top

    // Tone 3000: what the browser shows, and the hour's results (TonesTone3000.cpp).
    struct Tone3000Browse;
    std::shared_ptr<Tone3000Browse> mT3;
    RemoteImages mRemoteImages;
    std::unique_ptr<LayoutImages> mLayoutImages; // the custom layouts' pictures

    guitarfx::uiclient::ChainHistory mHistory;
    std::string mHistoryContext;      // presetId::sceneId the stacks describe; a change re-seeds them
    double mHistoryCommitAt = 0.0;    // when to compare the chain again, 0 for no pending edit
    double mHistorySettleUntil = 0.0; // the engine's echo of a restore is not a new edit until then
    std::string mSelectedNode;
    std::string mSelectionPresetId; // the preset mSelectedNode was chosen in; a new one re-picks it
    bool mShowAdvanced = false;
    std::string mShowAdvancedFor; // the node the tab was picked on: each other node opens on Main
    int mEqBand = 0;              // the parametric EQ's band last tapped, whose controls show with 6 or 8
    bool mEqBandTapped = false;   // whether one was, and so shows its Q handles
    std::string mEqBandFor;       // and the node it was tapped on
    bool mShowIrList = false;     // the IR Cabinet's list between its slots, for every cabinet
    unsigned mDirty = kAll;
    bool mShowingStarting = false;
    std::string mAppliedTheme;
    // The caption, text and frame colours last applied, and whether they went to the host's window.
    std::array<std::uint32_t, 4> mChromeSent{0xffffffffu, 0u, 0u, 0u}; // none yet
    std::string mChainSignature;
    guitarfx::uiclient::SignalFlow mSignalFlow; // what lights the cables, updated per tick
    std::shared_ptr<chain::HitMap> mHitMap;     // where the chain's cards and cables are, for drops
    std::shared_ptr<chain::HitMap> mDropStripHitMap;
    bool mResourceDropStripOpen = false;
    bool mDropStripAnimating = false;
    double mDropStripShownAt = 0.0;
    el::rect mFolderAnchor;                              // the details dialog's folder button, for its drop-down
    std::shared_ptr<std::function<void()>> mDetailsTags; // the details dialog's tag chips, refilled in place
    SlotPtr mChooserSlot;                                // the preset chooser's content, rebuilt as the library changes
    bool mChooserOpen = false;
    bool mChooserReveal = false; // it is opening: the playing preset's card and its folder's row are scrolled into view
    std::string mLoadingPresetId;                      // the card clicked, dimmed until it is the one playing
    std::string mPadsEditingId;                        // the setlist the pads' bank editor is open on
    std::optional<std::string> mPadsEditAfterCreate;   // Add bank: the new one's id, edited once made
    std::shared_ptr<el::basic_input_box> mPadsNameBox; // the bank editor's name, kept across rebuilds
    Ptr mPadsNameElement;
    guitarfx::uiclient::EffectPadDraft mPadsDraft; // the Effects mode's assignment panel: pad, type, node
    std::optional<bool> mPadsEffectsFeature;       // the feature as last seen, to notice it turned off

    std::string mEffectSignature;
    std::string mSceneSignature;
    std::string mTopSignature;

    Ptr mOverlay;
    Ptr mDropdown;    // a drop-down list: a layer of its own, so one opened from a dialog stacks over it
    Ptr mThemeFlyout; // the theme flyout: over the overlay (the Options sheet), under a drop-down
    el::rect mThemeFlyoutAnchor;
    bool mOptionsOpen = false; // the overlay is the compact footer's Options sheet
    el::rect mOptionsAnchor;
    bool mFooterTempo = true;          // the compact footer has the tempo, so Options leaves the metronome out
    bool mZoomKnown = false;           // mZoomStored holds the zoom stored, or the one first seen
    bool mScreenReaderChecked = false; // OfferStandardUiForScreenReader has looked, this session
    float mZoomStored = 1.0f;
    Ptr mToast;
    Ptr mOtherInputHint; // the popover near the input mode trigger, until it is answered
    std::weak_ptr<IconButton> mInputModeButton;
    std::weak_ptr<IconButton> mControlsButton;
    std::string mOtherInputHintLook; // the window size and theme it was placed for
    std::string mOtherInputHintActivePair;
    std::string mOtherInputHintDismissedPair;
    int mLastKnownInputModeKey = -1;
    Ptr mFilePickerLayer; // over everything: a dialog may be what asked for the file
    // The layout designer, while it is open (LayoutEditor.cpp): over the page, under dialogs.
    std::shared_ptr<LayoutEditorState> mLayoutEditor;
    std::shared_ptr<LayoutEditorCanvas> mLayoutCanvas;
    Ptr mLayoutEditorLayer;
    SlotPtr mLayoutFrameSlot; // how the rest is shared out, built again as the window changes
    SlotPtr mLayoutTitleSlot, mLayoutToolbarSlot, mLayoutAddSlot, mLayoutLayersSlot, mLayoutPanelSlot,
        mLayoutStatusSlot;
    std::shared_ptr<FilePickerState> mFilePicker;
    std::filesystem::path mLastPickedFolder; // where the next picker opens
    std::shared_ptr<bool> mAlive = std::make_shared<bool>(true);
    std::function<void()> mOnOverlayClosed; // runs when the overlay closes
    std::function<void()> mOverlayCancel;   // what Esc and a tap outside do to the dialog: its own Cancel

    bool mNextOverlayInterrupts = false; // the next overlay is a confirm or prompt
    // What the engine opens by itself (an alert, the missing models' question) waits while a
    // confirm is stacked over a dialog: opened then, it would close both, and the confirm's choice
    // would never run. OnTick opens them in turn once the confirm has its answer.
    std::vector<std::function<void()>> mWaitingAsides;
    void OpenAside(std::function<void()> open);
    bool mTunerOpen = false; // the tuner is up, as its dialog or its page
    // Set while the tuner closes only to open again (the Intonation switch, a new layout): the
    // engine's tuner stays on, so a muted output does not blip through.
    bool mTunerReopening = false;
    std::weak_ptr<el::element> mTunerLayer;                        // its dialog
    std::vector<guitarfx::uiclient::Subscription> mTunerSubs;      // the tuner page's live feed
    std::vector<guitarfx::uiclient::Subscription> mInstrumentSubs; // an open dialog's live feeds
    // The Riff Library's folder as typed (in Settings -> General), kept while the page is rebuilt;
    // the engine's path is put back in it when that changes.
    std::shared_ptr<el::basic_input_box> mRiffPathBox;
    Ptr mRiffPathField;
    std::string mRiffPathShown;
    // The Riff Library's search and filter controls, kept while the list is rebuilt.
    std::shared_ptr<el::basic_input_box> mRiffSearchBox;
    Ptr mRiffSearchField;
    std::string mRiffQuery;
    int mRiffFilter = 0; // 0 = All, 1 = Favourites, 2 = Unused
    std::vector<std::string> mRiffTags;
    bool mRiffImportWaiting = false; // Import Audio asked for a file: Import riff opens on its take
    int mRiffImportSerial = 0;
    guitarfx::uiclient::Subscription mImportWatch; // a preset archive import, until it answers
    std::string mPickerCategory;
    std::optional<guitarfx::GraphEdge> mPickerEdge;  // the open picker adds on this edge, not after a node
    el::rect mEditorArea;                            // where the full layout's editor is: the FX Library opens over it
    Ptr mDragGhost;                                  // the FX Library's effect being dragged, by the pointer
    Ptr mLibraryGhost;                               // a preset, folder or slot being dragged (PresetDrag.cpp)
    std::vector<std::weak_ptr<DropSpot>> mDropSpots; // where one can land, as last drawn
    std::weak_ptr<DropSpot> mDropLit;                // the one lit
    bool mLibraryDragging = false;                   // a drag has begun (the window redrawn)
    bool mLibraryDragLeftChooser = false;            // it left the chooser, which has faded
    std::shared_ptr<float> mOverlayAlpha = std::make_shared<float>(1.0f); // the popover's fade
    guitarfx::uiclient::EffectPresentation mPresentation;

    // After adding an effect, the node that appears next is selected and shown.
    std::set<std::string> mNodesBeforeAdd;
    double mSelectAddedUntil = 0.0;

    std::vector<guitarfx::uiclient::Subscription> mSubscriptions;
};
} // namespace nanoq::ui
