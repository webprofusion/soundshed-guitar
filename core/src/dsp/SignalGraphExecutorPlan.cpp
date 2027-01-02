/**
 * @file SignalGraphExecutorPlan.cpp
 * @brief Building the resolved execution plan, and running one planned node.
 *
 * Part of SignalGraphExecutor -- see SignalGraphExecutor.h for the class and
 * SignalGraphExecutorInternal.h for the helpers this shares with the main TU.
 * Split out because the per-block hot path and the plan that feeds it are the two
 * halves of the file that get read together, and the file was well past the
 * repository's size budget.
 */

#include "dsp/SignalGraphExecutor.h"
#include "dsp/SignalGraphExecutorInternal.h"
#include "dsp/EffectProcessor.h"
#include "dsp/EffectRegistry.h"
#include "dsp/effects/CompositeEffectProcessor.h"
#include "dsp/effects/MixerEffect.h"
#include "dsp/effects/SplitterEffect.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <limits>
#include <map>
#include <tuple>
#include <vector>

namespace guitarfx
{
using namespace guitarfx::executor_detail;

float SignalGraphExecutor::DbToLinear::Get(double db)
{
    if (db != mDb)
    {
        mDb = db;
        mLinear = static_cast<float>(std::pow(10.0, db / 20.0));
    }

    return mLinear;
}

void SignalGraphExecutor::BuildExecutionPlan()
{
    mPlan.clear();
    mExecutionLevelPlan.clear();
    mInputPlanNode = nullptr;
    mOutputPlanNodes.clear();
    mSplitterPlanNodes.clear();
    mTempoAwareStates.clear();

    const auto boundaryGainDb = [this](const char* nodeId) -> const double* {
        const GraphNode* node = mGraph.FindNode(nodeId);

        if (!node)
        {
            return nullptr;
        }

        const auto it = node->params.find(kBoundaryGainParam);
        return it != node->params.end() ? &it->second : nullptr;
    };

    mInputNodeGainDb = boundaryGainDb("__input__");
    mOutputNodeGainDb = boundaryGainDb("__output__");

    // mPlan must not reallocate once the level lists and the input/output pointers refer
    // into it, so it is sized up front.
    mPlan.reserve(mNodeStates.size());

    // Index of each node's entry in mPlan, so edges can be resolved without a second
    // pass of string lookups.
    std::map<std::string, int> planIndexById;

    auto& registry = EffectRegistry::Instance();

    for (auto& [id, state] : mNodeStates)
    {
        state.canonicalType = registry.Resolve(state.type);

        const auto planIndex = static_cast<int>(mPlan.size());
        planIndexById[id] = planIndex;

        PlannedNode planned;
        planned.state = &state;
        planned.isInput = (state.type == kNodeTypeInput);
        planned.isOutput = (state.type == kNodeTypeOutput) || (id == "__output__");
        planned.isSplitter = (state.type == kNodeTypeSplitter);
        planned.isMixer = (state.type == kNodeTypeMixer);

        if (planned.isMixer && state.processor)
        {
            planned.mixer = dynamic_cast<MixerEffect*>(state.processor.get());
        }

        if (planned.isSplitter && state.processor)
        {
            planned.splitter = dynamic_cast<SplitterEffect*>(state.processor.get());
        }

        if (state.processor)
        {
            planned.noteOutput = state.processor->GetNoteOutput();
            planned.acceptsNotes = state.processor->AcceptsNoteInput();

            if (const auto* composite = dynamic_cast<const CompositeEffectProcessor*>(state.processor.get()))
            {
                planned.holdsTail = composite->GetInnerExecutor().HoldsTail();
                planned.innerExecutor = &composite->GetInnerExecutor();
            }
            else
            {
                const auto info = EffectRegistry::Instance().GetTypeInfo(state.canonicalType);
                planned.holdsTail = info && info->category == "reverb";
            }
        }

        // Resolved here rather than in SetTempo(), which the host callback drives once
        // per block: GetTypeInfo() returns EffectTypeInfo by value, and that is a deep
        // copy of every parameter and preset definition the type declares.
        if (state.processor)
        {
            const auto typeInfo = registry.GetTypeInfo(state.canonicalType);

            if (typeInfo && typeInfo->requiresTempo)
            {
                mTempoAwareStates.push_back(&state);
            }
        }

        mPlan.push_back(std::move(planned));
    }

    // Each splitter edge's branch number: its place among the splitter's edges in the order the
    // chain draws them (uiclient ChainLayout, the web UI's sortEdgesByPort).
    std::map<std::size_t, int> branchOfEdge;

    for (auto& planned : mPlan)
    {
        if (!planned.splitter)
        {
            continue;
        }

        std::vector<std::size_t> branches;

        for (std::size_t edgeIndex = 0; edgeIndex < mGraph.edges.size(); ++edgeIndex)
        {
            if (mGraph.edges[edgeIndex].from == planned.state->id)
            {
                branches.push_back(edgeIndex);
            }
        }

        std::sort(branches.begin(), branches.end(), [this](std::size_t a, std::size_t b) {
            const GraphEdge& first = mGraph.edges[a];
            const GraphEdge& second = mGraph.edges[b];
            return std::tie(first.fromPort, first.toPort, first.to) <
                   std::tie(second.fromPort, second.toPort, second.to);
        });

        for (std::size_t rank = 0; rank < branches.size(); ++rank)
        {
            branchOfEdge[branches[rank]] = static_cast<int>(rank);
        }

        planned.splitBranches = std::min(static_cast<int>(branches.size()), splitter::kMaxBranches);
        mSplitterPlanNodes.push_back(&planned);
    }

    // Resolve incoming edges to source states. Same ordering as the old
    // mIncomingEdgesByNode walk, so accumulation order across edges is unchanged.
    for (auto& [id, edgeIndices] : mIncomingEdgesByNode)
    {
        const auto planIt = planIndexById.find(id);

        if (planIt == planIndexById.end())
        {
            continue;
        }

        auto& planned = mPlan[static_cast<std::size_t>(planIt->second)];
        planned.incoming.reserve(edgeIndices.size());

        for (const std::size_t edgeIndex : edgeIndices)
        {
            if (edgeIndex >= mGraph.edges.size())
            {
                continue;
            }

            const auto& edge = mGraph.edges[edgeIndex];
            PlannedEdge plannedEdge;
            plannedEdge.source = FindNodeState(edge.from);
            plannedEdge.gain = static_cast<float>(edge.gain);
            plannedEdge.toPort = edge.toPort;

            // A branch past the last the splitter routes reads its input, as from a plain split.
            if (const auto branchIt = branchOfEdge.find(edgeIndex);
                branchIt != branchOfEdge.end() && branchIt->second < splitter::kMaxBranches)
            {
                plannedEdge.splitter = &mPlan[static_cast<std::size_t>(planIndexById[edge.from])];
                plannedEdge.branch = branchIt->second;
            }

            planned.incoming.push_back(plannedEdge);
        }

        planned.accumulateInputs = planned.isMixer || planned.incoming.size() > 1;
    }

    ResolveNoteRouting();

    // The input node Process() copies into is the first by id order that is input-typed
    // or literally named "__input__" — matching what the old scan settled on.
    for (auto& [id, state] : mNodeStates)
    {
        if (state.type == kNodeTypeInput || id == "__input__")
        {
            mInputPlanNode = &mPlan[static_cast<std::size_t>(planIndexById[id])];
            break;
        }
    }

    for (auto& [id, state] : mNodeStates)
    {
        if (state.type == kNodeTypeOutput || id == "__output__")
        {
            mOutputPlanNodes.push_back(&mPlan[static_cast<std::size_t>(planIndexById[id])]);
        }
    }

    mExecutionLevelPlan.reserve(mExecutionLevels.size());

    for (const auto& level : mExecutionLevels)
    {
        std::vector<int> levelPlan;
        levelPlan.reserve(level.size());

        for (const auto& nodeId : level)
        {
            if (const auto it = planIndexById.find(nodeId); it != planIndexById.end())
            {
                levelPlan.push_back(it->second);
            }
        }

        mExecutionLevelPlan.push_back(std::move(levelPlan));
    }

    mAutomationNodes.clear();
    mAutomationNodes.reserve(mExecutionOrder.size());

    for (const auto& nodeId : mExecutionOrder)
    {
        if (auto* state = FindNodeState(nodeId))
        {
            mAutomationNodes.push_back({state, mGraph.FindNode(nodeId)});
        }
    }

    ResolveChannelLayout(true);

    // A node added to a running graph gets a freshly constructed processor that has never
    // seen a tempo, and SetTempo() only pushes on a change — so seed the new set here.
    // Zero means nothing has pushed a tempo yet, and there is nothing to seed with.
    if (mAppliedTempoBpm > 0.0)
    {
        ApplyTempoToProcessors();
    }

    // Likewise a rebuilt node starts out untapped, which would silently end an EQ display or a
    // loudness readout.
    ApplySpectrumWatch();
    ApplyLoudnessWatch();
}

void SignalGraphExecutor::SetInputLayout(ChannelLayout layout)
{
    if (layout == mInputLayout)
    {
        return;
    }

    mInputLayout = layout;

    // Before SetGraph() there is no plan yet, and SetGraph() resolves with this layout.
    if (!mPlan.empty())
    {
        ResolveChannelLayout(false);
    }
}

void SignalGraphExecutor::ResolveChannelLayout(bool notifyAll)
{
    const bool stereoInput = (mInputLayout == ChannelLayout::Stereo);

    // A splitter in Stereo mode gives its first two branches one channel each.
    for (PlannedNode* splitter : mSplitterPlanNodes)
    {
        splitter->layoutSplitsChannels = splitter->splitter->SplitsChannels();
    }

    const auto edgeIsStereo = [](const PlannedEdge& edge) {
        const bool oneChannel = edge.splitter && edge.branch < 2 && edge.splitter->layoutSplitsChannels;
        return edge.source && edge.source->outputStereo && !oneChannel;
    };

    // Execution order, so every source is resolved before the nodes it feeds.
    for (const auto& level : mExecutionLevelPlan)
    {
        for (const int planIndex : level)
        {
            PlannedNode& planned = mPlan[static_cast<std::size_t>(planIndex)];
            NodeState& state = *planned.state;
            EffectProcessor* processor = state.processor.get();

            bool inputStereo = false;

            if (&planned == mInputPlanNode)
            {
                inputStereo = stereoInput;
            }
            else
            {
                for (const PlannedEdge& edge : planned.incoming)
                {
                    inputStereo = inputStereo || edgeIsStereo(edge);
                }
            }

            // Input, output and splitter nodes run a passthrough, which cannot widen; a null
            // processor passes its input on as well. A node set to a mono channel mode folds a
            // stereo input to one channel and puts out mono whatever it is.
            const bool isBoundary = planned.isInput || planned.isOutput || planned.isSplitter;
            // Dual mono lets nothing cross between the sides, so a mono fold, which would, is off.
            const bool monoMode = !mDualMono && !isBoundary && state.monoFold != NodeState::MonoFold::None;
            const bool canWiden = processor && processor->CanWiden();
            // A bypassed effect passes its input on as it arrived, so it widens nothing, unless it
            // is still holding its stereo (kBypassedWidenerHoldSeconds). A mixer pans its inputs as
            // it gathers them, bypassed or not.
            const bool widens = canWiden && (processor->IsEnabled() || state.widenHoldSamples > 0 || planned.isMixer);
            const bool outputStereo = !monoMode && (inputStereo || widens);
            const bool processesMono = !inputStereo || monoMode;
            const bool inputChanged = (inputStereo != state.inputStereo);
            const bool ranMono = planned.runMono;

            state.inputStereo = inputStereo;
            state.outputStereo = outputStereo;
            // A mixer pans its inputs as it gathers them, so its gathered input is folded too.
            planned.foldInput = monoMode && (inputStereo || planned.isMixer);
            planned.foldOutput = monoMode && canWiden;
            planned.runMono = processesMono && !canWiden && processor && !isBoundary && !planned.isMixer &&
                              processor->SupportsMonoProcessing();
            planned.twin = mDualMono ? state.twin.get() : nullptr;

            // A node that ran mono kept no right side, so one that turns stereo while running fades
            // that side in rather than starting it from stale state.
            if (ranMono && !planned.runMono && outputStereo && !planned.twin)
            {
                state.stereoFadeIn.Start(mSampleRate);
            }
            else if (planned.runMono || !outputStereo)
            {
                state.stereoFadeIn.Stop();
            }

            if (processor && (notifyAll || inputChanged))
            {
                processor->SetInputLayout(processesMono ? ChannelLayout::Mono : ChannelLayout::Stereo);
            }
        }
    }

    // Process() takes the first output node that ran; they all see the same graph, so the first
    // one stands for what reaches the output.
    mOutputStereo = !mOutputPlanNodes.empty() && mOutputPlanNodes.front()->state->inputStereo;
}

bool SignalGraphExecutor::AnyNodeCanWiden() const
{
    for (const auto& [id, state] : mNodeStates)
    {
        if (state.processor && state.processor->CanWiden())
        {
            return true;
        }
    }

    return false;
}

void SignalGraphExecutor::ResolveNoteRouting()
{
    std::map<const NodeState*, std::size_t> planIndexByState;

    for (std::size_t index = 0; index < mPlan.size(); ++index)
    {
        planIndexByState[mPlan[index].state] = index;
    }

    for (auto& player : mPlan)
    {
        if (!player.acceptsNotes)
        {
            continue;
        }

        // Everything upstream, walking the incoming edges back to the input.
        std::vector<bool> seen(mPlan.size(), false);
        std::vector<std::size_t> pending;
        std::vector<std::size_t> sources;

        const auto visitIncoming = [&](const PlannedNode& node) {
            for (const PlannedEdge& edge : node.incoming)
            {
                const auto it = planIndexByState.find(edge.source);

                if (it != planIndexByState.end() && !seen[it->second])
                {
                    seen[it->second] = true;
                    pending.push_back(it->second);
                }
            }
        };

        visitIncoming(player);

        while (!pending.empty())
        {
            const std::size_t index = pending.back();
            pending.pop_back();

            if (mPlan[index].noteOutput)
            {
                sources.push_back(index);
            }

            visitIncoming(mPlan[index]);
        }

        std::sort(sources.begin(), sources.end());

        for (const std::size_t index : sources)
        {
            player.noteSources.push_back(&mPlan[index]);
        }

        player.liveNotes.reserve(player.noteSources.size());
    }
}

void SignalGraphExecutor::HandNotesTo(PlannedNode& planned)
{
    planned.liveNotes.clear();

    for (const PlannedNode* source : planned.noteSources)
    {
        if (source->state->notesThisBlock)
        {
            planned.liveNotes.push_back(source->noteOutput);
        }
    }

    planned.state->processor->SetNoteInput(planned.liveNotes);

    if (planned.twin)
    {
        planned.twin->SetNoteInput(planned.liveNotes);
    }
}

void SignalGraphExecutor::ProcessPlannedNode(PlannedNode& planned, int numSamples, bool diagnosticsEnabled,
                                             bool collectLevels)
{
    NodeState* state = planned.state;

    if (planned.isInput)
    {
        return;
    }

    // Gather the node's input from its sources: a plain copy for one edge, a sum for several,
    // and for a mixer each input's own level, pan and delay.
    const bool isMixer = planned.isMixer;
    const bool shouldAccumulate = planned.accumulateInputs;

    MixerEffect* mixerEffect = planned.mixer;

    for (const PlannedEdge& edge : planned.incoming)
    {
        NodeState* sourceState = edge.source;

        if (!sourceState || !sourceState->hasInput)
        {
            continue;
        }

        const float edgeGain = edge.gain;
        const int inputPort = edge.toPort;
        state->hasInput = true;

        // A splitter that routed this block wrote each branch a signal of its own.
        const float* sourceLeft = sourceState->bufferLeft.data();
        const float* sourceRight = sourceState->bufferRight.data();

        if (edge.splitter && edge.splitter->splitter->RoutedThisBlock())
        {
            sourceLeft = edge.splitter->splitter->PortLeft(edge.branch);
            sourceRight = edge.splitter->splitter->PortRight(edge.branch);
        }

        if (isMixer && mixerEffect)
        {
            // ProcessInput applies the input's delay along with its level and pan. A muted input
            // goes through it too: its mute is a glide to silence, and its delay line has to
            // keep up, or unmuting would replay what it held from before the mute.
            mixerEffect->ProcessInput(inputPort, sourceLeft, sourceRight, state->bufferLeft.data(),
                                      state->bufferRight.data(), numSamples, edgeGain);
        }
        else if (shouldAccumulate)
        {
            for (int i = 0; i < numSamples; ++i)
            {
                state->bufferLeft[static_cast<size_t>(i)] += sourceLeft[i] * edgeGain;
                state->bufferRight[static_cast<size_t>(i)] += sourceRight[i] * edgeGain;
            }
        }
        else
        {
            for (int i = 0; i < numSamples; ++i)
            {
                state->bufferLeft[static_cast<size_t>(i)] = sourceLeft[i] * edgeGain;
                state->bufferRight[static_cast<size_t>(i)] = sourceRight[i] * edgeGain;
            }
        }
    }

    if (!state->hasInput)
    {
        return;
    }

    // An EQ display shows what arrives at the node, so the tap takes the input before the
    // node processes it -- enabled or not, since a bypassed EQ still has a source to show.
    if (auto* tap = state->spectrumTap.load(std::memory_order_acquire))
    {
        tap->Push(state->bufferLeft.data(), state->inputStereo ? state->bufferRight.data() : nullptr, numSamples);
    }

    // A mono channel mode folds a stereo input before the node runs, bypassed or not: what it
    // puts out is mono either way.
    if (planned.foldInput)
    {
        float* left = state->bufferLeft.data();
        float* right = state->bufferRight.data();

        switch (state->monoFold)
        {
        case NodeState::MonoFold::Left:
            std::copy_n(left, numSamples, right);
            break;
        case NodeState::MonoFold::Right:
            std::copy_n(right, numSamples, left);
            break;
        default:

            for (int i = 0; i < numSamples; ++i)
            {
                const float folded = 0.5f * (left[i] + right[i]);
                left[i] = folded;
                right[i] = folded;
            }

            break;
        }
    }

    // Time the node only when diagnostics are on, and publish into the node's own atomic
    // rather than a string-keyed map. The maps used to be filled here, on the audio thread,
    // from a stats object rebuilt every block -- so every record was a std::map insert:
    // a heap allocation plus a string copy, per node, per graph, per block. They are now
    // assembled in GetPerformanceStats() on the message thread, which is where node latency
    // has always been collected. The relaxed store needs no lock, so a node in a parallel
    // level no longer contends with its siblings either.
    const auto processTimed = [&](auto&& invoke) {
        if (!diagnosticsEnabled)
        {
            invoke();
            return;
        }

        const auto nodeStart = std::chrono::high_resolution_clock::now();
        invoke();
        const auto nodeEnd = std::chrono::high_resolution_clock::now();
        const std::chrono::duration<double, std::micro> nodeDuration(nodeEnd - nodeStart);
        state->processingTimeUs.store(nodeDuration.count(), std::memory_order_relaxed);
        state->timedThisBlock = true;
    };

    // Note routing, for a node about to run. A source that did not run last block starts afresh,
    // since what it was tracking then is long gone; a player hears the sources that ran this block.
    const auto routeNotes = [&]() {
        if (planned.noteOutput)
        {
            if (!state->notesLastBlock)
            {
                state->processor->Reset();

                if (planned.twin)
                {
                    planned.twin->Reset();
                }
            }

            state->notesThisBlock = true;
        }

        if (planned.acceptsNotes)
        {
            HandNotesTo(planned);
        }
    };

    // What was ringing in a reverb when it was bypassed is long gone when it comes back.
    const auto clearHeldTail = [&]() {
        for (auto* instance : {state->processor.get(), planned.twin})
        {
            if (auto* composite = dynamic_cast<CompositeEffectProcessor*>(instance))
            {
                composite->MarkTailsHeld();
            }
            else if (instance)
            {
                instance->Reset();
            }
        }

        state->tailHeld = false;
    };

    // The node runs from its buffers into its scratch pair, which then becomes its buffers: no
    // effect is asked to process in place, and nothing is copied back.
    EffectProcessor* processor = state->processor.get();

    const auto runStereo = [&]() {
        float* inPtrs[2] = {state->bufferLeft.data(), state->bufferRight.data()};
        float* outPtrs[2] = {state->scratchLeft.data(), state->scratchRight.data()};
        processTimed([&]() { processor->Process(inPtrs, outPtrs, numSamples); });
        state->bufferLeft.swap(state->scratchLeft);
        state->bufferRight.swap(state->scratchRight);
    };

    const auto copyLeftToRight = [&]() {
        std::copy_n(state->bufferLeft.data(), numSamples, state->bufferRight.data());
    };

    if (processor)
    {
        const bool enabled = processor->IsEnabled();

        if (planned.isOutput)
        {
            if (!enabled)
            {
                std::fill_n(state->bufferLeft.data(), numSamples, 0.0f);
                std::fill_n(state->bufferRight.data(), numSamples, 0.0f);
            }
        }
        else if (planned.isSplitter)
        {
            // Fans out what it was given. In Copy mode, or bypassed, every branch reads that;
            // otherwise each branch gets a buffer of its own, which Route writes and the
            // branches' gathers read (PlannedEdge::splitter).
            if (planned.splitter)
            {
                processTimed([&]() {
                    planned.splitter->Route(state->bufferLeft.data(), state->bufferRight.data(), planned.splitBranches,
                                            numSamples);
                });
            }
        }
        else if (planned.isMixer)
        {
            // The inputs' level, pan and delay were applied as they were gathered, bypassed or
            // not; the master level is all Process() adds.
            if (enabled)
            {
                runStereo();
            }
        }
        else if (enabled)
        {
            // Mono or stereo was settled when the layout was resolved; nothing about this block
            // changes it.
            routeNotes();

            if (state->tailHeld)
            {
                clearHeldTail();
            }

            if (planned.twin)
            {
                // Dual mono: each side through its own instance, each on its own input. The
                // primary keeps the left of what it makes, the second instance the right.
                float* left = state->bufferLeft.data();
                float* right = state->bufferRight.data();
                float* leftIn[2] = {left, left};
                float* leftOut[2] = {state->scratchLeft.data(), state->scratchRight.data()};
                float* rightIn[2] = {right, right};
                float* rightOut[2] = {state->twinScratchLeft.data(), state->twinScratchRight.data()};
                processTimed([&]() {
                    processor->Process(leftIn, leftOut, numSamples);
                    planned.twin->Process(rightIn, rightOut, numSamples);
                });
                state->bufferLeft.swap(state->scratchLeft);
                state->bufferRight.swap(state->twinScratchRight);
            }
            else if (planned.runMono)
            {
                processTimed(
                    [&]() { processor->ProcessMono(state->bufferLeft.data(), state->scratchLeft.data(), numSamples); });
                state->bufferLeft.swap(state->scratchLeft);
                copyLeftToRight();
            }
            else
            {
                runStereo();

                if (planned.foldOutput)
                {
                    // A widening type set to mono: sum its two sides, as a mono speaker would.
                    for (int i = 0; i < numSamples; ++i)
                    {
                        const float folded = 0.5f * (state->bufferLeft[static_cast<size_t>(i)] +
                                                     state->bufferRight[static_cast<size_t>(i)]);
                        state->bufferLeft[static_cast<size_t>(i)] = folded;
                        state->bufferRight[static_cast<size_t>(i)] = folded;
                    }
                }
                else if (!state->outputStereo)
                {
                    // A mono connection holds the same samples on both sides, exactly. An effect
                    // that cannot widen keeps them within rounding, and a pitch shifter's two
                    // channels can round differently, so the left is copied over the right rather
                    // than trusted to match.
                    copyLeftToRight();
                }
                else if (state->stereoFadeIn.IsActive())
                {
                    state->stereoFadeIn.Apply(state->bufferLeft.data(), state->bufferRight.data(), numSamples);
                }
            }
        }

        else
        {
            // A bypassed effect passes its gathered input on as it arrived.
            state->tailHeld = planned.holdsTail;
        }
    }

    state->channelCount.store(state->outputStereo ? 2 : 1, std::memory_order_relaxed);

    // The DSP status readout's loudness is of what the node puts out, as its level meters are.
    // After the node's timing, so a node being watched never reports the copy as its own time.
    if (auto* tap = state->loudnessTap.load(std::memory_order_acquire))
    {
        tap->Push(state->bufferLeft.data(), state->outputStereo ? state->bufferRight.data() : nullptr, numSamples);
    }

    // A multi-band compressor's panel draws what comes out over what went in.
    if (auto* tap = state->outputSpectrumTap.load(std::memory_order_acquire))
    {
        tap->Push(state->bufferLeft.data(), state->outputStereo ? state->bufferRight.data() : nullptr, numSamples);
    }

    if (collectLevels)
    {
        const auto levelStats = ComputeLevelStats(state->bufferLeft.data(), state->bufferRight.data(), numSamples);
        state->peak.store(levelStats.peak, std::memory_order_relaxed);
        state->rms.store(levelStats.rms, std::memory_order_relaxed);
        state->clipCount.store(levelStats.clipCount, std::memory_order_relaxed);
    }
}
} // namespace guitarfx
