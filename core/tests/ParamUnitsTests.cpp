/**
 * ParamUnitsTests.cpp - A control's travel in its parameter's own units (uiclient/ParamUnits.h),
 * which Nano Q's UI Automation range reports and sets, and the key steps of a frequency plot's
 * handles in log frequency.
 */

#include "uiclient/ParamFormat.h"
#include "uiclient/ParamUnits.h"

#include <cmath>
#include <iostream>
#include <string>

namespace uic = guitarfx::uiclient;

namespace
{
int gFailures = 0;

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        std::cerr << "FAIL: " << what << std::endl;
        ++gFailures;
    }
}

bool Near(double a, double b, double tolerance = 1.0e-9)
{
    return std::abs(a - b) <= tolerance;
}

uic::EffectParamInfo Param(double min, double max, double step = 0.0, bool logTaper = false)
{
    uic::EffectParamInfo p;
    p.minValue = min;
    p.maxValue = max;
    p.step = step;
    p.logTaper = logTaper;
    return p;
}

void TestLinear()
{
    const auto gain = uic::ParamUnitsOf(Param(-12.0, 12.0));
    Expect(Near(uic::UnitsToPosition(gain, -6.0), 0.25), "-6 dB of -12..12 is a quarter of the travel");
    Expect(Near(uic::PositionToUnits(gain, 0.25), -6.0), "and back");
    Expect(Near(uic::UnitsToPosition(gain, 40.0), 1.0), "past the top is the top");
    Expect(Near(uic::UnitsToPosition(gain, -40.0), 0.0), "under the bottom is the bottom");
    Expect(Near(uic::UnitsSmallChange(gain, 0.5, 0), 0.24), "an arrow is a hundredth of 24 dB");
    Expect(Near(uic::UnitsLargeChange(gain, 0.5, 0), 2.4), "a page a tenth");
    Expect(Near(uic::UnitsSmallChange(gain, 1.0, 0), 0.24), "at the top too, measured back from it");
}

void TestLogTaper()
{
    // 20 Hz to 20 kHz on a log taper: three decades, the middle at 632 Hz.
    const auto freq = uic::ParamUnitsOf(Param(20.0, 20000.0, 0.0, true));
    Expect(freq.logTaper, "the taper is kept");
    Expect(Near(uic::UnitsToPosition(freq, 632.4555320336759), 0.5, 1.0e-9), "632 Hz is half way");
    Expect(Near(uic::PositionToUnits(freq, 0.5), 632.4555320336759, 1.0e-6), "and back");

    const auto info = Param(20.0, 20000.0, 0.0, true);

    for (const double hz : {20.0, 100.0, 1234.5, 20000.0})
    {
        Expect(Near(uic::UnitsToPosition(freq, hz), uic::ParamValueToPosition(info, hz)),
               "the travel is ParamValueToPosition's at " + std::to_string(hz));
    }

    // A hundredth of three decades is a ratio of 10^0.03 from where it is.
    const double ratio = std::pow(10.0, 0.03);
    Expect(Near(uic::UnitsSmallChange(freq, 0.0, 0), 20.0 * (ratio - 1.0), 1.0e-9), "a small step at 20 Hz");
    Expect(Near(uic::UnitsSmallChange(freq, uic::UnitsToPosition(freq, 1000.0), 0), 1000.0 * (ratio - 1.0), 1.0e-6),
           "and fifty times that at 1 kHz");
}

void TestSteps()
{
    const auto semis = uic::ParamUnitsOf(Param(-24.0, 24.0, 1.0));
    Expect(Near(uic::UnitsSmallChange(semis, 0.5, 0), 1.0), "a stepped parameter's small step is its step");

    const auto mode = uic::ParamUnitsOf(Param(0.0, 4.0, 1.0));
    Expect(Near(uic::UnitsSmallChange(mode, 0.0, 5), 1.0), "an enum of five moves one choice");
    Expect(Near(uic::UnitsLargeChange(mode, 0.0, 5), 1.0), "and a page is never less than a choice");

    const auto wide = uic::ParamUnitsOf(Param(0.0, 100.0));
    Expect(Near(uic::UnitsSmallChange(wide, 0.3, 0), 1.0), "a percentage moves by one");
}

void TestLogFrequencySteps()
{
    // Coarse: a hundredth of 20 Hz-20 kHz up from 1 kHz.
    Expect(uic::StepLogFrequency(1000.0, 0.01, 20.0, 20000.0, false) == 1072.0, "an arrow up from 1 kHz");
    Expect(uic::StepLogFrequency(1000.0, -0.01, 20.0, 20000.0, false) == 933.0, "and down");
    // Fine at the bottom: 20 Hz times 10^0.003 rounds back to 20, so it moves a whole hertz.
    Expect(uic::StepLogFrequency(20.0, 0.001, 20.0, 20000.0, false) == 21.0, "a fine step at 20 Hz still moves");
    Expect(uic::StepLogFrequency(21.0, -0.001, 20.0, 20000.0, false) == 20.0, "and back");
    Expect(uic::StepLogFrequency(20.0, -0.01, 20.0, 20000.0, false) == 20.0, "the bottom holds");
    Expect(uic::StepLogFrequency(20000.0, 0.01, 20.0, 20000.0, false) == 20000.0, "the top holds");
    // The ratio is the band's own range: 40 Hz-1 kHz is 1.4 decades.
    Expect(uic::StepLogFrequency(200.0, 0.1, 40.0, 1000.0, false) == std::round(200.0 * std::pow(25.0, 0.1)),
           "a page is a tenth of the band's own range");
    // A crossover reads in tens from 1 kHz.
    Expect(uic::StepLogFrequency(3000.0, 0.001, 600.0, 12000.0, true) == 3010.0, "a crossover moves in tens up there");
    Expect(uic::StepLogFrequency(995.0, 0.01, 600.0, 12000.0, true) == 1030.0, "into the tens");
    Expect(uic::StepLogFrequency(500.0, 0.001, 150.0, 5000.0, true) == 502.0, "and whole hertz under 1 kHz");
    Expect(uic::StepLogFrequency(10.0, 0.01, 20.0, 20000.0, false) == 21.0, "out of range starts from the range");
}

void TestLinearSteps()
{
    Expect(Near(uic::StepLinear(0.0, 0.01, -12.0, 12.0, 0.1), 0.2), "a gain arrow, to a tenth of a dB");
    Expect(Near(uic::StepLinear(0.0, 0.001, -12.0, 12.0, 0.1), 0.1), "a fine one still moves a tenth");
    Expect(Near(uic::StepLinear(0.0, -0.001, -12.0, 12.0, 0.1), -0.1), "down too");
    Expect(Near(uic::StepLinear(11.95, 0.1, -12.0, 12.0, 0.1), 12.0), "kept at the top");
    Expect(Near(uic::StepLinear(-12.0, -0.1, -12.0, 12.0, 0.1), -12.0), "and the bottom");
}
} // namespace

int main()
{
    TestLinear();
    TestLogTaper();
    TestSteps();
    TestLogFrequencySteps();
    TestLinearSteps();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)" << std::endl;
        return 1;
    }

    std::cout << "ParamUnitsTests passed" << std::endl;
    return 0;
}
