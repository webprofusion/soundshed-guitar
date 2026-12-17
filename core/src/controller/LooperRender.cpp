// LooperRender: a layer's DI through detached graphs, twice round the loop. See LooperRender.h.

#include "controller/LooperRender.h"

#include "dsp/RealtimeParallel.h"

#include <algorithm>
#include <cmath>

namespace guitarfx::looper_render
{
namespace
{
/// How close the second pass comes to the first before the two count as the same (-100 dBFS).
constexpr float kSettledDifference = 1.0e-5f;
/// And for how long: past the longest delay time, so an echo still on its way is not missed.
constexpr double kSettledSeconds = 2.5;
} // namespace

Channels RenderLoop(Graphs& graphs, const Channels& di, float calibrationGain, std::atomic<float>* progress)
{
    if (di.empty() || di[0].empty() || !graphs.pre || !graphs.preset || !graphs.post)
    {
        return {};
    }

    // Our work never borrows the helper threads the live chain's effects share.
    const rtparallel::ScopedSharedHelpersRefused singleThreaded;
    graphs.pre->Reset();
    graphs.preset->Reset();
    graphs.post->Reset();

    const auto length = static_cast<std::int64_t>(di[0].size());
    const std::int64_t latency = std::max(0, graphs.pre->GetTotalLatencySamples()) +
                                 std::max(0, graphs.preset->GetTotalLatencySamples()) +
                                 std::max(0, graphs.post->GetTotalLatencySamples());
    const std::int64_t total = 2 * length + latency;
    const std::vector<float>& left = di[0];
    // A DI with the same thing on both sides is a mono one, whatever it is stored as.
    const bool mono = di.size() < 2 || di[1] == di[0];
    const std::vector<float>& right = mono ? di[0] : di[1];
    // As the live mixer lays them out: a mono DI keeps the effects that come before anything that
    // widens on one channel, so an amp model runs once. The post-chain is always stereo.
    graphs.pre->SetInputLayout(mono ? ChannelLayout::Mono : ChannelLayout::Stereo);
    graphs.preset->SetInputLayout(mono && !graphs.pre->OutputIsStereo() ? ChannelLayout::Mono : ChannelLayout::Stereo);
    const auto settledSamples = static_cast<std::int64_t>(kSettledSeconds * std::max(1.0, graphs.sampleRate));
    std::int64_t settled = 0;

    std::vector<float> inL(kBlockSize), inR(kBlockSize), preL(kBlockSize), preR(kBlockSize);
    std::vector<float> rigL(kBlockSize), rigR(kBlockSize), outL(kBlockSize), outR(kBlockSize);
    Channels wet(2, std::vector<float>(static_cast<std::size_t>(length)));

    for (std::int64_t done = 0; done < total; done += kBlockSize)
    {
        const int n = static_cast<int>(std::min<std::int64_t>(kBlockSize, total - done));

        for (int i = 0; i < n; ++i)
        {
            const auto pos = static_cast<std::size_t>((done + i) % length);
            inL[static_cast<std::size_t>(i)] = left[pos] * calibrationGain;
            inR[static_cast<std::size_t>(i)] = right[pos] * calibrationGain;
        }

        float* in[2] = {inL.data(), inR.data()};
        float* pre[2] = {preL.data(), preR.data()};
        float* rig[2] = {rigL.data(), rigR.data()};
        float* out[2] = {outL.data(), outR.data()};
        graphs.pre->Process(in, pre, n);
        graphs.preset->Process(pre, rig, n);

        for (int i = 0; i < n; ++i)
        {
            rigL[static_cast<std::size_t>(i)] *= graphs.slotGainLeft;
            rigR[static_cast<std::size_t>(i)] *= graphs.slotGainRight;
        }

        graphs.post->Process(rig, out, n);

        // Both passes land on the same samples, the graphs' latency taken off, so the second
        // replaces the first. Once it only repeats it, every tail that crosses the loop point has
        // gone and the rest would repeat too: the first pass's sound stands from there on.
        for (int i = 0; i < n; ++i)
        {
            const std::int64_t p = done + i - latency;

            if (p < 0)
            {
                continue;
            }

            const auto pos = static_cast<std::size_t>(p % length);
            const float l = outL[static_cast<std::size_t>(i)];
            const float r = outR[static_cast<std::size_t>(i)];

            if (p >= length)
            {
                const bool same =
                    std::abs(l - wet[0][pos]) <= kSettledDifference && std::abs(r - wet[1][pos]) <= kSettledDifference;
                settled = same ? settled + 1 : 0;
            }

            wet[0][pos] = l;
            wet[1][pos] = r;
        }

        if (progress)
        {
            progress->store(static_cast<float>(done + n) / static_cast<float>(total), std::memory_order_relaxed);
        }

        if (settled >= settledSamples)
        {
            break;
        }
    }

    if (progress)
    {
        progress->store(1.0f, std::memory_order_relaxed);
    }

    return wet;
}
} // namespace guitarfx::looper_render
