// The Performance tab, as the web UI's (performancePads.ts, setlistPads, performance-rows.css). In
// one line, the setlist: step to the one before or after it, rename it, add one, and the PADS picker
// for how many of its presets show (4, 6 or 8; performancePads.padCount, shared with the web UI).
// Under it its pads, then a stomp for each effect in the chain playing, then the preset's scenes
// when it has several: the setlist picks the preset, the stomps switch its effects and the scenes
// pick its version. They share the height there is, so nothing scrolls. A tap on a pad plays its
// preset, and on an empty one puts the preset playing on it, with Undo in the message; a full pad's
// save button, held, replaces its preset with the one playing, asking first. A pad dragged onto
// another trades presets with it.
// With the Effects Performance Pads feature on, the mode switch also offers Effects, the pads
// toggling nodes of the preset playing instead (EffectPadsView.cpp). In the full layout the pads
// take the editor's place under the chain; in the compact one they are the Setlist page.

#include "ui/dialogs/DialogChrome.h"
#include "ui/performance/LivePads.h"
#include "ui/performance/PadWidgets.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using namespace pad_widgets;

namespace
{
/// The bar's square buttons, and the space between them.
constexpr float kBarButton = 32.0f;
constexpr float kBarGap = 6.0f;
/// The Setlist / Effects switch with the space before it (BuildPadModeSwitch).
constexpr float kModeRoom = 12.0f + 128.0f;

std::shared_ptr<IconButton> BarButton(const Theme& theme, Icons& icons, const char* icon, std::string name,
                                      std::function<void()> act)
{
    auto b = std::make_shared<IconButton>(theme, icons, icon, IconButton::Look::Edged);
    b->Size(kBarButton, kBarButton).IconSize(14);
    b->AccessName(std::move(name));
    b->onClick = std::move(act);
    return b;
}
} // namespace

Ptr Shell::BuildPadsView()
{
    const int padCount = PerformancePadCount(mState);
    auto modeSwitch = BuildPadModeSwitch(); // first: it may put the pads back on the setlist
    const bool effects = EffectsPadModeActive(mState);

    // ── The bar (.performance-pad-header): the setlist in the middle | the mode, Edit, Add, options ──
    std::vector<Ptr> header = effects ? std::vector<Ptr>{Stretch()} : BuildSetlistBar(modeSwitch != nullptr);

    if (modeSwitch != nullptr)
    {
        header.push_back(HGap(12));
        header.push_back(modeSwitch);
    }

    if (!effects && mPadsEditingId.empty())
    {
        for (auto& action : BuildSetlistActions())
        {
            header.push_back(HGap(kBarGap));
            header.push_back(Middle(std::move(action)));
        }
    }

    // What is set once and then left alone: how many pads a setlist shows. Not while the name is typed.
    if (effects || mPadsEditingId.empty())
    {
        auto options = std::make_shared<IconButton>(mTheme, mIcons, "ui-more", IconButton::Look::Edged);
        options->Size(32, 32).IconSize(14);
        options->AccessName(Tr("common.options"));
        options->onClick = [this, padCount, weak = std::weak_ptr<IconButton>(options)] {
            const auto button = weak.lock();

            if (!button)
            {
                return;
            }

            std::vector<MenuItem> items{{Tr("setlist.padsPerBank"), false, true}};

            for (const int n : {4, 6, 8})
            {
                items.push_back({std::to_string(n), n == padCount, false, [this, n] {
                                     mSession.Commands().SetSetting(kPerformancePadCountSetting, n);
                                     Mark(kPage);
                                 }});
            }

            const float width = 170.0f;
            auto anchor = button->Bounds();
            anchor.left = anchor.right - width;
            OpenDropdown(anchor, std::move(items), width);
        };
        header.push_back(HGap(kBarGap));
        header.push_back(Middle(options));
    }

    // A short stage tightens the spacing, as the web UI's max-height: 760px.
    const bool short_ = StageHeight() < 560.0f;
    const float gap = short_ ? 8.0f : 10.0f;
    const float edge = mWide ? 12.0f : 8.0f;

    if (effects)
    {
        const float window = ViewSize().x;
        // Six or eight go two across in a window 920 wide or less and one across at 560 or less.
        const int columns = padCount == 4 ? 2 : window <= 560.0f ? 1 : window <= 920.0f ? 2 : padCount / 2;
        return Dressed(mTheme, mTheme.Background(), &Backdrops::main,
                       Pad(edge, Col({FixedHeight(32, Row(header)), VGap(gap), BuildEffectPadsBody(columns, short_)})));
    }

    Ptr stage;

    if (ActiveSetlist(mState) != nullptr)
    {
        stage = std::make_shared<PadStage>(BuildSetlistPads(false), BuildStomps(), BuildScenePads(), gap);
    }
    else
    {
        stage = EmptyState(Tr("setlist.noSetlistSelected"), Tr("setlist.createASetlistInThe"));
    }

    return Dressed(mTheme, mTheme.Background(), &Backdrops::main,
                   Pad(edge, Col({FixedHeight(32, Row(header)), VGap(gap), stage})));
}

std::vector<Ptr> Shell::BuildStomps()
{
    std::vector<Ptr> pads;

    for (const auto& stomp : ActiveStomps(mState))
    {
        const auto* effect = mState.activePreset->graph.FindNode(stomp.nodeId);

        if (effect == nullptr)
        {
            continue;
        }

        const auto name = NodeDisplayName(mState, *effect);
        auto pad = std::make_shared<StompPedal>(mTheme, mIcons, name, mPresentation.CategoryIcon(stomp.type),
                                                Theme::Argb(mPresentation.CategoryColour(stomp.type)), stomp.on);
        pad->hint = name + ": " + (stomp.on ? Tr("common.on2") : Tr("common.off"));
        pad->onClick = [this, stomp] { mSession.Commands().SetNodeBypassed(stomp.nodeId, stomp.on); };
        pad->onMenu = [this, id = stomp.nodeId](el::point at) {
            if (const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(id) : nullptr)
            {
                OpenNodeBypassMidiMenu(*node, at);
            }
        };
        pads.push_back(pad);
    }

    return pads;
}

std::vector<Ptr> Shell::BuildScenePads()
{
    std::vector<Ptr> pads;

    // A preset with one scene has nothing to switch between.
    if (!mState.activePreset || mState.activePreset->scenes.size() < 2)
    {
        return pads;
    }

    for (const auto& scene : mState.activePreset->scenes)
    {
        const std::string untitled = Tr("common.scene", {{"index", pads.size() + 1}});
        const bool titled = !scene.title.empty() && scene.title != untitled;
        auto pad = std::make_shared<ScenePad>(mTheme, titled ? std::to_string(pads.size() + 1) : std::string(),
                                              titled ? scene.title : untitled, scene.id == mState.activeSceneId);
        pad->onClick = [this, id = scene.id] { mSession.Commands().SelectScene(id); };
        pads.push_back(pad);
    }

    return pads;
}

std::vector<Ptr> Shell::BuildSetlistBar(bool withMode)
{
    SettleBankEditor();
    const Setlist* setlist = ActiveSetlist(mState);

    if (setlist != nullptr && mPadsEditingId == setlist->id)
    {
        const auto editor = BuildBankEditor(*setlist, 11.0f);
        return {Stretch(FixedHeight(32, editor.field)),
                HGap(6),
                Middle(editor.save),
                HGap(6),
                Middle(editor.cancel),
                HGap(6),
                Middle(editor.remove)};
    }

    const auto learn = [this](const char* target) {
        return [this, target](el::point at) {
            if (const auto found = guitarfx::uiclient::RegistryLearnTarget(mState.automation, target))
            {
                OpenMidiLearnMenu(*found, at);
            }
        };
    };
    const auto at =
        std::find_if(mState.setlists.begin(), mState.setlists.end(), [&](const auto& s) { return &s == setlist; });
    const auto step = [&](bool up) {
        const bool can =
            setlist != nullptr && (up ? std::next(at) != mState.setlists.end() : at != mState.setlists.begin());
        const auto* target = !can ? nullptr : up ? &*std::next(at) : &*std::prev(at);
        const std::string name = can ? target->name : std::string(up ? Tr("setlist.last") : Tr("setlist.first"));
        auto b = BarButton(mTheme, mIcons, up ? "ui-triangle-up" : "ui-triangle-down",
                           std::string(up ? Tr("setlist.nextBank") : Tr("setlist.previousBank")) + ": " + name,
                           [this, id = can ? target->id : std::string()] {
                               if (!id.empty())
                               {
                                   mSession.Commands().SelectSetlist(id);
                               }
                           });
        b->Disabled(!can);
        b->onMenu = learn(up ? "setlist.bankUp" : "setlist.bankDown");
        return Middle(b);
    };

    auto name = std::make_shared<SetlistName>(
        mTheme, setlist != nullptr ? setlist->name : std::string(Tr("setlist.noSetlistSelected")));
    name->onMenu = learn("setlist.bankSelect");

    // As much room at the left as the buttons take at the right, so the setlist is in the middle of
    // the line. The name comes first: that room goes before the name is cut short.
    const float actions = static_cast<float>(setlist != nullptr ? 3 : 2);
    const float right = actions * (kBarGap + kBarButton) + (withMode ? kModeRoom : 0.0f);
    return {Stretch(WidthRange(0.0f, right, std::make_shared<el::element>()), 10.0),
            Stretch(nullptr, 0.01),
            step(false),
            HGap(kBarGap),
            step(true),
            HGap(kBarGap),
            Stretch(name, 1000.0),
            Stretch(nullptr, 0.01)};
}

std::vector<Ptr> Shell::BuildSetlistActions()
{
    std::vector<Ptr> actions;

    if (const Setlist* setlist = ActiveSetlist(mState))
    {
        actions.push_back(BarButton(mTheme, mIcons, "ui-pencil", Tr("setlist.editBank"), [this, id = setlist->id] {
            mPadsEditingId = id;
            mPadsNameBox.reset();
            Mark(kPage);
        }));
    }

    actions.push_back(BarButton(mTheme, mIcons, "ui-plus", Tr("setlist.addBank"), [this] { AddSetlistBank(); }));
    return actions;
}

void Shell::AddSetlistBank()
{
    // Bank N, the next free number; it opens in its editor once the engine has made it. Asked
    // for by its id: one the engine refused never comes, and the bank stepped to next is not it.
    const int bank = NextSetlistBank(mState.setlists);
    const auto id = guitarfx::uiclient::layout_edit::NewId("setlist");
    mPadsEditAfterCreate = id;
    mSession.Commands().CreateSetlist(Tr("common.bank", {{"bank", bank}}), bank, id);
}

void Shell::SettleBankEditor()
{
    const Setlist* setlist = ActiveSetlist(mState);

    // A bank just added opens in its editor once the engine has made it.
    if (mPadsEditAfterCreate && setlist != nullptr && setlist->id == *mPadsEditAfterCreate)
    {
        mPadsEditAfterCreate.reset();
        mPadsEditingId = setlist->id;
        mPadsNameBox.reset();
    }

    if (!mPadsEditingId.empty() && (setlist == nullptr || setlist->id != mPadsEditingId))
    {
        mPadsEditingId.clear();
        mPadsNameBox.reset();
    }
}

Shell::BankEditor Shell::BuildBankEditor(const Setlist& setlist, float textSize)
{
    const std::string id = setlist.id;
    const std::optional<int> bank = setlist.bank;
    auto commitRename = [this, id, bank] {
        auto name = mPadsNameBox ? mPadsNameBox->get_utf8() : std::string();
        const auto first = name.find_first_not_of(" \t");

        // A blank name is refused and the editor stays open (updateActiveSetlistDetails).
        if (first == std::string::npos)
        {
            ShowToast(Tr("setlist.setlistNameRequired"), Tr("setlist.enterASetlistName"), true);
            return;
        }

        name = name.substr(first, name.find_last_not_of(" \t") - first + 1);
        // The bank keeps its number; one without takes the next free (saveEditedSetlist).
        std::vector<Setlist> others;

        for (const auto& s : mState.setlists)
        {
            if (s.id != id)
            {
                others.push_back(s);
            }
        }

        mSession.Commands().UpdateSetlist(id, name, bank ? *bank : NextSetlistBank(others));
        mPadsEditingId.clear();
        mPadsNameBox.reset();
        Mark(kPage);
    };
    auto cancelRename = [this] {
        mPadsEditingId.clear();
        mPadsNameBox.reset();
        Mark(kPage);
    };

    // The bank's editor (.performance-bank-editor): its name, then Save, Cancel and Delete.
    if (!mPadsNameBox)
    {
        auto [element, box] = el::input_box(Tr("setlist.bankName"), Font(Weight::Regular), 1.0f);
        mPadsNameBox = box;
        mPadsNameElement = el::share(std::move(element));
        mPadsNameBox->set_text(setlist.name);
        mSession.View().post(
            [this, alive = std::weak_ptr<bool>(mAlive), weakBox = std::weak_ptr<el::basic_input_box>(box)] {
                if (const auto input = weakBox.lock(); input && alive.lock())
                {
                    FocusInView(mSession.View(), *input);
                }
            });
    }

    mPadsNameBox->on_enter = [commitRename](std::string_view) {
        commitRename();
        return true;
    };
    mPadsNameBox->on_escape = cancelRename;

    auto saveEdit = std::make_shared<Button>(mTheme, Tr("common.save"), commitRename, Button::Style::Primary);
    auto cancel = std::make_shared<Button>(mTheme, Tr("common.cancel"), cancelRename, Button::Style::Plain);
    auto remove = std::make_shared<Button>(
        mTheme, Tr("common.delete"),
        [this, id, name = setlist.name] {
            OpenDelete(Tr("setlist.deleteSetlist"), Tr("common.deleteThisCannotBeUndone", {{"riffTitle", name}}),
                       [this, id] {
                           mSession.Commands().DeleteSetlist(id);
                           mPadsEditingId.clear();
                           mPadsNameBox.reset();
                           Mark(kPage);
                       });
        },
        Button::Style::Plain);

    for (auto* b : {saveEdit.get(), cancel.get(), remove.get()})
    {
        b->TextSize(textSize).MinWidth(56).Height(32);
    }

    auto field =
        Over(PadXY(10, 0, Middle(mPadsNameElement)), el::share(Surface(mTheme.Input(), mTheme.BorderStrong(), 8.0f)));
    return {field, saveEdit, cancel, remove};
}

Ptr Shell::BuildSetlistBankStrip()
{
    SettleBankEditor();
    const Setlist* setlist = ActiveSetlist(mState);

    // The editor takes the whole width: its buttons do not fit between the steps.
    if (setlist != nullptr && mPadsEditingId == setlist->id)
    {
        const auto editor = BuildBankEditor(*setlist, 11.0f);
        auto label = std::make_shared<Text>(mTheme, TrUpper("common.name"), 11.0f, Weight::SemiBold);
        label->Colour(mTheme.TextSecondary());
        return Over(
            Pad(17, 14, 17, 12,
                Col({FixedHeight(16, label), VGap(6), FixedHeight(40, editor.field), VGap(10),
                     FixedHeight(32, Row({Stretch(), editor.save, HGap(8), editor.cancel, HGap(8), editor.remove}))})),
            el::share(Surface(mTheme.Card(), mTheme.Card(), kPadRadius)));
    }

    const int setlistCount = static_cast<int>(mState.setlists.size());
    int activeIndex = -1;

    for (std::size_t i = 0; i < mState.setlists.size(); ++i)
    {
        if (setlist == &mState.setlists[i])
        {
            activeIndex = static_cast<int>(i);
        }
    }

    const auto step = [this, setlistCount](int to, bool up, const char* end) {
        const bool can = to >= 0 && to < setlistCount;
        auto b = std::make_shared<BankStep>(
            mTheme, up, can ? mState.setlists[static_cast<std::size_t>(to)].name : std::string(end));
        b->Enabled(can);
        // Learnable at either end too: a footswitch steps whichever setlist is next.
        b->onMenu = [this, up](el::point at) {
            if (const auto target = guitarfx::uiclient::RegistryLearnTarget(mState.automation,
                                                                            up ? "setlist.bankUp" : "setlist.bankDown"))
            {
                OpenMidiLearnMenu(*target, at);
            }
        };

        if (can)
        {
            b->onClick = [this, id = mState.setlists[static_cast<std::size_t>(to)].id] {
                mPadsEditingId.clear();
                mSession.Commands().SelectSetlist(id);
            };
        }

        return FixedWidth(Phone() ? 34.0f : 44.0f, b);
    };

    std::shared_ptr<BankCurrent> current;

    if (setlist != nullptr)
    {
        const auto filled = static_cast<int>(std::count_if(setlist->presetIds.begin(), setlist->presetIds.end(),
                                                           [](const std::string& id) { return !id.empty(); }));
        current =
            std::make_shared<BankCurrent>(mTheme, SetlistBankLabel(setlist), setlist->name,
                                          filled > 0 ? std::to_string(filled) + (filled == 1 ? " preset" : " presets")
                                                     : std::string(Tr("setlist.dragPresetsOntoThePads")),
                                          true);
        current->onEdit = [this, id = setlist->id] {
            mPadsEditingId = id;
            mPadsNameBox.reset();
            Mark(kPage);
        };
    }
    else
    {
        current = std::make_shared<BankCurrent>(mTheme, Tr("common.setlist"), Tr("setlist.noSetlistSelected"),
                                                Tr("setlist.createABankToStart"), false);
    }

    current->compact = true;
    current->brief = Phone();
    // Bank select: a controller's value picks the setlist by number.
    current->onMenu = [this](el::point at) {
        if (const auto target = guitarfx::uiclient::RegistryLearnTarget(mState.automation, "setlist.bankSelect"))
        {
            OpenMidiLearnMenu(*target, at);
        }
    };
    return Row({step(activeIndex - 1, false, Tr("setlist.first")), HGap(8), Stretch(current, 1.0), HGap(8),
                step(activeIndex < 0 ? -1 : activeIndex + 1, true, Tr("setlist.last"))});
}

std::vector<Ptr> Shell::BuildSetlistPads(bool builder)
{
    std::vector<Ptr> pads;
    const Setlist* setlist = ActiveSetlist(mState);

    if (setlist == nullptr)
    {
        return pads;
    }

    const int padCount = PerformancePadCount(mState);
    const int cursor = mState.setlistCursor;
    const auto* toAdd = PresetForEmptyPad(mState);
    const std::string id = setlist->id;

    for (int index = 0; index < padCount; ++index)
    {
        const std::string presetId = index < static_cast<int>(setlist->presetIds.size())
                                         ? setlist->presetIds[static_cast<std::size_t>(index)]
                                         : std::string();
        const auto* summary = presetId.empty() ? nullptr : mState.FindPresetSummary(presetId);
        const auto state = presetId.empty()  ? PerformancePad::State::Empty
                           : index == cursor ? PerformancePad::State::Current
                                             : PerformancePad::State::Loadable;
        const std::string name = summary != nullptr ? summary->name : presetId;
        auto pad = std::make_shared<PerformancePad>(mTheme, mIcons, index + 1, name, state);
        pad->compact = builder;

        if (!presetId.empty())
        {
            pad->onClick = [this, index] { SelectSetlistSlot(index); };
        }
        else
        {
            pad->onClick = [this, index] { FillEmptyPad(index); };

            if (toAdd != nullptr)
            {
                pad->addHint = Tr("setlist.pressToAdd", {{"preset", toAdd->name}});
            }
        }

        if (builder)
        {
            // The × asks nothing: it is a press on this one pad (setlistBuilder.ts).
            pad->onClear = [this, index] { ClearSetlistPad(index, false); };
        }
        else
        {
            // Held, the save button assigns; tapped, it says so and plays the pad's
            // preset (performancePads.ts handleAssignPointerUp).
            pad->onAssign = [this, index] { AssignSetlistPad(index); };
            pad->onSaveTap = [this, index, filled = !presetId.empty()] {
                if (filled)
                {
                    SelectSetlistSlot(index);
                }

                ShowToast(Tr("setlist.holdToAssign"), Tr("setlist.pressAndHoldTheSave"), false);
            };
        }

        pad->onMenu = [this, id, index, presetId](el::point at) {
            std::vector<MenuItem> items;

            if (!mState.activePresetId.empty())
            {
                items.push_back(
                    {Tr("setlist.applyCurrentPresetHere"), false, false, [this, index] { AssignSetlistPad(index); }});
            }

            if (!presetId.empty())
            {
                items.push_back({Tr("setlist.clearThisPad"), false, false, [this, index] { ClearSetlistPad(index); }});
            }

            // Pad N calls up the setlist's Nth preset, whichever setlist is active.
            if (guitarfx::uiclient::SetlistPadLearnTarget(mState.automation, index))
            {
                items.push_back({Tr("common.midiLearn"), false, false, [this, index, at] {
                                     if (const auto target =
                                             guitarfx::uiclient::SetlistPadLearnTarget(mState.automation, index))
                                     {
                                         OpenMidiLearnMenu(*target, at);
                                     }
                                 }});
            }

            if (!items.empty())
            {
                OpenMenu(Tr("common.pad", {{"index", index + 1}}), std::move(items));
            }
        };

        // A preset dragged here goes on this pad (setlistPadDrop.ts). A pad is dragged too: in the
        // builder onto another to move it (moveSetlistPad), on the Performance tab to trade
        // presets with it (swapSetlistPads).
        DropSpot spot;
        spot.kind = DropSpot::Kind::Pad;
        spot.id = id;
        spot.index = index;
        Ptr cell = pad;

        if (!presetId.empty())
        {
            LibraryDrag drag;
            drag.what = builder ? LibraryDrag::What::SetlistSlot : LibraryDrag::What::PerformPad;
            drag.id = id;
            drag.name = name;
            drag.index = index;
            cell = LibraryDragSource(std::move(drag), cell);
        }

        pads.push_back(DropTarget(std::move(spot), cell));
    }

    return pads;
}

void Shell::FillEmptyPad(int index)
{
    const Setlist* setlist = ActiveSetlist(mState);
    const auto* preset = PresetForEmptyPad(mState);

    if (setlist == nullptr)
    {
        return;
    }

    if (preset == nullptr)
    {
        ShowToast(Tr("setlist.saveAPresetThenPress"), {}, false);
        return;
    }

    mSession.Commands().SetSetlistSlot(setlist->id, index, preset->id);
    ShowToast(Tr("setlist.pad", {{"draftPadIndex", index + 1}, {"label", preset->name}}), {}, false,
              {Tr("common.undo"), [this, id = setlist->id, index, presetId = preset->id] {
                   // Another bank is on show, or the pad has been given something else: there is
                   // nothing of ours to undo.
                   const Setlist* current = ActiveSetlist(mState);

                   if (current != nullptr && current->id == id && index < static_cast<int>(current->presetIds.size()) &&
                       current->presetIds[static_cast<std::size_t>(index)] == presetId)
                   {
                       ClearSetlistPad(index, false);
                   }
               }});
}

void Shell::AssignSetlistPad(int index, const std::string& dropped)
{
    const Setlist* setlist = ActiveSetlist(mState);
    const std::string presetId = dropped.empty() ? mState.activePresetId : dropped;

    if (setlist == nullptr || presetId.empty())
    {
        ShowToast(Tr("setlist.noPresetPlaying"), Tr("setlist.loadAPresetToPut"), false);
        return;
    }

    const auto nameOf = [this](const std::string& id) {
        const auto* summary = mState.FindPresetSummary(id);
        return summary != nullptr ? summary->name : id;
    };
    const std::string existing =
        index < static_cast<int>(setlist->presetIds.size()) ? setlist->presetIds[static_cast<std::size_t>(index)] : "";
    const std::string pad = Tr("common.pad", {{"index", index + 1}});

    if (existing == presetId)
    {
        ShowToast(Tr("setlist.pathUnchanged"),
                  Tr("setlist.padAlreadyUses", {{"index", index + 1}, {"presetId", nameOf(presetId)}}), false);
        return;
    }

    const auto assign = [this, id = setlist->id, index, presetId, name = nameOf(presetId)] {
        mSession.Commands().SetSetlistSlot(id, index, presetId);
        ShowToast(Tr("setlist.pathSaved"), Tr("setlist.pad", {{"draftPadIndex", index + 1}, {"label", name}}), false);
    };

    if (existing.empty())
    {
        assign();
        return;
    }

    OpenConfirm(
        Tr("setlist.replaceSetlistPath"),
        Tr("setlist.replaceFromTo", {{"pad", pad}, {"existing", nameOf(existing)}, {"presetId", nameOf(presetId)}}),
        Tr("common.replace2"), assign);
}

void Shell::ClearSetlistPad(int index, bool confirm)
{
    const Setlist* setlist = ActiveSetlist(mState);

    if (setlist == nullptr || index < 0 || index >= static_cast<int>(setlist->presetIds.size()) ||
        setlist->presetIds[static_cast<std::size_t>(index)].empty())
    {
        return;
    }

    if (!confirm)
    {
        mSession.Commands().SetSetlistSlot(setlist->id, index, {});
        return;
    }

    const auto* summary = mState.FindPresetSummary(setlist->presetIds[static_cast<std::size_t>(index)]);
    OpenConfirm(
        Tr("setlist.clearPadAssignment"),
        Tr("setlist.clearPadAssignmentFor",
           {{"index", index + 1},
            {"presetId", (summary != nullptr ? summary->name : setlist->presetIds[static_cast<std::size_t>(index)])}}),
        Tr("common.clear"), [this, id = setlist->id, index] { mSession.Commands().SetSetlistSlot(id, index, {}); });
}

void Shell::MoveSetlistPad(int from, int to)
{
    // Onto a pad with a preset: the setlist's order changes, as a slot dragged in the setlist
    // editor. Onto an empty pad: it goes there and the pad it left is emptied (planPadMove).
    const Setlist* setlist = ActiveSetlist(mState);
    const auto at = [setlist](int index) {
        return setlist != nullptr && index >= 0 && index < static_cast<int>(setlist->presetIds.size())
                   ? setlist->presetIds[static_cast<std::size_t>(index)]
                   : std::string();
    };
    const std::string presetId = at(from);

    if (setlist == nullptr || from == to || to < 0 || presetId.empty())
    {
        return;
    }

    auto& commands = mSession.Commands();

    if (!at(to).empty())
    {
        commands.MoveSetlistSlot(setlist->id, from, to);
        return;
    }

    commands.SetSetlistSlot(setlist->id, to, presetId);
    commands.SetSetlistSlot(setlist->id, from, {});
}
} // namespace nanoq::ui
