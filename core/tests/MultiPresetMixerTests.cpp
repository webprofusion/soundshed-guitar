#include "dsp/MultiPresetMixer.h"
#include "dsp/EffectGuids.h"
#include "presets/PresetTypes.h"
#include "resources/ResourceLibrary.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <iostream>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

using namespace guitarfx;

static constexpr double kTestSampleRate = 48000.0;
static constexpr int kTestBlockSize = 64;

static Preset MakePassthroughPreset(const std::string& id)
{
    Preset preset;
    preset.id = id;
    preset.name = id;

    GraphNode in;
    in.id = "in";
    in.type = kNodeTypeInput;

    GraphNode out;
    out.id = "out";
    out.type = kNodeTypeOutput;

    GraphEdge e;
    e.from = in.id;
    e.to = out.id;

    preset.graph.nodes = {in, out};
    preset.graph.edges = {e};
    return preset;
}

static Preset MakeLinearPreset(const std::string& id, const std::vector<std::string>& nodeTypes)
{
    Preset preset;
    preset.id = id;
    preset.name = id;

    GraphNode in{"in", kNodeTypeInput, "", "Input", true};
    GraphNode out{"out", kNodeTypeOutput, "", "Output", true};

    preset.graph.nodes.push_back(in);
    std::string prevId = in.id;
    int idx = 0;

    for (const auto& type : nodeTypes)
    {
        GraphNode node;
        node.id = "n" + std::to_string(idx++);
        node.type = type;
        node.enabled = true;
        preset.graph.nodes.push_back(node);

        GraphEdge edge{prevId, node.id, 0, 0, 1.0};
        preset.graph.edges.push_back(edge);
        prevId = node.id;
    }

    preset.graph.nodes.push_back(out);
    preset.graph.edges.push_back({prevId, out.id, 0, 0, 1.0});
    return preset;
}

static bool GraphHasNodeType(const SignalGraph& graph, const std::string& nodeType)
{
    return std::any_of(graph.nodes.begin(), graph.nodes.end(),
                       [&](const GraphNode& node) { return node.type == nodeType; });
}

int main()
{
    bool allPassed = true;

    // Pan/mix smoke test
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        auto pL = MakePassthroughPreset("pL");
        auto pR = MakePassthroughPreset("pR");
        const bool okL = mixer.AddActivePreset(pL, "pL", "LeftPreset");
        const bool okR = mixer.AddActivePreset(pR, "pR", "RightPreset");

        if (!okL || !okR)
        {
            std::cerr << "Failed to add passthrough presets" << std::endl;
            return 1;
        }

        mixer.SetPresetPan("pL", -1.0); // hard left
        mixer.SetPresetPan("pR", +1.0); // hard right
        mixer.SetPresetMix("pL", 0.5);
        mixer.SetPresetMix("pR", 0.5);

        std::vector<float> inL(static_cast<size_t>(kTestBlockSize), 1.0f);
        std::vector<float> inR(static_cast<size_t>(kTestBlockSize), 1.0f);
        std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outR(static_cast<size_t>(kTestBlockSize), 0.0f);

        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};

        mixer.Process(inputs, outputs, kTestBlockSize);

        for (int i = 0; i < kTestBlockSize; ++i)
        {
            if (std::fabs(outL[static_cast<size_t>(i)] - 0.5f) > 1e-4f ||
                std::fabs(outR[static_cast<size_t>(i)] - 0.5f) > 1e-4f)
            {
                std::cerr << "Pan/mix mismatch at sample " << i << ": L=" << outL[static_cast<size_t>(i)]
                          << " R=" << outR[static_cast<size_t>(i)] << std::endl;
                allPassed = false;
                break;
            }
        }

        if (allPassed)
        {
            std::cout << "MultiPresetMixer pan/mix test passed" << std::endl;
        }
    }

    // Switching processing mode should not change output for the same input block
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        auto pL = MakePassthroughPreset("threadL");
        auto pR = MakePassthroughPreset("threadR");

        if (!mixer.AddActivePreset(pL, "threadL", "ThreadLeft") || !mixer.AddActivePreset(pR, "threadR", "ThreadRight"))
        {
            std::cerr << "Failed to add threading-mode presets" << std::endl;
            allPassed = false;
        }

        mixer.SetPresetPan("threadL", -1.0);
        mixer.SetPresetPan("threadR", +1.0);
        mixer.SetPresetMix("threadL", 0.5);
        mixer.SetPresetMix("threadR", 0.5);

        std::vector<float> inL(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> inR(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> outMtL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outMtR(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outStL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outStR(static_cast<size_t>(kTestBlockSize), 0.0f);

        float* inputs[2] = {inL.data(), inR.data()};
        float* outputsMt[2] = {outMtL.data(), outMtR.data()};
        float* outputsSt[2] = {outStL.data(), outStR.data()};

        mixer.SetMultiThreadedProcessingEnabled(true);
        mixer.Process(inputs, outputsMt, kTestBlockSize);

        mixer.SetMultiThreadedProcessingEnabled(false);
        mixer.Process(inputs, outputsSt, kTestBlockSize);

        for (int i = 0; i < kTestBlockSize; ++i)
        {
            if (std::fabs(outMtL[static_cast<size_t>(i)] - outStL[static_cast<size_t>(i)]) > 1e-6f ||
                std::fabs(outMtR[static_cast<size_t>(i)] - outStR[static_cast<size_t>(i)]) > 1e-6f)
            {
                std::cerr << "Processing mode output mismatch at sample " << i
                          << ": MT(L=" << outMtL[static_cast<size_t>(i)] << ", R=" << outMtR[static_cast<size_t>(i)]
                          << ") ST(L=" << outStL[static_cast<size_t>(i)] << ", R=" << outStR[static_cast<size_t>(i)]
                          << ")" << std::endl;
                allPassed = false;
                break;
            }
        }

        if (allPassed)
        {
            std::cout << "MultiPresetMixer processing mode switch test passed" << std::endl;
        }
    }

    // Multiple signal-path replacements should leave only the final nodes in the mixer DSP
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        const std::string presetId = "slotA";
        const auto pathA = MakeLinearPreset("pathA", {"amp_nam", "ir_cab"});
        const auto pathB = MakeLinearPreset("pathB", {"amp_nam"});
        const auto pathC = MakeLinearPreset("pathC", {"eq_parametric"});

        if (!mixer.AddActivePreset(pathA, presetId, "PathA"))
        {
            std::cerr << "Failed to add initial preset instance" << std::endl;
            allPassed = false;
        }

        mixer.RemoveActivePreset(presetId);

        if (!mixer.AddActivePreset(pathB, presetId, "PathB"))
        {
            std::cerr << "Failed to add second preset instance" << std::endl;
            allPassed = false;
        }

        mixer.RemoveActivePreset(presetId);

        if (!mixer.AddActivePreset(pathC, presetId, "PathC"))
        {
            std::cerr << "Failed to add final preset instance" << std::endl;
            allPassed = false;
        }

        const auto nodeTypes = mixer.GetPresetNodeTypes(presetId);
        std::vector<std::string> expected = {kNodeTypeInput, "eq_parametric", kNodeTypeOutput};
        auto sortedActual = nodeTypes;
        auto sortedExpected = expected;
        std::sort(sortedActual.begin(), sortedActual.end());
        std::sort(sortedExpected.begin(), sortedExpected.end());

        if (sortedActual != sortedExpected)
        {
            std::cerr << "Final mixer node types mismatch. Expected {input, eq_parametric, output} but got: ";

            for (const auto& t : nodeTypes)
            {
                std::cerr << t << ' ';
            }

            std::cerr << std::endl;
            allPassed = false;
        }
        else
        {
            std::cout << "MultiPresetMixer signal-path replacement test passed" << std::endl;
        }
    }

    // Global user input calibration should apply a fixed gain before the chain
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        auto preset = MakePassthroughPreset("pCal");

        if (!mixer.AddActivePreset(preset, "pCal", "CalibrationPreset"))
        {
            std::cerr << "Failed to add calibration preset" << std::endl;
            allPassed = false;
        }

        mixer.SetUserInputCalibrationGainDb(6.0);

        std::vector<float> inL(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> inR(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outR(static_cast<size_t>(kTestBlockSize), 0.0f);

        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};

        mixer.Process(inputs, outputs, kTestBlockSize);

        const float expected =
            0.25f * static_cast<float>(std::pow(10.0, 6.0 / 20.0)) * static_cast<float>(std::sqrt(0.5));

        for (int i = 0; i < kTestBlockSize; ++i)
        {
            if (std::fabs(outL[static_cast<size_t>(i)] - expected) > 1e-3f ||
                std::fabs(outR[static_cast<size_t>(i)] - expected) > 1e-3f)
            {
                std::cerr << "Global user input calibration mismatch at sample " << i << ": expected=" << expected
                          << " got L=" << outL[static_cast<size_t>(i)] << " R=" << outR[static_cast<size_t>(i)]
                          << std::endl;
                allPassed = false;
                break;
            }
        }

        if (allPassed)
        {
            std::cout << "MultiPresetMixer user input calibration gain test passed" << std::endl;
        }
    }

    // A stored input channel beyond input 1, input 2 and the two summed is held to the last: the
    // mono fold selects by it.
    {
        MultiPresetMixer mixer;
        auto config = GlobalSignalChainConfig::CreateDefault();
        config.monoMode = true;
        config.inputChannel = 7;
        mixer.SetGlobalChainConfig(config);

        if (mixer.GetInputChannel() != MultiPresetMixer::kInputChannelSum || !mixer.IsMonoMode())
        {
            std::cerr << "Out-of-range input channel was not clamped" << std::endl;
            allPassed = false;
        }
    }

    // The input mode decides what the chains hear, never the signal. Mono takes input 1, input 2
    // or both summed onto both sides; one input is Mono whatever was asked; a mono output gets the
    // stereo mix summed in rather than its right side dropped; dual mono that cannot be heard on a
    // mono output falls back to both inputs summed. A passthrough rig at centre pan is -3 dB.
    {
        const float centre = static_cast<float>(std::sqrt(0.5));
        bool layoutOk = true;

        const auto expect = [&](bool condition, const std::string& what) {
            if (!condition)
            {
                std::cerr << "Input layout: " << what << std::endl;
                layoutOk = false;
            }
        };

        // One block of a constant left and right; returns the last output sample of each side.
        const auto run = [](MultiPresetMixer& mixer, float left, float right, bool rightOutput) {
            std::vector<float> inL(static_cast<size_t>(kTestBlockSize), left);
            std::vector<float> inR(static_cast<size_t>(kTestBlockSize), right);
            std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
            std::vector<float> outR(static_cast<size_t>(kTestBlockSize), -9.0f);
            float* inputs[2] = {inL.data(), inR.data()};
            float* outputs[2] = {outL.data(), rightOutput ? outR.data() : nullptr};
            mixer.Process(inputs, outputs, kTestBlockSize);
            return std::pair{outL.back(), outR.back()};
        };

        const auto near = [](float a, float b) { return std::fabs(a - b) < 1e-4f; };

        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);
        mixer.AddActivePreset(MakePassthroughPreset("pLayout"), "pLayout", "Layout");

        auto [l, r] = run(mixer, 0.2f, 0.6f, true);
        expect(mixer.GetEffectiveInputMode() == MultiPresetMixer::InputMode::Stereo, "stereo by default");
        expect(near(l, 0.2f * centre) && near(r, 0.6f * centre), "stereo keeps each input to its side");

        mixer.SetMonoMode(true);
        std::tie(l, r) = run(mixer, 0.2f, 0.6f, true);
        expect(near(l, 0.2f * centre) && near(r, 0.2f * centre), "Mono input 1 is on both sides");

        mixer.SetInputChannel(MultiPresetMixer::kInputChannelRight);
        std::tie(l, r) = run(mixer, 0.2f, 0.6f, true);
        expect(near(l, 0.6f * centre) && near(r, 0.6f * centre), "Mono input 2 is on both sides");

        mixer.SetInputChannel(MultiPresetMixer::kInputChannelSum);
        std::tie(l, r) = run(mixer, 0.2f, 0.6f, true);
        expect(near(l, 0.4f * centre) && near(r, 0.4f * centre), "Mono summed is half of each input, both sides");

        mixer.SetMonoMode(false);
        mixer.SetAudioChannelCounts(1, 2);
        std::tie(l, r) = run(mixer, 0.2f, 0.6f, true);
        expect(mixer.GetEffectiveInputMode() == MultiPresetMixer::InputMode::Mono && near(l, 0.2f * centre) &&
                   near(r, 0.2f * centre),
               "one input is mono, from input 1, whatever was asked");

        mixer.SetAudioChannelCounts(2, 1);
        std::tie(l, r) = run(mixer, 0.2f, 0.6f, false);
        expect(near(l, 0.4f * centre), "a mono output gets both sides summed, not the left alone");
        std::tie(l, r) = run(mixer, 0.2f, 0.6f, true);
        expect(near(l, 0.4f * centre) && near(r, 0.4f * centre), "and both channels carry the fold");

        mixer.SetDualMono(true);
        std::tie(l, r) = run(mixer, 0.2f, 0.6f, false);
        expect(mixer.GetEffectiveInputMode() == MultiPresetMixer::InputMode::Mono && near(l, 0.4f * centre),
               "dual mono on a mono output falls back to the inputs summed");

        mixer.SetAudioChannelCounts(2, 2);
        expect(mixer.GetEffectiveInputMode() == MultiPresetMixer::InputMode::DualMono,
               "with two outputs it is dual mono again");
        expect(mixer.GetGlobalChainConfig().dualMono, "and the config the host saves says so");

        if (layoutOk)
        {
            std::cout << "MultiPresetMixer input layout test passed" << std::endl;
        }

        allPassed = allPassed && layoutOk;
    }

    // Loading a preset without embedded global chain settings must keep global transpose usable
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        auto config = GlobalSignalChainConfig::CreateDefault();
        config.preChainGraph = SignalGraph{};
        config.preChainGraph.nodes.push_back(GraphNode{"__input__", kNodeTypeInput, "utility", "Input", true});
        config.preChainGraph.nodes.push_back(GraphNode{"__output__", kNodeTypeOutput, "utility", "Output", true});
        config.preChainGraph.edges.push_back(GraphEdge{"__input__", "__output__", 0, 0, 1.0});
        mixer.SetGlobalChainConfig(config);

        // Simulate preset load path: preset itself has no globalSignalChain override
        auto preset = MakePassthroughPreset("pNoGlobals");

        if (!mixer.AddActivePreset(preset, "pNoGlobals", "NoGlobals"))
        {
            std::cerr << "Failed to add no-globals preset" << std::endl;
            allPassed = false;
        }

        mixer.SetGlobalTranspose(3);

        const auto normalized = mixer.GetGlobalChainConfig();

        if (!GraphHasNodeType(normalized.preChainGraph, EffectGuids::kDynamicsGate) ||
            !GraphHasNodeType(normalized.preChainGraph, EffectGuids::kTranspose))
        {
            std::cerr << "Global pre-chain lost required gate/transpose nodes" << std::endl;
            allPassed = false;
        }
        else
        {
            std::cout << "MultiPresetMixer optional-global-chain regression test passed" << std::endl;
        }
    }

    // Type-based node bypass should update all matching nodes and preserve enabled-node lookup semantics
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        const std::string presetId = "typeBypass";
        const auto preset = MakeLinearPreset("typeBypassPreset", {"delay_digital", "delay_digital"});

        if (!mixer.AddActivePreset(preset, presetId, "TypeBypass"))
        {
            std::cerr << "Failed to add type-by-bypass preset" << std::endl;
            allPassed = false;
        }

        const auto initial = mixer.FindFirstEnabledNodeOfType("delay_digital");

        if (!initial || initial->second != "n0")
        {
            std::cerr << "Expected first enabled delay node to be n0 before bypass updates" << std::endl;
            allPassed = false;
        }

        if (!mixer.SetNodeEnabledByType("delay_digital", false))
        {
            std::cerr << "Expected SetNodeEnabledByType to disable matching delay nodes" << std::endl;
            allPassed = false;
        }

        if (mixer.FindFirstEnabledNodeOfType("delay_digital").has_value())
        {
            std::cerr << "Expected no enabled delay nodes after disabling all by type" << std::endl;
            allPassed = false;
        }

        if (mixer.SetNodeParamByType("delay_digital", "mix", 0.4))
        {
            std::cerr << "SetNodeParamByType should no-op when all matching nodes are disabled" << std::endl;
            allPassed = false;
        }

        if (!mixer.SetNodeEnabledByType("delay_digital", true))
        {
            std::cerr << "Expected SetNodeEnabledByType to re-enable matching delay nodes" << std::endl;
            allPassed = false;
        }

        const auto reenabled = mixer.FindFirstEnabledNodeOfType("delay_digital");

        if (!reenabled || reenabled->second != "n0")
        {
            std::cerr << "Expected first enabled delay node to be n0 after re-enabling by type" << std::endl;
            allPassed = false;
        }

        if (!mixer.SetNodeParamByType("delay_digital", "mix", 0.4))
        {
            std::cerr << "SetNodeParamByType should target enabled delay nodes after re-enable" << std::endl;
            allPassed = false;
        }

        if (mixer.SetNodeEnabledByType("type_that_does_not_exist", false))
        {
            std::cerr << "Expected SetNodeEnabledByType to report false for unmatched types" << std::endl;
            allPassed = false;
        }
    }

    // A block larger than the prepared size must still fill the whole output buffer.
    // Truncating leaves the caller's stale previous block in the tail, which clicks.
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        auto preset = MakePassthroughPreset("oversized");

        if (!mixer.AddActivePreset(preset, "oversized", "Oversized"))
        {
            std::cerr << "Failed to add preset for oversized-block test" << std::endl;
            return 1;
        }

        mixer.SetPresetMix("oversized", 1.0);
        mixer.SetPresetPan("oversized", 0.0);

        const int oversized = kTestBlockSize * 3 + 7; // deliberately not a whole multiple
        constexpr float kPoison = -999.0f;
        std::vector<float> inL(static_cast<size_t>(oversized), 0.25f);
        std::vector<float> inR(static_cast<size_t>(oversized), 0.25f);
        std::vector<float> outL(static_cast<size_t>(oversized), kPoison);
        std::vector<float> outR(static_cast<size_t>(oversized), kPoison);

        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};
        mixer.Process(inputs, outputs, oversized);

        int untouched = 0;

        for (int i = 0; i < oversized; ++i)
        {
            if (outL[static_cast<size_t>(i)] == kPoison || outR[static_cast<size_t>(i)] == kPoison)
            {
                ++untouched;
            }
        }

        if (untouched > 0)
        {
            std::cerr << "Oversized block left " << untouched << "/" << oversized << " output samples stale"
                      << std::endl;
            allPassed = false;
        }

        if (mixer.GetOversizedBlockCount() != 1)
        {
            std::cerr << "Expected the oversized block to be counted once, got " << mixer.GetOversizedBlockCount()
                      << std::endl;
            allPassed = false;
        }
    }

    // Performance stats are keyed by scope, not by bare node id.
    //
    // Node ids only distinguish nodes within one executor. Two presets in the mixer each
    // have an "in" and an "out", and so do the global pre- and post-chains, so merging on
    // the bare id silently folded four nodes into one entry — summing their times and
    // maxing their latencies. The UI looks these up per node, so it was reading a figure
    // that belonged to no node in particular.
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.SetGlobalChainConfig(GlobalSignalChainConfig::CreateDefault());
        mixer.Prepare(kTestSampleRate, kTestBlockSize);
        mixer.SetSignalDiagnosticsEnabled(true);

        auto pA = MakeLinearPreset("pA", {EffectGuids::kGain});
        auto pB = MakeLinearPreset("pB", {EffectGuids::kGain});

        if (!mixer.AddActivePreset(pA, "pA", "PresetA") || !mixer.AddActivePreset(pB, "pB", "PresetB"))
        {
            std::cerr << "Failed to add presets for the performance stats scoping test" << std::endl;
            return 1;
        }

        std::vector<float> inL(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> inR(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outR(static_cast<size_t>(kTestBlockSize), 0.0f);
        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};
        mixer.Process(inputs, outputs, kTestBlockSize);

        const auto stats = mixer.GetPerformanceStats();

        // Every scope's copy of a shared id is its own entry, and no bare id survives.
        const std::vector<std::string> expectedKeys = {"pA::n0", "pB::n0", "pre::__input__", "post::__input__"};

        for (const auto& key : expectedKeys)
        {
            if (stats.nodeLatencySamples.find(key) == stats.nodeLatencySamples.end())
            {
                std::cerr << "Performance stats missing scoped latency key '" << key << "'" << std::endl;
                allPassed = false;
            }
        }

        for (const auto& [key, latencySamples] : stats.nodeLatencySamples)
        {
            (void)latencySamples;

            if (key.find("::") == std::string::npos)
            {
                std::cerr << "Performance stats carry an unscoped node key '" << key << "'" << std::endl;
                allPassed = false;
            }
        }

        for (const auto& [key, timeUs] : stats.nodeProcessingTimesUs)
        {
            (void)timeUs;

            if (key.find("::") == std::string::npos)
            {
                std::cerr << "Performance stats carry an unscoped timing key '" << key << "'" << std::endl;
                allPassed = false;
            }
        }
    }

    // Mix gain: the Multi-Rig's own level scales the summed preset mix, on top of the
    // global output stage's master gain rather than instead of it.
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        auto preset = MakePassthroughPreset("pMix");

        if (!mixer.AddActivePreset(preset, "pMix", "MixGain"))
        {
            std::cerr << "Failed to add mix-gain passthrough preset" << std::endl;
            return 1;
        }

        std::vector<float> inL(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> inR(static_cast<size_t>(kTestBlockSize), 0.25f);
        std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outR(static_cast<size_t>(kTestBlockSize), 0.0f);
        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};

        const auto processBlock = [&]() {
            std::fill(outL.begin(), outL.end(), 0.0f);
            std::fill(outR.begin(), outR.end(), 0.0f);
            mixer.Process(inputs, outputs, kTestBlockSize);
        };

        // Let any add-time ramp settle before taking the reference.
        for (int i = 0; i < 8; ++i)
        {
            processBlock();
        }

        processBlock();
        const float reference = outL[static_cast<size_t>(kTestBlockSize) - 1];

        if (std::fabs(reference) < 1e-6f)
        {
            std::cerr << "Mix-gain reference block is silent" << std::endl;
            allPassed = false;
        }

        mixer.SetMixGainDb(-6.0206); // half amplitude

        if (std::fabs(mixer.GetMixGainDb() - (-6.0206)) > 1e-9)
        {
            std::cerr << "SetMixGainDb did not store the level" << std::endl;
            allPassed = false;
        }

        // The level moves in a ramp, not a step: the first sample after the change is still
        // close to the old level, and the new one is reached within a few blocks.
        processBlock();
        const float firstAfterChange = outL[0];

        if (std::fabs(firstAfterChange - reference) > 0.1f * std::fabs(reference))
        {
            std::cerr << "Mix gain change stepped to " << firstAfterChange << " on its first sample (from " << reference
                      << ")" << std::endl;
            allPassed = false;
        }

        for (int i = 0; i < 16; ++i)
        {
            processBlock();
        }

        const float halved = outL[static_cast<size_t>(kTestBlockSize) - 1];

        if (std::fabs(halved - 0.5f * reference) > 1e-4f)
        {
            std::cerr << "Mix gain of -6 dB gave " << halved << " for a reference of " << reference << std::endl;
            allPassed = false;
        }

        // The global output stage multiplies on top of the mix gain.
        mixer.SetMasterGain(2.0);
        processBlock();
        const float restored = outL[static_cast<size_t>(kTestBlockSize) - 1];

        if (std::fabs(restored - reference) > 1e-4f)
        {
            std::cerr << "Master gain x2 over mix gain -6 dB gave " << restored << ", expected " << reference
                      << std::endl;
            allPassed = false;
        }

        // A single-preset swap starts the mix level over.
        mixer.PreparePresetSwap(MakePassthroughPreset("pSwap"), "pSwap", "Swap");
        mixer.CommitPresetSwap();

        if (std::fabs(mixer.GetMixGainDb()) > 1e-9)
        {
            std::cerr << "CommitPresetSwap left the mix gain at " << mixer.GetMixGainDb() << " dB" << std::endl;
            allPassed = false;
        }

        // Out-of-range requests are clamped rather than applied.
        mixer.SetMixGainDb(-200.0);

        if (std::fabs(mixer.GetMixGainDb() - MultiPresetMixer::kMinMixGainDb) > 1e-9)
        {
            std::cerr << "SetMixGainDb did not clamp to the minimum" << std::endl;
            allPassed = false;
        }

        if (allPassed)
        {
            std::cout << "MultiPresetMixer mix gain test passed" << std::endl;
        }
    }

    // Mute: a ramp rather than a step, and no stale tail when the rig comes back.
    {
        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        auto preset = MakeLinearPreset("pMute", {"delay_digital"});
        preset.graph.nodes[1].params["time"] = 50.0;
        preset.graph.nodes[1].params["feedback"] = 0.5;
        preset.graph.nodes[1].params["mix"] = 1.0;

        if (!mixer.AddActivePreset(preset, "pMute", "Mute"))
        {
            std::cerr << "Failed to add mute delay preset" << std::endl;
            return 1;
        }

        std::vector<float> inL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> inR(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
        std::vector<float> outR(static_cast<size_t>(kTestBlockSize), 0.0f);
        float* inputs[2] = {inL.data(), inR.data()};
        float* outputs[2] = {outL.data(), outR.data()};

        const auto processBlock = [&](float level) {
            std::fill(inL.begin(), inL.end(), level);
            std::fill(inR.begin(), inR.end(), level);
            std::fill(outL.begin(), outL.end(), 0.0f);
            std::fill(outR.begin(), outR.end(), 0.0f);
            mixer.Process(inputs, outputs, kTestBlockSize);
        };

        // Signal in until the delay line is full of it and the add-time ramp has settled.
        for (int i = 0; i < 100; ++i)
        {
            processBlock(0.25f);
        }

        processBlock(0.25f);
        const float playing = outL[static_cast<size_t>(kTestBlockSize) - 1];

        if (std::fabs(playing) < 1e-3f)
        {
            std::cerr << "Mute test's delay preset is silent before the mute" << std::endl;
            allPassed = false;
        }

        mixer.SetPresetMute("pMute", true);
        processBlock(0.25f);

        if (std::fabs(outL[0]) < 0.5f * std::fabs(playing))
        {
            std::cerr << "Mute stepped to " << outL[0] << " on its first sample (from " << playing << ")" << std::endl;
            allPassed = false;
        }

        // Muted for longer than the drain, with nothing coming in: the echoes ring out unheard.
        const int drainBlocks =
            static_cast<int>(kTestSampleRate * MultiPresetMixer::kMuteDrainSeconds) / kTestBlockSize;

        for (int i = 0; i < drainBlocks + 100; ++i)
        {
            processBlock(0.0f);
        }

        if (std::fabs(outL[static_cast<size_t>(kTestBlockSize) - 1]) > 1e-6f)
        {
            std::cerr << "A muted rig is still heard" << std::endl;
            allPassed = false;
        }

        mixer.SetPresetMute("pMute", false);
        float loudestAfterUnmute = 0.0f;

        for (int i = 0; i < 100; ++i)
        {
            processBlock(0.0f);

            for (const float sample : outL)
            {
                loudestAfterUnmute = std::max(loudestAfterUnmute, std::fabs(sample));
            }
        }

        if (loudestAfterUnmute > 1e-4f)
        {
            std::cerr << "Unmuting replayed a stale tail at " << loudestAfterUnmute << std::endl;
            allPassed = false;
        }

        if (allPassed)
        {
            std::cout << "MultiPresetMixer mute test passed" << std::endl;
        }
    }

    // Per-slot stereo input routing (All Inputs / Input 1 / Input 2), stereo demo override,
    // and preservation of inputSource across an in-place slot replacement.
    {
        bool routingOk = true;
        const auto expect = [&](bool condition, const std::string& what) {
            if (!condition)
            {
                std::cerr << "Per-slot input routing: " << what << std::endl;
                routingOk = false;
            }
        };
        const auto near = [](float a, float b) { return std::fabs(a - b) < 1e-4f; };

        MultiPresetMixer mixer;
        ResourceLibrary lib;
        mixer.SetResourceLibrary(&lib);
        mixer.SetSleepOnSilenceEnabled(false);
        mixer.Prepare(kTestSampleRate, kTestBlockSize);

        mixer.AddActivePreset(MakePassthroughPreset("rigA"), "rigA", "Rig A");
        mixer.AddActivePreset(MakePassthroughPreset("rigB"), "rigB", "Rig B");
        mixer.SetPresetPan("rigA", -1.0); // hard left
        mixer.SetPresetPan("rigB", 1.0);  // hard right

        const auto run = [&](float left, float right) {
            std::vector<float> inL(static_cast<size_t>(kTestBlockSize), left);
            std::vector<float> inR(static_cast<size_t>(kTestBlockSize), right);
            std::vector<float> outL(static_cast<size_t>(kTestBlockSize), 0.0f);
            std::vector<float> outR(static_cast<size_t>(kTestBlockSize), 0.0f);
            float* inputs[2] = {inL.data(), inR.data()};
            float* outputs[2] = {outL.data(), outR.data()};
            mixer.Process(inputs, outputs, kTestBlockSize);
            return std::pair{outL.back(), outR.back()};
        };

        // Route Input 1 -> rigA (L), Input 2 -> rigB (R)
        mixer.SetPresetInputSource("rigA", PresetInputSource::Input1);
        mixer.SetPresetInputSource("rigB", PresetInputSource::Input2);
        auto [l, r] = run(0.2f, 0.7f);
        expect(near(l, 0.2f) && near(r, 0.7f), "Input 1 -> L rig and Input 2 -> R rig");

        // Swap: Input 2 -> rigA (L), Input 1 -> rigB (R)
        mixer.SetPresetInputSource("rigA", PresetInputSource::Input2);
        mixer.SetPresetInputSource("rigB", PresetInputSource::Input1);
        std::tie(l, r) = run(0.2f, 0.7f);
        expect(near(l, 0.7f) && near(r, 0.2f), "swapped Input 2 -> L rig and Input 1 -> R rig");

        // In-place replacement preserves inputSource
        expect(mixer.ReplaceActivePresetInPlace(MakePassthroughPreset("rigA"), "rigA", "Rig A"),
               "in-place replacement succeeded");
        const auto replacedCfg = mixer.GetPresetConfig("rigA");
        expect(replacedCfg.has_value() && replacedCfg->inputSource == PresetInputSource::Input2,
               "in-place replacement preserved inputSource");

        // Advance past crossfade
        for (int i = 0; i < 8; ++i)
        {
            run(0.2f, 0.7f);
        }

        // Stereo demo override preserves both channels even when standalone Mono mode is active
        mixer.SetPresetInputSource("rigA", PresetInputSource::Input1);
        mixer.SetPresetInputSource("rigB", PresetInputSource::Input2);
        mixer.SetMonoMode(true);
        mixer.SetInputChannel(MultiPresetMixer::kInputChannelLeft);
        std::tie(l, r) = run(0.2f, 0.7f);
        expect(near(l, 0.2f) && near(r, 0.2f), "mono mode folds Input 1 onto both sides without stereo demo override");

        mixer.SetStereoDemoOverride(true);
        // Switching the pre-chain from Mono to Stereo fades the right side in over ~200 ms
        // (StereoFadeIn) to avoid a click; advance past that ramp before checking steady state.
        const int fadeBlocks = static_cast<int>(kTestSampleRate * 0.25) / kTestBlockSize + 2;

        for (int i = 0; i < fadeBlocks; ++i)
        {
            std::tie(l, r) = run(0.2f, 0.7f);
        }

        expect(mixer.GetEffectiveInputMode() == MultiPresetMixer::InputMode::Stereo && near(l, 0.2f) && near(r, 0.7f),
               "stereo demo override keeps L and R separate for Input 1 / Input 2 rigs");

        mixer.SetStereoDemoOverride(false);
        expect(mixer.GetEffectiveInputMode() == MultiPresetMixer::InputMode::Mono,
               "clearing stereo demo override restores Mono mode");

        // Back to stereo with All Inputs on a single centre-panned rig
        mixer.SetMonoMode(false);
        mixer.RemoveActivePreset("rigB");
        mixer.SetPresetPan("rigA", 0.0);
        mixer.SetPresetInputSource("rigA", PresetInputSource::All);
        const float centre = static_cast<float>(std::sqrt(0.5));

        for (int i = 0; i < fadeBlocks; ++i)
        {
            std::tie(l, r) = run(0.2f, 0.7f);
        }

        expect(near(l, 0.2f * centre) && near(r, 0.7f * centre), "All Inputs passes stereo through unchanged");

        if (routingOk)
        {
            std::cout << "MultiPresetMixer per-slot input routing test passed" << std::endl;
        }

        allPassed = allPassed && routingOk;
    }

    return allPassed ? 0 : 1;
}
