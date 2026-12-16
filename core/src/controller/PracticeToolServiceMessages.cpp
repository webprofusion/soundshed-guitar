/**
 * PracticeToolServiceMessages.cpp - the Practice Tool's UI messages.
 *
 * The Jam panel's backing-track player is this service's alone, so it answers its own
 * messages: RegisterMessageHandlers() puts each one in the dispatcher's registry. They
 * used to be twelve PluginController::Handle* methods that only parsed the payload and
 * called the service.
 */

#include "controller/PracticeToolService.h"

#include "MessageHandlerRegistry.h"
#include "util/Base64.h"
#include "util/PathEncoding.h"
#include "i18n/Strings.h"

namespace guitarfx
{
namespace
{
// Each fader sends its own field name ("ratio", "gain", ...); a generic
// "value" is accepted as a fallback so one slider binding can drive any of
// them. Ignores a present-but-non-numeric field rather than throwing.
double PracticeToolNumberField(const nlohmann::json& payload, const char* key, double fallback)
{
    for (const char* candidate : {key, "value"})
    {
        const auto it = payload.find(candidate);

        if (it != payload.end() && it->is_number())
        {
            return it->get<double>();
        }
    }

    return fallback;
}
} // namespace

void PracticeToolService::HandleLoadFileRequest(const nlohmann::json& payload)
{
    const std::string path = payload.value("path", "");

    if (path.empty())
    {
        mReportError(Tr("engine.unableToLoadAudioFile"), Tr("engine.noFilePathProvided"));
        return;
    }

    LoadFile(path);
}

void PracticeToolService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("browsePracticeToolFile", [this](const nlohmann::json&) {
        mHost.BrowseFileAsync(BrowseFileType::AudioFile, Tr("engine.selectBackingTrack"),
                              [this](const BrowseFileResult& result) {
                                  if (!result.success)
                                  {
                                      return;
                                  }

                                  nlohmann::json payload;
                                  payload["path"] = util::PathToUtf8(result.path);
                                  HandleLoadFileRequest(payload);
                              });
    });

    registry.Register("loadPracticeToolFile",
                      [this](const nlohmann::json& payload) { HandleLoadFileRequest(payload); });

    // WebView2 is standard Chromium — a dropped File's real filesystem path is
    // never available to JS (that's an Electron-only extension), so a file
    // dropped on the waveform is sent here as base64 bytes instead of a path
    // (see the "Dropped-file paths" note in .github/copilot-instructions.md).
    registry.Register("loadPracticeToolFileData", [this](const nlohmann::json& payload) {
        const std::string fileName = payload.value("fileName", "");
        const std::string dataEncoded = payload.value("data", "");

        if (dataEncoded.empty())
        {
            mReportError(Tr("engine.unableToLoadAudioFile"), Tr("engine.droppedFilePayloadDidNot"));
            return;
        }

        const auto decodedBytes = util::DecodeBase64(dataEncoded);

        if (decodedBytes.empty())
        {
            mReportError(Tr("engine.unableToLoadAudioFile"), Tr("engine.unableToDecodeDroppedFile"));
            return;
        }

        LoadFileFromBytes(decodedBytes, fileName.empty() ? "Dropped file" : fileName);
    });

    registry.Register("setPracticeToolTransport", [this](const nlohmann::json& payload) {
        const std::string action = payload.value("action", "");

        if (action == "play")
        {
            Play();
        }
        else if (action == "pause")
        {
            Pause();
        }
        else if (action == "stop")
        {
            Stop();
        }
    });

    registry.Register("seekPracticeToolFile",
                      [this](const nlohmann::json& payload) { SeekSeconds(payload.value("seconds", 0.0)); });

    registry.Register("setPracticeToolSpeed", [this](const nlohmann::json& payload) {
        SetSpeed(PracticeToolNumberField(payload, "ratio", 1.0));
    });

    registry.Register("setPracticeToolPitch", [this](const nlohmann::json& payload) {
        SetPitchSemitones(PracticeToolNumberField(payload, "semitones", 0.0));
    });

    registry.Register("setPracticeToolGain", [this](const nlohmann::json& payload) {
        SetGain(PracticeToolNumberField(payload, "gain", 1.0));
    });

    registry.Register("setPracticeToolBalance", [this](const nlohmann::json& payload) {
        SetBalance(PracticeToolNumberField(payload, "balance", 0.0));
    });

    registry.Register("setPracticeToolLoopRegion", [this](const nlohmann::json& payload) {
        if (payload.is_null() || !payload.contains("startSec") || !payload.contains("endSec"))
        {
            ClearLoopRegion();
            return;
        }

        SetLoopRegion(payload.value("startSec", 0.0), payload.value("endSec", 0.0), payload.value("restart", false));
    });

    registry.Register("setPracticeToolLooping",
                      [this](const nlohmann::json& payload) { SetLoopingEnabled(payload.value("enabled", false)); });

    // Both fields are optional and applied independently, so the UI can send just
    // the toggle, just the band it is dragging, or the whole block when restoring
    // a saved project — one message shape for all three rather than a per-band
    // message type each. Unknown parameter names are ignored by the effect.
    registry.Register("setPracticeToolEq", [this](const nlohmann::json& payload) {
        if (payload.contains("params") && payload["params"].is_object())
        {
            for (const auto& [key, value] : payload["params"].items())
            {
                if (!key.empty() && value.is_number())
                {
                    SetEqParam(key, value.get<double>());
                }
            }
        }

        if (payload.contains("enabled") && payload["enabled"].is_boolean())
        {
            // After the params, so switching on never briefly runs the previous
            // curve: a payload carrying both is one atomic-looking change.
            SetEqEnabled(payload["enabled"].get<bool>());
        }
    });

    registry.Register("separatePracticeToolStems", [this](const nlohmann::json&) { StartStemSeparation(); });

    registry.Register("cancelPracticeToolStems", [this](const nlohmann::json&) { CancelStemSeparation(); });

    registry.Register("setPracticeToolStem", [this](const nlohmann::json& payload) {
        const std::string stemKey = payload.value("stem", "");
        const int idx = StemIndexFromKey(stemKey);

        if (idx < 0)
        {
            return;
        }

        std::optional<float> gain;

        if (payload.contains("gain") && payload["gain"].is_number())
        {
            gain = static_cast<float>(payload["gain"].get<double>());
        }

        std::optional<bool> muted;

        if (payload.contains("muted") && payload["muted"].is_boolean())
        {
            muted = payload["muted"].get<bool>();
        }

        std::optional<bool> solo;

        if (payload.contains("solo") && payload["solo"].is_boolean())
        {
            solo = payload["solo"].get<bool>();
        }

        SetStemMix(idx, gain, muted, solo);
    });

    registry.Register("resetPracticeToolStems", [this](const nlohmann::json&) { ResetStemMix(); });

    registry.Register("setPracticeToolSmartMetronome", [this](const nlohmann::json& payload) {
        if (payload.value("reanalyze", false))
        {
            ReanalyzeBeatGrid();
            return;
        }

        std::optional<double> bpm;

        if (payload.contains("bpm") && payload["bpm"].is_number())
        {
            bpm = payload["bpm"].get<double>();
        }
        else if (payload.value("halfTime", false))
        {
            bpm = mGridBpm.load(std::memory_order_relaxed) * 0.5;
        }
        else if (payload.value("doubleTime", false))
        {
            bpm = mGridBpm.load(std::memory_order_relaxed) * 2.0;
        }

        std::optional<int> num;

        if (payload.contains("timeSigNum") && payload["timeSigNum"].is_number_integer())
        {
            num = payload["timeSigNum"].get<int>();
        }

        std::optional<int> den;

        if (payload.contains("timeSigDen") && payload["timeSigDen"].is_number_integer())
        {
            den = payload["timeSigDen"].get<int>();
        }

        std::optional<double> offsetSec;

        if (payload.contains("offsetSec") && payload["offsetSec"].is_number())
        {
            offsetSec = payload["offsetSec"].get<double>();
        }
        else if (payload.contains("nudgeBeats") && payload["nudgeBeats"].is_number())
        {
            const double curBpm = std::max(30.0, bpm.value_or(mGridBpm.load(std::memory_order_relaxed)));
            const double beatSec = 60.0 / curBpm;
            offsetSec = mGridOffsetSec.load(std::memory_order_relaxed) + payload["nudgeBeats"].get<double>() * beatSec;
        }

        if (bpm.has_value() || num.has_value() || den.has_value() || offsetSec.has_value())
        {
            SetSmartMetronomeParams(bpm, num, den, offsetSec);
        }

        if (payload.contains("enabled") && payload["enabled"].is_boolean())
        {
            SetSmartMetronomeEnabled(payload["enabled"].get<bool>());
        }
    });
}
} // namespace guitarfx
