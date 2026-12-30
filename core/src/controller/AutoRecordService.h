#pragma once

// AutoRecordService — Auto Record: the last minutes of dry guitar kept in memory while the
// standalone app runs, for a take to be made of them after they were played. docs/plans/auto-record.md
// is the design; AutoRecordBuffer.h is the realtime half.
//
// It applies the riffLibrary.autoRecord.* app settings, sizes the buffer for the device and the
// input mode, and tells the UI how much there is (`autoRecordState`). It answers getAutoRecordState,
// setAutoRecord, keepAutoRecord and saveAutoRecord; making the riff take is the controller's (`Keep`,
// `Save`). For Keep and Continue it says which whole bars to save (BarCut.h), and waits for the last
// bar line when that is still ahead.
//
// Nothing it holds is written to disk. Switching it off, or the Riff Library feature, frees the
// memory and what was in it. In a plugin it never records.
//
// Threads: Process() and NoteFold() are the audio thread's. Prepare() may come from whichever thread
// starts the device, so what Configure() replaces is behind mMutex, which the audio thread never
// takes. The rest is the message thread.

#include "controller/AutoRecordBuffer.h"
#include "controller/BarCut.h"
#include "dsp/TransportClock.h"

#include <atomic>
#include <chrono>
#include <cstdint>
#include <functional>
#include <mutex>
#include <optional>
#include <string>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class IPluginHost;
class MessageHandlerRegistry;

class AutoRecordService
{
  public:
    using SendMessageFn = std::function<void(const std::string&)>;

    /// The buffer is shortened to stay under this, at high sample rates.
    static constexpr std::size_t kMaxBytes = 256u * 1024u * 1024u;
    /// Less than this is not worth a take.
    static constexpr double kMinKeepSeconds = 1.0;
    /// The last sound this long ago: the performance is over, not going on.
    static constexpr double kPlayingSeconds = 1.0;

    struct Settings
    {
        bool enabled = true;
        int seconds = 120; ///< one of uiclient::shared::kAutoRecordSecondsOptions
    };

    /// The bar as the metronome is set.
    struct Meter
    {
        double barSeconds = 0.0;
        int beats = 4;
        int alignSamples = 0; ///< How much later than the click a note played on it is recorded
    };

    /// The bars Keep and Continue saves, with the recording they are in.
    struct Bars
    {
        AutoRecordBuffer::Recording recording;
        std::int64_t start = 0;
        std::int64_t end = 0; ///< Past the recording when silence is to fill the last bar
        int bars = 0;
        bool onClick = false;
        /// What to clear once they are saved: to the last bar line, or everything when the
        /// performance was over.
        std::int64_t clearTo = 0;
        bool goesOn = false;
    };

    AutoRecordService(IPluginHost& host, nlohmann::json& appSettings, std::function<void()> saveSettings,
                      std::function<void()> keep, SendMessageFn sendMessage);

    /// What the bars are counted by: the click as it plays, and the metronome as it is set. `save`
    /// answers saveAutoRecord. Before the first block; without it there are no bars to save.
    void UseBars(const TransportClock& clock, std::function<Meter()> meter, std::function<void()> save);

    void RegisterMessageHandlers(MessageHandlerRegistry& registry);
    void ApplySettingsFromAppSettings();
    void Prepare(double sampleRate);
    void OnIdle();

    /// Everything held, copied. False when it is less than kMinKeepSeconds.
    [[nodiscard]] bool Read(AutoRecordBuffer::Recording& out);
    /// A recording that ended at `end` was saved or thrown away: it is forgotten, and the UI told.
    /// `onBarLine` as the buffer's.
    void ClearTo(std::int64_t end, bool onBarLine = false);

    /// Settles which bars of the last performance to save. False when there are none. Asked again
    /// while it waits for the last bar line, it changes nothing.
    [[nodiscard]] bool ChooseBars();
    /// Those bars, once: true when they are chosen and have all been played.
    [[nodiscard]] bool TakeBars(Bars& out);

    // ── Audio thread ─────────────────────────────────────────────────────────────────
    /// How the input is combined, as the mixer runs it. Known under the DSP lock only, so each
    /// locked block leaves it here for the next.
    void NoteFold(AutoRecordBuffer::InputFold fold) noexcept
    {
        mFold.store(fold, std::memory_order_relaxed);
    }

    /// One block of the device input, ahead of the DSP lock.
    void Process(const float* const* inputs, int numSamples) noexcept
    {
        ClickPosition click;

        // The metronome runs after this, so its clock still says where this block starts.
        if (mClock && mClock->running.load(std::memory_order_relaxed))
        {
            click.sinceLine = mClock->samplesSinceBar.load(std::memory_order_relaxed);
            click.bar = mClock->samplesPerBar.load(std::memory_order_relaxed);
        }

        mBuffer.Process(inputs, numSamples, mFold.load(std::memory_order_relaxed), click);
    }

  private:
    /// The buffer as the settings, device and input mode want it; replaced (and so emptied) only
    /// when one of them changed.
    void ConfigureBuffer();
    void HandleSet(const nlohmann::json& payload);
    void SendState(bool force);
    [[nodiscard]] nlohmann::json BuildState();
    [[nodiscard]] bool Available() const;
    /// The bars of the last performance, as it is now. Under mMutex.
    [[nodiscard]] BarCut CutNow(const AutoRecordBuffer::Status& status, const Meter& meter) const;

    IPluginHost& mHost;
    nlohmann::json& mAppSettings;
    std::function<void()> mSaveSettings;
    std::function<void()> mKeep;
    std::function<void()> mSave;
    std::function<Meter()> mMeter;
    const TransportClock* mClock = nullptr;
    SendMessageFn mSendMessage;

    AutoRecordBuffer mBuffer;
    std::atomic<AutoRecordBuffer::InputFold> mFold{AutoRecordBuffer::InputFold::Left};

    /// What the buffer is made for, and the settings it comes from.
    struct Shape
    {
        double sampleRate = 0.0;
        std::int64_t samples = 0;
        bool stereo = false;
        bool operator==(const Shape&) const = default;
    };

    std::mutex mMutex;
    Settings mSettings;
    bool mFeatureOn = true;
    double mSampleRate = 0.0;
    Shape mShape;

    /// Bars chosen, counted as a Recording's end is, until they are taken.
    struct Chosen
    {
        std::int64_t start = 0;
        std::int64_t end = 0;
        int bars = 0;
        double bar = 0.0;
        bool playing = false;
        bool onClick = false;
        std::int64_t lastSound = 0;
    };

    std::optional<Chosen> mChosen;

    std::string mLastState;
    std::chrono::steady_clock::time_point mNextStateAt{};
};
} // namespace guitarfx
