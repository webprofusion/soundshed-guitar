// The global transpose's settings, under its knob (transposeSettings.ts): every parameter of the
// Transpose effect, from the engine's own definitions, and Reset to defaults.

#include "ui/shell/Shell.h"

namespace nanoq::ui
{
using guitarfx::uiclient::EffectParamInfo;
namespace guids = guitarfx::EffectGuids;

void Shell::SetGlobalTransposeSemitones(double value)
{
    const auto semitones = std::round(value);
    auto& commands = mSession.Commands();
    commands.SetGlobalChainParam("transpose.semitones", semitones);
    commands.SetGlobalChainToggle("transpose.enabled", semitones != 0.0);
}

void Shell::OpenGlobalTranspose(el::rect anchor)
{
    MakeRoom();
    std::vector<EffectParamInfo> params;

    if (const auto* type = mState.FindEffectType(guids::kTranspose))
    {
        params = type->parameters;
    }

    for (auto& info : params)
    {
        // The global transpose's reach, narrower than the effect's, which goes down three octaves.
        if (info.key == "semitones")
        {
            info.minValue = -12.0;
            info.maxValue = 12.0;
        }
    }

    FlyoutBinding binding;
    binding.value = [this](const EffectParamInfo& info) {
        if (const auto* node = mState.globalChain.preChainGraph.FindNode("global_transpose"))
        {
            if (const auto it = node->params.find(info.key); it != node->params.end())
            {
                return it->second;
            }
        }

        return info.defaultValue;
    };
    binding.apply = [this](const std::string& key, double value, bool) {
        if (key == "semitones")
        {
            SetGlobalTransposeSemitones(value);
        }
        else
        {
            mSession.Commands().SetGlobalChainParam("transpose." + key, value);
        }
    };
    binding.hint = [](const EffectParamInfo& info) -> std::string {
        if (info.key == "engine")
        {
            return Tr("audio.transposeEngineHint");
        }

        if (info.key == "smoothChords")
        {
            return Tr("audio.transposeSmoothChordsHint");
        }

        return info.key == "toneCorrection" ? std::string(Tr("audio.transposeToneCorrectionHint")) : std::string();
    };

    auto title = std::make_shared<Text>(mTheme, Upper(Tr("common.transpose2")), 11.0f, Weight::SemiBold);
    title->Colour(mTheme.DarkOr(el::rgba(220, 227, 243, 200), mTheme.TextSecondary()));
    const auto rule = [this] { return FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())); };
    auto reset = std::make_shared<Button>(
        mTheme, Tr("settings.resetToDefaults"),
        [params, apply = binding.apply] {
            for (const auto& info : params)
            {
                apply(info.key, info.defaultValue, true);
            }
        },
        Button::Style::Flat);
    reset->TextSize(11.0f);

    Ptr rows = Col({FixedHeight(26, Row({Middle(title), Stretch()})), rule(), VGap(6),
                    BuildFlyoutParamRows(params, binding), VGap(8), rule(), FixedHeight(34, Row({Stretch(), reset}))});
    const float height = 26.0f + 1.0f + 6.0f + FlyoutParamRowsHeight(params) + 8.0f + 1.0f + 34.0f;

    // A window too short for them all scrolls the rows.
    const float room = std::max(160.0f, ViewSize().y - 32.0f);

    if (height + 18.0f > room)
    {
        rows = VScroll(Pad(0, 0, 10, 0, rows));
    }

    ShowPopover(Pad(12, 10, 12, 8, rows), anchor, std::min(300.0f, ViewSize().x - 24.0f),
                std::min(height + 18.0f, room));
}
} // namespace nanoq::ui
