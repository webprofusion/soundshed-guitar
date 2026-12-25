#include "dsp/MultiPresetMixer.h"
#include "dsp/EffectRegistry.h"
#include "dsp/GlobalChainEditor.h"
#include "dsp/LevelTargets.h"
#include "dsp/EffectGuids.h"
#include "dsp/FiniteCheck.h"
#include "dsp/SignalGraphExecutorInternal.h"
#include "resources/ResourceLibrary.h"

#include <array>
#include <cmath>
#include <string_view>

namespace guitarfx
{
namespace
{
int EstimateGraphComplexityScore(const std::vector<std::string>& nodeTypes)
{
    int score = 0;

    for (const auto& type : nodeTypes)
    {
        score += executor_detail::ScoreNodeTypeForParallelWork(type);
    }

    return std::max(1, score);
}

bool ShouldUseParallelPresetDispatch(bool multiThreadingEnabled, int activeCount, int totalWorkUnits,
                                     bool workersAvailable)
{
    if (!multiThreadingEnabled || !workersAvailable)
    {
        return false;
    }

    if (activeCount < 2)
    {
        return false;
    }

    // Avoid parallel fan-out for tiny blocks/light chains where scheduling cost dominates.
    constexpr int kMinParallelWorkUnits = 9000;
    return activeCount >= 3 || totalWorkUnits >= kMinParallelWorkUnits;
}
} // namespace

ExecutorSetup MultiPresetMixer::MakeExecutorSetup() const
{
    ExecutorSetup setup;
    setup.resourceLibrary = mResourceLibrary;
    setup.nodeTypeConfigDefaults = &mNodeTypeConfigDefaults;
    setup.signalDiagnostics = mTelemetry.IsEnabled();
    setup.prepared = mPrepared;
    setup.sampleRate = mSampleRate;
    setup.maxBlockSize = mMaxBlockSize;
    setup.inputLayout = CurrentInputLayout();
    setup.dualMono = (mEffectiveInputMode == InputMode::DualMono);
    return setup;
}

std::size_t MultiPresetMixer::CountDualMonoSharedNodes() const
{
    std::size_t shared =
        mGlobalChain.Pre().DualMonoSharedNodes().size() + mGlobalChain.Post().DualMonoSharedNodes().size();

    for (const auto& inst : mVoices.Instances())
    {
        if (!inst->IsRetiring())
        {
            shared += inst->executor.DualMonoSharedNodes().size();
        }
    }

    return shared;
}

void MultiPresetMixer::StageDualMono()
{
    mGlobalChain.Pre().StageDualMonoTwins();
    mGlobalChain.Post().StageDualMonoTwins();

    // Off the lock: the scope keeps the audio thread from dropping a finished fade-out from
    // under the walk. Slots are only added or removed on this thread.
    const PresetVoicePool::ReadScope readScope(mVoices);

    for (auto& inst : mVoices.Instances())
    {
        inst->executor.StageDualMonoTwins();
    }
}

// The input settings live in the global chain config as well, which is what a DAW saves with
// its project, so each setter writes them there too.
void MultiPresetMixer::SetMonoMode(bool mono)
{
    mMonoMode = mHostControlledInput ? false : mono;
    mGlobalChain.Config().monoMode = mMonoMode;
    ApplyInputLayout();
}

void MultiPresetMixer::SetDualMono(bool dualMono)
{
    mDualMono = dualMono;
    mGlobalChain.Config().dualMono = dualMono;
    ApplyInputLayout();
}

void MultiPresetMixer::SetInputChannel(int channel)
{
    mInputChannel = std::clamp(channel, kInputChannelLeft, kInputChannelSum);
    mGlobalChain.Config().inputChannel = mInputChannel;
    ApplyInputLayout();
}

void MultiPresetMixer::SetAudioChannelCounts(int inputs, int outputs)
{
    mInputChannelCount = std::max(1, inputs);
    mOutputChannelCount = std::max(1, outputs);
    ApplyInputLayout();
}

void MultiPresetMixer::SetHostControlledInput(bool hostControlled)
{
    mHostControlledInput = hostControlled;

    if (hostControlled)
    {
        mMonoMode = false;
    }

    ApplyInputLayout();
}

void MultiPresetMixer::SetStereoDemoOverride(bool enabled)
{
    if (mStereoDemoOverride == enabled)
    {
        return;
    }

    mStereoDemoOverride = enabled;
    ApplyInputLayout();
}

void MultiPresetMixer::ApplyInputLayout()
{
    const bool twoInputs = mInputChannelCount >= 2;
    const bool twoOutputs = mOutputChannelCount >= 2;

    // A DAW's bus decides between mono and stereo; the standalone app's input mode does. One
    // input is mono whatever was asked for. Dual mono needs two outputs to be heard at all, so
    // without them it is the two inputs summed. A stereo demo clip temporarily bypasses the
    // standalone Mono fold so both channels reach the rigs.
    if (!twoInputs)
    {
        mEffectiveInputMode = InputMode::Mono;
        mFoldChannel = kInputChannelLeft;
    }
    else if (!mHostControlledInput && mMonoMode && !mStereoDemoOverride)
    {
        mEffectiveInputMode = InputMode::Mono;
        mFoldChannel = mInputChannel;
    }
    else if (mDualMono && !twoOutputs)
    {
        mEffectiveInputMode = InputMode::Mono;
        mFoldChannel = kInputChannelSum;
    }
    else
    {
        mEffectiveInputMode = mDualMono ? InputMode::DualMono : InputMode::Stereo;
        mFoldChannel = kInputChannelLeft;
    }

    if (mEffectiveInputMode != InputMode::Stereo)
    {
        mIdenticalInput.Reset();
        mInputFolded.store(false, std::memory_order_release);
    }

    const int watchedChannel =
        (!mHostControlledInput && twoInputs && mEffectiveInputMode == InputMode::Mono && !mStereoDemoOverride &&
         (mFoldChannel == kInputChannelLeft || mFoldChannel == kInputChannelRight))
            ? mFoldChannel
            : -1;

    if (watchedChannel != mWatchedMonoInputChannel)
    {
        mWatchedMonoInputChannel = watchedChannel;
        mOtherInput.Reset();
    }

    const ChannelLayout inputLayout = CurrentInputLayout();
    const bool dualMono = (mEffectiveInputMode == InputMode::DualMono);
    mGraphsDualMono.store(dualMono, std::memory_order_release);
    mGlobalChain.Pre().SetInputLayout(inputLayout);
    mGlobalChain.Pre().SetDualMono(dualMono);
    // The Multi-Rig mix bus is stereo, so the post-chain always is.
    mGlobalChain.Post().SetInputLayout(ChannelLayout::Stereo);
    mGlobalChain.Post().SetDualMono(dualMono);

    const ChannelLayout rigLayout = mGlobalChain.Pre().OutputIsStereo() || inputLayout == ChannelLayout::Stereo
                                        ? ChannelLayout::Stereo
                                        : ChannelLayout::Mono;
    mRigInputLayout.store(rigLayout, std::memory_order_release);

    // Retiring instances included: a tail still ringing hears the same input as the rest.
    for (auto& inst : mVoices.Instances())
    {
        const bool monoSlot = inst->cfg.inputSource != PresetInputSource::All;
        inst->executor.SetInputLayout(monoSlot ? ChannelLayout::Mono : rigLayout);
        inst->executor.SetDualMono(monoSlot ? false : dualMono);
    }
}

std::array<bool, 2> MultiPresetMixer::MeteredInputs(bool hasLeft, bool hasRight) const noexcept
{
    std::array<bool, 2> heard{false, false};

    if (mEffectiveInputMode == InputMode::Mono)
    {
        const bool sum = mFoldChannel == kInputChannelSum;
        const bool right = mFoldChannel == kInputChannelRight;
        heard = {sum || !right || !hasRight, sum || right || !hasLeft};
    }
    else
    {
        // Muted rigs count: muting one is no reason for its meter to go dead.
        for (const auto& inst : mVoices.Instances())
        {
            if (!inst->IsRetiring())
            {
                heard[0] = heard[0] || inst->cfg.inputSource != PresetInputSource::Input2;
                heard[1] = heard[1] || inst->cfg.inputSource != PresetInputSource::Input1;
            }
        }
    }

    heard = {heard[0] && hasLeft, heard[1] && hasRight};

    // Only rigs on their way out: show whatever arrives.
    return heard[0] || heard[1] ? heard : std::array<bool, 2>{hasLeft, hasRight};
}

void MultiPresetMixer::UpdateIdenticalInputFold(const float* left, const float* right, int numSamples)
{
    if (mEffectiveInputMode != InputMode::Stereo)
    {
        return;
    }

    const bool enabled = mIdenticalInputFoldEnabled.load(std::memory_order_acquire);

    if (!enabled)
    {
        mIdenticalInput.Reset();
    }

    const bool folded = enabled && mIdenticalInput.Update(left, right, numSamples);
    mInputFolded.store(folded, std::memory_order_release);

    // A bus change's in-place re-resolve, on the audio thread as a bypassed widener's is. Every
    // block, so a rig built off the lock across a change comes into line; it returns at once when
    // nothing changes.
    const ChannelLayout inputLayout = CurrentInputLayout();
    mGlobalChain.Pre().SetInputLayout(inputLayout);
    const ChannelLayout rigLayout = mGlobalChain.Pre().OutputIsStereo() || inputLayout == ChannelLayout::Stereo
                                        ? ChannelLayout::Stereo
                                        : ChannelLayout::Mono;

    if (mRigInputLayout.load(std::memory_order_relaxed) != rigLayout)
    {
        mRigInputLayout.store(rigLayout, std::memory_order_release);
    }

    for (auto& inst : mVoices.Instances())
    {
        const bool monoSlot = inst->cfg.inputSource != PresetInputSource::All;
        inst->executor.SetInputLayout(monoSlot ? ChannelLayout::Mono : rigLayout);
    }
}

GlobalChainEditor MultiPresetMixer::EditGlobalChain()
{
    return GlobalChainEditor(mGlobalChain.Config(), mGlobalChain.Pre(), mGlobalChain.Post());
}

std::unique_ptr<PresetInstance> MultiPresetMixer::BuildInstance(const Preset& preset, const std::string& id,
                                                                const std::string& name) const
{
    auto inst = std::make_unique<PresetInstance>();
    inst->cfg.id = id;
    inst->cfg.name = name;

    Preset normalizedPreset = preset;
    EnsurePresetBoundaryGainNodes(normalizedPreset);

    inst->executor.SetResourceLibrary(mResourceLibrary);
    inst->executor.SeedNodeTypeConfigDefaults(mNodeTypeConfigDefaults);
    // Before SetGraph, so the plan is built for the layout it will run with.
    inst->executor.SetInputLayout(mRigInputLayout.load(std::memory_order_acquire));
    inst->executor.SetDualMono(mGraphsDualMono.load(std::memory_order_acquire));

    // A rebuild of a running slot (a chain edit, a scene) lets each hosted plugin take over the
    // instance its node already has instead of making another: every edit used to re-create
    // every plugin in the chain, seconds and hundreds of MB each for some. Only the live slot
    // answering to this id, so another preset's node never hands its plugin over. The handover
    // itself waits for CompleteInstanceHandOvers(), once this instance is installed.
    const PresetInstance* running = nullptr;
    {
        const PresetVoicePool::ReadScope scope(mVoices);
        running = mVoices.Find(id);
    }

    inst->executor.SetHandOverSource(running ? &running->executor : nullptr);
    inst->executor.SetGraph(normalizedPreset.graph); // CreateProcessors + LoadResources here
    inst->executor.SetHandOverSource(nullptr);
    inst->executor.SetSignalDiagnosticsEnabled(mTelemetry.IsEnabled());
    inst->complexityScore = EstimateGraphComplexityScore(inst->executor.GetNodeTypes());
    // Only time-based nodes (delay, reverb) and opaque hosted ones earn a ring-out: anything else
    // is silent, or still playing, within milliseconds of a switch (ClassifyGraphForSleep).
    inst->canRingOut = inst->executor.GetSleepTraits().canRingOut;

    if (mPrepared)
    {
        inst->executor.Prepare(mSampleRate, mMaxBlockSize); // Effect Prepare() (NAM init, IR load) here
    }

    inst->ResizeBuffers(mMaxBlockSize);
    return inst;
}

std::unique_ptr<SignalGraphExecutor> MultiPresetMixer::BuildDetachedExecutor(const Preset& preset,
                                                                             ChannelLayout inputLayout) const
{
    auto executor = std::make_unique<SignalGraphExecutor>();
    Preset normalizedPreset = preset;
    EnsurePresetBoundaryGainNodes(normalizedPreset);

    // As BuildInstance, but for a caller's own render rather than the live mix.
    executor->SetResourceLibrary(mResourceLibrary);
    executor->SeedNodeTypeConfigDefaults(mNodeTypeConfigDefaults);
    executor->SetInputLayout(inputLayout);
    executor->SetDualMono(false);
    executor->SetGraph(normalizedPreset.graph);
    executor->SetSignalDiagnosticsEnabled(false);
    executor->SetParallelLevelsEnabled(false);
    return executor;
}

bool MultiPresetMixer::AddActivePreset(const Preset& preset, const std::string& presetId, const std::string& name)
{
    // Avoid duplicate IDs. Instances that are fading out after a swap do not count —
    // their ID may legitimately match the one being added back.
    if (mVoices.Find(presetId) != nullptr)
    {
        return false;
    }

    mVoices.Install(BuildInstance(preset, presetId, name));
    return true;
}

MultiPresetMixer::MultiPresetMixer() : mTuner(std::make_unique<TunerEngine>())
{
}

void MultiPresetMixer::SetUserInputCalibrationGainDb(double dB)
{
    const double clamped = IsFinite(dB) ? std::clamp(dB, -24.0, 24.0) : 0.0;
    mUserInputCalibrationGainDb = clamped;
    mUserInputCalibrationGainLinear = static_cast<float>(std::pow(10.0, clamped / 20.0));
}

void MultiPresetMixer::RemoveActivePreset(const std::string& presetId)
{
    mVoices.Remove(presetId);
}

bool MultiPresetMixer::RenameActivePreset(const std::string& oldId, const std::string& newId, const std::string& name)
{
    return mVoices.Rename(oldId, newId, name);
}

void MultiPresetMixer::PreparePresetSwap(const Preset& preset, const std::string& id, const std::string& name)
{
    // Build the new instance off the DSP lock. The audio thread continues processing the
    // current instances untouched while this runs.
    mVoices.Stage(BuildInstance(preset, id, name));
}

bool MultiPresetMixer::ReplaceActivePresetInPlace(const Preset& preset, const std::string& presetId,
                                                  const std::string& name)
{
    // Convenience for callers without concurrent audio. The controller uses the two
    // phases directly so preparation never holds its DSP lock.
    if (!mVoices.Find(presetId))
    {
        return false;
    }

    PreparePresetSwap(preset, presetId, name);

    if (!CommitPresetReplacement(presetId))
    {
        return false;
    }

    CompleteInstanceHandOvers();
    return true;
}

bool MultiPresetMixer::CommitPresetReplacement(const std::string& presetId)
{
    if (!mVoices.CommitReplacement(presetId))
    {
        return false;
    }

    if (auto* inst = mVoices.Find(presetId); inst != nullptr && inst->cfg.inputSource != PresetInputSource::All)
    {
        inst->executor.SetInputLayout(ChannelLayout::Mono);
        inst->executor.SetDualMono(false);
    }

    return true;
}

bool MultiPresetMixer::CommitPresetAddition(const std::string& presetId)
{
    return mVoices.CommitAddition(presetId);
}

void MultiPresetMixer::SetPresetSwapTailSeconds(double seconds)
{
    mVoices.SetTailSeconds(seconds);
}

void MultiPresetMixer::CommitPresetSwap()
{
    // A swap plays one preset on its own. The Multi-Rig mix level belongs to the mix that
    // just went away, so a lone preset must not keep playing through its trim.
    if (mVoices.CommitSwap())
    {
        SetMixGainDb(0.0);
    }
}

void MultiPresetMixer::SetPresetMix(const std::string& presetId, double value)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->cfg.mix = std::clamp(value, 0.0, 1.0);
    }
}

void MultiPresetMixer::SetPresetPan(const std::string& presetId, double pan)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->cfg.pan = std::clamp(pan, -1.0, 1.0);
    }
}

void MultiPresetMixer::SetPresetMute(const std::string& presetId, bool mute)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->cfg.mute = mute;
    }
}

void MultiPresetMixer::SetPresetSolo(const std::string& presetId, bool solo)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->cfg.solo = solo;
    }
}

void MultiPresetMixer::SetPresetInputSource(const std::string& presetId, PresetInputSource source)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->cfg.inputSource = source;
        const bool monoSlot = source != PresetInputSource::All;
        const ChannelLayout rigLayout = mRigInputLayout.load(std::memory_order_acquire);
        const bool dualMono = mGraphsDualMono.load(std::memory_order_acquire);
        inst->executor.SetInputLayout(monoSlot ? ChannelLayout::Mono : rigLayout);
        inst->executor.SetDualMono(monoSlot ? false : dualMono);
    }
}

void MultiPresetMixer::SetMultiThreadedProcessingEnabled(bool enabled)
{
    // Platforms that cannot schedule the helpers safely stay single-threaded
    // whatever the caller asks for; see RealtimeParallel.h.
    enabled = enabled && rtparallel::kParallelDspSupported;

    const bool previous = mMultiThreadedProcessingEnabled.exchange(enabled, std::memory_order_acq_rel);

    if (previous == enabled)
    {
        return;
    }

    if (!enabled)
    {
        mWorkerPool.Stop();
        return;
    }

    if (mPrepared)
    {
        StartWorkers();
    }
}

void MultiPresetMixer::SetInputTrim(double dB)
{
    for (auto& inst : mVoices.Instances())
    {
        inst->executor.SetInputTrim(dB);
    }
}

void MultiPresetMixer::SetOutputTrim(double dB)
{
    for (auto& inst : mVoices.Instances())
    {
        inst->executor.SetOutputTrim(dB);
    }
}

void MultiPresetMixer::EnsureGlobalChainsUpToDate()
{
    if (mGlobalChain.EnsureUpToDate(MakeExecutorSetup()))
    {
        mMasterGain = std::pow(10.0, mGlobalChain.Config().outputGain / 20.0);
        // A rebuilt pre-chain may widen where the old one did not, and the rigs follow it.
        ApplyInputLayout();
    }
}

// ==========================================================================
// Global Signal Chain Configuration
// ==========================================================================

void MultiPresetMixer::ApplyGlobalChainScalars(const GlobalSignalChainConfig& config)
{
    mMonoMode = mHostControlledInput ? false : config.monoMode;
    mDualMono = config.dualMono;
    mInputChannel = std::clamp(config.inputChannel, kInputChannelLeft, kInputChannelSum);
    mLimiterEnabled = config.limiterEnabled;
    mMasterGain = std::pow(10.0, config.outputGain / 20.0);
    mGlobalChain.Pre().SetInputTrim(config.inputGain);
    ApplyInputLayout();
}

void MultiPresetMixer::SetGlobalChainConfig(const GlobalSignalChainConfig& config)
{
    GlobalSignalChainConfig normalized = config;
    GlobalChainEditor::NormalizeConfig(normalized);

    mGlobalChain.Adopt(std::move(normalized));
    ApplyGlobalChainScalars(mGlobalChain.Config());
    EnsureGlobalChainsUpToDate();
}

bool MultiPresetMixer::PrepareGlobalChainSwap(const GlobalSignalChainConfig& config)
{
    // A restored config that turns dual mono on needs the second instances built here, off the
    // lock, for the commit to install.
    if (config.dualMono)
    {
        StageDualMono();
    }

    GlobalSignalChainConfig normalized = config;
    GlobalChainEditor::NormalizeConfig(normalized);
    return mGlobalChain.PrepareSwap(std::move(normalized), MakeExecutorSetup());
}

void MultiPresetMixer::CommitGlobalChainSwap()
{
    // After the swap so the input trim lands on the executor that is now live.
    if (mGlobalChain.CommitSwap())
    {
        ApplyGlobalChainScalars(mGlobalChain.Config());
    }
}

void MultiPresetMixer::SetGlobalPickupMatchEnabled(bool enabled)
{
    EditGlobalChain().SetPickupMatchEnabled(enabled);
}

bool MultiPresetMixer::SetGlobalPickupMatchParam(const std::string& key, double value)
{
    return EditGlobalChain().SetPickupMatchParam(key, value);
}

void MultiPresetMixer::SetGlobalGateEnabled(bool enabled)
{
    EditGlobalChain().SetGateEnabled(enabled);
}

void MultiPresetMixer::SetGlobalGateThreshold(double thresholdDb)
{
    EditGlobalChain().SetGateThreshold(thresholdDb);
}

void MultiPresetMixer::SetGlobalGateAttack(double attackMs)
{
    EditGlobalChain().SetGateAttack(attackMs);
}

void MultiPresetMixer::SetGlobalGateHold(double holdMs)
{
    EditGlobalChain().SetGateHold(holdMs);
}

void MultiPresetMixer::SetGlobalGateRelease(double releaseMs)
{
    EditGlobalChain().SetGateRelease(releaseMs);
}

void MultiPresetMixer::SetGlobalGateHysteresis(double hysteresisDb)
{
    EditGlobalChain().SetGateHysteresis(hysteresisDb);
}

void MultiPresetMixer::SetGlobalGateRange(double rangeDb)
{
    EditGlobalChain().SetGateRange(rangeDb);
}

void MultiPresetMixer::SetGlobalGateStereoLink(bool linked)
{
    EditGlobalChain().SetGateStereoLink(linked);
}

void MultiPresetMixer::SetGlobalTransposeEnabled(bool enabled)
{
    EditGlobalChain().SetTransposeEnabled(enabled);
}

void MultiPresetMixer::SetGlobalTranspose(int semitones)
{
    EditGlobalChain().SetTranspose(semitones);
}

void MultiPresetMixer::SetGlobalEQEnabled(bool enabled)
{
    EditGlobalChain().SetEQEnabled(enabled);
}

void MultiPresetMixer::SetGlobalEQBandGain(int band, double dB)
{
    EditGlobalChain().SetEQBandGain(band, dB);
}

void MultiPresetMixer::SetGlobalEQBandFrequency(int band, double freq)
{
    EditGlobalChain().SetEQBandFrequency(band, freq);
}

void MultiPresetMixer::SetGlobalEQBandQ(int band, double q)
{
    EditGlobalChain().SetEQBandQ(band, q);
}

void MultiPresetMixer::SetGlobalEQBandShape(int band, double shape)
{
    EditGlobalChain().SetEQBandShape(band, shape);
}

void MultiPresetMixer::SetGlobalDoublerEnabled(bool enabled)
{
    EditGlobalChain().SetDoublerEnabled(enabled);
}

void MultiPresetMixer::SetGlobalDoublerDelay(double delayMs)
{
    EditGlobalChain().SetDoublerDelay(delayMs);
}

void MultiPresetMixer::SetGlobalDoublerMix(double mix)
{
    EditGlobalChain().SetDoublerMix(mix);
}

void MultiPresetMixer::SetGlobalDoublerDetune(double cents)
{
    EditGlobalChain().SetDoublerDetune(cents);
}

void MultiPresetMixer::SetGlobalInputGain(double dB)
{
    EditGlobalChain().SetInputGain(dB);
}

void MultiPresetMixer::SetGlobalOutputGain(double dB)
{
    mMasterGain = EditGlobalChain().SetOutputGain(dB);
}

// Node-level control methods
void MultiPresetMixer::SetNodeEnabled(const std::string& presetId, const std::string& nodeId, bool enabled)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->executor.SetNodeEnabled(nodeId, enabled);
    }
}

void MultiPresetMixer::SetNodeParam(const std::string& presetId, const std::string& nodeId, const std::string& key,
                                    double value)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->executor.SetNodeParam(nodeId, key, value);
    }
}

void MultiPresetMixer::SetNodeConfig(const std::string& presetId, const std::string& nodeId, const std::string& key,
                                     const std::string& value)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        inst->executor.SetNodeConfig(nodeId, key, value);
    }
}

EffectProcessor* MultiPresetMixer::RecordNodeConfig(const std::string& presetId, const std::string& nodeId,
                                                    const std::string& key, const std::string& value)
{
    auto* inst = mVoices.Find(presetId);
    return inst ? inst->executor.RecordNodeConfig(nodeId, key, value) : nullptr;
}

void MultiPresetMixer::SetNodeConfigForType(const std::string& type, const std::string& key, const std::string& value)
{
    for (auto& inst : mVoices.Instances())
    {
        inst->executor.SetNodeConfigForType(type, key, value);
    }

    mGlobalChain.Pre().SetNodeConfigForType(type, key, value);
    mGlobalChain.Post().SetNodeConfigForType(type, key, value);
}

void MultiPresetMixer::SetNodeTypeConfigDefault(const std::string& type, const std::string& key,
                                                const std::string& value)
{
    mNodeTypeConfigDefaults[type][key] = value;

    for (auto& inst : mVoices.Instances())
    {
        inst->executor.SetNodeTypeConfigDefault(type, key, value);
    }

    mGlobalChain.Pre().SetNodeTypeConfigDefault(type, key, value);
    mGlobalChain.Post().SetNodeTypeConfigDefault(type, key, value);
}

std::optional<std::pair<std::string, std::string>> MultiPresetMixer::FindFirstEnabledNodeOfType(
    const std::string& effectType) const
{
    for (const auto& inst : mVoices.Instances())
    {
        if (inst->IsRetiring())
        {
            continue;
        }

        const auto nodeIds = inst->executor.FindNodesOfType(effectType, false);

        if (!nodeIds.empty())
        {
            return std::make_pair(inst->cfg.id, nodeIds.front());
        }
    }

    return std::nullopt;
}

std::vector<MultiPresetMixer::NodeReadout> MultiPresetMixer::ReadNodeParamsForType(
    const std::string& effectType, const std::vector<std::string>& paramIds) const
{
    std::vector<NodeReadout> readouts;

    if (effectType.empty() || paramIds.empty())
    {
        return readouts;
    }

    const PresetVoicePool::ReadScope readScope(mVoices);

    auto collect = [&](const SignalGraphExecutor& executor, const char* scope, const std::string& presetId) {
        for (const auto& nodeId : executor.FindNodesOfType(effectType, true))
        {
            const auto* processor = executor.GetNodeProcessor(nodeId);

            if (!processor)
            {
                continue;
            }

            NodeReadout readout;
            readout.scope = scope;
            readout.presetId = presetId;
            readout.nodeId = nodeId;
            readout.values.reserve(paramIds.size());

            for (const auto& paramId : paramIds)
            {
                readout.values.push_back(processor->GetParam(paramId));
            }

            readouts.push_back(std::move(readout));
        }
    };

    collect(mGlobalChain.Pre(), "pre", std::string{});

    for (const auto& inst : mVoices.Instances())
    {
        if (!inst->IsRetiring())
        {
            collect(inst->executor, "preset", inst->cfg.id);
        }
    }

    collect(mGlobalChain.Post(), "post", std::string{});

    return readouts;
}

bool MultiPresetMixer::SetNodeEnabledByType(const std::string& effectType, bool enabled)
{
    return SetAutomatedNodesEnabled(EffectRegistry::Instance().Resolve(effectType), enabled);
}

bool MultiPresetMixer::SetNodeParamByType(const std::string& effectType, const std::string& paramId, double value)
{
    const auto target = FindAutomationTarget(EffectRegistry::Instance().Resolve(effectType));

    if (!target)
    {
        return false;
    }

    SignalGraphExecutor::SetAutomationTargetParam(target, paramId, value);
    return true;
}

SignalGraphExecutor::AutomationTarget MultiPresetMixer::FindAutomationTarget(const std::string& canonicalType)
{
    for (const auto& inst : mVoices.Instances())
    {
        if (inst->IsRetiring())
        {
            continue;
        }

        if (const auto target = inst->executor.FindAutomationTarget(canonicalType))
        {
            return target;
        }
    }

    return {};
}

bool MultiPresetMixer::SetAutomatedNodesEnabled(const std::string& canonicalType, bool enabled)
{
    bool updated = false;

    for (const auto& inst : mVoices.Instances())
    {
        if (!inst->IsRetiring())
        {
            updated = inst->executor.SetAutomatedNodesEnabled(canonicalType, enabled) || updated;
        }
    }

    return updated;
}

namespace
{
/// `visit` on the executor of the preset playing as `presetId`, or when none plays under that id,
/// on each live instance's in turn until one answers. Searching only the mapping's own preset
/// when it is playing keeps a node id another rig happens to share from answering.
template <typename Fn>
auto VisitAutomationInstances(PresetVoicePool& voices, const std::string& presetId, Fn&& visit)
    -> decltype(visit(std::declval<SignalGraphExecutor&>()))
{
    if (auto* own = presetId.empty() ? nullptr : voices.Find(presetId))
    {
        return visit(own->executor);
    }

    for (const auto& inst : voices.Instances())
    {
        if (inst->IsRetiring())
        {
            continue;
        }

        if (auto found = visit(inst->executor))
        {
            return found;
        }
    }

    return {};
}
} // namespace

SignalGraphExecutor::AutomationTarget MultiPresetMixer::FindAutomationTargetById(const std::string& canonicalType,
                                                                                 const std::string& nodeId,
                                                                                 const std::string& presetId)
{
    return VisitAutomationInstances(mVoices, presetId, [&](SignalGraphExecutor& executor) {
        return executor.FindAutomationTargetById(canonicalType, nodeId);
    });
}

const std::shared_ptr<const std::string>* MultiPresetMixer::SetAutomatedNodeEnabledById(
    const std::string& canonicalType, const std::string& nodeId, const std::string& presetId, bool enabled)
{
    return VisitAutomationInstances(mVoices, presetId, [&](SignalGraphExecutor& executor) {
        return executor.SetAutomatedNodeEnabledById(canonicalType, nodeId, enabled);
    });
}

std::optional<bool> MultiPresetMixer::IsAutomatedNodeEnabled(const std::string& canonicalType,
                                                             const std::string& nodeId, const std::string& presetId)
{
    if (nodeId.empty())
    {
        // By type: the first node SetAutomatedNodesEnabled would switch.
        for (const auto& inst : mVoices.Instances())
        {
            if (inst->IsRetiring())
            {
                continue;
            }

            if (const auto enabled = inst->executor.IsAutomatedNodeEnabled(canonicalType, std::string_view{}))
            {
                return enabled;
            }
        }

        return std::nullopt;
    }

    return VisitAutomationInstances(mVoices, presetId, [&](SignalGraphExecutor& executor) {
        return executor.IsAutomatedNodeEnabled(canonicalType, nodeId);
    });
}

std::string MultiPresetMixer::GetNodeConfig(const std::string& presetId, const std::string& nodeId,
                                            const std::string& key) const
{
    if (const auto* inst = mVoices.Find(presetId))
    {
        return inst->executor.GetNodeConfig(nodeId, key);
    }

    return {};
}

EffectProcessor* MultiPresetMixer::GetNodeProcessor(const std::string& presetId, const std::string& nodeId)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        return inst->executor.GetNodeProcessor(nodeId);
    }

    return nullptr;
}

EffectProcessor* MultiPresetMixer::GetGlobalPreNodeProcessor(const std::string& nodeId)
{
    return mGlobalChain.Pre().GetNodeProcessor(nodeId);
}

const EffectProcessor* MultiPresetMixer::GetNodeProcessor(const std::string& presetId, const std::string& nodeId) const
{
    if (const auto* inst = mVoices.Find(presetId))
    {
        return inst->executor.GetNodeProcessor(nodeId);
    }

    return nullptr;
}

void MultiPresetMixer::SetTempo(double bpm)
{
    for (auto& inst : mVoices.Instances())
    {
        inst->executor.SetTempo(bpm);
    }

    mGlobalChain.Pre().SetTempo(bpm);
    mGlobalChain.Post().SetTempo(bpm);
}

bool MultiPresetMixer::LoadNodeResource(const std::string& presetId, const std::string& nodeId, const ResourceRef& ref)
{
    if (auto* inst = mVoices.Find(presetId))
    {
        return inst->executor.LoadNodeResource(nodeId, ref);
    }

    return false;
}

void MultiPresetMixer::TakeDeferredRebuilds(std::vector<GraphRebuildWork>& out)
{
    for (auto& inst : mVoices.Instances())
    {
        if (inst->IsRetiring())
        {
            continue;
        }

        if (auto work = inst->executor.TakeDeferredRebuilds())
        {
            out.push_back({&inst->executor, std::move(work)});
        }
    }

    for (SignalGraphExecutor* executor : {&mGlobalChain.Pre(), &mGlobalChain.Post()})
    {
        if (auto work = executor->TakeDeferredRebuilds())
        {
            out.push_back({executor, std::move(work)});
        }
    }
}

void MultiPresetMixer::CommitDeferredRebuilds(std::vector<GraphRebuildWork>& rebuilds)
{
    // Slots are only installed and retired by the message thread, which is the thread doing this,
    // so a graph is still running unless it started retiring. Each node checks it still runs the
    // processor its work came from.
    const auto isRunning = [this](const SignalGraphExecutor* executor) {
        if (executor == &mGlobalChain.Pre() || executor == &mGlobalChain.Post())
        {
            return true;
        }

        return std::any_of(mVoices.Instances().begin(), mVoices.Instances().end(),
                           [executor](const auto& inst) { return &inst->executor == executor && !inst->IsRetiring(); });
    };

    for (auto& rebuild : rebuilds)
    {
        if (isRunning(rebuild.executor))
        {
            rebuild.executor->CommitDeferredRebuilds(*rebuild.work);
        }
    }
}

// ---------------------------------------------------------------------------
// Destructor / parallel worker lifecycle
// ---------------------------------------------------------------------------

MultiPresetMixer::~MultiPresetMixer()
{
    // Stop tuner callbacks before any other mixer state begins tearing down.
    mTuner.reset();
    mWorkerPool.Stop();
    mReaper.Stop();
}

void MultiPresetMixer::CollectRetiredMainThread()
{
    // First: a hand-over still pending takes its instance from a retired chain, which must not
    // be destroyed before it has.
    CompleteInstanceHandOvers();
    mReaper.CollectMainThread();
}

void MultiPresetMixer::CompleteInstanceHandOvers()
{
    // Gathered under a ReadScope, then completed outside it: completing runs plugin code (a load,
    // when the predecessor is gone) and must not hold the audio thread's collection off meanwhile.
    std::vector<SignalGraphExecutor*> pending;
    {
        const PresetVoicePool::ReadScope scope(mVoices);

        for (const auto& inst : mVoices.Instances())
        {
            if (inst->executor.HasPendingHandOvers())
            {
                pending.push_back(&inst->executor);
            }
        }
    }

    // A predecessor is alive while some instance still holds it: a retired chain stays in the pool
    // until it has faded, and chains with hosted nodes are destroyed only by CollectMainThread(),
    // on this thread, after this.
    const auto isAlive = [this](const EffectProcessor* processor) {
        const PresetVoicePool::ReadScope scope(mVoices);

        for (const auto& inst : mVoices.Instances())
        {
            if (inst->executor.OwnsProcessor(processor))
            {
                return true;
            }
        }

        return false;
    };

    for (auto* executor : pending)
    {
        executor->CompleteHandOvers(isAlive);
    }
}

void MultiPresetMixer::StartWorkers()
{
    const unsigned int hw = std::thread::hardware_concurrency();
    const int workerCount = static_cast<int>(hw > 1 ? hw - 1 : 0);
    mWorkerPool.Start(std::min(workerCount, kMaxParallelWorkers));
}

void MultiPresetMixer::Prepare(double sampleRate, int maxBlockSize)
{
    mSampleRate = sampleRate;
    mMaxBlockSize = maxBlockSize;
    mPrepared = true;
    mMixGainApplied = static_cast<float>(mMixGain);
    mSleepGate.Prepare(sampleRate);

    mVoices.Prepare(sampleRate);

    // Bring the reaper up before any swap can happen, so retiring never has to spawn a
    // thread while the DSP lock is held.
    mReaper.Start();

    // Allocate global temp buffers
    mTempInL.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mTempInR.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mPreChainOutL.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mPreChainOutR.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mPostChainOutL.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mPostChainOutR.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mFoldOutL.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mFoldOutR.resize(static_cast<size_t>(maxBlockSize), 0.0f);
    mTuner->Prepare(sampleRate);
    mLooper.Prepare(sampleRate, maxBlockSize);
    // Starts unfolded: the rebuild below lays every graph out for that.
    mIdenticalInput.Prepare(sampleRate);
    mInputFolded.store(false, std::memory_order_release);
    mOtherInput.Prepare(sampleRate);

    // Build and prepare global signal chains based on current config
    mGlobalChain.MarkNeedsRebuild();
    EnsureGlobalChainsUpToDate();

    AllocateBuffers(maxBlockSize);

    for (auto& inst : mVoices.Instances())
    {
        inst->executor.Prepare(sampleRate, maxBlockSize);
    }

    // Start worker threads for parallel preset processing.
    if (mMultiThreadedProcessingEnabled.load(std::memory_order_acquire))
    {
        StartWorkers();
    }
    else
    {
        mWorkerPool.Stop();
    }
}

void MultiPresetMixer::Reset()
{
    mSleepGate.Wake();
    mOtherInput.Reset();
    mMixGainApplied = static_cast<float>(mMixGain);
    mGlobalChain.Pre().Reset();
    mGlobalChain.Post().Reset();

    for (auto& inst : mVoices.Instances())
    {
        inst->executor.Reset();
    }
}

void MultiPresetMixer::ObserveRawHardwareInput(float* const* inputs, int numSamples) noexcept
{
    if (mWatchedMonoInputChannel < 0 || !inputs || !inputs[0] || !inputs[1] || numSamples <= 0)
    {
        return;
    }

    mOtherInput.Feed(inputs[0], inputs[1], numSamples, mWatchedMonoInputChannel);
}

bool MultiPresetMixer::FeedTuner(float** inputs, int numSamples)
{
    if (!mPrepared || mVoices.Instances().empty() || !mTuner || !mTuner->IsActive() || numSamples <= 0)
    {
        return false;
    }

    const int maxChunk = mMaxBlockSize > 0 ? mMaxBlockSize : numSamples;
    const bool applyCalibration = std::abs(mUserInputCalibrationGainLinear - 1.0f) > 1.0e-4f;
    int offset = 0;

    while (offset < numSamples)
    {
        const int chunk = std::min(maxChunk, numSamples - offset);
        const float* inL = (inputs && inputs[0]) ? inputs[0] + offset : nullptr;
        const float* inR = (inputs && inputs[1]) ? inputs[1] + offset : nullptr;
        const float* mono = nullptr;

        if (mEffectiveInputMode == InputMode::Mono && (inL || inR))
        {
            const float* left = inL ? inL : inR;
            const float* right = inR ? inR : inL;

            if (mFoldChannel == kInputChannelSum)
            {
                for (int i = 0; i < chunk; ++i)
                {
                    mTempInL[static_cast<std::size_t>(i)] = 0.5f * (left[i] + right[i]);
                }
            }
            else
            {
                std::copy_n(mFoldChannel == kInputChannelRight ? right : left, chunk, mTempInL.data());
            }

            if (applyCalibration)
            {
                for (int i = 0; i < chunk; ++i)
                {
                    mTempInL[static_cast<std::size_t>(i)] *= mUserInputCalibrationGainLinear;
                }
            }

            mono = mTempInL.data();
        }
        else if (const float* source = inL ? inL : inR)
        {
            if (applyCalibration)
            {
                for (int i = 0; i < chunk; ++i)
                {
                    mTempInL[static_cast<std::size_t>(i)] = source[i] * mUserInputCalibrationGainLinear;
                }

                mono = mTempInL.data();
            }
            else
            {
                mono = source;
            }
        }

        if (mono)
        {
            mTuner->Process(mono, chunk);
        }

        offset += chunk;
    }

    return true;
}

void MultiPresetMixer::Process(float** inputs, float** outputs, int numSamples, bool tunerAlreadyFed)
{
    if (!outputs || numSamples <= 0)
    {
        return;
    }

    // A host is supposed to respect the block size we were prepared with, but not all of
    // them do. Clamping alone kept us inside our buffers at the cost of leaving the tail of
    // the caller's output buffer untouched -- and since hosts reuse those buffers, the
    // stale previous block plays through as a click. Split the work instead so the whole
    // buffer is always written. Telemetry counts these violations for the host.
    if (mPrepared && mMaxBlockSize > 0 && numSamples > mMaxBlockSize)
    {
        mTelemetry.NoteOversizedBlock();

        int offset = 0;

        while (offset < numSamples)
        {
            const int chunk = std::min(mMaxBlockSize, numSamples - offset);
            float* chunkIn[2] = {inputs && inputs[0] ? inputs[0] + offset : nullptr,
                                 inputs && inputs[1] ? inputs[1] + offset : nullptr};
            float* chunkOut[2] = {outputs[0] ? outputs[0] + offset : nullptr,
                                  outputs[1] ? outputs[1] + offset : nullptr};
            Process(chunkIn, chunkOut, chunk, tunerAlreadyFed);
            offset += chunk;
        }

        return;
    }

    // A mono output (a one-channel bus or device) gets the whole stereo mix folded into it, so
    // whatever sits on the right side is summed in rather than dropped. A mono mix has the same
    // samples on both sides and folds to exactly itself.
    if (mOutputChannelCount < 2 || !outputs[1])
    {
        if (outputs[0] && mPrepared && numSamples <= static_cast<int>(mFoldOutL.size()))
        {
            // The centre pan's 3 dB made up before the fold rather than after, so the meters and
            // the limiter see what the one channel gets (SetMonoOutputUnity).
            constexpr float kSqrt2 = 1.41421356f;
            const float makeup = mMonoOutputUnity.load(std::memory_order_relaxed) ? kSqrt2 : 1.0f;
            float* foldOutputs[2] = {mFoldOutL.data(), mFoldOutR.data()};
            ProcessStereoBlock(inputs, foldOutputs, numSamples, makeup, tunerAlreadyFed);

            for (int i = 0; i < numSamples; ++i)
            {
                const float folded =
                    0.5f * (mFoldOutL[static_cast<std::size_t>(i)] + mFoldOutR[static_cast<std::size_t>(i)]);
                outputs[0][i] = folded;

                if (outputs[1])
                {
                    outputs[1][i] = folded;
                }
            }

            return;
        }
    }

    ProcessStereoBlock(inputs, outputs, numSamples, 1.0f, tunerAlreadyFed);
}

void MultiPresetMixer::ProcessStereoBlock(float** inputs, float** outputs, int numSamples, float outputGain,
                                          bool tunerAlreadyFed)
{
    const bool diagnosticsEnabled = mTelemetry.IsEnabled();

    // Multi-core processing off (a plugin's default): the whole block runs on this thread. Every
    // helper pool refuses work from it while the scope lasts, so there is no preset fan-out, no
    // parallel graph level (a composite's inner graph included), and the NAM and IR nodes do both
    // stereo lanes themselves rather than handing one to the shared helper.
    const bool multiCore = mMultiThreadedProcessingEnabled.load(std::memory_order_acquire);
    std::optional<rtparallel::ScopedSharedHelpersRefused> singleThreaded;

    if (!multiCore)
    {
        singleThreaded.emplace();
    }

    // NOTE: Do NOT call EnsureGlobalChainsUpToDate() here.
    // Rebuilding global chains allocates memory which is unsafe on the audio thread.
    // The chains are rebuilt from Prepare() and SetGlobalChainConfig() on the UI/main thread.

    // Input levelling training listens to the raw input whether or not anything is loaded to
    // play it through.
    mInputLevelHold.Feed(inputs ? inputs[0] : nullptr, inputs ? inputs[1] : nullptr, numSamples);

    // Safety check: ensure we're prepared before processing
    if (!mPrepared || mVoices.Instances().empty())
    {
        // Output silence if not ready
        if (outputs[0])
        {
            std::fill(outputs[0], outputs[0] + numSamples, 0.0f);
        }

        if (outputs[1])
        {
            std::fill(outputs[1], outputs[1] + numSamples, 0.0f);
        }

        return;
    }

    // Prepare input based on global mono/stereo settings
    float* processInL = inputs ? inputs[0] : nullptr;
    float* processInR = inputs ? inputs[1] : nullptr;

    // Counted before the mono fold and the trim, which would hide a converter that clipped.
    const auto metered = MeteredInputs(processInL != nullptr, processInR != nullptr);
    const int inputClips = diagnosticsEnabled
                               ? MixerTelemetry::CountClips(metered[0] ? processInL : nullptr, numSamples) +
                                     MixerTelemetry::CountClips(metered[1] ? processInR : nullptr, numSamples)
                               : 0;

    if (mEffectiveInputMode == InputMode::Mono && (processInL || processInR))
    {
        // Mono: the chosen input, or both summed, on both channels. A mono bus hands over no
        // right channel at all, and a missing one reads as the other.
        const float* left = processInL ? processInL : processInR;
        const float* right = processInR ? processInR : processInL;

        if (mFoldChannel == kInputChannelSum)
        {
            for (int i = 0; i < numSamples; ++i)
            {
                mTempInL[static_cast<std::size_t>(i)] = 0.5f * (left[i] + right[i]);
            }
        }
        else
        {
            std::copy_n(mFoldChannel == kInputChannelRight ? right : left, numSamples, mTempInL.data());
        }

        std::copy_n(mTempInL.data(), numSamples, mTempInR.data());
        processInL = mTempInL.data();
        processInR = mTempInR.data();
    }

    // The meters show what the rigs hear: after the fold in Mono (both sides are then the same),
    // and only the inputs a rig listens to otherwise. A guitar in the wrong socket reads silence.
    const bool foldedToMono = mEffectiveInputMode == InputMode::Mono;
    const auto recordInput = [&](MixerTelemetry::Stage stage) {
        if (diagnosticsEnabled)
        {
            mTelemetry.Record(stage, foldedToMono || metered[0] ? processInL : nullptr,
                              foldedToMono || metered[1] ? processInR : nullptr, numSamples, inputClips);
        }
    };

    recordInput(MixerTelemetry::Stage::RawInput);

    // The looper's DI: the selected input in Mono, both in Stereo, before calibration — a layer
    // stores its calibration instead, so a DI exported as a riff is not calibrated twice on replay.
    mLooper.NoteInput(processInL, mEffectiveInputMode == InputMode::Mono ? nullptr : processInR, numSamples,
                      mUserInputCalibrationGainLinear);

    if (std::abs(mUserInputCalibrationGainLinear - 1.0f) > 1.0e-4f)
    {
        if (processInL)
        {
            for (int i = 0; i < numSamples; ++i)
            {
                mTempInL[static_cast<std::size_t>(i)] = processInL[i] * mUserInputCalibrationGainLinear;
            }

            processInL = mTempInL.data();
        }

        if (processInR)
        {
            for (int i = 0; i < numSamples; ++i)
            {
                mTempInR[static_cast<std::size_t>(i)] = processInR[i] * mUserInputCalibrationGainLinear;
            }

            processInR = mTempInR.data();
        }
    }

    recordInput(MixerTelemetry::Stage::Input);

    UpdateIdenticalInputFold(processInL, processInR, numSamples);

    // Process tuner FIRST (before any processing, uses raw input for accurate pitch detection)
    if (mTuner->IsActive())
    {
        if (!tunerAlreadyFed)
        {
            // The folded input in Mono; input 1 otherwise.
            mTuner->Process(processInL ? processInL : processInR, numSamples);
        }

        // If the tuner (not only LISTEN) is on and not in live mode, mute the output. A loop
        // keeps time, silently.
        if (mTuner->IsEnabled() && !mTuner->IsLiveMode())
        {
            if (outputs[0])
            {
                std::fill(outputs[0], outputs[0] + numSamples, 0.0f);
            }

            if (outputs[1])
            {
                std::fill(outputs[1], outputs[1] + numSamples, 0.0f);
            }

            FinishOutputBlock(outputs, numSamples, outputGain, BlockExit::TunerMuted, 0.0, diagnosticsEnabled);
            return;
        }
    }

    // ==========================================================================
    // SLEEP ON SILENCE: skip every chain once input and output have both been quiet for a
    // while (SilenceSleepGate). Measured on the block as it arrived, after any demo preview
    // or test tone was mixed in, so those wake it like playing does.
    // ==========================================================================
    const float sleepInputPeak =
        SilenceSleepGate::PeakOf(inputs ? inputs[0] : nullptr, inputs ? inputs[1] : nullptr, numSamples);
    const auto preTraits = mGlobalChain.Pre().GetSleepTraits();
    const auto postTraits = mGlobalChain.Post().GetSleepTraits();
    // A looper armed, counting in, recording or writing a tail needs the chains to hear the first
    // note; a loop that only plays does not keep them awake.
    bool sleepAllowed = mSleepOnSilenceEnabled.load(std::memory_order_acquire) &&
                        !mHoldAwake.load(std::memory_order_acquire) && !mTuner->IsEnabled() && !preTraits.keepsAwake &&
                        !postTraits.keepsAwake && !mLooper.WantsChainsAwake();
    // A delay or reverb that is bypassed rings nothing out: the global Doubler, off by default,
    // would otherwise hold every session awake for the long hold instead of the short one.
    bool sleepCanRingOut = (preTraits.canRingOut && !mGlobalChain.Pre().AllRingOutNodesBypassed()) ||
                           (postTraits.canRingOut && !mGlobalChain.Post().AllRingOutNodesBypassed());

    for (const auto& inst : mVoices.Instances())
    {
        const auto traits = inst->executor.GetSleepTraits();
        sleepCanRingOut = sleepCanRingOut || (traits.canRingOut && !inst->executor.AllRingOutNodesBypassed());

        // A crossfade or ring-out only advances on blocks that run, and a graph that keeps
        // the gate awake means it.
        if (inst->phase != InstancePhase::Active || traits.keepsAwake)
        {
            sleepAllowed = false;
        }
    }

    if (mSleepGate.ShouldSkip(sleepInputPeak, sleepAllowed))
    {
        for (float* channel : {outputs[0], outputs[1]})
        {
            if (channel)
            {
                std::fill(channel, channel + numSamples, 0.0f);
            }
        }

        if (diagnosticsEnabled)
        {
            mGlobalChain.Pre().NoteBlockSkipped();
            mGlobalChain.Post().NoteBlockSkipped();

            for (auto& inst : mVoices.Instances())
            {
                inst->executor.NoteBlockSkipped();
            }
        }

        FinishOutputBlock(outputs, numSamples, outputGain, BlockExit::Asleep, 0.0, diagnosticsEnabled);
        return;
    }

    // ==========================================================================
    // GLOBAL PRE-CHAIN: Input → Noise Gate → Transpose
    // ==========================================================================
    float* preChainInputs[2] = {processInL, processInR};
    float* preChainOutputs[2] = {mPreChainOutL.data(), mPreChainOutR.data()};
    mGlobalChain.Pre().Process(preChainInputs, preChainOutputs, numSamples);

    // This block's DSP time, every chain that ran summed as GetPerformanceStats() sums them, for
    // the peak load. Each executor has just timed itself; adding the numbers up costs nothing.
    double blockDspUs = mGlobalChain.Pre().LastBlockProcessingTimeUs();

    // ==========================================================================
    // PRESET PROCESSING: Process each active preset and mix
    // ==========================================================================

    // Detect solo mode. Instances fading out after a swap never participate in the solo
    // decision — they are on their way out and must stay audible for the whole ramp.
    bool anySolo = false;

    for (const auto& inst : mVoices.Instances())
    {
        if (!inst->IsRetiring() && inst->cfg.solo)
        {
            anySolo = true;
            break;
        }
    }

    // Muted, or soloed out. Not heard, but not stopped at once either: see mixInstance.
    const auto silenced = [&](const PresetInstance& inst) { return inst.cfg.mute || (anySolo && !inst.cfg.solo); };

    const auto isAudible = [&](const PresetInstance& inst) {
        // Silent, and its tail has rung out: skip the chain entirely. Skipped as soon as it
        // was muted, a delay or a reverb froze mid-tail and replayed it on the unmute.
        if (silenced(inst) && inst.muteGain <= 0.0f && inst.muteDrainSamplesRemaining <= 0)
        {
            return false;
        }

        if (inst.phase == InstancePhase::Tailing)
        {
            // Ringing out. Its own decay is what ends it, not a gain ramp.
            return true;
        }

        if (inst.IsRetiring())
        {
            // Fully faded out but not yet handed to the reaper (the queue was busy last
            // block). It contributes nothing, so skip the chain entirely.
            return inst.fadeSamplesRemaining > 0;
        }

        return true;
    };

    // What an instance reads this block. Everything live shares the pre-chain output (or one
    // channel of it when the slot selects Input 1 or Input 2); a tailing instance gets its own
    // copy, ramped to zero, so no new playing enters a chain the player has already switched
    // away from — only what is still circulating in it.
    const auto instanceInputs = [&](PresetInstance& inst) -> std::array<float*, 2> {
        float* srcL = mPreChainOutL.data();
        float* srcR = mPreChainOutR.data();

        if (inst.cfg.inputSource == PresetInputSource::Input1)
        {
            srcR = srcL;
        }
        else if (inst.cfg.inputSource == PresetInputSource::Input2)
        {
            srcL = srcR;
        }

        if (!inst.tailInput)
        {
            return {srcL, srcR};
        }

        inst.FillTailInput(srcL, srcR, numSamples);
        return {inst.tailInL.data(), inst.tailInR.data()};
    };

    // Mix one processed instance into the accumulator, applying its mixer gain, pan and
    // (when it is mid-swap) a linear fade ramp across the block.
    // Every instance that ran this block is mixed exactly once, on this thread, whichever path ran it.
    const auto mixInstance = [&](PresetInstance& inst) {
        blockDspUs += inst.executor.LastBlockProcessingTimeUs();

        // Mute, and being soloed out, ramp over the declick length rather than stepping. A
        // chain that has reached silence is still run (isAudible) until its tail has rung
        // out, so that an unmute has nothing stale to replay; here it has nothing to mix.
        const float muteTarget = silenced(inst) ? 0.0f : 1.0f;
        const float muteStart = inst.muteGain;

        if (muteStart <= 0.0f && muteTarget <= 0.0f)
        {
            inst.muteDrainSamplesRemaining = std::max(0, inst.muteDrainSamplesRemaining - numSamples);
            return;
        }

        const float muteStep = static_cast<float>(numSamples) / static_cast<float>(PresetVoicePool::kFadeSamples);
        const float muteEnd = muteTarget > muteStart ? std::min(muteTarget, muteStart + muteStep)
                                                     : std::max(muteTarget, muteStart - muteStep);
        inst.muteGain = muteEnd;

        if (muteEnd <= 0.0f)
        {
            inst.muteDrainSamplesRemaining = static_cast<int>(mSampleRate * kMuteDrainSeconds);
        }

        float gL = 1.0f, gR = 1.0f;
        ComputePanGains(inst.cfg.pan, gL, gR);
        const float baseL = static_cast<float>(inst.cfg.mix) * gL;
        const float baseR = static_cast<float>(inst.cfg.mix) * gR;

        float fadeStart = 1.0f, fadeEnd = 1.0f;

        if (inst.phase != InstancePhase::Active)
        {
            inst.GetFadeGains(numSamples, fadeStart, fadeEnd);
        }

        if (fadeStart == fadeEnd && muteStart == muteEnd)
        {
            const float gainL = baseL * fadeStart * muteStart;
            const float gainR = baseR * fadeStart * muteStart;

            for (int i = 0; i < numSamples; ++i)
            {
                if (outputs[0])
                {
                    outputs[0][i] += inst.outL[static_cast<size_t>(i)] * gainL;
                }

                if (outputs[1])
                {
                    outputs[1][i] += inst.outR[static_cast<size_t>(i)] * gainR;
                }
            }

            return;
        }

        // Divide by numSamples, not numSamples-1: the last sample of this block lands one
        // step short of the end gain, which is exactly where the next block starts. Using
        // numSamples-1 would repeat that value and put a one-sample flat spot in the ramp.
        const float step = (fadeEnd - fadeStart) / static_cast<float>(numSamples);
        const float muteRampStep = (muteEnd - muteStart) / static_cast<float>(numSamples);

        float fade = fadeStart;
        float mute = muteStart;

        for (int i = 0; i < numSamples; ++i, fade += step, mute += muteRampStep)
        {
            if (outputs[0])
            {
                outputs[0][i] += inst.outL[static_cast<size_t>(i)] * baseL * fade * mute;
            }

            if (outputs[1])
            {
                outputs[1][i] += inst.outR[static_cast<size_t>(i)] * baseR * fade * mute;
            }
        }
    };

    // Clear preset mix accumulator (use outputs as accumulator)
    if (outputs[0])
    {
        std::fill(outputs[0], outputs[0] + numSamples, 0.0f);
    }

    if (outputs[1])
    {
        std::fill(outputs[1], outputs[1] + numSamples, 0.0f);
    }

    // Count live instances to decide whether to use parallel dispatch. Deliberately *not*
    // the ones on their way out: a tail is a passenger, not a reason to fan out, and letting
    // one flip a single-preset session onto the parallel path put a spin-wait on
    // normal-priority workers into every switch — with the DSP lock held, so a worker that
    // did not get scheduled promptly hung the whole app. A retiring instance still rides
    // along once the live set has earned the fan-out on its own.
    int liveCount = 0;
    int totalWorkUnits = 0;

    for (const auto& inst : mVoices.Instances())
    {
        if (!inst->IsRetiring() && isAudible(*inst))
        {
            ++liveCount;
            totalWorkUnits += inst->complexityScore * numSamples;
        }
    }

    const bool useParallel =
        ShouldUseParallelPresetDispatch(multiCore, liveCount, totalWorkUnits, mWorkerPool.HasWorkers());

    // Avoid nested parallelism: if mixer-level fan-out is active, run each preset graph serially.
    for (auto& inst : mVoices.Instances())
    {
        inst->executor.SetParallelLevelsEnabled(!useParallel);
    }

    if (useParallel)
    {
        // Pack work items (up to kMaxWorkItems); any extras fall through to serial below.
        int wi = 0;

        for (auto& instPtr : mVoices.Instances())
        {
            auto& inst = *instPtr;

            if (!isAudible(inst))
            {
                continue;
            }

            // Resolved on this thread before the tasks are published: a worker must never
            // be the one writing a tail's ramped input.
            const auto ins = instanceInputs(inst);

            if (wi < kMaxWorkItems)
            {
                mWorkItems[static_cast<size_t>(wi)] = {&inst, ins[0], ins[1], numSamples};
                ++wi;
            }
            else
            {
                // Overflow beyond kMaxWorkItems: process serially and mix immediately.
                float* presetInPtrs[2] = {ins[0], ins[1]};
                float* presetOutPtrs[2] = {inst.outL.data(), inst.outR.data()};
                inst.executor.Process(presetInPtrs, presetOutPtrs, numSamples);
                mixInstance(inst);
            }
        }

        // The audio thread takes items alongside the workers, and the pool returns once every
        // item has run, holding the DSP lock throughout (see RealtimeTaskPool::Run for how it
        // waits on a worker that has not been scheduled).
        auto processItem = [this](int index) {
            const auto& item = mWorkItems[static_cast<size_t>(index)];
            float* ins[2] = {item.preChainOutL, item.preChainOutR};
            float* outs[2] = {item.inst->outL.data(), item.inst->outR.data()};
            item.inst->executor.Process(ins, outs, item.numSamples);
        };

        mWorkerPool.Run(wi, processItem);

        // Mix all parallel outputs into the accumulator.
        for (int i = 0; i < wi; ++i)
        {
            mixInstance(*mWorkItems[static_cast<size_t>(i)].inst);
        }
    }
    else
    {
        // Serial path: single active preset or no worker threads available.
        for (auto& instPtr : mVoices.Instances())
        {
            auto& inst = *instPtr;

            if (!isAudible(inst))
            {
                continue;
            }

            const auto ins = instanceInputs(inst);
            float* presetInPtrs[2] = {ins[0], ins[1]};
            float* presetOutPtrs[2] = {inst.outL.data(), inst.outR.data()};
            inst.executor.Process(presetInPtrs, presetOutPtrs, numSamples);
            mixInstance(inst);
        }
    }

    // Advance swap ramps once per block, after every mix site, then drop any instance that
    // has finished fading out.
    mVoices.AdvanceRamps(numSamples);
    mVoices.CollectFinishedFadeOuts();

    // ==========================================================================
    // MIX GAIN: the Multi-Rig's own level, applied to the summed preset mix ahead
    // of the global post-chain and the global output stage. Slewed, a unity step
    // per 10 ms: applied flat per block, the level knob zippered, and the snap to
    // unity as a swap left the mix jumped an outgoing tail by the whole trim.
    // ==========================================================================
    const float mixGainTarget = static_cast<float>(mMixGain);
    float mixGain = mMixGainApplied;

    if (mixGain != mixGainTarget)
    {
        constexpr float kMixGainSlewPerSecond = 100.0f;
        const float maxStep = static_cast<float>(kMixGainSlewPerSecond / std::max(1.0, mSampleRate));

        for (int i = 0; i < numSamples; ++i)
        {
            mixGain += std::clamp(mixGainTarget - mixGain, -maxStep, maxStep);

            for (float* channel : {outputs[0], outputs[1]})
            {
                if (channel)
                {
                    channel[i] *= mixGain;
                }
            }
        }

        mMixGainApplied = mixGain;
    }
    else if (mixGain != 1.0f)
    {
        for (float* channel : {outputs[0], outputs[1]})
        {
            if (!channel)
            {
                continue;
            }

            for (int i = 0; i < numSamples; ++i)
            {
                channel[i] *= mixGain;
            }
        }
    }

    // ==========================================================================
    // GLOBAL POST-CHAIN: EQ → Doubler
    // ==========================================================================
    float* postChainOutputs[2] = {mPostChainOutL.data(), mPostChainOutR.data()};
    mGlobalChain.Post().Process(outputs, postChainOutputs, numSamples);
    blockDspUs += mGlobalChain.Post().LastBlockProcessingTimeUs();

    // Copy post-chain output back to main outputs
    if (outputs[0])
    {
        std::copy(mPostChainOutL.begin(), mPostChainOutL.begin() + numSamples, outputs[0]);
    }

    if (outputs[1])
    {
        std::copy(mPostChainOutR.begin(), mPostChainOutR.begin() + numSamples, outputs[1]);
    }

    // What the chains made, before the output level: a muted or turned-down output is no
    // reason to think they have gone quiet.
    mSleepGate.NoteProcessed(sleepInputPeak,
                             SilenceSleepGate::PeakOf(mPostChainOutL.data(), mPostChainOutR.data(), numSamples),
                             numSamples, sleepCanRingOut);

    FinishOutputBlock(outputs, numSamples, outputGain, BlockExit::Processed, blockDspUs, diagnosticsEnabled);
}

void MultiPresetMixer::FinishOutputBlock(float** outputs, int numSamples, float outputGain, BlockExit exit,
                                         double blockDspUs, bool diagnosticsEnabled)
{
    // ==========================================================================
    // LOOPER: records what the chains made (silence if they did not run), then
    // adds its playback. The metronome and the backing track come later, so a
    // layer never holds them.
    // ==========================================================================
    const bool looped = mLooper.Process(outputs[0], outputs[1], numSamples, exit == BlockExit::TunerMuted);

    if (exit != BlockExit::Processed && !looped)
    {
        if (exit == BlockExit::Asleep && diagnosticsEnabled)
        {
            mTelemetry.Record(MixerTelemetry::Stage::Output, outputs[0], outputs[1], numSamples);
        }

        return;
    }

    // ==========================================================================
    // FINAL OUTPUT STAGE: Master gain, limiter
    // ==========================================================================

    // Apply master gain, with the mono fold's makeup when there is one
    const float master =
        mOutputMuted.load(std::memory_order_relaxed) ? 0.0f : static_cast<float>(mMasterGain) * outputGain;

    if (master != 1.0f)
    {
        if (outputs[0])
        {
            for (int i = 0; i < numSamples; ++i)
            {
                outputs[0][i] *= master;
            }
        }

        if (outputs[1])
        {
            for (int i = 0; i < numSamples; ++i)
            {
                outputs[1][i] *= master;
            }
        }
    }

    if (diagnosticsEnabled)
    {
        mTelemetry.Record(MixerTelemetry::Stage::Output, outputs ? outputs[0] : nullptr, outputs ? outputs[1] : nullptr,
                          numSamples);

        // Kept when it beats the span's peak so far. A take between the load and the store can
        // only move this one block into the next span.
        const double realTimeUs = (static_cast<double>(numSamples) / mSampleRate) * 1e6;

        if (realTimeUs > 0.0 && exit == BlockExit::Processed)
        {
            const double loadPercent = (blockDspUs / realTimeUs) * 100.0;

            if (loadPercent > mPeakDspLoadPercent.load(std::memory_order_relaxed))
            {
                mPeakDspLoadPercent.store(loadPercent, std::memory_order_relaxed);
            }
        }
    }

    // The output readout's loudness is measured where the output meter is.
    if (auto* tap = mActiveOutputLoudnessTap.load(std::memory_order_acquire); tap && outputs && outputs[0])
    {
        tap->Push(outputs[0], outputs[1], numSamples);
    }

    // Optional simple limiter (clip)
    if (mLimiterEnabled)
    {
        const float outputProtectionCeilingLinear = static_cast<float>(GetOutputProtectionCeilingLinear());

        if (outputs[0])
        {
            for (int i = 0; i < numSamples; ++i)
            {
                outputs[0][i] =
                    std::clamp(outputs[0][i], -outputProtectionCeilingLinear, outputProtectionCeilingLinear);
            }
        }

        if (outputs[1])
        {
            for (int i = 0; i < numSamples; ++i)
            {
                outputs[1][i] =
                    std::clamp(outputs[1][i], -outputProtectionCeilingLinear, outputProtectionCeilingLinear);
            }
        }
    }
}

void MultiPresetMixer::SetSignalDiagnosticsEnabled(bool enabled)
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    mTelemetry.SetEnabled(enabled);
    mGlobalChain.Pre().SetSignalDiagnosticsEnabled(enabled);
    mGlobalChain.Post().SetSignalDiagnosticsEnabled(enabled);

    for (auto& inst : mVoices.Instances())
    {
        inst->executor.SetSignalDiagnosticsEnabled(enabled);
    }
}

MultiPresetMixer::SignalDiagnosticsSnapshot MultiPresetMixer::GetSignalDiagnosticsSnapshot() const
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    SignalDiagnosticsSnapshot snapshot = mTelemetry.GetSnapshot();

    const auto preLevels = mGlobalChain.Pre().GetNodeSignalLevels();
    const auto postLevels = mGlobalChain.Post().GetNodeSignalLevels();

    snapshot.nodes.reserve(preLevels.size() + postLevels.size() + mVoices.Instances().size() * 8);

    for (const auto& entry : preLevels)
    {
        snapshot.nodes.push_back(MixerTelemetry::ToSnapshotNode(entry, "pre", {}));
    }

    for (const auto& inst : mVoices.Instances())
    {
        if (inst->IsRetiring())
        {
            continue;
        }

        for (const auto& entry : inst->executor.GetNodeSignalLevels())
        {
            snapshot.nodes.push_back(MixerTelemetry::ToSnapshotNode(entry, "preset", inst->cfg.id));
        }
    }

    for (const auto& entry : postLevels)
    {
        snapshot.nodes.push_back(MixerTelemetry::ToSnapshotNode(entry, "post", {}));
    }

    return snapshot;
}

SignalGraphExecutor* MultiPresetMixer::FindTapExecutor(std::string_view scope, const std::string& presetId)
{
    if (scope == "pre")
    {
        return &mGlobalChain.Pre();
    }

    if (scope == "post")
    {
        return &mGlobalChain.Post();
    }

    if (scope == "preset")
    {
        for (auto& inst : mVoices.Instances())
        {
            if (!inst->IsRetiring() && (presetId.empty() || inst->cfg.id == presetId))
            {
                return &inst->executor;
            }
        }
    }

    return nullptr;
}

bool MultiPresetMixer::ReadNodeSpectrum(std::string_view scope, const std::string& presetId, const std::string& nodeId,
                                        SpectrumTap::Bins& out)
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    SignalGraphExecutor* executor = FindTapExecutor(scope, presetId);

    // Watching again on every read is what carries the tap onto an executor built since the
    // last one -- a preset swap or a global chain rebuild replaces the executor outright.
    return executor && executor->WatchNodeSpectrum(nodeId) && executor->ReadWatchedSpectrum(out);
}

bool MultiPresetMixer::ReadNodeSpectrum(std::string_view scope, const std::string& presetId, const std::string& nodeId,
                                        WatchedSpectrum& out)
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    SignalGraphExecutor* executor = FindTapExecutor(scope, presetId);
    return executor && executor->WatchNodeSpectrum(nodeId) && executor->ReadWatchedSpectrum(out);
}

void MultiPresetMixer::ClearSpectrumTaps()
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    mGlobalChain.Pre().ClearSpectrumWatch();
    mGlobalChain.Post().ClearSpectrumWatch();

    for (auto& inst : mVoices.Instances())
    {
        inst->executor.ClearSpectrumWatch();
    }
}

bool MultiPresetMixer::ReadNodeLoudness(std::string_view scope, const std::string& presetId, const std::string& nodeId,
                                        LoudnessTap::Reading& out)
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    SignalGraphExecutor* executor = FindTapExecutor(scope, presetId);

    // As for the spectrum. A replaced executor starts a fresh tap, so a preset swap restarts the
    // integrated value: it is a different signal from then on.
    return executor && executor->WatchNodeLoudness(nodeId) && executor->ReadWatchedLoudness(out);
}

void MultiPresetMixer::ClearLoudnessTaps()
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    mGlobalChain.Pre().ClearLoudnessWatch();
    mGlobalChain.Post().ClearLoudnessWatch();

    for (auto& inst : mVoices.Instances())
    {
        inst->executor.ClearLoudnessWatch();
    }
}

bool MultiPresetMixer::ReadOutputLoudness(LoudnessTap::Reading& out)
{
    if (mActiveOutputLoudnessTap.load(std::memory_order_acquire) == nullptr)
    {
        if (!mOutputLoudnessTap)
        {
            mOutputLoudnessTap = std::make_unique<LoudnessTap>();
        }

        // Restarted before the audio thread can push to it, so nothing from an earlier watch
        // is measured again.
        mOutputLoudnessTap->Restart();
        mActiveOutputLoudnessTap.store(mOutputLoudnessTap.get(), std::memory_order_release);
    }

    out = mOutputLoudnessTap->Analyze(mSampleRate);
    return true;
}

void MultiPresetMixer::ClearOutputLoudnessTap()
{
    mActiveOutputLoudnessTap.store(nullptr, std::memory_order_release);
}

std::vector<std::string> MultiPresetMixer::GetActivePresetIds() const
{
    std::vector<std::string> ids;
    ids.reserve(mVoices.Instances().size());

    for (const auto& inst : mVoices.Instances())
    {
        if (!inst->IsRetiring())
        {
            ids.push_back(inst->cfg.id);
        }
    }

    return ids;
}

std::vector<std::string> MultiPresetMixer::GetPresetNodeTypes(const std::string& presetId) const
{
    const auto* inst = mVoices.Find(presetId);

    if (!inst)
    {
        return {};
    }

    return inst->executor.GetNodeTypes();
}

std::optional<MultiPresetMixer::InstanceConfig> MultiPresetMixer::GetPresetConfig(const std::string& presetId) const
{
    if (const auto* inst = mVoices.Find(presetId))
    {
        return inst->cfg;
    }

    return std::nullopt;
}

size_t MultiPresetMixer::GetPresetCount() const
{
    return mVoices.LiveCount();
}

size_t MultiPresetMixer::GetRetiringPresetCount() const
{
    return mVoices.RetiringCount();
}

void MultiPresetMixer::AllocateBuffers(int maxBlockSize)
{
    for (auto& inst : mVoices.Instances())
    {
        inst->ResizeBuffers(maxBlockSize);
    }
}

void MultiPresetMixer::ComputePanGains(double pan, float& gL, float& gR)
{
    // Equal-power pan law
    // pan in [-1, 1] maps to theta in [0, pi/2]
    constexpr double kPi = 3.14159265358979323846;
    const double theta = (pan + 1.0) * (kPi * 0.25); // (-1)->0, 0->pi/4, 1->pi/2
    gL = static_cast<float>(std::cos(theta));
    gR = static_cast<float>(std::sin(theta));
}

SignalGraphExecutor::DSPPerformanceStats MultiPresetMixer::GetPerformanceStats() const
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    SignalGraphExecutor::DSPPerformanceStats aggregatedStats;

    // Node ids only distinguish nodes inside one executor, so every id is rewritten to
    // `<scope>::<nodeId>` on the way in. Merging them unscoped would fold every
    // executor's `__input__` into one entry, and two mixer slots running the same preset
    // would collide on every node it has.
    const auto mergeStats = [&aggregatedStats](const SignalGraphExecutor::DSPPerformanceStats& stats,
                                               const std::string& scopedPrefix) {
        aggregatedStats.totalProcessingTimeUs += stats.totalProcessingTimeUs;
        aggregatedStats.realTimeUs = std::max(aggregatedStats.realTimeUs, stats.realTimeUs);

        for (const auto& [nodeId, timeUs] : stats.nodeProcessingTimesUs)
        {
            aggregatedStats.nodeProcessingTimesUs[scopedPrefix + nodeId] += timeUs;
        }

        for (const auto& [nodeId, latencySamples] : stats.nodeLatencySamples)
        {
            auto& slot = aggregatedStats.nodeLatencySamples[scopedPrefix + nodeId];
            slot = std::max(slot, latencySamples);
        }
    };

    mergeStats(mGlobalChain.Pre().GetPerformanceStats(), "pre::");

    for (const auto& instance : mVoices.Instances())
    {
        if (!instance->IsRetiring())
        {
            mergeStats(instance->executor.GetPerformanceStats(), instance->cfg.id + "::");
        }
    }

    mergeStats(mGlobalChain.Post().GetPerformanceStats(), "post::");

    if (aggregatedStats.realTimeUs > 0.0)
    {
        aggregatedStats.dspLoadPercent = (aggregatedStats.totalProcessingTimeUs / aggregatedStats.realTimeUs) * 100.0;
    }

    return aggregatedStats;
}

int MultiPresetMixer::GetTotalLatencySamples() const
{
    const PresetVoicePool::ReadScope readScope(mVoices);
    const int preChain = mGlobalChain.Pre().GetTotalLatencySamples();
    const int postChain = mGlobalChain.Post().GetTotalLatencySamples();

    int instanceMax = 0;

    for (const auto& inst : mVoices.Instances())
    {
        // A fading-out instance's latency must not leak into the reported figure: it is
        // about to disappear, and reporting it would make the host renegotiate PDC twice.
        if (!inst->IsRetiring())
        {
            instanceMax = std::max(instanceMax, inst->executor.GetTotalLatencySamples());
        }
    }

    return preChain + instanceMax + postChain;
}

void MultiPresetMixer::SetTunerEnabled(bool enabled)
{
    mTuner->SetEnabled(enabled);
}

void MultiPresetMixer::SetTunerCallback(TunerCallback callback)
{
    mTuner->SetCallback(std::move(callback));
}

void MultiPresetMixer::SetTunerReferenceFrequency(double frequency)
{
    mTuner->SetReferenceFrequency(frequency);
}
} // namespace guitarfx
