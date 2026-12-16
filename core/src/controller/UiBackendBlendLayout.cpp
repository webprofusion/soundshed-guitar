#include "controller/UiBackendBlendLayout.h"
#include "config/AppConfig.generated.h"

#include "MessageHandlerRegistry.h"
#include "controller/internal/BlendSupport.h"
#include "controller/internal/NamResourceMetadata.h"
#include "controller/internal/ResourceTagSupport.h"
#include "dsp/EffectGuids.h"

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cmath>
#include <filesystem>
#include <map>
#include <random>
#include <regex>
#include <set>
#include <sstream>
#include <unordered_map>

namespace guitarfx
{
namespace
{
constexpr const char* kLayoutPreferencesSettingKey = settings::kUiEffectLayoutPreferences;

std::string ToLower(std::string s)
{
    for (char& c : s)
    {
        c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }

    return s;
}

std::string MakeRuleId()
{
    const auto nowMs =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();
    static thread_local std::mt19937_64 rng{std::random_device{}()};
    return "lpr-" + std::to_string(nowMs) + "-" + std::to_string(static_cast<unsigned long long>(rng() & 0xFFFFULL));
}

struct UsageBucket
{
    std::set<std::string> ids;
    std::vector<std::string> names;
};

void RecordUsage(std::map<std::string, UsageBucket>& map, const std::string& entityId, const std::string& presetId,
                 const std::string& presetName)
{
    if (entityId.empty())
    {
        return;
    }

    auto& bucket = map[entityId];

    if (bucket.ids.insert(presetId).second && bucket.names.size() < 12)
    {
        bucket.names.push_back(presetName.empty() ? presetId : presetName);
    }
}

void WalkGraphUsage(const SignalGraph& graph, const std::string& presetId, const std::string& presetName,
                    std::map<std::string, UsageBucket>& blends, std::map<std::string, UsageBucket>& composites,
                    std::map<std::string, UsageBucket>& layouts)
{
    for (const auto& node : graph.nodes)
    {
        const std::string bid = controller_detail::GetNodeBlendId(node);

        if (!bid.empty())
        {
            RecordUsage(blends, bid, presetId, presetName);
        }

        if (node.type.rfind("composite:", 0) == 0)
        {
            RecordUsage(composites, node.type.substr(10), presetId, presetName);
        }

        if (const auto it = node.config.find("layoutId"); it != node.config.end() && !it->second.empty())
        {
            RecordUsage(layouts, it->second, presetId, presetName);
        }
    }
}

nlohmann::json SerializeUsageMap(const std::map<std::string, UsageBucket>& map)
{
    nlohmann::json out = nlohmann::json::object();

    for (const auto& [id, b] : map)
    {
        out[id] = {
            {"inUse", !b.ids.empty()},
            {"count", static_cast<int>(b.ids.size())},
            {"usedBy", b.names},
        };
    }

    return out;
}

std::vector<std::string> SuggestKeywords(const std::string& matchText)
{
    static const std::set<std::string> kStopWords = {
        "the", "and", "for", "with", "amp", "nam", "cab", "ir", "model", "rig", "tone", "preset", "v1", "v2",
    };

    std::vector<std::string> out;
    std::set<std::string> seen;
    std::string cur;
    const auto flush = [&]() {
        if (cur.size() >= 3 && !kStopWords.contains(cur) && seen.insert(cur).second)
        {
            out.push_back(cur);
        }

        cur.clear();
    };

    for (const char c : matchText)
    {
        if (std::isalnum(static_cast<unsigned char>(c)))
        {
            cur += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        }
        else
        {
            flush();
        }
    }

    flush();

    if (out.size() > 8)
    {
        out.resize(8);
    }

    return out;
}

std::optional<double> ParseDoubleLoose(const std::string& raw)
{
    if (raw.empty())
    {
        return std::nullopt;
    }

    try
    {
        std::size_t idx = 0;
        const double v = std::stod(raw, &idx);

        if (idx > 0 && std::isfinite(v))
        {
            return v;
        }
    }
    catch (...)
    {
    }

    return std::nullopt;
}
} // namespace

UiBackendBlendLayoutService::UiBackendBlendLayoutService(Callbacks callbacks) : mCallbacks(std::move(callbacks))
{
}

void UiBackendBlendLayoutService::RegisterMessageHandlers(MessageHandlerRegistry& registry)
{
    registry.Register("getCollectionUsage", [this](const nlohmann::json& msg) { HandleGetCollectionUsage(msg); });
    registry.Register("blendToolAction", [this](const nlohmann::json& msg) { HandleBlendToolAction(msg); });
    registry.Register("layoutPreferenceAction",
                      [this](const nlohmann::json& msg) { HandleLayoutPreferenceAction(msg); });
    registry.Register("patchEffectLayout", [this](const nlohmann::json& msg) { HandlePatchEffectLayout(msg); });
}

void UiBackendBlendLayoutService::HandleGetCollectionUsage(const nlohmann::json& msg)
{
    std::map<std::string, UsageBucket> blends;
    std::map<std::string, UsageBucket> composites;
    std::map<std::string, UsageBucket> layouts;

    const auto scanPreset = [&](const Preset& preset) {
        const std::string pid = preset.id.empty() ? preset.name : preset.id;
        WalkGraphUsage(preset.graph, pid, preset.name, blends, composites, layouts);

        for (const auto& scene : preset.scenes)
        {
            WalkGraphUsage(scene.graph, pid, preset.name, blends, composites, layouts);
        }
    };

    if (mCallbacks.getAllPresets)
    {
        for (const auto& preset : mCallbacks.getAllPresets())
        {
            scanPreset(preset);
        }
    }

    if (mCallbacks.getActivePreset)
    {
        if (const auto active = mCallbacks.getActivePreset())
        {
            scanPreset(*active);
        }
    }

    // Layouts referenced by preference rules also count as in-use.
    if (mCallbacks.readSetting)
    {
        if (const auto rules = mCallbacks.readSetting(kLayoutPreferencesSettingKey); rules && rules->is_array())
        {
            for (const auto& r : *rules)
            {
                if (r.is_object())
                {
                    const std::string lid = r.value("layoutId", "");
                    const std::string label = "Rule: " + r.value("lookupKey", "layout");
                    RecordUsage(layouts, lid, "rule:" + r.value("id", lid), label);
                }
            }
        }
    }

    nlohmann::json reply{
        {"type", "collectionUsage"},
        {"blends", SerializeUsageMap(blends)},
        {"composites", SerializeUsageMap(composites)},
        {"layouts", SerializeUsageMap(layouts)},
    };

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendBlendLayoutService::HandleBlendToolAction(const nlohmann::json& msg)
{
    const std::string action = msg.value("action", "");
    nlohmann::json reply{
        {"type", "blendToolResult"},
        {"action", action},
    };

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (action == "matchLevels")
    {
        std::vector<std::pair<std::string, double>> measured;

        if (mCallbacks.getResourceLibrary && msg.contains("models") && msg["models"].is_array())
        {
            auto& lib = mCallbacks.getResourceLibrary();

            for (const auto& m : msg["models"])
            {
                const std::string id = m.is_string() ? m.get<std::string>() : m.value("modelId", m.value("id", ""));

                if (id.empty())
                {
                    continue;
                }

                const auto res = lib.LookupResource("nam", id);

                if (!res)
                {
                    continue;
                }

                std::optional<double> level;

                for (const char* key : {"loudness", "outputLevelDbu", "output_level_dbu"})
                {
                    if (const auto it = res->metadata.find(key); it != res->metadata.end())
                    {
                        level = ParseDoubleLoose(it->second);

                        if (level)
                        {
                            break;
                        }
                    }
                }

                if (!level && !res->filePath.empty() && std::filesystem::exists(res->filePath))
                {
                    const auto meta = controller_detail::TryExtractNamMetadata(res->filePath);
                    level = ParseDoubleLoose(meta.outputLevelDbu);
                }

                if (level)
                {
                    measured.emplace_back(id, *level);
                }
            }
        }

        nlohmann::json trims = nlohmann::json::object();
        double targetDb = 0.0;

        if (!measured.empty())
        {
            std::vector<double> vals;
            vals.reserve(measured.size());

            for (const auto& [_, v] : measured)
            {
                vals.push_back(v);
            }

            std::sort(vals.begin(), vals.end());
            targetDb = vals[vals.size() / 2];

            for (const auto& [id, v] : measured)
            {
                const double trim = std::clamp(targetDb - v, -18.0, 18.0);
                trims[id] = std::round(trim * 10.0) / 10.0;
            }
        }

        reply["trims"] = std::move(trims);
        reply["targetLoudnessDb"] = std::round(targetDb * 10.0) / 10.0;
        reply["matchedCount"] = static_cast<int>(measured.size());
    }
    else if (action == "validate")
    {
        const nlohmann::json blend = msg.contains("blend") && msg["blend"].is_object() ? msg["blend"] : msg;
        std::vector<std::string> errors;
        std::vector<std::string> warnings;
        const auto mappings =
            blend.contains("mappings") && blend["mappings"].is_array() ? blend["mappings"] : nlohmann::json::array();

        if (mappings.size() < 2)
        {
            errors.push_back("A blend needs at least 2 models.");
        }

        std::map<std::string, int> coordCounts;
        std::map<std::string, std::vector<std::string>> voicings;
        static const std::vector<std::string> kVoicingTokens = {"clean",  "crunch", "lead",  "high-gain", "higain",
                                                                "bright", "dark",   "boost", "rhythm"};

        for (const auto& m : mappings)
        {
            if (!m.is_object())
            {
                continue;
            }

            const std::string mid = m.value("modelId", "");
            const std::string mname = m.value("modelName", mid);

            if (mCallbacks.getResourceLibrary && !mid.empty())
            {
                const auto res = mCallbacks.getResourceLibrary().LookupResource("nam", mid);

                if (!res || (!res->filePath.empty() && !std::filesystem::exists(res->filePath)))
                {
                    warnings.push_back("Missing model file: " + mname);
                }
            }

            if (m.contains("values") && m["values"].is_object())
            {
                std::ostringstream sig;

                for (const auto& [k, v] : m["values"].items())
                {
                    if (v.is_number())
                    {
                        sig << k << "=" << std::round(v.get<double>() * 100.0) << ";";
                    }
                }

                const std::string key = sig.str();

                if (!key.empty() && ++coordCounts[key] == 2)
                {
                    warnings.push_back("Two or more models share identical parameter coordinates.");
                }
            }

            const std::string lowerName = ToLower(mname);

            for (const auto& tok : kVoicingTokens)
            {
                if (lowerName.find(tok) != std::string::npos)
                {
                    voicings[tok].push_back(mid);
                    break;
                }
            }
        }

        nlohmann::json voicingGroups = nlohmann::json::array();

        if (voicings.size() >= 2)
        {
            for (const auto& [vname, ids] : voicings)
            {
                voicingGroups.push_back({{"voicing", vname}, {"modelIds", ids}});
            }

            warnings.push_back("Multiple amp voicings detected; consider splitting into separate blends.");
        }

        reply["valid"] = errors.empty();
        reply["errors"] = std::move(errors);
        reply["warnings"] = std::move(warnings);
        reply["voicingGroups"] = std::move(voicingGroups);
    }
    else if (action == "inferParams")
    {
        static const std::vector<std::pair<std::string, std::string>> kParamAliases = {
            {"gain", "gain"},     {"g", "gain"},      {"drive", "drive"},   {"drv", "drive"},
            {"bass", "bass"},     {"mid", "middle"},  {"middle", "middle"}, {"mids", "middle"},
            {"treble", "treble"}, {"trb", "treble"},  {"pres", "presence"}, {"presence", "presence"},
            {"tone", "tone"},     {"level", "level"}, {"vol", "level"},     {"contour", "contour"},
        };

        nlohmann::json inferred = nlohmann::json::object();
        std::set<std::string> foundParams;

        if (msg.contains("models") && msg["models"].is_array())
        {
            const std::regex re(R"(([A-Za-z]+)\s*[:=_-]?\s*(\d+(?:\.\d+)?))", std::regex::icase);

            for (const auto& m : msg["models"])
            {
                const std::string id = m.value("modelId", m.value("id", ""));
                const std::string name = m.value("modelName", m.value("name", ""));
                nlohmann::json vals = nlohmann::json::object();

                for (auto it = std::sregex_iterator(name.begin(), name.end(), re); it != std::sregex_iterator(); ++it)
                {
                    const std::string tok = ToLower((*it)[1].str());
                    const auto num = ParseDoubleLoose((*it)[2].str());

                    if (!num)
                    {
                        continue;
                    }

                    for (const auto& [alias, paramId] : kParamAliases)
                    {
                        if (tok == alias)
                        {
                            vals[paramId] = std::clamp(*num, 0.0, 10.0);
                            foundParams.insert(paramId);
                            break;
                        }
                    }
                }

                if (!id.empty() && !vals.empty())
                {
                    inferred[id] = std::move(vals);
                }
            }
        }

        reply["parameters"] = std::vector<std::string>(foundParams.begin(), foundParams.end());
        reply["valuesByModel"] = std::move(inferred);
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendBlendLayoutService::HandleLayoutPreferenceAction(const nlohmann::json& msg)
{
    if (!mCallbacks.readSetting || !mCallbacks.writeSetting)
    {
        return;
    }

    const std::string action = msg.value("action", "list");
    nlohmann::json rules = nlohmann::json::array();

    if (const auto stored = mCallbacks.readSetting(kLayoutPreferencesSettingKey); stored && stored->is_array())
    {
        rules = *stored;
    }

    if (action == "set")
    {
        const std::string effectType = controller_detail::TrimWhitespace(msg.value("effectType", ""));
        const std::string blendId = controller_detail::TrimWhitespace(msg.value("blendId", ""));
        const std::string lookupKey =
            msg.contains("lookupKey") && msg["lookupKey"].is_string() && !msg["lookupKey"].get<std::string>().empty()
                ? controller_detail::TrimWhitespace(msg["lookupKey"].get<std::string>())
                : (blendId.empty() ? effectType : (effectType + "::" + blendId));
        const std::string layoutId = controller_detail::TrimWhitespace(msg.value("layoutId", ""));
        const std::string scope = msg.value("scope", "effectType");
        const std::string keyword = ToLower(controller_detail::TrimWhitespace(msg.value("keyword", "")));
        const std::string presetId = controller_detail::TrimWhitespace(msg.value("presetId", ""));

        if (!lookupKey.empty() && !layoutId.empty() &&
            (scope == "effectType" || (scope == "keyword" && !keyword.empty()) ||
             (scope == "preset" && !presetId.empty())))
        {
            nlohmann::json next = nlohmann::json::array();

            for (const auto& r : rules)
            {
                if (!r.is_object())
                {
                    continue;
                }

                const bool sameKey =
                    r.value("lookupKey", "") == lookupKey && r.value("scope", "") == scope &&
                    (scope == "effectType" || (scope == "keyword" && ToLower(r.value("keyword", "")) == keyword) ||
                     (scope == "preset" && r.value("presetId", "") == presetId));

                if (!sameKey)
                {
                    next.push_back(r);
                }
            }

            nlohmann::json rule{
                {"id", MakeRuleId()},
                {"lookupKey", lookupKey},
                {"layoutId", layoutId},
                {"scope", scope},
            };

            if (scope == "keyword")
            {
                rule["keyword"] = keyword;
            }
            else if (scope == "preset")
            {
                rule["presetId"] = presetId;
                rule["presetName"] = msg.value("presetName", "");
            }

            next.push_back(std::move(rule));
            rules = std::move(next);
            mCallbacks.writeSetting(kLayoutPreferencesSettingKey, rules);
        }
    }
    else if (action == "delete")
    {
        const std::string ruleId = msg.value("ruleId", "");
        nlohmann::json next = nlohmann::json::array();

        for (const auto& r : rules)
        {
            if (!r.is_object() || r.value("id", "") != ruleId)
            {
                next.push_back(r);
            }
        }

        rules = std::move(next);
        mCallbacks.writeSetting(kLayoutPreferencesSettingKey, rules);
    }

    nlohmann::json reply{
        {"type", "layoutPreferenceResult"},
        {"action", action},
        {"rules", rules},
    };

    if (action == "resolve" || action == "set" || action == "delete")
    {
        const std::string effectType = controller_detail::TrimWhitespace(msg.value("effectType", ""));
        const std::string blendId = controller_detail::TrimWhitespace(msg.value("blendId", ""));
        const std::string presetId = controller_detail::TrimWhitespace(msg.value("presetId", ""));
        const std::string matchText = msg.value("matchText", "");
        const std::string matchLower = ToLower(matchText);

        std::vector<std::string> keys;

        if (!blendId.empty())
        {
            keys.push_back(effectType + "::" + blendId);
        }

        if (!effectType.empty())
        {
            keys.push_back(effectType);
        }

        std::string resolvedLayoutId;
        nlohmann::json activeRule = nullptr;
        std::string sourceNote;

        for (const auto& key : keys)
        {
            // 1. Preset rule
            if (!presetId.empty())
            {
                for (const auto& r : rules)
                {
                    if (r.is_object() && r.value("lookupKey", "") == key && r.value("scope", "") == "preset" &&
                        r.value("presetId", "") == presetId)
                    {
                        resolvedLayoutId = r.value("layoutId", "");
                        activeRule = r;
                        sourceNote = "Preset rule";
                        break;
                    }
                }
            }

            if (!resolvedLayoutId.empty())
            {
                break;
            }

            // 2. Keyword rule (longest matching keyword wins)
            if (!matchLower.empty())
            {
                std::size_t bestLen = 0;

                for (const auto& r : rules)
                {
                    if (!r.is_object() || r.value("lookupKey", "") != key || r.value("scope", "") != "keyword")
                    {
                        continue;
                    }

                    const std::string kw = ToLower(r.value("keyword", ""));

                    if (!kw.empty() && kw.size() > bestLen && matchLower.find(kw) != std::string::npos)
                    {
                        bestLen = kw.size();
                        resolvedLayoutId = r.value("layoutId", "");
                        activeRule = r;
                        sourceNote = "Keyword: " + kw;
                    }
                }
            }

            if (!resolvedLayoutId.empty())
            {
                break;
            }

            // 3. Effect-type default rule
            for (const auto& r : rules)
            {
                if (r.is_object() && r.value("lookupKey", "") == key && r.value("scope", "") == "effectType")
                {
                    resolvedLayoutId = r.value("layoutId", "");
                    activeRule = r;
                    sourceNote = "Effect default";
                    break;
                }
            }

            if (!resolvedLayoutId.empty())
            {
                break;
            }
        }

        reply["resolvedLayoutId"] = resolvedLayoutId;
        reply["activeRule"] = activeRule;
        reply["sourceNote"] = sourceNote;
        reply["suggestedKeywords"] = SuggestKeywords(matchText);
    }

    if (msg.contains("requestId"))
    {
        reply["requestId"] = msg["requestId"];
    }

    if (mCallbacks.sendToUI)
    {
        mCallbacks.sendToUI(reply.dump());
    }
}

void UiBackendBlendLayoutService::HandlePatchEffectLayout(const nlohmann::json& msg)
{
    if (!mCallbacks.saveEffectLayout)
    {
        return;
    }

    const nlohmann::json patch = msg.contains("layout") && msg["layout"].is_object() ? msg["layout"] : msg;
    const std::string layoutId =
        controller_detail::TrimWhitespace(msg.value("layoutId", patch.value("layoutId", patch.value("id", ""))));
    const std::string effectType =
        controller_detail::TrimWhitespace(msg.value("effectType", patch.value("effectType", "")));
    const std::string blendId = controller_detail::TrimWhitespace(msg.value("blendId", patch.value("blendId", "")));

    nlohmann::json merged = patch;

    if (!layoutId.empty() && mCallbacks.getLayoutById)
    {
        if (const auto existing = mCallbacks.getLayoutById(layoutId); existing && existing->is_object())
        {
            merged = *existing;

            for (const auto& [k, v] : patch.items())
            {
                if (k != "type" && k != "requestId")
                {
                    merged[k] = v;
                }
            }
        }
    }

    merged.erase("type");
    merged.erase("requestId");

    nlohmann::json savePayload{
        {"effectType", effectType.empty() ? merged.value("effectType", "") : effectType},
        {"layoutId", layoutId},
        {"layout", std::move(merged)},
    };

    if (!blendId.empty())
    {
        savePayload["blendId"] = blendId;
    }

    mCallbacks.saveEffectLayout(savePayload);
}
} // namespace guitarfx
