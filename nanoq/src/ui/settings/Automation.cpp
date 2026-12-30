// Automation.cpp - MIDI and automation in Nano Q, as the web UI has them (midiLearnMenu.ts,
// automationPanel.ts): a control's right-click MIDI Learn menu, the MIDI & Automation dialog, whose
// tabs are AutomationMappings.cpp's, and the keyboard mappings' way in.
//
// The slots, the learns and the keyboard mappings are the engine's; which address a control
// drives, the menu's items and how a mapping reads come from uiclient's Automation.h, which the
// web UI's midiMapping.ts is the twin of. Keys are run by the engine (automationKey): this file
// only passes on the ones a slot maps, or every one while a key learn waits.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/Automation.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr const char* kMidiPage = "midi"; // DialogParts::page

/// How the DOM's KeyboardEvent.key names an Elements key: the engine's keyboard mappings, and the
/// web UI's, are written in those names. A printable key is its unshifted character.
std::string DomKeyName(el::key_code key)
{
    using el::key_code;
    const int code = static_cast<int>(key);

    if (code >= static_cast<int>(key_code::space) && code <= static_cast<int>(key_code::grave_accent))
    {
        const char c = static_cast<char>(code);
        return std::string(1, c >= 'A' && c <= 'Z' ? static_cast<char>(c - 'A' + 'a') : c);
    }

    if (code >= static_cast<int>(key_code::f1) && code <= static_cast<int>(key_code::f25))
    {
        return "F" + std::to_string(code - static_cast<int>(key_code::f1) + 1);
    }

    if (code >= static_cast<int>(key_code::kp_0) && code <= static_cast<int>(key_code::kp_9))
    {
        return std::string(1, static_cast<char>('0' + code - static_cast<int>(key_code::kp_0)));
    }

    switch (key)
    {
    case key_code::escape:
        return "Escape";
    case key_code::enter:
    case key_code::kp_enter:
        return "Enter";
    case key_code::tab:
        return "Tab";
    case key_code::backspace:
        return "Backspace";
    case key_code::insert:
        return "Insert";
    case key_code::_delete:
        return "Delete";
    case key_code::right:
        return "ArrowRight";
    case key_code::left:
        return "ArrowLeft";
    case key_code::down:
        return "ArrowDown";
    case key_code::up:
        return "ArrowUp";
    case key_code::page_up:
        return "PageUp";
    case key_code::page_down:
        return "PageDown";
    case key_code::home:
        return "Home";
    case key_code::end:
        return "End";
    case key_code::caps_lock:
        return "CapsLock";
    case key_code::pause:
        return "Pause";
    case key_code::kp_decimal:
        return ".";
    case key_code::kp_divide:
        return "/";
    case key_code::kp_multiply:
        return "*";
    case key_code::kp_subtract:
        return "-";
    case key_code::kp_add:
        return "+";
    case key_code::kp_equal:
        return "=";
    case key_code::left_shift:
    case key_code::right_shift:
        return "Shift";
    case key_code::left_control:
    case key_code::right_control:
        return "Control";
    case key_code::left_alt:
    case key_code::right_alt:
        return "Alt";
    case key_code::left_super:
    case key_code::right_super:
        return "Meta";
    default:
        return {};
    }
}

float DialogWidthFor(const el::extent& view, float wanted)
{
    return std::min(wanted, std::max(240.0f, view.x - 48.0f));
}
} // namespace

// ── The right-click menu ─────────────────────────────────────────────────────────

void Shell::OpenNodeParamMidiMenu(const guitarfx::GraphNode& node, const std::string& paramKey, el::point at)
{
    if (const auto target = NodeParamLearnTarget(mState, node, paramKey))
    {
        OpenMidiLearnMenu(*target, at);
    }
}

void Shell::OpenNodeBypassMidiMenu(const guitarfx::GraphNode& node, el::point at)
{
    if (const auto target = NodeBypassLearnTarget(mState, node))
    {
        OpenMidiLearnMenu(*target, at);
    }
}

void Shell::OpenGlobalKnobMidiMenu(const std::string& knob, el::point at)
{
    if (const auto target = GlobalKnobLearnTarget(mState.automation, knob))
    {
        OpenMidiLearnMenu(*target, at);
    }
}

std::function<void(el::point at)> Shell::LearnMenu(std::string address)
{
    return [this, address = std::move(address)](el::point at) {
        if (const auto target = guitarfx::uiclient::RegistryLearnTarget(mState.automation, address))
        {
            OpenMidiLearnMenu(*target, at);
        }
    };
}

void Shell::OpenMidiLearnMenu(const MidiLearnTarget& target, el::point at)
{
    // Until the engine has sent its slots there is nothing to arm, and no telling which slot
    // already drives the control.
    if (!mState.automation.loaded || mState.automation.registry.empty())
    {
        mSession.Commands().GetAutomation();
        return;
    }

    const auto& automation = mState.automation;
    std::vector<MenuItem> items;
    items.push_back({MidiLearnMenuTitle(automation, target, mState.activePresetId), false, true, nullptr});

    for (const auto& item : BuildMidiLearnMenuItems(automation, target, mState.activePresetId))
    {
        MenuItem row;
        row.label = item.label;
        // The hint under the label, as the web menu's (a drop-down shows `detail` on headings only);
        // a learn with no slot free is listed greyed, not as a heading.
        row.subtitle = item.hint;
        row.disabled = item.disabled;

        if (!item.disabled)
        {
            row.onChoose = [this, target, action = item.action] {
                const bool toggle =
                    action == MidiLearnMenuAction::LearnToggle || action == MidiLearnMenuAction::LearnPresetToggle;
                const bool learning =
                    action == MidiLearnMenuAction::Learn || action == MidiLearnMenuAction::LearnPreset || toggle;
                bool refused = false;
                const auto message = RunMidiLearnMenuAction(mSession.Commands(), mState, action, target, &refused);

                if (!message.empty())
                {
                    const std::string prefix = Tr("midi.midiLearnUnavailable2");
                    const std::string detail =
                        refused && message.size() >= prefix.size() && message.rfind(prefix, 0) == 0
                            ? message.substr(prefix.size())
                            : message;
                    ShowToast(refused ? Tr("midi.midiLearnUnavailable") : Tr("midi.midiMappingCleared"), detail,
                              refused);
                    return;
                }

                if (learning)
                {
                    // Announced when the engine captures it (SyncAutomation).
                    mMenuLearnSlotId = mState.automation.midiLearnSlotId;
                    const auto* slot = mState.automation.FindSlot(mMenuLearnSlotId);
                    const bool forPreset =
                        action == MidiLearnMenuAction::LearnPreset || action == MidiLearnMenuAction::LearnPresetToggle;
                    // A new per-preset slot is named by its node, before the engine has sent it.
                    mMenuLearnLabel = slot != nullptr && !slot->label.empty()  ? slot->label
                                      : forPreset && !target.nodeLabel.empty() ? target.nodeLabel
                                                                               : target.label;
                    const auto* preset = forPreset ? mState.FindPresetSummary(mState.activePresetId) : nullptr;
                    ShowToast(Tr("midi.midiLearn"),
                              Tr("midi.moveAMidiControlToMap",
                                 {{"menuLearnLabel", mMenuLearnLabel},
                                  {"activePresetId",
                                   (forPreset ? Tr("midi.for2",
                                                   {{"activePresetId",
                                                     (preset != nullptr ? preset->name : mState.activePresetId)}})
                                              : std::string())},
                                  {"toggle", (toggle ? Tr("midi.asAToggle") : "")}}),
                              false);
                }
            };
        }

        items.push_back(std::move(row));
    }

    OpenDropdown(el::rect{at.x, at.y, at.x + 1.0f, at.y + 1.0f}, std::move(items), 280.0f);
}

void Shell::SyncAutomation()
{
    auto& automation = mSession.Client().MutableState().automation;

    // A learn finished: say what it mapped, once.
    if (automation.capture)
    {
        const auto capture = *automation.capture;
        automation.capture.reset();
        const auto* slot = automation.FindSlot(capture.slotId);
        const std::string label = capture.slotId == mMenuLearnSlotId ? mMenuLearnLabel
                                  : slot != nullptr                  ? slot->label
                                                                     : capture.slotId;
        ShowToast(Tr("midi.midiMapped"),
                  Tr("midi.to", {{"nullopt", DescribeMidiMap(capture.eventType, capture.channel, capture.controller,
                                                             std::nullopt)},
                                 {"label", label}}),
                  false);
        mMenuLearnSlotId.clear();
    }

    // Redrawn once the event in hand is done: a change made by one of the dialog's own buttons
    // arrives here while that button is still handling its click, and must not be pulled out
    // from under it.
    if (mMidiDialogOpen && mMidiDialogBody && !mMidiRebuildPosted)
    {
        mMidiRebuildPosted = true;
        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
            if (!alive.lock())
            {
                return;
            }

            mMidiRebuildPosted = false;

            if (!mMidiDialogOpen || !mMidiDialogBody)
            {
                return;
            }

            Fill(*mMidiDialogBody, BuildMidiAutomationBody());
            mSession.View().layout();
            mSession.View().refresh();
        });
    }
}

// ── Keys ─────────────────────────────────────────────────────────────────────────

bool Shell::RouteAutomationKey(const el::key_info& k)
{
    if (k.action != el::key_action::press && k.action != el::key_action::repeat)
    {
        return false;
    }

    const std::string key = DomKeyName(k.key);

    if (key.empty())
    {
        return false;
    }

    const bool repeat = k.action == el::key_action::repeat;
    auto& commands = mSession.Commands();
    const auto& automation = mState.automation;

    // A key learn takes every key, while the dialog that started it shows it; the engine maps
    // it, backs out on Escape, and waits through Space and a bare modifier.
    if (mMidiDialogOpen && !automation.keyLearnSlotId.empty())
    {
        commands.AutomationKey(key, repeat);
        return true;
    }

    // Escape stops a MIDI learn and nothing else: one the menu started, once nothing is on top to
    // close, or one in the dialog, whose row shows it has stopped.
    const bool inDialog = mMidiDialogOpen && mOverlay && mOverlayKind.page == kMidiPage;

    if (key == "Escape" && !automation.midiLearnSlotId.empty() && !mDropdown && (!mOverlay || inDialog))
    {
        commands.CancelMidiLearn();
        mMenuLearnSlotId.clear();

        if (!inDialog)
        {
            ShowToast(Tr("midi.midiLearnCancelled"), "", false);
        }

        return true;
    }

    // Space is the transport's and a chord is a shortcut (Ctrl+Z is undo, not "z").
    if (key == " " ||
        (k.modifiers & (el::mod_control | el::mod_alt | el::mod_super | el::mod_command | el::mod_action)) != 0)
    {
        return false;
    }

    if (!KeyIsMapped(automation, key))
    {
        return false;
    }

    commands.AutomationKey(key, repeat);
    return true;
}

// ── The dialog ───────────────────────────────────────────────────────────────────

void Shell::OpenMidiAutomation()
{
    if (RaisePage(kMidiPage))
    {
        return;
    }

    MakeRoom(); // before what is set here for the dialog, which the closing of one resets
    auto& commands = mSession.Commands();
    mMidiDialogOpen = true;
    mMidiDialogBody = MakeSlot();
    mMidiDialogTabs = MakeSlot();
    // The engine forwards MIDI to the log only while it is on screen and enabled.
    commands.SetMidiLogEnabled(mState.automation.midiLogEnabled);
    commands.GetAutomation();

    ShowPageDialog(kMidiPage, [this]() -> DialogParts {
        Fill(*mMidiDialogBody, BuildMidiAutomationBody());
        const auto view = ViewSize();
        return {.title = Tr("common.midiAutomation"),
                .body = mMidiDialogBody,
                .headerExtras = LowPage() ? std::vector<Ptr>{mMidiDialogTabs} : std::vector<Ptr>{},
                .width = DialogWidthFor(view, 720.0f),
                .height = std::clamp(view.y - 60.0f, 320.0f, 560.0f),
                .padY = 12.0f,
                .stretch = true}; // the mappings scroll in their own list
    });
    NameOverlay(Tr("common.midiAutomation"), {});

    mOnOverlayClosed = [this] {
        // Nothing listens or logs once the dialog has gone.
        mMidiDialogOpen = false;
        mMidiDialogBody.reset();
        mMidiDialogTabs.reset();
        auto& c = mSession.Commands();
        c.SetMidiLogEnabled(false);
        mSession.Client().MutableState().automation.midiLogEnabled = false;
        c.CancelMidiLearn();

        if (!mState.automation.keyLearnSlotId.empty())
        {
            c.ArmKeyLearn("");
        }
    };
}
} // namespace nanoq::ui
