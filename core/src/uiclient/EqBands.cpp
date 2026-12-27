#include "uiclient/EqBands.h"

#include "dsp/FiniteCheck.h"
#include "dsp/effects/ParametricEQEffect.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cmath>
#include <iterator>

namespace guitarfx::uiclient
{
namespace
{
namespace eq = guitarfx::parametric_eq;

static_assert(kEqStandardBands == static_cast<int>(eq::kMinBands) && kEqMaxBands == static_cast<int>(eq::kMaxBands));

const eq::BandLayout& LayoutOf(int band)
{
    return eq::kBands[static_cast<std::size_t>(std::clamp(band, 0, kEqMaxBands - 1))];
}

double Value(const EqParams& params, std::size_t param)
{
    const auto& spec = eq::kParams[param];
    const auto it = params.find(spec.id);
    return eq::HeldValue(spec, it != params.end() ? it->second : spec.defaultValue);
}

bool HasGain(eq::BandType type)
{
    return type == eq::BandType::Bell || type == eq::BandType::LowShelf || type == eq::BandType::HighShelf;
}
} // namespace

int EqBandCount(const EqParams& params)
{
    return static_cast<int>(eq::kBandCounts[static_cast<std::size_t>(Value(params, eq::kBandsParam))]);
}

std::vector<std::string> EqBandChoices()
{
    return {eq::kBandCountLabels.begin(), eq::kBandCountLabels.end()};
}

EqBand DescribeEqBand(const EqParams& params, int band)
{
    static constexpr const char* kLabels[] = {"common.low", "common.lowMid", "common.highMid", "common.high"};
    const auto& layout = LayoutOf(band);
    EqBand result;
    result.label = band < kEqStandardBands ? std::string(Tr(kLabels[std::max(band, 0)]))
                                           : Tr("effects.bandNumber", {{"number", std::to_string(band + 1)}});
    result.gainKey = eq::kParams[layout.gain].id;
    result.freqKey = eq::kParams[layout.freq].id;
    result.qKey = eq::kParams[layout.q].id;

    if (layout.type < eq::kParams.size())
    {
        result.typeKey = eq::kParams[layout.type].id;
        result.typeValue = static_cast<int>(Value(params, layout.type));
    }

    result.hasGain = HasGain(layout.types[static_cast<std::size_t>(result.typeValue)]);
    return result;
}

std::vector<std::string> EqBandTypeLabels(int band)
{
    std::vector<std::string> labels;

    for (const auto type : LayoutOf(band).types)
    {
        // The outer bands have one shelf each, so theirs is just "Shelf".
        const bool outer = band < kEqStandardBands;

        switch (type)
        {
        case eq::BandType::Bell:
            labels.emplace_back(Tr("common.bell"));
            break;
        case eq::BandType::LowShelf:
            labels.emplace_back(outer ? Tr("common.shelf") : Tr("effects.lowShelf"));
            break;
        case eq::BandType::HighShelf:
            labels.emplace_back(outer ? Tr("common.shelf") : Tr("effects.highShelf"));
            break;
        case eq::BandType::LowCut:
            labels.emplace_back(Tr("effects.lowCut"));
            break;
        case eq::BandType::HighCut:
            labels.emplace_back(Tr("effects.highCut"));
            break;
        case eq::BandType::Notch:
            labels.emplace_back(Tr("effects.notch"));
            break;
        }
    }

    return labels;
}

std::vector<std::string> EqBandTypeIcons(int band)
{
    std::vector<std::string> icons;

    for (const auto type : LayoutOf(band).types)
    {
        icons.emplace_back(eq::TypeIcon(type));
    }

    return icons;
}

int EqBandOfParam(const std::string& key)
{
    const std::size_t param = FindParamSpec(eq::kParams, key);

    if (param == eq::kParams.size())
    {
        return -1;
    }

    const auto it = std::find_if(eq::kBands.begin(), eq::kBands.end(), [param](const eq::BandLayout& layout) {
        return param == layout.gain || param == layout.freq || param == layout.q || param == layout.type;
    });
    return it != eq::kBands.end() ? static_cast<int>(std::distance(eq::kBands.begin(), it)) : -1;
}

bool IsEqShaping(const EqParams& params)
{
    for (int band = 0; band < EqBandCount(params); ++band)
    {
        if (!DescribeEqBand(params, band).hasGain || std::abs(Value(params, LayoutOf(band).gain)) > 0.05)
        {
            return true;
        }
    }

    return false;
}
} // namespace guitarfx::uiclient
