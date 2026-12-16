#include "config/AppConfig.generated.h"
#include "controller/UiBackendService.h"

#include "automation/AutomationSlotTable.h"
#include "controller/PracticeToolService.h"
#include "controller/internal/ResourceTagSupport.h"

#include <algorithm>
#include <chrono>
#include <random>
#include <unordered_set>

namespace guitarfx
{
namespace
{
constexpr const char* kPracticeProjectsSettingKey = settings::kPracticeToolProjects;
constexpr const char* kPracticeLoopsSettingKey = settings::kPracticeToolLoops;
constexpr const char* kScaleProgressionsSettingKey = settings::kScaleGuideProgressions;
constexpr int kBackendMaxCustomSlots = 16;
constexpr int kBackendMaxPresetSlots = 16;
constexpr int kMaxPracticeProjects = 200;
constexpr int kMaxPracticeLinks = 30;

std::string MakeUniqueId(const std::string& prefix)
{
    const auto nowMs =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();
    static thread_local std::mt19937_64 rng{std::random_device{}()};
    const auto suffix = static_cast<unsigned long long>(rng() & 0xFFFFFFULL);
    return prefix + "-" + std::to_string(nowMs) + "-" + std::to_string(suffix);
}

bool AllowsPresetMappingAddress(const std::string& address)
{
    return address.rfind("node.", 0) == 0 || address == "global.inputGain" || address == "global.outputGain" ||
           address == "global.outputVolume" || address == "global.noiseGate.threshold";
}

std::string NextAvailableSlotId(const nlohmann::json& slots, const std::string& prefix, int limit)
{
    std::unordered_set<std::string> used;

    if (slots.is_array())
    {
        for (const auto& s : slots)
        {
            if (s.is_object())
            {
                used.insert(s.value("slotId", ""));
            }
        }
    }

    for (int i = 1; i <= limit * 4; ++i)
    {
        const std::string candidate = prefix + "." + std::to_string(i);

        if (!used.contains(candidate))
        {
            return candidate;
        }
    }

    return prefix + "." + MakeUniqueId("s");
}
} // namespace

void UiBackendService::HandleArmControlMidiLearn(const nlohmann::json& msg)
{
    if (!mCallbacks.getAutomationSlots || !mCallbacks.updateAutomationSlot || !mCallbacks.startMidiLearn)
    {
        return;
    }

    const std::string address = controller_detail::TrimWhitespace(msg.value("address", ""));

    if (address.empty())
    {
        return;
    }

    const std::string scope = msg.value("scope", "global");
    const bool isPresetScope = scope == "preset";
    const std::string nodeId = controller_detail::TrimWhitespace(msg.value("nodeId", ""));
    const std::string nodeSelector = nodeId.empty() ? std::string{} : ("id:" + nodeId);
    const std::string label = controller_detail::TrimWhitespace(msg.value("label", address));
    const std::string activePresetId = mCallbacks.getActivePresetId ? mCallbacks.getActivePresetId() : std::string{};
    const std::string presetId = isPresetScope ? msg.value("presetId", activePresetId) : std::string{};

    if (isPresetScope && (presetId.empty() || !AllowsPresetMappingAddress(address)))
    {
        if (mCallbacks.reportError)
        {
            mCallbacks.reportError("MIDI Learn unavailable", "This control only supports global MIDI mappings");
        }

        return;
    }

    const nlohmann::json slots = mCallbacks.getAutomationSlots().GetSlotsJson();
    std::string targetSlotId;
    int customCount = 0;
    int presetCount = 0;

    if (slots.is_array())
    {
        for (const auto& s : slots)
        {
            if (!s.is_object())
            {
                continue;
            }

            const std::string sid = s.value("slotId", "");
            const std::string sAddr = s.value("address", "");
            const std::string sPreset = s.value("presetId", "");
            const std::string sSel = s.value("nodeSelector", "");
            const bool isDef = s.value("isDefault", false);

            if (!isDef && sPreset.empty())
            {
                ++customCount;
            }
            else if (!sPreset.empty() && sPreset == presetId)
            {
                ++presetCount;
            }

            if (!isPresetScope && sPreset.empty() && sAddr == address)
            {
                if (targetSlotId.empty() || isDef)
                {
                    targetSlotId = sid;
                }
            }
            else if (isPresetScope && sPreset == presetId && sAddr == address)
            {
                if (nodeSelector.empty() || sSel == nodeSelector || sSel.empty())
                {
                    if (targetSlotId.empty() || sSel == nodeSelector)
                    {
                        targetSlotId = sid;
                    }
                }
            }
        }
    }

    if (targetSlotId.empty())
    {
        if (isPresetScope && presetCount >= kBackendMaxPresetSlots)
        {
            if (mCallbacks.reportError)
            {
                mCallbacks.reportError("Per-preset MIDI limit reached", "A preset can hold at most " +
                                                                            std::to_string(kBackendMaxPresetSlots) +
                                                                            " MIDI mappings");
            }

            return;
        }

        if (!isPresetScope && customCount >= kBackendMaxCustomSlots)
        {
            if (mCallbacks.reportError)
            {
                mCallbacks.reportError("Custom MIDI limit reached", "At most " +
                                                                        std::to_string(kBackendMaxCustomSlots) +
                                                                        " custom global mappings are allowed");
            }

            return;
        }

        targetSlotId = NextAvailableSlotId(slots, isPresetScope ? "preset" : "custom",
                                           isPresetScope ? kBackendMaxPresetSlots : kBackendMaxCustomSlots);
        nlohmann::json update{
            {"slotId", targetSlotId},
            {"label", label},
            {"address", address},
        };

        if (isPresetScope)
        {
            update["presetId"] = presetId;
        }

        if (!nodeSelector.empty())
        {
            update["nodeSelector"] = nodeSelector;
        }

        mCallbacks.updateAutomationSlot(update);
    }

    nlohmann::json learnPayload{{"slotId", targetSlotId}};

    if (msg.contains("mode") && msg["mode"].is_number_integer())
    {
        learnPayload["mode"] = msg["mode"];
    }

    mCallbacks.startMidiLearn(learnPayload);

    if (mCallbacks.sendToUI)
    {
        nlohmann::json reply{
            {"type", "midiLearnArmed"},
            {"slotId", targetSlotId},
            {"address", address},
            {"scope", isPresetScope ? "preset" : "global"},
        };

        if (msg.contains("requestId"))
        {
            reply["requestId"] = msg["requestId"];
        }

        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendService::HandleClearControlMidiLearn(const nlohmann::json& msg)
{
    if (!mCallbacks.getAutomationSlots || !mCallbacks.updateAutomationSlot)
    {
        return;
    }

    const std::string address = controller_detail::TrimWhitespace(msg.value("address", ""));
    const std::string scope = msg.value("scope", "global");
    const bool isPresetScope = scope == "preset";
    const std::string nodeId = controller_detail::TrimWhitespace(msg.value("nodeId", ""));
    const std::string nodeSelector = nodeId.empty() ? std::string{} : ("id:" + nodeId);
    const std::string activePresetId = mCallbacks.getActivePresetId ? mCallbacks.getActivePresetId() : std::string{};
    const std::string presetId = isPresetScope ? msg.value("presetId", activePresetId) : std::string{};

    const nlohmann::json slots = mCallbacks.getAutomationSlots().GetSlotsJson();

    if (!slots.is_array())
    {
        return;
    }

    for (const auto& s : slots)
    {
        if (!s.is_object() || s.value("address", "") != address)
        {
            continue;
        }

        const std::string sPreset = s.value("presetId", "");
        const std::string sSel = s.value("nodeSelector", "");
        const bool match = isPresetScope
                               ? (sPreset == presetId && (nodeSelector.empty() || sSel == nodeSelector || sSel.empty()))
                               : sPreset.empty();

        if (!match)
        {
            continue;
        }

        const std::string slotId = s.value("slotId", "");
        const bool hasKeyMaps = s.contains("keyMaps") && s["keyMaps"].is_array() && !s["keyMaps"].empty();

        if (isPresetScope && !hasKeyMaps && mCallbacks.removeAutomationSlot)
        {
            mCallbacks.removeAutomationSlot(nlohmann::json{{"slotId", slotId}});
        }
        else
        {
            mCallbacks.updateAutomationSlot(nlohmann::json{{"slotId", slotId}, {"midiMap", nullptr}});
        }

        return;
    }
}

void UiBackendService::HandlePracticeProjectAction(const nlohmann::json& msg)
{
    if (!mCallbacks.readSetting || !mCallbacks.writeSetting)
    {
        return;
    }

    const std::string action = msg.value("action", "");

    if (action == "resetEq")
    {
        if (auto* pt = mCallbacks.getPracticeTool ? mCallbacks.getPracticeTool() : nullptr)
        {
            static constexpr const char* kZeroKeys[] = {"lowGain", "lowMidGain", "highMidGain", "highGain"};

            for (const char* k : kZeroKeys)
            {
                pt->SetEqParam(k, 0.0);
            }

            pt->SetEqParam("lowFreq", 100.0);
            pt->SetEqParam("lowQ", 0.707);
            pt->SetEqParam("lowShape", 0.0);
            pt->SetEqParam("lowMidFreq", 400.0);
            pt->SetEqParam("lowMidQ", 1.0);
            pt->SetEqParam("highMidFreq", 2000.0);
            pt->SetEqParam("highMidQ", 1.0);
            pt->SetEqParam("highFreq", 8000.0);
            pt->SetEqParam("highQ", 0.707);
            pt->SetEqParam("highShape", 0.0);
        }

        return;
    }

    if (action == "jumpBack")
    {
        if (auto* pt = mCallbacks.getPracticeTool ? mCallbacks.getPracticeTool() : nullptr)
        {
            const double targetSec = std::max(0.0, msg.value("seconds", 0.0));
            pt->SeekSeconds(targetSec);
        }

        return;
    }

    nlohmann::json projects = nlohmann::json::array();

    if (const auto stored = mCallbacks.readSetting(kPracticeProjectsSettingKey); stored && stored->is_array())
    {
        projects = *stored;
    }

    if (action == "save")
    {
        nlohmann::json proj =
            msg.contains("project") && msg["project"].is_object() ? msg["project"] : nlohmann::json::object();
        const std::string name = controller_detail::TrimWhitespace(proj.value("name", ""));

        if (name.empty())
        {
            return;
        }

        std::string id = controller_detail::TrimWhitespace(proj.value("id", ""));

        if (id.empty())
        {
            id = MakeUniqueId("pt");
        }

        proj["id"] = id;
        proj["name"] = name;
        proj["savedAt"] =
            std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
                .count();

        bool updated = false;

        for (auto& existing : projects)
        {
            if (existing.is_object() && existing.value("id", "") == id)
            {
                // Preserve fields this client didn't send (e.g. youtube/tab metadata).
                for (const auto& [k, v] : proj.items())
                {
                    existing[k] = v;
                }

                updated = true;
                break;
            }
        }

        if (!updated)
        {
            projects.insert(projects.begin(), std::move(proj));

            if (static_cast<int>(projects.size()) > kMaxPracticeProjects)
            {
                projects.erase(projects.begin() + kMaxPracticeProjects, projects.end());
            }
        }

        mCallbacks.writeSetting(kPracticeProjectsSettingKey, projects);
        return;
    }

    if (action == "delete")
    {
        const std::string id = msg.value("projectId", "");
        nlohmann::json next = nlohmann::json::array();

        for (const auto& p : projects)
        {
            if (!p.is_object() || p.value("id", "") != id)
            {
                next.push_back(p);
            }
        }

        mCallbacks.writeSetting(kPracticeProjectsSettingKey, next);
        return;
    }

    if (action == "recall")
    {
        const std::string id = msg.value("projectId", "");

        for (const auto& p : projects)
        {
            if (!p.is_object() || p.value("id", "") != id)
            {
                continue;
            }

            if (auto* pt = mCallbacks.getPracticeTool ? mCallbacks.getPracticeTool() : nullptr)
            {
                const std::string path = p.value("filePath", "");

                if (!path.empty())
                {
                    pt->LoadFile(path);
                }

                if (p.contains("faders") && p["faders"].is_object())
                {
                    const auto& f = p["faders"];
                    pt->SetGain(f.value("gain", 1.0));
                    pt->SetBalance(f.value("balance", 0.0));
                    pt->SetSpeed(f.value("speed", 1.0));
                    pt->SetPitchSemitones(f.value("pitchSemitones", 0.0));
                }

                if (p.contains("eq") && p["eq"].is_object())
                {
                    pt->SetEqEnabled(p["eq"].value("enabled", false));

                    if (p["eq"].contains("params") && p["eq"]["params"].is_object())
                    {
                        for (const auto& [k, v] : p["eq"]["params"].items())
                        {
                            if (v.is_number())
                            {
                                pt->SetEqParam(k, v.get<double>());
                            }
                        }
                    }
                }
            }

            if (p.contains("loops") && p["loops"].is_array())
            {
                mCallbacks.writeSetting(kPracticeLoopsSettingKey, p["loops"]);
            }

            return;
        }

        return;
    }

    if (action == "addLink" || action == "removeLink")
    {
        const std::string projectId = msg.value("projectId", "");

        for (auto& p : projects)
        {
            if (!p.is_object() || p.value("id", "") != projectId)
            {
                continue;
            }

            if (!p.contains("links") || !p["links"].is_array())
            {
                p["links"] = nlohmann::json::array();
            }

            if (action == "addLink")
            {
                const std::string url = controller_detail::TrimWhitespace(msg.value("url", ""));

                if (url.empty() || static_cast<int>(p["links"].size()) >= kMaxPracticeLinks)
                {
                    return;
                }

                p["links"].push_back({
                    {"id", MakeUniqueId("lnk")},
                    {"title", controller_detail::TrimWhitespace(msg.value("title", ""))},
                    {"url", url},
                });
            }
            else
            {
                const std::string linkId = msg.value("linkId", "");
                nlohmann::json next = nlohmann::json::array();

                for (const auto& l : p["links"])
                {
                    if (!l.is_object() || l.value("id", "") != linkId)
                    {
                        next.push_back(l);
                    }
                }

                p["links"] = std::move(next);
            }

            mCallbacks.writeSetting(kPracticeProjectsSettingKey, projects);
            return;
        }
    }
}

void UiBackendService::HandleScaleGuideProgressionAction(const nlohmann::json& msg)
{
    if (!mCallbacks.readSetting || !mCallbacks.writeSetting)
    {
        return;
    }

    const std::string action = msg.value("action", "");
    nlohmann::json list = nlohmann::json::array();

    if (const auto stored = mCallbacks.readSetting(kScaleProgressionsSettingKey); stored && stored->is_array())
    {
        list = *stored;
    }

    if (action == "save")
    {
        nlohmann::json prog = msg.contains("progression") && msg["progression"].is_object() ? msg["progression"]
                                                                                            : nlohmann::json::object();
        const std::string name = controller_detail::TrimWhitespace(prog.value("name", ""));
        const nlohmann::json* chordList = nullptr;

        if (prog.contains("chords") && prog["chords"].is_array() && !prog["chords"].empty())
        {
            chordList = &prog["chords"];
        }
        else if (prog.contains("bars") && prog["bars"].is_array() && !prog["bars"].empty())
        {
            chordList = &prog["bars"];
        }

        if (name.empty() || chordList == nullptr)
        {
            return;
        }

        std::string id = controller_detail::TrimWhitespace(prog.value("id", ""));

        if (id.empty())
        {
            id = MakeUniqueId("prog");
        }

        prog["id"] = id;
        prog["name"] = name;
        prog["chords"] = *chordList;
        prog.erase("bars");
        bool replaced = false;

        for (auto& existing : list)
        {
            if (existing.is_object() && existing.value("id", "") == id)
            {
                existing = prog;
                replaced = true;
                break;
            }
        }

        if (!replaced)
        {
            list.push_back(std::move(prog));
        }

        mCallbacks.writeSetting(kScaleProgressionsSettingKey, list);
    }
    else if (action == "delete")
    {
        const std::string id = msg.value("id", "");
        nlohmann::json next = nlohmann::json::array();

        for (const auto& item : list)
        {
            if (!item.is_object() || item.value("id", "") != id)
            {
                next.push_back(item);
            }
        }

        mCallbacks.writeSetting(kScaleProgressionsSettingKey, next);
    }
}
} // namespace guitarfx
