// Auto Record's side of the riff library: making a riff take of what the buffer holds, for the New
// Riff dialog or straight into the library. The buffer, its settings and its messages are
// AutoRecordService's (docs/plans/auto-record.md).

#include "PluginController.h"

#include "controller/AutoRecordService.h"
#include "controller/MetronomeService.h"
#include "controller/RiffRecorder.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/OfflineRenderSupport.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cmath>
#include <utility>

namespace guitarfx
{
using namespace controller_detail;

namespace
{
/// Peaks in the take's waveform: one performance may be a small part of the ten minutes it shows.
constexpr std::size_t kWaveformPeaks = 1024;
} // namespace

void PluginController::CreateAutoRecord(const std::function<void(const std::string&)>& sendToUI)
{
    mAutoRecord = std::make_unique<AutoRecordService>(
        mHost, mAppSettings, [this]() { SaveAppSettings(); }, [this]() { OfferAutoRecordTake(); }, sendToUI);
    mAutoRecord->RegisterMessageHandlers(mMessageHandlers);
}

void PluginController::ClearAutoRecordOf(const RiffTake& take)
{
    if (take.autoRecordEnd >= 0)
    {
        mAutoRecord->ClearTo(take.autoRecordEnd);
    }
}

void PluginController::DiscardAutoRecordTake(const std::string& takeId)
{
    std::shared_ptr<RiffTake> discarded;
    {
        std::lock_guard<std::mutex> lock(mDSPMutex);

        if (mRiffCapture && mRiffCapture->autoRecordEnd >= 0 && mRiffCapture->takeId == takeId)
        {
            discarded = std::move(mRiffCapture);
            mRiffCapture.reset();
        }
    }

    if (!discarded)
    {
        return;
    }

    SendMessageToUI(
        nlohmann::json{{"type", "riffCaptureCanceled"}, {"takeId", takeId}, {"source", "autoRecord"}}.dump());
    ClearAutoRecordOf(*discarded);
}

std::shared_ptr<RiffTake> PluginController::TakeFromAutoRecord()
{
    AutoRecordBuffer::Recording recording;

    if (!mAutoRecord->Read(recording))
    {
        ReportErrorToUI(Tr("autoRecord.title"), Tr("engine.autoRecordHasNothing"));
        return nullptr;
    }

    auto take = std::make_shared<RiffTake>();
    take->complete = true;
    take->cropToMarks = true;
    take->autoRecordEnd = recording.end;
    take->takeId = BuildRiffTakeId();
    take->sampleRate = recording.sampleRate;
    take->endedAt = std::chrono::steady_clock::now();
    take->startedAt = take->endedAt;

    const auto& performance = recording.segments[recording.performance];
    const auto total = static_cast<double>(recording.left.size());
    take->markStart = static_cast<double>(performance.start) / total;
    take->markEnd = static_cast<double>(performance.end) / total;

    // The tempo and preset are what they are now: nothing kept what they were as it was played.
    RiffCaptureConfig& config = take->config;
    config.tempoBpm = GetEffectiveTempoBpm();
    config.timeSigNum = std::max(1, mMetronome->TimeSigNum());
    config.timeSigDen = std::max(1, mMetronome->TimeSigDen());
    config.metronomeClickEnabled = false;
    config.presetId = mActivePresetId;
    config.presetName = mActivePreset ? mActivePreset->name : std::string{};
    const double barSeconds = 60.0 / std::max(1.0, config.tempoBpm) * 4.0 / config.timeSigDen * config.timeSigNum;
    const double seconds = static_cast<double>(performance.end - performance.start) / recording.sampleRate;
    config.bars = std::max(1, static_cast<int>(std::round(seconds / barSeconds)));

    take->right = recording.right.empty() ? recording.left : std::move(recording.right);
    take->left = std::move(recording.left);
    return take;
}

void PluginController::OfferAutoRecordTake()
{
    bool busy = false;
    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        busy = mRiffRecorder->Busy();
    }

    if (busy)
    {
        ReportErrorToUI(Tr("engine.riffCapture"), Tr("engine.captureOrArmIsAlready"));
        return;
    }

    // Whatever the last take still owes the UI goes ahead of this one's message.
    PublishRiffCaptureNotices();
    const auto take = TakeFromAutoRecord();

    if (!take)
    {
        return;
    }

    std::shared_ptr<RiffTake> retired;
    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        retired = std::exchange(mRiffCapture, take);
    }

    nlohmann::json msg;
    msg["type"] = "riffCaptureStopped";
    msg["source"] = "autoRecord";
    msg["takeId"] = take->takeId;
    msg["bars"] = take->config.bars;
    msg["capturedSamples"] = take->left.size();
    msg["sampleRate"] = take->sampleRate;
    msg["hasAudio"] = true;
    msg["metronomeClickEnabled"] = take->config.metronomeClickEnabled;
    msg["waveformPeaks"] = BuildWaveformPeaks(take->left, take->right, kWaveformPeaks);
    msg["tempoBpm"] = take->config.tempoBpm;
    msg["timeSigNum"] = take->config.timeSigNum;
    msg["timeSigDen"] = take->config.timeSigDen;
    msg["trimStartRatio"] = take->markStart;
    msg["trimEndRatio"] = take->markEnd;
    SendMessageToUI(msg.dump());
}

void PluginController::SaveAutoRecordToLibrary()
{
    const auto take = TakeFromAutoRecord();

    if (!take)
    {
        return;
    }

    // "2026-12-24 14:32:10", without its seconds, and without the colon a file name can't have.
    std::string when = FormatTimestamp().substr(0, 16);
    std::replace(when.begin(), when.end(), ':', '.');
    SaveRiffTake(take, {{"source", "autoRecord"},
                        {"title", Tr("autoRecord.riffTitle", {{"when", when}})},
                        {"tags", nlohmann::json::array({"auto-record"})},
                        {"trimStartRatio", take->markStart},
                        {"trimEndRatio", take->markEnd}});
}
} // namespace guitarfx
