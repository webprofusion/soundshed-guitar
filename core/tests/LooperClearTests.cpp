// LooperEngine: undoing a Clear, with the chain, the clock and the latencies injected
// (LooperTestRig.h).

#include "LooperTestRig.h"

#include <algorithm>
#include <cmath>
#include <iostream>

using namespace guitarfx;
using namespace guitarfx::looper;
using namespace looper_test;

namespace
{
/// Clear is a step like any other: Undo brings the whole loop back, stopped at its top, and Redo
/// clears it again. Pressed twice, as a foot does, it takes nothing more away.
void TestClearCanBeUndone()
{
    const std::int64_t length = 9600;
    auto rigPtr = MakeTwoLayerRig(length);
    Rig& rig = *rigPtr;
    const auto silentSince = [&rig](std::size_t from) {
        return std::all_of(rig.outL.begin() + static_cast<std::ptrdiff_t>(from), rig.outL.end(),
                           [](float x) { return x == 0.0f; });
    };
    // Plays the loop for one pass from its top, and gives the output half way round.
    const auto heard = [&rig, length] {
        const std::size_t from = rig.outL.size();
        rig.Press(LooperAction::Play);
        rig.Run(length);
        return rig.outL[from + static_cast<std::size_t>(length / 2)];
    };

    for (const auto& slot : rig.Layers())
    {
        const auto snap = rig.Snap();

        for (int s = 0; s < kMaxLayers; ++s)
        {
            if (!slot.firstLayer && snap.slots[static_cast<std::size_t>(s)].serial == slot.serial)
            {
                rig.engine.Mix(s).level.store(0.5f);
            }
        }
    }

    rig.Run(length);
    Check(std::abs(OutputAt(rig, length / 2, length) - 0.2f) < 1e-6f, "two layers, the second at half level");

    std::size_t before = rig.outL.size();
    rig.Press(LooperAction::Clear);
    rig.Run(1000);
    bool smooth = true;

    for (std::size_t i = before + 1; i < before + 1000; ++i)
    {
        smooth = smooth && std::abs(rig.outL[i] - rig.outL[i - 1]) < 0.001f;
    }

    Check(smooth && rig.outL.back() == 0.0f, "clear fades out");
    Check(!rig.engine.WantsChainsAwake() && !rig.lastClickSync.following, "a cleared loop holds nothing up");
    rig.Press(LooperAction::Clear);
    rig.Run(100);
    Check(rig.Snap().cleared && rig.Snap().canUndo, "a second press leaves it to be undone");

    before = rig.outL.size();
    rig.Press(LooperAction::Undo);
    rig.Run(1000);
    auto snap = rig.Snap();
    Check(snap.state == LooperState::Stopped && !snap.playing && snap.playhead == 0 && silentSince(before),
          "undo brings the loop back stopped, not blaring");
    Check(snap.length == length && snap.visibleLayers == 2 && !snap.cleared && snap.canUndo && snap.canRedo,
          "whole, with its own history under it");
    Check(std::abs(heard() - 0.2f) < 1e-6f, "sounding as it did, its mix with it");

    rig.Press(LooperAction::Redo);
    rig.Run(1000);
    snap = rig.Snap();
    Check(snap.state == LooperState::Empty && snap.length == 0 && snap.cleared && !snap.canRedo,
          "redo clears it again");
    rig.Press(LooperAction::Undo);
    rig.Run(100);
    rig.Press(LooperAction::Undo);
    rig.Run(100);
    Check(rig.Snap().visibleLayers == 1, "undo again goes on to the layers");

    // While its fade runs, too.
    rig.Press(LooperAction::Play);
    rig.Run(1000);
    rig.Press(LooperAction::Clear);
    rig.Press(LooperAction::Undo);
    rig.Run(1000);
    Check(rig.Snap().state == LooperState::Stopped && rig.Snap().visibleLayers == 1 && rig.Snap().length == length,
          "undone in the same breath");

    // Over an overdub: the take in hand goes, the loop comes back.
    rig.Press(LooperAction::Play);
    rig.Run(1000);
    rig.Press(LooperAction::Overdub);
    rig.Run(1000);
    rig.Press(LooperAction::Clear);
    rig.Run(1000);
    Check(rig.Snap().state == LooperState::Empty && rig.Snap().cleared, "cleared while overdubbing");
    rig.Press(LooperAction::Undo);
    rig.Run(100);
    Check(rig.Snap().visibleLayers == 1 && rig.Snap().state == LooperState::Stopped,
          "the loop comes back without the take in hand");

    // A new take lets it go.
    rig.Press(LooperAction::Clear);
    rig.Run(100);
    rig.Press(LooperAction::RecPlayDub);
    rig.Run(length);
    Check(!rig.Snap().cleared && !rig.Snap().canUndo && rig.Layers().empty(), "a new take lets the old loop go");
    rig.Press(LooperAction::Undo);
    rig.Run(100);
    Check(rig.Snap().state == LooperState::Empty && rig.Snap().visibleLayers == 0, "and cancelled, there is no loop");
}

/// A cleared loop's layers still take a new buffer: a copy out of the capture buffer may land late.
void TestAClearedLayerTakesNewAudio()
{
    const std::int64_t length = 9600;
    auto rigPtr = MakeTwoLayerRig(length);
    Rig& rig = *rigPtr;
    rig.Press(LooperAction::Clear);
    rig.Run(1000);
    const auto snap = rig.Snap();
    LooperCommand swap;
    swap.type = LooperCommand::Type::ReplaceAudio;
    Audio* copy = rig.Own(length);
    std::fill(copy->wet0.begin(), copy->wet0.end(), 0.05f);
    std::fill(copy->wet1.begin(), copy->wet1.end(), 0.05f);

    for (int s = 0; s < kMaxLayers; ++s)
    {
        if (snap.slots[static_cast<std::size_t>(s)].firstLayer)
        {
            swap.slot = s;
            swap.serial = snap.slots[static_cast<std::size_t>(s)].serial;
        }
    }

    swap.audio = &copy->audio;
    rig.engine.Enqueue(swap);
    rig.Run(100);
    rig.Press(LooperAction::Undo);
    rig.Press(LooperAction::Play);
    const std::size_t from = rig.outL.size();
    rig.Run(length);
    Check(std::abs(rig.outL[from + static_cast<std::size_t>(length / 2)] - 0.25f) < 1e-6f,
          "a layer swapped while cleared plays its new audio once undone");
}
} // namespace

int main()
{
    TestClearCanBeUndone();
    TestAClearedLayerTakesNewAudio();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " check(s) failed" << std::endl;
        return 1;
    }

    std::cout << "LooperClearTests passed" << std::endl;
    return 0;
}
