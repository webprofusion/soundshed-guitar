#pragma once

// StemSegmentRunner — splits a song into overlapping segments, separates them on several threads
// and cross-fades the results back together. It knows nothing about the network, which it reaches
// through StemSegmentWorker, so it can be tested without the model.
//
// The segments do not depend on each other, so the result is the same for any number of threads.

#include "dsp/StemSeparator.h"

#include <array>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <memory>
#include <string>
#include <vector>

namespace guitarfx
{
/// Length of the segments the network takes, and the distance between their starts (a 25% overlap).
inline constexpr std::size_t kStemSegmentFrames = 343980;
inline constexpr std::size_t kStemSegmentStride = 257985;

using StemSet = std::array<StemBuffer, kStemCount>;

/// One thread's copy of whatever the network works in. Used by that thread only.
class StemSegmentWorker
{
  public:
    virtual ~StemSegmentWorker() = default;

    /// Separates one segment of kStemSegmentFrames into `out`, whose buffers have that length.
    /// Calls `onProgress` (0..1) as often as it can: that is where a cancel is noticed, by an
    /// exception which must be let through.
    virtual void Process(const std::vector<float>& left, const std::vector<float>& right,
                         const std::function<void(float)>& onProgress, StemSet& out) = 0;
};

/// Makes a worker, on the thread that will use it. May throw std::bad_alloc.
using StemWorkerFactory = std::function<std::unique_ptr<StemSegmentWorker>()>;

enum class StemRunResult
{
    Done,
    Cancelled,
    OutOfMemory,
    Failed
};

/// Number of segments a song of `frames` is cut into.
[[nodiscard]] std::size_t StemSegmentCount(std::size_t frames) noexcept;

/// How many threads to separate with: no more than four, than there are segments, than half
/// the logical processors, or than `availableBytes` has room for, and at least one. Unknown memory (0) means one.
[[nodiscard]] int ChooseStemThreadCount(std::uint64_t availableBytes, unsigned logicalProcessors,
                                        std::size_t segmentCount) noexcept;

/// Separates `left`/`right` (44.1 kHz, equal lengths) into `out`, on `threads` low-priority threads.
/// Blocks until done. `onProgress` (0..1, never falling) is called from those threads, one at a time.
/// A thread that runs out of memory leaves its segment to the others; only the last one gives up.
/// `outError` is set when the result is Failed.
StemRunResult RunStemSegments(const std::vector<float>& left, const std::vector<float>& right, int threads,
                              const StemWorkerFactory& makeWorker, const std::atomic<bool>& cancelFlag,
                              const std::function<void(float)>& onProgress, StemSet& out, std::string& outError);
} // namespace guitarfx
