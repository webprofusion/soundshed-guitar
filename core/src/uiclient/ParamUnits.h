#pragma once

/**
 * ParamUnits.h - A control's travel in its parameter's own units, for assistive technology:
 * Nano Q's UI Automation range reads a gain knob as -6 dB of -12 to 12 rather than 25 of 0 to
 * 100, and a screen reader sets it in dB. The travel maps through the parameter's taper
 * (ParamFormat.h ParamValueToPosition), as the knob's does.
 *
 * Also where the keys move a handle on a frequency plot (Nano Q's EQ and multi-band plots): in
 * log frequency, as the plots are drawn, and always far enough to change what it shows.
 */

namespace guitarfx::uiclient
{
struct EffectParamInfo;

/// A parameter's range, enough to put a control's travel (0..1) into units and back.
struct ParamUnits
{
    double minimum = 0.0;
    double maximum = 1.0;
    /// The parameter's own step; 0 for a smooth one.
    double step = 0.0;
    bool logTaper = false;

    bool operator==(const ParamUnits&) const = default;
};

[[nodiscard]] ParamUnits ParamUnitsOf(const EffectParamInfo& param);

/// Where `value` sits on the travel (0..1), through the taper; outside the range, at its end.
[[nodiscard]] double UnitsToPosition(const ParamUnits& units, double value);
/// The value at `position` (0..1) on the travel.
[[nodiscard]] double PositionToUnits(const ParamUnits& units, double position);

/// One small step of a control at `position`, in units: one of `steps` positions for a stepped
/// control, the parameter's own step, or else a hundredth of the travel (an arrow key's step) on
/// from where it is, which a log taper makes larger towards the top.
[[nodiscard]] double UnitsSmallChange(const ParamUnits& units, double position, int steps);
/// A page's step (Page Up): a tenth of the travel on from `position`, or one position of `steps`
/// where that is more.
[[nodiscard]] double UnitsLargeChange(const ParamUnits& units, double position, int steps);

/// A handle on a log-frequency plot moved by a key: `fraction` (negative down) of the log span
/// from `minHz` to `maxHz`, rounded to whole hertz (to tens from 1 kHz up with `tensAboveKHz`) and
/// at least one of those from where it was, so a fine step at the bottom still moves. Kept in the
/// range.
[[nodiscard]] double StepLogFrequency(double freq, double fraction, double minHz, double maxHz, bool tensAboveKHz);

/// A value moved by `fraction` (negative down) of `minimum`..`maximum`, rounded to `quantum` and at
/// least one quantum from where it was. Kept in the range.
[[nodiscard]] double StepLinear(double value, double fraction, double minimum, double maximum, double quantum);
} // namespace guitarfx::uiclient
