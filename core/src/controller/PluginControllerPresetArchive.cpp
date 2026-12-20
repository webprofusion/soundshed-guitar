/**
 * PluginControllerPresetArchive.cpp - Factory archives and preset-archive
 * sessions.
 *
 * A session mounts an archive as a temporary library: its presets and
 * resources become visible without being written into the user's own library,
 * and ending the session takes them away again. Everything an archive
 * contributes is namespaced by an archive key so it can be withdrawn cleanly.
 */

#include "PluginController.h"

#include "util/Base64.h"

#include "controller/internal/BlendSupport.h"
#include "controller/internal/EffectPresetArchiveSupport.h"
#include "controller/internal/IrResourceCategory.h"
#include "controller/internal/NamResourceMetadata.h"
#include "controller/internal/PresetArchiveSupport.h"
#include "presets/PresetStorage.h"
#include "resources/ResourceLibrary.h"
#include "util/FileIO.h"
#include "util/LongPath.h"
#include "util/PathEncoding.h"
#include "util/PathSanitizer.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cstdint>
#include <fstream>
#include <unordered_map>
#include <unordered_set>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
/// An archive file's size and write time, which change with any new copy of it: null when either
/// can't be read.
nlohmann::json FactoryArchiveFileStamp(const std::filesystem::path& path)
{
    std::error_code sizeEc;
    std::error_code timeEc;
    const auto size = std::filesystem::file_size(util::LongPathSafe(path), sizeEc);
    const auto time = std::filesystem::last_write_time(util::LongPathSafe(path), timeEc);

    if (sizeEc || timeEc)
    {
        return nullptr;
    }

    return {{"size", size}, {"time", static_cast<std::int64_t>(time.time_since_epoch().count())}};
}
} // namespace

bool PluginController::IsFactoryPresetArchiveLoadingEnabled() const
{
    const auto it = mAppSettings.find(kFactoryArchiveLoadingEnabledSettingKey);

    if (it == mAppSettings.end() || !it->is_boolean())
    {
        return true;
    }

    return it->get<bool>();
}

bool PluginController::IsPresetArchiveSessionActive() const
{
    return mPresetArchiveSession.has_value();
}

std::filesystem::path PluginController::GetEffectiveUserPresetDirectory() const
{
    if (mPresetArchiveSession)
    {
        return mPresetArchiveSession->presetDir;
    }

    return mUserPresetsPath;
}

std::filesystem::path PluginController::GetEffectiveSettingsDirectory() const
{
    if (mPresetArchiveSession)
    {
        return mPresetArchiveSession->rootPath;
    }

    return mFileSystem.ResolveSettingsDirectory();
}

void PluginController::RefreshPresetLibraryViews()
{
    HandleGetPresetListRequest();
    HandleGetPresetFoldersRequest();
    HandleGetPresetFavoritesRequest();
    HandleGetPresetRatingsRequest();
    HandleGetSetlistsRequest();
}

void PluginController::SendPresetArchiveSessionStateToUI(const char* messageType, const std::string& detail)
{
    nlohmann::json message;
    message["type"] = messageType == nullptr ? "presetArchiveSessionState" : messageType;
    message["active"] = IsPresetArchiveSessionActive();

    if (mPresetArchiveSession)
    {
        message["archiveName"] = mPresetArchiveSession->archiveName;
        message["archiveKey"] = mPresetArchiveSession->archiveKey;
        message["presetCount"] = mPresetArchiveSession->presetCount;
    }

    if (!detail.empty())
    {
        message["detail"] = detail;
    }

    SendMessageToUI(message.dump());
}

void PluginController::StartPresetArchiveSession(const std::string& archiveFileName,
                                                 const std::vector<std::uint8_t>& archiveBytes)
{
    std::string parseError;
    auto parsedOpt = ParseFactoryPresetArchive(util::PathFromUtf8(archiveFileName), archiveBytes, parseError);

    if (!parsedOpt)
    {
        throw std::runtime_error(parseError.empty() ? "Failed to parse preset archive" : parseError);
    }

    auto parsed = std::move(*parsedOpt);

    if (parsed.presets.empty())
    {
        throw std::runtime_error("Archive contains no presets");
    }

    if (!parsed.remoteResources.empty())
    {
        throw std::runtime_error("Archive session mode does not support remote (provider-linked) resources yet");
    }

    if (IsPresetArchiveSessionActive())
    {
        EndPresetArchiveSession(false);
    }

    const auto settingsDir = mFileSystem.ResolveSettingsDirectory();
    const std::string archiveKeyBase = BuildFactoryArchiveKey(util::PathFromUtf8(archiveFileName));
    const std::string sessionStamp = std::to_string(
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count());
    const std::string archiveKey = archiveKeyBase + "-" + sessionStamp;
    const auto sessionRoot = settingsDir / kPresetArchiveSessionRootFolder / archiveKey;
    const auto presetDir = sessionRoot / "presets" / "user";
    const auto resourceContentDir =
        sessionRoot / "resources" / "content" / kPresetArchiveSessionResourceProvider / archiveKey;

    std::error_code ec;
    std::filesystem::remove_all(sessionRoot, ec);
    [[maybe_unused]] const auto ensuredPresetDir = mFileSystem.EnsureDirectory(presetDir);
    [[maybe_unused]] const auto ensuredResourceDir = mFileSystem.EnsureDirectory(resourceContentDir);

    std::unordered_map<std::string, std::string> resourceIdMap;

    for (const auto& resource : parsed.resources)
    {
        const std::string scopedResourceId = BuildScopedPresetArchiveSessionId(archiveKey, resource.id);
        std::string resolvedName = resource.fileName.empty() ? resource.id : resource.fileName;
        resolvedName = util::SanitizeFilename(resolvedName);

        if (resolvedName.empty())
        {
            resolvedName = scopedResourceId + (resource.type == "ir" ? ".wav" : ".nam");
        }

        const auto targetPath = resourceContentDir / resolvedName;

        if (!WriteFile(targetPath, resource.bytes))
        {
            throw std::runtime_error("Failed to extract archive resource: " + resolvedName);
        }

        resourceIdMap[resource.id] = scopedResourceId;

        LibraryResource libraryResource;
        libraryResource.type = resource.type;
        libraryResource.id = scopedResourceId;
        libraryResource.name = resource.name.empty() ? resource.id : resource.name;
        libraryResource.category = resource.category;
        libraryResource.description = "Session-only preset archive resource";
        libraryResource.filePath = targetPath;
        libraryResource.hash = resource.hash;
        libraryResource.metadata["provider"] = kPresetArchiveSessionResourceProvider;
        libraryResource.metadata["archiveName"] = archiveFileName;
        libraryResource.metadata["archiveKey"] = archiveKey;
        libraryResource.metadata["originalId"] = resource.id;

        if (resource.type == "nam")
        {
            EnrichNamResourceMetadata(libraryResource, targetPath);
        }

        RefreshContentHashMetadata(libraryResource);
        libraryResource.category = ResolveResourceLibraryCategory(libraryResource, libraryResource.category);
        mResourceLibrary.AddResource(libraryResource);
    }

    std::unordered_map<std::string, std::string> blendIdMap;
    mPresetArchiveSessionBlends = nlohmann::json::array();

    for (auto blend : parsed.blends)
    {
        const std::string originalBlendId = blend.value("id", "");

        if (originalBlendId.empty())
        {
            continue;
        }

        const std::string scopedBlendId = BuildScopedPresetArchiveSessionId(archiveKey, originalBlendId);
        blendIdMap[originalBlendId] = scopedBlendId;
        blend["id"] = scopedBlendId;

        if (blend.contains("models") && blend["models"].is_array())
        {
            for (auto& modelId : blend["models"])
            {
                if (!modelId.is_string())
                {
                    continue;
                }

                const auto mapped = resourceIdMap.find(modelId.get<std::string>());

                if (mapped != resourceIdMap.end())
                {
                    modelId = mapped->second;
                }
            }
        }

        if (blend.contains("modelMappings") && blend["modelMappings"].is_array())
        {
            for (auto& mapping : blend["modelMappings"])
            {
                if (!mapping.is_object())
                {
                    continue;
                }

                const auto mapped = resourceIdMap.find(mapping.value("id", ""));

                if (mapped != resourceIdMap.end())
                {
                    mapping["id"] = mapped->second;
                }
            }
        }

        mPresetArchiveSessionBlends.push_back(std::move(blend));
    }

    // Session blends play the session's own models, so they are never stored; see
    // MergeTransientBlends().
    MergeTransientBlends();

    std::unordered_map<std::string, std::string> presetIdMap;
    std::optional<Preset> firstPreset;

    for (auto preset : parsed.presets)
    {
        RemapPresetArchiveReferences(preset, resourceIdMap, blendIdMap);
        NormalizePresetScenes(preset);

        const std::string sourcePresetId =
            preset.id.empty() ? (preset.name.empty() ? "preset" : preset.name) : preset.id;
        const std::string scopedPresetId = BuildScopedPresetArchiveSessionId(archiveKey, sourcePresetId);
        presetIdMap[sourcePresetId] = scopedPresetId;

        preset.id = scopedPresetId;

        if (preset.category.empty())
        {
            preset.category = "Imported";
        }

        const auto presetPath = presetDir / (preset.id + ".json");

        if (!PresetStorage::SaveToFile(preset, presetPath))
        {
            throw std::runtime_error("Failed to write session preset: " + preset.name);
        }

        if (!firstPreset.has_value())
        {
            firstPreset = preset;
        }
    }

    nlohmann::json presetFoldersPayload = nlohmann::json::object();
    presetFoldersPayload["folders"] = BuildPresetArchiveSessionFolders(archiveKey, parsed.presetFolders, presetIdMap);
    presetFoldersPayload["activeFolderId"] = "__all__";

    mPresetArchiveSession = PresetArchiveSessionState{
        archiveKey,         util::PathToUtf8(util::PathFromUtf8(archiveFileName).filename()), sessionRoot, presetDir,
        presetIdMap.size(),
    };
    mPresetArchiveSession->folders = std::move(presetFoldersPayload);

    ClearActivePresetMixerState();
    mActivePreset.reset();
    mActivePresetId.clear();
    mActivePresetJson.clear();
    mActiveSceneId.clear();

    if (firstPreset)
    {
        ApplyBlendDefinitions(*firstPreset);

        if (!SetPresetActiveScene(*firstPreset, "", &mActiveSceneId))
        {
            mActiveSceneId = GetDefaultPresetSceneId(*firstPreset);
        }

        mActivePresetId = firstPreset->id;
        ApplyPreset(*firstPreset);
    }
    else
    {
        LoadFallbackPreset();
    }

    InvalidateResourceUsageIndex();
    mPendingStateBroadcast = true;
    BroadcastState();
    RefreshPresetLibraryViews();
    SendPresetArchiveSessionStateToUI("presetArchiveSessionStarted");
}

void PluginController::EndPresetArchiveSession(bool notifyUi)
{
    if (!mPresetArchiveSession)
    {
        return;
    }

    const auto sessionRoot = mPresetArchiveSession->rootPath;
    mPresetArchiveSession.reset();

    std::error_code ec;
    std::filesystem::remove_all(sessionRoot, ec);

    mPresetArchiveSessionBlends = nlohmann::json::array();
    LoadResourceLibraries();
    LoadBlendLibrary();
    LoadFactoryPresetArchives();
    InvalidateResourceUsageIndex();

    ClearActivePresetMixerState();
    mActivePreset.reset();
    mActivePresetId.clear();
    mActivePresetJson.clear();
    mActiveSceneId.clear();
    LoadLastSessionState();
    mPendingStateBroadcast = true;
    BroadcastState();
    RefreshPresetLibraryViews();

    if (notifyUi)
    {
        SendPresetArchiveSessionStateToUI("presetArchiveSessionEnded");
    }
}

void PluginController::HandleStartPresetArchiveSessionRequest(const nlohmann::json& payload)
{
    const std::string dataEncoded = payload.value("data", "");
    const std::string archiveFileName = payload.value("fileName", "preset-archive.soundshed.presets");

    if (dataEncoded.empty())
    {
        SendMessageToUI(
            nlohmann::json{{"type", "presetArchiveSessionFailed"}, {"message", Tr("engine.missingArchiveData")}}
                .dump());
        return;
    }

    const auto archiveBytes = util::DecodeBase64(dataEncoded);

    if (archiveBytes.empty())
    {
        SendMessageToUI(
            nlohmann::json{{"type", "presetArchiveSessionFailed"}, {"message", Tr("engine.invalidArchivePayload")}}
                .dump());
        return;
    }

    try
    {
        StartPresetArchiveSession(archiveFileName, archiveBytes);
    }
    catch (const std::exception& e)
    {
        ReportErrorToUI(Tr("presets.presetArchiveSessionFailed"), e.what());
        SendMessageToUI(nlohmann::json{{"type", "presetArchiveSessionFailed"}, {"message", e.what()}}.dump());
    }
}

void PluginController::HandleEndPresetArchiveSessionRequest()
{
    EndPresetArchiveSession(true);
}

void PluginController::HandleSavePresetArchiveRequest(const nlohmann::json& payload)
{
    const std::string dataEncoded = payload.value("data", "");
    std::string suggestedName = util::SanitizeFilename(payload.value("fileName", "preset.soundshed.preset"));
    std::string lowerSuggested = suggestedName;
    std::transform(lowerSuggested.begin(), lowerSuggested.end(), lowerSuggested.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });

    const std::string presetSuffix = ".soundshed.preset";
    const std::string presetsSuffix = ".soundshed.presets";

    const auto hasSuffix = [&lowerSuggested](const std::string& suffix) -> bool {
        return lowerSuggested.size() >= suffix.size() &&
               lowerSuggested.compare(lowerSuggested.size() - suffix.size(), suffix.size(), suffix) == 0;
    };

    const std::string selectedSuffix = hasSuffix(presetsSuffix) ? presetsSuffix : presetSuffix;

    while (hasSuffix(presetSuffix) || hasSuffix(presetsSuffix))
    {
        const std::string& suffixToTrim = hasSuffix(presetsSuffix) ? presetsSuffix : presetSuffix;
        suggestedName.erase(suggestedName.size() - suffixToTrim.size());
        lowerSuggested.erase(lowerSuggested.size() - suffixToTrim.size());
    }

    if (suggestedName.empty())
    {
        suggestedName = "preset";
    }

    suggestedName += selectedSuffix;

    if (dataEncoded.empty())
    {
        SendMessageToUI(
            nlohmann::json{{"type", "presetExportFailed"}, {"message", Tr("engine.missingExportData")}}.dump());
        return;
    }

    mHost.SaveFileAsync(
        BrowseFileType::ArchiveFile, Tr("engine.savePresetArchive"), suggestedName,
        [this, dataEncoded](const BrowseFileResult& result) {
            if (!result.success)
            {
                SendMessageToUI(nlohmann::json{
                    {"type", "presetExportFailed"}, {"message", Tr("engine.saveCancelled")}, {"canceled", true}}
                                    .dump());
                return;
            }

            const auto normalizedPath = NormalizePresetArchiveSavePath(result.path);

            const auto decodedBytes = util::DecodeBase64(dataEncoded);

            if (decodedBytes.empty())
            {
                SendMessageToUI(
                    nlohmann::json{{"type", "presetExportFailed"}, {"message", Tr("engine.invalidExportData")}}.dump());
                return;
            }

            if (!WriteFile(normalizedPath, decodedBytes))
            {
                SendMessageToUI(
                    nlohmann::json{{"type", "presetExportFailed"}, {"message", Tr("engine.failedToSaveFile")}}.dump());
                return;
            }

            SendMessageToUI(
                nlohmann::json{{"type", "presetExportSaved"}, {"path", util::PathToUtf8(normalizedPath)}}.dump());
            AppendSessionLog("Preset export saved: " + util::PathToUtf8(normalizedPath));
        });
}

void PluginController::LoadFactoryPresetArchives()
{
    mFactoryArchivePresets.clear();
    // The blends are re-registered below; MergeTransientBlends() swaps them into the library.
    mFactoryArchiveBlends = nlohmann::json::array();
    mFactoryArchiveEffectPresets = nlohmann::json::object();
    mFactoryArchivePresetIds.clear();
    mTrackedFactoryArchivePresetIds.clear();
    mFactoryArchivePresetAliases.clear();

    auto factoryArchiveState =
        Store().Get(storage::ItemType::kDocument, kFactoryArchiveStateDocumentId).value_or(nlohmann::json::object());

    if (!factoryArchiveState.is_object())
    {
        factoryArchiveState = nlohmann::json::object();
    }

    factoryArchiveState["schemaVersion"] = kFactoryArchiveStateSchemaVersion;

    if (!factoryArchiveState.contains("archives") || !factoryArchiveState["archives"].is_object())
    {
        factoryArchiveState["archives"] = nlohmann::json::object();
    }

    for (const auto& archiveEntry : factoryArchiveState["archives"].items())
    {
        const auto& mappings = archiveEntry.value().value("presetMappings", nlohmann::json::object());

        if (!mappings.is_object())
        {
            continue;
        }

        for (const auto& mapping : mappings.items())
        {
            if (!mapping.value().is_string())
            {
                continue;
            }

            const std::string importedId = mapping.value().get<std::string>();

            if (importedId.empty())
            {
                continue;
            }

            mTrackedFactoryArchivePresetIds.insert(importedId);
        }
    }

    if (!IsFactoryPresetArchiveLoadingEnabled())
    {
        AppendSessionLog("Factory preset archive loading disabled by app setting");
        MergeTransientBlends();
        return;
    }

    for (const auto& archiveEntry : factoryArchiveState["archives"].items())
    {
        const auto& mappings = archiveEntry.value().value("presetMappings", nlohmann::json::object());

        if (!mappings.is_object())
        {
            continue;
        }

        for (const auto& mapping : mappings.items())
        {
            if (!mapping.value().is_string())
            {
                continue;
            }

            const std::string importedId = mapping.value().get<std::string>();

            if (importedId.empty())
            {
                continue;
            }

            mFactoryArchivePresetAliases[mapping.key()] = importedId;
            mFactoryArchivePresetIds.insert(importedId);
            mTrackedFactoryArchivePresetIds.insert(importedId);
        }
    }

    const auto factoryDir = ResolveFactoryPresetDirectory(mHost, mResourceRoot);

    if (!util::PathExists(factoryDir))
    {
        MergeTransientBlends();
        return;
    }

    const auto extractedRoot =
        mFileSystem.ResolveSettingsDirectory() / "resources" / "content" / kFactoryArchiveResourceProvider;
    [[maybe_unused]] const auto ensuredExtractedRoot = mFileSystem.EnsureDirectory(extractedRoot);

    std::unordered_set<std::string> occupiedPresetIds;

    for (const auto& presetId : Store().ListIds(storage::ItemType::kPreset))
    {
        occupiedPresetIds.insert(presetId);
    }

    for (const auto& entry : std::filesystem::directory_iterator(factoryDir))
    {
        if (entry.path().extension() == ".json")
        {
            occupiedPresetIds.insert(util::PathToUtf8(entry.path().stem()));
        }
    }

    if (!mBlendLibrary.is_array())
    {
        mBlendLibrary = nlohmann::json::array();
    }

    bool factoryArchiveStateDirty = false;

    for (const auto& entry : std::filesystem::directory_iterator(factoryDir))
    {
        if (!entry.is_regular_file() || !IsFactoryArchiveExtension(entry.path()))
        {
            continue;
        }

        const std::string archiveKey = BuildFactoryArchiveKey(entry.path());
        auto archiveState = factoryArchiveState["archives"].contains(archiveKey) &&
                                    factoryArchiveState["archives"][archiveKey].is_object()
                                ? factoryArchiveState["archives"][archiveKey]
                                : nlohmann::json::object();

        // The same file as last launch, by size and write time, is the one whose hash is stored:
        // hashing it again read the whole archive, and nothing in it needs extracting unless a
        // file it put down has gone missing or been cut short. Stamped before the read, so a copy
        // landing in between is seen as new next time.
        const auto fileStamp = FactoryArchiveFileStamp(entry.path());
        const auto storedHash = archiveState.contains("hash") && archiveState["hash"].is_string()
                                    ? archiveState["hash"].get<std::string>()
                                    : std::string{};
        const bool sameFile = !fileStamp.is_null() && !storedHash.empty() &&
                              archiveState.value("fileStamp", nlohmann::json()) == fileStamp;

        // Fast path: when the archive file is unchanged, all its mapped presets are already in
        // the store, its blends/effect presets/resource manifest were cached on a prior launch,
        // and every extracted resource file is still intact on disk, skip reading the multi-MB
        // ZIP file and rewriting SQLite on startup.
        if (sameFile && archiveState.contains("presetMappings") && archiveState["presetMappings"].is_object() &&
            !archiveState["presetMappings"].empty() && archiveState.contains("cachedResources") &&
            archiveState["cachedResources"].is_array() && archiveState.contains("cachedBlends") &&
            archiveState["cachedBlends"].is_array() && archiveState.contains("cachedEffectPresets") &&
            archiveState["cachedEffectPresets"].is_object())
        {
            bool allIntact = true;

            for (const auto& mapping : archiveState["presetMappings"].items())
            {
                if (!mapping.value().is_string() || !occupiedPresetIds.contains(mapping.value().get<std::string>()))
                {
                    allIntact = false;
                    break;
                }
            }

            if (allIntact)
            {
                const auto archiveExtractDir = extractedRoot / archiveKey;

                for (const auto& res : archiveState["cachedResources"])
                {
                    if (!res.is_object())
                    {
                        allIntact = false;
                        break;
                    }

                    const std::string scopedId = res.value("id", std::string{});
                    const std::string resType = res.value("type", std::string{});
                    const std::string resolvedName = res.value("fileName", std::string{});
                    const auto expectedSize = res.value("size", static_cast<std::uint64_t>(0));

                    if (scopedId.empty() || resType.empty() || resolvedName.empty() ||
                        !mResourceLibrary.HasResource(resType, scopedId))
                    {
                        allIntact = false;
                        break;
                    }

                    const auto targetPath = archiveExtractDir / resolvedName;
                    std::error_code sizeEc;
                    const auto existingSize = std::filesystem::file_size(util::LongPathSafe(targetPath), sizeEc);

                    if (sizeEc || existingSize != expectedSize)
                    {
                        allIntact = false;
                        break;
                    }
                }
            }

            if (allIntact)
            {
                for (const auto& blend : archiveState["cachedBlends"])
                {
                    if (blend.is_object())
                    {
                        mFactoryArchiveBlends.push_back(blend);
                    }
                }

                AppendEffectPresetsByType(mFactoryArchiveEffectPresets, archiveState["cachedEffectPresets"]);
                continue;
            }
        }

        factoryArchiveStateDirty = true;
        const auto zipBytes = util::ReadFileBytes(entry.path());

        if (zipBytes.empty())
        {
            AppendSessionLog("Factory preset archive skipped (empty or unreadable): " + util::PathToUtf8(entry.path()));
            continue;
        }

        std::string parseError;
        auto parsedOpt = ParseFactoryPresetArchive(entry.path(), zipBytes, parseError, !sameFile);

        if (!parsedOpt)
        {
            AppendSessionLog("Factory preset archive skipped (" + util::PathToUtf8(entry.path().filename()) +
                             "): " + parseError);
            continue;
        }

        auto parsed = std::move(*parsedOpt);
        const std::string archiveHash = sameFile ? storedHash : mHasher.HashFile(entry.path());

        if (!archiveState.contains("presetMappings") || !archiveState["presetMappings"].is_object())
        {
            archiveState["presetMappings"] = nlohmann::json::object();
        }

        std::unordered_set<std::string> trackedPresetIds;

        for (const auto& mapping : archiveState["presetMappings"].items())
        {
            if (!mapping.value().is_string())
            {
                continue;
            }

            const std::string importedId = mapping.value().get<std::string>();

            if (importedId.empty())
            {
                continue;
            }

            trackedPresetIds.insert(importedId);
            mFactoryArchivePresetAliases[mapping.key()] = importedId;
            mFactoryArchivePresetIds.insert(importedId);
        }

        const bool archiveChanged = archiveHash.empty() || archiveState.value("hash", "") != archiveHash;
        std::unordered_map<std::string, std::string> resourceIdMap;
        std::unordered_map<std::string, std::string> blendIdMap;
        nlohmann::json cachedResources = nlohmann::json::array();
        nlohmann::json cachedBlends = nlohmann::json::array();

        for (auto& resource : parsed.resources)
        {
            const std::string scopedResourceId = BuildScopedFactoryArchiveId(archiveKey, resource.id);
            std::string resolvedName = resource.fileName.empty() ? resource.id : resource.fileName;
            resolvedName = util::CollapseRepeatedHashPrefix(util::SanitizeFilename(resolvedName));

            if (resolvedName.empty())
            {
                resolvedName = scopedResourceId + (resource.type == "ir" ? ".wav" : ".nam");
            }

            const auto archiveExtractDir = extractedRoot / archiveKey;
            [[maybe_unused]] const auto ensuredArchiveDir = mFileSystem.EnsureDirectory(archiveExtractDir);
            const auto targetPath = archiveExtractDir / resolvedName;
            // A deep profile puts these past MAX_PATH, which plain std::filesystem calls report
            // as missing; every check here goes through the long-path helpers.
            const bool fileMissing = !util::PathExists(targetPath);
            const bool refreshLibraryEntry = archiveChanged || fileMissing;
            bool needsWrite = fileMissing;

            if (!needsWrite)
            {
                // On a fresh profile every instance starting together sees
                // archiveChanged, because the archive state is only saved at the
                // end of this function. Skipping a file that already holds these
                // bytes spares the rewrite and keeps its write time, which
                // NamModelCache keys on. With the archive unchanged only the size
                // is checked — a stat, not a read of every model on every launch —
                // which still repairs a file an older build left cut short.
                std::error_code sizeEc;
                const auto existingSize = std::filesystem::file_size(util::LongPathSafe(targetPath), sizeEc);
                needsWrite = sizeEc || existingSize != resource.size ||
                             (archiveChanged && !util::FileContentEquals(targetPath, resource.bytes));
            }

            // Parsed without its bytes (the archive unchanged): extract just this one.
            if (needsWrite && resource.bytes.size() != resource.size)
            {
                if (auto bytes = ExtractZipEntry(zipBytes, "resources/" + resource.fileName))
                {
                    resource.bytes = std::move(*bytes);
                }

                if (resource.bytes.size() != resource.size)
                {
                    AppendSessionLog("Factory preset archive resource could not be extracted: " + resource.fileName);
                    continue;
                }
            }

            if (needsWrite && !WriteFile(targetPath, resource.bytes))
            {
                AppendSessionLog("Factory preset archive resource write failed: " + util::PathToUtf8(targetPath));
                continue;
            }

            if (!util::PathExists(targetPath))
            {
                AppendSessionLog("Factory preset archive resource missing after import: " +
                                 util::PathToUtf8(targetPath));
                continue;
            }

            resourceIdMap[resource.id] = scopedResourceId;

            LibraryResource libraryResource;
            libraryResource.type = resource.type;
            libraryResource.id = scopedResourceId;
            libraryResource.name = resource.name.empty() ? resource.id : resource.name;
            libraryResource.category = resource.category;
            libraryResource.description = "Bundled factory archive resource";
            libraryResource.filePath = targetPath;
            libraryResource.hash = resource.hash;
            libraryResource.metadata["provider"] = kFactoryArchiveResourceProvider;
            libraryResource.metadata["archive"] = util::PathToUtf8(entry.path().filename());
            libraryResource.metadata["factoryArchiveKey"] = archiveKey;
            libraryResource.metadata["factoryArchiveHash"] = archiveHash;
            libraryResource.metadata["originalId"] = resource.id;

            // What the library already knows of this file (its header's architecture and
            // calibration, read once by EnrichNamResourceMetadata; gear the user filled in) stays
            // while the file is the one it was learned from. Without this a relaunch put back only
            // the archive's own keys, and the UIs lost the A1/A2 badge and the Calibrated chip
            // until something read the file again.
            if (const auto known = needsWrite
                                       ? std::nullopt
                                       : mResourceLibrary.LookupResource(libraryResource.type, libraryResource.id))
            {
                for (const auto& [key, value] : known->metadata)
                {
                    libraryResource.metadata.try_emplace(key, value);
                }
            }

            if (libraryResource.type == "ir")
            {
                // The archive files its IRs as "ir", which names no slot. Keep the category
                // this entry already settled on (or the user chose), so each file is read once
                // rather than on every launch.
                const auto known = mResourceLibrary.LookupResource(libraryResource.type, libraryResource.id);
                libraryResource.category = known && IsIrLibraryCategory(known->category)
                                               ? known->category
                                               : ResolveIrLibraryCategory(libraryResource, libraryResource.category);
            }

            if (refreshLibraryEntry || !mResourceLibrary.HasResource(libraryResource.type, libraryResource.id))
            {
                AppendUserLibraryResource(libraryResource);
            }
            else
            {
                mResourceLibrary.AddResource(libraryResource);
            }

            cachedResources.push_back({
                {"id", scopedResourceId},
                {"type", resource.type},
                {"fileName", resolvedName},
                {"size", resource.size},
            });
        }

        for (auto blend : parsed.blends)
        {
            const std::string originalBlendId = blend.value("id", "");

            if (originalBlendId.empty())
            {
                continue;
            }

            const std::string scopedBlendId = BuildScopedFactoryArchiveId(archiveKey, originalBlendId);
            blendIdMap[originalBlendId] = scopedBlendId;
            blend["id"] = scopedBlendId;

            if (blend.contains("models") && blend["models"].is_array())
            {
                for (auto& modelId : blend["models"])
                {
                    if (!modelId.is_string())
                    {
                        continue;
                    }

                    const auto mapped = resourceIdMap.find(modelId.get<std::string>());

                    if (mapped != resourceIdMap.end())
                    {
                        modelId = mapped->second;
                    }
                }
            }

            if (blend.contains("modelMappings") && blend["modelMappings"].is_array())
            {
                for (auto& mapping : blend["modelMappings"])
                {
                    if (!mapping.is_object())
                    {
                        continue;
                    }

                    const auto mapped = resourceIdMap.find(mapping.value("id", ""));

                    if (mapped != resourceIdMap.end())
                    {
                        mapping["id"] = mapped->second;
                    }
                }
            }

            blend[kFactoryBlendFlag] = true;
            cachedBlends.push_back(blend);
            mFactoryArchiveBlends.push_back(std::move(blend));
        }

        std::vector<std::string> skippedEffectPresets;
        const auto scopedArchiveEffectPresets = ScopeFactoryArchiveEffectPresets(
            parsed.effectPresets, archiveKey, resourceIdMap, blendIdMap, skippedEffectPresets);
        AppendEffectPresetsByType(mFactoryArchiveEffectPresets, scopedArchiveEffectPresets);

        for (const auto& name : skippedEffectPresets)
        {
            AppendSessionLog("Factory effect preset skipped (" + util::PathToUtf8(entry.path().filename()) +
                             "): " + name + " names a model, IR or blend the archive does not carry");
        }

        std::unordered_map<std::string, std::string> presetIdMapping;
        std::vector<std::string> importedPresetIds;

        for (auto preset : parsed.presets)
        {
            RemapPresetArchiveReferences(preset, resourceIdMap, blendIdMap);
            NormalizePresetScenes(preset);

            const std::string sourcePresetId =
                preset.id.empty()
                    ? BuildScopedFactoryArchiveId(archiveKey, preset.name.empty() ? "preset" : preset.name)
                    : preset.id;

            std::string uniquePresetId = archiveState["presetMappings"].value(sourcePresetId, std::string{});

            if (uniquePresetId.empty())
            {
                const std::string basePresetId =
                    BuildScopedFactoryArchiveId(archiveKey, sourcePresetId.empty() ? "preset" : sourcePresetId);
                std::size_t suffix = 2;
                uniquePresetId = basePresetId;

                while (
                    (occupiedPresetIds.contains(uniquePresetId) || mFactoryArchivePresets.contains(uniquePresetId)) &&
                    !trackedPresetIds.contains(uniquePresetId))
                {
                    uniquePresetId = basePresetId + "-" + std::to_string(suffix++);
                }
            }

            archiveState["presetMappings"][sourcePresetId] = uniquePresetId;
            presetIdMapping[sourcePresetId] = uniquePresetId;
            importedPresetIds.push_back(uniquePresetId);
            mFactoryArchivePresetAliases[sourcePresetId] = uniquePresetId;
            mFactoryArchivePresetIds.insert(uniquePresetId);
            mTrackedFactoryArchivePresetIds.insert(uniquePresetId);
            occupiedPresetIds.insert(uniquePresetId);

            preset.id = uniquePresetId;
            preset.category = "Factory";

            if ((archiveChanged || !PresetStorage::ExistsInStore(Store(), preset.id)) &&
                !PresetStorage::SaveToStore(Store(), preset))
            {
                AppendSessionLog("Factory preset archive preset write failed: " + preset.id);
            }

            mFactoryArchivePresets[preset.id] = std::move(preset);
        }

        UpdateFactoryPresetFolders(Store(), archiveKey, parsed.presetFolders, presetIdMapping, importedPresetIds);

        archiveState["hash"] = archiveHash;
        archiveState["fileStamp"] = fileStamp;
        archiveState["fileName"] = util::PathToUtf8(entry.path().filename());
        archiveState["cachedResources"] = std::move(cachedResources);
        archiveState["cachedBlends"] = std::move(cachedBlends);
        archiveState["cachedEffectPresets"] = scopedArchiveEffectPresets;
        factoryArchiveState["archives"][archiveKey] = archiveState;

        if (!parsed.remoteResources.empty())
        {
            AppendSessionLog(
                "Factory preset archive contains remote resource references that are not auto-imported at startup: " +
                util::PathToUtf8(entry.path().filename()));
        }
    }

    if (factoryArchiveStateDirty)
    {
        Store().Put(storage::ItemType::kDocument, kFactoryArchiveStateDocumentId, factoryArchiveState);
        InvalidateResourceUsageIndex();
    }

    MergeTransientBlends();
}
} // namespace guitarfx
