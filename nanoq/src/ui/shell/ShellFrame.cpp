// The compact frame around the stage, as the web UI draws it at its compact density
// (ui-components/header-icon-bar.html, preset-selector-row.html, preset-toolbar-row.html,
// footer-bar.html; css/compact/rail.css): the rail, the preset bar, the scene chips over the chain,
// and the footer and its Options sheet.

#include "ui/shell/Shell.h"

#include "ui/shell/FrameParts.h"
#include "ui/widgets/ControlSkin.h"

#include "IPluginHost.h"
#include "ui/UiText.h"
#include "uiclient/Automation.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <random>

namespace nanoq::ui
{
using namespace frame;

// ── The rail ────────────────────────────────────────────────────────────────────

Ptr Shell::BuildRail()
{
    if (mWide)
    {
        return BuildTabBar();
    }

    if (mStack)
    {
        return BuildStackTabs();
    }

    // The views, the tuner and the looper are labelled buttons, and the gear a square. In a window
    // too short for them all (a phone on its side) the labelled ones shrink so the gear stays on it.
    const int labelled = 3 + (JamShown() ? 1 : 0) + 1 + (LooperShown() ? 1 : 0);
    const float viewHeight = ViewSize().y;
    const bool shortRail = viewHeight < 440.0f;
    const float gap = shortRail ? 2.0f : 4.0f;
    const float edge = shortRail ? 3.0f : 6.0f;
    const float gearSize = shortRail ? 34.0f : 42.0f;
    const float room = viewHeight - 2.0f * edge - gearSize - gap * static_cast<float>(labelled);
    const float buttonHeight = std::clamp(std::floor(room / static_cast<float>(labelled)), 32.0f, 46.0f);

    std::vector<Ptr> items{VGap(edge)};
    const auto add = [&](const std::shared_ptr<RailTab>& button) {
        items.push_back(FixedHeight(buttonHeight, Row({HGap(1), button, Stretch()})));
        items.push_back(VGap(gap));
    };
    const auto tab = [&](const char* icon, const char* label, Page page, bool lit) {
        auto t = std::make_shared<RailTab>(mTheme, mIcons, icon, label, lit, buttonHeight);
        t->onClick = [this, page] { ShowPage(page); };
        add(t);
    };

    // Split, the chain and the effect are one page, as the full layout's PLAY tab. Staged, an effect
    // opens over the chain, with the way back in its header, and Play is a way back too.
    tab("ui-chain", Tr("common.play"), mSplit && PlayShown() ? mPage : Page::Chain,
        mPage == Page::Chain || mPage == Page::Effect);

    // Always there, as the web UI's: Your Presets needs no feature (TonesPage.cpp).
    tab("ui-tones", Tr("app.tones"), Page::Tones, mPage == Page::Tones);

    if (JamShown())
    {
        tab("ui-jam", Tr("app.jam"), Page::Jam, mPage == Page::Jam);
    }

    tab("ui-pads", Tr("app.perform"), Page::Pads, mPage == Page::Pads);

    // No Presets tab, as in the web UI's rail: the preset pill opens the presets.
    items.push_back(std::make_shared<el::element>());

    // The tuner and the looper, over the gear: drawn as the views are, though they are tools
    // rather than places. Each lights while it is open.
    auto tuner =
        std::make_shared<RailTab>(mTheme, mIcons, "ui-tuner", Tr("common.tuner"), mPage == Page::Tuner, buttonHeight);
    tuner->Tool().Tooltip(Tr("app.tipTuner"));
    tuner->onClick = [this] { TunerFromNav(); };
    tuner->onMenu = [this](el::point at) {
        if (const auto target = guitarfx::uiclient::RegistryLearnTarget(mState.automation, "global.tuner"))
        {
            OpenMidiLearnMenu(*target, at);
        }
    };
    add(tuner);

    if (LooperShown())
    {
        auto looper = std::make_shared<RailTab>(mTheme, mIcons, "ui-loop", Tr("app.looper"), mLooperOpen, buttonHeight);
        looper->Tool().IconInk(LooperStateInk()).AccessName(LooperButtonName());
        looper->Tooltip(LooperButtonTip());
        looper->onClick = [this] { ToggleLooper(); };
        add(looper);
    }

    auto settings = std::make_shared<IconButton>(mTheme, mIcons, "ui-gear", IconButton::Look::Boxed);
    settings->Size(gearSize, gearSize).IconSize(20).Lit(mPage == Page::Settings);
    settings->Ink(mPage == Page::Settings ? mTheme.Accent() : mTheme.TextSecondary());
    settings->onClick = [this] { SettingsFromNav(); };
    items.push_back(FixedHeight(gearSize, Row({Stretch(), settings, Stretch()})));
    items.push_back(VGap(edge));
    auto rail = Col(items);
    return Dressed(mTheme, mTheme.Bar(), &Backdrops::header, rail);
}

// ── The preset bar ──────────────────────────────────────────────────────────────

Ptr Shell::BuildTopBar()
{
    // The full control bar is for playing. Tones, Jam and Settings have the room instead, under the
    // one line the small layouts use everywhere, with the knobs a press away in CONTROLS.
    if (mWide && PlayStageShown())
    {
        return BuildHeader();
    }

    const auto preset = BuildPresetBar(false);
    auto controls = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    controls->Size(76, 28).Label(Tr("app.controls"), 9.0f);
    controls->Ink(mTheme.TextSecondary());
    controls->onClick = [this] { OpenControls(); };
    mLive.Bind(controls, [this] { return mControlsOpen; }, [](IconButton& b, bool open) { b.Lit(open); });
    mControlsButton = controls;

    if (mWide)
    {
        // The preset in the middle, no wider than a name needs, under where the full bar has it. The
        // update button is in the tab bar here.
        const float gap = metrics::Touch() ? 2.0f : 6.0f;
        auto line = WidthRange(300.0f, 720.0f,
                               Row({preset.previous, HGap(gap), preset.name, HGap(gap), preset.next, HGap(10),
                                    preset.create, HGap(gap), preset.save, HGap(gap), preset.more}));
        return Dressed(mTheme, mTheme.Tertiary(), &Backdrops::controlBar,
                       PadXY(0, metrics::Touch() ? 2.0f : 5.5f,
                             Row({HGap(92), Stretch(nullptr, 0.001), line, Stretch(nullptr, 0.001), HGap(10), controls,
                                  HGap(6)})));
    }

    auto update = BuildUpdateButton();

    if (TwoLineBar())
    {
        // Upright, the name keeps a line of its own between the arrows, over CONTROLS and the preset's
        // actions, as the web UI's stacked bars.
        const float inset = metrics::Touch() ? 2.0f : 6.0f, gap = metrics::Touch() ? 0.0f : 4.0f;
        const auto line = [inset](Ptr content) {
            return FixedHeight(metrics::TopBarHeight(), PadXY(0, inset, std::move(content)));
        };
        std::vector<Ptr> actions{HGap(10), controls, Stretch()};

        if (update)
        {
            actions.insert(actions.end(), {Pad(0, 7, 0, 7, update), HGap(4)});
        }

        actions.insert(actions.end(), {preset.create, HGap(gap), preset.save, HGap(gap), preset.more, HGap(4)});
        return FixedHeight(
            PresetBarHeight(),
            Dressed(mTheme, mTheme.Tertiary(), &Backdrops::controlBar,
                    Col({line(Row({HGap(4), preset.previous, HGap(gap), preset.name, HGap(gap), preset.next, HGap(4)})),
                         line(Row(actions))})));
    }

    if (metrics::Touch())
    {
        // Touch sizes: each button is hit over 44 px, which spaces their faces as the gaps did.
        std::vector<Ptr> items{HGap(7),       preset.previous, preset.name, preset.next, HGap(2),
                               preset.create, preset.save,     preset.more, HGap(4)};

        if (update)
        {
            items.insert(items.end(), {Pad(0, 7, 0, 7, update), HGap(4)});
        }

        items.insert(items.end(), {controls, HGap(6)});
        return FixedHeight(metrics::TopBarHeight(),
                           Dressed(mTheme, mTheme.Tertiary(), &Backdrops::controlBar, PadXY(0, 2, Row(items))));
    }

    // Even gaps, as the web UI's rail strip (css/compact/rail.css): 6 inside the preset row and the
    // toolbar and 10 between the groups once the window is 720 wide, 4 below that, where every
    // pixel of gap comes out of the preset's name.
    const bool roomy = ViewSize().x >= 720.0f;
    const float g = roomy ? 6.0f : 4.0f, group = roomy ? 10.0f : 4.0f;
    std::vector<Ptr> items{HGap(15),    preset.previous, HGap(g),       preset.name, HGap(g),
                           preset.next, HGap(group),     preset.create, HGap(g),     preset.save,
                           HGap(g),     preset.more,     HGap(group)};

    if (update)
    {
        items.insert(items.end(), {Pad(0, 1, 0, 1, update), HGap(group)});
    }

    items.insert(items.end(), {controls, HGap(6)});
    auto bar = Row(items);
    return FixedHeight(metrics::TopBarHeight(),
                       Dressed(mTheme, mTheme.Tertiary(), &Backdrops::controlBar, PadXY(0, 6, bar)));
}

MenuItem Shell::NewPresetItem(const std::string& label, const std::string& configuration)
{
    return {label, false, false, [this, configuration] {
                KeepChangesThen([this, configuration] { mSession.Commands().NewPreset(configuration); });
            }};
}

void Shell::OpenNewPresetMenu(el::rect anchor)
{
    // The web's New menu (presets/newPresetMenu.ts): Empty Preset, Basic Signal Chain.
    std::vector<MenuItem> items;
    items.push_back(NewPresetItem(Tr("common.emptyPreset"), "empty"));
    items.push_back(NewPresetItem(Tr("app.basicSignalChain"), "basic"));

    if (mState.activePreset)
    {
        items.push_back({Tr("app.saveAsACopy"), false, false, [this] { SaveActivePreset(true); }});
    }

    OpenDropdown(anchor, std::move(items), 180.0f);
}

void Shell::LoadRandomPreset()
{
    const auto& list = mState.presetList;

    if (list.size() < 2)
    {
        return;
    }

    static std::mt19937 random{std::random_device{}()};
    std::uniform_int_distribution<std::size_t> pick(0, list.size() - 1);
    std::size_t index = pick(random);

    if (list[index].id == mState.activePresetId)
    {
        index = (index + 1) % list.size();
    }

    LoadWithConfirm(list[index].id);
}

// ── The scene chips, over the chain ─────────────────────────────────────────────

Ptr Shell::BuildScenes()
{
    auto& commands = mSession.Commands();
    const auto& preset = mState.activePreset;

    std::vector<Ptr> chips;

    if (preset && preset->scenes.size() >= 2)
    {
        int index = 1;
        // The chips in order, for a dragged one to find where it lands among the others.
        auto order = std::make_shared<std::vector<std::shared_ptr<SceneChip>>>();
        const int count = static_cast<int>(preset->scenes.size());

        for (const auto& scene : preset->scenes)
        {
            const auto id = scene.id;
            const int at = index - 1;
            auto label = scene.title.empty() ? Tr("common.scene", {{"index", index}}) : scene.title;
            auto chip = std::make_shared<SceneChip>(mTheme, label, id == mState.activeSceneId);
            chip->onClick = [&commands, id] { commands.SelectScene(id); };
            chip->onRemove = [this, id, label] {
                OpenDelete(
                    Tr("common.removeScene"), Tr("effects.removeTheSceneFromThis", {{"title", label}}),
                    [this, id] { mSession.Commands().RemoveScene(id); }, Tr("common.remove"));
            };
            chip->onMenu = [this, id, title = scene.title] {
                OpenPrompt(Tr("common.renameScene"), title, Tr("common.rename"),
                           [this, id](const std::string& entered) { mSession.Commands().RenameScene(id, entered); });
            };
            chip->onRename = [this, id](const std::string& entered) { mSession.Commands().RenameScene(id, entered); };
            chip->onRenaming = [this](bool open) {
                mSceneRenaming = open;

                if (!open)
                {
                    mSceneSignature.clear();
                    Mark(kScenes);
                }
            };
            // Alt+Left/Right, as the web UI's badges.
            chip->onMove = [this, id, at, count](int step) {
                const int to = std::clamp(at + step, 0, count - 1);

                if (to != at)
                {
                    mSession.Commands().MoveScene(id, to);
                }
            };
            // Dragged: the place among the others whose middles it has passed, marked as it moves.
            chip->onDrag = [this, id, at, order](float x, bool done) {
                int to = 0;
                std::shared_ptr<SceneChip> before, after;

                for (int i = 0; i < static_cast<int>(order->size()); ++i)
                {
                    if (i == at)
                    {
                        continue;
                    }

                    const auto& other = (*order)[static_cast<std::size_t>(i)];
                    const auto r = other->DrawnBounds();

                    if ((r.left + r.right) * 0.5f < x)
                    {
                        ++to;
                        after = other;
                    }
                    else if (!before)
                    {
                        before = other;
                    }
                }

                for (const auto& other : *order)
                {
                    other->Mark(done || to == at ? 0 : other == before ? -1 : (other == after && !before) ? 1 : 0);
                }

                if (done && to != at)
                {
                    mSession.Commands().MoveScene(id, to);
                }
            };
            order->push_back(chip);
            chips.push_back(chip);
            chips.push_back(HGap(4));
            ++index;
        }

        auto add = std::make_shared<SceneChip>(mTheme, "+", false, true);
        add->onClick = [&commands] { commands.AddScene(); };
        chips.push_back(add);
    }
    else if (preset)
    {
        auto add = std::make_shared<SceneChip>(mTheme, Tr("common.scene2"), false, true);
        add->onClick = [&commands] { commands.AddScene(); };
        chips.push_back(add);
    }

    const bool touch = metrics::Touch();
    auto wrap = std::make_shared<IconButton>(mTheme, mIcons, "ui-wrap");
    // .signal-path-wrap-btn: muted at .38, the accent at .85 while on.
    wrap->Size(24, 16).IconSize(12).Ink(mWrapChain ? mTheme.Accent().opacity(0.85f)
                                                   : mTheme.TextMuted().opacity(0.38f));
    wrap->onClick = [this] {
        mWrapChain = !mWrapChain;
        mChainSignature.clear();
        Mark(kChain | kScenes);
        mSceneSignature.clear();
    };

    // The chips sit in a tray as wide as they are (.signal-path-scene-badges): Row() would
    // stretch it, so the tray is a plain tile.
    // Where the chain shares the stage with the editor, its chevron folds it (.signal-path-collapse-btn).
    std::vector<Ptr> row{HGap(26)};

    if (PlayStageShown() && !touch)
    {
        auto fold = std::make_shared<CollapseToggle>(mTheme, mIcons, Tr("common.signalChainCaps"), false);
        fold->onClick = [this] { SetChainCollapsed(true); };
        row = {HGap(2), Pad(0, 2, 0, 4, fold)};
    }

    if (!chips.empty())
    {
        auto tray = std::make_shared<el::htile_composite>();
        tray->push_back(HGap(2));

        for (auto& chip : chips)
        {
            tray->push_back(chip);
        }

        tray->push_back(HGap(2));
        const auto trayColour = mTheme.DarkOr(el::rgba(24, 24, 30, 184), mTheme.Text().opacity(0.06f));

        if (touch)
        {
            // The chips are hit over the row's 40 px and their x zones run past their faces, so a
            // tray round them all was one long capsule with the chips far apart in it: with touch
            // sizes each chip stands on its own, the faces an even 24 px apart.
            row.push_back(tray);
        }
        else
        {
            row.push_back(Rounded(trayColour, 11.0f, PadXY(0, 2, tray)));
        }
    }

    row.push_back(Stretch());

    if (AddInSceneRow())
    {
        auto add = std::make_shared<RoundAdd>(mTheme, 24.0f);
        add->onClick = [this, a = add.get()] { OpenAddMenu(a->Bounds()); };
        row.push_back(FixedWidth(44, Centred(add)));
    }

    row.push_back(touch ? Ptr(wrap) : Pad(0, 0, 0, 6, wrap));
    row.push_back(HGap(6));
    Ptr scenes = touch ? FixedHeight(40, Row(row)) : FixedHeight(24, Pad(0, 2, 0, 0, Row(row)));

    // With two or more presets in the mix, their tabs and the Mix tab come first.
    if (auto tabs = BuildMixerTabs())
    {
        return Col({FixedHeight(26, Pad(0, 4, 0, 0, tabs)), scenes});
    }

    return scenes;
}

// ── The chain stage ─────────────────────────────────────────────────────────────

Ptr Shell::BuildChainStage()
{
    // The add button floats over the chain's bottom right inside BuildChain().
    return Over(Col({mSceneSlot, mChainSlot}), std::make_shared<StageBackdrop>(mTheme));
}

// ── The footer ──────────────────────────────────────────────────────────────────

Ptr Shell::BuildHistoryControls()
{
    // The chain's history: undo, redo, the A/B pair and copying the live chain to the other.
    using Slot = guitarfx::uiclient::ChainHistory::Slot;
    const bool seeded = mHistory.IsSeeded();
    // The full footer's are footer buttons, 28 px (.footer-btn).
    const float key = mWide ? 28.0f : 26.0f;
    auto undo = ToolButton(mTheme, mIcons, "ui-undo", [this] { UndoChain(); }, key, 15.0f);
    undo->Disabled(!mHistory.CanUndo());
    auto redo = ToolButton(mTheme, mIcons, "ui-redo", [this] { RedoChain(); }, key, 15.0f);
    redo->Disabled(!mHistory.CanRedo());
#if defined(__APPLE__)
    undo->AccessShortcut("Cmd+Z");
    redo->AccessShortcut("Cmd+Shift+Z");
#else
    undo->AccessShortcut("Ctrl+Z");
    redo->AccessShortcut("Ctrl+Y");
#endif
    auto a = std::make_shared<AbButton>(mTheme, "A", mHistory.ActiveSlot() == Slot::A);
    a->onClick = [this] { SetChainSlot(Slot::A); };
    auto b = std::make_shared<AbButton>(mTheme, "B", mHistory.ActiveSlot() == Slot::B);
    b->onClick = [this] { SetChainSlot(Slot::B); };
    a->Enabled(seeded);
    b->Enabled(seeded);
    auto ab = Over(PadXY(2, 2, Row({a, HGap(2), b})), el::share(Surface(mTheme.Bar(), mTheme.ModalRule(), 6.0f)));
    auto copy = ToolButton(mTheme, mIcons, "ui-swap", [this] { CopyChainSlot(); }, key, 15.0f);
    copy->Disabled(!seeded);

    if (mWide)
    {
        for (auto* b : {undo.get(), redo.get(), copy.get()})
        {
            b->Styled(IconButton::Look::Footer);
        }
    }

    // Each says what it would do: the edit undone or redone, a chain's edits, which way the copy goes.
    using Tip = std::string;
    const auto undoTip = [this]() -> Tip {
        const auto edit = mHistory.UndoLabel();
        return edit.empty() ? Tr("app.nothingToUndoCtrlZ") : Tr("effects.undoCtrlZ", {{"label", edit}});
    };
    const auto redoTip = [this]() -> Tip {
        const auto edit = mHistory.RedoLabel();
        return edit.empty() ? Tr("app.nothingToRedoCtrlShift") : Tr("effects.redoCtrlShiftZ", {{"label", edit}});
    };
    const auto slotTip = [this](Slot slot) -> Tip {
        return Tr("effects.chain", {{"slotId", slot == Slot::A ? "A" : "B"},
                                    {"slotId2", Tr("effects.editCount", {{"count", mHistory.EditCount(slot)}})}});
    };
    const auto copyTip = [this]() -> Tip {
        return mHistory.ActiveSlot() == Slot::A ? Tr("app.copyChainAToB") : Tr("app.copyChainBToA");
    };
    const auto setTip = [](Focusable& w, const Tip& tip) { w.Tooltip(tip); };
    mLive.Bind(undo, undoTip, setTip);
    mLive.Bind(redo, redoTip, setTip);
    mLive.Bind(copy, copyTip, setTip);
    mLive.Bind(a, [slotTip] { return slotTip(Slot::A); }, setTip);
    mLive.Bind(b, [slotTip] { return slotTip(Slot::B); }, setTip);

    // The footer is rebuilt when the history moves; the Options sheet is not, so its copies follow
    // through bindings.
    mLive.Bind(undo, [this] { return mHistory.CanUndo(); }, [](IconButton& w, bool can) { w.Disabled(!can); });
    mLive.Bind(redo, [this] { return mHistory.CanRedo(); }, [](IconButton& w, bool can) { w.Disabled(!can); });
    mLive.Bind(copy, [this] { return mHistory.IsSeeded(); }, [](IconButton& w, bool can) { w.Disabled(!can); });
    auto bindHalf = [this](const std::shared_ptr<AbButton>& half, Slot slot) {
        mLive.Bind(
            half, [this, slot] { return std::make_pair(mHistory.IsSeeded(), mHistory.ActiveSlot() == slot); },
            [](AbButton& w, std::pair<bool, bool> key) {
                w.Enabled(key.first);
                w.Active(key.second);
            });
    };
    bindHalf(a, Slot::A);
    bindHalf(b, Slot::B);

    if (metrics::Touch())
    {
        // Each half is hit over 40 px, its face drawn against the other's in the middle, in the
        // pair's box as ever.
        a->FaceAt(1.0f);
        b->FaceAt(0.0f);
        auto box = el::share(Surface(mTheme.Bar(), mTheme.ModalRule(), 6.0f));
        auto pair = Over(Tight({a, HGap(2), b}), Centred(FixedWidth(54, FixedHeight(25, box))));
        return Tight({undo, redo, pair, copy});
    }

    // The A/B pair (.footer-ab-toggle): 28 tall, its halves 24 wide.
    return Tight({undo, HGap(2), redo, HGap(6), FixedWidth(54, FixedHeight(28, ab)), HGap(4), copy});
}

Ptr Shell::BuildTransport()
{
    if (mWide)
    {
        return BuildWideFooter();
    }

    // The compact footer keeps the everyday tools in reach rather than behind Options, in the full
    // footer's order: the demo clip and its play button at the left, then the setlists and Rec,
    // then the tempo and the metronome, then Options for the rest. The chain's history and A/B
    // are in Options; the setlists, the tuner and the looper are on the rail, and the stacked
    // frame, which has no rail, keeps the setlists here.
    const float width = StageWidth();
    auto options = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    options->Size(64, 26).Label(Tr("app.options"), 10.0f);
    options->Tooltip(Tr("app.tipOptions"));
    options->onClick = [this, o = options.get()] { OpenOptions(o->Bounds()); };

    // Touch sizes: the buttons are hit over 44 px, which spaces them, and the demo clip needs a
    // wider footer to grow.
    const bool touch = metrics::Touch();
    const float gap = touch ? 0.0f : 4.0f;
    auto divider = [this, touch] {
        const float inset = touch ? 8.0f : 4.0f;
        return Pad(6, inset, 6, inset,
                   FixedWidth(1, Fill(mTheme.Text().opacity(0.08f), std::make_shared<el::element>())));
    };

    const bool narrow = TwoLineBar();
    auto rec = BuildRecordButton(26.0f);
    float clipWidth = width >= (touch ? 820.0f : 720.0f) ? 150.0f : 112.0f;
    bool tempo = true;

    // An upright phone leaves the metronome's buttons to Options, then its clip narrows, and then the
    // tempo goes too (docs/ui-spec/shell.md, "Compact footer").
    if (narrow)
    {
        const float room = width - 98.0f - metrics::Hit(26.0f) * (rec ? 3.0f : 2.0f);
        tempo = room >= 128.0f;
        clipWidth = std::clamp(room - (tempo ? 64.0f : 0.0f), 64.0f, 112.0f);
    }

    std::vector<Ptr> row{HGap(8), BuildDemoControls(clipWidth)};
    std::vector<Ptr> tools;

    if (mStack)
    {
        auto pads = ToolButton(mTheme, mIcons, "ui-pads", [this] { TogglePads(); }, 26.0f, 16.0f);
        pads->Lit(mPage == Page::Pads).AccessName(Tr("app.perform"));
        pads->Tooltip(Tr("app.tipSetlists"));

        if (mPage != Page::Pads)
        {
            pads->Ink(mTheme.TextSecondary());
        }

        tools.push_back(pads);
    }

    if (rec)
    {
        if (!tools.empty())
        {
            tools.push_back(HGap(gap));
        }

        tools.push_back(rec);
    }

    if (!tools.empty())
    {
        if (!narrow)
        {
            row.push_back(divider());
        }

        row.insert(row.end(), tools.begin(), tools.end());
    }

    row.push_back(Stretch());

    if (tempo)
    {
        row.push_back(BuildTempoControls(false, narrow));
    }

    row.push_back(narrow ? HGap(2) : divider());
    row.push_back(options);
    row.push_back(HGap(8));
    return FixedHeight(metrics::FooterHeight(),
                       Dressed(mTheme, mTheme.Footer(), &Backdrops::footer, PadXY(0, touch ? 0 : 3, Row(row))));
}

void Shell::OpenOptions(el::rect anchor)
{
    auto& commands = mSession.Commands();

    // The chain's history and A/B (the bar has the demo clip in their place), and the demo's repeat.
    // It changes in place, through a binding, as TAP and the metronome's switch do.
    const auto repeating = [this] { return mDemoRepeat; };
    auto loop = ToolButton(mTheme, mIcons, "ui-loop", [this] { SetDemoRepeat(!mDemoRepeat); }, 28.0f, 15.0f);
    loop->Label(Tr("app.repeatDemo"), 11.0f).AccessName(Tr("app.repeatDemo"));
    mLive.Bind(loop, repeating,
               [this](IconButton& b, bool on) { b.Lit(on).Ink(on ? mTheme.Accent() : mTheme.TextSecondary()); });

    // The tools: setlists (unless the rail has them), tuner, input and output, mute.
    auto tuner = ToolButton(
        mTheme, mIcons, "ui-tuner",
        [this] {
            CloseOverlay();
            TunerFromNav();
        },
        28.0f, 16.0f);
    tuner->onMenu = [this](el::point at) {
        if (const auto target = guitarfx::uiclient::RegistryLearnTarget(mState.automation, "global.tuner"))
        {
            OpenMidiLearnMenu(*target, at);
        }
    };
    auto midi = ToolButton(
        mTheme, mIcons, "ui-midi",
        [this] { // MIDI & Automation
            CloseOverlay();
            OpenMidiAutomation();
        },
        28.0f, 16.0f);
    auto io = ToolButton(
        mTheme, mIcons, "ui-io",
        [this] {
            CloseOverlay();
            OpenControls();
        },
        28.0f, 16.0f);
    io->AccessName(Tr("common.controls"));
    const bool muted = mState.outputMuted;
    auto mute = ToolButton(
        mTheme, mIcons, muted ? "ui-mute" : "ui-speaker",
        [&commands, muted, this] {
            commands.SetOutputMuted(!muted);
            CloseOverlay();
        },
        28.0f, 16.0f);
    mute->Lit(muted);

    // The metronome: its tempo, TAP (as the full footer's), the full controls, on and off. TAP and
    // the transport leave the sheet open and change in place, through bindings rather than a
    // rebuild of the sheet from a click inside it; only the Metronome dialog closes it.
    auto tempo = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
    // A set width, so a tempo of more figures needs no new layout.
    tempo->Colour(mTheme.Text());
    mLive.Bind(
        tempo, [this] { return mState.metronome.bpm; },
        [](Text& t, double value) {
            char bpm[32];
            std::snprintf(bpm, sizeof(bpm), "%.0f BPM", std::round(value));
            t.Set(bpm);
        });
    auto tap = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    tap->Size(44, 28).Label(Tr("common.tap"), 10.0f).Ink(mTheme.TextSecondary());
    tap->AccessName(Tr("app.tapTempo"));
    tap->Tooltip(Tr("app.tipTapTempo"));
    tap->onClick = [this] { TapTempo(); };
    auto metronome = ToolButton(
        mTheme, mIcons, "ui-metronome",
        [this] {
            CloseOverlay();
            OpenMetronome();
        },
        28.0f, 16.0f);
    auto tick = ToolButton(
        mTheme, mIcons, "ui-play", [&commands, this] { commands.SetMetronomeEnabled(!mState.metronome.enabled); },
        28.0f, 13.0f);
    mLive.Bind(
        tick, [this] { return mState.metronome.enabled; },
        [](IconButton& b, bool ticking) {
            b.Icon(ticking ? "ui-stop" : "ui-play").Lit(ticking);
            b.AccessName(ticking ? Tr("common.stopMetronome") : Tr("common.startMetronome"));
        });

    // The theme.
    auto themeButton = BuildThemeButton();

    // The layout: automatic (compact at or below 980 x 620), or one of them always; and the zoom.
    const auto densityLabel = [](const std::string& d) {
        return d == "full" ? Tr("common.full") : d == "compact" ? Tr("common.compact") : Tr("common.autoLayout");
    };
    auto densityButton = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    densityButton->Tooltip(Tr("app.layoutDensity"));
    densityButton->Size(110, 28)
        .Label(densityLabel(StringSetting(mState.appSettings, kDensitySetting, "auto")), 11.0f)
        .Caret(true);
    mLive.Bind(
        densityButton, [this] { return StringSetting(mState.appSettings, kDensitySetting, "auto"); },
        [densityLabel](IconButton& b, const std::string& d) { b.Label(densityLabel(d), 11.0f); });
    densityButton->onClick = [this, d = densityButton.get()] {
        const auto cur = StringSetting(mState.appSettings, kDensitySetting, "auto");
        std::vector<MenuItem> items;

        static constexpr std::pair<const char*, const char*> kChoices[] = {
            {"auto", "common.autoLayout"}, {"compact", "common.compact"}, {"full", "common.full"}};

        for (const auto& choice : kChoices)
        {
            const std::string id = choice.first;
            items.push_back({Tr(choice.second), cur == id, false,
                             [this, id] { mSession.Commands().SetSetting(kDensitySetting, id); }});
        }

        OpenDropdown(d->Bounds(), std::move(items), 150.0f);
    };
    // The zoom, and the choice between this UI and the web one, are in the theme's flyout, as
    // the web UI's.
    std::vector<Ptr> viewRow{themeButton, HGap(8), densityButton};

    viewRow.push_back(Stretch());

    // Touch sizes: 40 px rows, and the touch sizes' own choice under the view's (no room in it).
    const bool touch = metrics::Touch();
    const float rowHeight = touch ? 40.0f : 28.0f;
    const float space = touch ? 0.0f : 10.0f;
    auto rule = [this] { return FixedHeight(1, Fill(mTheme.Text().opacity(0.07f), std::make_shared<el::element>())); };
    std::vector<Ptr> tempoRow{HGap(8), FixedWidth(72, tempo), HGap(6)};

    // In a DAW the project sets the tempo, so there is none to tap.
    if (mState.environment.standalone)
    {
        tempoRow.insert(tempoRow.end(), {tap, HGap(space)});
    }

    tempoRow.insert(tempoRow.end(), {metronome, HGap(touch ? 0 : 6), tick, Stretch()});
    std::vector<Ptr> toolRow;

    if (mStack)
    {
        auto pads = ToolButton(
            mTheme, mIcons, "ui-pads",
            [this] {
                CloseOverlay();
                ShowPage(Page::Pads);
            },
            28.0f, 16.0f);
        toolRow.insert(toolRow.end(), {pads, HGap(space)});
    }

    toolRow.insert(toolRow.end(), {tuner, HGap(space), midi, HGap(space), io, HGap(space), mute, Stretch()});
    std::vector<Ptr> rows{FixedHeight(rowHeight, Row({BuildHistoryControls(), Stretch(), loop})),
                          VGap(8),
                          rule(),
                          VGap(8),
                          FixedHeight(rowHeight, Row(toolRow)),
                          VGap(8),
                          rule(),
                          VGap(8),
                          FixedHeight(rowHeight, Row(tempoRow)),
                          VGap(8),
                          rule(),
                          VGap(8),
                          FixedHeight(rowHeight, Row(viewRow))};

    if (touch)
    {
        rows.insert(rows.end(), {VGap(8), FixedHeight(rowHeight, Row({TouchControlsButton(), Stretch()}))});
    }

    ShowPopover(Pad(10, 10, 10, 10, Col(rows)), anchor, std::min(350.0f, ViewSize().x - 16.0f),
                touch ? 20.0f + 5.0f * 40.0f + 3.0f * 17.0f + 8.0f : 190.0f, true);
    // Noted, so a theme chosen in the flyout over it redraws it in the theme's colours.
    mOptionsAnchor = anchor;
    mOptionsOpen = true;
    mOnOverlayClosed = [this] { mOptionsOpen = false; };
}

std::shared_ptr<IconButton> Shell::TouchControlsButton()
{
    // Touch sizes: as the device is (TouchFirst), or on or off whatever it is.
    const auto touchLabel = [](const std::string& t) {
        return t == "on" ? Tr("app.touchSizesOn") : t == "off" ? Tr("app.touchSizesOff") : Tr("app.touchSizesAuto");
    };
    auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    button->Size(150, 28)
        .Label(touchLabel(StringSetting(mState.appSettings, kTouchControlsSetting, "auto")), 11.0f)
        .Caret(true);
    mLive.Bind(
        button, [this] { return StringSetting(mState.appSettings, kTouchControlsSetting, "auto"); },
        [touchLabel](IconButton& b, const std::string& t) { b.Label(touchLabel(t), 11.0f); });
    button->onClick = [this, b = button.get()] {
        const auto cur = StringSetting(mState.appSettings, kTouchControlsSetting, "auto");
        std::vector<MenuItem> items;

        static constexpr std::pair<const char*, const char*> kChoices[] = {
            {"auto", "app.autoTouchScreens"}, {"on", "common.on2"}, {"off", "common.off"}};

        for (const auto& choice : kChoices)
        {
            const std::string id = choice.first;
            items.push_back({Tr(choice.second), cur == id, false,
                             [this, id] { mSession.Commands().SetSetting(kTouchControlsSetting, id); }});
        }

        OpenDropdown(b->Bounds(), std::move(items), 190.0f);
    };
    return button;
}
} // namespace nanoq::ui
