#pragma once

// What AudioIO plays: Nano Q's CLAP plugin (ClapHost), or the engine behind the Rust Rune UI
// (nano-rune/android/native/AndroidHost.cpp), whose Android app shares AudioIO.

#include <cstdint>

namespace nanoq::android
{
class AudioProcessor
{
public:
    virtual ~AudioProcessor() = default;

    /// Main thread. Called before the streams start, and undone once they have stopped, so Process
    /// never runs on an inactive processor.
    virtual bool Activate(double sampleRate, uint32_t maxFrames) = 0;
    virtual void Deactivate() = 0;
    virtual bool IsActive() const = 0;

    /// Audio thread. `in` and `out` are two channels of `frames` samples each; `in` may be null (no
    /// input), and is then silence. `frames` is at most the activation's maxFrames.
    virtual void Process(const float* const* in, float* const* out, uint32_t frames) = 0;
};
} // namespace nanoq::android
