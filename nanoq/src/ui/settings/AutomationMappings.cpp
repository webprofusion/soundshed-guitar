// AutomationMappings.cpp - the MIDI & Automation dialog's tabs, as the web UI has them
// (automationPanel.ts, automationAddMapping.ts, midiSetlistOut.ts): the player's own mappings, with
// everything else that can be controlled behind Add mapping and what is sent to the MIDI device
// folded away; the keys, the same way; and the log of incoming MIDI. The dialog itself, the
// right-click MIDI Learn menu and the keys' way in are Automation.cpp's.

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/Automation.h"

#include <algorithm>
#include <optional>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
/// Sent as SysEx whenever the preset changes; absent means on (ControllerDisplayFeed).
constexpr const char* kControllerDisplaySetting = guitarfx::settings::kMidiControllerDisplayPresetName;
/// The setlist's program change out (SetlistMidiOut): on/off (absent off), channel 1-16, and how
/// the bank is sent.
constexpr const char* kSetlistOutEnabledSetting = guitarfx::settings::kMidiSetlistOutEnabled;
constexpr const char* kSetlistOutChannelSetting = guitarfx::settings::kMidiSetlistOutChannel;
constexpr const char* kSetlistOutBankSelectSetting = guitarfx::settings::kMidiSetlistOutBankSelect;

const auto& BankSelectModes()
{
    static const std::pair<const char*, const char*> kBankSelectModes[] = {{"msbLsb", Tr("midi.cc0Cc32")},
                                                                           {"msb", Tr("midi.cc0Only")},
                                                                           {"lsb", Tr("midi.cc32Only")},
                                                                           {"none", Tr("midi.dontSend")}};
    return kBankSelectModes;
}

bool BoolSettingOr(const nlohmann::json& settings, const char* key, bool fallback)
{
    const auto it = settings.find(key);
    return it != settings.end() && it->is_boolean() ? it->get<bool>() : fallback;
}
} // namespace

Ptr Shell::RemoveMappingButton(const std::string& label, std::function<void()> onClick)
{
    auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    b->Size(28, 24).Label("\xC3\x97", 11.0f);
    b->AccessName(Tr("midi.removeMappingFor", {{"label", label}}));
    b->Tooltip(Tr("midi.removeMapping"));
    b->onClick = std::move(onClick);
    return b;
}

Ptr Shell::BuildMappingRow(const AutomationSlotInfo& slot)
{
    auto& commands = mSession.Commands();
    const auto& automation = mState.automation;
    const std::string slotId = slot.slotId;
    const bool listening = automation.midiLearnSlotId == slotId;
    const auto button = [this](const std::string& label, float width, std::function<void()> onClick) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        b->Size(width, 24).Label(label, 11.0f);
        b->onClick = std::move(onClick);
        return b;
    };

    // What it is for, in words.
    const auto scope = DescribeMappingScope(mState, slot);
    auto name = std::make_shared<Text>(mTheme, slot.label, 11.5f);
    std::vector<Ptr> what{FixedHeight(16, name)};

    if (!scope.empty())
    {
        auto line = std::make_shared<Text>(mTheme, scope, 11.0f);
        line->Colour(mTheme.TextMuted());
        what.push_back(FixedHeight(14, line));
    }

    std::vector<Ptr> cells{Stretch(Middle(Col(what))), HGap(8)};

    if (slot.midiMap)
    {
        auto control = std::make_shared<Text>(
            mTheme,
            DescribeMidiMap(slot.midiMap->eventType, slot.midiMap->channel, slot.midiMap->controller, std::nullopt),
            11.0f);
        cells.push_back(FixedWidth(86, Middle(control)));

        // How the control drives it (Absolute, Toggle, Relative, Pickup).
        const auto& options = MidiModeOptions();
        const auto current = std::find_if(options.begin(), options.end(),
                                          [&](const MidiModeOption& o) { return o.mode == slot.midiMap->mode; });
        auto mode = button(current != options.end() ? current->label : Tr("midi.absolute"), 82.0f, nullptr);
        mode->Caret(true);
        mode->AccessName(Tr("midi.midiModeFor", {{"label", slot.label}}));
        mode->Tooltip(current != options.end() ? current->title : "");
        mode->onClick = [this, &commands, slotId, map = *slot.midiMap, b = mode.get()] {
            std::vector<MenuItem> items;

            for (const auto& option : MidiModeOptions())
            {
                MenuItem item{option.label, option.mode == map.mode, false, [&commands, slotId, map, m = option.mode] {
                                  auto changed = map;
                                  changed.mode = m;
                                  commands.SetAutomationMidiMap(slotId, changed);
                              }};
                item.subtitle = option.title;
                items.push_back(std::move(item));
            }

            OpenDropdown(b->Bounds(), std::move(items), 260.0f);
        };
        cells.push_back(Middle(mode));
    }
    else
    {
        auto waiting =
            std::make_shared<Text>(mTheme, listening ? Tr("midi.moveAControl") : Tr("midi.noControlYet"), 11.0f);
        waiting->Colour(listening ? mTheme.Accent() : mTheme.TextMuted());
        cells.push_back(FixedWidth(168, Middle(waiting)));
    }

    cells.push_back(HGap(8));
    // Learning again changes the control, not how the mapping acts: the mode chosen stays.
    auto learn = button(
        listening ? Tr("midi.listening") : Tr("common.learn"), 74.0f,
        [&commands, slotId, listening, mode = slot.midiMap ? std::optional<int>(slot.midiMap->mode) : std::nullopt] {
            if (listening)
            {
                commands.CancelMidiLearn();
            }
            else
            {
                commands.ArmMidiLearn(slotId, mode);
            }
        });
    learn->Lit(listening);
    cells.push_back(Middle(learn));
    cells.push_back(HGap(4));

    if (ShowsTestButton(automation, slot))
    {
        auto test = button(Tr("common.test"), 48.0f, [this, &commands, slotId] {
            if (const auto* s = mState.automation.FindSlot(slotId))
            {
                commands.SetAutomationValue(slotId, TestValue(mState.automation, *s), IsOnOffAddress(s->address));
            }
        });
        test->Tooltip(Tr("midi.fireThisMappingNow"));
        cells.push_back(Middle(test));
    }
    else
    {
        cells.push_back(HGap(48));
    }

    cells.push_back(HGap(4));

    if (!slot.isDefault && slot.presetId.empty())
    {
        // A custom slot's own name, and what it controls.
        auto edit = button(Tr("common.edit"), 48.0f, nullptr);
        edit->onClick = [this, slotId, label = slot.label, b = edit.get()] {
            OpenDropdown(b->Bounds(),
                         {{Tr("common.rename"), false, false,
                           [this, slotId, label] {
                               PostPrompt(Tr("midi.renameSlot"), label, Tr("common.rename"),
                                          [this, slotId](const std::string& name) {
                                              if (!name.empty())
                                              {
                                                  mSession.Commands().SetAutomationSlot(slotId, name, std::nullopt);
                                              }
                                          });
                           }},
                          {Tr("midi.targetParameter"), false, false,
                           [this, slotId] {
                               mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), slotId] {
                                   if (alive.lock())
                                   {
                                       OpenAutomationTargetPicker(slotId);
                                   }
                               });
                           }}},
                         180.0f);
        };
        cells.push_back(Middle(edit));
    }
    else
    {
        cells.push_back(HGap(48));
    }

    cells.push_back(HGap(4));
    cells.push_back(Middle(RemoveMappingButton(slot.label, [this, &commands, slotId] {
        const auto* s = mState.automation.FindSlot(slotId);

        if (mState.automation.midiLearnSlotId == slotId)
        {
            commands.CancelMidiLearn();
        }

        if (s != nullptr && KeepsSlotWithoutMidi(*s))
        {
            commands.ClearAutomationMidiMap(slotId);
        }
        else
        {
            commands.RemoveAutomationSlot(slotId);
        }
    })));
    cells.push_back(HGap(12)); // clear of the scroll bar
    return FixedHeight(36, Row(cells));
}

Ptr Shell::BuildMidiOutOptions()
{
    auto& commands = mSession.Commands();
    const auto text = [this](const std::string& value) {
        auto t = std::make_shared<Text>(mTheme, value, 11.0f);
        t->Colour(mTheme.TextSecondary());
        return t;
    };
    std::vector<Ptr> rows;
    const auto& settings = mState.appSettings;
    const bool showName = BoolSettingOr(settings, kControllerDisplaySetting, true);
    auto nameToggle = std::make_shared<CheckBox>(mTheme, Tr("midi.showThePresetNameOn"));
    nameToggle->Set(showName);
    nameToggle->onClick = [&commands, showName] { commands.SetSetting(kControllerDisplaySetting, !showName); };
    rows.push_back(FixedHeight(28, Row({nameToggle, Stretch()})));

    const bool outOn = BoolSettingOr(settings, kSetlistOutEnabledSetting, false);
    auto outToggle = std::make_shared<CheckBox>(mTheme, Tr("midi.sendAProgramChangeTo"));
    outToggle->Set(outOn);
    outToggle->onClick = [&commands, outOn] { commands.SetSetting(kSetlistOutEnabledSetting, !outOn); };
    rows.push_back(VGap(4));
    rows.push_back(FixedHeight(28, Row({outToggle, Stretch()})));

    int channel = 1;

    if (const auto it = settings.find(kSetlistOutChannelSetting); it != settings.end() && it->is_number_integer())
    {
        channel = std::clamp(it->get<int>(), 1, 16);
    }

    std::string bank = "msbLsb";

    if (const auto it = settings.find(kSetlistOutBankSelectSetting); it != settings.end() && it->is_string())
    {
        bank = it->get<std::string>();
    }

    std::string bankLabel = BankSelectModes()[0].second;

    for (const auto& [id, label] : BankSelectModes())
    {
        if (bank == id)
        {
            bankLabel = label;
        }
    }

    auto channelButton = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    channelButton->Size(70, 26).Label(Tr("midi.ch", {{"channel", channel}}), 11.0f).Caret(true).Disabled(!outOn);
    channelButton->onClick = [this, &commands, channel, b = channelButton.get()] {
        std::vector<MenuItem> items;

        for (int c = 1; c <= 16; ++c)
        {
            items.push_back({std::to_string(c), c == channel, false,
                             [&commands, c] { commands.SetSetting(kSetlistOutChannelSetting, c); }});
        }

        OpenDropdown(b->Bounds(), std::move(items), 90.0f);
    };
    auto bankButton = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    bankButton->Size(120, 26).Label(bankLabel, 11.0f).Caret(true).Disabled(!outOn);
    bankButton->onClick = [this, &commands, bank, b = bankButton.get()] {
        std::vector<MenuItem> items;

        for (const auto& [id, label] : BankSelectModes())
        {
            items.push_back({label, bank == id, false, [&commands, id = std::string(id)] {
                                 commands.SetSetting(kSetlistOutBankSelectSetting, id);
                             }});
        }

        OpenDropdown(b->Bounds(), std::move(items), 150.0f);
    };
    rows.push_back(VGap(4));
    rows.push_back(FixedHeight(28, Row({HGap(20), FixedWidth(56, text(Tr("midi.channel"))), channelButton, HGap(16),
                                        FixedWidth(76, text(Tr("midi.bankSelect"))), bankButton, Stretch()})));
    return Col(rows);
}

Ptr Shell::BuildMidiAutomationBody()
{
    auto& commands = mSession.Commands();
    const auto& automation = mState.automation;
    const auto text = [this](const std::string& value, float size = 11.0f, el::color colour = el::color()) {
        auto t = std::make_shared<Text>(mTheme, value, size);
        t->Colour(colour.alpha > 0.0f ? colour : mTheme.Text());
        return t;
    };
    const auto button = [this](const std::string& label, std::function<void()> onClick, float width = 0.0f) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        b->Size(width > 0.0f ? width : 40.0f, 24).Label(label, 11.0f);
        b->onClick = std::move(onClick);
        return b;
    };
    const auto rebuild = [this] { SyncAutomation(); };

    // ── Tabs ──
    std::vector<Ptr> tabs;

    for (int i = 0; i < 3; ++i)
    {
        const char* labels[] = {Tr("midi.mappings"), Tr("midi.keyboard"), Tr("midi.midiLog")};
        auto tab = std::make_shared<UnderlineTab>(mTheme, labels[i], mMidiDialogTab == i);
        tab->onClick = [this, i, rebuild] {
            mMidiDialogTab = i;
            rebuild();
        };
        tabs.push_back(tab);
        tabs.push_back(HGap(4));
    }

    std::vector<Ptr> rows;
    const auto paragraph = [&](const std::string& line, el::color colour) {
        const float room = mWide ? std::min(720.0f, ViewSize().x - 48.0f) - 40.0f : PageArea().width() - 28.0f;
        auto p = std::make_shared<Paragraph>(mTheme, line, room - 12.0f, 11.0f);
        p->Colour(colour);
        rows.push_back(FixedHeight(p->Height(), p));
    };
    const auto help = [&](const std::string& line) { paragraph(line, mTheme.TextSecondary()); };
    const auto none = [&] {
        rows.push_back(FixedHeight(28, Middle(text(Tr("midi.noMappingsYet"), 11.5f, mTheme.TextMuted()))));
    };
    const auto removeButton = [&](const std::string& label, std::function<void()> onClick) {
        return RemoveMappingButton(label, std::move(onClick));
    };
    // Everything that can be controlled, and then the control or key to give it.
    const auto addMapping = [&](bool byKey) {
        auto add = button(Tr("midi.addMapping"), nullptr, 120.0f);
        add->Size(120.0f, 28.0f);
        add->onClick = [this, byKey] { OpenAddMapping(byKey); };
        rows.push_back(VGap(8));
        rows.push_back(FixedHeight(28, Row({add, Stretch()})));
    };

    if (!automation.loaded)
    {
        rows.push_back(FixedHeight(24, text(Tr("midi.loadingAutomation"), 11.0f, mTheme.TextMuted())));
    }
    else if (mMidiDialogTab == 0)
    {
        help(Tr("midi.rightClickAControlAnd"));
        rows.push_back(VGap(6));
        const auto mapped = ListedMidiMappings(automation.slots, automation.midiLearnSlotId);

        for (const auto* slot : mapped)
        {
            rows.push_back(BuildMappingRow(*slot));
        }

        if (mapped.empty())
        {
            none();
        }

        addMapping(false);

        // ── What is sent to the MIDI device, folded away ──
        auto sent = std::make_shared<IconButton>(mTheme, mIcons, "ui-caret", IconButton::Look::Ghost);
        const char* sentLabel = Tr("midi.whatIsSentToYour");
        sent->Size(MeasureTextWidth(sentLabel, Font(Weight::SemiBold).size(11.0f)) + 36.0f, 28)
            .IconSize(10)
            .Label(sentLabel, 11.0f)
            .Lit(mMidiOutShown);
        sent->onClick = [this, rebuild] {
            mMidiOutShown = !mMidiOutShown;
            rebuild();
        };
        rows.push_back(VGap(8));
        rows.push_back(FixedHeight(28, Row({sent, Stretch()})));

        if (mMidiOutShown)
        {
            rows.push_back(VGap(4));
            rows.push_back(BuildMidiOutOptions());
        }
    }
    else if (mMidiDialogTab == 1)
    {
        help(Tr("midi.mappedKeysWorkAnywhereIn"));
        const bool staleSpace =
            std::any_of(automation.slots.begin(), automation.slots.end(), [](const AutomationSlotInfo& s) {
                return std::any_of(s.keyMap.begin(), s.keyMap.end(),
                                   [](const AutomationKeyMap& k) { return k.key == " "; });
            });

        if (staleSpace)
        {
            paragraph(Tr("midi.aSlotIsMappedTo"), mTheme.Warning());
        }

        rows.push_back(VGap(6));

        const auto mapped = ListedKeyMappings(automation.slots, automation.keyLearnSlotId);

        for (const auto* slot : mapped)
        {
            const std::string slotId = slot->slotId;
            const bool learning = automation.keyLearnSlotId == slotId;
            auto learn = button(
                learning ? Tr("midi.pressAKey") : Tr("common.learn"),
                [&commands, slotId, learning] { commands.ArmKeyLearn(learning ? std::string() : slotId); }, 96.0f);
            learn->Lit(learning);
            std::vector<Ptr> cells{Stretch(Middle(text(slot->label, 11.5f))),
                                   HGap(8),
                                   FixedWidth(180, Middle(text(DescribeKeyMaps(*slot), 11.0f))),
                                   HGap(8),
                                   Middle(learn),
                                   HGap(4)};
            cells.push_back(slot->keyMap.empty() ? HGap(28) : Middle(removeButton(slot->label, [&commands, slotId] {
                commands.ClearAutomationKeyMap(slotId);
            })));
            cells.push_back(HGap(12)); // clear of the scroll bar
            rows.push_back(FixedHeight(34, Row(cells)));
        }

        if (mapped.empty())
        {
            none();
        }

        addMapping(true);
    }
    else
    {
        const bool logging = automation.midiLogEnabled;
        auto enable = std::make_shared<CheckBox>(mTheme, Tr("midi.enableMidiLogging"));
        enable->Set(logging);
        enable->onClick = [&commands, logging] { commands.SetMidiLogEnabled(!logging); };
        auto clear = button(
            Tr("common.clear"),
            [this, rebuild] {
                mSession.Client().MutableState().automation.midiLog.clear();
                rebuild();
            },
            60.0f);
        rows.push_back(FixedHeight(28, Row({enable, Stretch(), clear})));
        rows.push_back(VGap(6));

        if (!logging)
        {
            rows.push_back(FixedHeight(20, text(Tr("midi.midiLoggingIsDisabledEnable"), 11.0f, mTheme.TextMuted())));
        }
        else if (automation.midiLog.empty())
        {
            rows.push_back(FixedHeight(20, text(Tr("midi.noMidiEventsReceivedYet"), 11.0f, mTheme.TextMuted())));
        }

        // The newest first, the last 200.
        const auto& log = automation.midiLog;
        const std::size_t shown = std::min<std::size_t>(log.size(), 200);

        for (std::size_t i = 0; i < shown; ++i)
        {
            const auto& entry = log[log.size() - 1 - i];
            const std::string data = "ch=" + FormatMidiChannel(entry.channel) + " d1=" + std::to_string(entry.data1) +
                                     " d2=" + std::to_string(entry.data2);
            rows.push_back(
                FixedHeight(20, Row({FixedWidth(100, text(entry.clock, 11.0f, mTheme.TextMuted())),
                                     FixedWidth(80, text(entry.type, 11.0f, mTheme.Accent())), text(data, 11.0f)})));
        }
    }

    if (LowPage())
    {
        Fill(*mMidiDialogTabs, FixedHeight(28, Tight(tabs)));
        return VScroll(Col(rows));
    }

    tabs.push_back(Stretch());
    return Col({FixedHeight(28, Row(tabs)), VGap(8), VScroll(Col(rows))});
}

void Shell::OpenTargetList(std::vector<AutomationTargetOption> options, const std::string& current,
                           std::function<void(const AutomationTargetOption&)> onChoose)
{
    struct ListState
    {
        std::vector<AutomationTargetOption> options;
        std::string search;
        bool allEffects = false; // long: closed until opened
        SlotPtr list = MakeSlot();
        std::weak_ptr<el::port_base> scroll;
        std::function<void()> fill;
    };

    auto st = std::make_shared<ListState>();
    st->options = std::move(options);

    // Refilled once the event in hand is over: the heading clicked is in the list being replaced.
    const auto refill = [this, weak = std::weak_ptr<ListState>(st)] {
        mSession.View().post([alive = std::weak_ptr<bool>(mAlive), weak] {
            const auto live = weak.lock();

            if (alive.lock() && live && live->fill)
            {
                live->fill();
            }
        });
    };
    st->fill = [this, s = st.get(), weak = std::weak_ptr<ListState>(st), current, onChoose, refill] {
        const bool searching = s->search.find_first_not_of(" \t") != std::string::npos;
        const auto shown = SearchTargetOptions(s->options, s->search);
        std::vector<Ptr> rows;
        std::optional<AutomationTargetSection> section;
        std::string group;

        for (const auto& option : shown)
        {
            const bool folds = option.section == AutomationTargetSection::Effects && !searching;

            if (section != option.section)
            {
                section = option.section;
                group.clear();
                const auto label = TargetSectionLabel(option.section);

                if (folds)
                {
                    auto fold = std::make_shared<IconButton>(mTheme, mIcons, "ui-caret", IconButton::Look::Ghost);
                    fold->Size(MeasureTextWidth(label, Font(Weight::SemiBold).size(12.0f)) + 36.0f, 30)
                        .IconSize(10)
                        .Label(label, 12.0f)
                        .Lit(s->allEffects);
                    fold->onClick = [weak, refill] {
                        if (const auto live = weak.lock())
                        {
                            live->allEffects = !live->allEffects;
                            refill();
                        }
                    };
                    rows.push_back(VGap(4));
                    rows.push_back(FixedHeight(30, Row({fold, Stretch()})));
                }
                else
                {
                    rows.push_back(std::make_shared<ListRow>(mTheme, label, "", false, true, nullptr));
                }
            }

            if (folds && !s->allEffects)
            {
                continue;
            }

            if (folds && option.group != group)
            {
                group = option.group;
                const auto* look = mPresentation.Category(group);
                auto heading =
                    std::make_shared<Text>(mTheme, look != nullptr ? look->name : group, 11.0f, Weight::SemiBold);
                heading->Colour(mTheme.TextMuted());
                rows.push_back(FixedHeight(24, PadXY(12, 0, Middle(heading))));
            }

            rows.push_back(std::make_shared<ListRow>(mTheme, option.label, "",
                                                     !current.empty() && option.address == current, false,
                                                     [this, onChoose, option] {
                                                         DismissOverlay();
                                                         onChoose(option);
                                                     }));
        }

        if (rows.empty())
        {
            auto none = std::make_shared<Text>(mTheme, Tr("midi.noControlsMatch"), metrics::kSmallText);
            none->Colour(mTheme.TextMuted());
            rows.push_back(FixedHeight(32, PadXY(12, 0, Middle(none))));
        }

        Fill(*s->list, KeptVScroll(Col(rows), s->scroll));
        mSession.View().layout();
        mSession.View().refresh();
    };

    auto [searchElement, searchBox] = el::input_box(Tr("midi.searchControls"), Font(Weight::Regular), 1.0f);
    searchBox->on_text = [weak = std::weak_ptr<ListState>(st)](std::string_view text) {
        if (const auto live = weak.lock(); live && live->fill)
        {
            live->search = std::string(text);
            live->fill();
        }
    };
    st->fill();
    auto search =
        FixedHeight(34, FramedField(mTheme, Labelled(Tr("midi.searchControls"), el::share(std::move(searchElement)))));

    const auto view = ViewSize();
    mNextOverlayInterrupts = true;
    ShowDialog({.title = Tr("midi.whatShouldItControl"),
                .body = Col({search, VGap(8), st->list}),
                .width = std::min(460.0f, std::max(240.0f, view.x - 48.0f)),
                .height = std::clamp(view.y - 80.0f, 300.0f, 520.0f),
                .padY = 12.0f,
                .stretch = true});
    // The state lives as long as the list.
    mOnOverlayClosed = [st] { st->fill = nullptr; };
}

void Shell::OpenAutomationTargetPicker(const std::string& slotId)
{
    const auto* slot = mState.automation.FindSlot(slotId);

    if (slot == nullptr)
    {
        return;
    }

    OpenTargetList(
        WithCurrentTargetOption(BuildTargetOptions(mState), slot->address, DeriveSlotLabel(mState, slot->address)),
        slot->address, [this, slotId](const AutomationTargetOption& option) {
            // A slot keeps a label the user gave it; a new one takes the target's.
            const auto* s = mState.automation.FindSlot(slotId);
            const bool named = s != nullptr && !s->label.empty() && s->label != Tr("midi.newSlot") &&
                               s->label != DeriveSlotLabel(mState, s->address);
            mSession.Commands().SetAutomationSlot(slotId, named ? s->label : option.label, option.address);
        });
}

void Shell::OpenAddMapping(bool byKey)
{
    auto options = BuildTargetOptions(mState);

    // The name the mapping will have in the list, which for a default slot can differ from its target's.
    for (auto& option : options)
    {
        if (const auto* slot = FindSlotForAddress(mState.automation.slots, option.address);
            slot != nullptr && !slot->label.empty())
        {
            option.label = slot->label;
        }
    }

    OpenTargetList(options, {}, [this, byKey](const AutomationTargetOption& option) {
        auto& commands = mSession.Commands();
        const auto& automation = mState.automation;
        const auto* slot = FindSlotForAddress(automation.slots, option.address);
        std::string slotId = slot != nullptr ? slot->slotId : std::string();

        if (slot == nullptr)
        {
            if (CountCustomSlots(automation.slots) >= automation.maxCustomSlots)
            {
                ShowToast(Tr("midi.midiLearnUnavailable"),
                          Tr("midi.allCustomSlotsAreIn", {{"maxCustomSlots", automation.maxCustomSlots}}), true);
                return;
            }

            // The engine takes messages in order, so the slot is there by the time it is to learn.
            slotId = NextCustomSlotId(automation.slots);
            commands.SetAutomationSlot(slotId, option.label, option.address);
        }

        if (byKey)
        {
            commands.ArmKeyLearn(slotId);
        }
        else
        {
            commands.ArmMidiLearn(slotId);
        }
    });
}
} // namespace nanoq::ui
