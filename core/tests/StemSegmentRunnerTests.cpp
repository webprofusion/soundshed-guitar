// Tests for the part of stem separation that does not need the model: cutting a song into segments,
// sharing them between threads and putting the results back together.

#include "dsp/StemSegmentRunner.h"
#include "util/SystemMemory.h"

#include <algorithm>
#include <atomic>
#include <cmath>
#include <iostream>
#include <new>
#include <stdexcept>
#include <string>
#include <vector>

using namespace guitarfx;

namespace
{
int gFailures = 0;

void Check(bool cond, const std::string& msg)
{
    if (!cond)
    {
        std::cerr << "FAIL: " << msg << "\n";
        ++gFailures;
    }
}

constexpr std::uint64_t kGigabyte = 1024ULL * 1024ULL * 1024ULL;

struct Song
{
    std::vector<float> left;
    std::vector<float> right;
};

Song MakeSong(std::size_t frames)
{
    Song song{std::vector<float>(frames), std::vector<float>(frames)};

    for (std::size_t i = 0; i < frames; ++i)
    {
        const auto t = static_cast<float>(i);
        song.left[i] = 0.4f * std::sin(t * 0.031f) + 0.1f * std::sin(t * 0.0007f) + 0.02f;
        song.right[i] = 0.3f * std::sin(t * 0.017f) + 0.02f;
    }

    return song;
}

/// Gives every stem the segment it was handed, times the stem's number + 1.
class CopyWorker : public StemSegmentWorker
{
  public:
    void Process(const std::vector<float>& left, const std::vector<float>& right,
                 const std::function<void(float)>& onProgress, StemSet& out) override
    {
        onProgress(0.5f);

        for (std::size_t s = 0; s < out.size(); ++s)
        {
            for (std::size_t i = 0; i < left.size(); ++i)
            {
                out[s].left[i] = left[i] * static_cast<float>(s + 1);
                out[s].right[i] = right[i] * static_cast<float>(s + 1);
            }
        }
    }
};

StemRunResult RunSong(const Song& song, int threads, const StemWorkerFactory& factory, StemSet& out, std::string& error,
                      const std::function<void(float)>& onProgress = {})
{
    const std::atomic<bool> cancel{false};
    return RunStemSegments(song.left, song.right, threads, factory, cancel, onProgress, out, error);
}

const StemWorkerFactory kCopy = []() { return std::make_unique<CopyWorker>(); };

void TestSongComesBackWhole()
{
    // Shorter than a segment, just past one, and long enough for several.
    for (const std::size_t frames : {std::size_t{1000}, kStemSegmentFrames + 7, kStemSegmentStride * 5 + 12345})
    {
        const Song song = MakeSong(frames);
        StemSet one;
        StemSet four;
        std::string error;
        const std::string size = std::to_string(frames) + " frames: ";
        Check(RunSong(song, 1, kCopy, one, error) == StemRunResult::Done, size + "one thread finishes");
        Check(RunSong(song, 4, kCopy, four, error) == StemRunResult::Done, size + "four threads finish");
        bool same = true;

        for (std::size_t s = 0; s < one.size(); ++s)
        {
            same = same && one[s].left == four[s].left && one[s].right == four[s].right;
        }

        Check(same, size + "the stems do not depend on the number of threads");
        Check(one[0].left.size() == frames && one[0].right.size() == frames, size + "a stem is as long as the song");
        float worst = 0.0f;

        for (std::size_t i = 0; i < std::min(frames, one[0].left.size()); ++i)
        {
            worst = std::max(worst, std::abs(one[0].left[i] - song.left[i]));
            worst = std::max(worst, std::abs(one[0].right[i] - song.right[i]));
        }

        Check(worst < 1.0e-5f, size + "the first stem is the song, off by " + std::to_string(worst));
    }
}

void TestProgress()
{
    const Song song = MakeSong(kStemSegmentStride * 4);
    StemSet out;
    std::string error;
    float last = 0.0f;
    bool fell = false;
    std::atomic<int> inside{0};
    std::atomic<bool> together{false};
    const auto result = RunSong(song, 4, kCopy, out, error, [&](float done) {
        together = together || inside.fetch_add(1) != 0;
        fell = fell || done < last;
        last = done;
        inside.fetch_sub(1);
    });
    Check(result == StemRunResult::Done, "a run with progress finishes");
    Check(!fell, "progress never falls");
    Check(!together, "progress is reported by one thread at a time");
    Check(std::abs(last - 1.0f) < 1.0e-5f, "progress ends at 1");
}

void TestCancel()
{
    const Song song = MakeSong(kStemSegmentStride * 6);
    StemSet out;
    std::string error;
    std::atomic<bool> cancel{false};
    std::atomic<int> reports{0};
    const auto result = RunStemSegments(
        song.left, song.right, 3, kCopy, cancel,
        [&](float) {
            ++reports;
            cancel = true;
        },
        out, error);
    Check(result == StemRunResult::Cancelled, "a cancelled run says so");
    Check(reports <= 3, "each thread stops at its next report");
}

void TestOutOfMemory()
{
    const Song song = MakeSong(kStemSegmentStride * 5);
    StemSet expected;
    StemSet out;
    std::string error;
    RunSong(song, 1, kCopy, expected, error);

    // Only one of the four threads gets its buffers.
    std::atomic<int> made{0};
    const auto oneFits = [&]() -> std::unique_ptr<StemSegmentWorker> {
        if (made.fetch_add(1) != 0)
        {
            throw std::bad_alloc();
        }

        return std::make_unique<CopyWorker>();
    };
    Check(RunSong(song, 4, oneFits, out, error) == StemRunResult::Done, "the thread that has memory does the rest");
    Check(out[2].left == expected[2].left, "no segment is lost when threads run out of memory");

    // All four fail together, and there is room again once they have gone.
    made = 0;
    const auto laterFits = [&]() -> std::unique_ptr<StemSegmentWorker> {
        if (made.fetch_add(1) < 4)
        {
            throw std::bad_alloc();
        }

        return std::make_unique<CopyWorker>();
    };
    Check(RunSong(song, 4, laterFits, out, error) == StemRunResult::Done, "a run goes on with one thread");
    Check(out[2].left == expected[2].left, "and gives the same stems");

    const auto neverFits = []() -> std::unique_ptr<StemSegmentWorker> { throw std::bad_alloc(); };
    Check(RunSong(song, 4, neverFits, out, error) == StemRunResult::OutOfMemory, "a run that never fits gives up");
}

void TestFailureAndSilence()
{
    const Song song = MakeSong(kStemSegmentStride * 3);
    StemSet out;
    std::string error;
    const auto broken = []() -> std::unique_ptr<StemSegmentWorker> { throw std::runtime_error("broken"); };
    Check(RunSong(song, 2, broken, out, error) == StemRunResult::Failed && error == "broken",
          "another error ends the run with its reason");

    const Song silence{std::vector<float>(5000, 0.0f), std::vector<float>(5000, 0.0f)};
    Check(RunSong(silence, 2, kCopy, out, error) == StemRunResult::Done, "silence finishes");
    Check(out[0].left == silence.left && out[5].right == silence.right, "silence gives silent stems");

    Check(RunSong(Song{}, 2, kCopy, out, error) == StemRunResult::Failed, "an empty song is refused");
}

void TestThreadCount()
{
    Check(StemSegmentCount(0) == 0 && StemSegmentCount(1) == 1, "segment count of nothing and of one frame");
    Check(ChooseStemThreadCount(0, 16, 50) == 1, "unknown memory gives one thread");
    Check(ChooseStemThreadCount(kGigabyte, 16, 50) == 1, "little memory gives one thread");
    Check(ChooseStemThreadCount(64 * kGigabyte, 0, 50) == 1, "an unknown processor gives one thread");
    Check(ChooseStemThreadCount(64 * kGigabyte, 2, 50) == 1, "a small processor gives one thread");

    if constexpr (sizeof(void*) >= 8)
    {
        const int plenty = ChooseStemThreadCount(64 * kGigabyte, 16, 50);
        Check(plenty == 4, "a big machine gives four threads");
        Check(ChooseStemThreadCount(64 * kGigabyte, 128, 50) == 4, "a very big machine gives no more");
        Check(ChooseStemThreadCount(64 * kGigabyte, 6, 50) == 3, "no more than half the processors");
        Check(ChooseStemThreadCount(4 * kGigabyte, 16, 50) == 4, "4 GB free gives four threads");
        Check(ChooseStemThreadCount(3 * kGigabyte, 16, 50) == 2, "3 GB free gives two threads");
        Check(ChooseStemThreadCount(64 * kGigabyte, 16, 2) == 2, "no more threads than segments");
        int last = 1;

        for (std::uint64_t memory = 0; memory <= 32; ++memory)
        {
            const int count = ChooseStemThreadCount(memory * kGigabyte, 16, 50);
            Check(count >= last, "more memory never gives fewer threads");
            last = count;
        }
    }
}

void TestAvailableMemory()
{
#if defined(_WIN32) || defined(__APPLE__) || defined(__linux__)
    const std::uint64_t bytes = util::AvailableMemoryBytes();
    Check(bytes > 16ULL * 1024 * 1024, "the free memory is known");
    Check(bytes < 1024ULL * 1024 * kGigabyte, "the free memory is a sensible number");
#endif
}
} // namespace

int main()
{
    TestSongComesBackWhole();
    TestProgress();
    TestCancel();
    TestOutOfMemory();
    TestFailureAndSilence();
    TestThreadCount();
    TestAvailableMemory();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "StemSegmentRunnerTests passed.\n";
    return 0;
}
