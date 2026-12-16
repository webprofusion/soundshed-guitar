/**
 * UiClientPracticeToolHandlers.cpp - The Practice Tool's backing track (Topic::PracticeTool):
 * what the engine reports of it, and the commands that drive it, as the web UI's
 * messages/captureHandlers.ts and bridge.ts use them.
 */

#include "dsp/FiniteCheck.h"
#include "uiclient/Looper.h"
#include "uiclient/Strings.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

#include <algorithm>
#include <cmath>

namespace guitarfx::uiclient
{
namespace
{
std::vector<float> PeaksOf(const nlohmann::json& m, const char* key)
{
    std::vector<float> peaks;

    if (const auto it = m.find(key); it != m.end() && it->is_array())
    {
        peaks.reserve(it->size());

        for (const auto& v : *it)
        {
            if (v.is_number())
            {
                peaks.push_back(static_cast<float>(v.get<double>()));
            }
        }
    }

    return peaks;
}

double FiniteOr(const nlohmann::json& m, const char* key, double fallback)
{
    const auto it = m.find(key);

    if (it == m.end() || !it->is_number())
    {
        return fallback;
    }

    const double v = it->get<double>();
    return guitarfx::IsFinite(v) ? v : fallback;
}
} // namespace

void UiClient::RegisterPracticeToolHandlers()
{
    On("practiceToolFileLoaded", [this](const nlohmann::json& m) {
        auto& t = mState.practiceTool;
        t.filePath = m.value("path", std::string{});
        t.title = m.value("title", std::string{});

        if (t.title.find_first_not_of(" \t") == std::string::npos)
        {
            const auto slash = t.filePath.find_last_of("\\/");
            t.title = slash == std::string::npos ? t.filePath : t.filePath.substr(slash + 1);
        }

        t.durationSec = std::max(0.0, FiniteOr(m, "durationSec", 0.0));
        t.peaksL = PeaksOf(m, "waveformPeaksL");
        t.peaksR = PeaksOf(m, "waveformPeaksR");
        t.playing = false;
        t.positionSec = 0.0;
        t.positionAt = LooperClockNow();
        ++t.loads;
        Notify(Topic::PracticeTool);
    });

    // On every transport change, and a few times a second while it plays.
    On("practiceToolTransportState", [this](const nlohmann::json& m) {
        auto& t = mState.practiceTool;
        t.playing = m.value("state", std::string{}) == "playing";
        t.positionSec = std::max(0.0, FiniteOr(m, "positionSec", t.positionSec));
        t.positionAt = LooperClockNow();
        Notify(Topic::PracticeTool);
    });

    On("practiceToolPlaybackEnded", [this](const nlohmann::json&) {
        auto& t = mState.practiceTool;
        t.playing = false;
        t.positionSec = 0.0;
        t.positionAt = LooperClockNow();
        ++t.endings;
        Notify(Topic::PracticeTool);
    });

    On("practiceToolStemsState", [this](const nlohmann::json& m) {
        auto& s = mState.practiceTool.stems;
        s.engineAvailable = m.value("engineAvailable", s.engineAvailable);
        s.modelDownloaded = m.value("modelDownloaded", s.modelDownloaded);
        s.cachedAvailable = m.value("cachedAvailable", s.cachedAvailable);
        s.status = m.value("status", s.status);
        s.progress = std::clamp(FiniteOr(m, "progress", s.progress), 0.0, 1.0);
        s.stage = m.value("stage", std::string{});
        s.error = m.value("error", std::string{});

        if (const auto it = m.find("stems"); it != m.end() && it->is_array())
        {
            std::map<std::string, std::vector<float>> prevPeaks;

            if (s.status == "ready")
            {
                for (const auto& prev : s.stems)
                {
                    if (!prev.waveformPeaks.empty())
                    {
                        prevPeaks[prev.id] = prev.waveformPeaks;
                    }
                }
            }

            s.stems.clear();

            for (const auto& entry : *it)
            {
                if (!entry.is_object())
                {
                    continue;
                }

                PracticeToolStemChannel ch;
                ch.id = entry.value("id", std::string{});
                ch.label = entry.value("label", ch.id);
                ch.gain = std::clamp(FiniteOr(entry, "gain", 1.0), 0.0, 2.0);
                ch.muted = entry.value("muted", false);
                ch.solo = entry.value("solo", false);

                if (s.status == "ready")
                {
                    auto peaks = PeaksOf(entry, "waveformPeaks");

                    if (!peaks.empty())
                    {
                        ch.waveformPeaks = std::move(peaks);
                    }
                    else if (const auto prevIt = prevPeaks.find(ch.id); prevIt != prevPeaks.end())
                    {
                        ch.waveformPeaks = prevIt->second;
                    }
                }

                if (!ch.id.empty())
                {
                    s.stems.push_back(std::move(ch));
                }
            }
        }

        Notify(Topic::PracticeTool);
    });

    On("practiceToolSmartMetronomeState", [this](const nlohmann::json& m) {
        auto& sm = mState.practiceTool.smartMetronome;
        sm.enabled = m.value("enabled", sm.enabled);
        sm.valid = m.value("valid", sm.valid);
        sm.bpm = std::clamp(FiniteOr(m, "bpm", sm.bpm), 30.0, 300.0);
        sm.effectiveBpm = std::clamp(FiniteOr(m, "effectiveBpm", sm.effectiveBpm), 20.0, 300.0);
        sm.timeSigNum = std::clamp(m.value("timeSigNum", sm.timeSigNum), 1, 16);
        sm.timeSigDen = m.value("timeSigDen", sm.timeSigDen);
        sm.offsetSec = FiniteOr(m, "offsetSec", sm.offsetSec);
        sm.confidence = std::clamp(FiniteOr(m, "confidence", sm.confidence), 0.0, 1.0);
        sm.fromDrums = m.value("fromDrums", sm.fromDrums);
        Notify(Topic::PracticeTool);
    });

    On("practiceToolTabLoaded", [this](const nlohmann::json& m) {
        auto& tab = mState.practiceTool.tab;
        tab.id = m.value("id", std::string{});
        tab.fileName = m.value("fileName", std::string{});
        tab.dataBase64 = m.value("data", std::string{});
        tab.error.clear();
        ++tab.generation;
        Notify(Topic::PracticeTool);
    });

    On("practiceToolTabFailed", [this](const nlohmann::json& m) {
        auto& tab = mState.practiceTool.tab;
        tab.error = m.value("error", std::string{Tr("practice.unableToOpenTablature")});
        ++tab.generation;
        Notify(Topic::PracticeTool);
    });
}

void UiCommands::BrowsePracticeToolFile()
{
    mClient.Send("browsePracticeToolFile");
}

void UiCommands::LoadPracticeToolFile(const std::string& path)
{
    mClient.Send("loadPracticeToolFile", {{"path", path}});
}

void UiCommands::SetPracticeToolTransport(const std::string& action)
{
    mClient.Send("setPracticeToolTransport", {{"action", action}});
}

void UiCommands::SeekPracticeToolFile(double seconds)
{
    mClient.Send("seekPracticeToolFile", {{"seconds", seconds}});
}

void UiCommands::SetPracticeToolSpeed(double ratio)
{
    mClient.Send("setPracticeToolSpeed", {{"ratio", ratio}});
}

void UiCommands::SetPracticeToolPitch(double semitones)
{
    mClient.Send("setPracticeToolPitch", {{"semitones", semitones}});
}

void UiCommands::SetPracticeToolGain(double gain)
{
    mClient.Send("setPracticeToolGain", {{"gain", gain}});
}

void UiCommands::SetPracticeToolBalance(double balance)
{
    mClient.Send("setPracticeToolBalance", {{"balance", balance}});
}

void UiCommands::SetPracticeToolLoopRegion(double startSec, double endSec, bool restart)
{
    nlohmann::json payload = {{"startSec", startSec}, {"endSec", endSec}};

    if (restart)
    {
        payload["restart"] = true;
    }

    mClient.Send("setPracticeToolLoopRegion", payload);
}

void UiCommands::ClearPracticeToolLoopRegion()
{
    mClient.Send("setPracticeToolLoopRegion");
}

void UiCommands::SetPracticeToolLooping(bool enabled)
{
    mClient.Send("setPracticeToolLooping", {{"enabled", enabled}});
}

void UiCommands::SetPracticeToolEq(const std::optional<bool>& enabled, const nlohmann::json& params)
{
    nlohmann::json payload = nlohmann::json::object();

    if (params.is_object() && !params.empty())
    {
        payload["params"] = params;
    }

    if (enabled)
    {
        payload["enabled"] = *enabled;
    }

    mClient.Send("setPracticeToolEq", payload);
}

void UiCommands::SeparatePracticeToolStems()
{
    mClient.Send("separatePracticeToolStems");
}

void UiCommands::CancelPracticeToolStems()
{
    mClient.Send("cancelPracticeToolStems");
}

void UiCommands::SetPracticeToolStem(const std::string& stemId, std::optional<double> gain, std::optional<bool> muted,
                                     std::optional<bool> solo)
{
    nlohmann::json payload = {{"stem", stemId}};

    if (gain.has_value())
    {
        payload["gain"] = *gain;
    }

    if (muted.has_value())
    {
        payload["muted"] = *muted;
    }

    if (solo.has_value())
    {
        payload["solo"] = *solo;
    }

    mClient.Send("setPracticeToolStem", payload);
}

void UiCommands::ResetPracticeToolStems()
{
    mClient.Send("resetPracticeToolStems");
}

void UiCommands::SetPracticeToolSmartMetronome(const nlohmann::json& payload)
{
    mClient.Send("setPracticeToolSmartMetronome", payload);
}

void UiCommands::BrowsePracticeToolTab()
{
    mClient.Send("browsePracticeToolTab");
}

void UiCommands::LoadPracticeToolTab(const std::string& id)
{
    mClient.Send("requestPracticeToolTab", {{"id", id}});
}
} // namespace guitarfx::uiclient
