#include "MessageDispatcher.h"
#include "PluginController.h"

namespace guitarfx
{
bool MessageDispatcher::DispatchLibraryAndComposite(PluginController& c, const nlohmann::json& msg,
                                                    const std::string& type)
{
    if (type == "importRemoteResource")
    {
        c.HandleImportRemoteResourceRequest(msg);
        return true;
    }

    if (type == "saveLocalLibraryResource")
    {
        c.HandleSaveLocalLibraryResourceRequest(msg);
        return true;
    }

    if (type == "deleteLibraryResource")
    {
        c.HandleDeleteLibraryResourceRequest(msg);
        return true;
    }

    if (type == "queryResourceUsage")
    {
        c.HandleQueryResourceUsageRequest(msg);
        return true;
    }

    if (type == "updateLibraryResource")
    {
        c.HandleUpdateLibraryResourceRequest(msg);
        return true;
    }

    if (type == "batchUpdateLibraryResources")
    {
        c.HandleBatchUpdateLibraryResourcesRequest(msg);
        return true;
    }

    if (type == "queryLocalIndex")
    {
        c.HandleQueryLocalIndexRequest(msg);
        return true;
    }

    if (type == "updateLocalIndexEntry")
    {
        c.HandleUpdateLocalIndexEntryRequest(msg);
        return true;
    }

    if (type == "batchUpdateLocalIndexEntries")
    {
        c.HandleBatchUpdateLocalIndexEntriesRequest(msg);
        return true;
    }

    if (type == "removeMissingLocalIndexEntries")
    {
        c.HandleRemoveMissingLocalIndexEntriesRequest();
        return true;
    }

    if (type == "revealFileInFolder")
    {
        c.HandleRevealFileInFolderRequest(msg);
        return true;
    }

    if (type == "openDataFolder")
    {
        c.HandleOpenDataFolderRequest();
        return true;
    }

    if (type == "browseLibraryResourcePath")
    {
        c.HandleBrowseLibraryResourcePathRequest(msg);
        return true;
    }

    if (type == "deleteImportedToneSharingPack")
    {
        c.HandleDeleteImportedToneSharingPackRequest(msg);
        return true;
    }

    if (type == "previewRemoteResource")
    {
        c.HandlePreviewRemoteResourceRequest(msg);
        return true;
    }

    if (type == "cancelPreviewResource")
    {
        c.HandleCancelPreviewResourceRequest(msg);
        return true;
    }

    if (type == "reloadPresetResources")
    {
        c.HandleReloadPresetResourcesRequest(msg);
        return true;
    }

    if (type == "saveBlendDefinition")
    {
        c.HandleSaveBlendDefinitionRequest(msg);
        return true;
    }

    if (type == "deleteBlendDefinition")
    {
        c.HandleDeleteBlendDefinitionRequest(msg);
        return true;
    }

    if (type == "saveCustomEffectEntry")
    {
        c.HandleSaveCustomEffectEntryRequest(msg);
        return true;
    }

    if (type == "saveCurrentCustomEffect")
    {
        c.HandleSaveCurrentCustomEffectRequest(msg);
        return true;
    }

    if (type == "importGeneratedCustomEffect")
    {
        c.HandleImportGeneratedCustomEffectRequest(msg);
        return true;
    }

    if (type == "exportGeneratedCustomEffectBundle")
    {
        c.HandleExportGeneratedCustomEffectBundleRequest(msg);
        return true;
    }

    if (type == "deleteCustomEffectEntry")
    {
        c.HandleDeleteCustomEffectEntryRequest(msg);
        return true;
    }

    if (type == "requestCustomEffectLibrary")
    {
        c.SendCustomEffectLibraryToUI();
        return true;
    }

    if (type == "saveBlendArchive")
    {
        c.HandleSaveBlendArchiveRequest(msg);
        return true;
    }

    if (type == "savePresetArchive")
    {
        c.HandleSavePresetArchiveRequest(msg);
        return true;
    }

    if (type == "exportPresetArchive")
    {
        c.HandleExportPresetArchiveRequest(msg);
        return true;
    }

    if (type == "buildToneSharingPresetArchives")
    {
        c.HandleBuildToneSharingPresetArchivesRequest(msg);
        return true;
    }

    if (type == "browsePackImage")
    {
        c.HandleBrowsePackImageRequest(msg);
        return true;
    }

    if (type == "browseTone3000AudioFile")
    {
        c.HandleBrowseTone3000AudioFileRequest(msg);
        return true;
    }

    if (type == "exportLibraryArchive")
    {
        c.HandleExportLibraryArchiveRequest(msg);
        return true;
    }

    if (type == "saveLibraryArchive")
    {
        c.HandleSaveLibraryArchiveRequest(msg);
        return true;
    }

    if (type == "saveEffectLayout")
    {
        c.HandleSaveEffectLayoutRequest(msg);
        return true;
    }

    if (type == "deleteLayout")
    {
        c.HandleDeleteLayoutRequest(msg);
        return true;
    }

    if (type == "exportEffectLayout")
    {
        c.HandleExportEffectLayoutRequest(msg);
        return true;
    }

    if (type == "importEffectLayout")
    {
        c.HandleImportEffectLayoutRequest(msg);
        return true;
    }

    if (type == "browseLayoutImage")
    {
        c.HandleBrowseLayoutImageRequest(msg);
        return true;
    }

    if (type == "saveLayoutImage")
    {
        c.HandleSaveLayoutImageRequest(msg);
        return true;
    }

    if (type == "saveLayoutImageRendition")
    {
        c.HandleSaveLayoutImageRenditionRequest(msg);
        return true;
    }

    if (type == "setLayoutImageCategory")
    {
        c.HandleSetLayoutImageCategoryRequest(msg);
        return true;
    }

    if (type == "setLayoutImageCredit")
    {
        c.HandleSetLayoutImageCreditRequest(msg);
        return true;
    }

    if (type == "requestLayoutImages")
    {
        c.HandleRequestLayoutImagesRequest();
        return true;
    }

    if (type == "cleanupResourceLibrary")
    {
        c.HandleCleanupResourceLibraryRequest(msg);
        return true;
    }

    if (type == "saveCompositeDefinition")
    {
        c.HandleSaveCompositeDefinitionRequest(msg);
        return true;
    }

    if (type == "deleteCompositeDefinition")
    {
        c.HandleDeleteCompositeDefinitionRequest(msg);
        return true;
    }

    if (type == "requestCompositeLibrary")
    {
        c.SendCompositeLibraryToUI();
        return true;
    }

    if (type == "openCompositeForEdit")
    {
        c.HandleOpenCompositeForEditRequest(msg);
        return true;
    }

    if (type == "newComposite")
    {
        c.HandleNewCompositeRequest(msg);
        return true;
    }

    if (type == "cloneComposite")
    {
        c.HandleCloneCompositeRequest(msg);
        return true;
    }

    if (type == "saveActiveAsComposite")
    {
        c.HandleSaveActiveAsCompositeRequest(msg);
        return true;
    }

    if (type == "updateActiveCompositeSpec")
    {
        c.HandleUpdateActiveCompositeSpecRequest(msg);
        return true;
    }

    if (type == "cancelCompositeEdit")
    {
        c.HandleCancelCompositeEditRequest();
        return true;
    }

    if (type == "audioDevice")
    {
        c.HandleAudioDeviceRequest(msg);
        return true;
    }

    if (type == "saveRiffTake")
    {
        c.HandleSaveRiffTakeRequest(msg);
        return true;
    }

    if (type == "discardRiffTake")
    {
        c.DiscardAutoRecordTake(msg.value("takeId", std::string{}));
        return true;
    }

    if (type == "updateRiff")
    {
        c.HandleUpdateRiffRequest(msg);
        return true;
    }

    if (type == "exportRiffTake")
    {
        c.HandleExportRiffTakeRequest(msg);
        return true;
    }

    if (type == "loadRiffTakeForEdit")
    {
        c.HandleLoadRiffTakeForEditRequest(msg);
        return true;
    }

    if (type == "deleteRiff")
    {
        c.HandleDeleteRiffRequest(msg);
        return true;
    }

    if (type == "setRiffFavorite")
    {
        c.HandleSetRiffFavoriteRequest(msg);
        return true;
    }

    if (type == "markRiffUsed")
    {
        c.HandleMarkRiffUsedRequest(msg);
        return true;
    }

    // ── Composite presets (Multi-Rig) ──────────────────────────────────────
    if (type == "saveCompositePreset")
    {
        c.HandleSaveCompositePresetRequest(msg);
        return true;
    }

    if (type == "loadCompositePreset")
    {
        c.HandleLoadCompositePresetRequest(msg);
        return true;
    }

    if (type == "getCompositePresetList")
    {
        c.HandleGetCompositePresetListRequest();
        return true;
    }

    if (type == "removeCompositePreset")
    {
        c.HandleRemoveCompositePresetRequest(msg);
        return true;
    }

    return false;
}
} // namespace guitarfx
