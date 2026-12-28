#include "controller/internal/PresetArchiveSupport.h"

#include "IPluginHost.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/EffectPresetArchiveSupport.h"
#include "controller/internal/NamResourceMetadata.h"
#include "controller/internal/RemoteResourceRefs.h"
#include "controller/internal/ZipEntry.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "presets/PresetStorage.h"
#include "resources/ResourceLibrary.h"
#include "storage/JsonStore.h"
#include "util/FileIO.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"
#include "util/PathSanitizer.h"
#include "i18n/Strings.h"

#include <miniz.h>

#include <algorithm>
#include <cctype>
#include <functional>
#include <unordered_set>

namespace guitarfx::controller_detail
{
std::string BuildFactoryArchiveKey(const std::filesystem::path& archivePath)
{
    std::string name = util::PathToUtf8(archivePath.filename());
    constexpr std::array<std::string_view, 4> suffixes = {
        ".soundshed.presets",
        ".soundshed.preset",
        ".presets",
        ".preset",
    };

    std::string lowerName = name;
    std::transform(lowerName.begin(), lowerName.end(), lowerName.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });

    for (const auto suffix : suffixes)
    {
        if (lowerName.size() >= suffix.size() &&
            lowerName.compare(lowerName.size() - suffix.size(), suffix.size(), suffix.data()) == 0)
        {
            name.erase(name.size() - suffix.size());
            break;
        }
    }

    auto sanitized = guitarfx::util::SanitizePathSegment(name, true);

    if (sanitized.empty())
    {
        sanitized = "factory-archive";
    }

    return sanitized;
}

std::string BuildScopedFactoryArchiveId(const std::string& archiveKey, const std::string& rawId)
{
    auto sanitizedRaw = guitarfx::util::SanitizePathSegment(rawId, true);

    if (sanitizedRaw.empty())
    {
        sanitizedRaw = "item";
    }

    return archiveKey + "__" + sanitizedRaw;
}

std::string BuildScopedPresetArchiveSessionId(const std::string& archiveKey, const std::string& rawId)
{
    auto sanitizedRaw = guitarfx::util::SanitizePathSegment(rawId, true);

    if (sanitizedRaw.empty())
    {
        sanitizedRaw = "item";
    }

    return std::string{"preset-archive-session__"} + archiveKey + "__" + sanitizedRaw;
}

bool IsFactoryArchiveExtension(const std::filesystem::path& path)
{
    std::string extension = util::PathToUtf8(path.extension());
    std::transform(extension.begin(), extension.end(), extension.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });
    return extension == ".preset" || extension == ".presets";
}

std::string NormalizePresetTitle(std::string value)
{
    const auto isSpace = [](unsigned char ch) { return std::isspace(ch) != 0; };
    value.erase(value.begin(), std::find_if(value.begin(), value.end(),
                                            [&](char ch) { return !isSpace(static_cast<unsigned char>(ch)); }));
    value.erase(
        std::find_if(value.rbegin(), value.rend(), [&](char ch) { return !isSpace(static_cast<unsigned char>(ch)); })
            .base(),
        value.end());
    std::transform(value.begin(), value.end(), value.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });
    return value;
}

nlohmann::json MakePresetFolderEntry(const std::string& id, const std::string& name)
{
    return nlohmann::json{
        {"id", id},
        {"name", name},
        {"children", nlohmann::json::array()},
        {"presetIds", nlohmann::json::array()},
    };
}

bool IsFactoryArchiveFolderId(const std::string& folderId)
{
    return folderId.rfind("factory-archive::", 0) == 0 || folderId.rfind("factory-archive-folder::", 0) == 0;
}

std::string BuildFactoryArchiveNestedFolderId(const std::string& archiveKey, const std::string& folderPath)
{
    const auto sanitizedPath = guitarfx::util::SanitizeSubfolderPath(folderPath);
    std::string sanitized = sanitizedPath.generic_string<char>();
    std::replace(sanitized.begin(), sanitized.end(), '/', '_');

    if (sanitized.empty())
    {
        sanitized = "folder";
    }

    return "factory-archive-folder::" + archiveKey + "::" + sanitized;
}

std::string BuildPresetArchiveSessionFolderId(const std::string& archiveKey, const std::string& folderPath)
{
    const auto sanitizedPath = guitarfx::util::SanitizeSubfolderPath(folderPath);
    std::string sanitized = sanitizedPath.generic_string<char>();
    std::replace(sanitized.begin(), sanitized.end(), '/', '_');

    if (sanitized.empty())
    {
        sanitized = "folder";
    }

    return "preset-archive-session-folder::" + archiveKey + "::" + sanitized;
}

nlohmann::json BuildFactoryArchiveFolders(const std::string& archiveKey, const nlohmann::json& archivePresetFolders,
                                          const std::unordered_map<std::string, std::string>& presetIdMapping)
{
    std::function<nlohmann::json(const nlohmann::json&, const std::string&)> buildFolders;
    buildFolders = [&](const nlohmann::json& sourceFolders, const std::string& parentPath) -> nlohmann::json {
        nlohmann::json result = nlohmann::json::array();

        if (!sourceFolders.is_array())
        {
            return result;
        }

        for (const auto& sourceFolder : sourceFolders)
        {
            if (!sourceFolder.is_object())
            {
                continue;
            }

            const std::string name = sourceFolder.value("name", "");

            if (name.empty())
            {
                continue;
            }

            const std::string folderPath = parentPath.empty() ? name : (parentPath + "/" + name);
            nlohmann::json folder =
                MakePresetFolderEntry(BuildFactoryArchiveNestedFolderId(archiveKey, folderPath), name);

            if (sourceFolder.contains("presetIds") && sourceFolder["presetIds"].is_array())
            {
                for (const auto& presetIdValue : sourceFolder["presetIds"])
                {
                    if (!presetIdValue.is_string())
                    {
                        continue;
                    }

                    const auto mappedIt = presetIdMapping.find(presetIdValue.get<std::string>());

                    if (mappedIt == presetIdMapping.end())
                    {
                        continue;
                    }

                    folder["presetIds"].push_back(mappedIt->second);
                }
            }

            folder["children"] = buildFolders(sourceFolder.value("children", nlohmann::json::array()), folderPath);
            result.push_back(std::move(folder));
        }

        return result;
    };

    return buildFolders(archivePresetFolders, std::string{});
}

namespace
{
void CollectFolderPresetIds(const nlohmann::json& folders, std::unordered_set<std::string>& ids)
{
    for (const auto& folder : folders)
    {
        if (!folder.is_object())
        {
            continue;
        }

        for (const auto& id : folder.value("presetIds", nlohmann::json::array()))
        {
            if (id.is_string())
            {
                ids.insert(id.get<std::string>());
            }
        }

        CollectFolderPresetIds(folder.value("children", nlohmann::json::array()), ids);
    }
}

/// The folder with this id, at any depth: the player may have moved it.
nlohmann::json* FindFolderById(nlohmann::json& folders, const std::string& id)
{
    for (auto& folder : folders)
    {
        if (!folder.is_object())
        {
            continue;
        }

        if (folder.value("id", "") == id)
        {
            return &folder;
        }

        if (folder.contains("children") && folder["children"].is_array())
        {
            if (auto* found = FindFolderById(folder["children"], id))
            {
                return found;
            }
        }
    }

    return nullptr;
}

nlohmann::json& FolderArray(nlohmann::json& folder, const char* key)
{
    if (!folder.contains(key) || !folder[key].is_array())
    {
        folder[key] = nlohmann::json::array();
    }

    return folder[key];
}

/// Adds one of the archive's folders under `siblings`, or what is new in it to the folder the
/// player already has.
void MergeFactoryFolder(nlohmann::json& allFolders, nlohmann::json& siblings, const nlohmann::json& incoming,
                        const std::unordered_set<std::string>& filedPresetIds,
                        const std::unordered_set<std::string>& knownPresetIds)
{
    auto* existing = FindFolderById(allFolders, incoming.value("id", ""));
    nlohmann::json added = MakePresetFolderEntry(incoming.value("id", ""), incoming.value("name", ""));
    auto& target = existing ? *existing : added;

    for (const auto& idValue : incoming.value("presetIds", nlohmann::json::array()))
    {
        const auto id = idValue.get<std::string>();

        // Filed already, or taken out of a folder that is still there: the player's choice.
        if (!filedPresetIds.contains(id) && !(existing && knownPresetIds.contains(id)))
        {
            FolderArray(target, "presetIds").push_back(id);
        }
    }

    for (const auto& child : incoming.value("children", nlohmann::json::array()))
    {
        MergeFactoryFolder(allFolders, FolderArray(target, "children"), child, filedPresetIds, knownPresetIds);
    }

    // A folder the player does not have is worth adding only for what it brings.
    if (!existing && !(added["presetIds"].empty() && added["children"].empty()))
    {
        siblings.push_back(std::move(added));
    }
}
} // namespace

void UpdateFactoryPresetFolders(guitarfx::storage::JsonStore& store, const std::string& archiveKey,
                                const nlohmann::json& archivePresetFolders,
                                const std::unordered_map<std::string, std::string>& presetIdMapping,
                                const std::unordered_set<std::string>& knownPresetIds)
{
    auto payload =
        store.Get(guitarfx::storage::ItemType::kDocument, "preset-folders").value_or(nlohmann::json::object());

    if (!payload.is_object())
    {
        payload = nlohmann::json::object();
    }

    if (!payload.contains("activeFolderId") || !payload["activeFolderId"].is_string())
    {
        payload["activeFolderId"] = "__all__";
    }

    auto& folders = FolderArray(payload, "folders");
    std::unordered_set<std::string> filedPresetIds;
    CollectFolderPresetIds(folders, filedPresetIds);

    for (const auto& folder : BuildFactoryArchiveFolders(archiveKey, archivePresetFolders, presetIdMapping))
    {
        MergeFactoryFolder(folders, folders, folder, filedPresetIds, knownPresetIds);
    }

    store.Put(guitarfx::storage::ItemType::kDocument, "preset-folders", payload);
}

nlohmann::json BuildPresetArchiveSessionFolders(const std::string& archiveKey,
                                                const nlohmann::json& archivePresetFolders,
                                                const std::unordered_map<std::string, std::string>& presetIdMapping)
{
    std::function<nlohmann::json(const nlohmann::json&, const std::string&)> buildFolders;
    buildFolders = [&](const nlohmann::json& sourceFolders, const std::string& parentPath) -> nlohmann::json {
        nlohmann::json result = nlohmann::json::array();

        if (!sourceFolders.is_array())
        {
            return result;
        }

        for (const auto& sourceFolder : sourceFolders)
        {
            if (!sourceFolder.is_object())
            {
                continue;
            }

            const std::string name = sourceFolder.value("name", "");

            if (name.empty())
            {
                continue;
            }

            const std::string folderPath = parentPath.empty() ? name : (parentPath + "/" + name);
            nlohmann::json folder =
                MakePresetFolderEntry(BuildPresetArchiveSessionFolderId(archiveKey, folderPath), name);

            if (sourceFolder.contains("presetIds") && sourceFolder["presetIds"].is_array())
            {
                for (const auto& presetIdValue : sourceFolder["presetIds"])
                {
                    if (!presetIdValue.is_string())
                    {
                        continue;
                    }

                    const auto mappedIt = presetIdMapping.find(presetIdValue.get<std::string>());

                    if (mappedIt == presetIdMapping.end())
                    {
                        continue;
                    }

                    folder["presetIds"].push_back(mappedIt->second);
                }
            }

            folder["children"] = buildFolders(sourceFolder.value("children", nlohmann::json::array()), folderPath);
            result.push_back(std::move(folder));
        }

        return result;
    };

    return buildFolders(archivePresetFolders, std::string{});
}

namespace
{
// Far above any real pack, and low enough that a small zip cannot fill the memory.
constexpr std::uint64_t kMaxArchiveJsonBytes = 64ull << 20;
constexpr std::uint64_t kMaxArchiveFileBytes = 256ull << 20;
constexpr std::uint64_t kMaxArchiveTotalBytes = 1024ull << 20;

/// The archive's folders, blends and files come from whoever made it, and json::value() throws on
/// a field of another type than its default. Such a field is taken out here, so that it reads as
/// missing everywhere after.
void DropMistypedArchiveFields(nlohmann::json& root)
{
    const auto forEach = [](nlohmann::json& parent, const char* key, const auto& fn) {
        if (const auto it = parent.find(key); it != parent.end() && it->is_array())
        {
            for (auto& item : *it)
            {
                if (item.is_object())
                {
                    fn(item);
                }
            }
        }
    };

    forEach(root, "resources", [](nlohmann::json& resource) {
        DropNonTextFields(resource, {"id", "name", "category", "type", "fileName", "hash"});
    });
    forEach(root, "blends", [&](nlohmann::json& blend) {
        DropNonTextFields(blend, {"id", "name", "blendMode"});
        forEach(blend, "modelMappings",
                [](nlohmann::json& mapping) { DropNonTextFields(mapping, {"id", "parameterId"}); });
    });

    const std::function<void(nlohmann::json&)> cleanFolder = [&](nlohmann::json& folder) {
        DropNonTextFields(folder, {"id", "name"});
        forEach(folder, "children", cleanFolder);
    };
    forEach(root, "presetFolders", cleanFolder);
}
} // namespace

std::optional<std::vector<std::uint8_t>> ExtractZipEntry(const std::vector<std::uint8_t>& zipBytes,
                                                         const std::string& entryName)
{
    mz_zip_archive archive{};

    if (!mz_zip_reader_init_mem(&archive, zipBytes.data(), zipBytes.size(), 0))
    {
        return std::nullopt;
    }

    const int fileIndex = mz_zip_reader_locate_file(&archive, entryName.c_str(), nullptr, 0);

    if (fileIndex < 0)
    {
        mz_zip_reader_end(&archive);
        return std::nullopt;
    }

    auto bytes = ExtractZipEntryAt(archive, static_cast<mz_uint>(fileIndex), kMaxArchiveFileBytes);
    mz_zip_reader_end(&archive);
    return bytes;
}

std::optional<ZipEntryContent> ExtractFirstZipEntryWithExtension(const std::vector<std::uint8_t>& zipBytes,
                                                                 std::span<const std::string_view> extensions)
{
    mz_zip_archive archive{};

    if (zipBytes.empty() || !mz_zip_reader_init_mem(&archive, zipBytes.data(), zipBytes.size(), 0))
    {
        return std::nullopt;
    }

    std::optional<ZipEntryContent> found;
    const mz_uint entryCount = mz_zip_reader_get_num_files(&archive);

    for (mz_uint index = 0; index < entryCount; ++index)
    {
        mz_zip_archive_file_stat stat{};

        if (mz_zip_reader_is_file_a_directory(&archive, index) || !mz_zip_reader_file_stat(&archive, index, &stat))
        {
            continue;
        }

        std::string lowerName = stat.m_filename;
        std::transform(lowerName.begin(), lowerName.end(), lowerName.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

        if (std::none_of(extensions.begin(), extensions.end(),
                         [&](std::string_view extension) { return lowerName.ends_with(extension); }))
        {
            continue;
        }

        if (auto bytes = ExtractZipEntryAt(archive, index, kMaxArchiveFileBytes))
        {
            found = ZipEntryContent{stat.m_filename, std::move(*bytes)};
        }

        break;
    }

    mz_zip_reader_end(&archive);
    return found;
}

std::optional<nlohmann::json> ReadPresetArchiveJson(const std::string& bytes)
{
    if (bytes.size() < 4)
    {
        return std::nullopt;
    }

    // The preset on its own, not in an archive.
    if (static_cast<unsigned char>(bytes[0]) != 0x50 || static_cast<unsigned char>(bytes[1]) != 0x4b)
    {
        auto parsed = nlohmann::json::parse(bytes, nullptr, false);

        if (!parsed.is_discarded() && parsed.is_object())
        {
            return parsed;
        }

        return std::nullopt;
    }

    mz_zip_archive zip{};

    if (!mz_zip_reader_init_mem(&zip, bytes.data(), bytes.size(), 0))
    {
        return std::nullopt;
    }

    std::optional<nlohmann::json> result;
    const mz_uint count = mz_zip_reader_get_num_files(&zip);

    for (mz_uint i = 0; i < count; ++i)
    {
        mz_zip_archive_file_stat st{};

        if (!mz_zip_reader_file_stat(&zip, i, &st) || st.m_is_directory)
        {
            continue;
        }

        const std::string name(st.m_filename);
        const bool isPresetFile = name == "preset.json" || name == "presets.json" ||
                                  (name.size() > 12 && name.ends_with("/preset.json")) ||
                                  (name.size() > 13 && name.ends_with("/presets.json"));

        if (isPresetFile)
        {
            if (const auto text = ExtractZipEntryAt(zip, i, kMaxArchiveJsonBytes))
            {
                auto parsed = nlohmann::json::parse(*text, nullptr, false);

                if (!parsed.is_discarded() && parsed.is_object())
                {
                    result = std::move(parsed);
                }
            }

            break;
        }
    }

    mz_zip_reader_end(&zip);
    return result;
}

std::optional<ParsedFactoryPresetArchive> ParseFactoryPresetArchive(const std::filesystem::path& archivePath,
                                                                    const std::vector<std::uint8_t>& zipBytes,
                                                                    std::string& error, bool withResourceBytes)
{
    mz_zip_archive archive{};

    if (!mz_zip_reader_init_mem(&archive, zipBytes.data(), zipBytes.size(), 0))
    {
        error = Tr("engine.invalidZipArchive");
        return std::nullopt;
    }

    auto finishWithError = [&](std::string message) -> std::optional<ParsedFactoryPresetArchive> {
        error = std::move(message);
        mz_zip_reader_end(&archive);
        return std::nullopt;
    };

    const int presetIndex = mz_zip_reader_locate_file(&archive, "preset.json", nullptr, 0);
    const int presetsIndex = mz_zip_reader_locate_file(&archive, "presets.json", nullptr, 0);

    if (presetIndex < 0 && presetsIndex < 0)
    {
        return finishWithError(Tr("presets.archiveIsMissingPresetJsonOr"));
    }

    auto extractJsonEntry = [&](int index) -> std::optional<nlohmann::json> {
        if (index < 0)
        {
            return std::nullopt;
        }

        const auto text = ExtractZipEntryAt(archive, static_cast<mz_uint>(index), kMaxArchiveJsonBytes);

        if (!text)
        {
            return std::nullopt;
        }

        try
        {
            return nlohmann::json::parse(*text);
        }
        catch (const std::exception& ex)
        {
            error = ex.what();
            return std::nullopt;
        }
    };

    ParsedFactoryPresetArchive parsed;
    auto archiveJson = extractJsonEntry(presetIndex >= 0 ? presetIndex : presetsIndex);

    if (!archiveJson || !archiveJson->is_object())
    {
        return finishWithError(error.empty() ? Tr("engine.archiveJsonIsInvalid") : error);
    }

    DropMistypedArchiveFields(*archiveJson);
    const nlohmann::json& root = *archiveJson;
    std::uint64_t unpackedBytes = 0;

    if (root.contains("resources") && root["resources"].is_array())
    {
        for (const auto& resourceJson : root["resources"])
        {
            if (!resourceJson.is_object())
            {
                continue;
            }

            FactoryArchiveResourceEntry resource;
            resource.id = resourceJson.value("id", "");
            resource.name = resourceJson.value("name", resource.id);
            resource.category = resourceJson.value("category", "");
            resource.type = resourceJson.value("type", "");
            resource.fileName = resourceJson.value("fileName", "");
            resource.hash = resourceJson.value("hash", "");

            // Installs and sessions are whatever someone shared: a Custom Effect module in one would
            // be code run from a download. Factory packs carry only models and IRs anyway.
            if (resource.type.empty() || resource.id.empty() || resource.fileName.empty() ||
                !IsShareableResourceType(resource.type))
            {
                continue;
            }

            // From the archive already open, rather than opening it again for each file.
            const std::string entryName = "resources/" + resource.fileName;
            const int entryIndex = mz_zip_reader_locate_file(&archive, entryName.c_str(), nullptr, 0);
            mz_zip_archive_file_stat stat{};

            if (entryIndex < 0 || !mz_zip_reader_file_stat(&archive, static_cast<mz_uint>(entryIndex), &stat))
            {
                return finishWithError(Tr("engine.archiveResourceMissing", {{"entryName", entryName}}));
            }

            resource.size = stat.m_uncomp_size;

            if (withResourceBytes)
            {
                unpackedBytes += stat.m_uncomp_size;

                if (stat.m_uncomp_size > kMaxArchiveFileBytes || unpackedBytes > kMaxArchiveTotalBytes)
                {
                    return finishWithError(Tr("engine.archiveFileIsEmptyOr"));
                }

                auto bytes = ExtractZipEntryAt(archive, static_cast<mz_uint>(entryIndex), kMaxArchiveFileBytes);

                if (!bytes)
                {
                    return finishWithError(Tr("engine.archiveResourceMissing", {{"entryName", entryName}}));
                }

                resource.bytes = std::move(*bytes);
            }

            parsed.resources.push_back(std::move(resource));
        }
    }

    if (root.contains("blends") && root["blends"].is_array())
    {
        for (const auto& blend : root["blends"])
        {
            if (blend.is_object())
            {
                parsed.blends.push_back(blend);
            }
        }
    }

    if (root.contains("presetFolders") && root["presetFolders"].is_array())
    {
        parsed.presetFolders = root["presetFolders"];
    }

    if (root.contains("effectPresets"))
    {
        parsed.effectPresets = ReadArchiveEffectPresets(root["effectPresets"]);
    }

    parsed.remoteResources = ReadArchiveRemoteResources(root);

    auto appendPreset = [&](const nlohmann::json& presetJson) -> bool {
        if (!presetJson.is_object())
        {
            return true;
        }

        auto presetOpt = guitarfx::PresetStorage::DeserializeFromJson(presetJson.dump());

        if (!presetOpt)
        {
            error = Tr("engine.failedToParsePresetJson", {{"filename", util::PathToUtf8(archivePath.filename())}});
            return false;
        }

        // Installs, archive sessions and factory packs all come through here, and the first two
        // are whatever someone chose to share.
        SanitizeImportedPreset(*presetOpt);
        parsed.presets.push_back(std::move(*presetOpt));
        return true;
    };

    if (presetIndex >= 0)
    {
        if (!root.contains("preset") || !root["preset"].is_object())
        {
            return finishWithError(Tr("presets.archiveHasNoPresetData"));
        }

        if (!appendPreset(root["preset"]))
        {
            return finishWithError(error);
        }
    }
    else
    {
        if (!root.contains("presets") || !root["presets"].is_array() || root["presets"].empty())
        {
            return finishWithError(Tr("presets.archiveHasNoPresetsData"));
        }

        for (const auto& presetJson : root["presets"])
        {
            if (!appendPreset(presetJson))
            {
                return finishWithError(error);
            }
        }
    }

    mz_zip_reader_end(&archive);
    return parsed;
}

void RemapPresetGraphResources(guitarfx::SignalGraph& graph,
                               const std::unordered_map<std::string, std::string>& resourceIdMap,
                               const std::unordered_map<std::string, std::string>& blendIdMap)
{
    for (auto& node : graph.nodes)
    {
        const auto blendIt = node.config.find("blendId");

        if (blendIt != node.config.end())
        {
            const auto mappedBlend = blendIdMap.find(blendIt->second);

            if (mappedBlend != blendIdMap.end())
            {
                blendIt->second = mappedBlend->second;
            }
        }

        for (auto& resource : node.resources)
        {
            if (!resource.IsLibraryRef())
            {
                continue;
            }

            const auto mappedResource = resourceIdMap.find(resource.resourceId);

            if (mappedResource != resourceIdMap.end())
            {
                resource.resourceId = mappedResource->second;
            }
        }
    }
}

void RemapPresetArchiveReferences(guitarfx::Preset& preset,
                                  const std::unordered_map<std::string, std::string>& resourceIdMap,
                                  const std::unordered_map<std::string, std::string>& blendIdMap)
{
    RemapPresetGraphResources(preset.graph, resourceIdMap, blendIdMap);

    for (auto& scene : preset.scenes)
    {
        RemapPresetGraphResources(scene.graph, resourceIdMap, blendIdMap);
    }
}

bool IsSafeImportedNodeId(std::string_view id)
{
    return !id.empty() && id.size() <= 64 && std::all_of(id.begin(), id.end(), [](char ch) {
        return (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || (ch >= '0' && ch <= '9') || ch == '_' ||
               ch == '-';
    });
}

bool IsShareableResourceType(std::string_view resourceType)
{
    return resourceType == "nam" || resourceType == "ir";
}

void SanitizeImportedPreset(guitarfx::Preset& preset)
{
    std::vector<guitarfx::SignalGraph*> graphs{&preset.graph};

    for (auto& scene : preset.scenes)
    {
        graphs.push_back(&scene.graph);
    }

    if (preset.globalSignalChain)
    {
        graphs.push_back(&preset.globalSignalChain->preChainGraph);
        graphs.push_back(&preset.globalSignalChain->postChainGraph);
    }

    // One new id per bad id, decided before anything is rewritten, so a scene's copy of a node and
    // an edge in another graph that names it all land on the same replacement.
    std::unordered_map<std::string, std::string> replacements;

    for (const auto* graph : graphs)
    {
        for (const auto& node : graph->nodes)
        {
            if (!IsSafeImportedNodeId(node.id) && !replacements.contains(node.id))
            {
                replacements.emplace(node.id, GenerateGuidV4String());
            }
        }
    }

    const auto resolve = [&](std::string& id) {
        if (IsSafeImportedNodeId(id))
        {
            return true;
        }

        const auto it = replacements.find(id);

        if (it == replacements.end())
        {
            return false;
        }

        id = it->second;
        return true;
    };

    for (auto* graph : graphs)
    {
        for (auto& node : graph->nodes)
        {
            resolve(node.id);

            for (auto& resource : node.resources)
            {
                resource.filePath.clear();
            }

            // Id and alias too: a build without WASM effects registers no host (effect-aliases.json).
            if (node.type == guitarfx::EffectGuids::kWasmHost || node.type == "wasm_host" ||
                guitarfx::EffectRegistry::Instance().Resolve(node.type) == guitarfx::EffectGuids::kWasmHost)
            {
                for (auto& resource : node.resources)
                {
                    resource = guitarfx::ResourceRef{};
                    resource.resourceType = "wasm";
                }

                // WasmEffect::kDescriptorConfigKey: the UI reads the module's name, category and
                // thumbnail from it, and here it is whatever the archive wrote.
                node.config.erase("wasmGuestDescriptor");
                node.config.erase("customEffectId");
            }
        }

        std::vector<guitarfx::GraphEdge> edges;
        edges.reserve(graph->edges.size());

        for (auto edge : graph->edges)
        {
            if (resolve(edge.from) && resolve(edge.to))
            {
                edges.push_back(std::move(edge));
            }
        }

        graph->edges = std::move(edges);
    }

    for (auto& embedded : preset.embeddedResources)
    {
        embedded.originalPath.clear();
    }
}

std::filesystem::path ResolveFactoryPresetDirectory(const guitarfx::IPluginHost& host,
                                                    const std::filesystem::path& legacyResourceRoot)
{
    const auto bundledRoot = host.GetBundledAssetsPath();

    if (!bundledRoot.empty())
    {
        const auto bundledUiFactoryDir = bundledRoot / "ui" / "presets" / "factory";

        if (std::filesystem::exists(bundledUiFactoryDir))
        {
            return bundledUiFactoryDir;
        }

        const auto bundledLegacyFactoryDir = bundledRoot / "presets" / "factory";

        if (std::filesystem::exists(bundledLegacyFactoryDir))
        {
            return bundledLegacyFactoryDir;
        }
    }

    return legacyResourceRoot / "presets" / "factory";
}

std::filesystem::path NormalizePresetArchiveSavePath(const std::filesystem::path& path)
{
    const std::string filename = util::PathToUtf8(path.filename());
    std::string normalized = filename;
    std::string lowerNormalized = normalized;
    std::transform(lowerNormalized.begin(), lowerNormalized.end(), lowerNormalized.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });

    constexpr std::array<std::string_view, 2> suffixes = {
        ".soundshed.presets",
        ".soundshed.preset",
    };

    for (const auto suffix : suffixes)
    {
        while (lowerNormalized.size() >= suffix.size() * 2 &&
               lowerNormalized.compare(lowerNormalized.size() - suffix.size(), suffix.size(), suffix) == 0 &&
               lowerNormalized.compare(lowerNormalized.size() - (suffix.size() * 2), suffix.size(), suffix) == 0)
        {
            normalized.erase(normalized.size() - suffix.size());
            lowerNormalized.erase(lowerNormalized.size() - suffix.size());
        }
    }

    if (normalized == filename)
    {
        return path;
    }

    return path.parent_path() / util::PathFromUtf8(normalized);
}
} // namespace guitarfx::controller_detail
