// The performance pads' Effects mode, as the web UI's (performancePads.ts renderEffectsMode,
// performance-pads.css), behind the Effects Performance Pads feature: each pad toggles the bypass
// of one node of the preset playing. Over the pads, the Active preset card; under them, the
// assignment panel, which puts the effect picked on the pad picked. A tap on an empty pad makes it
// the one being assigned. The pads are kept per preset in performancePads.assignments, shared
// with the web UI (the rules are uiclient/PresetBrowse.h's).

#include "ui/dialogs/DialogChrome.h"
#include "ui/performance/PadWidgets.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using namespace pad_widgets;

Ptr Shell::BuildPadModeSwitch()
{
    // Turned off while the pads are in Effects mode, the feature puts them back on the setlist,
    // as the web UI's FEATURE_FLAGS_CHANGED listener does. Off from the start, the stored mode is
    // left alone and only read as Setlist (applyPerformancePadAppSettings).
    const bool feature = IsFeatureEnabled(mState, Feature::EffectsPerformancePads);
    const auto stored = mState.appSettings.find(kPerformancePadModeSetting);

    if (mPadsEffectsFeature.value_or(false) && !feature && stored != mState.appSettings.end() && stored->is_string() &&
        stored->get<std::string>() == "effects")
    {
        mSession.Commands().SetSetting(kPerformancePadModeSetting, "setlist");
    }

    mPadsEffectsFeature = feature;

    if (!feature)
    {
        return nullptr;
    }

    const bool effects = EffectsPadModeActive(mState);

    // ── The switch (.performance-mode-switch): a pill holding the modes, the one in force filled ──
    const auto mode = [this](const char* label, const char* value, bool active) {
        auto button = std::make_shared<Button>(
            mTheme, label,
            [this, value, active] {
                if (!active)
                {
                    mSession.Commands().SetSetting(kPerformancePadModeSetting, value);
                    Mark(kPage);
                }
            },
            active ? Button::Style::Primary : Button::Style::Flat);
        button->TextSize(11.0f).MinWidth(62);
        return FixedWidth(62, button);
    };

    const std::vector<Ptr> modes{mode(Tr("common.setlist"), "setlist", !effects),
                                 mode(Tr("common.effects"), "effects", effects)};

    const float width = 4.0f + 62.0f * static_cast<float>(modes.size());
    auto pill = Over(Pad(2, 2, 2, 2, Row(modes)), el::share(Surface(mTheme.Card(), mTheme.Border(), 16.0f)));
    return FixedWidth(width, Middle(FixedHeight(32, pill)));
}

Ptr Shell::BuildEffectPadsBody(int columns, bool short_)
{
    const int padCount = PerformancePadCount(mState);
    const auto assignments = PadAssignments(mState);
    const bool havePreset = mState.activePreset.has_value();

    if (mPadsDraft.padIndex >= padCount)
    {
        mPadsDraft.padIndex = 0;
    }

    SettleEffectPadDraft(mState, mPadsDraft);

    // ── The Active preset card (.performance-effect-context), dressed as the bank's ──
    auto context = std::make_shared<BankCurrent>(mTheme, Tr("setlist.activePreset"),
                                                 havePreset ? mState.activePreset->name
                                                            : std::string(Tr("setlist.noPresetLoaded")),
                                                 Tr("setlist.tapAssignedPadsToToggle"), false);

    // ── The pads: number, the node's name, and On, Off, Missing or Tap to assign ──
    const float gap = 11.0f;
    std::vector<Ptr> rows;

    for (int start = 0; start < padCount; start += columns)
    {
        std::vector<Ptr> cells;

        for (int index = start; index < std::min(padCount, start + columns); ++index)
        {
            const auto look = DescribeEffectPad(mState, assignments, index);
            const auto state = look.on         ? PerformancePad::State::Current
                               : look.assigned ? PerformancePad::State::Loadable
                                               : PerformancePad::State::Empty;
            auto pad = std::make_shared<PerformancePad>(mTheme, mIcons, index + 1, look.label, state);
            pad->effect = PerformancePad::Effect{look.sub, look.missing, index == mPadsDraft.padIndex};
            pad->onClick = [this, index] { PressEffectPad(index); };

            if (!cells.empty())
            {
                cells.push_back(HGap(gap));
            }

            cells.push_back(pad);
        }

        if (!rows.empty())
        {
            rows.push_back(VGap(gap));
        }

        rows.push_back(Row(cells));
    }

    // ── The assignment panel (.performance-assignment-panel): Pad, Effect type, Node, then Assign
    // and Clear Pad; in a window 920 wide or less, two rows of two ──
    const auto card = [this](Ptr content) {
        return Over(content, el::share(Surface(mTheme.Card(), mTheme.Card(), kPadRadius)));
    };
    const auto nodes = PadAssignableNodes(mState);
    Ptr panel;
    float panelHeight = 56.0f;

    if (!havePreset || nodes.empty())
    {
        auto note = std::make_shared<Text>(
            mTheme, !havePreset ? Tr("setlist.loadAPresetToAssign") : Tr("setlist.addAToggleableEffectToThe"), 12.0f);
        note->Colour(mTheme.TextSecondary()).Alignment(HAlign::Centre);
        panel = card(PadXY(14, 0, Middle(note)));
    }
    else
    {
        const auto field = [this](const char* label, Ptr picker) {
            auto caption = std::make_shared<Text>(mTheme, label, 11.0f, Weight::SemiBold);
            caption->Colour(mTheme.TextSecondary());
            return Col({FixedHeight(15, caption), VGap(5), FixedHeight(32, picker)});
        };
        const auto picker = [this](const std::string& name, const std::string& shown,
                                   std::function<std::vector<MenuItem>()> items) {
            auto p = std::make_shared<PickerField>(mTheme, mIcons);
            p->AccessName(name);
            p->Set(shown);
            p->onClick = [this, items = std::move(items), weak = std::weak_ptr<PickerField>(p)] {
                if (auto self = weak.lock())
                {
                    OpenDropdown(self->Bounds(), items(), std::max(160.0f, self->Bounds().width()));
                }
            };
            return p;
        };

        const auto pad =
            picker(Tr("setlist.pad2"), Tr("common.pad", {{"index", mPadsDraft.padIndex + 1}}), [this, padCount] {
                std::vector<MenuItem> items;

                for (int i = 0; i < padCount; ++i)
                {
                    items.push_back({Tr("common.pad", {{"index", i + 1}}), i == mPadsDraft.padIndex, false, [this, i] {
                                         mPadsDraft.padIndex = i;
                                         Mark(kPage);
                                     }});
                }

                return items;
            });

        const auto types = PadEffectTypeOptions(mState);
        std::string typeShown;

        for (const auto& [type, label] : types)
        {
            typeShown = type == mPadsDraft.effectType ? label : typeShown;
        }

        const auto type = picker(Tr("setlist.effectType"), typeShown, [this, types] {
            std::vector<MenuItem> items;

            for (const auto& [id, label] : types)
            {
                items.push_back({label, id == mPadsDraft.effectType, false, [this, id] {
                                     mPadsDraft.effectType = id;
                                     mPadsDraft.nodeId.clear();
                                     Mark(kPage);
                                 }});
            }

            return items;
        });

        // The nodes of the type picked, each as "Lead Boost · Overdrive".
        std::vector<std::pair<std::string, std::string>> choices;
        std::string nodeShown;

        for (const auto* node : nodes)
        {
            if (mPadsDraft.effectType.empty() || PadEffectType(node->type) == mPadsDraft.effectType)
            {
                choices.emplace_back(node->id, PadNodeLabel(mState, *node));
                nodeShown = node->id == mPadsDraft.nodeId ? choices.back().second : nodeShown;
            }
        }

        const auto node = picker(Tr("common.node"), nodeShown, [this, choices] {
            std::vector<MenuItem> items;

            for (const auto& [id, label] : choices)
            {
                items.push_back({label, id == mPadsDraft.nodeId, false, [this, id] {
                                     mPadsDraft.nodeId = id;
                                     Mark(kPage);
                                 }});
            }

            return items;
        });

        auto assign = std::make_shared<Button>(
            mTheme, Tr("setlist.assign"), [this] { AssignEffectPad(); }, Button::Style::Primary);
        auto clear = std::make_shared<Button>(
            mTheme, Tr("setlist.clearPad"), [this] { ClearEffectPad(); }, Button::Style::Plain);
        assign->TextSize(12.0f).MinWidth(72);
        clear->TextSize(12.0f).MinWidth(84);
        auto actions = FixedHeight(32, Row({Stretch(), assign, HGap(8), clear}));
        const auto bottom = [](Ptr content) { return Col({Stretch(), content}); };

        if (ViewSize().x <= 920.0f)
        {
            panelHeight = 136.0f;
            panel = card(Pad(14, 12, 14, 12,
                             Col({FixedHeight(52, Row({Stretch(field(TrUpper("setlist.pad2"), pad), 0.45), HGap(11),
                                                       Stretch(field(TrUpper("setlist.effectType"), type), 0.9)})),
                                  VGap(8),
                                  FixedHeight(52, Row({Stretch(field(TrUpper("common.node"), node), 1.15), HGap(11),
                                                       Stretch(bottom(actions), 0.9)}))})));
        }
        else
        {
            panelHeight = 78.0f;
            panel = card(Pad(
                14, 12, 14, 12,
                Row({Stretch(field(TrUpper("setlist.pad2"), pad), 0.45), HGap(11),
                     Stretch(field(TrUpper("setlist.effectType"), type), 0.9), HGap(11),
                     Stretch(field(TrUpper("common.node"), node), 1.15), HGap(11), FixedWidth(172, bottom(actions))})));
        }
    }

    const float gapY = short_ ? 10.0f : 14.0f;
    return Col({FixedHeight(short_ ? 84.0f : 104.0f, context), VGap(gapY), Col(rows), VGap(gapY),
                FixedHeight(panelHeight, panel)});
}

void Shell::PressEffectPad(int padIndex)
{
    const guitarfx::GraphNode* node = nullptr;

    switch (TapEffectPad(mState, PadAssignments(mState), padIndex, &node))
    {
    case EffectPadTap::NoPreset:
        ShowToast(Tr("common.noActivePreset"), Tr("setlist.loadAPresetBeforeUsing"), false);
        return;

    case EffectPadTap::Unassigned:
        mPadsDraft.padIndex = padIndex;
        ShowToast(Tr("setlist.padIsUnassigned"), Tr("setlist.chooseAnEffectBelowAnd"), false);
        Mark(kPage);
        return;

    case EffectPadTap::Missing:
        ShowToast(Tr("setlist.assignedEffectMissing"), Tr("setlist.reassignThisPadToA"), false);
        Mark(kPage);
        return;

    case EffectPadTap::Toggle:
        // As a chain card's switch: the engine takes the active preset's node (bypass.ts sends the
        // same preset id) and works out whether the preset is now changed.
        mSession.Commands().SetNodeBypassed(node->id, node->enabled);
        return;
    }
}

void Shell::AssignEffectPad()
{
    if (!mState.activePreset || mState.activePreset->id.empty())
    {
        ShowToast(Tr("common.noActivePreset"), Tr("setlist.loadAPresetBeforeAssigning"), false);
        return;
    }

    const auto assignment = DraftPadAssignment(mState, mPadsDraft);

    if (!assignment)
    {
        ShowToast(Tr("setlist.noAssignableEffects"), Tr("setlist.addAToggleableEffectTo"), false);
        return;
    }

    const auto next =
        WithPadAssignment(PadAssignments(mState), mState.activePreset->id, mPadsDraft.padIndex, assignment);
    mSession.Commands().SetSetting(kPerformancePadAssignmentsSetting, PadAssignmentsJson(next));
    ShowToast(Tr("setlist.padAssigned"),
              Tr("setlist.pad", {{"draftPadIndex", mPadsDraft.padIndex + 1}, {"label", assignment->label}}), false);
    Mark(kPage);
}

void Shell::ClearEffectPad()
{
    // Silent, as the web UI's clearDraftPad.
    if (!mState.activePreset || mState.activePreset->id.empty())
    {
        return;
    }

    const auto next =
        WithPadAssignment(PadAssignments(mState), mState.activePreset->id, mPadsDraft.padIndex, std::nullopt);
    mSession.Commands().SetSetting(kPerformancePadAssignmentsSetting, PadAssignmentsJson(next));
    Mark(kPage);
}
} // namespace nanoq::ui
