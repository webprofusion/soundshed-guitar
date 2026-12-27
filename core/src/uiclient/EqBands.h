#pragma once

// The parametric EQ's bands as a native UI edits them: the web UI's eqBands.ts, read from the
// effect's own tables (dsp/effects/ParametricEQEffect.h) so there is no second copy of them.

#include <cstddef>
#include <map>
#include <string>
#include <vector>

namespace guitarfx::uiclient
{
using EqParams = std::map<std::string, double>;

/// The bands the EQ always plays; the rest play while its Bands setting is 6 or 8. With more than
/// these there is no room for every band's controls at once, so a UI shows one band's.
inline constexpr int kEqStandardBands = 4;
inline constexpr int kEqMaxBands = 8;
inline constexpr const char* kEqBandsKey = "bands";

/// One band with the EQ's parameters as they are.
struct EqBand
{
    std::string label;
    std::string gainKey, freqKey, qKey;
    std::string typeKey; // empty for a band that is always a bell
    int typeValue = 0;
    bool hasGain = true; // a cut and a notch have none
};

/// How many bands play: 4, 6 or 8. `EqBandChoices` lists those, in the Bands setting's value order.
[[nodiscard]] int EqBandCount(const EqParams& params);
[[nodiscard]] std::vector<std::string> EqBandChoices();

[[nodiscard]] EqBand DescribeEqBand(const EqParams& params, int band);

/// What the band's type parameter picks from, in value order.
[[nodiscard]] std::vector<std::string> EqBandTypeLabels(int band);

/// And the picture beside each: its curve, as the engine names it for its own pickers.
[[nodiscard]] std::vector<std::string> EqBandTypeIcons(int band);

/// The band `key` belongs to, or -1 for a parameter that is no one band's.
[[nodiscard]] int EqBandOfParam(const std::string& key);

/// Whether any band that plays changes the sound: a gain off 0 dB, or a cut or a notch.
[[nodiscard]] bool IsEqShaping(const EqParams& params);
} // namespace guitarfx::uiclient
