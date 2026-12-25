// The input meters read what the rigs hear: the input the mode picks, or the inputs a rig is
// routed to, and the converter's own clipping whatever the fold and the levelling trim do to it.

#include "dsp/MultiPresetMixer.h"
#include "dsp/effects/BuiltinEffects.h"
#include "presets/PresetTypes.h"
#include "resources/ResourceLibrary.h"

#include <cmath>
#include <iostream>
#include <string>
#include <vector>

using namespace guitarfx;

namespace
{
constexpr double kSampleRate = 48000.0;
constexpr int kBlock = 128;

int gFailures = 0;

void Check(bool condition, const std::string& what)
{
    std::cout << (condition ? "  [PASS] " : "  [FAIL] ") << what << "\n";
    gFailures += condition ? 0 : 1;
}

Preset MakePassThroughPreset(const std::string& id)
{
    Preset preset;
    preset.id = id;
    preset.name = id;
    preset.graph.nodes.push_back({"in", kNodeTypeInput, "", "Input", true});
    preset.graph.nodes.push_back({"out", kNodeTypeOutput, "", "Output", true});
    preset.graph.edges.push_back({"in", "out", 0, 0, 1.0});
    return preset;
}

struct Rig
{
    MultiPresetMixer mixer;
    ResourceLibrary library;

    explicit Rig(int inputs = 2)
    {
        mixer.SetResourceLibrary(&library);
        mixer.SetAudioChannelCounts(inputs, 2);
        mixer.Prepare(kSampleRate, kBlock);
        const Preset preset = MakePassThroughPreset("a");
        mixer.AddActivePreset(preset, preset.id, preset.name);
    }

    /// Levels of a block with these constant values on the two inputs.
    MultiPresetMixer::SignalDiagnosticsSnapshot Play(float left, float right, bool hasRight = true)
    {
        std::vector<float> inL(kBlock, left);
        std::vector<float> inR(kBlock, right);
        std::vector<float> outL(kBlock);
        std::vector<float> outR(kBlock);
        float* inputs[2] = {inL.data(), hasRight ? inR.data() : nullptr};
        float* outputs[2] = {outL.data(), outR.data()};
        (void)mixer.GetSignalDiagnosticsSnapshot(); // starts a new span
        mixer.Process(inputs, outputs, kBlock);
        return mixer.GetSignalDiagnosticsSnapshot();
    }
};

bool Near(double value, double expected)
{
    return std::abs(value - expected) < 1.0e-4;
}

void TestMonoShowsTheChosenInput()
{
    std::cout << "\n[Test] Mono meters the input the mode picks\n";
    Rig rig;
    rig.mixer.SetMonoMode(true);
    rig.mixer.SetInputChannel(MultiPresetMixer::kInputChannelLeft);
    auto levels = rig.Play(0.0f, 0.5f);
    Check(levels.input.peak == 0.0 && levels.rawInput.peak == 0.0, "Input 1: a guitar on input 2 reads silence");
    levels = rig.Play(0.25f, 0.5f);
    Check(Near(levels.input.peak, 0.25) && Near(levels.input.rms, 0.25), "Input 1: reads input 1");

    rig.mixer.SetInputChannel(MultiPresetMixer::kInputChannelRight);
    levels = rig.Play(0.5f, 0.0f);
    Check(levels.input.peak == 0.0, "Input 2: a guitar on input 1 reads silence");
    levels = rig.Play(0.5f, 0.125f);
    Check(Near(levels.input.peak, 0.125), "Input 2: reads input 2");

    rig.mixer.SetInputChannel(MultiPresetMixer::kInputChannelSum);
    levels = rig.Play(0.0f, 0.5f);
    Check(Near(levels.input.peak, 0.25), "Sum: reads both added up");

    Rig oneInput(1);
    levels = oneInput.Play(0.4f, 0.0f, false);
    Check(Near(levels.input.peak, 0.4) && Near(levels.input.rms, 0.4), "a device with one input reads that one");
}

void TestStereoFollowsTheRouting()
{
    std::cout << "\n[Test] Stereo meters the inputs a rig listens to\n";
    Rig rig;
    rig.mixer.SetMonoMode(false);
    auto levels = rig.Play(0.0f, 0.5f);
    Check(Near(levels.input.peak, 0.5), "either input moves it when the rig hears both");

    rig.mixer.SetPresetInputSource("a", PresetInputSource::Input1);
    levels = rig.Play(0.0f, 0.5f);
    Check(levels.input.peak == 0.0, "a rig on input 1 alone: input 2 reads silence");
    levels = rig.Play(0.25f, 0.5f);
    Check(Near(levels.input.peak, 0.25), "and input 1 reads");

    const Preset second = MakePassThroughPreset("b");
    rig.mixer.AddActivePreset(second, second.id, second.name);
    rig.mixer.SetPresetInputSource("b", PresetInputSource::Input2);
    levels = rig.Play(0.25f, 0.5f);
    Check(Near(levels.input.peak, 0.5), "a second rig on input 2 brings input 2 in");

    rig.mixer.SetPresetMute("b", true);
    levels = rig.Play(0.25f, 0.5f);
    Check(Near(levels.input.peak, 0.5), "muting that rig does not stop the meter");

    rig.mixer.SetDualMono(true);
    levels = rig.Play(0.6f, 0.5f);
    Check(Near(levels.input.peak, 0.6), "dual mono reads both");
}

void TestTrimAndClipping()
{
    std::cout << "\n[Test] The meter is after the levelling trim, and clipping is the converter's\n";
    Rig rig;
    rig.mixer.SetMonoMode(true);
    rig.mixer.SetInputChannel(MultiPresetMixer::kInputChannelLeft);
    rig.mixer.SetUserInputCalibrationGainDb(-6.0);
    const double trim = std::pow(10.0, -6.0 / 20.0);
    auto levels = rig.Play(0.5f, 0.0f);
    Check(Near(levels.input.peak, 0.5 * trim) && Near(levels.rawInput.peak, 0.5),
          "the meter shows the trimmed level, the untrimmed one is still there");

    levels = rig.Play(1.2f, 0.0f);
    Check(levels.input.peak < 1.0 && levels.input.clipCount == kBlock, "a trim does not hide a clipped input");
    levels = rig.Play(0.5f, 1.2f);
    Check(levels.input.clipCount == 0, "clipping on an input nobody hears is not shown");

    rig.mixer.SetUserInputCalibrationGainDb(0.0);
    rig.mixer.SetInputChannel(MultiPresetMixer::kInputChannelSum);
    levels = rig.Play(0.0f, 1.2f);
    Check(Near(levels.input.peak, 0.6) && levels.input.clipCount == kBlock, "nor does adding the inputs up hide it");
}
} // namespace

int main()
{
    RegisterAllEffects();
    TestMonoShowsTheChosenInput();
    TestStereoFollowsTheRouting();
    TestTrimAndClipping();

    if (gFailures > 0)
    {
        std::cerr << "\n" << gFailures << " test(s) failed.\n";
        return 1;
    }

    std::cout << "\nAll InputMeterTests passed.\n";
    return 0;
}
