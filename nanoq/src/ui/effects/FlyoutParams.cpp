// A settings flyout's parameter rows, as the web UI builds them (flyoutParamControls.ts): one row
// per parameter from the engine's own definitions, label | control | value. The control is a
// small knob, a switch for a two-way parameter, or a picker for one the engine marks
// `control: "picker"`, which spans the control and value columns. A binding says where values
// come from and where a change goes, so the same rows serve the global gate and
// transpose, and Pickup Match.

#include "ui/dialogs/DialogChrome.h"
#include "ui/effects/EnumPicker.h"
#include "ui/shell/Shell.h"

#include "uiclient/ParamFormat.h"

namespace nanoq::ui
{
using guitarfx::uiclient::EffectParamInfo;

namespace
{
/// A row's height: 38, and a picker's 46, its trigger 40 tall (.enum-picker-trigger).
constexpr float kRowHeight = 38.0f, kPickerRowHeight = 46.0f;

bool IsPickerRow(const EffectParamInfo& info)
{
    return info.control == "picker" && !info.labels.empty();
}
} // namespace

float Shell::FlyoutParamRowsHeight(const std::vector<EffectParamInfo>& params)
{
    float height = 0.0f;

    for (const auto& info : params)
    {
        height += IsPickerRow(info) ? kPickerRowHeight : kRowHeight;
    }

    return height;
}

Ptr Shell::BuildFlyoutParamRows(const std::vector<EffectParamInfo>& params, const FlyoutBinding& binding)
{
    namespace pf = guitarfx::uiclient;
    std::vector<Ptr> rows;

    for (const auto& info : params)
    {
        auto label = std::make_shared<Text>(mTheme, info.name.empty() ? info.key : info.name, 12.0f, Weight::Medium);
        label->Colour(mTheme.TextSecondary());
        auto value = std::make_shared<Text>(mTheme, "", 11.0f, Weight::Medium);
        value->Colour(mTheme.TextMuted()).Alignment(HAlign::Right);
        const auto current = [info, read = binding.value] { return read(info); };
        mLive.Bind(value, [current, info] { return pf::FormatFlyoutParamValue(info, current()); }, &Text::Set);
        const std::string hint = binding.hint ? binding.hint(info) : std::string();
        Ptr control;

        // A picker spans the control and value columns, label 1 : picker 2 (.flyout-param-row.is-picker):
        // its choice's picture, name and kind; a tap opens the enum picker over the flyout.
        if (IsPickerRow(info))
        {
            auto picker = std::make_shared<EnumPickerTrigger>(mTheme, mIcons, info);
            picker->AccessName(info.name);
            picker->onClick = [this, info, current, apply = binding.apply,
                               weak = std::weak_ptr<EnumPickerTrigger>(picker)] {
                if (const auto p = weak.lock())
                {
                    OpenEnumChooser(
                        info, p->Bounds(), current(),
                        [info, apply](std::size_t i) { apply(info.key, pf::EnumLabelValue(info, i), true); }, true);
                }
            };
            mLive.Bind(
                picker, [current, info] { return pf::EnumLabelIndex(info, current()); }, &EnumPickerTrigger::Set);
            // No minimum and no cap on either, so the split is the stretch's 1 : 2 (min-width: 0).
            rows.push_back(FixedHeight(kPickerRowHeight,
                                       Row({Stretch(WidthRange(0.0f, 1.0e6f, Middle(label)), 1.0), HGap(8),
                                            Stretch(WidthRange(0.0f, 1.0e6f, Middle(FixedHeight(40, picker))), 2.0)})));
            continue;
        }

        if (pf::IsSwitchParam(info))
        {
            auto toggle = std::make_shared<ToggleSwitch>(mTheme);
            toggle->AccessName(info.name);

            if (!hint.empty())
            {
                toggle->Tooltip(hint);
            }

            toggle->onClick = [info, current, apply = binding.apply] {
                apply(info.key, current() >= 0.5 ? info.minValue : info.maxValue, true);
            };
            mLive.Bind(toggle, [current] { return current() >= 0.5; }, &ToggleSwitch::Set);
            control = toggle;
        }
        else
        {
            auto knob = std::make_shared<ParamKnob>(mTheme, info.name);
            knob->Bare(30.0f);

            if (!hint.empty())
            {
                knob->Tooltip(hint);
            }

            knob->Units(pf::ParamUnitsOf(info));
            knob->onChange = [info, apply = binding.apply](double position) {
                apply(info.key, pf::SnapParamValue(info, pf::ParamPositionToValue(info, position)), true);
            };
            knob->onReset = [info, apply = binding.apply] { apply(info.key, info.defaultValue, true); };
            mLive.Bind(knob, current, [info](ParamKnob& k, double v) {
                k.Update(pf::ParamValueToPosition(info, v), pf::FormatFlyoutParamValue(info, v));
            });
            control = knob;
        }

        rows.push_back(FixedHeight(kRowHeight, Row({Middle(label), HGap(8), FixedWidth(40, Centred(control)),
                                                    FixedWidth(76, Middle(value))})));
    }

    return Col(rows);
}
} // namespace nanoq::ui
