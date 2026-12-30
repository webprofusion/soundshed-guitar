#include "controller/AutoRecordService.h"

#include "IPluginHost.h"
#include "MessageHandlerRegistry.h"
#include "config/AppConfig.generated.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <utility>

#if defined(__APPLE__)
    #include <TargetConditionals.h>
#endif

namespace guitarfx
{
namespace
{
/// Off until asked for on phones and tablets: memory is short, and the input is often the built-in
/// microphone.
constexpr bool kEnabledDefault =
#if defined(__ANDROID__) || (defined(TARGET_OS_IPHONE) && TARGET_OS_IPHONE)
    false;
#else
    true;
#endif

constexpr auto kStateInterval = std::chrono::milliseconds(1000);

bool ReadBool(const nlohmann::json& source, const char* key, bool fallback)
{
    const auto it = source.is_object() ? source.find(key) : source.end();
    return source.is_object() && it != source.end() && it->is_boolean() ? it->get<bool>() : fallback;
}

/// The nearest of the lengths the UIs offer.
int OfferedSeconds(const nlohmann::json& source, const char* key, int fallback)
{
    if (!source.is_object())
    {
        return fallback;
    }

    const auto it = source.find(key);

    if (it == source.end() || !it->is_number())
    {
        return fallback;
    }

    const double wanted = std::clamp(it->get<double>(), 0.0, 1.0e6);
    int nearest = fallback;

    for (const int choice : uiclient::shared::kAutoRecordSecondsOptions)
    {
        if (std::abs(choice - wanted) < std::abs(nearest - wanted))
        {
            nearest = choice;
        }
    }

    return nearest;
}
} // namespace

AutoRecordService::AutoRecordService(IPluginHost& host, nlohmann::json& appSettings, std::function<void()> saveSettings,
                                     std::function<void()> keep, SendMessageFn sendMessage)
    : mHost(host), mAppSettings(appSettings), mSaveSettings(std::move(saveSettings)), mKeep(std::move(keep)),
      mSendMessage(std::move(sendMessage))
{
    mSettings.enabled = kEnabledDefault;
}

void AutoRecordService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("getAutoRecordState", [this](const nlohmann::json&) { SendState(true); });
    registry.Register("setAutoRecord", [this](const nlohmann::json& payload) { HandleSet(payload); });
    registry.Register("keepAutoRecord", [this](const nlohmann::json&) { mKeep(); });
    registry.Register("saveAutoRecord", [this](const nlohmann::json&) {
        if (mSave)
        {
            mSave();
        }
    });
}

void AutoRecordService::UseBars(const TransportClock& clock, std::function<Meter()> meter, std::function<void()> save)
{
    mClock = &clock;
    mMeter = std::move(meter);
    mSave = std::move(save);
}

void AutoRecordService::ApplySettingsFromAppSettings()
{
    {
        const std::lock_guard<std::mutex> lock(mMutex);
        const Settings defaults{kEnabledDefault, settings::kRiffLibraryAutoRecordSecondsDefault};
        mSettings.enabled = ReadBool(mAppSettings, settings::kRiffLibraryAutoRecordEnabled, defaults.enabled);
        mSettings.seconds = OfferedSeconds(mAppSettings, settings::kRiffLibraryAutoRecordSeconds, defaults.seconds);
        mFeatureOn =
            ReadBool(mAppSettings, settings::kFeaturesRecordingEnabled, settings::kFeaturesRecordingEnabledDefault);
    }

    ConfigureBuffer();
}

void AutoRecordService::HandleSet(const nlohmann::json& payload)
{
    // The standalone app's setting: a plugin neither records nor changes what that app keeps.
    if (!mHost.IsStandalone())
    {
        SendState(true);
        return;
    }

    Settings wanted;
    {
        const std::lock_guard<std::mutex> lock(mMutex);
        wanted.enabled = ReadBool(payload, "enabled", mSettings.enabled);
        wanted.seconds = OfferedSeconds(payload, "seconds", mSettings.seconds);
        mSettings = wanted;
    }

    mAppSettings[settings::kRiffLibraryAutoRecordEnabled] = wanted.enabled;
    mAppSettings[settings::kRiffLibraryAutoRecordSeconds] = wanted.seconds;
    mSaveSettings();
    ConfigureBuffer();
    SendState(true);
}

void AutoRecordService::Prepare(double sampleRate)
{
    {
        const std::lock_guard<std::mutex> lock(mMutex);
        mSampleRate = sampleRate;
    }

    ConfigureBuffer();
}

bool AutoRecordService::Available() const
{
    return mHost.IsStandalone() && mFeatureOn;
}

void AutoRecordService::ConfigureBuffer()
{
    const std::lock_guard<std::mutex> lock(mMutex);
    Shape shape;

    if (Available() && mSettings.enabled && mSampleRate > 0.0)
    {
        shape.sampleRate = mSampleRate;
        shape.stereo = mFold.load(std::memory_order_relaxed) == AutoRecordBuffer::InputFold::Stereo;
        shape.samples = static_cast<std::int64_t>(mSettings.seconds * mSampleRate);
        const std::size_t bytes = AutoRecordBuffer::BytesFor(shape.sampleRate, shape.samples, shape.stereo);

        if (bytes > kMaxBytes)
        {
            const std::size_t frame = sizeof(float) * (shape.stereo ? 2 : 1);
            shape.samples -= static_cast<std::int64_t>((bytes - kMaxBytes) / frame + 1);
        }
    }

    if (shape == mShape)
    {
        return;
    }

    mBuffer.Configure(shape.sampleRate, shape.samples, shape.stereo);
    mShape = shape;
    mChosen.reset();
}

void AutoRecordService::OnIdle()
{
    if (!mHost.IsStandalone())
    {
        return;
    }

    // The input mode changed between mono and stereo.
    ConfigureBuffer();
    SendState(false);
}

bool AutoRecordService::Read(AutoRecordBuffer::Recording& out)
{
    const std::lock_guard<std::mutex> lock(mMutex);
    return mShape.samples > 0 && static_cast<double>(mBuffer.Poll().filled) >= kMinKeepSeconds * mShape.sampleRate &&
           mBuffer.Read(out);
}

void AutoRecordService::ClearTo(std::int64_t end, bool onBarLine)
{
    {
        const std::lock_guard<std::mutex> lock(mMutex);
        mBuffer.ClearTo(end, onBarLine);
    }

    SendState(true);
}

BarCut AutoRecordService::CutNow(const AutoRecordBuffer::Status& status, const Meter& meter) const
{
    if (status.performance <= 0)
    {
        return {};
    }

    const BarMeter bars{meter.barSeconds * mShape.sampleRate, meter.beats, static_cast<double>(meter.alignSamples)};
    return CutToBars(status.segment, bars, status.filled,
                     static_cast<std::int64_t>(kPlayingSeconds * mShape.sampleRate));
}

bool AutoRecordService::ChooseBars()
{
    const Meter meter = mMeter ? mMeter() : Meter{};
    const std::lock_guard<std::mutex> lock(mMutex);

    if (mChosen)
    {
        return true;
    }

    const AutoRecordBuffer::Status status = mBuffer.Poll();
    const BarCut cut = CutNow(status, meter);

    if (cut.bars < 1)
    {
        return false;
    }

    const std::int64_t from = status.end - status.filled;
    mChosen = Chosen{from + cut.start, from + cut.end, cut.bars,        meter.barSeconds * mShape.sampleRate,
                     cut.playing,      cut.onClick,    status.lastSound};
    return true;
}

bool AutoRecordService::TakeBars(Bars& out)
{
    const std::lock_guard<std::mutex> lock(mMutex);

    if (!mChosen)
    {
        return false;
    }

    const AutoRecordBuffer::Status status = mBuffer.Poll();

    // The last bar line is still to come, unless the recording has paused short of it. A copy the
    // recording ran into is taken again at the next call.
    if ((status.end < mChosen->end && !status.paused) || !mBuffer.Read(out.recording))
    {
        return false;
    }

    Chosen chosen = *mChosen;
    mChosen.reset();
    const std::int64_t from = out.recording.end - static_cast<std::int64_t>(out.recording.left.size());

    // A full buffer has rolled on over the first bar while the last one was played.
    while (chosen.start < from && chosen.bars > 0)
    {
        chosen.start = chosen.end - static_cast<std::int64_t>(std::llround(--chosen.bars * chosen.bar));
    }

    if (chosen.bars < 1)
    {
        return false;
    }

    out.start = chosen.start - from;
    out.end = chosen.end - from;
    out.bars = chosen.bars;
    out.onClick = chosen.onClick;
    out.goesOn = chosen.playing || status.lastSound > chosen.lastSound;
    out.clearTo = out.goesOn ? std::min(chosen.end, out.recording.end) : out.recording.end;
    return true;
}

nlohmann::json AutoRecordService::BuildState()
{
    const Meter meter = mMeter ? mMeter() : Meter{};
    const std::lock_guard<std::mutex> lock(mMutex);
    const AutoRecordBuffer::Status status = mBuffer.Poll();
    const auto seconds = [this](std::int64_t samples) {
        return mShape.sampleRate > 0.0 ? static_cast<int>(static_cast<double>(samples) / mShape.sampleRate) : 0;
    };

    nlohmann::json state;
    state["type"] = "autoRecordState";
    state["available"] = Available();
    state["enabled"] = mSettings.enabled;
    state["seconds"] = mSettings.seconds;
    // Shorter than asked for when the memory limit cut it.
    state["effectiveSeconds"] = seconds(mShape.samples);
    state["filledSeconds"] = seconds(status.filled);
    state["performanceSeconds"] = seconds(status.performance);
    state["performanceBars"] = CutNow(status, meter).bars;
    state["paused"] = status.paused;
    return state;
}

void AutoRecordService::SendState(bool force)
{
    const auto now = std::chrono::steady_clock::now();

    if (!force && now < mNextStateAt)
    {
        return;
    }

    mNextStateAt = now + kStateInterval;
    std::string state = BuildState().dump();

    if (!force && state == mLastState)
    {
        return;
    }

    mLastState = state;
    mSendMessage(state);
}
} // namespace guitarfx
