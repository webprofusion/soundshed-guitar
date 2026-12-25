/**
 * UiClientLibraryHandlers.cpp - The effect catalog, effect presets, the resource library,
 * the global chain, settings and errors.
 */

#include "uiclient/UiClient.h"
#include "uiclient/FolderToneLookup.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/ResourceThumbnails.h"
#include "uiclient/ToneSharing.h"

#include "models/ContentHash.h"
#include "uiclient/UiClientParsing.h"
#include "uiclient/ThemeTokens.generated.h"

#include "i18n/Strings.h"
#include "presets/PresetTypesJson.h"

#include <algorithm>

namespace guitarfx::uiclient
{
namespace
{
/// One file of a folder listing or of an index query's page: the two replies carry the same rows.
ResourceFolderListing::File FolderFileFrom(const nlohmann::json& f)
{
    ResourceFolderListing::File file;
    file.name = f.value("name", "");
    file.path = f.value("path", "");
    file.resourceType = f.value("resourceType", "");
    file.displayName = f.value("displayName", "");
    file.category = f.value("category", "");
    file.sizeBytes = f.value("sizeBytes", std::int64_t{0});
    file.mtimeNs = f.value("mtimeNs", std::int64_t{0});
    file.inLibrary = f.value("alreadyInLibrary", false);
    file.libraryId = f.value("libraryId", "");
    file.libraryCrossRef = f.value("libraryCrossRef", false);
    file.indexEntryId = f.value("indexEntryId", "");
    file.contentHash = f.value("contentHash", "");
    file.indexStatus = f.value("indexStatus", "");
    file.duplicateCount = f.value("duplicateCount", 0);
    file.movedOrHasOtherCopy = f.value("movedOrHasOtherCopy", false);

    if (const auto othersIt = f.find("otherLocations"); othersIt != f.end() && othersIt->is_array())
    {
        for (const auto& o : *othersIt)
        {
            if (o.is_string() && !o.get<std::string>().empty())
            {
                file.otherLocations.push_back(o.get<std::string>());
            }
        }
    }

    if (const auto ext = f.find("externalMetadata"); ext != f.end() && ext->is_object())
    {
        file.externalMetadata = *ext;
    }

    if (const auto tagsIt = f.find("tags"); tagsIt != f.end() && tagsIt->is_array())
    {
        for (const auto& t : *tagsIt)
        {
            if (t.is_string() && !t.get<std::string>().empty())
            {
                file.tags.push_back(t.get<std::string>());
            }
        }
    }

    if (const auto meta = f.find("metadata"); meta != f.end() && meta->is_object())
    {
        file.metadata = *meta;
    }

    return file;
}
} // namespace

void UiClient::RegisterLibraryHandlers()
{
    On("effectCatalog", [this](const nlohmann::json& m) {
        mState.catalog = parse::EffectCatalog(m.value("catalog", nlohmann::json::array()));
        Notify(Topic::Catalog);
    });

    // The saved Custom Effects, after one is saved, renamed or deleted.
    On("customEffectLibrary", [this](const nlohmann::json& m) {
        mState.customEffects = parse::CustomEffectLibrary(m.value("entries", nlohmann::json::array()));
        Notify(Topic::Catalog);
    });

    On("effectPresets", [this](const nlohmann::json& m) {
        const auto read = [&m](const char* key, const char* source,
                               std::map<std::string, std::vector<EffectPresetInfo>>& presets) {
            presets.clear();

            if (!m.contains(key) || !m[key].is_object())
            {
                return;
            }

            for (const auto& [effectType, list] : m[key].items())
            {
                if (!list.is_array())
                {
                    continue;
                }

                auto& entries = presets[effectType];

                for (const auto& entry : list)
                {
                    if (entry.is_object())
                    {
                        entries.push_back(parse::EffectPreset(entry, source));
                    }
                }
            }
        };

        read("byEffectType", "custom", mState.customEffectPresets);
        read("factoryByEffectType", "factoryPack", mState.factoryPackEffectPresets);
        Notify(Topic::Catalog);
    });

    On("resourceImported", [this](const nlohmann::json& m) {
        const auto type = m.value("resourceType", "");
        const auto id = m.value("id", "");

        if (type.empty() || id.empty())
        {
            return;
        }

        auto& list = mState.resources[type];
        const auto it = std::find_if(list.begin(), list.end(), [&id](const LibraryResource& r) { return r.id == id; });
        LibraryResource& entry = it != list.end() ? *it : list.emplace_back();
        entry.id = id;
        entry.type = type;
        entry.name = m.value("name", entry.name.empty() ? id : entry.name);
        entry.filePath = m.value("filePath", entry.filePath);
        // An import has just written or found the file. An edit (answered with this message too)
        // says whether it is there.
        entry.fileMissing = m.value("fileMissing", false);

        if (const auto requestId = m.value("requestId", ""); !requestId.empty())
        {
            mState.resourceImports[requestId] = {ResourceImport::Status::Imported, type, id, {}};
        }

        Notify(Topic::Resources);
    });

    // A failed import, export as IR or local save. The engine sends an `error` in the same words
    // just before this one, so the notification it left is what tells a failure nobody waits on.
    // For a request of ours it is taken back: whoever waits on the request shows the failure.
    On("resourceImportFailed", [this](const nlohmann::json& m) {
        const auto requestId = m.value("requestId", "");
        const auto title = m.value("message", std::string(Tr("common.importFailed")));
        const auto detail = m.value("detail", "");
        const auto asked = mState.resourceImports.find(requestId);
        const bool awaited =
            asked != mState.resourceImports.end() && asked->second.status == ResourceImport::Status::Importing;
        const bool posted = !mNotifications.empty() && mNotifications.back().kind == Notification::Kind::Error &&
                            mNotifications.back().title == title && mNotifications.back().detail == detail;

        if (awaited && posted)
        {
            mNotifications.pop_back();
        }
        else if (!awaited && !posted)
        {
            PostNotification({Notification::Kind::Error, title, detail});
        }

        if (!requestId.empty())
        {
            auto& import = mState.resourceImports[requestId];
            import.status = ResourceImport::Status::Failed;
            import.detail = m.value("detail", m.value("message", std::string(Tr("library.theImportFailed"))));
            Notify(Topic::Resources);
        }
    });

    // ── The resource browser's folders (ResourceFolderScanner) ──
    On("resourceFolderListing", [this](const nlohmann::json& m) {
        ResourceFolderListing listing;
        listing.path = m.value("path", "");
        listing.parent = m.value("parent", "");
        listing.name = m.value("name", "");
        listing.truncated = m.value("truncated", false);

        for (const auto& d : m.value("dirs", nlohmann::json::array()))
        {
            if (d.is_object())
            {
                listing.dirs.push_back({d.value("name", ""), d.value("path", "")});
            }
        }

        for (const auto& f : m.value("files", nlohmann::json::array()))
        {
            if (!f.is_object())
            {
                continue;
            }

            listing.files.push_back(FolderFileFrom(f));
        }

        mState.resourceFolder = std::move(listing);
        Notify(Topic::ResourceFolders);
    });

    On("resourceFolderMetadata", [this](const nlohmann::json& m) {
        // Parsed in batches after the listing: the files' metadata, by path.
        if (m.value("path", "") != mState.resourceFolder.path)
        {
            return;
        }

        for (const auto& item : m.value("items", nlohmann::json::array()))
        {
            if (!item.is_object())
            {
                continue;
            }

            const auto path = item.value("path", "");

            for (auto& file : mState.resourceFolder.files)
            {
                if (file.path == path)
                {
                    if (const auto meta = item.find("metadata"); meta != item.end() && meta->is_object())
                    {
                        file.metadata = *meta;
                    }
                }
            }
        }

        Notify(Topic::ResourceFolders);
    });

    On("resourceFolderListingFailed", [this](const nlohmann::json& m) {
        mState.resourceFolder = {};
        mState.resourceFolder.path = m.value("path", "");
        mState.resourceFolder.error = m.value("message", std::string(Tr("library.theFolderCouldNotBe")));
        Notify(Topic::ResourceFolders);
    });

    On("resourceFileContentHash", [this](const nlohmann::json& m) {
        // hashResourceFile's answer, for the Folder tab's lookups (FolderToneLookup.h).
        const auto hash = m.value("contentHash", std::string());
        mState.resourceFileHashes[FolderPathKey(m.value("path", std::string()))] =
            IsContentHash(hash) ? hash : std::string();
        Notify(Topic::ResourceFolders);
    });

    On("localIndexStatus", [this](const nlohmann::json& m) {
        LocalIndexStatus st;
        st.known = true;
        st.maintenanceAvailable = m.value("maintenanceAvailable", false);
        st.running = m.value("running", false);
        st.scanned = m.value("scanned", std::int64_t{0});
        st.hashed = m.value("hashed", std::int64_t{0});
        st.skipped = m.value("skipped", std::int64_t{0});

        if (const auto stats = m.find("stats"); stats != m.end() && stats->is_object())
        {
            st.totalEntries = stats->value("totalEntries", std::int64_t{0});
            st.presentLocations = stats->value("presentLocations", std::int64_t{0});
            st.offlineLocations = stats->value("offlineLocations", std::int64_t{0});
            st.missingLocations = stats->value("missingLocations", std::int64_t{0});
            st.duplicateEntries = stats->value("duplicateEntries", std::int64_t{0});
        }

        if (const auto facets = m.find("facets"); facets != m.end() && facets->is_object())
        {
            st.facets.known = true;

            if (const auto cats = facets->find("categories"); cats != facets->end() && cats->is_array())
            {
                for (const auto& entry : *cats)
                {
                    if (!entry.is_object())
                    {
                        continue;
                    }

                    const auto type = entry.value("resourceType", std::string());
                    const int count = entry.value("count", 0);

                    if ((type == "nam" || type == "ir") && count > 0)
                    {
                        st.facets.categories.push_back({type, entry.value("category", std::string()), count});
                    }
                }
            }

            const auto parseTags = [&](const char* key, std::vector<std::pair<std::string, int>>& out) {
                if (const auto tc = facets->find(key); tc != facets->end() && tc->is_array())
                {
                    for (const auto& pair : *tc)
                    {
                        if (pair.is_array() && pair.size() == 2 && pair[0].is_string() && pair[1].is_number_integer())
                        {
                            out.emplace_back(pair[0].get<std::string>(), pair[1].get<int>());
                        }
                    }
                }
            };
            parseTags("tagCounts", st.facets.tagCounts);
            parseTags("namTagCounts", st.facets.namTagCounts);
            parseTags("irTagCounts", st.facets.irTagCounts);
        }
        else
        {
            // Progress ticks during a scan omit facets: keep the last known aggregated set.
            st.facets = mState.localIndex.facets;
        }

        mState.localIndex = std::move(st);
        Notify(Topic::ResourceFolders);
    });

    On("localIndexResults", [this](const nlohmann::json& m) {
        LocalIndexResults res;
        res.requestId = m.value("requestId", "");
        res.scope = m.value("scope", "all");
        res.folderPath = m.value("folderPath", "");
        res.status = m.value("status", "");
        res.duplicatesOnly = m.value("duplicatesOnly", false);
        // An engine that pages says how many match in all; one that does not sends everything.
        res.total = m.contains("total") && m["total"].is_number_integer() ? m["total"].get<int>() : -1;
        res.offset = m.value("offset", 0);
        res.hasMore = res.total >= 0 && m.value("hasMore", false);

        for (const auto& f : m.value("files", nlohmann::json::array()))
        {
            if (!f.is_object())
            {
                continue;
            }

            res.files.push_back(FolderFileFrom(f));
        }

        if (const auto tc = m.find("tagCounts"); tc != m.end() && tc->is_array())
        {
            for (const auto& pair : *tc)
            {
                if (pair.is_array() && pair.size() == 2 && pair[0].is_string() && pair[1].is_number_integer())
                {
                    res.tagCounts.emplace_back(pair[0].get<std::string>(), pair[1].get<int>());
                }
            }
        }

        mState.localIndexResults = std::move(res);
        Notify(Topic::ResourceFolders);
    });

    On("resourceFolderPicked", [this](const nlohmann::json& m) {
        if (m.value("success", false))
        {
            mState.pickedResourceFolder = m.value("path", "");
            Notify(Topic::ResourceFolders);
        }
    });

    // The pictures library resources show in the resource browser (ResourceThumbnails.h).
    On("resourceThumbnails", [this](const nlohmann::json& m) {
        mThumbnails->Apply(m);
        Notify(Topic::Thumbnails);
    });

    On("resourceRemoved", [this](const nlohmann::json& m) {
        const auto type = m.value("resourceType", "");
        const auto id = m.value("id", "");
        auto& list = mState.resources[type];
        list.erase(std::remove_if(list.begin(), list.end(), [&id](const LibraryResource& r) { return r.id == id; }),
                   list.end());
        Notify(Topic::Resources);
    });

    On("globalChain", [this](const nlohmann::json& m) {
        if (m.contains("config") && m["config"].is_object())
        {
            mState.globalChain = m["config"].get<GlobalSignalChainConfig>();
            Notify(Topic::GlobalChain);
        }
    });

    On("inputModeChanged", [this](const nlohmann::json& m) {
        mState.globalChain.monoMode = m.value("monoMode", mState.globalChain.monoMode);
        mState.globalChain.inputChannel = m.value("inputChannel", mState.globalChain.inputChannel);
        mState.globalChain.dualMono = m.value("dualMono", mState.globalChain.dualMono);
        auto& caps = mState.inputCapabilities;
        caps.known = true;
        caps.hostControlled = m.value("hostControlled", caps.hostControlled);
        caps.inputChannels = m.value("inputChannels", caps.inputChannels);
        caps.outputChannels = m.value("outputChannels", caps.outputChannels);
        caps.effectiveMode = m.value("effectiveMode", caps.effectiveMode);
        caps.dualMonoShared = m.value("dualMonoShared", caps.dualMonoShared);
        mState.otherInputHint.activeChannel = -1;
        Notify(Topic::GlobalChain);
    });

    On("otherInputSignalDetected", [this](const nlohmann::json& m) {
        auto& hint = mState.otherInputHint;
        hint.activeChannel = m.value("activeChannel", -1);
        hint.selectedChannel = m.value("selectedChannel", -1);
        hint.suggestedMode = m.value("suggestedMode", std::string{});
        ++hint.serial;
        Notify(Topic::GlobalChain);
    });

    // The player stopped, or is heard now.
    On("otherInputSignalEnded", [this](const nlohmann::json&) {
        mState.otherInputHint.activeChannel = -1;
        Notify(Topic::GlobalChain);
    });

    On("outputMutedChanged", [this](const nlohmann::json& m) {
        mState.outputMuted = m.value("muted", false);
        Notify(Topic::GlobalChain);
    });

    // One app setting the engine changed itself (a resource favourite).
    On("appSettingChanged", [this](const nlohmann::json& m) {
        const auto key = m.value("key", std::string{});

        if (!key.empty())
        {
            mState.appSettings[key] = m.contains("value") ? m["value"] : nlohmann::json();
            Notify(Topic::Session);
            SyncLooperEnabled();
        }
    });

    On("theme", [this](const nlohmann::json& m) {
        mState.theme = std::string(theme::FindTheme(m.value("theme", "dark")).id);
        Notify(Topic::Session);
    });

    On("error", [this](const nlohmann::json& m) {
        PostNotification({Notification::Kind::Error, m.value("message", "Error"), m.value("detail", "")});
        // A capture the engine refused (busy, no audio device) never started: the dialog's
        // Record button would otherwise wait on it.
        auto& capture = mState.riffs.capture;

        if (m.value("message", "") == Tr("engine.riffCapture") &&
            (capture.phase == RiffCapture::Phase::Armed || capture.phase == RiffCapture::Phase::Recording))
        {
            capture = RiffCapture{};
            Notify(Topic::Riffs);
        }
    });

    // Tone sharing installs. A failure's reason also arrives as the engine's own error.
    On("presetArchivesInstalled", [this](const nlohmann::json& m) {
        auto& install = mState.toneInstalls[m.value("entryId", std::string{})];
        install.status = ToneInstall::Status::Installed;
        install.detail.clear();
        install.presetIds.clear();

        for (const auto& id : m.value("presetIds", nlohmann::json::array()))
        {
            if (id.is_string())
            {
                install.presetIds.push_back(id.get<std::string>());
            }
        }

        // Models it uses that could not be downloaded, their slots left empty: named in a notice
        // that stays until it is read, as the web's install.ts.
        std::vector<std::string> missing;

        for (const auto& name : m.value("missingRemote", nlohmann::json::array()))
        {
            if (name.is_string() && std::find(missing.begin(), missing.end(), name.get<std::string>()) == missing.end())
            {
                missing.push_back(name.get<std::string>());
            }
        }

        if (!missing.empty())
        {
            PostNotification({Notification::Kind::Alert, Tr("common.someModelsAreMissing"),
                              tones::MissingModelsNotice(install.presetIds.size(), missing)});
        }

        Notify(Topic::Tones);
    });

    // An export through the engine's save dialog: the web UI's notices (messages/presetHandlers.ts).
    On("presetExportSaved", [this](const nlohmann::json& m) {
        PostNotification({Notification::Kind::Info, Tr("common.presetExported"), m.value("path", std::string{})});

        for (const auto& warning : m.value("warnings", nlohmann::json::array()))
        {
            if (warning.is_string() && !warning.get<std::string>().empty())
            {
                PostNotification({Notification::Kind::Info, Tr("common.exportWarning"), warning.get<std::string>()});
            }
        }
    });

    On("presetExportFailed", [this](const nlohmann::json& m) {
        if (m.value("canceled", false))
        {
            return;
        }

        PostNotification(
            {Notification::Kind::Error, Tr("presets.presetExportFailed"), m.value("message", std::string{})});
    });

    On("presetArchivesInstallFailed", [this](const nlohmann::json& m) {
        auto& install = mState.toneInstalls[m.value("entryId", std::string{})];
        install.status = ToneInstall::Status::Failed;
        install.detail = m.value("detail", m.value("message", std::string{}));
        Notify(Topic::Tones);
    });

    On("installedPresetArchiveDeleted", [this](const nlohmann::json& m) {
        mState.toneInstalls.erase(m.value("id", std::string{}));
        Notify(Topic::Tones);
    });

    // exportLibraryArchive's answer, and what it could not carry, as the web UI shows them.
    On("libraryExportSaved", [this](const nlohmann::json& m) {
        PostNotification({Notification::Kind::Info, Tr("library.libraryExported"), m.value("path", "")});

        if (const auto warnings = m.find("warnings"); warnings != m.end() && warnings->is_array())
        {
            for (const auto& warning : *warnings)
            {
                if (warning.is_string() && !warning.get<std::string>().empty())
                {
                    PostNotification(
                        {Notification::Kind::Error, Tr("common.exportWarning"), warning.get<std::string>()});
                }
            }
        }
    });

    On("libraryExportFailed", [this](const nlohmann::json& m) {
        if (m.value("canceled", false))
        {
            return;
        }

        PostNotification({Notification::Kind::Error, Tr("library.libraryExportFailed"), m.value("message", "")});
    });

    // What a delete, a bulk delete or "Remove unused" did: kept for the page that asked, which
    // says it (models_irs::CleanupResultText).
    On("resourceCleanupResult", [this](const nlohmann::json& m) {
        auto& result = MutableState().resourceCleanup;
        result.requested = m.value("requested", 0);
        result.removed = m.value("removed", 0);
        result.skipped = m.value("skipped", 0);
        result.skippedUsed = m.value("skippedUsed", 0);
        ++result.serial;
        PostNotification({Notification::Kind::Info,
                          models_irs::CleanupResultText(result.removed, result.skipped, result.skippedUsed),
                          {}});
        // The engine already broadcasts the updated library before sending resourceCleanupResult.
        Notify(Topic::Resources);
    });

    On("resourceDeleteFailed", [this](const nlohmann::json& m) {
        PostNotification({Notification::Kind::Error, m.value("message", "Could not delete"), m.value("detail", "")});
    });

    On("resourceUsageInfo", [this](const nlohmann::json& m) {
        ClientState::ResourceUsage usage;
        usage.inUse = m.value("inUse", false);
        usage.detail = m.value("detail", std::string());

        if (usage.detail.empty() && usage.inUse)
        {
            const auto preset = m.value("presetName", std::string());
            const auto blend = m.value("blendName", std::string());
            usage.detail = !preset.empty()  ? Tr("library.usedByPreset2", {{"preset", preset}})
                           : !blend.empty() ? Tr("library.usedByBlend", {{"blend", blend}})
                                            : Tr("common.inUse2");
        }

        MutableState().resourceUsage[m.value("resourceType", std::string()) + ":" + m.value("id", std::string())] =
            usage;
        Notify(Topic::Resources);
    });

    On("hostedPluginResourceLoadFailed", [this](const nlohmann::json& m) {
        MutableState().pluginLoadsPending.erase(m.value("nodeId", ""));
        MutableState().pluginLoadFailures[m.value("nodeId", "")] = {
            m.value("resourceId", std::string()), m.value("filePath", std::string()), m.value("message", std::string()),
            m.value("errorCode", std::string())};
        Notify(Topic::ActivePreset);
        PostNotification({Notification::Kind::Error, Tr("library.pluginFailedToLoad"), m.value("message", "")});
    });

    // A plugin loaded, or the file dialog for one was cancelled: the node is no longer loading.
    On("hostedPluginResourceLoadCompleted", [this](const nlohmann::json& m) {
        MutableState().pluginLoadsPending.erase(m.value("nodeId", ""));
        MutableState().pluginLoadFailures.erase(m.value("nodeId", ""));
        Notify(Topic::ActivePreset);
    });
    On("nodeResourceBrowseCancelled", [this](const nlohmann::json& m) {
        if (MutableState().pluginLoadsPending.erase(m.value("nodeId", "")) > 0)
        {
            Notify(Topic::ActivePreset);
        }
    });
}
} // namespace guitarfx::uiclient
