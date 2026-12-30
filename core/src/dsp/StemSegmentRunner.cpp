#include "dsp/StemSegmentRunner.h"

#include <algorithm>
#include <cmath>
#include <exception>
#include <mutex>
#include <new>
#include <system_error>
#include <thread>

#ifdef _WIN32
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #ifndef WIN32_LEAN_AND_MEAN
        #define WIN32_LEAN_AND_MEAN
    #endif
    #include <windows.h>
#endif

namespace guitarfx
{
namespace
{
// Silence put before the song, so that no segment starts exactly on its first sample. The original
// picks up to half a second at random; a fixed length gives the same stems every time.
constexpr std::size_t kLeadFrames = 22009;

constexpr std::size_t kOverlap = kStemSegmentFrames - kStemSegmentStride;

// Four threads are 2.7 times as fast as one (8-core Ryzen). More were not tried: the rest of the
// processor is for the audio being played along to.
constexpr int kMaxThreads = 4;
constexpr std::uint64_t kMegabyte = 1024ULL * 1024ULL;
// What each thread adds at its peak (555 MB measured), with a little to spare.
constexpr std::uint64_t kBytesPerThread = 640 * kMegabyte;
constexpr std::uint64_t kBytesKeptFree = 1536 * kMegabyte;

struct Cancelled : std::exception
{
};

void LowerThreadPriority() noexcept
{
#ifdef _WIN32
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
#endif
}

/// Weight of a segment's sample: a triangle, so that neighbours cross-fade.
float SegmentWeight(std::size_t index) noexcept
{
    constexpr std::size_t kHalf = kStemSegmentFrames / 2;
    const std::size_t fromEdge = index < kHalf ? index + 1 : kStemSegmentFrames - index;
    return static_cast<float>(fromEdge) / static_cast<float>(kHalf);
}

class Run
{
  public:
    Run(const std::vector<float>& left, const std::vector<float>& right, const StemWorkerFactory& makeWorker,
        const std::atomic<bool>& cancelFlag, const std::function<void(float)>& onProgress, StemSet& out)
        : mLeft(left), mRight(right), mMakeWorker(makeWorker), mCancelFlag(cancelFlag), mOnProgress(onProgress),
          mOut(out), mTotal(left.size() + kLeadFrames), mProgress(StemSegmentCount(left.size()), 0.0f),
          mAdded(mProgress.size(), 0), mFaded(kOverlap)
    {
        for (std::size_t i = mProgress.size(); i > 0; --i)
        {
            mPending.push_back(i - 1);
        }
    }

    StemRunResult Execute(int threads, std::string& outError)
    {
        MeasureLevel();

        for (auto& stem : mOut)
        {
            stem.left.assign(mLeft.size(), 0.0f);
            stem.right.assign(mLeft.size(), 0.0f);
        }

        if (mDeviation <= 0.0)
        {
            return StemRunResult::Done; // silence
        }

        // A thread that runs out of memory can hand its segment back after the others have left, so
        // go on with fewer until none is left over, or until one alone cannot do it.
        for (int count = std::max(1, threads);; count = 1)
        {
            RunThreads(count);

            if (mCancelFlag.load(std::memory_order_relaxed))
            {
                return StemRunResult::Cancelled;
            }

            if (!mError.empty())
            {
                outError = mError;
                return StemRunResult::Failed;
            }

            if (mPending.empty())
            {
                break;
            }

            if (count == 1)
            {
                return StemRunResult::OutOfMemory;
            }
        }

        RestoreLevel();
        return StemRunResult::Done;
    }

  private:
    /// The network wants the song at a mean of 0 and a deviation of 1.
    void MeasureLevel()
    {
        const auto frames = static_cast<double>(mLeft.size());
        double sum = 0.0;

        for (std::size_t i = 0; i < mLeft.size(); ++i)
        {
            sum += 0.5 * (static_cast<double>(mLeft[i]) + static_cast<double>(mRight[i]));
        }

        mMean = sum / frames;
        double squares = 0.0;

        for (std::size_t i = 0; i < mLeft.size(); ++i)
        {
            const double mid = 0.5 * (static_cast<double>(mLeft[i]) + static_cast<double>(mRight[i])) - mMean;
            squares += mid * mid;
        }

        mDeviation = std::sqrt(squares / std::max(1.0, frames - 1.0));

        if (mDeviation < 1.0e-8)
        {
            mDeviation = 0.0;
        }
    }

    void RunThreads(int count)
    {
        std::vector<std::thread> threads;

        for (int i = 0; i < count; ++i)
        {
            try
            {
                threads.emplace_back([this]() { Work(); });
            }
            catch (const std::system_error&)
            {
                break; // go on with those that started
            }
        }

        if (threads.empty())
        {
            Work();
        }

        for (auto& thread : threads)
        {
            thread.join();
        }
    }

    bool TakeSegment(std::size_t& segment)
    {
        const std::lock_guard<std::mutex> lock(mMutex);

        if (mPending.empty() || !mError.empty() || mCancelFlag.load(std::memory_order_relaxed))
        {
            return false;
        }

        segment = mPending.back();
        mPending.pop_back();
        return true;
    }

    void Work()
    {
        LowerThreadPriority();
        std::size_t segment = 0;
        bool holdsSegment = false;

        try
        {
            std::unique_ptr<StemSegmentWorker> worker;
            StemSet result;
            std::vector<float> left;
            std::vector<float> right;

            while (TakeSegment(segment))
            {
                holdsSegment = true;

                if (!worker)
                {
                    worker = mMakeWorker();
                    left.resize(kStemSegmentFrames);
                    right.resize(kStemSegmentFrames);

                    for (auto& stem : result)
                    {
                        stem.left.resize(kStemSegmentFrames);
                        stem.right.resize(kStemSegmentFrames);
                    }
                }

                CutSegment(segment, left, right);
                worker->Process(left, right, [this, segment](float done) { Report(segment, done); }, result);
                Report(segment, 1.0f);
                AddSegment(segment, result);
                holdsSegment = false;
            }
        }
        catch (const Cancelled&)
        {
        }
        catch (const std::bad_alloc&)
        {
            if (holdsSegment)
            {
                const std::lock_guard<std::mutex> lock(mMutex);
                mPending.push_back(segment); // has room: it was popped from here
            }
        }
        catch (const std::exception& e)
        {
            const std::lock_guard<std::mutex> lock(mMutex);
            mError = e.what()[0] != '\0' ? e.what() : "unknown error";
        }
    }

    [[nodiscard]] std::size_t SegmentStart(std::size_t segment) const noexcept
    {
        return segment * kStemSegmentStride;
    }

    [[nodiscard]] std::size_t SegmentLength(std::size_t segment) const noexcept
    {
        return std::min(kStemSegmentFrames, mTotal - SegmentStart(segment));
    }

    /// Copies a segment of the song at the network's level. The last one, shorter, is centred in silence.
    void CutSegment(std::size_t segment, std::vector<float>& left, std::vector<float>& right) const
    {
        const std::size_t start = SegmentStart(segment);
        const std::size_t length = SegmentLength(segment);
        const std::size_t padding = (kStemSegmentFrames - length) / 2;
        const auto mean = static_cast<float>(mMean);
        const auto deviation = static_cast<float>(mDeviation);
        std::fill(left.begin(), left.end(), 0.0f);
        std::fill(right.begin(), right.end(), 0.0f);

        for (std::size_t i = start < kLeadFrames ? kLeadFrames - start : 0; i < length; ++i)
        {
            left[padding + i] = (mLeft[start + i - kLeadFrames] - mean) / deviation;
            right[padding + i] = (mRight[start + i - kLeadFrames] - mean) / deviation;
        }
    }

    /// Puts a segment's stems in place. Where two segments overlap, the first to come is kept as it is
    /// and the second cross-fades them, always in the song's order: rounding would otherwise make the
    /// stems depend on which thread was faster.
    void AddSegment(std::size_t segment, const StemSet& result)
    {
        const std::size_t length = SegmentLength(segment);
        const bool hasPrevious = segment > 0;
        const bool hasNext = segment + 1 < mAdded.size();
        const std::size_t headEnd = hasPrevious ? std::min(kOverlap, length) : 0;
        const std::size_t tailStart = hasNext ? kStemSegmentStride : length;
        const std::lock_guard<std::mutex> lock(mMutex);

        for (std::size_t s = 0; s < result.size(); ++s)
        {
            for (const auto channel : {&StemBuffer::left, &StemBuffer::right})
            {
                const float* const from = (result[s].*channel).data() + (kStemSegmentFrames - length) / 2;
                std::vector<float>& to = mOut[s].*channel;
                Place(from, segment, 0, headEnd, hasPrevious && mAdded[segment - 1] != 0, true, to);
                Place(from, segment, headEnd, tailStart, false, false, to);
                Place(from, segment, tailStart, length, hasNext && mAdded[segment + 1] != 0, false, to);
            }
        }

        mAdded[segment] = 1;
    }

    /// Puts samples [begin, end) of a segment into the song, cross-fading with what is there if `fade`.
    /// `isLater` says that the segment is the later one of the two.
    void Place(const float* from, std::size_t segment, std::size_t begin, std::size_t end, bool fade, bool isLater,
               std::vector<float>& to)
    {
        const std::size_t start = SegmentStart(segment);
        begin = std::max(begin, start < kLeadFrames ? kLeadFrames - start : 0);

        if (begin >= end)
        {
            return;
        }

        const std::size_t count = end - begin;
        float* const target = to.data() + (start + begin - kLeadFrames);
        const float* source = from + begin;

        if (fade)
        {
            const float* const earlier = isLater ? target : source;
            const float* const later = isLater ? source : target;
            const std::size_t inLater = isLater ? begin : begin - kStemSegmentStride;

            for (std::size_t i = 0; i < count; ++i)
            {
                const float laterWeight = SegmentWeight(inLater + i);
                const float earlierWeight = SegmentWeight(inLater + i + kStemSegmentStride);
                mFaded[i] = (earlierWeight * earlier[i] + laterWeight * later[i]) / (earlierWeight + laterWeight);
            }

            source = mFaded.data();
        }

        std::copy_n(source, count, target);
    }

    /// Puts the song's own level back.
    void RestoreLevel()
    {
        const auto mean = static_cast<float>(mMean);
        const auto deviation = static_cast<float>(mDeviation);

        for (auto& stem : mOut)
        {
            for (std::size_t i = 0; i < mLeft.size(); ++i)
            {
                stem.left[i] = stem.left[i] * deviation + mean;
                stem.right[i] = stem.right[i] * deviation + mean;
            }
        }
    }

    void Report(std::size_t segment, float done)
    {
        if (mCancelFlag.load(std::memory_order_relaxed))
        {
            throw Cancelled{};
        }

        const std::lock_guard<std::mutex> lock(mMutex);
        mProgress[segment] = std::max(mProgress[segment], std::clamp(done, 0.0f, 1.0f));

        if (mOnProgress)
        {
            float sum = 0.0f;

            for (const float value : mProgress)
            {
                sum += value;
            }

            mOnProgress(sum / static_cast<float>(mProgress.size()));
        }
    }

    const std::vector<float>& mLeft;
    const std::vector<float>& mRight;
    const StemWorkerFactory& mMakeWorker;
    const std::atomic<bool>& mCancelFlag;
    const std::function<void(float)>& mOnProgress;
    StemSet& mOut;
    const std::size_t mTotal;
    double mMean = 0.0;
    double mDeviation = 0.0;

    std::mutex mMutex; // guards all below, and mOut while the threads run
    std::vector<std::size_t> mPending;
    std::vector<float> mProgress;
    std::vector<char> mAdded;  // which segments are in mOut
    std::vector<float> mFaded; // scratch for one cross-fade
    std::string mError;
};
} // namespace

std::size_t StemSegmentCount(std::size_t frames) noexcept
{
    return frames == 0 ? 0 : (frames + kLeadFrames + kStemSegmentStride - 1) / kStemSegmentStride;
}

int ChooseStemThreadCount(std::uint64_t availableBytes, unsigned logicalProcessors, std::size_t segmentCount) noexcept
{
    // A 32-bit process has no room for a second one, whatever the machine has.
    if (sizeof(void*) < 8 || availableBytes <= kBytesKeptFree)
    {
        return 1;
    }

    const std::uint64_t byMemory = (availableBytes - kBytesKeptFree) / kBytesPerThread;
    const std::uint64_t byProcessor = logicalProcessors / 2;
    const std::uint64_t count = std::min(
        {byMemory, byProcessor, static_cast<std::uint64_t>(segmentCount), static_cast<std::uint64_t>(kMaxThreads)});
    return std::max(1, static_cast<int>(count));
}

StemRunResult RunStemSegments(const std::vector<float>& left, const std::vector<float>& right, int threads,
                              const StemWorkerFactory& makeWorker, const std::atomic<bool>& cancelFlag,
                              const std::function<void(float)>& onProgress, StemSet& out, std::string& outError)
{
    if (left.empty() || left.size() != right.size())
    {
        outError = "no audio";
        return StemRunResult::Failed;
    }

    try
    {
        return Run(left, right, makeWorker, cancelFlag, onProgress, out).Execute(threads, outError);
    }
    catch (const std::bad_alloc&)
    {
        return StemRunResult::OutOfMemory;
    }
}
} // namespace guitarfx
