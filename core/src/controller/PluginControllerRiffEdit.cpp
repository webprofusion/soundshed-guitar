/**
 * PluginControllerRiffEdit.cpp - Non-destructive riff editing (metadata, timing,
 * start/end trim bounds) and DI / rendered WAV export.
 */

#include "PluginController.h"

#include "controller/DemoPreviewService.h"
#include "controller/SignalTestService.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/MetronomeSupport.h"
#include "controller/internal/OfflineRenderSupport.h"
#include "controller/internal/RiffSupport.h"
#include "util/AudioDecoder.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"
#include "util/PathSanitizer.h"
#include "util/Wav.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cmath>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
void PluginController::HandleUpdateRiffRequest(const nlohmann::json& payload)
{
    const std::string riffId = payload.value("riffId", std::string{});

    if (riffId.empty())
    {
        ReportErrorToUI(Tr("jam.riffLibrary"), Tr("engine.missingRiffidForUpdate"));
        return;
    }

    const std::string requestedTakeId = payload.value("takeId", std::string{});
    std::string updatedTakeId;
    nlohmann::json updatedLibrary;
    bool found = false;

    {
        std::lock_guard<std::mutex> riffLock(mRiffLibraryMutex);

        if (!mRiffLibraryIndex.is_object() || !mRiffLibraryIndex.contains("riffs") ||
            !mRiffLibraryIndex["riffs"].is_array())
        {
            ReportErrorToUI(Tr("jam.riffLibrary"), Tr("engine.riffLibraryIsEmpty"));
            return;
        }

        for (auto& riff : mRiffLibraryIndex["riffs"])
        {
            if (!riff.is_object() || riff.value("id", std::string{}) != riffId)
            {
                continue;
            }

            found = true;

            if (payload.contains("title") && payload["title"].is_string())
            {
                const std::string title = payload["title"].get<std::string>();

                if (!title.empty())
                {
                    riff["title"] = title;
                }
            }

            if (payload.contains("categories") && payload["categories"].is_array())
            {
                riff["categories"] = payload["categories"];
            }

            if (payload.contains("tags") && payload["tags"].is_array())
            {
                riff["tags"] = payload["tags"];
            }

            if (payload.contains("notes") && payload["notes"].is_string())
            {
                riff["notes"] = payload["notes"];
            }

            if (payload.contains("favorite") && payload["favorite"].is_boolean())
            {
                riff["favorite"] = payload["favorite"];
            }

            if (payload.contains("used") && payload["used"].is_boolean())
            {
                const bool used = payload["used"].get<bool>();
                riff["used"] = used;

                if (used)
                {
                    if (payload.contains("usedSongTitle") && payload["usedSongTitle"].is_string())
                    {
                        riff["usedSongTitle"] = payload["usedSongTitle"].get<std::string>();
                    }

                    if (!riff.contains("usedAt") || !riff["usedAt"].is_string() ||
                        riff["usedAt"].get<std::string>().empty())
                    {
                        riff["usedAt"] = BuildTimestampUtcIso();
                    }
                }
                else
                {
                    riff.erase("usedSongTitle");
                    riff.erase("usedAt");
                }
            }
            else if (payload.contains("usedSongTitle") && payload["usedSongTitle"].is_string() &&
                     riff.value("used", false))
            {
                riff["usedSongTitle"] = payload["usedSongTitle"].get<std::string>();
            }

            if (riff.contains("takes") && riff["takes"].is_array() && !riff["takes"].empty())
            {
                const std::string targetId =
                    !requestedTakeId.empty() ? requestedTakeId : riff.value("preferredTakeId", std::string{});
                nlohmann::json* targetTake = nullptr;

                for (auto& take : riff["takes"])
                {
                    if (take.is_object() && !targetId.empty() && take.value("id", std::string{}) == targetId)
                    {
                        targetTake = &take;
                        break;
                    }
                }

                if (!targetTake && riff["takes"].front().is_object())
                {
                    targetTake = &riff["takes"].front();
                }

                if (targetTake)
                {
                    updatedTakeId = targetTake->value("id", std::string{});
                    bool timingOrTrimChanged = false;

                    if (payload.contains("tempoBpm") && payload["tempoBpm"].is_number())
                    {
                        (*targetTake)["tempoBpm"] = std::round(
                            ClampValue(payload["tempoBpm"].get<double>(), kMetronomeMinBpm, kMetronomeMaxBpm));
                        timingOrTrimChanged = true;
                    }

                    if (payload.contains("timeSigNum") && payload["timeSigNum"].is_number())
                    {
                        (*targetTake)["timeSigNum"] = std::clamp(payload["timeSigNum"].get<int>(), 1, 16);
                        timingOrTrimChanged = true;
                    }

                    if (payload.contains("timeSigDen") && payload["timeSigDen"].is_number())
                    {
                        (*targetTake)["timeSigDen"] = std::clamp(payload["timeSigDen"].get<int>(), 1, 16);
                        timingOrTrimChanged = true;
                    }

                    if (payload.contains("metronomeClickEnabled") && payload["metronomeClickEnabled"].is_boolean())
                    {
                        (*targetTake)["metronomeClickEnabled"] = payload["metronomeClickEnabled"].get<bool>();
                    }

                    if (payload.contains("patternType") && payload["patternType"].is_string())
                    {
                        (*targetTake)["patternType"] = payload["patternType"].get<std::string>();
                    }

                    if (payload.contains("patternId") && payload["patternId"].is_string())
                    {
                        const std::string pid = payload["patternId"].get<std::string>();

                        if (pid.empty())
                        {
                            targetTake->erase("patternId");
                        }
                        else
                        {
                            (*targetTake)["patternId"] = pid;
                        }
                    }

                    if (payload.contains("beatPattern") && payload["beatPattern"].is_string())
                    {
                        const std::string bp = payload["beatPattern"].get<std::string>();

                        if (bp.empty())
                        {
                            targetTake->erase("beatPattern");
                        }
                        else
                        {
                            (*targetTake)["beatPattern"] = bp;
                        }
                    }

                    if (payload.contains("presetId") && payload["presetId"].is_string())
                    {
                        const std::string pid = payload["presetId"].get<std::string>();

                        if (pid.empty())
                        {
                            targetTake->erase("presetId");
                            targetTake->erase("presetName");
                        }
                        else
                        {
                            const bool changed = targetTake->value("presetId", std::string{}) != pid;
                            (*targetTake)["presetId"] = pid;

                            std::string resolvedName;

                            if (pid == mActivePresetId && mActivePreset && !mActivePreset->name.empty())
                            {
                                resolvedName = mActivePreset->name;
                            }
                            else if (const auto presetOpt = LoadPresetById(pid); presetOpt && !presetOpt->name.empty())
                            {
                                resolvedName = presetOpt->name;
                            }
                            else if (payload.contains("presetName") && payload["presetName"].is_string())
                            {
                                resolvedName = payload["presetName"].get<std::string>();
                            }

                            if (!resolvedName.empty())
                            {
                                (*targetTake)["presetName"] = resolvedName;
                            }
                            else if (changed)
                            {
                                targetTake->erase("presetName");
                            }
                        }
                    }

                    if (payload.contains("trimStartRatio") || payload.contains("trimEndRatio"))
                    {
                        const RiffTrimRange currentRange = ReadTakeTrimRange(*targetTake);
                        const RiffTrimRange nextRange =
                            NormalizeRiffTrimRange(payload.value("trimStartRatio", currentRange.startRatio),
                                                   payload.value("trimEndRatio", currentRange.endRatio));

                        double fullDuration = targetTake->value("fullDurationSec", 0.0);

                        if (fullDuration <= 0.0)
                        {
                            const auto filePath = util::PathFromUtf8(targetTake->value("filePath", std::string{}));

                            if (!filePath.empty())
                            {
                                const auto header = util::ProbeWavHeader(filePath);

                                if (header.valid && header.durationSec > 0.0)
                                {
                                    fullDuration = header.durationSec;
                                }
                            }
                        }

                        if (fullDuration <= 0.0)
                        {
                            const double prevSpan =
                                std::max(kMinRiffTrimSpanRatio, currentRange.endRatio - currentRange.startRatio);
                            fullDuration = targetTake->value("durationSec", 0.0) / prevSpan;
                        }

                        if (fullDuration > 0.0)
                        {
                            (*targetTake)["fullDurationSec"] = fullDuration;
                            (*targetTake)["durationSec"] = fullDuration * (nextRange.endRatio - nextRange.startRatio);
                        }

                        if (IsRiffTrimmed(nextRange))
                        {
                            (*targetTake)["trimStartRatio"] = nextRange.startRatio;
                            (*targetTake)["trimEndRatio"] = nextRange.endRatio;
                        }
                        else
                        {
                            targetTake->erase("trimStartRatio");
                            targetTake->erase("trimEndRatio");
                        }

                        timingOrTrimChanged = true;
                    }

                    if (timingOrTrimChanged)
                    {
                        const double durationSec = targetTake->value("durationSec", 0.0);
                        const double bpm = std::round(
                            ClampValue(targetTake->value("tempoBpm", 120.0), kMetronomeMinBpm, kMetronomeMaxBpm));
                        const int sigNum = std::max(1, targetTake->value("timeSigNum", 4));
                        const int sigDen = std::max(1, targetTake->value("timeSigDen", 4));
                        const double barSec =
                            (60.0 / bpm) * (4.0 / static_cast<double>(sigDen)) * static_cast<double>(sigNum);

                        if (durationSec > 0.0 && barSec > 0.0)
                        {
                            (*targetTake)["bars"] = std::max(1, static_cast<int>(std::lround(durationSec / barSec)));
                        }
                    }
                }
            }

            riff["updatedAt"] = BuildTimestampUtcIso();
            break;
        }

        if (!found)
        {
            ReportErrorToUI(Tr("jam.riffLibrary"), Tr("riffs.riffNotFound"));
            return;
        }

        SaveRiffLibraryIndex(mRiffLibraryIndex);
        updatedLibrary = LoadRiffLibraryIndex();
        mRiffLibraryIndex = updatedLibrary;
    }

    nlohmann::json msg;
    msg["type"] = "riffUpdated";
    msg["riffId"] = riffId;
    msg["takeId"] = updatedTakeId;
    msg["library"] = updatedLibrary;
    SendMessageToUI(msg.dump());
    SendRiffLibraryStateToUI();
}

void PluginController::HandleExportRiffTakeRequest(const nlohmann::json& payload)
{
    const std::string mode = payload.value("mode", std::string("di")) == "rendered" ? "rendered" : "di";
    auto sendFailure = [this, mode](const std::string& message, bool canceled = false) {
        SendMessageToUI(
            nlohmann::json{{"type", "riffExportFailed"}, {"mode", mode}, {"message", message}, {"canceled", canceled}}
                .dump());
    };

    const std::string takeId = payload.value("takeId", std::string{});

    if (takeId.empty())
    {
        sendFailure(Tr("engine.missingTakeid"));
        return;
    }

    const auto take = FindRiffTakeById(takeId);

    if (!take)
    {
        sendFailure(Tr("engine.takeNotFound"));
        return;
    }

    const auto filePath = util::PathFromUtf8(take->value("filePath", std::string{}));

    if (filePath.empty() || !std::filesystem::exists(filePath))
    {
        sendFailure(Tr("engine.takeWavFileIsMissing"));
        return;
    }

    const RiffTrimRange savedTrim = ReadTakeTrimRange(*take);
    const RiffTrimRange trimRange = (payload.contains("startRatio") || payload.contains("endRatio"))
                                        ? NormalizeRiffTrimRange(payload.value("startRatio", savedTrim.startRatio),
                                                                 payload.value("endRatio", savedTrim.endRatio))
                                        : savedTrim;

    const std::string riffTitle = take->value("title", std::string("riff"));
    const std::string safeTitle = util::SanitizeFilename(riffTitle.empty() ? "riff" : riffTitle);

    double renderSampleRate = 0.0;
    std::string suggestedName = payload.value("suggestedName", std::string{});

    if (mode == "rendered")
    {
        std::string sampleRateError;
        renderSampleRate = ResolveDemoRenderSampleRate(payload, mHost.GetSampleRate(), sampleRateError);

        if (renderSampleRate <= 0.0)
        {
            sendFailure(sampleRateError.empty() ? Tr("engine.renderSampleRateIsInvalid") : sampleRateError);
            return;
        }

        if (suggestedName.empty())
        {
            const std::string presetName =
                mActivePreset && !mActivePreset->name.empty() ? mActivePreset->name : "preset";
            suggestedName = util::SanitizeFilename(presetName) + "-" + safeTitle + ".wav";
        }

        suggestedName = BuildDemoRenderSuggestedFilename(suggestedName, renderSampleRate);
    }
    else if (suggestedName.empty())
    {
        suggestedName = safeTitle + "-di.wav";
    }

    const std::string dialogTitle = mode == "rendered" ? Tr("engine.exportRenderedRiff") : Tr("engine.exportRiffDi");
    mHost.SaveFileAsync(
        BrowseFileType::AudioFile, dialogTitle, suggestedName,
        [this, mode, filePath, takeId, riffTitle, trimRange, renderSampleRate,
         sendFailure](const BrowseFileResult& result) {
            if (!result.success || result.path.empty())
            {
                sendFailure(Tr("engine.exportCancelled"), true);
                return;
            }

            const auto bytes = util::ReadFileBytes(filePath);

            if (bytes.empty())
            {
                sendFailure(Tr("engine.takeWavFileCouldNot"));
                return;
            }

            if (mode == "di")
            {
                auto decoded = util::DecodeAudioBytes(bytes);

                if (!decoded || decoded->channelSamples.empty() || decoded->channelSamples.front().empty())
                {
                    sendFailure(Tr("engine.unableToDecodeTakeWav"));
                    return;
                }

                // Fold legacy one-sided mono captures onto both channels of the exported DI WAV.
                util::CollapseMonoStereoWav(*decoded);

                const std::size_t totalFrames = decoded->channelSamples.front().size();
                const auto [startFrame, endFrame] = ResolveRiffTrimFrames(totalFrames, trimRange);
                const std::size_t outFrames = endFrame - startFrame;
                const std::size_t rightIdx = decoded->channelSamples.size() > 1 ? 1u : 0u;
                std::vector<float> left(outFrames, 0.0f);
                std::vector<float> right(outFrames, 0.0f);

                for (std::size_t i = 0; i < outFrames; ++i)
                {
                    left[i] = static_cast<float>(std::clamp(decoded->channelSamples[0][startFrame + i], -1.0, 1.0));
                    right[i] =
                        static_cast<float>(std::clamp(decoded->channelSamples[rightIdx][startFrame + i], -1.0, 1.0));
                }

                const double outRate = decoded->sampleRate > 0.0 ? decoded->sampleRate : mHost.GetSampleRate();

                if (outRate <= 0.0 ||
                    !util::WriteStereo16BitWav(result.path, left, right, static_cast<int>(std::llround(outRate))))
                {
                    sendFailure(Tr("engine.failedToWriteDiWav"));
                    return;
                }

                SendMessageToUI(nlohmann::json{
                    {"type", "riffExported"},
                    {"mode", "di"},
                    {"path", util::PathToUtf8(result.path)},
                    {"sampleRate",
                     outRate}}.dump());
                AppendSessionLog("Riff DI exported (" + std::to_string(static_cast<int>(std::llround(outRate))) +
                                 " Hz): " + util::PathToUtf8(result.path));
                return;
            }

            if (mSignalTest->IsActive())
            {
                sendFailure(Tr("engine.signalPathTestIsCurrently"));
                return;
            }

            const double restoreSampleRate = mHost.GetSampleRate();

            if (restoreSampleRate <= 0.0)
            {
                sendFailure(Tr("engine.audioDeviceSampleRateIs"));
                return;
            }

            const int hostBlockSize = std::max(1, mHost.GetBlockSize());
            std::string error;
            auto prepared = PrepareOfflineRenderBuffer(bytes, renderSampleRate, takeId, riffTitle, error, trimRange);

            if (!prepared)
            {
                sendFailure(error.empty() ? Tr("engine.unableToPrepareRiffTake") : error);
                return;
            }

            if (mDemoPreview)
            {
                mDemoPreview->StopPreview();
            }

            {
                std::lock_guard<std::mutex> lock(mDSPMutex);
                DeactivateRiffGuidance(true);
            }

            std::vector<float> renderedLeft;
            std::vector<float> renderedRight;

            if (!RenderBufferThroughMixer(mPresetMixer, mDSPMutex, *prepared, hostBlockSize, restoreSampleRate,
                                          hostBlockSize, GetEffectiveTempoBpm(), renderedLeft, renderedRight))
            {
                sendFailure(Tr("engine.failedToRenderRiffAudio"));
                return;
            }

            if (!util::WriteStereo16BitWav(result.path, renderedLeft, renderedRight,
                                           static_cast<int>(std::llround(renderSampleRate))))
            {
                sendFailure(Tr("engine.failedToWriteRenderedWav"));
                return;
            }

            SendMessageToUI(nlohmann::json{{"type", "riffExported"},
                                           {"mode", "rendered"},
                                           {"path", util::PathToUtf8(result.path)},
                                           {"sampleRate", renderSampleRate}}
                                .dump());
            AppendSessionLog("Riff rendered (" + std::to_string(static_cast<int>(std::llround(renderSampleRate))) +
                             " Hz): " + util::PathToUtf8(result.path));
        });
}
} // namespace guitarfx
