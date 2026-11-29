// The performance pads, as the web UI's (performancePads.ts, performance-pads.css): the active
// setlist as large pads, one per slot, under a bank strip that steps to the setlist before and
// after it and edits this one. A tap on a pad plays its preset; its save button, held, puts the
// preset playing on it, asking first when that replaces another. Add bank makes the next setlist,
// and the PADS picker shows 4, 6 or 8 of them (performancePads.padCount, shared with the web UI).
// With the Effects Performance Pads feature on, the mode switch also offers Effects, the pads
// toggling nodes of the preset playing instead (EffectPadsView.cpp). In the full layout the pads
// take the editor's place under the chain; in the compact one they are the Setlist page.

#include "ui/dialogs/DialogChrome.h"
#include "ui/performance/PadWidgets.h"
#include "ui/shell/Shell.h"

#include "uiclient/PresetBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using namespace pad_widgets;

Ptr Shell::BuildPadsView()
{
    const Setlist* setlist = ActiveSetlist(mState);
    const int padCount = PerformancePadCount(mState);
    int activeIndex = -1;

    for (std::size_t i = 0; i < mState.setlists.size(); ++i)
    {
        if (setlist == &mState.setlists[i])
        {
            activeIndex = static_cast<int>(i);
        }
    }

    const int setlistCount = static_cast<int>(mState.setlists.size());
    auto modeSwitch = BuildPadModeSwitch(); // first: it may put the pads back on the setlist
    const bool effects = EffectsPadModeActive(mState);

    // ── The header (.performance-pad-header): Add bank at the left (the setlist's only); the mode
    // and PADS at the right ──
    std::vector<Ptr> header;

    if (!effects && (activeIndex < 0 || activeIndex == setlistCount - 1))
    {
        auto add = std::make_shared<Button>(mTheme, "Add bank", [this] { AddSetlistBank(); }, Button::Style::Plain);
        add->TextSize(11.0f).MinWidth(80);
        header.push_back(FixedWidth(80, Middle(FixedHeight(30, add))));
    }

    header.push_back(Stretch());
    header.push_back(modeSwitch);
    header.push_back(HGap(12));
    auto padsLabel = std::make_shared<Text>(mTheme, "PADS", 11.0f, Weight::SemiBold);
    padsLabel->Colour(mTheme.TextSecondary());
    header.push_back(FixedWidth(32, Middle(padsLabel)));
    header.push_back(HGap(8));
    auto count = std::make_shared<PickerField>(mTheme, mIcons);
    count->AccessName("Pads");
    count->Set(std::to_string(padCount));
    count->onClick = [this, padCount, weak = std::weak_ptr<PickerField>(count)] {
        auto field = weak.lock();

        if (!field)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const int n : {4, 6, 8})
        {
            items.push_back({std::to_string(n), n == padCount, false, [this, n] {
                                 mSession.Commands().SetSetting(kPerformancePadCountSetting, n);
                                 Mark(kPage);
                             }});
        }

        OpenDropdown(field->Bounds(), std::move(items), std::max(80.0f, field->Bounds().width()));
    };
    header.push_back(FixedWidth(56, Middle(count)));

    // ── The pads (.performance-pad-grid): two rows of four, three or two; six or eight go two
    // across in a window 920 wide or less and one across at 560 or less, as the web's media
    // queries (on the window, the web view's viewport) ──
    const float window = ViewSize().x;
    const int columns = padCount == 4 ? 2 : window <= 560.0f ? 1 : window <= 920.0f ? 2 : padCount / 2;

    // A short stage tightens the spacing and the bank strip, as the web UI's max-height: 760px
    // (a 760 px window leaves the full layout's stage about 545).
    const bool short_ = StageHeight() < 560.0f;
    const float gap = short_ ? 10.0f : 14.0f;
    const float edge = short_ ? 12.0f : 16.0f;
    std::vector<Ptr> column{FixedHeight(32, Row(header)), VGap(gap)};

    if (effects)
    {
        column.push_back(BuildEffectPadsBody(columns, short_));
        return Dressed(mTheme, mTheme.Background(), &Backdrops::main, Pad(18, edge, 18, edge, Col(column)));
    }

    auto strip = BuildSetlistBankStrip(false);
    const bool editing = setlist != nullptr && mPadsEditingId == setlist->id;
    auto pads = BuildSetlistPadGrid(false, columns);

    // The bank strip shows with no setlist too ("No bank", "No setlist selected"), as the web's.
    column.push_back(FixedHeight(editing ? 136.0f : (short_ ? 72.0f : 95.0f), strip));
    column.push_back(VGap(gap));

    column.push_back(pads);
    return Dressed(mTheme, mTheme.Background(), &Backdrops::main, Pad(18, edge, 18, edge, Col(column)));
}

void Shell::AddSetlistBank()
{
    // Bank N, the next free number; it opens in its editor once the engine has made it.
    const int bank = NextSetlistBank(mState.setlists);
    const auto* current = ActiveSetlist(mState);
    mPadsEditAfterCreate = current != nullptr ? current->id : std::string();
    mSession.Commands().CreateSetlist("Bank " + std::to_string(bank), bank);
}

Ptr Shell::BuildSetlistBankStrip(bool compact)
{
    const Setlist* setlist = ActiveSetlist(mState);

    // A bank just added opens in its editor once the engine has made it.
    if (mPadsEditAfterCreate && setlist != nullptr && setlist->id != *mPadsEditAfterCreate)
    {
        mPadsEditAfterCreate.reset();
        mPadsEditingId = setlist->id;
        mPadsNameBox.reset();
    }

    const int padCount = PerformancePadCount(mState);
    const int setlistCount = static_cast<int>(mState.setlists.size());
    int activeIndex = -1;

    for (std::size_t i = 0; i < mState.setlists.size(); ++i)
    {
        if (setlist == &mState.setlists[i])
        {
            activeIndex = static_cast<int>(i);
        }
    }

    const bool editing = setlist != nullptr && mPadsEditingId == setlist->id;
    const auto step = [this, setlistCount, compact](int to, bool up, const char* end) {
        const bool can = to >= 0 && to < setlistCount;
        auto b = std::make_shared<BankStep>(
            mTheme, up, can ? mState.setlists[static_cast<std::size_t>(to)].name : std::string(end));
        b->Enabled(can);
        b->compact = compact;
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

        return compact ? FixedWidth(44, b) : Stretch(b, 0.62);
    };

    Ptr current;

    if (editing)
    {
        // The bank's editor (.performance-bank-editor): its name, then Save, Cancel and Delete.
        if (!mPadsNameBox)
        {
            auto [element, box] = el::input_box("Bank name", Font(Weight::Regular), 1.0f);
            mPadsNameBox = box;
            mPadsNameElement = el::share(std::move(element));
            mPadsNameBox->set_text(setlist->name);
        }

        const std::string id = setlist->id;
        const std::optional<int> bank = setlist->bank;
        auto saveEdit = std::make_shared<Button>(
            mTheme, "Save",
            [this, id, bank] {
                auto name = mPadsNameBox ? mPadsNameBox->get_utf8() : std::string();
                const auto first = name.find_first_not_of(" 	");

                // A blank name is refused and the editor stays open (updateActiveSetlistDetails).
                if (first == std::string::npos)
                {
                    ShowToast("Setlist name required", "Enter a setlist name.", true);
                    return;
                }

                name = name.substr(first, name.find_last_not_of(" 	") - first + 1);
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
            },
            Button::Style::Primary);
        auto cancel = std::make_shared<Button>(
            mTheme, "Cancel",
            [this] {
                mPadsEditingId.clear();
                mPadsNameBox.reset();
                Mark(kPage);
            },
            Button::Style::Plain);
        auto remove = std::make_shared<Button>(
            mTheme, "Delete",
            [this, id, name = setlist->name] {
                OpenConfirm("Delete setlist", "Delete \"" + name + "\"?", "Delete", [this, id] {
                    mSession.Commands().DeleteSetlist(id);
                    mPadsEditingId.clear();
                    mPadsNameBox.reset();
                    Mark(kPage);
                });
            },
            Button::Style::Plain);

        for (auto* b : {saveEdit.get(), cancel.get(), remove.get()})
        {
            b->TextSize(compact ? 11.0f : 12.0f).MinWidth(compact ? 56 : 64);
        }

        auto label = std::make_shared<Text>(mTheme, "NAME", 11.0f, Weight::SemiBold);
        label->Colour(mTheme.TextSecondary());
        auto field = Over(PadXY(10, 0, Middle(mPadsNameElement)),
                          el::share(Surface(mTheme.Input(), mTheme.BorderStrong(), 8.0f)));
        current = Over(Pad(17, 14, 17, 12,
                           Col({FixedHeight(16, label), VGap(6), FixedHeight(40, field), VGap(10),
                                FixedHeight(32, Row({Stretch(), saveEdit, HGap(8), cancel, HGap(8), remove}))})),
                       el::share(Surface(mTheme.Card(), mTheme.Card(), kPadRadius)));
    }
    else if (setlist != nullptr)
    {
        const int paths = static_cast<int>(setlist->presetIds.size());
        const auto filled = static_cast<int>(std::count_if(setlist->presetIds.begin(), setlist->presetIds.end(),
                                                           [](const std::string& id) { return !id.empty(); }));
        // The builder counts its presets; the Performance tab, the paths its pads show.
        const std::string detail =
            compact     ? (filled > 0 ? std::to_string(filled) + (filled == 1 ? " preset" : " presets")
                                      : std::string("Drag presets onto the pads"))
            : paths > 0 ? std::to_string(std::min(padCount, paths)) + " of " + std::to_string(paths) + " paths visible"
                        : std::string("No paths assigned");
        auto panel = std::make_shared<BankCurrent>(mTheme, SetlistBankLabel(setlist), setlist->name, detail, true);
        panel->compact = compact;
        panel->onEdit = [this, id = setlist->id] {
            mPadsEditingId = id;
            mPadsNameBox.reset();
            Mark(kPage);
        };
        current = panel;
    }
    else
    {
        auto none = std::make_shared<BankCurrent>(mTheme, "No bank", "No setlist selected",
                                                  "Create a bank to start assigning paths.", false);
        none->compact = compact;
        current = none;
    }

    // Bank select: a controller's value picks the setlist by number.
    if (auto* bank = dynamic_cast<BankCurrent*>(current.get()))
    {
        bank->onMenu = [this](el::point at) {
            if (const auto target = guitarfx::uiclient::RegistryLearnTarget(mState.automation, "setlist.bankSelect"))
            {
                OpenMidiLearnMenu(*target, at);
            }
        };
    }

    // The builder's editor takes the whole width: its buttons do not fit between the steps.
    if (compact && editing)
    {
        return current;
    }

    const float gap = compact ? 8.0f : 11.0f;
    return Row({step(activeIndex - 1, false, "First"), HGap(gap), Stretch(current, 1.0), HGap(gap),
                step(activeIndex < 0 ? -1 : activeIndex + 1, true, "Last")});
}

Ptr Shell::BuildSetlistPadGrid(bool builder, int columns)
{
    const Setlist* setlist = ActiveSetlist(mState);
    const int padCount = PerformancePadCount(mState);
    const float gap = builder ? 8.0f : 11.0f;
    // The builder shows every slot, and one empty pad after the last with a preset, so a setlist
    // can be longer than a bank of pads (setlistPads/model.ts's builderPadCount).
    int total = padCount;

    if (builder && setlist != nullptr)
    {
        int lastFilled = -1;

        for (std::size_t i = 0; i < setlist->presetIds.size(); ++i)
        {
            if (!setlist->presetIds[i].empty())
            {
                lastFilled = static_cast<int>(i);
            }
        }

        total = std::max(padCount, lastFilled + 2);
    }

    Ptr pads;

    if (setlist != nullptr)
    {
        const int cursor = mState.setlistCursor;
        const std::string id = setlist->id;
        std::vector<Ptr> rows;

        for (int start = 0; start < total; start += columns)
        {
            std::vector<Ptr> cells;

            for (int index = start; index < std::min(total, start + columns); ++index)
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

                        ShowToast("Hold to assign",
                                  "Press and hold the save button to assign the current preset to this pad.", false);
                    };
                }

                pad->onMenu = [this, id, index, presetId](el::point at) {
                    std::vector<MenuItem> items;

                    if (!mState.activePresetId.empty())
                    {
                        items.push_back(
                            {"Save current preset here", false, false, [this, index] { AssignSetlistPad(index); }});
                    }

                    if (!presetId.empty())
                    {
                        items.push_back({"Clear this pad", false, false, [this, index] { ClearSetlistPad(index); }});
                    }

                    // Pad N calls up the setlist's Nth preset, whichever setlist is active.
                    if (guitarfx::uiclient::SetlistPadLearnTarget(mState.automation, index))
                    {
                        items.push_back({"MIDI Learn\xE2\x80\xA6", false, false, [this, index, at] {
                                             if (const auto target = guitarfx::uiclient::SetlistPadLearnTarget(
                                                     mState.automation, index))
                                             {
                                                 OpenMidiLearnMenu(*target, at);
                                             }
                                         }});
                    }

                    if (!items.empty())
                    {
                        OpenMenu("Pad " + std::to_string(index + 1), std::move(items));
                    }
                };

                if (!cells.empty())
                {
                    cells.push_back(HGap(gap));
                }

                // A preset dragged here goes on this pad (setlistPadDrop.ts); in the builder a pad
                // is dragged too, onto another to move it (moveSetlistPad).
                DropSpot spot;
                spot.kind = DropSpot::Kind::Pad;
                spot.id = id;
                spot.index = index;
                Ptr cell = pad;

                if (builder && !presetId.empty())
                {
                    LibraryDrag drag;
                    drag.what = LibraryDrag::What::SetlistSlot;
                    drag.id = id;
                    drag.name = name;
                    drag.index = index;
                    cell = LibraryDragSource(std::move(drag), cell);
                }

                cells.push_back(DropTarget(std::move(spot), builder ? FixedHeight(88, cell) : cell));
            }

            if (!rows.empty())
            {
                rows.push_back(VGap(gap));
            }

            rows.push_back(Row(cells));
        }

        pads = Col(rows);
    }
    else
    {
        pads =
            EmptyState("No setlist selected",
                       builder ? "Add a bank, then drag presets onto its pads."
                               : "Create a setlist in the preset library, then return here for live path selection.");
    }

    return pads;
}

void Shell::AssignSetlistPad(int index, const std::string& dropped)
{
    const Setlist* setlist = ActiveSetlist(mState);
    const std::string presetId = dropped.empty() ? mState.activePresetId : dropped;

    if (setlist == nullptr || presetId.empty())
    {
        ShowToast("No preset playing", "Load a preset to put on this pad.", false);
        return;
    }

    const auto nameOf = [this](const std::string& id) {
        const auto* summary = mState.FindPresetSummary(id);
        return summary != nullptr ? summary->name : id;
    };
    const std::string existing =
        index < static_cast<int>(setlist->presetIds.size()) ? setlist->presetIds[static_cast<std::size_t>(index)] : "";
    const std::string pad = "pad " + std::to_string(index + 1);

    if (existing == presetId)
    {
        ShowToast("Path unchanged", "Pad " + std::to_string(index + 1) + " already uses " + nameOf(presetId) + ".",
                  false);
        return;
    }

    const auto assign = [this, id = setlist->id, index, presetId, name = nameOf(presetId)] {
        mSession.Commands().SetSetlistSlot(id, index, presetId);
        ShowToast("Path saved", "Pad " + std::to_string(index + 1) + ": " + name, false);
    };

    if (existing.empty())
    {
        assign();
        return;
    }

    OpenConfirm("Replace setlist path",
                "Replace " + pad + " from \"" + nameOf(existing) + "\" to \"" + nameOf(presetId) + "\"?", "Replace",
                assign);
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
    OpenConfirm("Clear pad assignment",
                "Clear pad " + std::to_string(index + 1) + " assignment for \"" +
                    (summary != nullptr ? summary->name : setlist->presetIds[static_cast<std::size_t>(index)]) + "\"?",
                "Clear", [this, id = setlist->id, index] { mSession.Commands().SetSetlistSlot(id, index, {}); });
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
