/**
 * UiClientPresetHandlers.cpp - The full state, the active preset and the preset library.
 */

#include "uiclient/Automation.h"
#include "uiclient/Riffs.h"
#include "uiclient/ThemeTokens.generated.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiClientParsing.h"

#include "i18n/Strings.h"
#include "presets/PresetStorage.h"
#include "presets/PresetTypesJson.h"
#include "util/Base64.h"

#include <algorithm>
#include <chrono>

namespace guitarfx::uiclient
{
namespace
{
/// A stored theme name as one this build knows (core/ui/ts/themes.ts), as theme-switcher.ts
/// normalises it: an earlier build's name becomes the theme it is now, anything else dark.
std::string NormalizeTheme(const std::string& theme)
{
    return std::string(theme::FindTheme(theme).id);
}
} // namespace

const CompositePreset* LoadedComposite(const MixerState& mixer)
{
    if (mixer.loadedCompositeId.empty())
    {
        return nullptr;
    }

    for (const auto& preset : mixer.compositePresets)
    {
        if (preset.id != mixer.loadedCompositeId)
        {
            continue;
        }

        auto saved = preset.presetIds;
        auto now = mixer.activePresetIds;
        std::sort(saved.begin(), saved.end());
        std::sort(now.begin(), now.end());
        return saved == now ? &preset : nullptr;
    }

    return nullptr;
}

namespace
{
void ApplyMixer(ClientState& state, const nlohmann::json& mixer)
{
    state.mixer.masterGain = mixer.value("masterGain", 1.0);
    state.mixer.mixGainDb = mixer.value("mixGainDb", 0.0);
    state.mixer.limiterEnabled = mixer.value("limiterEnabled", false);

    if (const auto unity = mixer.find("monoOutputUnity"); unity != mixer.end() && unity->is_boolean())
    {
        state.mixer.monoOutputUnity = unity->get<bool>();
    }

    state.mixer.activePresetIds = parse::StringArray(mixer, "activePresetIds");
    state.mixer.presetNames.clear();
    state.mixer.slots.clear();

    if (mixer.contains("presets") && mixer["presets"].is_object())
    {
        for (const auto& [id, config] : mixer["presets"].items())
        {
            state.mixer.presetNames[id] = config.is_object() ? config.value("name", id) : id;
            MixerSlot slot;
            slot.name = state.mixer.presetNames[id];

            if (config.is_object())
            {
                slot.mix = config.value("mix", 1.0);
                slot.pan = config.value("pan", 0.0);
                slot.mute = config.value("mute", false);
                slot.solo = config.value("solo", false);
                slot.inputSource = config.value("inputSource", std::string("all"));
            }

            state.mixer.slots[id] = slot;
        }
    }
}

void ApplyMetronome(MetronomeState& metronome, const nlohmann::json& json)
{
    metronome.bpm = json.value("bpm", metronome.bpm);
    metronome.enabled = json.value("enabled", metronome.enabled);
    metronome.editable = json.value("editable", metronome.editable);
    metronome.source = json.value("source", metronome.source);
    metronome.volumeDb = json.value("volumeDb", metronome.volumeDb);
    metronome.pan = json.value("pan", metronome.pan);
    metronome.clickType = json.value("clickType", metronome.clickType);
    metronome.beatPattern = json.value("beatPattern", metronome.beatPattern);
    metronome.timeSigNum = json.value("timeSigNum", metronome.timeSigNum);
    metronome.timeSigDen = json.value("timeSigDen", metronome.timeSigDen);
    metronome.grouping = json.value("grouping", metronome.grouping);
    metronome.subdivision = json.value("subdivision", metronome.subdivision);

    if (json.contains("clickTypes") && json["clickTypes"].is_array())
    {
        metronome.clickTypes.clear();

        for (const auto& entry : json["clickTypes"])
        {
            if (entry.is_object())
            {
                metronome.clickTypes.emplace_back(entry.value("id", ""), entry.value("label", entry.value("id", "")));
            }
        }
    }

    if (json.contains("subdivisions") && json["subdivisions"].is_array())
    {
        metronome.subdivisions.clear();

        for (const auto& entry : json["subdivisions"])
        {
            if (entry.is_object())
            {
                metronome.subdivisions.emplace_back(entry.value("id", ""), entry.value("ticksPerBeat", 1));
            }
        }
    }
}

/// Favourite riffs as demo clips, as core/ui/ts/demoAudio.ts lists them: each by its
/// preferred take (else its first), titled with a star.
std::vector<DemoClip> FavouriteRiffClips(const nlohmann::json& library)
{
    std::vector<DemoClip> clips;

    if (!library.contains("riffs") || !library["riffs"].is_array())
    {
        return clips;
    }

    for (const auto& riff : library["riffs"])
    {
        if (!riff.is_object() || !riff.value("favorite", false) || !riff.contains("takes") ||
            !riff["takes"].is_array() || riff["takes"].empty())
        {
            continue;
        }

        const auto& takes = riff["takes"];
        auto takeId = takes.front().is_object() ? takes.front().value("id", std::string{}) : std::string{};
        const auto preferred = riff.value("preferredTakeId", std::string{});

        for (const auto& take : takes)
        {
            if (!preferred.empty() && take.is_object() && take.value("id", std::string{}) == preferred)
            {
                takeId = preferred;
            }
        }

        if (!takeId.empty())
        {
            clips.push_back(
                {"riff:" + takeId, "\xE2\x98\x85 " + riff.value("title", std::string(Tr("common.riff"))), takeId});
        }
    }

    return clips;
}

std::vector<PresetFolder> ParseFolders(const nlohmann::json& folders)
{
    std::vector<PresetFolder> result;

    if (!folders.is_array())
    {
        return result;
    }

    for (const auto& folder : folders)
    {
        if (!folder.is_object())
        {
            continue;
        }

        PresetFolder parsed;
        parsed.id = folder.value("id", "");
        parsed.name = folder.value("name", parsed.id);
        parsed.presetIds = parse::StringArray(folder, "presetIds");

        if (folder.contains("children"))
        {
            parsed.children = ParseFolders(folder["children"]);
        }

        result.push_back(std::move(parsed));
    }

    return result;
}

/// The archive session a message reports, as presets/sanitize.ts applyPresetArchiveSessionState:
/// an active one keeps what it already knew for any field the message leaves out; anything else
/// (no key at all included) ends it.
void ApplyPresetArchiveSession(ClientState& state, const nlohmann::json* session)
{
    if (session == nullptr || !session->is_object() || !session->value("active", false))
    {
        state.presetArchiveSession.reset();
        return;
    }

    auto next = state.presetArchiveSession.value_or(ClientState::PresetArchiveSession{});

    if (const auto it = session->find("archiveName"); it != session->end() && it->is_string())
    {
        next.archiveName = it->get<std::string>();
    }

    if (const auto it = session->find("archiveKey"); it != session->end() && it->is_string())
    {
        next.archiveKey = it->get<std::string>();
    }

    if (const auto it = session->find("presetCount"); it != session->end() && it->is_number())
    {
        next.presetCount = it->get<int>();
    }

    state.presetArchiveSession = std::move(next);
}

const nlohmann::json* FindKey(const nlohmann::json& m, const char* key)
{
    const auto it = m.find(key);
    return it != m.end() ? &*it : nullptr;
}
} // namespace

void UiClient::ApplyRiffLibrary(const nlohmann::json& library)
{
    mState.demo.riffClips = FavouriteRiffClips(library);
    mState.riffs.known = true;
    mState.riffs.path = library.value("path", std::string{});
    mState.riffs.riffs = ParseRiffs(library);
    Notify(Topic::Demo);
    Notify(Topic::Riffs);
}

void UiClient::RequestPresetById(const std::string& presetId, std::function<void(std::optional<Preset>)> callback)
{
    if (presetId.empty() || !callback)
    {
        return;
    }

    const std::string requestId = "nanoq-preset-" + std::to_string(mNextPresetRequestId++);
    mPresetRequests[requestId] = std::move(callback);
    Send("getPresetById", {{"presetId", presetId}, {"requestId", requestId}});
}

void UiClient::RequestToneSharingPresetArchives(const std::string& presetId, ToneSharingArchivesCallback callback)
{
    if (presetId.empty() || !callback)
    {
        return;
    }

    const std::string requestId = "nanoq-tsarch-" + std::to_string(mNextPresetRequestId++);
    mToneSharingArchiveRequests[requestId] = std::move(callback);
    Send("buildToneSharingPresetArchives", {{"presetId", presetId}, {"requestId", requestId}});
}

void UiClient::RequestBrowsePackImage(PackImageCallback callback)
{
    if (!callback)
    {
        return;
    }

    const std::string requestId = "nanoq-packimg-" + std::to_string(mNextPresetRequestId++);
    mPackImageRequests[requestId] = std::move(callback);
    Send("browsePackImage", {{"requestId", requestId}});
}

void UiClient::RegisterPresetHandlers()
{
    On("state", [this](const nlohmann::json& m) {
        const auto started = std::chrono::steady_clock::now();
        auto& s = mState;
        const bool full = m.contains("appSettings");

        if (m.contains("preset") && m["preset"].is_object())
        {
            s.activePreset = parse::ParsePreset(m["preset"]);
            s.activePresetId = m.value("activePresetId", s.activePreset ? s.activePreset->id : std::string{});
            s.activeSceneId = m.value("activeSceneId", std::string{});
            s.UseActiveSceneGraph();
            Notify(Topic::ActivePreset);
        }

        if (m.contains("activePresetDirty"))
        {
            s.activePresetDirty = m.value("activePresetDirty", false);
            Notify(Topic::ActivePreset);
        }

        // Every state says whether an archive session is on (stateHandlers.ts).
        {
            const bool was = s.presetArchiveSession.has_value();
            ApplyPresetArchiveSession(s, FindKey(m, "presetArchiveSession"));

            if (was || s.presetArchiveSession)
            {
                Notify(Topic::PresetLibrary);
            }
        }

        if (m.contains("globalSignalChain") && m["globalSignalChain"].is_object())
        {
            s.globalChain = m["globalSignalChain"].get<GlobalSignalChainConfig>();
            Notify(Topic::GlobalChain);
        }

        if (m.contains("outputMuted"))
        {
            s.outputMuted = m.value("outputMuted", false);
            Notify(Topic::GlobalChain);
        }

        if (m.contains("mixer") && m["mixer"].is_object())
        {
            ApplyMixer(s, m["mixer"]);
            Notify(Topic::Mixer);
        }

        if (full)
        {
            s.haveState = true;
            s.appSettings = m["appSettings"].is_object() ? m["appSettings"] : nlohmann::json::object();
            s.theme = NormalizeTheme(s.appSettings.value("theme", s.theme));
            s.uiSettings = m.value("uiSettings", nlohmann::json::object());
            s.uiViewState = m.value("uiViewState", nlohmann::json::object());
            SyncLooperEnabled();

            // The automation slots, as they stand after an edit elsewhere (the registry comes
            // with getAutomation's answer).
            if (m.contains("automation") && m["automation"].is_array())
            {
                s.automation.slots = ParseAutomationSlots(m["automation"]);
                Notify(Topic::Automation);
            }

            // The blends a blend node can name: their name, mode and how many models they hold.
            if (const auto saved = m.find("customEffectLibrary"); saved != m.end())
            {
                s.customEffects = parse::CustomEffectLibrary(*saved);
            }

            s.blends.clear();

            if (m.contains("blendLibrary") && m["blendLibrary"].is_array())
            {
                for (const auto& b : m["blendLibrary"])
                {
                    if (!b.is_object() || !b.contains("id") || !b["id"].is_string())
                    {
                        continue;
                    }

                    BlendSummary blend;
                    blend.id = b["id"].get<std::string>();
                    blend.name = b.value("name", blend.id);

                    if (const auto c = b.find("category"); c != b.end() && c->is_string())
                    {
                        blend.category = c->get<std::string>();
                    }

                    if (b.value("blendMode", std::string()) == "snap")
                    {
                        blend.blendMode = "snap";
                    }

                    blend.factory = b.value("factory", false);

                    if (const auto t = b.find("toneGroupTitle"); t != b.end() && t->is_string())
                    {
                        blend.toneGroupTitle = t->get<std::string>();
                    }

                    const auto mappings = b.find("modelMappings");
                    const auto models = b.find("models");
                    blend.modelCount = mappings != b.end() && mappings->is_array() && !mappings->empty()
                                           ? mappings->size()
                                       : models != b.end() && models->is_array() ? models->size()
                                                                                 : 0;

                    if (mappings != b.end() && mappings->is_array() && !mappings->empty())
                    {
                        for (const auto& raw : *mappings)
                        {
                            if (!raw.is_object() || !raw.contains("id") || !raw["id"].is_string())
                            {
                                continue;
                            }

                            BlendModelMapping mapping;
                            mapping.modelId = raw["id"].get<std::string>();
                            mapping.parameterId = raw.value("parameterId", std::string());

                            if (const auto v = raw.find("parameterValue"); v != raw.end() && v->is_number())
                            {
                                mapping.parameterValue = v->get<double>();
                            }

                            if (const auto ps = raw.find("parameters"); ps != raw.end() && ps->is_object())
                            {
                                for (const auto& [key, value] : ps->items())
                                {
                                    if (value.is_number())
                                    {
                                        mapping.parameters[key] = value.get<double>();
                                    }
                                }
                            }

                            blend.mappings.push_back(std::move(mapping));
                        }
                    }
                    else if (models != b.end() && models->is_array())
                    {
                        for (const auto& id : *models)
                        {
                            if (id.is_string())
                            {
                                blend.mappings.push_back({id.get<std::string>(), {}, std::nullopt, {}});
                            }
                        }
                    }

                    if (const auto ps = b.find("parameters"); ps != b.end() && ps->is_array())
                    {
                        for (const auto& id : *ps)
                        {
                            if (id.is_string())
                            {
                                blend.parameters.push_back(id.get<std::string>());
                            }
                        }
                    }

                    s.blends.push_back(std::move(blend));
                }
            }

            const auto parseComposite = [](const nlohmann::json& d) -> std::optional<CompositeSummary> {
                if (!d.is_object() || !d.contains("id") || !d["id"].is_string())
                {
                    return std::nullopt;
                }

                CompositeSummary comp;
                comp.definition = DeserializeCompositeEffectDefinition(d);
                comp.id = comp.definition.id;
                comp.name = comp.definition.name.empty() ? comp.id : comp.definition.name;
                comp.category = comp.definition.category;
                comp.description = comp.definition.description;
                comp.paramCount = comp.definition.exposedParams.size();

                for (const auto& n : comp.definition.innerGraph.nodes)
                {
                    if (n.type == kNodeTypeInput || n.type == kNodeTypeOutput)
                    {
                        continue;
                    }

                    ++comp.effectCount;

                    if (!n.type.empty())
                    {
                        comp.innerEffectTypes.push_back(n.type);
                    }

                    if (const auto bid = n.config.find("blendId"); bid != n.config.end() && !bid->second.empty())
                    {
                        comp.innerBlendIds.push_back(bid->second);
                    }
                }

                return comp;
            };

            if (const auto cl = m.find("compositeLibrary"); cl != m.end() && cl->is_array())
            {
                s.composites.clear();

                for (const auto& d : *cl)
                {
                    if (auto comp = parseComposite(d))
                    {
                        s.composites.push_back(std::move(*comp));
                    }
                }
            }

            if (m.contains("environment") && m["environment"].is_object())
            {
                const auto& env = m["environment"];
                s.environment.standalone = env.value("standalone", true);
                s.environment.audioDeviceSettings = env.value("audioDeviceSettings", false);
                s.environment.nativeEditor = env.value("nativeEditor", false);
                s.environment.nativeEditorOnly = env.value("nativeEditorOnly", false);
                s.environment.runeNativeEditor = env.value("runeNativeEditor", false);
                s.environment.compareEditors = env.value("compareEditors", false);
                s.environment.language = env.value("language", "en");
                s.environment.languages.clear();

                for (const auto& language : env.value("languages", nlohmann::json::array()))
                {
                    s.environment.languages.push_back({language.value("code", ""), language.value("name", "")});
                }

                s.environment.version = env.value("version", "");
                s.environment.os = env.value("os", "");
                s.environment.cpu = env.value("cpu", "");
            }

            if (m.contains("metronome") && m["metronome"].is_object())
            {
                ApplyMetronome(s.metronome, m["metronome"]);
                Notify(Topic::Metronome);
            }

            if (m.contains("demoClips") && m["demoClips"].is_array())
            {
                s.demo.clips.clear();

                for (const auto& clip : m["demoClips"])
                {
                    if (clip.is_object())
                    {
                        s.demo.clips.push_back({clip.value("id", ""), clip.value("title", clip.value("id", "")), {}});
                    }
                }

                Notify(Topic::Demo);
            }

            if (m.contains("riffLibrary") && m["riffLibrary"].is_object())
            {
                ApplyRiffLibrary(m["riffLibrary"]);
            }

            Notify(Topic::Session);

            if (!mDeferredStartupSent)
            {
                mDeferredStartupPending = true;
            }

            mLastFullStateApplyMs =
                std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - started).count();
        }
    });

    On("presetLoaded", [this](const nlohmann::json& m) {
        auto& s = mState;

        if (m.contains("preset") && m["preset"].is_object())
        {
            s.activePreset = parse::ParsePreset(m["preset"]);

            if (s.activePreset)
            {
                s.activePresetId = s.activePreset->id;
            }
        }

        s.activeSceneId = m.value("sceneId", s.activeSceneId);
        s.UseActiveSceneGraph();
        s.activePresetDirty = m.value("activePresetDirty", false);

        if (m.contains("activePresetIds"))
        {
            s.mixer.activePresetIds = parse::StringArray(m, "activePresetIds");
            Notify(Topic::Mixer);
        }

        Notify(Topic::ActivePreset);
    });

    On("presetData", [this](const nlohmann::json& m) {
        const std::string requestId = m.value("requestId", std::string{});
        auto it = requestId.empty() ? mPresetRequests.end() : mPresetRequests.find(requestId);

        if (it == mPresetRequests.end())
        {
            return;
        }

        auto cb = std::move(it->second);
        mPresetRequests.erase(it);
        std::optional<Preset> parsed;

        if (m.contains("preset") && m["preset"].is_object())
        {
            parsed = parse::ParsePreset(m["preset"]);
        }

        cb(std::move(parsed));
    });

    On("toneSharingPresetArchives", [this](const nlohmann::json& m) {
        const std::string requestId = m.value("requestId", std::string{});
        auto it = requestId.empty() ? mToneSharingArchiveRequests.end() : mToneSharingArchiveRequests.find(requestId);

        if (it == mToneSharingArchiveRequests.end())
        {
            return;
        }

        auto cb = std::move(it->second);
        mToneSharingArchiveRequests.erase(it);

        const std::string error = m.value("error", std::string{});

        if (!error.empty())
        {
            cb({}, {}, error);
            return;
        }

        const auto pubBytes = util::DecodeBase64(m.value("publicBase64", std::string{}));
        const auto privBytes = util::DecodeBase64(m.value("privateBase64", std::string{}));

        if (pubBytes.empty() || privBytes.empty())
        {
            cb({}, {}, Tr("presets.unableToDecodePresetArchive"));
            return;
        }

        cb(std::string(pubBytes.begin(), pubBytes.end()), std::string(privBytes.begin(), privBytes.end()), {});
    });

    On("packImagePicked", [this](const nlohmann::json& m) {
        const std::string requestId = m.value("requestId", std::string{});
        auto it = requestId.empty() ? mPackImageRequests.end() : mPackImageRequests.find(requestId);

        if (it == mPackImageRequests.end())
        {
            return;
        }

        auto cb = std::move(it->second);
        mPackImageRequests.erase(it);

        if (m.value("cancelled", false))
        {
            cb({}, {}, {}, {});
            return;
        }

        const std::string error = m.value("error", std::string{});

        if (!error.empty())
        {
            cb({}, {}, {}, error);
            return;
        }

        const auto bytes = util::DecodeBase64(m.value("base64", std::string{}));

        if (bytes.empty())
        {
            cb({}, {}, {}, Tr("presets.theImageFileCouldNot"));
            return;
        }

        cb(m.value("fileName", std::string{}), m.value("mimeType", std::string{}),
           std::string(bytes.begin(), bytes.end()), {});
    });

    // ── Composite edit mode & composite library ──────────────────────────────
    const auto summaryFromDef = [](const CompositeEffectDefinition& def) {
        CompositeSummary comp;
        comp.definition = def;
        comp.id = def.id;
        comp.name = def.name.empty() ? def.id : def.name;
        comp.category = def.category;
        comp.description = def.description;
        comp.paramCount = def.exposedParams.size();

        for (const auto& n : def.innerGraph.nodes)
        {
            if (n.type == kNodeTypeInput || n.type == kNodeTypeOutput)
            {
                continue;
            }

            ++comp.effectCount;

            if (!n.type.empty())
            {
                comp.innerEffectTypes.push_back(n.type);
            }

            if (const auto bid = n.config.find("blendId"); bid != n.config.end() && !bid->second.empty())
            {
                comp.innerBlendIds.push_back(bid->second);
            }
        }

        return comp;
    };

    On("compositeLibrary", [this, summaryFromDef](const nlohmann::json& m) {
        if (const auto defs = m.find("definitions"); defs != m.end() && defs->is_array())
        {
            mState.composites.clear();

            for (const auto& d : *defs)
            {
                if (d.is_object() && d.contains("id") && d["id"].is_string())
                {
                    mState.composites.push_back(summaryFromDef(DeserializeCompositeEffectDefinition(d)));
                }
            }

            Notify(Topic::Catalog);
            Notify(Topic::Session);
        }
    });
    On("compositeDefinitionAdded", [this, summaryFromDef](const nlohmann::json& m) {
        if (const auto d = m.find("definition"); d != m.end() && d->is_object())
        {
            auto comp = summaryFromDef(DeserializeCompositeEffectDefinition(*d));
            auto it = std::find_if(mState.composites.begin(), mState.composites.end(),
                                   [&](const CompositeSummary& existing) { return existing.id == comp.id; });

            if (it != mState.composites.end())
            {
                *it = std::move(comp);
            }
            else
            {
                mState.composites.push_back(std::move(comp));
            }

            Notify(Topic::Catalog);
            Notify(Topic::Session);
        }
    });
    On("compositeDefinitionRemoved", [this](const nlohmann::json& m) {
        const std::string id = m.value("id", std::string());

        if (!id.empty())
        {
            mState.composites.erase(std::remove_if(mState.composites.begin(), mState.composites.end(),
                                                   [&](const CompositeSummary& existing) { return existing.id == id; }),
                                    mState.composites.end());
            Notify(Topic::Catalog);
            Notify(Topic::Session);
        }
    });

    // ── Multi-Rigs ──────────────────────────────────────────────────────────
    On("compositePresetList", [this](const nlohmann::json& m) {
        auto& list = mState.mixer.compositePresets;
        list.clear();

        for (const auto& entry : m.value("compositePresets", nlohmann::json::array()))
        {
            if (!entry.is_object())
            {
                continue;
            }

            CompositePreset preset;
            preset.id = entry.value("id", std::string());
            preset.name = entry.value("name", preset.id);
            preset.description = entry.value("description", std::string());
            preset.tags = parse::StringArray(entry, "tags");
            preset.mixGainDb = entry.value("mixGainDb", 0.0);

            for (const auto& slot : entry.value("slots", nlohmann::json::array()))
            {
                if (slot.is_object())
                {
                    preset.presetIds.push_back(slot.value("presetId", std::string()));
                }
            }

            list.push_back(std::move(preset));
        }

        mState.mixer.compositePresetsKnown = true;
        Notify(Topic::Mixer);
    });

    const auto noteComposite = [this](const nlohmann::json& m) {
        mState.mixer.loadedCompositeId = m.value("id", std::string());
        // A save or load changes the list's entry; ask for it again.
        Send("getCompositePresetList");
        Notify(Topic::Mixer);
    };
    On("compositePresetSaved", noteComposite);
    On("compositePresetLoaded", noteComposite);

    // A preset archive opened as the library for this session, or closed (presetHandlers.ts). The
    // engine sends the new library and state as well.
    On("presetArchiveSessionStarted", [this](const nlohmann::json& m) {
        ApplyPresetArchiveSession(mState, &m);
        Notify(Topic::PresetLibrary);
        PostNotification(
            {Notification::Kind::Info, Tr("presets.presetArchiveSessionStarted"), m.value("archiveName", "")});
    });

    On("presetArchiveSessionEnded", [this](const nlohmann::json&) {
        mState.presetArchiveSession.reset();
        Notify(Topic::PresetLibrary);
        PostNotification({Notification::Kind::Info, Tr("presets.presetArchiveSessionEnded"), ""});
    });

    On("presetArchiveSessionFailed", [this](const nlohmann::json& m) {
        PostNotification({Notification::Kind::Error, Tr("presets.presetArchiveSessionFailed"), m.value("message", "")});
    });

    On("presetDirtyChanged", [this](const nlohmann::json& m) {
        mState.activePresetDirty = m.value("dirty", false);
        Notify(Topic::ActivePreset);
    });

    On("presetData", [this](const nlohmann::json& m) {
        const std::string requestId = m.value("requestId", std::string{});
        auto it = requestId.empty() ? mPresetRequests.end() : mPresetRequests.find(requestId);

        if (it == mPresetRequests.end())
        {
            return;
        }

        auto cb = std::move(it->second);
        mPresetRequests.erase(it);
        std::optional<Preset> parsed;

        if (m.contains("preset") && m["preset"].is_object())
        {
            parsed = parse::ParsePreset(m["preset"]);
        }

        cb(std::move(parsed));
    });

    On("toneSharingPresetArchives", [this](const nlohmann::json& m) {
        const std::string requestId = m.value("requestId", std::string{});
        auto it = requestId.empty() ? mToneSharingArchiveRequests.end() : mToneSharingArchiveRequests.find(requestId);

        if (it == mToneSharingArchiveRequests.end())
        {
            return;
        }

        auto cb = std::move(it->second);
        mToneSharingArchiveRequests.erase(it);

        const std::string error = m.value("error", std::string{});

        if (!error.empty())
        {
            cb({}, {}, error);
            return;
        }

        const auto pubBytes = util::DecodeBase64(m.value("publicBase64", std::string{}));
        const auto privBytes = util::DecodeBase64(m.value("privateBase64", std::string{}));

        if (pubBytes.empty() || privBytes.empty())
        {
            cb({}, {}, Tr("presets.unableToDecodePresetArchive"));
            return;
        }

        cb(std::string(pubBytes.begin(), pubBytes.end()), std::string(privBytes.begin(), privBytes.end()), {});
    });

    On("packImagePicked", [this](const nlohmann::json& m) {
        const std::string requestId = m.value("requestId", std::string{});
        auto it = requestId.empty() ? mPackImageRequests.end() : mPackImageRequests.find(requestId);

        if (it == mPackImageRequests.end())
        {
            return;
        }

        auto cb = std::move(it->second);
        mPackImageRequests.erase(it);

        if (m.value("cancelled", false))
        {
            cb({}, {}, {}, {});
            return;
        }

        const std::string error = m.value("error", std::string{});

        if (!error.empty())
        {
            cb({}, {}, {}, error);
            return;
        }

        const auto bytes = util::DecodeBase64(m.value("base64", std::string{}));

        if (bytes.empty())
        {
            cb({}, {}, {}, Tr("presets.theImageFileCouldNot"));
            return;
        }

        cb(m.value("fileName", std::string{}), m.value("mimeType", std::string{}),
           std::string(bytes.begin(), bytes.end()), {});
    });

    On("presetSaved", [this](const nlohmann::json& m) {
        auto& s = mState;

        if (m.contains("preset") && m["preset"].is_object())
        {
            s.activePreset = parse::ParsePreset(m["preset"]);

            if (s.activePreset)
            {
                s.activePresetId = s.activePreset->id;
            }
        }

        s.activeSceneId = m.value("sceneId", s.activeSceneId);
        s.UseActiveSceneGraph();
        s.activePresetDirty = false;
        Notify(Topic::ActivePreset);
        PostNotification(
            {Notification::Kind::Info, Tr("common.presetSaved"), s.activePreset ? s.activePreset->name : ""});

        // A saved preset may be new, or renamed: the library list is the engine's to rebuild.
        Send("getPresetList");
    });

    On("presetList", [this](const nlohmann::json& m) {
        auto& list = mState.presetList;
        list.clear();

        if (m.contains("presets") && m["presets"].is_array())
        {
            for (const auto& entry : m["presets"])
            {
                if (!entry.is_object())
                {
                    continue;
                }

                PresetSummary summary;
                summary.id = entry.value("id", "");
                summary.name = entry.value("name", summary.id);
                summary.category = entry.value("category", "Factory");
                summary.source = entry.value("source", "");
                summary.description = entry.value("description", "");
                summary.tags = parse::StringArray(entry, "tags");

                if (!summary.id.empty())
                {
                    list.push_back(std::move(summary));
                }
            }
        }

        Notify(Topic::PresetLibrary);
    });

    On("presetFolders", [this](const nlohmann::json& m) {
        mState.presetFolders = ParseFolders(m.value("folders", nlohmann::json::array()));
        mState.activePresetFolderId = m.value("activeFolderId", "__all__");
        Notify(Topic::PresetLibrary);
    });

    On("presetFavorites", [this](const nlohmann::json& m) {
        mState.presetFavorites = parse::StringArray(m, "favorites");
        Notify(Topic::PresetLibrary);
    });

    On("presetRatings", [this](const nlohmann::json& m) {
        mState.presetRatings = m.value("ratings", nlohmann::json::object());
        Notify(Topic::PresetLibrary);
    });

    On("presetRecents", [this](const nlohmann::json& m) {
        mState.presetRecents = parse::StringArray(m, "presetIds");
        Notify(Topic::PresetLibrary);
    });

    On("setlists", [this](const nlohmann::json& m) {
        auto& s = mState;
        s.setlists.clear();

        if (m.contains("setlists") && m["setlists"].is_array())
        {
            for (const auto& entry : m["setlists"])
            {
                if (!entry.is_object())
                {
                    continue;
                }

                Setlist setlist;
                setlist.id = entry.value("id", "");
                setlist.name = entry.value("name", setlist.id);

                if (entry.contains("bank") && entry["bank"].is_number_integer())
                {
                    setlist.bank = entry["bank"].get<int>();
                }

                if (entry.contains("slots") && entry["slots"].is_array())
                {
                    for (const auto& slot : entry["slots"])
                    {
                        setlist.presetIds.push_back(slot.is_object() ? slot.value("presetId", "") : std::string{});
                    }
                }

                s.setlists.push_back(std::move(setlist));
            }
        }

        s.activeSetlistId = m.value("activeSetlistId", "");
        Notify(Topic::Setlists);
    });

    // Not part of "state": the engine sends it when the library changed since this client last
    // received it, and always right before the state that follows such a change.
    On("resourceLibrary", [this](const nlohmann::json& m) {
        if (m.contains("resourceLibrary") && m["resourceLibrary"].is_object())
        {
            const auto& lib = m["resourceLibrary"];
            mState.resources = parse::ResourceLibrary(lib);
            mState.resourcesKnown = true;

            ResourceStorageStats storage;

            if (const auto st = lib.find("storage"); st != lib.end() && st->is_object())
            {
                storage.appDataTotalBytes = st->value("appDataTotalBytes", std::uint64_t{0});
                storage.appDataNamBytes = st->value("appDataNamBytes", std::uint64_t{0});
                storage.appDataIrBytes = st->value("appDataIrBytes", std::uint64_t{0});
                storage.appDataUnusedBytes = st->value("appDataUnusedBytes", std::uint64_t{0});
                storage.appDataUnusedNamBytes = st->value("appDataUnusedNamBytes", std::uint64_t{0});
                storage.appDataUnusedIrBytes = st->value("appDataUnusedIrBytes", std::uint64_t{0});
                storage.appDataUnusedCount = st->value("appDataUnusedCount", 0);
            }

            mState.resourceStorage = storage;

            // Mirror scene-aware usage into resourceUsage so filters & delete checks have instant truth.
            mState.resourceUsage.clear();

            for (const auto& [type, list] : mState.resources)
            {
                for (const auto& r : list)
                {
                    ClientState::ResourceUsage u;
                    u.inUse = r.inUse;

                    if (!r.usedBy.empty())
                    {
                        u.detail = Tr("presets.usedBy", {{"usedBy", r.usedBy.front()}});

                        if (r.usedByCount > 1)
                        {
                            u.detail += Tr("common.more2", {{"usedByCount", r.usedByCount - 1}});
                        }
                    }

                    mState.resourceUsage[type + ":" + r.id] = std::move(u);
                }
            }

            Notify(Topic::Resources);
        }
    });

    On("riffLibraryState", [this](const nlohmann::json& m) {
        if (m.contains("library") && m["library"].is_object())
        {
            ApplyRiffLibrary(m["library"]);
        }
    });

    On("setlistCursorChanged", [this](const nlohmann::json& m) {
        mState.activeSetlistId = m.value("activeSetlistId", mState.activeSetlistId);
        mState.setlistCursor = m.value("cursorIndex", 0);
        Notify(Topic::Setlists);
    });

    // MIDI or host automation moved a node's parameter: mirror it into the working copy
    // this UI draws from, as the web UI does.
    On("signalPathNodeParamUpdated", [this](const nlohmann::json& m) {
        auto& s = mState;

        if (!s.activePreset)
        {
            return;
        }

        if (auto* node = s.activePreset->graph.FindNode(m.value("nodeId", "")))
        {
            node->params[m.value("key", "")] = m.value("value", 0.0);
            Notify(Topic::ActivePreset);
        }
    });

    On("signalPathNodeConfigUpdated", [this](const nlohmann::json& m) {
        auto& s = mState;

        if (!s.activePreset)
        {
            return;
        }

        if (auto* node = s.activePreset->graph.FindNode(m.value("nodeId", "")))
        {
            const auto key = m.value("key", "");
            const auto& value = m.contains("value") ? m["value"] : nlohmann::json();
            node->config[key] = value.is_string() ? value.get<std::string>() : value.dump();
            Notify(Topic::ActivePreset);
        }
    });

    // Another instance, or the other product, changed something shared: fetch it again.
    On("sharedSyncState", [this](const nlohmann::json& m) {
        if (m.contains("appSettings") && m["appSettings"].is_object())
        {
            mState.appSettings = m["appSettings"];
            Notify(Topic::Session);
        }
    });

    On("sharedSyncUpdated", [this](const nlohmann::json& m) {
        const auto domains = parse::StringArray(m, "domains");
        const auto touches = [&domains](const char* domain) {
            return domains.empty() || std::find(domains.begin(), domains.end(), domain) != domains.end();
        };

        if (touches("presetLibrary"))
        {
            Send("getPresetList");
        }

        if (touches("presetMetadata"))
        {
            Send("getPresetFolders");
            Send("getPresetFavorites");
            Send("getPresetRatings");
            Send("getPresetRecents");
        }

        if (touches("setlists"))
        {
            Send("getSetlists");
        }

        // The full state carries the settings, the library's revision, the blends and the custom
        // effects, so one request catches all of them up.
        if (touches("resourceLibrary") || touches("appSettings") || touches("blends") || touches("customEffects"))
        {
            Send("requestState");
        }

        if (touches("composites"))
        {
            Send("getCompositePresetList");
        }
    });
}
} // namespace guitarfx::uiclient
