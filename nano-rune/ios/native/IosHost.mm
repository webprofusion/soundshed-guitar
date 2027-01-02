#include "IosHost.h"

#include "AppLog.h"
#include "AudioIO.h"
#include "AudioProcessor.h"
#include "NoDenormals.h"
#include "PluginController.h"

#import <UIKit/UIKit.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <memory>
#include <utility>
#include <vector>

namespace nanoq::ios
{
// AudioIO's log lines. Nano Q's own AppLog also writes them to its log file.
void AppLog(NSString* format, ...)
{
    va_list args;
    va_start(args, format);
    NSString* line = [[NSString alloc] initWithFormat:format arguments:args];
    va_end(args);
    NSLog(@"%@", line);
}
} // namespace nanoq::ios

namespace soundshed::rune_bridge::ios
{
namespace
{
/// The first page is drawn and its shaders are made before the audio takes its half second of an old
/// iPad's main thread.
constexpr double kStartDelay = 2.0;
constexpr double kLoadReportInterval = 10.0;

class EngineProcessor final : public nanoq::ios::AudioProcessor
{
public:
    explicit EngineProcessor(EngineAudio engine) : mEngine(std::move(engine)) {}

    bool Activate(double sampleRate, uint32_t maxFrames) override
    {
        for (auto& channel : mSilence)
        {
            channel.assign(maxFrames, 0.0f);
        }

        mSampleRate = sampleRate;
        mEngine.prepare(sampleRate, static_cast<int>(maxFrames));
        mActive = true;
        return true;
    }

    void Deactivate() override
    {
        if (mActive.exchange(false))
        {
            mEngine.reset();
        }
    }

    bool IsActive() const override
    {
        return mActive.load();
    }

    void Process(const float* const* in, float* const* out, uint32_t frames) override
    {
        const nanoq::ScopedNoDenormals noDenormals;
        const auto started = std::chrono::steady_clock::now();

        float* inputs[2];
        float* outputs[2];

        for (int ch = 0; ch < 2; ++ch)
        {
            if (in != nullptr)
            {
                // AudioIO's own buffer, which it fills afresh for each callback.
                inputs[ch] = const_cast<float*>(in[ch]);
            }
            else
            {
                std::fill_n(mSilence[ch].begin(), frames, 0.0f);
                inputs[ch] = mSilence[ch].data();
            }

            outputs[ch] = out[ch];
            std::fill_n(outputs[ch], frames, 0.0f);
        }

        if (!mActive.load(std::memory_order_acquire) ||
            !mEngine.controller->ProcessAudio(inputs, outputs, static_cast<int>(frames)))
        {
            for (float* output : outputs)
            {
                std::fill_n(output, frames, 0.0f);
            }

            mSkipped.fetch_add(1, std::memory_order_relaxed);
        }

        NoteLoad(std::chrono::duration<double>(std::chrono::steady_clock::now() - started).count(), frames);
    }

    /// Main thread: how hard the audio thread has worked since the last call.
    void ReportLoad()
    {
        const auto blocks = mBlocks.exchange(0);
        const auto late = mLate.exchange(0);
        const auto skipped = mSkipped.exchange(0);
        const auto busy = mBusySeconds.exchange(0.0);
        const auto played = mPlayedSeconds.exchange(0.0);
        const auto worst = mWorstLoad.exchange(0.0);

        if (blocks > 0 && played > 0.0)
        {
            nanoq::ios::AppLog(@"Audio: load %.0f%%, worst block %.0f%%, %u of %u blocks late, %u skipped",
                               100.0 * busy / played, 100.0 * worst, late, blocks, skipped);
        }
    }

private:
    /// Audio thread, the only one that adds to these. The report may lose a block to a race.
    void NoteLoad(double seconds, uint32_t frames)
    {
        const double length = frames / mSampleRate;
        const double load = seconds / length;
        mBlocks.fetch_add(1, std::memory_order_relaxed);
        mBusySeconds.store(mBusySeconds.load(std::memory_order_relaxed) + seconds, std::memory_order_relaxed);
        mPlayedSeconds.store(mPlayedSeconds.load(std::memory_order_relaxed) + length, std::memory_order_relaxed);

        if (load > 1.0)
        {
            mLate.fetch_add(1, std::memory_order_relaxed);
        }

        if (load > mWorstLoad.load(std::memory_order_relaxed))
        {
            mWorstLoad.store(load, std::memory_order_relaxed);
        }
    }

    EngineAudio mEngine;
    std::atomic<bool> mActive{false};
    std::vector<float> mSilence[2];
    // Set while the audio is stopped.
    double mSampleRate = 48000.0;

    std::atomic<uint32_t> mBlocks{0};
    std::atomic<uint32_t> mLate{0};
    std::atomic<uint32_t> mSkipped{0};
    std::atomic<double> mBusySeconds{0.0};
    std::atomic<double> mPlayedSeconds{0.0};
    std::atomic<double> mWorstLoad{0.0};
};

/// The one engine's audio, from AttachEngine to DetachEngine.
struct AppAudio
{
    explicit AppAudio(EngineAudio engine) : processor(std::move(engine)), io(processor, /*muteMicBySpeaker*/ true)
    {
        auto* center = [NSNotificationCenter defaultCenter];
        NSOperationQueue* main = [NSOperationQueue mainQueue];
        active = [center addObserverForName:UIApplicationDidBecomeActiveNotification
                                     object:nil
                                      queue:main
                                 usingBlock:^(NSNotification*) {
                                     io.Resume();
                                 }];
        // iOS ends the app with exit(), which takes the engine's statics from under a running callback.
        terminate = [center addObserverForName:UIApplicationWillTerminateNotification
                                        object:nil
                                         queue:nil
                                    usingBlock:^(NSNotification*) {
                                        io.Stop();
                                    }];
        report = [NSTimer scheduledTimerWithTimeInterval:kLoadReportInterval
                                                 repeats:YES
                                                   block:^(NSTimer*) {
                                                       processor.ReportLoad();
                                                   }];
    }

    ~AppAudio()
    {
        [report invalidate];
        [[NSNotificationCenter defaultCenter] removeObserver:active];
        [[NSNotificationCenter defaultCenter] removeObserver:terminate];
    }

    AppAudio(const AppAudio&) = delete;
    AppAudio& operator=(const AppAudio&) = delete;

    EngineProcessor processor;
    // After what it plays, so that it is stopped first.
    nanoq::ios::AudioIO io;
    id active = nil;
    id terminate = nil;
    NSTimer* report = nil;
};

std::shared_ptr<AppAudio>& TheAudio()
{
    // Never destroyed: exit() would otherwise do it while the engine is running.
    static auto& audio = *new std::shared_ptr<AppAudio>;
    return audio;
}
} // namespace

void AttachEngine(EngineAudio engine)
{
    DetachEngine();
    TheAudio() = std::make_shared<AppAudio>(std::move(engine));

    std::weak_ptr<AppAudio> weak = TheAudio();
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, static_cast<int64_t>(kStartDelay * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
                       if (const auto audio = weak.lock())
                       {
                           audio->io.Start();
                       }
                   });
}

void DetachEngine()
{
    TheAudio().reset();
}
} // namespace soundshed::rune_bridge::ios
