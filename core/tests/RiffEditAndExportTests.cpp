/**
 * @file RiffEditAndExportTests.cpp
 * @brief Verifies non-destructive riff editing (metadata, timing, start/end trim bounds),
 *        clean capture isolation when loading a take for edit, and DI / rendered WAV export.
 */

#include "PluginController.h"
#include "dsp/effects/BuiltinEffects.h"
#include "util/AudioDecoder.h"
#include "util/Base64.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"
#include "util/Wav.h"

#include "MessageThreadTestHost.h"

#include <nlohmann/json.hpp>

#include <chrono>
#include <cmath>
#include <filesystem>
#include <iostream>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace fs = std::filesystem;
using namespace guitarfx;

namespace
{
constexpr double kSampleRate = 48000.0;
constexpr double kPi = 3.14159265358979323846;

bool Check(bool condition, const std::string& what)
{
    std::cout << (condition ? "[PASS] " : "[FAIL] ") << what << "\n";
    return condition;
}

class RiffTestHost : public test::PumpedTestHost
{
  public:
    using test::PumpedTestHost::PumpedTestHost;

    fs::path nextSavePath;
    bool nextSaveSuccess = true;
    std::string lastSaveSuggestedName;

    void SaveFileAsync(BrowseFileType, const std::string&, const std::string& suggestedName,
                       std::function<void(const BrowseFileResult&)> callback) override
    {
        lastSaveSuggestedName = suggestedName;
        BrowseFileResult res;
        res.success = nextSaveSuccess;
        res.path = nextSavePath;

        if (callback)
        {
            callback(res);
        }
    }

    void SendMessageToUI(const std::string& message) override
    {
        const auto parsed = nlohmann::json::parse(message, nullptr, false);

        if (!parsed.is_object())
        {
            return;
        }

        const std::lock_guard<std::mutex> lock(mMutex);
        mMessages.push_back(parsed);
    }

    std::vector<nlohmann::json> TakeMessages()
    {
        const std::lock_guard<std::mutex> lock(mMutex);
        std::vector<nlohmann::json> out;
        out.swap(mMessages);
        return out;
    }

    std::optional<nlohmann::json> FindLast(const std::string& type)
    {
        const std::lock_guard<std::mutex> lock(mMutex);

        for (auto it = mMessages.rbegin(); it != mMessages.rend(); ++it)
        {
            if (it->value("type", std::string{}) == type)
            {
                return *it;
            }
        }

        return std::nullopt;
    }

  private:
    std::mutex mMutex;
    std::vector<nlohmann::json> mMessages;
};

std::vector<std::uint8_t> MakeTestWav(std::size_t frames, double sampleRate)
{
    std::vector<float> left(frames, 0.0f);
    std::vector<float> right(frames, 0.0f);

    for (std::size_t i = 0; i < frames; ++i)
    {
        const double t = static_cast<double>(i) / sampleRate;
        const float val = static_cast<float>(0.4 * std::sin(2.0 * kPi * 220.0 * t));
        left[i] = val;
        right[i] = val;
    }

    return util::EncodeStereo16BitWav(left, right, static_cast<int>(std::llround(sampleRate)));
}
} // namespace

int main()
{
    const auto stamp = std::chrono::steady_clock::now().time_since_epoch().count();
    const fs::path sandbox = fs::temp_directory_path() / ("guitarfx-riff-edit-test-" + std::to_string(stamp));
    std::error_code initEc;
    fs::remove_all(sandbox, initEc);
    fs::create_directories(sandbox, initEc);
    test::SetSettingsEnvRoot(sandbox);
    RegisterAllEffects();

    RiffTestHost host(sandbox, std::this_thread::get_id(), kSampleRate, 256);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(kSampleRate, 256);
    host.Pump();
    host.TakeMessages();

    // 1. Import a 2-second WAV (96000 frames @ 48 kHz) and save it with non-destructive trim bounds.
    const std::size_t kTotalFrames = 96000;
    const auto wavBytes = MakeTestWav(kTotalFrames, kSampleRate);
    controller.HandleUIMessage(nlohmann::json{{"type", "importRiffWav"},
                                              {"data", util::EncodeBase64(wavBytes)},
                                              {"fileName", "verse.wav"},
                                              {"tempoBpm", 120.0},
                                              {"timeSigNum", 4},
                                              {"timeSigDen", 4}}
                                   .dump());

    controller.HandleUIMessage(nlohmann::json{{"type", "saveRiffTake"},
                                              {"title", "Verse Riff"},
                                              {"categories", nlohmann::json::array({"rock"})},
                                              {"tags", nlohmann::json::array({"drop d"})},
                                              {"notes", "Initial notes"},
                                              {"favorite", false},
                                              {"tempoBpm", 120.0},
                                              {"timeSigNum", 4},
                                              {"timeSigDen", 4},
                                              {"bars", 1},
                                              {"trimStartRatio", 0.25},
                                              {"trimEndRatio", 0.75}}
                                   .dump());

    const auto savedMsg = host.FindLast("riffSaved");
    bool ok = true;
    ok &= Check(savedMsg.has_value(), "saveRiffTake emits riffSaved");

    if (!savedMsg)
    {
        return 1;
    }

    const std::string riffId = savedMsg->value("riffId", std::string{});
    const std::string takeId = savedMsg->value("takeId", std::string{});
    const fs::path savedWavPath = util::PathFromUtf8(savedMsg->value("path", std::string{}));

    // Full WAV is preserved on disk even though non-destructive trim was saved.
    const auto savedHeader = util::ProbeWavHeader(savedWavPath);
    ok &= Check(savedHeader.valid && std::abs(savedHeader.durationSec - 2.0) < 0.01,
                "Full WAV (2.0s) is preserved on disk when saved with trim ratios");

    // Check saved library entry has 1 take with non-destructive trim bounds and 1.0s effective duration.
    const auto& initialRiffs = (*savedMsg)["library"]["riffs"];
    ok &= Check(initialRiffs.size() == 1 && initialRiffs[0]["takes"].size() == 1, "Initial riff has exactly 1 take");
    const auto& initialTake = initialRiffs[0]["takes"][0];
    ok &= Check(std::abs(initialTake.value("durationSec", 0.0) - 1.0) < 0.01,
                "Saved take effective durationSec reflects 0.25..0.75 trim (1.0s)");
    ok &= Check(std::abs(initialTake.value("trimStartRatio", 0.0) - 0.25) < 1e-6 &&
                    std::abs(initialTake.value("trimEndRatio", 1.0) - 0.75) < 1e-6,
                "Saved take stores trimStartRatio and trimEndRatio");
    const std::string origPresetId = initialTake.value("presetId", std::string{});
    const std::string origPresetName = initialTake.value("presetName", std::string{});

    // 2. Metadata + timing + trim update in place without duplicating takes or WAV files.
    host.TakeMessages();
    controller.HandleUIMessage(nlohmann::json{{"type", "updateRiff"},
                                              {"riffId", riffId},
                                              {"takeId", takeId},
                                              {"title", "Verse Riff v2"},
                                              {"categories", nlohmann::json::array({"rock", "chorus"})},
                                              {"tags", nlohmann::json::array({"tight", "bridge"})},
                                              {"notes", "Updated notes"},
                                              {"favorite", true},
                                              {"used", true},
                                              {"usedSongTitle", "Track 04"},
                                              {"tempoBpm", 140.0},
                                              {"timeSigNum", 3},
                                              {"timeSigDen", 4},
                                              {"metronomeClickEnabled", false},
                                              {"trimStartRatio", 0.1},
                                              {"trimEndRatio", 0.6}}
                                   .dump());

    const auto updatedMsg = host.FindLast("riffUpdated");
    ok &= Check(updatedMsg.has_value(), "updateRiff emits riffUpdated without requiring loaded capture");
    ok &= Check(!host.FindLast("error").has_value(), "updateRiff emits no error");

    if (updatedMsg)
    {
        const auto& updatedRiff = (*updatedMsg)["library"]["riffs"][0];
        ok &= Check(updatedRiff["takes"].size() == 1, "updateRiff does not append duplicate takes");
        ok &= Check(updatedRiff.value("title", std::string{}) == "Verse Riff v2", "updateRiff updates title");
        ok &= Check(updatedRiff.value("favorite", false) == true, "updateRiff updates favorite");
        ok &= Check(updatedRiff.value("used", false) == true &&
                        updatedRiff.value("usedSongTitle", std::string{}) == "Track 04",
                    "updateRiff updates used and usedSongTitle");
        ok &= Check(updatedRiff["categories"].size() == 2 && updatedRiff["tags"].size() == 2 &&
                        updatedRiff.value("notes", std::string{}) == "Updated notes",
                    "updateRiff preserves and updates categories, tags, notes");

        const auto& updatedTake = updatedRiff["takes"][0];
        ok &= Check(updatedTake.value("id", std::string{}) == takeId, "updateRiff preserves original takeId");
        ok &= Check(updatedTake.value("presetId", std::string{}) == origPresetId &&
                        updatedTake.value("presetName", std::string{}) == origPresetName,
                    "updateRiff preserves original presetId and presetName");
        ok &= Check(std::abs(updatedTake.value("tempoBpm", 0.0) - 140.0) < 1e-6 &&
                        updatedTake.value("timeSigNum", 0) == 3 && updatedTake.value("timeSigDen", 0) == 4 &&
                        updatedTake.value("metronomeClickEnabled", true) == false,
                    "updateRiff updates tempo, time signature, and click flag");
        ok &= Check(std::abs(updatedTake.value("trimStartRatio", 0.0) - 0.1) < 1e-6 &&
                        std::abs(updatedTake.value("trimEndRatio", 1.0) - 0.6) < 1e-6,
                    "updateRiff updates non-destructive trim bounds");
        ok &= Check(std::abs(updatedTake.value("durationSec", 0.0) - 1.0) < 0.02,
                    "updateRiff recomputes trimmed durationSec (0.5 * 2.0s = 1.0s)");
    }

    // 3. loadRiffTakeForEdit returns saved trim bounds & peaks, and does NOT pollute mRiffCapture.
    host.TakeMessages();
    controller.HandleUIMessage(nlohmann::json{{"type", "loadRiffTakeForEdit"}, {"takeId", takeId}}.dump());
    const auto editLoadMsg = host.FindLast("riffCaptureStopped");
    ok &= Check(editLoadMsg.has_value() && editLoadMsg->value("source", std::string{}) == "editLoad",
                "loadRiffTakeForEdit emits riffCaptureStopped with source=editLoad");

    if (editLoadMsg)
    {
        ok &= Check(std::abs(editLoadMsg->value("trimStartRatio", 0.0) - 0.1) < 1e-6 &&
                        std::abs(editLoadMsg->value("trimEndRatio", 1.0) - 0.6) < 1e-6,
                    "loadRiffTakeForEdit includes saved trimStartRatio/trimEndRatio");
        ok &= Check(editLoadMsg->contains("waveformPeaks") && !(*editLoadMsg)["waveformPeaks"].empty(),
                    "loadRiffTakeForEdit returns waveform peaks");
    }

    // Verify mRiffCapture was NOT polluted by loadRiffTakeForEdit.
    host.TakeMessages();
    controller.HandleUIMessage(nlohmann::json{{"type", "saveRiffTake"}, {"title", "Should Fail"}}.dump());
    ok &= Check(host.FindLast("error").has_value() && !host.FindLast("riffSaved").has_value(),
                "loadRiffTakeForEdit does not leak into pending New Riff capture buffer");

    // 4. Export DI honoring explicit unsaved start/end markers (0.25..0.50 -> 0.5s = 24000 frames @ 48 kHz).
    host.TakeMessages();
    host.nextSaveSuccess = true;
    host.nextSavePath = sandbox / "exported-di.wav";
    controller.HandleUIMessage(nlohmann::json{
        {"type", "exportRiffTake"}, {"takeId", takeId}, {"mode", "di"}, {"startRatio", 0.25}, {"endRatio", 0.50}}
                                   .dump());
    const auto diExportMsg = host.FindLast("riffExported");
    ok &= Check(diExportMsg.has_value() && diExportMsg->value("mode", std::string{}) == "di",
                "exportRiffTake (di) emits riffExported");
    const auto diDecoded = util::DecodePcmWav(util::ReadFileBytes(host.nextSavePath));
    ok &= Check(diDecoded.has_value() && diDecoded->channels == 2 &&
                    std::abs(diDecoded->sampleRate - kSampleRate) < 1.0 && diDecoded->channelSamples[0].size() == 24000,
                "Exported DI WAV is 2ch 48kHz and matches exact 0.25..0.50 trimmed frame count (24000)");

    // 5. Export Rendered at 44100 Hz honoring trim bounds.
    host.TakeMessages();
    host.nextSaveSuccess = true;
    host.nextSavePath = sandbox / "exported-rendered.wav";
    controller.HandleUIMessage(nlohmann::json{{"type", "exportRiffTake"},
                                              {"takeId", takeId},
                                              {"mode", "rendered"},
                                              {"startRatio", 0.25},
                                              {"endRatio", 0.50},
                                              {"renderSampleRate", 44100}}
                                   .dump());
    const auto renderedExportMsg = host.FindLast("riffExported");
    ok &= Check(renderedExportMsg.has_value() && renderedExportMsg->value("mode", std::string{}) == "rendered",
                "exportRiffTake (rendered) emits riffExported");
    const auto renderedDecoded = util::DecodePcmWav(util::ReadFileBytes(host.nextSavePath));
    ok &=
        Check(renderedDecoded.has_value() && renderedDecoded->channels == 2 &&
                  std::abs(renderedDecoded->sampleRate - 44100.0) < 1.0 && !renderedDecoded->channelSamples[0].empty(),
              "Exported rendered WAV is 2ch 44.1kHz with non-empty audio");

    // 6. Export cancel emits riffExportFailed with canceled=true.
    host.TakeMessages();
    host.nextSaveSuccess = false;
    controller.HandleUIMessage(nlohmann::json{{"type", "exportRiffTake"}, {"takeId", takeId}, {"mode", "di"}}.dump());
    const auto cancelMsg = host.FindLast("riffExportFailed");
    ok &= Check(cancelMsg.has_value() && cancelMsg->value("canceled", false) == true,
                "Cancelled export emits riffExportFailed with canceled=true");

    // 7. Reset trim bounds to 0..1 restores full duration and removes trim fields.
    host.TakeMessages();
    controller.HandleUIMessage(nlohmann::json{
        {"type", "updateRiff"}, {"riffId", riffId}, {"takeId", takeId}, {"trimStartRatio", 0.0}, {"trimEndRatio", 1.0}}
                                   .dump());
    const auto resetMsg = host.FindLast("riffUpdated");

    if (resetMsg)
    {
        const auto& takeAfterReset = (*resetMsg)["library"]["riffs"][0]["takes"][0];
        ok &= Check(!takeAfterReset.contains("trimStartRatio") && !takeAfterReset.contains("trimEndRatio") &&
                        std::abs(takeAfterReset.value("durationSec", 0.0) - 2.0) < 0.02,
                    "Resetting trim bounds to 0..1 restores full 2.0s duration and clears trim fields");
    }
    else
    {
        ok &= Check(false, "Reset trim emitted riffUpdated");
    }

    // 8. Unit checks for util::CollapseMonoStereoWav / util::FoldSilentStereoChannel.
    {
        const std::size_t n = 4800;
        // 8a. Legacy one-sided mono recording (left = -84 dBFS interface noise floor, right = guitar).
        util::DecodedWav oneSided;
        oneSided.sampleRate = kSampleRate;
        oneSided.channels = 2;
        oneSided.bitsPerSample = 16;
        oneSided.channelSamples.resize(2, std::vector<double>(n, 0.0));

        for (std::size_t i = 0; i < n; ++i)
        {
            const double t = static_cast<double>(i) / kSampleRate;
            oneSided.channelSamples[0][i] = (i % 2 == 0) ? 0.00006 : -0.00006;
            oneSided.channelSamples[1][i] = 0.37 * std::sin(2.0 * kPi * 220.0 * t);
        }

        const bool collapsedOneSided = util::CollapseMonoStereoWav(oneSided);
        double peakOneSided = 0.0;

        for (double s : oneSided.channelSamples[0])
        {
            peakOneSided = std::max(peakOneSided, std::abs(s));
        }

        ok &= Check(collapsedOneSided && oneSided.channels == 1 && oneSided.channelSamples.size() == 1 &&
                        peakOneSided > 0.35,
                    "CollapseMonoStereoWav collapses right-only mono WAV with left noise floor to 1ch active signal");

        // 8b. Analog crosstalk mono recording (left = guitar DI, right = -28 dB correlated bleed).
        util::DecodedWav crosstalk;
        crosstalk.sampleRate = kSampleRate;
        crosstalk.channels = 2;
        crosstalk.bitsPerSample = 16;
        crosstalk.channelSamples.resize(2, std::vector<double>(n, 0.0));

        for (std::size_t i = 0; i < n; ++i)
        {
            const double t = static_cast<double>(i) / kSampleRate;
            const double sig = 0.25 * std::sin(2.0 * kPi * 196.0 * t);
            crosstalk.channelSamples[0][i] = sig;
            crosstalk.channelSamples[1][i] = 0.04 * sig;
        }

        const bool collapsedCrosstalk = util::CollapseMonoStereoWav(crosstalk);
        double peakCrosstalk = 0.0;

        for (double s : crosstalk.channelSamples[0])
        {
            peakCrosstalk = std::max(peakCrosstalk, std::abs(s));
        }

        ok &= Check(collapsedCrosstalk && crosstalk.channels == 1 && peakCrosstalk > 0.23,
                    "CollapseMonoStereoWav collapses correlated -28 dB crosstalk mono WAV to active channel");

        // 8c. Genuine stereo recording (distinct L and R) must NOT be collapsed.
        util::DecodedWav genuineStereo;
        genuineStereo.sampleRate = kSampleRate;
        genuineStereo.channels = 2;
        genuineStereo.bitsPerSample = 16;
        genuineStereo.channelSamples.resize(2, std::vector<double>(n, 0.0));

        for (std::size_t i = 0; i < n; ++i)
        {
            const double t = static_cast<double>(i) / kSampleRate;
            genuineStereo.channelSamples[0][i] = 0.6 * std::sin(2.0 * kPi * 220.0 * t);
            genuineStereo.channelSamples[1][i] = 0.35 * std::sin(2.0 * kPi * 330.0 * t);
        }

        const bool collapsedStereo = util::CollapseMonoStereoWav(genuineStereo);
        ok &= Check(!collapsedStereo && genuineStereo.channels == 2 && genuineStereo.channelSamples.size() == 2,
                    "CollapseMonoStereoWav preserves genuine stereo recordings untouched");

        // 8d. FoldSilentStereoChannel copies active channel onto silent channel for live float buffers.
        std::vector<float> fL(n, 0.0f);
        std::vector<float> fR(n, 0.0f);

        for (std::size_t i = 0; i < n; ++i)
        {
            const double t = static_cast<double>(i) / kSampleRate;
            fL[i] = (i % 2 == 0) ? 0.00006f : -0.00006f;
            fR[i] = static_cast<float>(0.4 * std::sin(2.0 * kPi * 220.0 * t));
        }

        const bool foldedFloat = util::FoldSilentStereoChannel(fL, fR);
        float maxDiffFloat = 0.0f;
        float peakFloatL = 0.0f;

        for (std::size_t i = 0; i < n; ++i)
        {
            maxDiffFloat = std::max(maxDiffFloat, std::abs(fL[i] - fR[i]));
            peakFloatL = std::max(peakFloatL, std::abs(fL[i]));
        }

        ok &= Check(foldedFloat && peakFloatL > 0.38f && maxDiffFloat < 1.0e-6f,
                    "FoldSilentStereoChannel balances one-sided float stereo capture");
    }

    // 9. End-to-end legacy one-sided WAV on disk (simulating pre-fix mono take like Message In A Bottle):
    //    preview, DI export, and rendered export must all play/output balanced on both channels.
    {
        const std::size_t legacyFrames = 24000;
        std::vector<float> legacyL(legacyFrames, 0.0f);
        std::vector<float> legacyR(legacyFrames, 0.0f);

        for (std::size_t i = 0; i < legacyFrames; ++i)
        {
            const double t = static_cast<double>(i) / kSampleRate;
            legacyL[i] = (i % 2 == 0) ? 0.00006f : -0.00006f; // -84 dBFS noise floor on unplugged L
            legacyR[i] = static_cast<float>(0.4 * std::sin(2.0 * kPi * 220.0 * t));
        }

        ok &= Check(util::WriteStereo16BitWav(savedWavPath, legacyL, legacyR, static_cast<int>(kSampleRate)),
                    "Wrote legacy right-only stereo WAV on disk");

        // 9a. Preview playback produces balanced audible signal on both L and R outputs.
        host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "previewRiffTake"}, {"takeId", takeId}, {"enableGuidance", false}, {"repeat", true}}
                .dump());
        ok &= Check(host.FindLast("previewStarted").has_value(), "Legacy one-sided take previewStarted emitted");
        ok &= Check(!controller.GetMixer().IsStereoDemoOverride(),
                    "Legacy one-sided take preview does not force stereo demo override");

        float previewPeakL = 0.0f;
        float previewPeakR = 0.0f;
        std::vector<float> inL(256, 0.0f);
        std::vector<float> inR(256, 0.0f);
        std::vector<float> outL(256, 0.0f);
        std::vector<float> outR(256, 0.0f);
        float* inPtrs[2] = {inL.data(), inR.data()};
        float* outPtrs[2] = {outL.data(), outR.data()};

        for (int b = 0; b < 40; ++b)
        {
            std::fill(inL.begin(), inL.end(), 0.0f);
            std::fill(inR.begin(), inR.end(), 0.0f);
            std::fill(outL.begin(), outL.end(), 0.0f);
            std::fill(outR.begin(), outR.end(), 0.0f);
            controller.ProcessAudio(inPtrs, outPtrs, 256);

            for (int i = 0; i < 256; ++i)
            {
                previewPeakL = std::max(previewPeakL, std::abs(outL[static_cast<std::size_t>(i)]));
                previewPeakR = std::max(previewPeakR, std::abs(outR[static_cast<std::size_t>(i)]));
            }
        }

        controller.HandleUIMessage(nlohmann::json{{"type", "stopPreview"}}.dump());
        const float previewRatio = std::max(previewPeakL, previewPeakR) > 0.0f
                                       ? std::min(previewPeakL, previewPeakR) / std::max(previewPeakL, previewPeakR)
                                       : 0.0f;
        ok &= Check(previewPeakL > 0.05f && previewPeakR > 0.05f && previewRatio > 0.7f,
                    "Legacy one-sided take previews balanced on both L and R channels");

        // 9b. DI export balances both channels instead of preserving the silent left channel.
        host.TakeMessages();
        host.nextSaveSuccess = true;
        host.nextSavePath = sandbox / "legacy-exported-di.wav";
        controller.HandleUIMessage(
            nlohmann::json{{"type", "exportRiffTake"}, {"takeId", takeId}, {"mode", "di"}}.dump());
        const auto legacyDi = util::DecodePcmWav(util::ReadFileBytes(host.nextSavePath));
        double diPeakL = 0.0;
        double diPeakR = 0.0;

        if (legacyDi && legacyDi->channelSamples.size() >= 2)
        {
            for (double s : legacyDi->channelSamples[0])
            {
                diPeakL = std::max(diPeakL, std::abs(s));
            }

            for (double s : legacyDi->channelSamples[1])
            {
                diPeakR = std::max(diPeakR, std::abs(s));
            }
        }

        ok &= Check(diPeakL > 0.35 && diPeakR > 0.35 && std::abs(diPeakL - diPeakR) < 0.01,
                    "Legacy one-sided take DI export produces balanced L and R");

        // 9c. Rendered export produces balanced audio on both channels.
        host.TakeMessages();
        host.nextSaveSuccess = true;
        host.nextSavePath = sandbox / "legacy-exported-rendered.wav";
        controller.HandleUIMessage(
            nlohmann::json{{"type", "exportRiffTake"}, {"takeId", takeId}, {"mode", "rendered"}}.dump());
        const auto legacyRendered = util::DecodePcmWav(util::ReadFileBytes(host.nextSavePath));
        double renPeakL = 0.0;
        double renPeakR = 0.0;

        if (legacyRendered && legacyRendered->channelSamples.size() >= 2)
        {
            for (double s : legacyRendered->channelSamples[0])
            {
                renPeakL = std::max(renPeakL, std::abs(s));
            }

            for (double s : legacyRendered->channelSamples[1])
            {
                renPeakR = std::max(renPeakR, std::abs(s));
            }
        }

        const double renRatio =
            std::max(renPeakL, renPeakR) > 0.0 ? std::min(renPeakL, renPeakR) / std::max(renPeakL, renPeakR) : 0.0;
        ok &= Check(renPeakL > 0.05 && renPeakR > 0.05 && renRatio > 0.7,
                    "Legacy one-sided take rendered export produces balanced L and R");

        // 9d. Genuine stereo take on disk keeps L and R distinct on DI export.
        std::vector<float> stL(legacyFrames, 0.0f);
        std::vector<float> stR(legacyFrames, 0.0f);

        for (std::size_t i = 0; i < legacyFrames; ++i)
        {
            const double t = static_cast<double>(i) / kSampleRate;
            stL[i] = static_cast<float>(0.6 * std::sin(2.0 * kPi * 220.0 * t));
            stR[i] = static_cast<float>(0.35 * std::sin(2.0 * kPi * 330.0 * t));
        }

        ok &= Check(util::WriteStereo16BitWav(savedWavPath, stL, stR, static_cast<int>(kSampleRate)),
                    "Wrote genuine stereo WAV on disk");
        host.TakeMessages();
        host.nextSaveSuccess = true;
        host.nextSavePath = sandbox / "stereo-exported-di.wav";
        controller.HandleUIMessage(
            nlohmann::json{{"type", "exportRiffTake"}, {"takeId", takeId}, {"mode", "di"}}.dump());
        const auto stereoDi = util::DecodePcmWav(util::ReadFileBytes(host.nextSavePath));
        double stPeakL = 0.0;
        double stPeakR = 0.0;

        if (stereoDi && stereoDi->channelSamples.size() >= 2)
        {
            for (double s : stereoDi->channelSamples[0])
            {
                stPeakL = std::max(stPeakL, std::abs(s));
            }

            for (double s : stereoDi->channelSamples[1])
            {
                stPeakR = std::max(stPeakR, std::abs(s));
            }
        }

        ok &= Check(std::abs(stPeakL - 0.6) < 0.02 && std::abs(stPeakR - 0.35) < 0.02,
                    "Genuine stereo take DI export preserves distinct L and R channels");

        // 9e. Genuine stereo take preview enables stereo demo override so true stereo passes through.
        host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "previewRiffTake"}, {"takeId", takeId}, {"enableGuidance", false}, {"repeat", true}}
                .dump());
        ok &= Check(controller.GetMixer().IsStereoDemoOverride(),
                    "Genuine stereo take preview enables stereo demo override");
        controller.HandleUIMessage(nlohmann::json{{"type", "stopPreview"}}.dump());
    }

    // 10. Optional stored preset per riff take & optional useRiffPreset playback (Riff Library vs Demo Audio).
    {
        const auto readPresetId = [](const std::optional<nlohmann::json>& msg) -> std::string {
            if (!msg || !msg->contains("preset") || !(*msg)["preset"].is_object())
            {
                return {};
            }

            return (*msg)["preset"].value("id", std::string{});
        };

        // Save two distinct user presets in the sandbox so LoadPresetById resolves them cleanly.
        host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "savePreset"}, {"name", "Riff Preset A"}, {"saveMode", "save-as"}}.dump());
        const std::string presetAId = readPresetId(host.FindLast("presetSaved"));
        ok &= Check(!presetAId.empty(), "Created sandbox Preset A for riff preset tests");

        host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "savePreset"}, {"name", "Riff Preset B"}, {"saveMode", "save-as"}}.dump());
        const std::string presetBId = readPresetId(host.FindLast("presetSaved"));
        ok &= Check(!presetBId.empty() && presetBId != presetAId, "Created distinct sandbox Preset B");

        // Switch active preset back to Preset A.
        host.TakeMessages();
        controller.HandleUIMessage(nlohmann::json{{"type", "loadPreset"}, {"presetId", presetAId}}.dump());
        ok &= Check(readPresetId(host.FindLast("presetLoaded")) == presetAId,
                    "Active preset is Preset A before riff preset update");

        // 10a. Update riff take to store Preset B (selecting a different preset than active).
        host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "updateRiff"}, {"riffId", riffId}, {"takeId", takeId}, {"presetId", presetBId}}
                .dump());
        const auto presetUpdatedMsg = host.FindLast("riffUpdated");
        const auto& takeWithPresetB = (*presetUpdatedMsg)["library"]["riffs"][0]["takes"][0];
        ok &= Check(presetUpdatedMsg.has_value() && takeWithPresetB.value("presetId", std::string{}) == presetBId &&
                        takeWithPresetB.value("presetName", std::string{}) == "Riff Preset B",
                    "updateRiff stores selected presetId and resolves presetName");

        // 10b. Demo Audio playback (useRiffPreset omitted / false) MUST NOT switch away from Preset A.
        host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "previewRiffTake"}, {"takeId", takeId}, {"enableGuidance", false}}.dump());
        ok &= Check(!host.FindLast("presetLoaded").has_value(),
                    "previewRiffTake without useRiffPreset (Demo Audio) leaves active preset unchanged");
        controller.HandleUIMessage(nlohmann::json{{"type", "stopPreview"}}.dump());

        // 10c. Riff Library playback with useRiffPreset=true switches to the riff's stored Preset B.
        host.TakeMessages();
        controller.HandleUIMessage(nlohmann::json{
            {"type", "previewRiffTake"},
            {"takeId", takeId},
            {"enableGuidance", false},
            {"useRiffPreset", true}}.dump());
        ok &= Check(readPresetId(host.FindLast("presetLoaded")) == presetBId,
                    "previewRiffTake with useRiffPreset=true loads the riff's stored preset");
        controller.HandleUIMessage(nlohmann::json{{"type", "stopPreview"}}.dump());

        // 10d. Clearing presetId via updateRiff (presetId="") removes presetId and presetName.
        host.TakeMessages();
        controller.HandleUIMessage(
            nlohmann::json{{"type", "updateRiff"}, {"riffId", riffId}, {"takeId", takeId}, {"presetId", ""}}.dump());
        const auto clearedMsg = host.FindLast("riffUpdated");
        const auto& takeCleared = (*clearedMsg)["library"]["riffs"][0]["takes"][0];
        ok &= Check(clearedMsg.has_value() && !takeCleared.contains("presetId") && !takeCleared.contains("presetName"),
                    "updateRiff with empty presetId clears stored presetId and presetName");

        // 10e. Importing & saving a new take with empty presetId stores no preset.
        host.TakeMessages();
        controller.HandleUIMessage(nlohmann::json{{"type", "importRiffWav"},
                                                  {"data", util::EncodeBase64(wavBytes)},
                                                  {"fileName", "nopreset.wav"},
                                                  {"tempoBpm", 120.0},
                                                  {"timeSigNum", 4},
                                                  {"timeSigDen", 4}}
                                       .dump());
        controller.HandleUIMessage(nlohmann::json{{"type", "saveRiffTake"},
                                                  {"title", "No Preset Riff"},
                                                  {"categories", nlohmann::json::array()},
                                                  {"tags", nlohmann::json::array()},
                                                  {"presetId", ""}}
                                       .dump());
        const auto savedNoPreset = host.FindLast("riffSaved");
        const auto& noPresetRiffs = (*savedNoPreset)["library"]["riffs"];
        const auto& noPresetTake = noPresetRiffs.back()["takes"][0];
        ok &= Check(savedNoPreset.has_value() && !noPresetTake.contains("presetId") &&
                        !noPresetTake.contains("presetName"),
                    "saveRiffTake with empty presetId stores no presetId/presetName");
    }

    std::error_code ec;
    fs::remove_all(sandbox, ec);
    return ok ? 0 : 1;
}
