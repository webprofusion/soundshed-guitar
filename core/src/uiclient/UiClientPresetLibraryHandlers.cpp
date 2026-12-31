/**
 * UiClientPresetLibraryHandlers.cpp - The preset library: its list, folders, favourites, ratings,
 * recents and setlists, the composites and Multi-Rigs saved beside it, and the answers to a request
 * for one preset, its share archives or a pack's picture. The state and the preset that is playing
 * are in UiClientPresetHandlers.cpp.
 */

#include "uiclient/UiClient.h"
#include "uiclient/UiClientParsing.h"

#include "i18n/Strings.h"
#include "presets/PresetStorage.h"
#include "presets/PresetTypesJson.h"
#include "util/Base64.h"

#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient
{
namespace
{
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
} // namespace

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

void UiClient::RegisterPresetLibraryHandlers()
{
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

    // The details alone: the sound keeps its unsaved changes. A presetList follows.
    On("presetDetailsUpdated", [this](const nlohmann::json& m) {
        auto& s = mState;
        const auto name = m.value("name", std::string());

        if (s.activePreset && s.activePresetId == m.value("presetId", std::string()))
        {
            s.activePreset->name = name;
            s.activePreset->description = m.value("description", std::string());
            s.activePreset->tags = parse::StringArray(m, "tags");
            Notify(Topic::ActivePreset);
        }

        PostNotification({Notification::Kind::Info, Tr("presets.presetUpdated"), name});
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

                for (const auto& name : parse::StringArray(entry, "contents"))
                {
                    summary.contents += (summary.contents.empty() ? "" : "\n") + name;
                }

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
        s.setlistCursor = m.value("cursorIndex", s.setlistCursor);
        Notify(Topic::Setlists);
    });
}
} // namespace guitarfx::uiclient
