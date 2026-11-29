// ParamUnits.cpp - a control's travel in its parameter's units, and a plot handle's key steps
// (see ParamUnits.h).

#include "uiclient/ParamUnits.h"

#include "uiclient/ParamFormat.h"

#include <algorithm>
#include <cmath>

namespace guitarfx::uiclient
{
namespace
{
/// The range as a parameter, so the travel goes through ParamFormat's own mapping.
EffectParamInfo AsParam(const ParamUnits& units)
{
    EffectParamInfo param;
    param.minValue = units.minimum;
    param.maxValue = units.maximum;
    param.step = units.step;
    param.logTaper = units.logTaper;
    return param;
}

/// The units between `position` and `fraction` of the travel on from it (back from the top).
double SpanAt(const ParamUnits& units, double position, double fraction)
{
    const double from = std::clamp(position, 0.0, 1.0);
    const double to = from + fraction <= 1.0 ? from + fraction : from - fraction;
    return std::abs(PositionToUnits(units, to) - PositionToUnits(units, from));
}

/// `next` rounded to `quantum`, moved a whole quantum past `from` if rounding took it back there.
double RoundAway(double from, double next, double quantum)
{
    double rounded = std::round(next / quantum) * quantum;

    if (next > from && rounded <= from)
    {
        rounded = std::round(from / quantum) * quantum + quantum;
    }
    else if (next < from && rounded >= from)
    {
        rounded = std::round(from / quantum) * quantum - quantum;
    }

    return rounded;
}
} // namespace

ParamUnits ParamUnitsOf(const EffectParamInfo& param)
{
    return {param.minValue, param.maxValue, param.step, param.logTaper};
}

double UnitsToPosition(const ParamUnits& units, double value)
{
    return ParamValueToPosition(AsParam(units), value);
}

double PositionToUnits(const ParamUnits& units, double position)
{
    return ParamPositionToValue(AsParam(units), position);
}

double UnitsSmallChange(const ParamUnits& units, double position, int steps)
{
    if (steps > 1)
    {
        return std::abs(units.maximum - units.minimum) / static_cast<double>(steps - 1);
    }

    if (units.step > 0.0)
    {
        return units.step;
    }

    return SpanAt(units, position, 0.01);
}

double UnitsLargeChange(const ParamUnits& units, double position, int steps)
{
    const double page = SpanAt(units, position, 0.1);
    return steps > 1 ? std::max(page, UnitsSmallChange(units, position, steps)) : page;
}

double StepLogFrequency(double freq, double fraction, double minHz, double maxHz, bool tensAboveKHz)
{
    const double lo = std::max(1.0, std::min(minHz, maxHz));
    const double hi = std::max(lo, std::max(minHz, maxHz));
    const double from = std::clamp(freq, lo, hi);
    const double next = from * std::pow(hi / lo, fraction);
    // The quantum where the handle lands: a stepped crossover reads in tens of hertz from 1 kHz.
    const double quantum = tensAboveKHz && std::max(from, next) >= 1000.0 ? 10.0 : 1.0;
    return std::clamp(RoundAway(from, next, quantum), lo, hi);
}

double StepLinear(double value, double fraction, double minimum, double maximum, double quantum)
{
    const double lo = std::min(minimum, maximum);
    const double hi = std::max(minimum, maximum);
    const double from = std::clamp(value, lo, hi);
    const double next = from + fraction * (hi - lo);
    return std::clamp(quantum > 0.0 ? RoundAway(from, next, quantum) : next, lo, hi);
}
} // namespace guitarfx::uiclient
