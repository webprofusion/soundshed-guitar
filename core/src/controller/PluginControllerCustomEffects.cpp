/**
 * PluginControllerCustomEffects.cpp - Blends, custom effects and composites.
 *
 * These three share a shape: a definition stored in its own library, an entry
 * in the effect catalog so it can be placed in a chain, and a runtime
 * descriptor built from the definition. Saving one has to update all three or
 * the catalog offers something the engine cannot build.
 */

#include "PluginController.h"

#include "controller/internal/BlendSupport.h"
#include "controller/internal/ControllerUtils.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#if defined(GUITARFX_ENABLE_WASM_EFFECTS)
    #include "dsp/effects/WasmEffect.h"
#endif
#include "presets/CompositePresetStorage.h"
#include "presets/CompositePresetTypes.h"
#include "presets/PresetStorage.h"
#include "resources/CustomEffectLibrary.h"
#include "resources/ResourceLibrary.h"
#include "util/Base64.h"
#include "util/PathEncoding.h"
#include "util/PathSanitizer.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <fstream>
#include <initializer_list>
#include <optional>
#include <unordered_set>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
void PluginController::HandleSaveBlendDefinitionRequest(const nlohmann::json& payload)
{
    nlohmann::json blend = payload.value("blend", nlohmann::json::object());

    if (!blend.is_object())
    {
        ReportErrorToUI(Tr("engine.blendSaveFailed"), Tr("engine.missingBlendPayload"));
        return;
    }

    const std::string id = blend.value("id", "");

    if (id.empty())
    {
        ReportErrorToUI(Tr("engine.blendSaveFailed"), Tr("engine.missingBlendId"));
        return;
    }

    const std::string category = blend.value("category", "");
    static const std::array<std::string, 5> allowedCategories = {"pedal", "preamp", "amp", "full-rig", "cab"};

    if (!category.empty())
    {
        if (!std::any_of(allowedCategories.begin(), allowedCategories.end(),
                         [&](const std::string& e) { return e == category; }))
        {
            ReportErrorToUI(Tr("engine.blendSaveFailed"), Tr("engine.invalidCategory"));
            return;
        }
    }

    if (!mBlendLibrary.is_array())
    {
        mBlendLibrary = nlohmann::json::array();
    }

    // A saved blend is the user's own. A saved edit of a factory blend is stored and kept in
    // place of the archive's; an edit of a blend from the open preset archive lasts as long
    // as the session, since its models do.
    blend.erase(kFactoryBlendFlag);
    mFactoryArchiveBlendIds.erase(id);

    if (mPresetArchiveSessionBlendIds.contains(id))
    {
        for (auto& sessionBlend : mPresetArchiveSessionBlends)
        {
            if (sessionBlend.value("id", "") == id)
            {
                sessionBlend = blend;
            }
        }
    }

    nlohmann::json updated = nlohmann::json::array();

    for (const auto& item : mBlendLibrary)
    {
        if (item.value("id", "") != id)
        {
            updated.push_back(item);
        }
    }

    updated.push_back(blend);
    mBlendLibrary = std::move(updated);

    SaveBlendLibrary();
    RebuildSlotsUsingBlend(id);
    BroadcastState();
}

void PluginController::HandleSaveCustomEffectEntryRequest(const nlohmann::json& payload)
{
#if !defined(GUITARFX_ENABLE_WASM_EFFECTS)
    (void)payload;
    ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.customEffectsAreNotSupported"));
    return;
#else
    const nlohmann::json entryJson = payload.value("entry", nlohmann::json::object());

    if (!entryJson.is_object())
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.missingEntryPayload"));
        return;
    }

    std::string parseError;
    auto entryOpt = DeserializeCustomEffectLibraryEntry(entryJson, &parseError);

    if (!entryOpt)
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"),
                        parseError.empty() ? Tr("engine.invalidEntry") : parseError);
        return;
    }

    auto entry = *entryOpt;
    entry.baseEffectType = EffectRegistry::Instance().Resolve(entry.baseEffectType);

    if (entry.baseEffectType != EffectGuids::kWasmHost)
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.baseeffecttypeMustBeWasmHost"));
        return;
    }

    if (!mResourceLibrary.HasResource(entry.moduleResourceType, entry.moduleResourceId))
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.referencedModuleResourceWasNot"));
        return;
    }

    const auto* existing = mCustomEffectLibrary.GetEntry(entry.id);

    if (entry.category.empty())
    {
        entry.category = existing && !existing->category.empty() ? existing->category : "utility";
    }

    if (entry.createdAt.empty())
    {
        entry.createdAt = existing && !existing->createdAt.empty() ? existing->createdAt : BuildTimestampUtcIso();
    }

    if (entry.updatedAt.empty())
    {
        entry.updatedAt = BuildTimestampUtcIso();
    }

    if (entry.origin.empty() && existing && !existing->origin.empty())
    {
        entry.origin = existing->origin;
    }

    mCustomEffectLibrary.UpsertEntry(entry);
    SaveCustomEffectLibrary();
    BroadcastState();
#endif
}

void PluginController::HandleSaveCurrentCustomEffectRequest(const nlohmann::json& payload)
{
#if !defined(GUITARFX_ENABLE_WASM_EFFECTS)
    (void)payload;
    ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.customEffectsAreNotSupported"));
    return;
#else
    const std::string nodeId = payload.value("nodeId", "");

    if (nodeId.empty())
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("customEffects.missingNodeId"));
        return;
    }

    auto* targetGraph = ResolveEditTarget();
    auto* node = targetGraph ? targetGraph->FindNode(nodeId) : nullptr;

    if (!node)
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.selectedNodeWasNotFound"));
        return;
    }

    const std::string resolvedType = EffectRegistry::Instance().Resolve(node->type);

    if (resolvedType != EffectGuids::kWasmHost)
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.selectedNodeIsNotA"));
        return;
    }

    const bool applyToNode = payload.value("applyToNode", false);
    const nlohmann::json entryJson = payload.value("entry", nlohmann::json::object());

    if (!entryJson.is_object())
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.missingEntryPayload"));
        return;
    }

    const std::string linkedEntryId = [&]() -> std::string {
        if (const auto it = node->config.find("customEffectId"); it != node->config.end())
        {
            return it->second;
        }

        return {};
    }();
    const auto* linkedEntry = linkedEntryId.empty() ? nullptr : mCustomEffectLibrary.GetEntry(linkedEntryId);

    const auto getOptionalString = [&](const char* key) -> std::optional<std::string> {
        if (!entryJson.contains(key) || !entryJson[key].is_string())
        {
            return std::nullopt;
        }

        return entryJson[key].get<std::string>();
    };

    const std::optional<std::string> requestedNameOpt = getOptionalString("name");
    const std::optional<std::string> requestedCategoryOpt = getOptionalString("category");
    const std::optional<std::string> requestedDescriptionOpt = getOptionalString("description");
    const std::optional<std::string> requestedIdOpt = getOptionalString("id");
    const std::optional<std::string> requestedOriginOpt = getOptionalString("origin");
    const std::optional<std::string> requestedThumbnailOpt = getOptionalString("thumbnailDataUrl");
    const std::optional<std::string> requestedRevisionIdOpt = getOptionalString("latestRevisionId");

    ResourceRef moduleRef;

    if (!node->resources.empty())
    {
        moduleRef = node->resources.front();
    }

    if (moduleRef.resourceType.empty())
    {
        moduleRef.resourceType = "wasm";
    }

    if (moduleRef.resourceType != "wasm")
    {
        ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.theSelectedNodeIsMissing"));
        return;
    }

    std::optional<LibraryResource> moduleResource;

    if (!moduleRef.resourceId.empty())
    {
        moduleResource = mResourceLibrary.LookupResource(moduleRef.resourceType, moduleRef.resourceId);
    }

    if (!moduleResource && !moduleRef.filePath.empty())
    {
        nlohmann::json savePayload;
        savePayload["resourceType"] = moduleRef.resourceType;
        savePayload["filePath"] = util::PathToUtf8(moduleRef.filePath);
        savePayload["name"] = requestedNameOpt && !requestedNameOpt->empty()
                                  ? *requestedNameOpt
                                  : (!moduleRef.filePath.stem().empty() ? util::PathToUtf8(moduleRef.filePath.stem())
                                                                        : "Custom Effect Module");
        savePayload["category"] = "Local";
        savePayload["metadata"] = nlohmann::json::object({{"provider", kLocalResourceProvider}});

        std::string resourceSaveError;
        moduleResource = SaveLocalLibraryResource(savePayload, resourceSaveError, true);

        if (!moduleResource)
        {
            ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"),
                            resourceSaveError.empty() ? Tr("engine.failedToSaveLocalWasm") : resourceSaveError);
            return;
        }
    }

    if (!moduleResource)
    {
        if (!moduleRef.embeddedId.empty())
        {
            ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.embeddedModuleResourcesAreNot"));
        }
        else
        {
            ReportErrorToUI(Tr("customEffects.customEffectSaveFailed"), Tr("engine.selectAWasmModuleBefore"));
        }

        return;
    }

    GraphNode descriptorNode = *node;

    if (descriptorNode.resources.empty())
    {
        descriptorNode.resources.resize(1);
    }

    descriptorNode.resources.front().resourceType = moduleResource->type;
    descriptorNode.resources.front().resourceId = moduleResource->id;
    descriptorNode.resources.front().filePath.clear();
    descriptorNode.resources.front().embeddedId.clear();
    RefreshWasmNodeDescriptor(descriptorNode);

    std::optional<WasmModuleDescriptor> descriptor;

    if (const auto descriptorIt = descriptorNode.config.find(WasmEffect::kDescriptorConfigKey);
        descriptorIt != descriptorNode.config.end())
    {
        std::string parseError;
        descriptor = WasmEffect::ParseDescriptorConfig(descriptorIt->second, &parseError);

        if (!descriptor && !parseError.empty())
        {
            AppendSessionLog("WASM descriptor cache parse failed while saving current Custom Effect " + nodeId + ": " +
                             parseError);
        }
    }

    std::string entryName = requestedNameOpt.value_or("");

    if (entryName.empty() && linkedEntry && !linkedEntry->name.empty())
    {
        entryName = linkedEntry->name;
    }

    if (entryName.empty() && descriptor && !descriptor->displayName.empty())
    {
        entryName = descriptor->displayName;
    }

    if (entryName.empty() && !node->label.empty())
    {
        entryName = node->label;
    }

    if (entryName.empty() && !moduleResource->name.empty())
    {
        entryName = moduleResource->name;
    }

    if (entryName.empty())
    {
        entryName = "Custom Effect";
    }

    std::string entryId = requestedIdOpt.value_or("");

    if (entryId.empty())
    {
        entryId = linkedEntryId;
    }

    if (entryId.empty())
    {
        std::string baseId = util::SanitizePathSegment(entryName, true);

        if (baseId.empty())
        {
            baseId = "custom-effect";
        }

        entryId = baseId;
        std::size_t suffix = 2;

        while (mCustomEffectLibrary.GetEntry(entryId) != nullptr)
        {
            entryId = baseId + "-" + std::to_string(suffix++);
        }
    }

    std::string entryCategory = requestedCategoryOpt.value_or("");

    if (entryCategory.empty() && linkedEntry && !linkedEntry->category.empty())
    {
        entryCategory = linkedEntry->category;
    }

    if (entryCategory.empty() && descriptor && !descriptor->category.empty())
    {
        entryCategory = descriptor->category;
    }

    if (entryCategory.empty() && !node->category.empty())
    {
        entryCategory = node->category;
    }

    if (entryCategory.empty())
    {
        entryCategory = "utility";
    }

    std::string entryDescription = requestedDescriptionOpt.has_value() ? *requestedDescriptionOpt : std::string{};

    if (!requestedDescriptionOpt.has_value() && linkedEntry && !linkedEntry->description.empty())
    {
        entryDescription = linkedEntry->description;
    }

    if (!requestedDescriptionOpt.has_value() && entryDescription.empty() && descriptor &&
        !descriptor->description.empty())
    {
        entryDescription = descriptor->description;
    }

    nlohmann::json descriptorSummary = linkedEntry && linkedEntry->descriptorSummary.is_object()
                                           ? linkedEntry->descriptorSummary
                                           : nlohmann::json::object();

    if (descriptor)
    {
        descriptorSummary = nlohmann::json::object();

        if (!descriptor->displayName.empty())
        {
            descriptorSummary["displayName"] = descriptor->displayName;
        }

        if (!descriptor->version.empty())
        {
            descriptorSummary["version"] = descriptor->version;
        }

        if (!descriptor->category.empty())
        {
            descriptorSummary["category"] = descriptor->category;
        }

        descriptorSummary["parameterCount"] = descriptor->parameters.size();
        descriptorSummary["resourceCount"] = descriptor->exposedResources.size();
    }

    std::vector<std::string> entryTags = linkedEntry ? linkedEntry->tags : std::vector<std::string>{};

    if (entryJson.contains("tags") && entryJson["tags"].is_array())
    {
        entryTags.clear();

        for (const auto& tagValue : entryJson["tags"])
        {
            if (tagValue.is_string())
            {
                entryTags.push_back(tagValue.get<std::string>());
            }
        }
    }

    std::string entryOrigin = requestedOriginOpt.value_or("");

    if (entryOrigin.empty() && linkedEntry && !linkedEntry->origin.empty())
    {
        entryOrigin = linkedEntry->origin;
    }

    if (entryOrigin.empty())
    {
        entryOrigin = "imported";
    }

    std::string latestRevisionId = requestedRevisionIdOpt.value_or("");

    if (latestRevisionId.empty() && linkedEntry && !linkedEntry->latestRevisionId.empty())
    {
        latestRevisionId = linkedEntry->latestRevisionId;
    }

    if (latestRevisionId.empty())
    {
        if (const auto revisionIt = moduleResource->metadata.find("customEffectRevisionId");
            revisionIt != moduleResource->metadata.end())
        {
            latestRevisionId = revisionIt->second;
        }
    }

    std::string thumbnailDataUrl = requestedThumbnailOpt.value_or("");

    if (thumbnailDataUrl.empty() && linkedEntry && !linkedEntry->thumbnailDataUrl.empty())
    {
        thumbnailDataUrl = linkedEntry->thumbnailDataUrl;
    }

    if (thumbnailDataUrl.empty() && descriptor && !descriptor->thumbnailDataUrl.empty())
    {
        thumbnailDataUrl = descriptor->thumbnailDataUrl;
    }

    CustomEffectLibraryEntry entry;
    entry.id = entryId;
    entry.name = entryName;
    entry.category = entryCategory;
    entry.description = entryDescription;
    entry.baseEffectType = EffectGuids::kWasmHost;
    entry.moduleResourceType = moduleResource->type;
    entry.moduleResourceId = moduleResource->id;
    entry.latestRevisionId = latestRevisionId;
    entry.thumbnailDataUrl = thumbnailDataUrl;
    entry.tags = std::move(entryTags);
    entry.defaultParams = descriptorNode.params;
    entry.descriptorSummary = std::move(descriptorSummary);
    entry.origin = entryOrigin;
    entry.createdAt = linkedEntry && !linkedEntry->createdAt.empty() ? linkedEntry->createdAt : BuildTimestampUtcIso();
    entry.updatedAt = BuildTimestampUtcIso();

    mCustomEffectLibrary.UpsertEntry(entry);
    SaveCustomEffectLibrary();

    if (applyToNode)
    {
        if (node->resources.empty())
        {
            node->resources.resize(1);
        }

        node->resources.front().resourceType = entry.moduleResourceType;
        node->resources.front().resourceId = entry.moduleResourceId;
        node->resources.front().filePath.clear();
        node->resources.front().embeddedId.clear();
        node->config["customEffectId"] = entry.id;
        node->label = entry.name;
        node->category = entry.category;
        RefreshWasmNodeDescriptor(*node);

        if (mActivePreset)
        {
            SyncActivePresetSceneGraph();
            ApplyActivePresetInItsSlot();
        }
    }

    BroadcastState();
    SendMessageToUI(nlohmann::json{
        {"type", "customEffectSaved"},
        {"id", entry.id},
        {"name", entry.name},
        {"applyToNode", applyToNode},
        {"nodeId", nodeId},
    }
                        .dump());
#endif
}

void PluginController::HandleImportGeneratedCustomEffectRequest(const nlohmann::json& payload)
{
#if !defined(GUITARFX_ENABLE_WASM_EFFECTS)
    (void)payload;
    ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"), Tr("engine.customEffectsAreNotSupported"));
    return;
#else

    if (!WasmEffect::IsHostingEnabled())
    {
        ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"), Tr("engine.customEffectsAreTurnedOff"));
        return;
    }

    const std::string nodeId = payload.value("nodeId", "");

    if (nodeId.empty())
    {
        ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"), Tr("customEffects.missingNodeId"));
        return;
    }

    auto* targetGraph = ResolveEditTarget();
    auto* node = targetGraph ? targetGraph->FindNode(nodeId) : nullptr;

    if (!node)
    {
        ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"), Tr("engine.selectedNodeWasNotFound"));
        return;
    }

    const std::string resolvedType = EffectRegistry::Instance().Resolve(node->type);

    if (resolvedType != EffectGuids::kWasmHost)
    {
        ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"), Tr("engine.selectedNodeIsNotA"));
        return;
    }

    const nlohmann::json entryJson = payload.value("entry", nlohmann::json::object());
    const nlohmann::json moduleJson = payload.value("module", nlohmann::json::object());

    if (!entryJson.is_object() || !moduleJson.is_object())
    {
        ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"),
                        Tr("engine.missingEntryOrModulePayload"));
        return;
    }

    const std::string moduleData = moduleJson.value("data", "");

    if (moduleData.empty())
    {
        ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"),
                        Tr("engine.generatedModuleDataIsMissing"));
        return;
    }

    const bool applyToNode = payload.value("applyToNode", false);
    const auto getOptionalString = [&](const nlohmann::json& json, const char* key) -> std::optional<std::string> {
        if (!json.contains(key) || !json[key].is_string())
        {
            return std::nullopt;
        }

        return json[key].get<std::string>();
    };

    const std::string linkedEntryId = [&]() -> std::string {
        if (const auto it = node->config.find("customEffectId"); it != node->config.end())
        {
            return it->second;
        }

        return {};
    }();
    const auto* linkedEntry = linkedEntryId.empty() ? nullptr : mCustomEffectLibrary.GetEntry(linkedEntryId);

    const std::optional<std::string> requestedIdOpt = getOptionalString(entryJson, "id");
    const std::optional<std::string> requestedNameOpt = getOptionalString(entryJson, "name");
    const std::optional<std::string> requestedCategoryOpt = getOptionalString(entryJson, "category");
    const std::optional<std::string> requestedDescriptionOpt = getOptionalString(entryJson, "description");
    const std::optional<std::string> requestedOriginOpt = getOptionalString(entryJson, "origin");
    const std::optional<std::string> requestedThumbnailOpt = getOptionalString(entryJson, "thumbnailDataUrl");
    const std::optional<std::string> requestedRevisionIdOpt = getOptionalString(entryJson, "latestRevisionId");
    const std::string descriptorText = moduleJson.value("descriptorText", std::string{});
    const std::string specText = moduleJson.value("specText", std::string{});
    const nlohmann::json manifestJson = moduleJson.value("manifest", nlohmann::json::object());

    nlohmann::json savePayload = nlohmann::json::object();
    savePayload["resourceType"] = "wasm";
    savePayload["data"] = moduleData;
    savePayload["fileName"] = moduleJson.value("fileName", std::string{});
    savePayload["resourceId"] = moduleJson.value("resourceId", std::string{});
    savePayload["name"] = moduleJson.value("name", requestedNameOpt.value_or("Generated Custom Effect"));
    savePayload["category"] = moduleJson.value("category", std::string{"Custom Effects"});
    savePayload["subfolder"] = moduleJson.value("subfolder", std::string{});
    savePayload["metadata"] = moduleJson.value("metadata", nlohmann::json::object());

    if (!requestedRevisionIdOpt.value_or("").empty())
    {
        savePayload["metadata"]["customEffectRevisionId"] = *requestedRevisionIdOpt;
    }

    if (!payload.value("sessionId", std::string{}).empty())
    {
        savePayload["metadata"]["customEffectSessionId"] = payload.value("sessionId", std::string{});
    }

    savePayload["metadata"]["customEffectOrigin"] = requestedOriginOpt.value_or("generated");

    std::string resourceSaveError;
    auto moduleResource = SaveLocalLibraryResource(savePayload, resourceSaveError, true);

    if (!moduleResource)
    {
        ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"),
                        resourceSaveError.empty() ? Tr("engine.failedToSaveGeneratedWasm") : resourceSaveError);
        return;
    }

    const auto writeTextArtifact = [&](const std::filesystem::path& targetPath, const std::string& content) {
        const std::vector<std::uint8_t> bytes(content.begin(), content.end());
        return WriteFile(targetPath, bytes);
    };

    const auto persistArtifactPath = [&](const char* metadataKey, const std::filesystem::path& path) {
        moduleResource->metadata[metadataKey] = util::PathToUtf8(path.lexically_normal());
    };

    const auto bundleDir = moduleResource->filePath.parent_path();

    if (!bundleDir.empty())
    {
        if (!descriptorText.empty())
        {
            const auto descriptorPath = bundleDir / "descriptor.txt";

            if (!writeTextArtifact(descriptorPath, descriptorText))
            {
                ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"),
                                Tr("engine.failedToWriteGeneratedDescriptor"));
                return;
            }

            persistArtifactPath("customEffectDescriptorPath", descriptorPath);
        }

        if (!specText.empty())
        {
            const auto specPath = bundleDir / "spec.txt";

            if (!writeTextArtifact(specPath, specText))
            {
                ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"),
                                Tr("engine.failedToWriteGeneratedImplementation"));
                return;
            }

            persistArtifactPath("customEffectSpecPath", specPath);
        }

        if (manifestJson.is_object() && !manifestJson.empty())
        {
            const auto manifestPath = bundleDir / "manifest.json";

            if (!writeTextArtifact(manifestPath, manifestJson.dump(2)))
            {
                ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"),
                                Tr("engine.failedToWriteGeneratedManifest"));
                return;
            }

            persistArtifactPath("customEffectManifestPath", manifestPath);

            const auto validationIt = manifestJson.find("validation");

            if (validationIt != manifestJson.end() && validationIt->is_object())
            {
                const auto validationPath = bundleDir / "validation-report.json";

                if (!writeTextArtifact(validationPath, validationIt->dump(2)))
                {
                    ReportErrorToUI(Tr("customEffects.generatedCustomEffectImportFailed"),
                                    Tr("engine.failedToWriteGeneratedValidation"));
                    return;
                }

                persistArtifactPath("customEffectValidationPath", validationPath);
            }
        }
    }

    mResourceLibrary.UpdateResource(moduleResource->type, moduleResource->id, *moduleResource);
    AppendUserLibraryResource(*moduleResource);

    GraphNode descriptorNode = *node;

    if (descriptorNode.resources.empty())
    {
        descriptorNode.resources.resize(1);
    }

    descriptorNode.resources.front().resourceType = moduleResource->type;
    descriptorNode.resources.front().resourceId = moduleResource->id;
    descriptorNode.resources.front().filePath.clear();
    descriptorNode.resources.front().embeddedId.clear();

    std::map<std::string, double> requestedDefaultParams;

    if (entryJson.contains("defaultParams") && entryJson["defaultParams"].is_object())
    {
        for (const auto& item : entryJson["defaultParams"].items())
        {
            if (item.value().is_number())
            {
                requestedDefaultParams[item.key()] = item.value().get<double>();
            }
        }
    }

    if (!requestedDefaultParams.empty())
    {
        descriptorNode.params = requestedDefaultParams;
    }

    RefreshWasmNodeDescriptor(descriptorNode);

    std::optional<WasmModuleDescriptor> descriptor;

    if (const auto descriptorIt = descriptorNode.config.find(WasmEffect::kDescriptorConfigKey);
        descriptorIt != descriptorNode.config.end())
    {
        std::string parseError;
        descriptor = WasmEffect::ParseDescriptorConfig(descriptorIt->second, &parseError);

        if (!descriptor && !parseError.empty())
        {
            AppendSessionLog("WASM descriptor cache parse failed while importing generated Custom Effect " + nodeId +
                             ": " + parseError);
        }
    }

    std::string entryName = requestedNameOpt.value_or("");

    if (entryName.empty() && linkedEntry && !linkedEntry->name.empty())
    {
        entryName = linkedEntry->name;
    }

    if (entryName.empty() && descriptor && !descriptor->displayName.empty())
    {
        entryName = descriptor->displayName;
    }

    if (entryName.empty() && !moduleResource->name.empty())
    {
        entryName = moduleResource->name;
    }

    if (entryName.empty())
    {
        entryName = "Custom Effect";
    }

    std::string entryId = requestedIdOpt.value_or("");

    if (entryId.empty())
    {
        entryId = linkedEntryId;
    }

    if (entryId.empty())
    {
        std::string baseId = util::SanitizePathSegment(entryName, true);

        if (baseId.empty())
        {
            baseId = "custom-effect";
        }

        entryId = baseId;
        std::size_t suffix = 2;

        while (mCustomEffectLibrary.GetEntry(entryId) != nullptr)
        {
            entryId = baseId + "-" + std::to_string(suffix++);
        }
    }

    std::string entryCategory = requestedCategoryOpt.value_or("");

    if (entryCategory.empty() && linkedEntry && !linkedEntry->category.empty())
    {
        entryCategory = linkedEntry->category;
    }

    if (entryCategory.empty() && descriptor && !descriptor->category.empty())
    {
        entryCategory = descriptor->category;
    }

    if (entryCategory.empty() && !node->category.empty())
    {
        entryCategory = node->category;
    }

    if (entryCategory.empty())
    {
        entryCategory = "utility";
    }

    std::string entryDescription = requestedDescriptionOpt.value_or("");

    if (entryDescription.empty() && linkedEntry && !linkedEntry->description.empty())
    {
        entryDescription = linkedEntry->description;
    }

    if (entryDescription.empty() && descriptor && !descriptor->description.empty())
    {
        entryDescription = descriptor->description;
    }

    nlohmann::json descriptorSummary =
        entryJson.contains("descriptorSummary") && entryJson["descriptorSummary"].is_object()
            ? entryJson["descriptorSummary"]
            : nlohmann::json::object();

    if (descriptorSummary.empty() && linkedEntry && linkedEntry->descriptorSummary.is_object())
    {
        descriptorSummary = linkedEntry->descriptorSummary;
    }

    if (descriptor)
    {
        descriptorSummary = nlohmann::json::object();

        if (!descriptor->displayName.empty())
        {
            descriptorSummary["displayName"] = descriptor->displayName;
        }

        if (!descriptor->version.empty())
        {
            descriptorSummary["version"] = descriptor->version;
        }

        if (!descriptor->category.empty())
        {
            descriptorSummary["category"] = descriptor->category;
        }

        descriptorSummary["parameterCount"] = descriptor->parameters.size();
        descriptorSummary["resourceCount"] = descriptor->exposedResources.size();
    }

    std::vector<std::string> entryTags = linkedEntry ? linkedEntry->tags : std::vector<std::string>{};

    if (entryJson.contains("tags") && entryJson["tags"].is_array())
    {
        entryTags.clear();

        for (const auto& tagValue : entryJson["tags"])
        {
            if (tagValue.is_string())
            {
                entryTags.push_back(tagValue.get<std::string>());
            }
        }
    }

    std::string entryOrigin = requestedOriginOpt.value_or("");

    if (entryOrigin.empty() && linkedEntry && !linkedEntry->origin.empty())
    {
        entryOrigin = linkedEntry->origin;
    }

    if (entryOrigin.empty())
    {
        entryOrigin = "generated";
    }

    std::string latestRevisionId = requestedRevisionIdOpt.value_or("");

    if (latestRevisionId.empty() && linkedEntry && !linkedEntry->latestRevisionId.empty())
    {
        latestRevisionId = linkedEntry->latestRevisionId;
    }

    if (latestRevisionId.empty())
    {
        if (const auto revisionIt = moduleResource->metadata.find("customEffectRevisionId");
            revisionIt != moduleResource->metadata.end())
        {
            latestRevisionId = revisionIt->second;
        }
    }

    std::string thumbnailDataUrl = requestedThumbnailOpt.value_or("");

    if (thumbnailDataUrl.empty() && linkedEntry && !linkedEntry->thumbnailDataUrl.empty())
    {
        thumbnailDataUrl = linkedEntry->thumbnailDataUrl;
    }

    if (thumbnailDataUrl.empty() && descriptor && !descriptor->thumbnailDataUrl.empty())
    {
        thumbnailDataUrl = descriptor->thumbnailDataUrl;
    }

    CustomEffectLibraryEntry entry;
    entry.id = entryId;
    entry.name = entryName;
    entry.category = entryCategory;
    entry.description = entryDescription;
    entry.baseEffectType = EffectGuids::kWasmHost;
    entry.moduleResourceType = moduleResource->type;
    entry.moduleResourceId = moduleResource->id;
    entry.latestRevisionId = latestRevisionId;
    entry.thumbnailDataUrl = thumbnailDataUrl;
    entry.tags = std::move(entryTags);
    entry.defaultParams = !requestedDefaultParams.empty() ? requestedDefaultParams : descriptorNode.params;
    entry.descriptorSummary = std::move(descriptorSummary);
    entry.origin = entryOrigin;
    entry.createdAt = linkedEntry && !linkedEntry->createdAt.empty() ? linkedEntry->createdAt : BuildTimestampUtcIso();
    entry.updatedAt = BuildTimestampUtcIso();

    mCustomEffectLibrary.UpsertEntry(entry);
    SaveCustomEffectLibrary();

    if (applyToNode)
    {
        if (node->resources.empty())
        {
            node->resources.resize(1);
        }

        node->resources.front().resourceType = entry.moduleResourceType;
        node->resources.front().resourceId = entry.moduleResourceId;
        node->resources.front().filePath.clear();
        node->resources.front().embeddedId.clear();
        node->config["customEffectId"] = entry.id;
        node->label = entry.name;
        node->category = entry.category;

        if (!entry.defaultParams.empty())
        {
            node->params = entry.defaultParams;
        }

        RefreshWasmNodeDescriptor(*node);

        if (mActivePreset)
        {
            SyncActivePresetSceneGraph();
            ApplyActivePresetInItsSlot();
        }
    }

    BroadcastState();
    SendMessageToUI(nlohmann::json{
        {"type", "customEffectSaved"},
        {"id", entry.id},
        {"name", entry.name},
        {"applyToNode", applyToNode},
        {"nodeId", nodeId},
    }
                        .dump());
#endif
}

void PluginController::HandleExportGeneratedCustomEffectBundleRequest(const nlohmann::json& payload)
{
    const std::string dataEncoded = payload.value("data", "");
    const std::string suggestedName = payload.value("fileName", "custom-effect.custom-effect.zip");

    if (dataEncoded.empty())
    {
        SendMessageToUI(nlohmann::json{{"type", "generatedCustomEffectBundleExportFailed"},
                                       {"message", Tr("engine.missingExportData")}}
                            .dump());
        return;
    }

    mHost.SaveFileAsync(BrowseFileType::ArchiveFile, Tr("engine.downloadCustomEffectBundle"), suggestedName,
                        [this, dataEncoded](const BrowseFileResult& result) {
                            if (!result.success)
                            {
                                SendMessageToUI(nlohmann::json{
                                    {"type", "generatedCustomEffectBundleExportFailed"},
                                    {"message", Tr("engine.exportCancelled")},
                                    {"canceled",
                                     true}}.dump());
                                return;
                            }

                            const auto decodedBytes = util::DecodeBase64(dataEncoded);

                            if (decodedBytes.empty())
                            {
                                SendMessageToUI(nlohmann::json{{"type", "generatedCustomEffectBundleExportFailed"},
                                                               {"message", Tr("engine.invalidExportData")}}
                                                    .dump());
                                return;
                            }

                            if (!WriteFile(result.path, decodedBytes))
                            {
                                SendMessageToUI(nlohmann::json{{"type", "generatedCustomEffectBundleExportFailed"},
                                                               {"message", Tr("engine.failedToWriteFile")}}
                                                    .dump());
                                return;
                            }

                            SendMessageToUI(nlohmann::json{{"type", "generatedCustomEffectBundleExportSaved"},
                                                           {"path", util::PathToUtf8(result.path)}}
                                                .dump());
                            AppendSessionLog("Generated Custom Effect bundle exported: " +
                                             util::PathToUtf8(result.path));
                        });
}

void PluginController::HandleDeleteBlendDefinitionRequest(const nlohmann::json& payload)
{
    const std::string id = payload.value("blendId", "");

    if (id.empty())
    {
        ReportErrorToUI(Tr("engine.blendDeleteFailed"), Tr("engine.missingBlendId"));
        return;
    }

    if (mFactoryArchiveBlendIds.contains(id))
    {
        ReportErrorToUI(Tr("engine.blendDeleteFailed"), Tr("engine.factoryBlendsComeWithTheir"));
        return;
    }

    if (mPresetArchiveSessionBlendIds.contains(id))
    {
        ReportErrorToUI(Tr("engine.blendDeleteFailed"), Tr("engine.thisBlendBelongsToThe"));
        return;
    }

    // Deleting a saved edit of a factory blend brings the archive's version back, so no preset
    // loses its blend.
    const bool restoresFactoryBlend = FindBlendDefinition(mFactoryArchiveBlends, id) != nullptr;

    if (!restoresFactoryBlend)
    {
        if (const auto usage = FindFirstBlendUsage(id))
        {
            ReportErrorToUI(Tr("engine.blendDeleteFailed"), *usage);
            return;
        }
    }

    if (!mBlendLibrary.is_array())
    {
        mBlendLibrary = nlohmann::json::array();
    }

    nlohmann::json updated = nlohmann::json::array();
    bool removed = false;

    for (const auto& item : mBlendLibrary)
    {
        if (item.value("id", "") == id)
        {
            removed = true;
            continue;
        }

        updated.push_back(item);
    }

    if (!removed)
    {
        ReportErrorToUI(Tr("engine.blendDeleteFailed"), Tr("blends.blendNotFound"));
        return;
    }

    mBlendLibrary = std::move(updated);
    SaveBlendLibrary();

    if (restoresFactoryBlend)
    {
        MergeTransientBlends();
        RebuildSlotsUsingBlend(id);
    }

    BroadcastState();
}

void PluginController::HandleDeleteCustomEffectEntryRequest(const nlohmann::json& payload)
{
    const std::string id = payload.value("id", "");

    if (id.empty())
    {
        ReportErrorToUI(Tr("engine.customEffectDeleteFailed"), Tr("engine.missingEntryId"));
        return;
    }

    if (!mCustomEffectLibrary.RemoveEntry(id))
    {
        ReportErrorToUI(Tr("engine.customEffectDeleteFailed"), Tr("engine.entryNotFound"));
        return;
    }

    SaveCustomEffectLibrary();
    BroadcastState();
}

// ════════════════════════════════════════════════════════════════════
// Composite (Multi-Rig) Preset handlers
// ════════════════════════════════════════════════════════════════════

void PluginController::HandleSaveCompositePresetRequest(const nlohmann::json& payload)
{
    const std::string name = payload.value("name", "");

    if (name.empty())
    {
        ReportErrorToUI(Tr("engine.saveMultiRigFailed"), Tr("customEffects.aNameIsRequired"));
        return;
    }

    const std::string description = payload.value("description", "");
    const nlohmann::json tagsPayload = payload.value("tags", nlohmann::json::array());

    // Build CompositePreset from current mixer state
    CompositePreset cp;
    cp.name = name;
    cp.description = description;
    cp.mixGainDb = mPresetMixer.GetMixGainDb();

    for (const auto& cfg : SnapshotActivePresetConfigs())
    {
        CompositePresetSlot slot;
        slot.slotId = cfg.id;
        slot.presetId = cfg.id;
        slot.mix = cfg.mix;
        slot.pan = cfg.pan;
        slot.mute = cfg.mute;
        slot.solo = cfg.solo;
        slot.inputSource = PresetInputSourceToString(cfg.inputSource);
        cp.slots.push_back(std::move(slot));
    }

    if (cp.slots.empty())
    {
        ReportErrorToUI(Tr("engine.saveMultiRigFailed"), Tr("engine.noActivePresetsInMixer"));
        return;
    }

    if (tagsPayload.is_array())
    {
        for (const auto& tagValue : tagsPayload)
        {
            if (!tagValue.is_string())
            {
                continue;
            }

            std::string tag = tagValue.get<std::string>();
            const auto isSpace = [](unsigned char ch) { return std::isspace(ch) != 0; };
            tag.erase(tag.begin(), std::find_if(tag.begin(), tag.end(),
                                                [&](char ch) { return !isSpace(static_cast<unsigned char>(ch)); }));
            tag.erase(std::find_if(tag.rbegin(), tag.rend(),
                                   [&](char ch) { return !isSpace(static_cast<unsigned char>(ch)); })
                          .base(),
                      tag.end());

            if (!tag.empty())
            {
                cp.tags.push_back(tag);
            }
        }
    }

    // Assign id and timestamps
    const std::string existingId = payload.value("id", "");

    if (!existingId.empty())
    {
        cp.id = existingId;

        // Updating in place keeps the original creation time; only modifiedAt moves.
        if (const auto existing = CompositePresetStorage::LoadFromStore(Store(), existingId))
        {
            cp.createdAt = existing->createdAt;
        }
    }
    else
    {
        // Generate a simple id from name + timestamp
        const auto now = std::chrono::system_clock::now();
        const auto ts = std::chrono::duration_cast<std::chrono::seconds>(now.time_since_epoch()).count();
        cp.id = guitarfx::util::SanitizeFilename(name) + "_" + std::to_string(ts);
    }

    const auto now = std::chrono::system_clock::now();
    const auto tt = std::chrono::system_clock::to_time_t(now);
    std::ostringstream oss;
    oss << std::put_time(std::gmtime(&tt), "%Y-%m-%dT%H:%M:%SZ");
    const std::string ts = oss.str();

    if (cp.createdAt.empty())
    {
        cp.createdAt = ts;
    }

    cp.modifiedAt = ts;

    if (!CompositePresetStorage::SaveToStore(Store(), cp))
    {
        ReportErrorToUI(Tr("engine.saveMultiRigFailed"), Tr("engine.couldNotWriteTheMulti"));
        return;
    }

    // Confirm save to UI and send updated list
    SendMessageToUI(nlohmann::json{{"type", "compositePresetSaved"}, {"id", cp.id}, {"name", cp.name}}.dump());
    SendCompositePresetListToUI();
}

void PluginController::HandleLoadCompositePresetRequest(const nlohmann::json& payload)
{
    const std::string id = payload.value("id", "");

    if (id.empty())
    {
        ReportErrorToUI(Tr("engine.loadMultiRigFailed"), Tr("presets.missingPresetId"));
        return;
    }

    const auto cpOpt = CompositePresetStorage::LoadFromStore(Store(), id);

    if (!cpOpt)
    {
        ReportErrorToUI(Tr("engine.loadMultiRigFailed"), Tr("engine.presetNotFound2", {{"value", id}}));
        return;
    }

    const auto& cp = *cpOpt;

    // Clear existing mixer slots
    for (const auto& pid : SnapshotActivePresetIds())
    {
        RemoveActivePreset(pid);
    }

    // Load each slot
    for (const auto& slot : cp.slots)
    {
        if (!AddActivePresetById(slot.presetId))
        {
            continue;
        }

        SetActivePresetMix(slot.presetId, slot.mix);
        SetActivePresetPan(slot.presetId, slot.pan);
        SetActivePresetMute(slot.presetId, slot.mute);
        SetActivePresetSolo(slot.presetId, slot.solo);
        SetActivePresetInputSource(slot.presetId, PresetInputSourceFromString(slot.inputSource));
    }

    // The mix's own level. The global output gain is a per-instance setting and is not
    // touched here, the same as for any preset load.
    SetMixGainDb(cp.mixGainDb);

    // Notify UI
    SendMessageToUI(nlohmann::json{{"type", "compositePresetLoaded"}, {"id", cp.id}, {"name", cp.name}}.dump());
    BroadcastState();
}

void PluginController::HandleGetCompositePresetListRequest()
{
    SendCompositePresetListToUI();
}

void PluginController::HandleRemoveCompositePresetRequest(const nlohmann::json& payload)
{
    const std::string id = payload.value("id", "");

    if (id.empty())
    {
        ReportErrorToUI(Tr("engine.removeMultiRigFailed"), Tr("presets.missingPresetId"));
        return;
    }

    const bool removed = CompositePresetStorage::DeleteFromStore(Store(), id);

    if (!removed)
    {
        ReportErrorToUI(Tr("engine.removeMultiRigFailed"), Tr("engine.presetNotFound2", {{"value", id}}));
        return;
    }

    SendCompositePresetListToUI();
}

void PluginController::HandleSaveBlendArchiveRequest(const nlohmann::json& payload)
{
    const std::string dataEncoded = payload.value("data", "");
    const std::string suggestedName = payload.value("fileName", "blend.namz");

    if (dataEncoded.empty())
    {
        SendMessageToUI(
            nlohmann::json{{"type", "blendExportFailed"}, {"message", Tr("engine.missingExportData")}}.dump());
        return;
    }

    mHost.SaveFileAsync(
        BrowseFileType::ArchiveFile, Tr("engine.saveBlendArchive"), suggestedName,
        [this, dataEncoded](const BrowseFileResult& result) {
            if (!result.success)
            {
                SendMessageToUI(nlohmann::json{
                    {"type", "blendExportFailed"}, {"message", Tr("engine.saveCancelled")}, {"canceled", true}}
                                    .dump());
                return;
            }

            const auto decodedBytes = util::DecodeBase64(dataEncoded);

            if (decodedBytes.empty())
            {
                SendMessageToUI(
                    nlohmann::json{{"type", "blendExportFailed"}, {"message", Tr("engine.invalidExportData")}}.dump());
                return;
            }

            if (!WriteFile(result.path, decodedBytes))
            {
                SendMessageToUI(
                    nlohmann::json{{"type", "blendExportFailed"}, {"message", Tr("engine.failedToSaveFile")}}.dump());
                return;
            }

            SendMessageToUI(
                nlohmann::json{{"type", "blendExportSaved"}, {"path", util::PathToUtf8(result.path)}}.dump());
            AppendSessionLog("Blend export saved: " + util::PathToUtf8(result.path));
        });
}

namespace
{
bool IsSafeCompositeId(const std::string& id)
{
    if (id.empty() || id.size() > 128 || id.front() == '.' || id.back() == '.' || id.find("..") != std::string::npos)
    {
        return false;
    }

    for (unsigned char ch : id)
    {
        const bool ok = (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || (ch >= '0' && ch <= '9') || ch == '-' ||
                        ch == '_' || ch == '.';

        if (!ok)
        {
            return false;
        }
    }

    return true;
}

std::string GenerateCompositeId()
{
    const auto ms =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();
    static std::uint64_t counter = 0;
    return "composite-" + std::to_string(ms) + "-" + std::to_string(++counter);
}

bool GraphReferencesCompositeRecursive(const CompositeEffectLibrary& library, const SignalGraph& graph,
                                       const std::string& targetId, std::unordered_set<std::string>& visited)
{
    static constexpr std::string_view kPrefix = "composite:";

    for (const auto& node : graph.nodes)
    {
        if (node.type.rfind(kPrefix, 0) != 0)
        {
            continue;
        }

        const std::string childId = node.type.substr(kPrefix.size());

        if (childId == targetId)
        {
            return true;
        }

        if (!visited.insert(childId).second)
        {
            continue;
        }

        if (const auto* childDef = library.GetDefinition(childId))
        {
            if (GraphReferencesCompositeRecursive(library, childDef->innerGraph, targetId, visited))
            {
                return true;
            }
        }
    }

    return false;
}

Preset BuildPresetFromComposite(const CompositeEffectDefinition& def)
{
    Preset preset;
    preset.id = def.id;
    preset.name = def.name.empty() ? "Untitled Composite" : def.name;
    preset.author = def.author;
    preset.category = def.category.empty() ? "channel" : def.category;
    preset.description = def.description;
    preset.tags = def.tags;
    preset.createdAt = def.createdAt;
    preset.modifiedAt = def.modifiedAt;
    preset.graph = def.innerGraph;

    CompositeSpec spec;
    spec.effectCategory = def.category.empty() ? "channel" : def.category;
    spec.exposedParams = def.exposedParams;
    spec.exposedResources = def.exposedResources;
    preset.composite = std::move(spec);
    return preset;
}

CompositeEffectDefinition BuildCompositeFromPreset(const Preset& preset)
{
    CompositeEffectDefinition def;
    def.id = preset.id;
    def.name = preset.name.empty() ? "Untitled Composite" : preset.name;
    def.author = preset.author;
    def.description = preset.description;
    def.tags = preset.tags;
    def.createdAt = preset.createdAt;
    def.modifiedAt = preset.modifiedAt;
    def.version = 1;

    // A composite has a single inner signal chain: if a preset has scenes, use the first scene's graph.
    def.innerGraph = !preset.scenes.empty() ? preset.scenes.front().graph : preset.graph;

    if (preset.composite.has_value())
    {
        def.category = preset.composite->effectCategory.empty() ? "channel" : preset.composite->effectCategory;
        def.exposedParams = preset.composite->exposedParams;
        def.exposedResources = preset.composite->exposedResources;
    }
    else
    {
        def.category = "channel";
    }

    return def;
}
} // namespace

bool PluginController::CompositeGraphCreatesCycle(const std::string& compositeId, const SignalGraph& graph) const
{
    if (compositeId.empty())
    {
        return false;
    }

    std::unordered_set<std::string> visited;
    return GraphReferencesCompositeRecursive(mCompositeLibrary, graph, compositeId, visited);
}

void PluginController::RebuildSlotsUsingComposite(const std::string& compositeId)
{
    if (compositeId.empty())
    {
        return;
    }

    const auto graphUses = [this, &compositeId](const SignalGraph& graph) {
        std::unordered_set<std::string> visited;
        return GraphReferencesCompositeRecursive(mCompositeLibrary, graph, compositeId, visited);
    };

    const auto slots = SnapshotActivePresetConfigs();

    for (const auto& slot : slots)
    {
        if (mActivePreset && slot.id == mActivePresetId)
        {
            if (!graphUses(mActivePreset->graph))
            {
                continue;
            }

            CaptureLiveHostedPluginStateIntoActivePreset();
            ApplyActivePresetInItsSlot();
            mPendingStateBroadcast = true;
            continue;
        }

        const auto cached = mMixerPresetJsonCache.find(slot.id);

        if (cached == mMixerPresetJsonCache.end())
        {
            continue;
        }

        auto slotPreset = PresetStorage::DeserializeFromJson(cached->second);

        if (!slotPreset || !graphUses(slotPreset->graph))
        {
            continue;
        }

        CaptureMixerSlotHostedPluginState(*slotPreset, slot.id);
        ReplaceActiveMixerPresetInPlace(*slotPreset, slot.id, slot.name);
    }
}

void PluginController::HandleSaveCompositeDefinitionRequest(const nlohmann::json& payload)
{
    const nlohmann::json defJson = payload.value("definition", nlohmann::json::object());

    if (!defJson.is_object() || defJson.empty())
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.missingDefinitionPayload"));
        return;
    }

    CompositeEffectDefinition def;
    try
    {
        def = DeserializeCompositeEffectDefinition(defJson);
    }
    catch (const std::exception& e)
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.invalidDefinition", {{"error", e.what()}}));
        return;
    }

    if (!def.IsValid())
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.definitionIsInvalidMissingId"));
        return;
    }

    if (!IsSafeCompositeId(def.id))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.compositeIdContainsUnsupportedCharacters"));
        return;
    }

    if (CompositeGraphCreatesCycle(def.id, def.innerGraph))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.aCompositeEffectCannotContain"));
        return;
    }

    const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites" / "user";

    if (!mCompositeLibrary.SaveDefinition(def, userDir))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.couldNotWriteDefinitionFile"));
        return;
    }

    mCompositeLibrary.AddDefinition(def);
    TouchSharedSyncState({"compositeEffects"});
    RebuildSlotsUsingComposite(def.id);

    nlohmann::json response;
    response["type"] = "compositeDefinitionAdded";
    response["definition"] = SerializeCompositeEffectDefinition(def);
    SendMessageToUI(response.dump());
    SendEffectCatalogToUI();
    BroadcastState();
}

void PluginController::HandleDeleteCompositeDefinitionRequest(const nlohmann::json& payload)
{
    const std::string id = payload.value("id", "");

    if (id.empty() || !IsSafeCompositeId(id))
    {
        ReportErrorToUI(Tr("engine.compositeDeleteFailed"), Tr("engine.missingOrInvalidDefinitionId"));
        return;
    }

    const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites" / "user";
    mCompositeLibrary.DeleteDefinition(id, userDir);
    TouchSharedSyncState({"compositeEffects"});

    nlohmann::json response;
    response["type"] = "compositeDefinitionRemoved";
    response["id"] = id;
    SendMessageToUI(response.dump());
    SendEffectCatalogToUI();
    BroadcastState();
}

void PluginController::RememberPresetBeforeCompositeEdit()
{
    if (mActivePreset && !mActivePreset->composite.has_value())
    {
        mPresetBeforeCompositeEdit = *mActivePreset;
        mPresetIdBeforeCompositeEdit = mActivePresetId;
        mSceneIdBeforeCompositeEdit = mActiveSceneId;
    }
}

void PluginController::HandleCancelCompositeEditRequest()
{
    if (!mActivePreset || !mActivePreset->composite.has_value())
    {
        return;
    }

    if (mPresetBeforeCompositeEdit)
    {
        Preset restored = std::move(*mPresetBeforeCompositeEdit);
        mPresetBeforeCompositeEdit.reset();
        mActivePresetId = std::exchange(mPresetIdBeforeCompositeEdit, {});
        mActiveSceneId = std::exchange(mSceneIdBeforeCompositeEdit, {});

        if (mActivePresetId.empty())
        {
            mActivePresetId = restored.id;
        }

        ApplyPreset(restored);
        CaptureActivePresetBaseline();
        AppendSessionLog("Cancelled composite edit; restored preset: " + restored.name);
        BroadcastState();
        return;
    }

    ActivateNewPreset(false);
    CaptureActivePresetBaseline();
    AppendSessionLog("Cancelled composite edit; loaded default preset");
    BroadcastState();
}

void PluginController::HandleOpenCompositeForEditRequest(const nlohmann::json& payload)
{
    const std::string compositeId = payload.value("compositeId", "");

    if (compositeId.empty())
    {
        ReportErrorToUI(Tr("engine.openCompositeFailed"), Tr("engine.missingCompositeid"));
        return;
    }

    const auto* def = mCompositeLibrary.GetDefinition(compositeId);

    if (!def)
    {
        ReportErrorToUI(Tr("engine.openCompositeFailed"),
                        Tr("engine.compositeNotFound", {{"compositeId", compositeId}}));
        return;
    }

    RememberPresetBeforeCompositeEdit();
    Preset preset = BuildPresetFromComposite(*def);
    mActiveSceneId.clear();
    mActivePresetId = preset.id;
    ApplyPreset(preset);
    CaptureActivePresetBaseline();
    AppendSessionLog("Opened composite for editing: " + def->id + " (" + def->name + ")");
    BroadcastState();
}

void PluginController::HandleNewCompositeRequest(const nlohmann::json& payload)
{
    CompositeEffectDefinition def;
    def.id = GenerateCompositeId();
    def.name = payload.value("name", "New Composite Effect");
    def.category = payload.value("category", "channel");
    def.version = 1;
    def.createdAt = BuildUtcIsoTimestamp();
    def.modifiedAt = def.createdAt;

    GraphNode inNode;
    inNode.id = "__input__";
    inNode.type = kNodeTypeInput;
    inNode.label = "Input";
    inNode.category = "utility";
    GraphNode outNode;
    outNode.id = "__output__";
    outNode.type = kNodeTypeOutput;
    outNode.label = "Output";
    outNode.category = "utility";
    GraphEdge edge;
    edge.from = "__input__";
    edge.to = "__output__";
    def.innerGraph.nodes = {std::move(inNode), std::move(outNode)};
    def.innerGraph.edges = {std::move(edge)};

    RememberPresetBeforeCompositeEdit();
    Preset preset = BuildPresetFromComposite(def);
    mActiveSceneId.clear();
    mActivePresetId = preset.id;
    ApplyPreset(preset);
    CaptureActivePresetBaseline();
    AppendSessionLog("Created new composite draft: " + def.id);
    BroadcastState();
}

void PluginController::HandleCloneCompositeRequest(const nlohmann::json& payload)
{
    const std::string compositeId = payload.value("compositeId", "");
    const auto* src = mCompositeLibrary.GetDefinition(compositeId);

    if (!src)
    {
        ReportErrorToUI(Tr("engine.cloneCompositeFailed"),
                        Tr("engine.compositeNotFound", {{"compositeId", compositeId}}));
        return;
    }

    CompositeEffectDefinition copy = *src;
    copy.id = GenerateCompositeId();
    copy.name = (src->name.empty() ? compositeId : src->name) + " (Copy)";
    copy.createdAt = BuildUtcIsoTimestamp();
    copy.modifiedAt = copy.createdAt;

    RememberPresetBeforeCompositeEdit();
    Preset preset = BuildPresetFromComposite(copy);
    mActiveSceneId.clear();
    mActivePresetId = preset.id;
    ApplyPreset(preset);
    CaptureActivePresetBaseline();
    AppendSessionLog("Cloned composite for editing: " + copy.id);
    BroadcastState();
}

void PluginController::HandleUpdateActiveCompositeSpecRequest(const nlohmann::json& payload)
{
    if (!mActivePreset)
    {
        return;
    }

    if (!mActivePreset->composite.has_value())
    {
        mActivePreset->composite = CompositeSpec{};
    }

    auto& spec = *mActivePreset->composite;

    if (const auto it = payload.find("effectCategory"); it != payload.end() && it->is_string())
    {
        spec.effectCategory = it->get<std::string>();
        mActivePreset->category = spec.effectCategory;
    }

    if (const auto it = payload.find("name"); it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        mActivePreset->name = it->get<std::string>();
    }

    if (const auto it = payload.find("description"); it != payload.end() && it->is_string())
    {
        mActivePreset->description = it->get<std::string>();
    }

    if (const auto it = payload.find("author"); it != payload.end() && it->is_string())
    {
        mActivePreset->author = it->get<std::string>();
    }

    if (const auto it = payload.find("tags"); it != payload.end() && it->is_array())
    {
        mActivePreset->tags.clear();

        for (const auto& tag : *it)
        {
            if (tag.is_string() && !tag.get<std::string>().empty())
            {
                mActivePreset->tags.push_back(tag.get<std::string>());
            }
        }
    }

    if (const auto it = payload.find("exposedParams"); it != payload.end() && it->is_array())
    {
        spec.exposedParams.clear();

        for (const auto& epJson : *it)
        {
            if (epJson.is_object())
            {
                spec.exposedParams.push_back(DeserializeExposedParameter(epJson));
            }
        }
    }

    if (const auto it = payload.find("exposedResources"); it != payload.end() && it->is_array())
    {
        spec.exposedResources.clear();

        for (const auto& erJson : *it)
        {
            if (erJson.is_object())
            {
                spec.exposedResources.push_back(DeserializeExposedResource(erJson));
            }
        }
    }

    MirrorActivePresetJson();
    BroadcastState(StateScope::PresetOnly);
}

void PluginController::HandleSaveActiveAsCompositeRequest(const nlohmann::json& payload)
{
    EnsureBasicGraph();

    if (!mActivePreset)
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.noActiveSignalChainTo"));
        return;
    }

    CaptureLiveHostedPluginStateIntoActivePreset();
    SyncActivePresetSceneGraph();

    const bool wasComposite = mActivePreset->composite.has_value();
    const bool saveAsNew = payload.value("saveAsNew", false) || !wasComposite;
    CompositeEffectDefinition def = BuildCompositeFromPreset(*mActivePreset);

    if (saveAsNew)
    {
        def.id = GenerateCompositeId();
        def.createdAt = BuildUtcIsoTimestamp();
    }

    if (const auto it = payload.find("id"); it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        def.id = it->get<std::string>();
    }

    if (const auto it = payload.find("name"); it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        def.name = it->get<std::string>();
    }

    if (const auto it = payload.find("effectCategory");
        it != payload.end() && it->is_string() && !it->get<std::string>().empty())
    {
        def.category = it->get<std::string>();
    }
    else if (const auto it2 = payload.find("category");
             it2 != payload.end() && it2->is_string() && !it2->get<std::string>().empty())
    {
        def.category = it2->get<std::string>();
    }

    if (const auto it = payload.find("description"); it != payload.end() && it->is_string())
    {
        def.description = it->get<std::string>();
    }

    if (const auto it = payload.find("author"); it != payload.end() && it->is_string())
    {
        def.author = it->get<std::string>();
    }

    if (const auto it = payload.find("tags"); it != payload.end() && it->is_array())
    {
        def.tags.clear();

        for (const auto& tag : *it)
        {
            if (tag.is_string() && !tag.get<std::string>().empty())
            {
                def.tags.push_back(tag.get<std::string>());
            }
        }
    }

    if (const auto it = payload.find("exposedParams"); it != payload.end() && it->is_array())
    {
        def.exposedParams.clear();

        for (const auto& epJson : *it)
        {
            if (epJson.is_object())
            {
                def.exposedParams.push_back(DeserializeExposedParameter(epJson));
            }
        }
    }

    if (const auto it = payload.find("exposedResources"); it != payload.end() && it->is_array())
    {
        def.exposedResources.clear();

        for (const auto& erJson : *it)
        {
            if (erJson.is_object())
            {
                def.exposedResources.push_back(DeserializeExposedResource(erJson));
            }
        }
    }

    if (!IsSafeCompositeId(def.id))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.compositeIdContainsUnsupportedCharacters"));
        return;
    }

    if (!def.IsValid())
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.definitionIsInvalidMissingId"));
        return;
    }

    if (CompositeGraphCreatesCycle(def.id, def.innerGraph))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.aCompositeEffectCannotContain"));
        return;
    }

    def.modifiedAt = BuildUtcIsoTimestamp();

    if (def.createdAt.empty())
    {
        def.createdAt = def.modifiedAt;
    }

    const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites" / "user";

    if (!mCompositeLibrary.SaveDefinition(def, userDir))
    {
        ReportErrorToUI(Tr("engine.compositeSaveFailed"), Tr("engine.couldNotWriteDefinitionFile"));
        return;
    }

    mCompositeLibrary.AddDefinition(def);
    TouchSharedSyncState({"compositeEffects"});

    RememberPresetBeforeCompositeEdit();

    // Update the active preset to represent the saved composite (single graph, clean baseline).
    Preset savedPreset = BuildPresetFromComposite(def);
    mActiveSceneId.clear();
    mActivePresetId = savedPreset.id;
    ApplyPreset(savedPreset);
    CaptureActivePresetBaseline();

    // Rebuild any other mixer slots currently playing this composite.
    RebuildSlotsUsingComposite(def.id);

    nlohmann::json response;
    response["type"] = "compositeDefinitionAdded";
    response["definition"] = SerializeCompositeEffectDefinition(def);
    SendMessageToUI(response.dump());
    SendEffectCatalogToUI();
    BroadcastState();
    AppendSessionLog("Saved active preset as composite: " + def.id + " (" + def.name + ")");
}

void PluginController::ApplyBlendDefinitions(Preset& preset)
{
    if (!mBlendLibrary.is_array())
    {
        return;
    }

    ApplyBlendDefinitionsToGraph(preset.graph, mBlendLibrary);

    // The scenes too: the UI draws the active scene's graph, and an edit copies it back over
    // the top-level one, so a starting knob value seeded only there would be lost.
    for (auto& scene : preset.scenes)
    {
        ApplyBlendDefinitionsToGraph(scene.graph, mBlendLibrary);
    }
}

void PluginController::RebuildSlotsUsingBlend(const std::string& blendId)
{
    const auto slots = SnapshotActivePresetConfigs();

    for (const auto& slot : slots)
    {
        if (mActivePreset && slot.id == mActivePresetId)
        {
            if (!GraphPlaysBlend(mActivePreset->graph, blendId))
            {
                continue;
            }

            // Rebuilt as a chain edit rebuilds it, so first bank the hosted plugins' live
            // state: the new slot starts them from what the preset holds.
            CaptureLiveHostedPluginStateIntoActivePreset();
            ApplyActivePresetInItsSlot();
            mPendingStateBroadcast = true;
            continue;
        }

        const auto cached = mMixerPresetJsonCache.find(slot.id);

        if (cached == mMixerPresetJsonCache.end())
        {
            continue;
        }

        auto slotPreset = PresetStorage::DeserializeFromJson(cached->second);

        if (!slotPreset || !GraphPlaysBlend(slotPreset->graph, blendId))
        {
            continue;
        }

        CaptureMixerSlotHostedPluginState(*slotPreset, slot.id);
        ReplaceActiveMixerPresetInPlace(*slotPreset, slot.id, slot.name);
    }
}

void PluginController::RebuildSlotsForChangedBlends(const nlohmann::json& previousLibrary)
{
    std::unordered_set<std::string> ids;

    for (const auto* library : std::initializer_list<const nlohmann::json*>{&previousLibrary, &mBlendLibrary})
    {
        if (library->is_array())
        {
            for (const auto& blend : *library)
            {
                if (blend.is_object())
                {
                    ids.insert(blend.value("id", ""));
                }
            }
        }
    }

    for (const auto& id : ids)
    {
        const auto* before = FindBlendDefinition(previousLibrary, id);
        const auto* after = FindBlendDefinition(mBlendLibrary, id);

        if (!before || !after || *before != *after)
        {
            RebuildSlotsUsingBlend(id);
        }
    }
}

std::optional<std::string> PluginController::FindFirstBlendUsage(const std::string& blendId) const
{
    const auto presetLabel = [](const Preset& preset) {
        return !preset.name.empty() ? preset.name : (!preset.id.empty() ? preset.id : std::string{"Unnamed preset"});
    };
    const auto compositeLabel = [](const CompositeEffectDefinition& def) {
        return !def.name.empty() ? def.name : (!def.id.empty() ? def.id : std::string{"Unnamed composite"});
    };

    if (mActivePreset && PresetUsesBlend(*mActivePreset, blendId))
    {
        return Tr("engine.usedByPreset", {{"activePreset", presetLabel(*mActivePreset)}});
    }

    for (const auto& [slotId, json] : mMixerPresetJsonCache)
    {
        if (const auto preset = PresetStorage::DeserializeFromJson(json); preset && PresetUsesBlend(*preset, blendId))
        {
            return Tr("engine.usedByPreset", {{"activePreset", presetLabel(*preset)}});
        }
    }

    for (const auto& preset : LoadAllUserPresets())
    {
        if (PresetUsesBlend(preset, blendId))
        {
            return Tr("engine.usedByPreset", {{"activePreset", presetLabel(preset)}});
        }
    }

    for (const auto& [presetId, preset] : mFactoryArchivePresets)
    {
        if (PresetUsesBlend(preset, blendId))
        {
            return Tr("engine.usedByPreset", {{"activePreset", presetLabel(preset)}});
        }
    }

    for (const auto& def : mCompositeLibrary.GetAllDefinitions())
    {
        if (GraphPlaysBlend(def.innerGraph, blendId))
        {
            return Tr("engine.usedByComposite", {{"def", compositeLabel(def)}});
        }
    }

    const auto& globalChain = mPresetMixer.GetGlobalChainConfig();

    if (GraphPlaysBlend(globalChain.preChainGraph, blendId))
    {
        return Tr("engine.usedByGlobalPreChain");
    }

    if (GraphPlaysBlend(globalChain.postChainGraph, blendId))
    {
        return Tr("engine.usedByGlobalPostChain");
    }

    return std::nullopt;
}

void PluginController::LoadBlendLibrary()
{
    mBlendLibrary = nlohmann::json::array();

    for (const auto& item : Store().List(storage::ItemType::kBlend))
    {
        if (auto parsed = item.Parse(); parsed && parsed->is_object())
        {
            mBlendLibrary.push_back(std::move(*parsed));
        }
    }

    MergeTransientBlends();
}

void PluginController::MergeTransientBlends()
{
    // Drop the previous registrations first, so an archive switched off or a session ended
    // takes its blends with it instead of leaving them to be saved as the user's.
    nlohmann::json kept = nlohmann::json::array();

    if (mBlendLibrary.is_array())
    {
        for (auto& blend : mBlendLibrary)
        {
            if (blend.is_object() && !blend.value(kFactoryBlendFlag, false) &&
                !mPresetArchiveSessionBlendIds.contains(blend.value("id", "")))
            {
                kept.push_back(std::move(blend));
            }
        }
    }

    mBlendLibrary = std::move(kept);
    mFactoryArchiveBlendIds.clear();
    mPresetArchiveSessionBlendIds.clear();

    for (const auto& blend : mFactoryArchiveBlends)
    {
        const std::string id = blend.value("id", "");

        // A saved edit of a factory blend is the user's own copy, and wins over the archive's.
        if (id.empty() || FindBlendDefinition(mBlendLibrary, id))
        {
            continue;
        }

        mBlendLibrary.push_back(blend);
        mFactoryArchiveBlendIds.insert(id);
    }

    for (const auto& blend : mPresetArchiveSessionBlends)
    {
        const std::string id = blend.value("id", "");

        if (id.empty())
        {
            continue;
        }

        auto existing = std::find_if(mBlendLibrary.begin(), mBlendLibrary.end(),
                                     [&](const nlohmann::json& entry) { return entry.value("id", "") == id; });

        if (existing != mBlendLibrary.end())
        {
            *existing = blend;
        }
        else
        {
            mBlendLibrary.push_back(blend);
        }

        mPresetArchiveSessionBlendIds.insert(id);
    }
}

void PluginController::LoadCustomEffectLibrary()
{
    mCustomEffectLibrary.LoadFromStore(Store());
}

void PluginController::SaveBlendLibrary() const
{
    // Factory-archive blends re-register themselves from the archive on every launch, and
    // a preset-archive session's blends point at models that go when the session does, so
    // neither is persisted here.
    std::vector<storage::StoreItem> items;

    if (mBlendLibrary.is_array())
    {
        for (const auto& blend : mBlendLibrary)
        {
            const std::string id = blend.value("id", "");

            if (id.empty() || mFactoryArchiveBlendIds.contains(id) || mPresetArchiveSessionBlendIds.contains(id))
            {
                continue;
            }

            storage::StoreItem item;
            item.type = storage::ItemType::kBlend;
            item.id = id;
            item.json = blend.dump();
            items.push_back(std::move(item));
        }
    }

    if (Store().ReplaceAll(storage::ItemType::kBlend, items))
    {
        TouchSharedSyncState({"blends"});
    }
    else
    {
        AppendSessionLog("Failed to save the blend library");
    }
}

void PluginController::SaveCustomEffectLibrary() const
{
    mCustomEffectLibrary.SaveToStore(Store());
    TouchSharedSyncState({"customEffects"});
}

void PluginController::LoadCompositeLibrary()
{
    try
    {
        const auto bundledRoot = mHost.GetBundledAssetsPath();
        const auto factoryDir = bundledRoot / "ui" / "assets" / "composites";

        if (std::filesystem::exists(factoryDir))
        {
            mCompositeLibrary.LoadFromDirectory(factoryDir);
            AppendSessionLog("Loaded factory composite definitions from " + util::PathToUtf8(factoryDir) + ": " +
                             std::to_string(mCompositeLibrary.GetAllDefinitions().size()));
        }
        else
        {
            // Backward-compatible fallback for older layouts.
            const auto legacyFactoryDir = mResourceRoot / "composites";

            if (std::filesystem::exists(legacyFactoryDir))
            {
                mCompositeLibrary.LoadFromDirectory(legacyFactoryDir);
                AppendSessionLog("Loaded legacy factory composite definitions from " +
                                 util::PathToUtf8(legacyFactoryDir) + ": " +
                                 std::to_string(mCompositeLibrary.GetAllDefinitions().size()));
            }
        }

        const auto userDir = mFileSystem.ResolveSettingsDirectory() / "composites";

        if (std::filesystem::exists(userDir))
        {
            mCompositeLibrary.LoadFromDirectory(userDir);
            AppendSessionLog("Composite library total definitions: " +
                             std::to_string(mCompositeLibrary.GetAllDefinitions().size()));
        }
    }
    catch (const std::exception& e)
    {
        AppendSessionLog(std::string{"Failed to load composite library: "} + e.what());
    }
}
} // namespace guitarfx
