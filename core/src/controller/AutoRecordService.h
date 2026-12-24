#pragma once

// AutoRecordService — Auto Record: the last minutes of dry guitar kept in memory while the
// standalone app runs, for a take to be made of them after they were played. docs/plans/auto-record.md
// is the design; AutoRecordBuffer.h is the realtime half.
//
// It applies the riffLibrary.autoRecord.* app settings, sizes the buffer for the device and the
// input mode, and tells the UI how much there is (`autoRecordState`). It answers getAutoRecordState,
// setAutoRecord and keepAutoRecord; making the riff take is the controller's (`Keep`).
//
// Nothing it holds is written to disk. Switching it off, or the Riff Library feature, frees the
// memory and what was in it. In a plugin it never records.
//
// Threads: Process() and NoteFold() are the audio thread's. Prepare() may come from whichever thread
// starts the device, so what Configure() replaces is behind mMutex, which the audio thread never
// takes. The rest is the message thread.

#include "controller/AutoRecordBuffer.h"

#include <atomic>
#include <chrono>
#include <cstdint>
#include <functional>
#include <mutex>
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

    struct Settings
    {
        bool enabled = true;
        int seconds = 120; ///< one of uiclient::shared::kAutoRecordSecondsOptions
    };

    AutoRecordService(IPluginHost& host, nlohmann::json& appSettings, std::function<void()> saveSettings,
                      std::function<void()> keep, SendMessageFn sendMessage);

    void RegisterMessageHandlers(MessageHandlerRegistry& registry);
    void ApplySettingsFromAppSettings();
    void Prepare(double sampleRate);
    void OnIdle();

    /// Everything held, copied. False when it is less than kMinKeepSeconds.
    [[nodiscard]] bool Read(AutoRecordBuffer::Recording& out);
    /// A recording that ended at `end` was saved or thrown away: it is forgotten, and the UI told.
    void ClearTo(std::int64_t end);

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
        mBuffer.Process(inputs, numSamples, mFold.load(std::memory_order_relaxed));
    }

  private:
    /// The buffer as the settings, device and input mode want it; replaced (and so emptied) only
    /// when one of them changed.
    void ConfigureBuffer();
    void HandleSet(const nlohmann::json& payload);
    void SendState(bool force);
    [[nodiscard]] nlohmann::json BuildState();
    [[nodiscard]] bool Available() const;

    IPluginHost& mHost;
    nlohmann::json& mAppSettings;
    std::function<void()> mSaveSettings;
    std::function<void()> mKeep;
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

    std::string mLastState;
    std::chrono::steady_clock::time_point mNextStateAt{};
};
} // namespace guitarfx
