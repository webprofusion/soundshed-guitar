#include "dsp/GlobalChainEditor.h"

#include "dsp/EffectGuids.h"
#include "dsp/EffectParamSpec.h"
#include "dsp/FiniteCheck.h"
#include "dsp/effects/ParametricEQEffect.h"
#include "dsp/effects/PickupMatchEffect.h"
#include "dsp/effects/TransposeEffect.h"

#include <algorithm>
#include <cmath>
#include <string>

namespace guitarfx
{
namespace
{
bool GraphHasNodeType(const SignalGraph& graph, const std::string& type)
{
    for (const auto& node : graph.nodes)
    {
        if (node.type == type)
        {
            return true;
        }
    }

    return false;
}

/// The global transpose node's `config` entry that says its `engine` was chosen. Until the global
/// transpose offered its engine it always ran Low Latency, whatever the node held, and every stored
/// chain holds the old default, High Quality, without it.
constexpr const char* kEngineChosenKey = "engineChosen";

/// Puts `node` straight after the chain's input: whatever the input fed, the node now feeds.
void InsertAfterInput(SignalGraph& graph, GraphNode node)
{
    const std::string inputId = "__input__";

    for (auto& edge : graph.edges)
    {
        if (edge.from == inputId)
        {
            edge.from = node.id;
        }
    }

    graph.edges.push_back({inputId, node.id});
    graph.nodes.push_back(std::move(node));
}

GraphNode* FindNodeByIdOrType(SignalGraph& graph, const char* id, const char* type)
{
    if (auto* node = graph.FindNode(id))
    {
        return node;
    }

    for (auto& node : graph.nodes)
    {
        if (node.type == type)
        {
            return &node;
        }
    }

    return nullptr;
}
} // namespace

void GlobalChainEditor::NormalizeConfig(GlobalSignalChainConfig& config)
{
    if ((config.preChainGraph.nodes.empty() && config.preChainGraph.edges.empty()) ||
        !GraphHasNodeType(config.preChainGraph, EffectGuids::kDynamicsGate) ||
        !GraphHasNodeType(config.preChainGraph, EffectGuids::kTranspose))
    {
        config.preChainGraph = GlobalSignalChainConfig::BuildDefaultPreChainGraph();
    }

    // Chains saved before Pickup Match was part of the global chain gain it, bypassed, straight
    // after the input; the rest of the chain and its settings are left as they were.
    if (!GraphHasNodeType(config.preChainGraph, EffectGuids::kPickupMatch))
    {
        InsertAfterInput(config.preChainGraph, GlobalSignalChainConfig::BuildPickupMatchNode());
    }

    if ((config.postChainGraph.nodes.empty() && config.postChainGraph.edges.empty()) ||
        !GraphHasNodeType(config.postChainGraph, EffectGuids::kEqParametric) ||
        !GraphHasNodeType(config.postChainGraph, EffectGuids::kDelayDoubler))
    {
        config.postChainGraph = GlobalSignalChainConfig::BuildDefaultPostChainGraph();
    }

    // The executor folds older parameter spellings on its own copy of the graph, which
    // leaves this one -- the config the UI is sent and the settings blob is written from
    // -- still holding "attackMs" where the registry says "attack". Anything reading a
    // value back out of the config then misses what the engine is actually running, so
    // fold them here too, on the copy everything but the audio thread reads.
    for (auto& node : config.preChainGraph.nodes)
    {
        CanonicalizeNodeParams(node);
    }

    for (auto& node : config.postChainGraph.nodes)
    {
        CanonicalizeNodeParams(node);
    }

    if (auto* node = FindNodeByIdOrType(config.preChainGraph, "global_transpose", EffectGuids::kTranspose);
        node && node->config.find(kEngineChosenKey) == node->config.end())
    {
        node->params["engine"] = TransposeEffect::kLowLatencyEngine;
    }
}

GraphNode* GlobalChainEditor::FindPreNode(const char* id, const char* type)
{
    if (mConfig.preChainGraph.nodes.empty() && mConfig.preChainGraph.edges.empty())
    {
        mConfig.preChainGraph = GlobalSignalChainConfig::BuildDefaultPreChainGraph();
    }

    return FindNodeByIdOrType(mConfig.preChainGraph, id, type);
}

GraphNode* GlobalChainEditor::FindPostNode(const char* id, const char* type)
{
    if (mConfig.postChainGraph.nodes.empty() && mConfig.postChainGraph.edges.empty())
    {
        mConfig.postChainGraph = GlobalSignalChainConfig::BuildDefaultPostChainGraph();
    }

    return FindNodeByIdOrType(mConfig.postChainGraph, id, type);
}

void GlobalChainEditor::SetGateEnabled(bool enabled)
{
    if (auto* node = FindPreNode("global_gate", EffectGuids::kDynamicsGate))
    {
        node->enabled = enabled;
        mPre.SetNodeEnabled(node->id, enabled);
    }
}

void GlobalChainEditor::SetPickupMatchEnabled(bool enabled)
{
    if (auto* node = FindPreNode("global_pickup", EffectGuids::kPickupMatch))
    {
        node->enabled = enabled;
        mPre.SetNodeEnabled(node->id, enabled);
    }
}

bool GlobalChainEditor::SetPickupMatchParam(const std::string& key, double value)
{
    const std::size_t index = FindParamSpec(pickup_match::kParams, key);

    if (index == pickup_match::kParamCount)
    {
        return false;
    }

    auto* node = FindPreNode("global_pickup", EffectGuids::kPickupMatch);

    if (!node)
    {
        return false;
    }

    // Stored as the effect will hold it, so the saved chain never carries a value it would not play.
    const double normalised = NormaliseParamValue(pickup_match::kParams[index], value);
    node->params[key] = normalised;
    mPre.SetNodeParam(node->id, key, normalised);
    return true;
}

void GlobalChainEditor::SetGateParam(const char* key, double value)
{
    if (auto* node = FindPreNode("global_gate", EffectGuids::kDynamicsGate))
    {
        node->params[key] = value;
        mPre.SetNodeParam(node->id, key, value);
    }
}

void GlobalChainEditor::SetGateThreshold(double thresholdDb)
{
    SetGateParam("threshold", thresholdDb);
}

void GlobalChainEditor::SetGateAttack(double attackMs)
{
    SetGateParam("attack", attackMs);
}

void GlobalChainEditor::SetGateHold(double holdMs)
{
    SetGateParam("hold", holdMs);
}

void GlobalChainEditor::SetGateRelease(double releaseMs)
{
    SetGateParam("release", releaseMs);
}

void GlobalChainEditor::SetGateHysteresis(double hysteresisDb)
{
    SetGateParam("hysteresis", hysteresisDb);
}

void GlobalChainEditor::SetGateRange(double rangeDb)
{
    SetGateParam("range", rangeDb);
}

void GlobalChainEditor::SetGateStereoLink(bool linked)
{
    // Stored as a number because that is what a graph node's param map holds; the
    // effect reads it back with the same >= 0.5 test the registry's labels imply.
    SetGateParam("stereoLink", linked ? 1.0 : 0.0);
}

SignalGraph GlobalChainEditor::LivePreChain(const SignalGraph& configured)
{
    SignalGraph live = configured;

    if (auto* node = FindNodeByIdOrType(live, "global_transpose", EffectGuids::kTranspose))
    {
        node->params["semitones"] = LiveTransposeSemitones(*node);
        node->enabled = true;
    }

    return live;
}

double GlobalChainEditor::LiveTransposeSemitones(const GraphNode& node)
{
    const auto semitones = node.params.find("semitones");

    if (!node.enabled || semitones == node.params.end())
    {
        return 0.0;
    }

    return std::clamp(std::round(semitones->second), -12.0, 12.0);
}

void GlobalChainEditor::PushLiveTranspose(const GraphNode& node)
{
    mPre.SetNodeEnabled(node.id, true);
    mPre.SetNodeParam(node.id, "semitones", LiveTransposeSemitones(node));
}

void GlobalChainEditor::SetTransposeEnabled(bool enabled)
{
    if (auto* node = FindPreNode("global_transpose", EffectGuids::kTranspose))
    {
        node->enabled = enabled;
        PushLiveTranspose(*node);
    }
}

void GlobalChainEditor::SetTranspose(int semitones)
{
    const double value = static_cast<double>(std::clamp(semitones, -12, 12));
    const bool enabled = value != 0.0;

    if (auto* node = FindPreNode("global_transpose", EffectGuids::kTranspose))
    {
        node->enabled = enabled;
        node->params["semitones"] = value;
        PushLiveTranspose(*node);
    }
}

bool GlobalChainEditor::SetTransposeParam(const std::string& key, double value)
{
    const auto spec = EffectRegistry::Instance().FindParameter(EffectGuids::kTranspose, key);

    if (!spec || !IsFinite(value))
    {
        return false;
    }

    if (key == "semitones")
    {
        SetTranspose(static_cast<int>(std::round(std::clamp(value, -12.0, 12.0))));
        return true;
    }

    auto* node = FindPreNode("global_transpose", EffectGuids::kTranspose);

    if (!node)
    {
        return false;
    }

    // Stored as the effect will hold it, so the saved chain never carries a value it would not play.
    const bool isSwitch = spec->unit == "toggle" || spec->unit == "enum";
    const double held = isSwitch ? (value >= 0.5 ? 1.0 : 0.0) : std::clamp(value, spec->minValue, spec->maxValue);
    node->params[key] = held;

    if (key == "engine")
    {
        node->config[kEngineChosenKey] = "1";
    }

    mPre.SetNodeParam(node->id, key, held);
    return true;
}

void GlobalChainEditor::SetEQEnabled(bool enabled)
{
    if (auto* node = FindPostNode("global_eq", EffectGuids::kEqParametric))
    {
        node->enabled = enabled;
        mPost.SetNodeEnabled(node->id, enabled);
    }
}

bool GlobalChainEditor::SetEQParam(const std::string& key, double value)
{
    const std::size_t index = FindParamSpec(parametric_eq::kParams, key);
    auto* node = FindPostNode("global_eq", EffectGuids::kEqParametric);

    if (index == parametric_eq::kParams.size() || !node)
    {
        return false;
    }

    // Stored as the effect will hold it, so the saved chain never carries a value it would not play.
    const double held = parametric_eq::HeldValue(parametric_eq::kParams[index], value);
    node->params[key] = held;
    mPost.SetNodeParam(node->id, key, held);
    return true;
}

void GlobalChainEditor::SetDoublerEnabled(bool enabled)
{
    if (auto* node = FindPostNode("global_doubler", EffectGuids::kDelayDoubler))
    {
        node->enabled = enabled;
        mPost.SetNodeEnabled(node->id, enabled);
    }
}

void GlobalChainEditor::SetDoublerDelay(double delayMs)
{
    const double clamped = std::clamp(delayMs, 0.5, 100.0);

    if (auto* node = FindPostNode("global_doubler", EffectGuids::kDelayDoubler))
    {
        node->params["time"] = clamped;
        mPost.SetNodeParam(node->id, "time", clamped);
    }
}

void GlobalChainEditor::SetDoublerMix(double mix)
{
    const double clamped = std::clamp(mix, 0.0, 1.0);

    if (auto* node = FindPostNode("global_doubler", EffectGuids::kDelayDoubler))
    {
        node->params["mix"] = clamped;
        mPost.SetNodeParam(node->id, "mix", clamped);
    }
}

void GlobalChainEditor::SetDoublerDetune(double cents)
{
    if (auto* node = FindPostNode("global_doubler", EffectGuids::kDelayDoubler))
    {
        node->params["detune"] = cents;
        mPost.SetNodeParam(node->id, "detune", cents);
    }
}

void GlobalChainEditor::SetInputGain(double dB)
{
    mConfig.inputGain = dB;
    mPre.SetInputTrim(dB);
}

double GlobalChainEditor::SetOutputGain(double dB)
{
    mConfig.outputGain = dB;
    return std::pow(10.0, dB / 20.0);
}
} // namespace guitarfx
