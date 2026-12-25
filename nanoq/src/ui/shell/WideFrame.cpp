// The full layout, as the web UI draws it above its compact breakpoint (ui-components/
// header-icon-bar.html, control-bar.html with input-control-group.html, preset-group.html and
// output-control-group.html, signal-path-bar.html, footer-bar.html): the PLAY / TONES tabs, the
// control bar, the chain with the selected effect's editor under it, and the full footer. Also
// what decides which layout the window gets, and the pieces both footers share.

#include "ui/shell/Shell.h"

#include "ui/chain/ChainWires.h"
#include "ui/shell/FrameParts.h"
#include "ui/widgets/DragScroll.h"
#include "ui/widgets/ControlSkin.h"

#include "ui/UiText.h"
#include "uiclient/Automation.h"
#include "uiclient/AudioDevices.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
using namespace frame;

// ── Which layout ────────────────────────────────────────────────────────────────

el::extent Shell::ViewSize() const
{
    auto& view = mSession.View();
    const auto size = view.size();
    const float scale = view.scale() > 0.0f ? view.scale() : 1.0f;
    return {size.x / scale, size.y / scale};
}

bool Shell::WantsWide() const
{
    // The web UI's rule (compactMode.ts): compact at or below 980 wide or 620 high, in layout
    // pixels (the zoom divided out), unless the density setting says always one or the other.
    const auto density = StringSetting(mState.appSettings, kDensitySetting, "auto");

    if (density == "full")
    {
        return true;
    }

    if (density == "compact")
    {
        return false;
    }

    // A touch-first device (an iPad, the kiosk) keeps the compact frame, split, up to an iPad Pro
    // 11 in landscape: the full layout's controls are sized for a mouse.
    const auto size = ViewSize();

    if (TouchFirst())
    {
        return size.x > metrics::kTouchCompactMaxWidth && size.y > metrics::kTouchCompactMaxHeight;
    }

    return size.x > metrics::kCompactMaxWidth && size.y > metrics::kCompactMaxHeight;
}

bool Shell::WantsSplit() const
{
    // The web UI's rule (compactSplitForViewport): the rail from 520 high; stacked, from 600 x 800.
    const auto size = ViewSize();

    if (WantsStack())
    {
        return size.x >= metrics::kStackSplitMinWidth && size.y >= metrics::kStackSplitMinHeight;
    }

    return size.y >= metrics::kCompactSplitMinHeight;
}

bool Shell::WantsStack() const
{
    const auto size = ViewSize();
    return size.x <= size.y;
}

bool Shell::TouchSizes() const
{
    const auto touch = StringSetting(mState.appSettings, kTouchControlsSetting, "auto");
    return touch == "on" || (touch != "off" && TouchFirst());
}

// ── Folding the control bar and the chain ───────────────────────────────────────

namespace
{
bool UiFlag(const guitarfx::uiclient::ClientState& state, const char* key)
{
    const auto it = state.uiSettings.find(key);
    return it != state.uiSettings.end() && it->is_boolean() && it->get<bool>();
}
} // namespace

bool Shell::ControlsCollapsed() const
{
    return UiFlag(mState, "controlBarCollapsed");
}

bool Shell::ChainCollapsed() const
{
    return UiFlag(mState, "signalPathCollapsed");
}

void Shell::SetControlsCollapsed(bool collapsed)
{
    // The frame is rebuilt for the bar's new height on the next tick (OnTick).
    mSession.Commands().PatchUiSettings({{"controlBarCollapsed", collapsed}});
}

void Shell::SetChainCollapsed(bool collapsed)
{
    // The play stage is rebuilt without the chain, or with it, on the next tick (Rebuild).
    mSession.Commands().PatchUiSettings({{"signalPathCollapsed", collapsed}});
    Mark(kPage);
}

std::string Shell::DeviceNotice() const
{
    // Settings > Audio says it itself, with the button that fixes it.
    return mPage == Page::Settings ? std::string() : guitarfx::uiclient::AudioDeviceNotice(mState);
}

Ptr Shell::BuildDeviceNotice()
{
    if (mBuiltDeviceNotice.empty())
    {
        return std::make_shared<el::element>();
    }

    // Why nothing is heard, across the foot of the control bar: the meter and the chain look the
    // same with no input as when nobody is playing. A press opens the audio settings.
    auto open = std::make_shared<IconButton>(mTheme, mIcons, "ui-info", IconButton::Look::Ghost);
    open->Size(200.0f, DeviceNoticeHeight())
        .IconSize(13)
        .Label(mBuiltDeviceNotice + "   " + Tr("audio.audioSettings") + " \xE2\x80\xBA", metrics::kSmallText)
        .Ink(mTheme.Text());
    open->onClick = [this] {
        mSettingsSection = SettingsSection::Audio;
        ShowPage(Page::Settings);
    };
    return Fill(mTheme.Background(), Fill(mTheme.Error().opacity(0.16f), Row({Stretch(), open, Stretch()})));
}

Ptr Shell::BuildFrame()
{
    auto notice = LiveHeight([this] { return mBuiltDeviceNotice.empty() ? 0.0f : DeviceNoticeHeight(); },
                             Yielding(mDeviceNoticeSlot));
    auto page = Col({notice, Over(Yielding(mDropStripSlot), Yielding(mPageSlot))});

    if (mWide)
    {
        mBuiltControlsCollapsed = ControlsCollapsed();
        auto rule = [this] {
            return FixedHeight(1, Fill(mTheme.Text().opacity(0.06f), std::make_shared<el::element>()));
        };
        return Col({FixedHeight(metrics::kTabBarHeight, Yielding(mRailSlot)), rule(),
                    LiveHeight([this] { return WideHeaderHeight() - 1.0f; }, Yielding(mTopSlot)), rule(), page,
                    mLooperSlot, FixedHeight(metrics::kWideFooterHeight, Yielding(mTransportSlot))});
    }

    // Stacked: the tab bar over the preset bar, the stage and the footer (BuildStackTabs).
    if (mStack)
    {
        return Col({FixedHeight(metrics::kStackTabBarHeight, Yielding(mRailSlot)),
                    FixedHeight(metrics::TopBarHeight(), Yielding(mTopSlot)), page, mLooperSlot,
                    FixedHeight(metrics::FooterHeight(), Yielding(mTransportSlot))});
    }

    // The rail down the left; beside it the preset bar, the stage and the footer. The regions
    // yield their minimum sizes: each is built for the window's size and rebuilt when it changes
    // (OnTick), and the window's own floor is the root's (MinSize).
    return Row({FixedWidth(metrics::kRailWidth, Yielding(mRailSlot)),
                Col({FixedHeight(metrics::TopBarHeight(), Yielding(mTopSlot)), page, mLooperSlot,
                     FixedHeight(metrics::FooterHeight(), Yielding(mTransportSlot))})});
}

std::string Shell::TopBarSignature() const
{
    const auto* summary = mState.FindPresetSummary(mState.activePresetId);
    std::string s = std::string(mWide    ? "w"
                                : mSplit ? "s"
                                         : "c") +
                    std::to_string(static_cast<int>(mPage)) + "|" + mState.activePresetId + "|" + PresetTitle(mState) +
                    "|" + (mState.activePresetDirty ? "d" : "") + (mState.activePreset ? "p" : "") +
                    (guitarfx::uiclient::IsPresetFavorite(mState, mState.activePresetId) ? "f" : "") + "|" +
                    (summary != nullptr ? summary->source : std::string()) + "|" +
                    (mPresetTrail.CanGoBack() ? "<" : "") + (mPresetTrail.CanGoForward() ? ">" : "") +
                    (mUpdate ? "|u" : "") + "|" + mBuiltDeviceNotice +
                    (mWide ? "|w" + std::to_string(static_cast<int>(ViewSize().x / 40.0f)) : "") +
                    (!mWide && ViewSize().x >= 720.0f ? "|r" : "") + (metrics::Touch() ? "|t" : "");
    return s;
}

// ── The presets loaded, for back and forward ────────────────────────────────────

void Shell::NotePresetTrail()
{
    mPresetTrail.Note(mState.activePresetId);
    Mark(kTopBar);
}

void Shell::StepPresetTrail(int direction)
{
    const auto exists = [this](const std::string& presetId) { return mState.FindPresetSummary(presetId) != nullptr; };
    const auto id = mPresetTrail.Peek(direction, exists);
    Mark(kTopBar);

    if (!id)
    {
        return;
    }

    KeepChangesThen([this, direction, exists] {
        if (const auto target = mPresetTrail.Step(direction, exists))
        {
            mLoadingPresetId = *target;
            mSession.Commands().LoadPreset(*target);
            ShowPage(Page::Chain);
            RebuildPresetChooser();
        }

        Mark(kTopBar);
    });
}

// ── The tab row ─────────────────────────────────────────────────────────────────

Ptr Shell::BuildStackTabs()
{
    // The stacked compact frame's tab bar (css/compact/shell.css's .icon-bar: 36 px, tabs at
    // 10 px spaced .06em, a 28 px gear). Split, the chain and the effect are one PLAY tab; taking
    // turns, they are CHAIN and EFFECT here, in place of the web UI's second row of tabs.
    auto tab = [this](const char* label, bool active, Page page) {
        auto t = std::make_shared<TextTab>(mTheme, label, active, 10.0f, 24.0f, metrics::kStackTabBarHeight);
        t->Nav(0.06f);
        t->onClick = [this, page] { ShowPage(page); };
        return t;
    };
    std::vector<Ptr> tabs;

    if (mSplit)
    {
        tabs.push_back(tab(Tr("common.playCaps"), PlayShown(), PlayShown() ? mPage : Page::Chain));
    }
    else
    {
        tabs.push_back(tab(TrUpper("app.chain"), mPage == Page::Chain, Page::Chain));
        tabs.push_back(tab(TrUpper("common.effect"), mPage == Page::Effect, Page::Effect));
    }

    tabs.push_back(tab(Tr("app.tonesCaps"), mPage == Page::Tones, Page::Tones));

    if (JamShown())
    {
        tabs.push_back(tab(Tr("app.jamCaps"), mPage == Page::Jam, Page::Jam));
    }

    // The tuner and the looper (the rail's tools), then the gear.
    auto tool = [this](const char* icon, const char* name, bool lit, std::function<void()> onClick,
                       std::function<void(el::point)> onMenu = {}) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Tool);
        b->Size(28, 28).IconSize(16).Lit(lit).AccessName(name);
        b->onClick = std::move(onClick);
        b->onMenu = std::move(onMenu);
        return Pad(0, 4, 0, 4, b);
    };
    std::vector<Ptr> row{HGap(8), Tight(tabs), Stretch(),
                         tool(
                             "ui-tuner", Tr("common.tuner"), false, [this] { OpenTuner(); },
                             [this](el::point at) {
                                 if (const auto target =
                                         guitarfx::uiclient::RegistryLearnTarget(mState.automation, "global.tuner"))
                                 {
                                     OpenMidiLearnMenu(*target, at);
                                 }
                             })};

    if (LooperShown())
    {
        row.insert(row.end(), {HGap(4), tool("ui-loop", Tr("app.looper"), mLooperOpen, [this] { ToggleLooper(); })});
    }

    auto settings = std::make_shared<IconButton>(mTheme, mIcons, "ui-gear", IconButton::Look::Edged);
    settings->Size(28, 28).IconSize(15).Lit(mPage == Page::Settings);
    settings->onClick = [this] {
        if (mPage == Page::Settings)
        {
            CloseSettings();
        }
        else
        {
            ShowPage(Page::Settings);
        }
    };
    row.insert(row.end(), {HGap(4), Pad(0, 4, 0, 4, settings), HGap(8)});
    return Dressed(mTheme, mTheme.Background(), &Backdrops::header, Row(row));
}

Ptr Shell::BuildTabBar()
{
    auto tab = [this](const char* label, bool active, Page page) {
        // .nav-tab: 11 px bold, spaced .10em, padded 12 either side.
        auto t = std::make_shared<TextTab>(mTheme, label, active, 11.0f, 24.0f, metrics::kTabBarHeight);
        t->Nav(0.10f);
        t->onClick = [this, page] { ShowPage(page); };
        return t;
    };
    const bool play = mPage == Page::Chain || mPage == Page::Effect || mPage == Page::Pads;

    // .nav-settings-btn: 26 x 26, edged in --border-light, the accent when open.
    auto settings = std::make_shared<IconButton>(mTheme, mIcons, "ui-gear", IconButton::Look::Edged);
    settings->Size(26, 26).IconSize(15).Lit(mPage == Page::Settings);
    settings->Ink(mPage == Page::Settings ? mTheme.Accent() : mTheme.TextSecondary());
    settings->onClick = [this] {
        if (mPage == Page::Settings)
        {
            CloseSettings();
        }
        else
        {
            ShowPage(Page::Settings);
        }
    };

    // The tabs sit in the middle of the row whatever is beside them.
    std::vector<Ptr> tabItems{tab(Tr("common.playCaps"), play, play ? mPage : Page::Chain)};

    tabItems.push_back(tab(Tr("app.tonesCaps"), mPage == Page::Tones, Page::Tones));

    if (JamShown())
    {
        tabItems.push_back(tab(Tr("app.jamCaps"), mPage == Page::Jam, Page::Jam));
    }

    // No Presets tab, as in the web UI: the preset pill opens the presets.
    auto tabs = Tight(tabItems);
    // A newer release's Update button sits beside the gear, as the web UI's header pill does.
    std::vector<Ptr> row{HGap(46), Stretch(), tabs, Stretch()};

    if (auto update = BuildUpdateButton())
    {
        row.insert(row.end(), {Pad(0, 5, 0, 5, update), HGap(10)});
    }

    row.insert(row.end(), {Pad(0, 5, 0, 5, settings), HGap(20)});
    return Dressed(mTheme, mTheme.Background(), &Backdrops::header, Row(row));
}

// ── The control bar ─────────────────────────────────────────────────────────────

Ptr Shell::BuildHeader()
{
    // Folded, only its chevron and CONTROLS are left (.control-bar.is-collapsed).
    auto fold = std::make_shared<CollapseToggle>(mTheme, mIcons, Tr("app.controls"), ControlsCollapsed());
    fold->onClick = [this] { SetControlsCollapsed(!ControlsCollapsed()); };

    if (ControlsCollapsed())
    {
        return Dressed(mTheme, mTheme.Tertiary(), &Backdrops::controlBar,
                       Row({HGap(4), Pad(0, 2, 0, 1, fold), Stretch()}));
    }

    // The global chain at either end, the same cells as the compact Controls sheet.
    auto cells = BuildControlCells();

    // The preset, on one line: its arrows, its name, Save and "...". Save is spelt out where the name
    // still has 240 px beside it, found from the room the bar lays it out in.
    const auto preset = BuildPresetBar(true);
    const auto presetRow = [&preset](Ptr name, Ptr save) {
        return Row({Middle(preset.previous), HGap(4), std::move(name), HGap(4), Middle(preset.next), HGap(8),
                    Middle(std::move(save)), HGap(4), Middle(preset.more)});
    };
    auto presets = FirstThatFits({presetRow(WidthRange(240.0f, el::full_extent, preset.name), preset.saveLabelled),
                                  presetRow(preset.name, preset.save)});

    // The web UI's .control-bar-body-inner: 10 px under the fold's 13 px row, outer padding
    // clamp(18px, 3vw, 44px), column-gap clamp(24px, 3vw, 56px), stacks in a group
    // clamp(12px, 1.6vw, 24px) apart (.control-bar-group); the output's meter 16 px from OUT
    // (.output-vu-meter). Touch sizes keep their taller rows lower down.
    const bool touch = metrics::Touch();
    const float viewWidth = ViewSize().x;
    const float outerPad = std::clamp(std::round(viewWidth * 0.03f), 18.0f, 44.0f);
    const float colGap = std::clamp(std::round(viewWidth * 0.03f), 24.0f, 56.0f);
    const float stackGap = std::clamp(std::round(viewWidth * 0.016f), 12.0f, 24.0f);
    const float groupTop = touch ? 28.0f : 23.0f;

    // As wide as the web's (36), or the theme's needle gauge (Studio 1973's VU meters).
    const float meterWidth = MeterBar::ColumnWidth(mTheme);
    auto meterColumn = [this, meterWidth, groupTop](Ptr meter, Ptr below, float belowHeight) {
        std::vector<Ptr> parts{VGap(groupTop + 2.0f), FixedHeight(MeterBar::ColumnHeight(mTheme), std::move(meter))};

        if (below)
        {
            parts.push_back(VGap(4));
            parts.push_back(FixedHeight(belowHeight, Row({Stretch(), std::move(below), Stretch()})));
        }

        parts.push_back(std::make_shared<el::element>());
        return FixedWidth(meterWidth, Col(parts));
    };
    // The stacks of a group, `gap` apart.
    auto cellsAt = [groupTop](std::vector<Ptr> list, float gap) {
        auto row = std::make_shared<el::htile_composite>();

        for (std::size_t i = 0; i < list.size(); ++i)
        {
            if (i > 0)
            {
                row->push_back(HGap(gap));
            }

            row->push_back(Pad(0, groupTop, 0, 0, list[i]));
        }

        return Ptr(row);
    };

    // Each group only as wide as its stacks: the room goes to the centre.
    auto left = Tight({meterColumn(cells.inMeter, cells.levelling, touch ? 36.0f : 16.0f), HGap(stackGap),
                       cellsAt({cells.in, cells.gate, cells.transpose}, stackGap)});
    auto right = Tight({cellsAt({cells.eq, cells.doubler, cells.out}, stackGap), HGap(16),
                        meterColumn(cells.outMeter, cells.mute, touch ? 36.0f : 26.0f)});

    // The middle takes what the groups leave, up to the web UI's 800 px (.preset-group, padded 8),
    // the preset's line half way down the bar.
    auto centre = WidthRange(338.0f, 800.0f, PadXY(8, 0, Middle(FixedHeight(46, presets))));

    // Any room the centre can't take (past its 800) goes either side of it.
    auto bar = Row({HGap(outerPad), left, HGap(colGap), Stretch(nullptr, 0.001), centre, Stretch(nullptr, 0.001),
                    HGap(colGap), right, HGap(outerPad)});
    // The chevron in its top-left corner.
    return Dressed(
        mTheme, mTheme.Tertiary(), &Backdrops::controlBar,
        Over(Col({FixedHeight(18, Row({HGap(4), Pad(0, 2, 0, 0, fold), Stretch()})), std::make_shared<el::element>()}),
             bar));
}

// ── The play stage ──────────────────────────────────────────────────────────────

Ptr Shell::BuildPlayStage()
{
    mBuiltChainCollapsed = ChainCollapsed();

    // Folded, the chain is a row with its chevron and SIGNAL CHAIN, and the editor has the rest
    // (.signal-path-bar.is-collapsed).
    if (mBuiltChainCollapsed)
    {
        auto unfold = std::make_shared<CollapseToggle>(mTheme, mIcons, Tr("common.signalChainCaps"), true);
        unfold->onClick = [this] { SetChainCollapsed(false); };
        auto row = Over(FixedHeight(metrics::kCollapsedBarHeight, Row({HGap(4), Pad(0, 2, 0, 2, unfold), Stretch()})),
                        std::make_shared<StageBackdrop>(mTheme));
        return Col({row, FixedHeight(1, Fill(mTheme.Text().opacity(0.06f), std::make_shared<el::element>())),
                    std::make_shared<BoundsProbe>(mEffectSlot, [this](el::rect r) { mEditorArea = r; })});
    }

    // The chain, as tall as its lines (BuildChain), with the scene chips over it and the add
    // button floated at its bottom right; the selected effect's editor takes the rest. The compact
    // frame's split stage is this one too, between its rail, preset bar and footer.
    auto chain = Over(Col({mSceneSlot, mChainSlot}), std::make_shared<StageBackdrop>(mTheme));
    // The bar between them is dragged to give the chain more room or less (for as long
    // as this view is open; the chosen mode is kept, as signalPathHeight). Dragged 12 px past the cards' least height
    // the chain turns to icon tiles, and 12 px down from them back to cards, as the web UI's splitter switches its two
    // modes (signalPath/layout.ts).
    auto handle = std::make_shared<SplitHandle>(mTheme);
    handle->onDrag = [this](float dy, bool done) {
        constexpr float kModeGesture = 12.0f;

        if (mChainDragStart < 0.0f)
        {
            mChainDragStart = mChainAreaHeight - SceneRowHeight();
            mChainDragIcons = IconChain();
        }

        const float wanted = mChainDragStart + dy;
        const bool icons = mChainDragIcons
                               ? dy < kModeGesture
                               : wanted < kCardHeight + kChainFullPadTop + kChainFullPadBottom - kModeGesture;
        mChainIcons = icons ? 1 : 0;

        if (!icons)
        {
            mChainAreaLimit = std::max(1.0f, wanted);
        }

        mChainSignature.clear();
        mEffectSignature.clear();
        Mark(kChain | kPage);

        if (done)
        {
            mChainDragStart = -1.0f;
            mSession.Commands().PatchUiSettings({{"signalPathHeight", icons ? kSignalPathTiles : kSignalPathCards}});
        }
    };
    // Its keys and a double click switch between the web UI's two sizes: full cards (as tall
    // as they need, the drag's height dropped) or icon tiles.
    handle->Full(!IconChain());
    handle->onMode = [this](bool full) {
        mChainIcons = full ? 0 : 1;

        if (full)
        {
            mChainAreaLimit = 0.0f;
        }

        mChainSignature.clear();
        mEffectSignature.clear();
        Mark(kChain | kPage);
        mSession.Commands().PatchUiSettings({{"signalPathHeight", full ? kSignalPathCards : kSignalPathTiles}});
    };
    // Where the editor is, for the FX Library to open over.
    return Col({chain, FixedHeight(8, handle),
                std::make_shared<BoundsProbe>(mEffectSlot, [this](el::rect r) { mEditorArea = r; })});
}

// ── The footers' shared pieces ──────────────────────────────────────────────────

void Shell::PlayOrStopDemo()
{
    auto& commands = mSession.Commands();

    if (mState.demo.playing)
    {
        commands.StopDemo();
    }
    else if (const auto* c = SelectedDemoClip())
    {
        if (c->takeId.empty())
        {
            commands.PreviewDemoClip(c->id, mDemoRepeat);
        }
        else
        {
            commands.PreviewRiff(c->takeId);
        }
    }
}

void Shell::SetDemoRepeat(bool repeat)
{
    mDemoRepeat = repeat;
    mSession.Client().Notify(guitarfx::uiclient::Topic::Session); // the bars that show it are redrawn, as for a setting
}

Ptr Shell::BuildDemoControls(float chooserWidth, bool withRepeat)
{
    const auto* clip = SelectedDemoClip();
    const bool playing = mState.demo.playing;

    auto chooser = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    chooser->Size(chooserWidth, 26).Label(clip != nullptr ? clip->title : Tr("app.demo"), 11.0f).Caret(true);
    chooser->Disabled(clip == nullptr);
    chooser->onClick = [this] { OpenDemoClips(); };
    // A long clip name keeps to the chooser's width.
    auto chooserBox = FixedWidth(chooserWidth, chooser);

    auto play = ToolButton(mTheme, mIcons, playing ? "ui-stop" : "ui-play", [this] { PlayOrStopDemo(); }, 26.0f, 12.0f);
    play->Lit(playing).Disabled(clip == nullptr);
    play->AccessName(playing ? Tr("app.stopDemo") : Tr("app.playDemo"));

    std::vector<Ptr> parts{chooserBox, HGap(4), play};

    if (withRepeat)
    {
        const bool repeat = mDemoRepeat;
        auto loop = ToolButton(mTheme, mIcons, "ui-loop", [this] { SetDemoRepeat(!mDemoRepeat); }, 26.0f, 14.0f);
        loop->Lit(repeat).AccessName(Tr("app.repeatDemo"));
        parts.push_back(HGap(2));
        parts.push_back(loop);
    }

    return Tight(parts);
}

Ptr Shell::BuildTempoControls(bool withTap)
{
    auto& commands = mSession.Commands();
    char bpm[32];
    std::snprintf(bpm, sizeof(bpm), "%.0f BPM", std::round(mState.metronome.bpm));
    // A display where the theme draws one (Studio's LCD, Studio 1973's amber glass).
    auto tempo = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Tempo);
    tempo->Size(64, 26).Label(bpm, 11.0f);

    if (!mTheme.Controls().tempo.face.drawn)
    {
        tempo->Ink(mTheme.Text());
    }

    tempo->onClick = [this] { OpenMetronome(); };

    std::vector<Ptr> parts{tempo};

    if (withTap)
    {
        // In a DAW the project sets the tempo, so there is none to tap.
        if (mState.environment.standalone)
        {
            auto tap = std::make_shared<IconButton>(mTheme, mIcons, "");
            tap->Size(40, 26).Label(Tr("common.tap"), 10.0f).Ink(mTheme.TextSecondary());
            tap->onClick = [this] { TapTempo(); };
            parts.push_back(HGap(2));
            parts.push_back(tap);
        }

        auto metronome = ToolButton(mTheme, mIcons, "ui-metronome", [this] { OpenMetronome(); }, 26.0f, 15.0f);
        metronome->Ink(mTheme.TextSecondary());
        parts.push_back(HGap(2));
        parts.push_back(metronome);
    }

    const bool ticking = mState.metronome.enabled;
    auto tick = ToolButton(
        mTheme, mIcons, ticking ? "ui-stop" : "ui-play",
        [&commands, ticking] { commands.SetMetronomeEnabled(!ticking); }, 26.0f, 12.0f);
    tick->Lit(ticking);
    tick->AccessName(ticking ? Tr("common.stopMetronome") : Tr("common.startMetronome"));
    tempo->AccessName(std::string(Tr("app.tempo")) + bpm);

    if (!withTap)
    {
        // Compact: the metronome's glyph stands in for the TAP and the dialog button.
        auto metronome = ToolButton(mTheme, mIcons, "ui-metronome", [this] { OpenMetronome(); }, 26.0f, 15.0f);
        metronome->Ink(mTheme.TextSecondary());
        parts.push_back(metronome);
    }

    parts.push_back(HGap(2));
    parts.push_back(tick);
    return Tight(parts);
}

/// The footers' Rec (the riff capture dialog, counting in at once: the standalone app with the
/// riff library on, as the web UI's) and Loop (the looper strip) buttons, those that apply.
std::vector<Ptr> Shell::BuildCaptureButtons(float size, bool labelled, bool withLoop)
{
    std::vector<Ptr> buttons;

    if (mState.environment.standalone &&
        guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::RiffLibrary))
    {
        // A ring round the dot: Auto Record is on (RecordMenu.cpp).
        mAutoRecordOn = mState.autoRecord.On();
        auto rec = ToolButton(mTheme, mIcons, mAutoRecordOn ? "ui-dot-ring" : "ui-dot", {}, size, 14.0f);
        rec->onClick = [this, r = rec.get()] { PressFooterRecord(r->Bounds()); };
        rec->Ink(mTheme.Error()).Tooltip(FooterRecordTooltip());
        rec->AccessName(Tr("app.recordRiff"));
        mRecordButton = rec;

        if (mWide)
        {
            rec->Styled(IconButton::Look::Footer);
        }

        if (labelled)
        {
            rec->Label(Tr("common.rec"), 11.0f);
        }

        buttons.push_back(rec);
    }

    if (withLoop)
    {
        if (auto loop = BuildLoopButton(size, labelled))
        {
            buttons.push_back(loop);
        }
    }

    return buttons;
}

std::shared_ptr<IconButton> Shell::BuildLoopButton(float size, bool labelled)
{
    if (!LooperShown())
    {
        return nullptr;
    }

    auto loop = ToolButton(mTheme, mIcons, "ui-loop", [this] { ToggleLooper(); }, size, 16.0f);
    loop->Lit(mLooperOpen).AccessName(Tr("app.looper"));

    if (mWide)
    {
        loop->Styled(IconButton::Look::Footer);
    }

    if (labelled)
    {
        loop->Label(Tr("common.loop"), 11.0f);
    }

    if (!mLooperOpen && !mWide)
    {
        loop->Ink(mTheme.TextSecondary());
    }

    return loop;
}

// ── The full footer ─────────────────────────────────────────────────────────────

Ptr Shell::BuildWideFooter()
{
    // As footer.css: the history at the left, then four groups (demo, tools, tempo, view) that
    // share the rest equally, 16 px either side of a divider between each; every button is a
    // 28 px footer button, faceless until hovered.
    const float width = ViewSize().x;
    constexpr float kPadX = 18.0f, kHistoryWidth = 148.0f, kGroupGap = 16.0f;
    const float groupWidth =
        std::max(0.0f, (width - 2.0f * kPadX - kHistoryWidth - 10.0f - 3.0f * (2.0f * kGroupGap + 1.0f)) / 4.0f);
    auto divider = [this] {
        return Pad(kGroupGap, 7, kGroupGap, 7,
                   FixedWidth(1, Fill(mTheme.TextSecondary().opacity(0.24f), std::make_shared<el::element>())));
    };
    const auto tool = [this](const char* icon, std::function<void()> onClick, float iconSize = 16.0f) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Footer);
        b->Size(28, 28).IconSize(iconSize);
        b->onClick = std::move(onClick);
        return b;
    };

    auto pads = tool("ui-pads", [this] { TogglePads(); });
    pads->Lit(mPage == Page::Pads).AccessName(Tr("app.setlists"));
    auto tuner = tool("ui-tuner", [this] { OpenTuner(); });
    tuner->AccessName(Tr("common.tuner"));
    tuner->onMenu = [this](el::point at) {
        if (const auto target = guitarfx::uiclient::RegistryLearnTarget(mState.automation, "global.tuner"))
        {
            OpenMidiLearnMenu(*target, at);
        }
    };
    auto midi = tool("ui-midi", [this] { OpenMidiAutomation(); }); // MIDI & Automation
    midi->AccessName(Tr("common.midiAutomation"));

    // The tools spelt out beside their icons once their group is 330 px wide, as the web UI's
    // (footer.css's container query).
    const bool toolLabels = groupWidth >= 330.0f;

    if (toolLabels)
    {
        pads->Label(Tr("app.setlists"), 11.0f);
        tuner->Label(Tr("common.tuner"), 11.0f);
        midi->Label(Tr("app.midi"), 11.0f);
    }

    // The tools in the web UI's order, Rec first as agreed: Rec, Setlists, Tuner, MIDI, Loop.
    std::vector<Ptr> tools;

    for (auto& b : BuildCaptureButtons(28.0f, toolLabels, false))
    {
        tools.insert(tools.end(), {b, HGap(6)});
    }

    tools.insert(tools.end(), {pads, HGap(6), tuner, HGap(6), midi});

    if (auto loop = BuildLoopButton(28.0f, toolLabels))
    {
        tools.insert(tools.end(), {HGap(6), loop});
    }

    // The demo's actions (#footer-demo-audio-actions-btn): the render's rate and Render WAV.
    auto actions = tool("ui-more", {}, 14.0f);
    actions->AccessName(Tr("audio.demoAudioActions"));
    actions->onClick = [this, a = actions.get()] { OpenDemoActions(a->Bounds()); };

    auto group = [groupWidth](Ptr content) { return FixedWidth(groupWidth, content); };
    std::vector<Ptr> row{
        HGap(kPadX), FixedWidth(kHistoryWidth, Row({BuildHistoryControls(), Stretch()})), HGap(10),
        group(Row({BuildDemoControls(width >= 1180.0f ? 150.0f : 120.0f, true), HGap(4), actions, Stretch()})),
        divider(), group(Row({Stretch(), Tight(tools), Stretch()})), divider(),
        group(Row({Stretch(), BuildTempoControls(true), Stretch()})), divider(),
        // The zoom, and the choice between this UI and the web one, are in the theme's flyout, as
        // the web UI's.
        group(Row({Stretch(), BuildThemeButton()})), HGap(kPadX)};
    // Touch sizes: the buttons are hit over the footer's whole height.
    return Dressed(mTheme, mTheme.Footer(), &Backdrops::footer, PadXY(0, metrics::Touch() ? 0 : 7, Row(row)));
}
} // namespace nanoq::ui
