import { showNotification } from "../notifications.js";
import { uiState } from "../state.js";
import { cachePreset, putLibraryPresetFirst, setActivePresetId } from "../presetLibraryStore.js";
import { arrayBufferToBase64, sha256HexFromBase64 } from "../utils.js";
import { buildArchiveFileNameWithHash, generateResourceId, requestResourceData, sanitizeFilename } from "../archiveUtils.js";
import type { BlendDefinition, Preset, ResourceRef, SignalGraph, ToneSharingOriginMetadata } from "../types.js";
import { migratePresetNodeTypes } from "../presetV2.js";
import { postMessage } from "../bridge.js";
import { showAlert, showConfirm } from "../dialogs.js";
import { registerInstalledToneSharingPack } from "../toneSharingPanel.js";
import type { InstalledPackMetadata } from "../toneSharingPanel.js";
import { isTone3000ProxyModeEnabled } from "../tone3000.js";
import { getLibraryResource, getLibraryResourceByHash } from "../resourceLibrary.js";
import type { ArchiveImportContext, ArchiveImportOptions, GeneratorPackManifest, GeneratorPresetV2, GeneratorResourceIndex, ImportPackContext, ImportPackSource, ImportPackSummary, ImportPackWithConfirmationOptions, PresetArchive, PresetArchiveFolder, PresetArchiveResource, PresetCollectionArchive, Tone3000ResourceRef } from "./archiveTypes.js";
import { buildArchiveRemoteRef, importArchiveRemoteResources, readArchiveRemoteRefs, shouldReferenceRemotely } from "./remoteArchiveResources.js";
import type { RemoteResourceRef } from "../remoteResources.js";
import { applyImportedPresetFolders, assignImportedPresetsToTopLevelFolder, getPresetFolderExportName, getPresetsForFolderId } from "./folderArchive.js";
import { PRESET_FOLDER_ALL_ID } from "./sorting.js";
import { isShareableResourceType, sanitizeImportedPreset, sanitizePresetForArchive, getPresetArchiveSessionState } from "./sanitize.js";
import { requestPresetLibraryRefresh } from "./refresh.js";
import { cachePresetInMemory } from "./cache.js";
import type { SavePresetMessage } from "./savePresetMessage.js";
import { tr } from "../i18n.js";
export function buildPresetImportSignature(preset: Preset): string {
  const json = JSON.stringify(preset ?? null);
  let hash = 5381;
  for (let i = 0; i < json.length; i += 1) {
    hash = (((hash << 5) + hash) ^ json.charCodeAt(i)) >>> 0;
  }
  return hash.toString(16).padStart(8, "0");
}

export function buildPresetImportSignatureMap(presets: Preset[]): Record<string, string> {
  const entries = presets
    .filter((preset) => typeof preset.id === "string" && preset.id.trim().length > 0)
    .map((preset) => [preset.id, buildPresetImportSignature(preset)] as const);
  return Object.fromEntries(entries);
}

export function buildImportSummaryMessage(summary: ImportPackSummary): string {
  const proxyModeEnabled = isTone3000ProxyModeEnabled();
  const lines = [
    tr("presets.importPack", { title: summary.title }),
    tr("presets.format", { summary: summary.format === "generatedPack" ? tr("common.generatedPack") : tr("presets.presetArchive") }),
    tr("presets.presets", { presetCount: summary.presetCount }),
    tr("presets.resources", { resourceCount: summary.resourceCount }),
    tr("presets.blends", { blendCount: summary.blendCount }),
  ];
  if (summary.tone3000ResourceCount > 0) {
    if (proxyModeEnabled) {
      lines.push(tr("presets.tone3000Resources", { count: summary.tone3000ResourceCount }));
    } else {
      lines.push(tr("presets.tone3000ResourcesRequiresYourTone3000", { count: summary.tone3000ResourceCount }));
    }
  }
  if (summary.packId) {
    lines.push(tr("presets.packId", { packId: summary.packId }));
  }
  lines.push(tr("presets.thisWillImportResourcesAnd"));
  return lines.join("\n");
}

export async function inspectImportPack(file: File, context: ImportPackContext): Promise<ImportPackSummary> {
  const zipLib = window.JSZip;
  if (!zipLib) {
    throw new Error(tr("presets.archiveLibraryNotAvailable"));
  }

  const buffer = await file.arrayBuffer();
  const zip = await zipLib.loadAsync(buffer);
  const manifestEntry = zip.file("pack-manifest.json");
  if (manifestEntry) {
    const indexEntry = zip.file("resources/indexes/resources-index.json");

    let manifest: GeneratorPackManifest = {};
    try {
      manifest = JSON.parse(await manifestEntry.async("text")) as GeneratorPackManifest;
    } catch {
      manifest = {};
    }

    let generatedResourceCount = 0;
    if (indexEntry) {
      try {
        const parsed = JSON.parse(await indexEntry.async("text")) as GeneratorResourceIndex;
        generatedResourceCount = Array.isArray(parsed.items) ? parsed.items.length : 0;
      } catch {
        generatedResourceCount = 0;
      }
    }

    const presetCount = Object.keys(zip.files).filter(
      (name) => name.startsWith("presets/") && name.endsWith(".json") && !zip.files[name].dir,
    ).length;

    return {
      format: "generatedPack",
      title: context.titleHint ?? manifest.packId ?? file.name.replace(/\.zip$/i, ""),
      presetCount,
      resourceCount: generatedResourceCount,
      blendCount: 0,
      tone3000ResourceCount: 0,
      packId: context.packId ?? manifest.packId,
    };
  }

  const presetEntry = zip.file("preset.json");
  const presetsEntry = zip.file("presets.json");
  if (!presetEntry && !presetsEntry) {
    throw new Error(tr("presets.archiveIsMissingPresetJson"));
  }

  let presetCount = 0;
  let resourceCount = 0;
  let blendCount = 0;
  let tone3000ResourceCount = 0;

  if (presetEntry) {
    const archive = JSON.parse(await presetEntry.async("text")) as PresetArchive;
    presetCount = archive.preset ? 1 : 0;
    resourceCount = Array.isArray(archive.resources) ? archive.resources.length : 0;
    blendCount = Array.isArray(archive.blends) ? archive.blends.length : 0;
    tone3000ResourceCount = readArchiveRemoteRefs(archive).length;
  } else if (presetsEntry) {
    const archive = JSON.parse(await presetsEntry.async("text")) as PresetCollectionArchive;
    presetCount = Array.isArray(archive.presets) ? archive.presets.length : 0;
    resourceCount = Array.isArray(archive.resources) ? archive.resources.length : 0;
    blendCount = Array.isArray(archive.blends) ? archive.blends.length : 0;
    tone3000ResourceCount = readArchiveRemoteRefs(archive).length;
  }

  return {
    format: "presetArchive",
    title: context.titleHint ?? file.name.replace(/\.zip$/i, ""),
    presetCount,
    resourceCount,
    blendCount,
    tone3000ResourceCount,
    packId: context.packId,
  };
}

export function toInstalledPackSource(source: ImportPackSource, format: ImportPackSummary["format"]): InstalledPackMetadata["source"] {
  if (source === "toneSharingApi") {
    return "toneSharingApi";
  }
  if (format === "generatedPack" || source === "generatedPack") {
    return "generatedPack";
  }
  return "zipImport";
}

export async function importPackWithConfirmation(file: File, context: ImportPackContext = { source: "zipImport" }): Promise<void> {
  await importPackWithConfirmationOptions(file, context, {});
}

export async function importPackWithConfirmationOptions(
  file: File,
  context: ImportPackContext,
  options: ImportPackWithConfirmationOptions,
): Promise<void> {
  try {
    const summary = await inspectImportPack(file, context);
    if (!options.skipConfirmation) {
      const confirmed = await showConfirm(buildImportSummaryMessage(summary), tr("common.importPack"));
      if (!confirmed) {
        return;
      }
    }

    const installedSource = toInstalledPackSource(context.source, summary.format);
    if (summary.format === "generatedPack") {
      await importGeneratedPack(file, {
        source: installedSource,
        packId: context.packId,
        titleHint: summary.title,
      });
      return;
    }

    await importPresetArchive(file, {
      source: installedSource,
      packId: context.packId,
      titleHint: summary.title,
    }, {
      topLevelFolderName: summary.title,
    });
  } catch (error) {
    showNotification(tr("common.importFailed"), error instanceof Error ? error.message : String(error));
  }
}

export function findDroppedPresetPackCandidate(files: File[]): File | null {
  return files.find((file) => {
    const lowerName = file.name.trim().toLowerCase();
    return lowerName.endsWith(".soundshed.preset")
      || lowerName.endsWith(".soundshed.presets")
      || lowerName.endsWith(".zip")
      || file.type === "application/zip";
  }) ?? null;
}

export async function isPresetArchiveDropCandidate(file: File): Promise<boolean> {
  const lowerName = file.name.trim().toLowerCase();
  if (lowerName.endsWith(".soundshed.preset") || lowerName.endsWith(".soundshed.presets")) {
    return true;
  }
  if (!lowerName.endsWith(".zip")) {
    return false;
  }

  const zipLib = window.JSZip;
  if (!zipLib) {
    return false;
  }

  try {
    const zip = await zipLib.loadAsync(await file.arrayBuffer());
    if (zip.file("pack-manifest.json")) {
      return false;
    }
    return Boolean(zip.file("preset.json") || zip.file("presets.json"));
  } catch {
    return false;
  }
}

export async function startPresetArchiveSessionFromFile(file: File): Promise<boolean> {
  if (!(await isPresetArchiveDropCandidate(file))) {
    return false;
  }

  showNotification(tr("presets.loadingPresetArchiveSession"), file.name);
  const data = arrayBufferToBase64(await file.arrayBuffer());
  postMessage({
    type: "startPresetArchiveSession",
    fileName: file.name,
    data,
  });
  return true;
}

export async function handleDroppedPresetPack(files: File[]): Promise<boolean> {
  const file = findDroppedPresetPackCandidate(files);
  if (!file) {
    return false;
  }

  let summary: ImportPackSummary;
  try {
    summary = await inspectImportPack(file, { source: "zipImport" });
  } catch {
    return false;
  }

  const canUseArchiveSession = summary.format === "presetArchive" && await isPresetArchiveDropCandidate(file);
  if (!canUseArchiveSession) {
    const confirmed = await showConfirm(
      tr("presets.importPackIntoYourLocal", { title: summary.title }),
      tr("presets.presetPackDrop"),
    );
    if (confirmed) {
      await importPackWithConfirmationOptions(file, { source: "zipImport" }, { skipConfirmation: true });
    }
    return true;
  }

  const shouldImport = await showConfirm(
    tr("presets.importPackIntoYourLocalLibrary", { title: summary.title }),
    tr("presets.presetPackDrop"),
  );
  if (shouldImport) {
    await importPackWithConfirmationOptions(file, { source: "zipImport" }, { skipConfirmation: true });
    return true;
  }

  const useTemporarySession = await showConfirm(
    tr("presets.switchToTemporarySessionMode", { title: summary.title }),
    tr("presets.useTemporarySession"),
  );
  if (useTemporarySession) {
    await startPresetArchiveSessionFromFile(file);
  }
  return true;
}

export function getPresetGraphs(preset: Preset | null | undefined): SignalGraph[] {
  const graphs: SignalGraph[] = [];
  if (preset?.graph) {
    graphs.push(preset.graph);
  }
  if (Array.isArray(preset?.scenes)) {
    preset.scenes.forEach((scene) => {
      if (scene?.graph) {
        graphs.push(scene.graph);
      }
    });
  }
  return graphs;
}

export function remapPresetArchiveGraphReferences(
  preset: Preset,
  resourceIdMap: Map<string, string>,
  blendIdMap: Map<string, string>,
): void {
  getPresetGraphs(preset).forEach((graph) => {
    graph.nodes?.forEach((node) => {
      if (Array.isArray(node.resources)) {
        node.resources.forEach((res) => {
          const resourceId = res.resourceId ?? res.id;
          if (resourceId) {
            const mapped = resourceIdMap.get(resourceId) ?? resourceId;
            res.resourceId = mapped;
            res.id = mapped;
          }
        });
      }

      if (node.config?.blendId) {
        node.config.blendId = blendIdMap.get(node.config.blendId) ?? node.config.blendId;
      }
    });
  });
}

export function remapPresetResourceReferences(preset: Preset, idMap: Map<string, string>): void {
  getPresetGraphs(preset).forEach((graph) => {
    graph.nodes?.forEach((node) => {
      if (Array.isArray(node.resources)) {
        node.resources.forEach((res) => {
          const resourceId = res.resourceId ?? res.id;
          if (resourceId) {
            const mapped = idMap.get(resourceId) ?? idMap.get(resourceId.split("__").pop() ?? "");
            if (mapped) {
              res.resourceId = mapped;
              res.id = mapped;
            }
          }
        });
      }
    });
  });

  if (preset.audioFxModelId) {
    const mapped = idMap.get(preset.audioFxModelId) ?? idMap.get(preset.audioFxModelId.split("__").pop() ?? "");
    if (mapped) {
      preset.audioFxModelId = mapped;
    }
  }
  if (preset.irId) {
    const mapped = idMap.get(preset.irId) ?? idMap.get(preset.irId.split("__").pop() ?? "");
    if (mapped) {
      preset.irId = mapped;
    }
  }

  if (Array.isArray(preset.attachments)) {
    preset.attachments = preset.attachments.map((attachment) => {
      if (attachment.id) {
        const mapped = idMap.get(attachment.id) ?? idMap.get(attachment.id.split("__").pop() ?? "");
        if (mapped) {
          return { ...attachment, id: mapped };
        }
      }
      return attachment;
    });
  }
}

export function remapBlendResourceReferences(blends: BlendDefinition[], idMap: Map<string, string>): void {
  blends.forEach((blend) => {
    const remapModel = (id: string) => idMap.get(id) ?? idMap.get(id.split("__").pop() ?? "") ?? id;
    if (Array.isArray(blend.models)) {
      blend.models = blend.models.map(remapModel);
    }
    if (Array.isArray(blend.modelMappings)) {
      blend.modelMappings = blend.modelMappings.map((mapping) => ({
        ...mapping,
        id: remapModel(mapping.id),
      }));
    }
  });
}

export function collectPresetBlendIds(preset: Preset): string[] {
  const ids = new Set<string>();
  getPresetGraphs(preset).forEach((graph) => {
    graph.nodes?.forEach((node) => {
      const blendId = node.config?.blendId ?? "";
      if (blendId) {
        ids.add(blendId);
      }
    });
  });

  return Array.from(ids);
}

export function collectPresetResourceRefs(preset: Preset, blendDefs: BlendDefinition[]): ResourceRef[] {
  const refs: ResourceRef[] = [];
  const seen = new Set<string>();

  const addRef = (type: string | undefined, id: string | undefined, filePath?: string): void => {
    if (!type || !id) {
      return;
    }
    const key = `${type}:${id}`;
    if (seen.has(key)) {
      return;
    }
    seen.add(key);
    refs.push({ type, id, filePath });
  };

  getPresetGraphs(preset).forEach((graph) => {
    graph.nodes?.forEach((node) => {
      if (Array.isArray(node.resources)) {
        node.resources.forEach((res) => addRef(res.resourceType ?? res.type, res.resourceId ?? res.id, res.filePath));
      }
    });
  });

  if (preset.audioFxModelId) {
    addRef("nam", preset.audioFxModelId);
  }
  if (preset.irId) {
    addRef("ir", preset.irId);
  }

  preset.attachments?.forEach((attachment) => {
    if (!attachment.id) {
      return;
    }
    const type = attachment.type === "audiofx" ? "nam" : attachment.type === "ir" ? "ir" : attachment.type;
    addRef(type, attachment.id, attachment.filePath);
  });

  blendDefs.forEach((blend) => {
    (blend.models ?? []).forEach((modelId) => addRef("nam", modelId));
    (blend.modelMappings ?? []).forEach((mapping) => addRef("nam", mapping.id));
  });

  return refs;
}

/**
 * Asks the engine to write presets as a preset archive and save it through a save dialog
 * (`exportPresetArchive`, core/src/controller/PluginControllerArchiveExport.cpp). One preset
 * becomes a `.soundshed.preset`; several, or any number with `collection`, a `.soundshed.presets`
 * carrying their folders from `folderId` and, for factory archive authoring, the user's effect
 * presets. The engine reads the
 * presets, models, IRs and blends itself and answers `presetExportSaved` or `presetExportFailed`.
 */
export function requestPresetArchiveExport(presetIds: string[], name: string, options: { folderId?: string; collection?: boolean } = {}): void {
  const ids = presetIds.filter((id) => typeof id === "string" && id.length > 0);
  if (ids.length === 0) {
    showNotification(tr("common.exportFailed"), tr("presets.noPresetsToExport"));
    return;
  }
  const { folderId, collection } = options;
  postMessage({ type: "exportPresetArchive", presetIds: ids, name, ...(folderId ? { folderId } : {}), ...(collection ? { collection: true } : {}) });
}

/** A collection whatever its size, so a folder holding one preset still exports with its folder. */
export function exportPresetCollectionArchive(presets: Preset[], archiveName: string, sourceFolderId: string): void {
  requestPresetArchiveExport(presets.map((preset) => preset.id), archiveName, { folderId: sourceFolderId, collection: true });
}

export function exportActivePresetFolderArchive(): void {
  const activeFolderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
  exportPresetCollectionArchive(getPresetsForFolderId(activeFolderId), getPresetFolderExportName(activeFolderId), activeFolderId);
}

export function exportAllPresetsArchive(): void {
  exportPresetCollectionArchive(uiState.presets.slice(), "All-Presets", PRESET_FOLDER_ALL_ID);
}

export function exportPresetArchiveSession(): void {
  const session = getPresetArchiveSessionState();
  if (!session) {
    showNotification(tr("presets.noArchiveSession"), tr("presets.dropAPresetArchiveTo"));
    return;
  }
  // The engine takes an archive suffix (.soundshed.presets, .zip) off the name itself.
  exportPresetCollectionArchive(uiState.presets.slice(), session.archiveName || "Preset-Archive-Session", PRESET_FOLDER_ALL_ID);
}

export function exportSelectedPresetCollectionArchive(): void {
  const activeFolderId = uiState.activePresetFolderId ?? PRESET_FOLDER_ALL_ID;
  if (activeFolderId === PRESET_FOLDER_ALL_ID) {
    exportAllPresetsArchive();
    return;
  }
  exportActivePresetFolderArchive();
}

export async function buildPresetArchiveBlob(preset: Preset): Promise<Blob> {
  const zipLib = window.JSZip;
  if (!zipLib) {
    throw new Error(tr("presets.archiveLibraryNotAvailable"));
  }

  const zip = new zipLib();
  const resourcesFolder = zip.folder("resources");
  if (!resourcesFolder) {
    throw new Error(tr("presets.unableToCreateArchive"));
  }

  const blendIds = collectPresetBlendIds(preset);
  const blendDefs = (uiState.blendLibrary ?? []).filter((blend) => blendIds.includes(blend.id));
  const resourceRefs = collectPresetResourceRefs(preset, blendDefs);
  const exportResources: PresetArchiveResource[] = [];
  const idMap = new Map<string, string>();

  for (const ref of resourceRefs) {
    const resourceType = ref.resourceType ?? ref.type ?? "";
    const resourceId = ref.resourceId ?? ref.id ?? "";
    if (!resourceType || !resourceId) continue;
    const resource = getLibraryResource(resourceType, resourceId);
    if (!resource) continue;
    const data = await requestResourceData(resourceType, resourceId);
    if (!data) continue;
    const hash = await sha256HexFromBase64(data);
    const fileName = buildArchiveFileNameWithHash(resource, resourceType, hash);
    resourcesFolder.file(fileName, data, { base64: true });

    idMap.set(resourceId, hash);
    if (resourceId.includes("__")) {
      idMap.set(resourceId.split("__").pop()!, hash);
    }

    exportResources.push({
      id: hash,
      name: resource.name,
      category: resource.category,
      type: resourceType,
      fileName,
      hash,
      ...(resource.metadata && Object.keys(resource.metadata).length > 0 ? { metadata: { ...resource.metadata } } : {}),
    });
  }

  const sanitizedPreset = sanitizePresetForArchive(preset);
  const clonedBlends = JSON.parse(JSON.stringify(blendDefs)) as BlendDefinition[];

  remapPresetResourceReferences(sanitizedPreset, idMap);
  remapBlendResourceReferences(clonedBlends, idMap);

  const archive: PresetArchive = {
    formatVersion: 1,
    preset: sanitizedPreset,
    resources: exportResources,
    blends: clonedBlends,
  };

  zip.file("preset.json", JSON.stringify(archive, null, 2));
  return zip.generateAsync({ type: "blob" });
}

export async function buildToneSharingPresetArchiveBlobs(preset: Preset): Promise<{ publicBlob: Blob; privateBlob: Blob }> {
  const privateBlob = await buildPresetArchiveBlob(preset);
  const zipLib = window.JSZip;
  if (!zipLib) {
    throw new Error(tr("presets.archiveLibraryNotAvailable"));
  }

  const zip = new zipLib();
  const resourcesFolder = zip.folder("resources");
  if (!resourcesFolder) {
    throw new Error(tr("presets.unableToCreateArchive"));
  }

  const blendIds = collectPresetBlendIds(preset);
  const blendDefs = (uiState.blendLibrary ?? []).filter((blend) => blendIds.includes(blend.id));
  const resourceRefs = collectPresetResourceRefs(preset, blendDefs);
  const exportResources: PresetArchiveResource[] = [];
  const exportRemoteResources: RemoteResourceRef[] = [];
  const exportTone3000Resources: Tone3000ResourceRef[] = [];
  const idMap = new Map<string, string>();

  for (const ref of resourceRefs) {
    const resourceType = ref.resourceType ?? ref.type ?? "";
    const resourceId = ref.resourceId ?? ref.id ?? "";
    if (!resourceType || !resourceId) {
      continue;
    }

    const resource = getLibraryResource(resourceType, resourceId);
    if (!resource) {
      continue;
    }

    if (shouldReferenceRemotely(resource)) {
      const { ref: remoteRef, legacy } = buildArchiveRemoteRef(resource, resourceType);
      exportRemoteResources.push(remoteRef);
      if (legacy) {
        exportTone3000Resources.push(legacy);
      }
      continue;
    }

    const data = await requestResourceData(resourceType, resourceId);
    if (!data) {
      continue;
    }

    const hash = await sha256HexFromBase64(data);
    const fileName = buildArchiveFileNameWithHash(resource, resourceType, hash);
    resourcesFolder.file(fileName, data, { base64: true });

    idMap.set(resourceId, hash);
    if (resourceId.includes("__")) {
      idMap.set(resourceId.split("__").pop()!, hash);
    }

    exportResources.push({
      id: hash,
      name: resource.name,
      category: resource.category,
      type: resourceType,
      fileName,
      hash,
    });
  }

  const sanitizedPreset = sanitizePresetForArchive(preset);
  const clonedBlends = JSON.parse(JSON.stringify(blendDefs)) as BlendDefinition[];

  remapPresetResourceReferences(sanitizedPreset, idMap);
  remapBlendResourceReferences(clonedBlends, idMap);

  const archive: PresetArchive = {
    formatVersion: 1,
    preset: sanitizedPreset,
    resources: exportResources,
    blends: clonedBlends,
    ...(exportRemoteResources.length > 0 ? { remoteResources: exportRemoteResources } : {}),
    ...(exportTone3000Resources.length > 0 ? { tone3000Resources: exportTone3000Resources } : {}),
  };

  zip.file("preset.json", JSON.stringify(archive, null, 2));
  return {
    publicBlob: await zip.generateAsync({ type: "blob" }),
    privateBlob,
  };
}

export function exportCurrentPresetArchive(): void {
  const presetId = uiState.activePresetId ?? "";
  const preset = uiState.presetCache.get(presetId) ?? null;
  if (!preset) {
    showNotification(tr("common.exportFailed"), tr("presets.noPresetSelected"));
    return;
  }
  requestPresetArchiveExport([preset.id || presetId], preset.name || preset.id || "preset");
}

export function resolveImportedPresetName(
  preset: Pick<Preset, "name">,
  context: ArchiveImportContext,
): string {
  const apiTitle = context.titleHint?.trim();
  if (context.source === "toneSharingApi" && context.itemId && apiTitle) {
    return apiTitle;
  }
  return preset.name?.trim() || tr("common.importedPreset");
}

export function normalizeToneSharingOrigin(value: unknown): ToneSharingOriginMetadata | undefined {
  if (!value || typeof value !== "object") {
    return undefined;
  }
  const origin = value as Record<string, unknown>;
  const source = origin.source === "toneSharingApi" ? "toneSharingApi" : null;
  const itemId = typeof origin.itemId === "string" ? origin.itemId.trim() : "";
  if (!source || !itemId) {
    return undefined;
  }
  return {
    source,
    itemId,
    originalPresetId: typeof origin.originalPresetId === "string" ? origin.originalPresetId : undefined,
    importedAt: typeof origin.importedAt === "string" ? origin.importedAt : undefined,
    importedFromPackId: typeof origin.importedFromPackId === "string" ? origin.importedFromPackId : undefined,
    creatorId: typeof origin.creatorId === "string" ? origin.creatorId : undefined,
    creatorHandle: typeof origin.creatorHandle === "string" ? origin.creatorHandle : undefined,
    republishBlocked: origin.republishBlocked !== false,
  };
}

export function createToneSharingOrigin(
  itemId: string,
  sourcePresetId: string,
  options?: { packId?: string; creatorId?: string; creatorHandle?: string },
): ToneSharingOriginMetadata {
  return {
    source: "toneSharingApi",
    itemId,
    originalPresetId: sourcePresetId,
    importedAt: new Date().toISOString(),
    importedFromPackId: options?.packId,
    creatorId: options?.creatorId,
    creatorHandle: options?.creatorHandle,
    republishBlocked: true,
  };
}

export function getToneSharingOriginMetadata(preset: Preset | null | undefined): ToneSharingOriginMetadata | undefined {
  return normalizeToneSharingOrigin(preset?.toneSharingOrigin);
}

export function buildInstalledPackEntryId(file: File, context: ArchiveImportContext): string {
  if (context.source === "toneSharingApi" && context.itemId) {
    return `tone-sharing-api:item:${context.itemId}`;
  }
  if (context.source === "toneSharingApi" && context.packId) {
    return `tone-sharing-api:${context.packId}`;
  }
  if (context.source === "generatedPack" && context.packId) {
    return `generated:${context.packId}`;
  }
  const base = (context.titleHint || file.name).trim().toLowerCase();
  return `${context.source}:${base}:${file.size}`;
}

export function normalizeArchiveResourceKey(value: string): string {
  return value
    .toLowerCase()
    .replace(/^resources\//, "")
    .replace(/[%20]+/g, " ")
    .replace(/[\s_-]+/g, "-")
    .replace(/-+/g, "-")
    .trim();
}

export function resolveArchiveResourceEntry(
  resource: PresetArchiveResource,
  fileMap: Map<string, JSZipObject>,
  normalizedFileMap: Map<string, JSZipObject>,
): JSZipObject | undefined {
  const declaredName = (resource.fileName ?? "").trim();
  if (!declaredName) {
    return undefined;
  }

  const direct = fileMap.get(declaredName) ?? fileMap.get(declaredName.replace(/^resources\//, ""));
  if (direct) {
    return direct;
  }

  const normalized = normalizedFileMap.get(normalizeArchiveResourceKey(declaredName));
  if (normalized) {
    return normalized;
  }

  const hash = (resource.hash ?? "").trim().toLowerCase();
  if (!hash) {
    return undefined;
  }

  const extension = declaredName.includes(".") ? `.${declaredName.split(".").pop()?.toLowerCase() ?? ""}` : "";
  for (const [name, entry] of fileMap.entries()) {
    const lowerName = name.toLowerCase();
    if (!lowerName.includes(hash)) {
      continue;
    }
    if (extension && !lowerName.endsWith(extension)) {
      continue;
    }
    return entry;
  }

  return undefined;
}

export function buildImportResourceFileName(resource: PresetArchiveResource): string {
  const maxFileNameLength = 120;
  const declaredName = (resource.fileName ?? "").trim();
  const dotIndex = declaredName.lastIndexOf(".");
  const declaredExt = dotIndex > 0 && dotIndex < declaredName.length - 1
    ? declaredName.slice(dotIndex).toLowerCase()
    : "";
  const ext = declaredExt || (resource.type === "ir" ? ".wav" : resource.type === "nam" ? ".nam" : ".bin");
  const hashPrefix = sanitizeFilename((resource.hash ?? "").trim().toLowerCase(), "resource");
  const baseSeed = sanitizeFilename(resource.name || resource.id || "resource", "resource");
  const maxBaseLength = Math.max(16, maxFileNameLength - hashPrefix.length - ext.length - 1);
  const trimmedBase = baseSeed.slice(0, maxBaseLength).replace(/[-_.]+$/, "") || "resource";
  return `${hashPrefix}-${trimmedBase}${ext}`;
}

export async function importPresetArchive(
  file: File,
  context: ArchiveImportContext = { source: "zipImport" },
  options: ArchiveImportOptions = {},
): Promise<Preset[]> {
  const suppressNotifications = Boolean(options.suppressNotifications);
  const notifyImportError = (title: string, message: string): void => {
    if (!suppressNotifications) {
      showNotification(title, message);
    }
  };

  const zipLib = window.JSZip;
  if (!zipLib) {
    notifyImportError(tr("common.importFailed"), tr("presets.archiveLibraryNotAvailable"));
    return [];
  }

  const buffer = await file.arrayBuffer();
  const zip = await zipLib.loadAsync(buffer);
  const presetEntry = zip.file("preset.json");
  const presetsEntry = zip.file("presets.json");
  if (!presetEntry && !presetsEntry) {
    notifyImportError(tr("common.importFailed"), tr("presets.archiveIsMissingPresetJsonOr"));
    return [];
  }

  let resourcesToImport: PresetArchiveResource[] = [];
  let remoteResourcesToImport: RemoteResourceRef[] = [];
  let blends: BlendDefinition[] = [];
  let presetsToImport: Preset[] = [];
  let presetFoldersToImport: PresetArchiveFolder[] = [];

  if (presetEntry) {
    const presetText = await presetEntry.async("text");
    const archive = JSON.parse(presetText) as PresetArchive;
    if (!archive.preset) {
      notifyImportError(tr("common.importFailed"), tr("presets.archiveHasNoPresetData"));
      return [];
    }
    resourcesToImport = archive.resources ?? [];
    remoteResourcesToImport = readArchiveRemoteRefs(archive);
    blends = archive.blends ?? [];
    presetsToImport = [archive.preset];
  } else if (presetsEntry) {
    const presetsText = await presetsEntry.async("text");
    const archive = JSON.parse(presetsText) as PresetCollectionArchive;
    if (!Array.isArray(archive.presets) || archive.presets.length === 0) {
      notifyImportError(tr("common.importFailed"), tr("presets.archiveHasNoPresetsData"));
      return [];
    }
    resourcesToImport = archive.resources ?? [];
    remoteResourcesToImport = readArchiveRemoteRefs(archive);
    blends = archive.blends ?? [];
    presetsToImport = archive.presets;
    presetFoldersToImport = archive.presetFolders ?? [];
  }

  const zipFiles = Object.values(zip.files) as JSZipObject[];
  const fileMap = new Map<string, JSZipObject>();
  const normalizedFileMap = new Map<string, JSZipObject>();
  zipFiles.forEach((entry) => {
    if (!entry.dir) {
      const name = entry.name.replace(/^resources\//, "");
      fileMap.set(name, entry);
      normalizedFileMap.set(normalizeArchiveResourceKey(name), entry);
    }
  });

  const idMap = new Map<string, string>();
  const importedResources: Array<{ type: string; id: string }> = [];
  for (const resource of resourcesToImport.filter((entry) => isShareableResourceType(entry.type))) {
    const fileName = resource.fileName ?? "";
    const existing = getLibraryResourceByHash(resource.type, resource.hash);
    if (existing) {
      idMap.set(resource.id, existing.id);
      importedResources.push({ type: resource.type, id: existing.id });
      continue;
    }
    const entry = resolveArchiveResourceEntry(resource, fileMap, normalizedFileMap);
    if (!entry) {
      continue;
    }
    const data = arrayBufferToBase64(await entry.async("arraybuffer"));
    const importFileName = buildImportResourceFileName(resource);
    const newId = generateResourceId(fileName);
    idMap.set(resource.id, newId);
    importedResources.push({ type: resource.type, id: newId });

    postMessage({
      type: "importRemoteResource",
      provider: "presetArchive",
      resourceType: resource.type,
      resourceId: newId,
      name: resource.name ?? fileName,
      description: "",
      category: resource.category ?? "",
      subfolder: "preset-imports",
      fileName: importFileName,
      hash: resource.hash ?? "",
      metadata: {
        ...(resource.metadata ?? {}),
        archiveProvider: "presetArchive",
        sourceFile: fileName,
      },
      data,
    });
  }

  // Fetch the resources the archive names but does not carry from their providers. One that
  // cannot be had leaves its slot empty; the presets are imported all the same.
  let unavailableRemote: string[] = [];
  if (remoteResourcesToImport.length > 0) {
    unavailableRemote = await importArchiveRemoteResources(remoteResourcesToImport, idMap, importedResources);
  }

  const blendIdMap = new Map<string, string>();
  const presetIdMap = new Map<string, string>();
  blends.forEach((blend) => {
    const remapModel = (id: string) => idMap.get(id) ?? id;
    const models = (blend.models ?? []).map(remapModel);
    const modelMappings = (blend.modelMappings ?? []).map((mapping) => ({ ...mapping, id: remapModel(mapping.id) }));
    const newBlendId = generateResourceId(blend.id || blend.name || "blend");
    blendIdMap.set(blend.id, newBlendId);
    postMessage({ type: "saveBlendDefinition", blend: { ...blend, id: newBlendId, models, modelMappings } });
  });

  const importedPresets: Preset[] = [];
  for (const sourcePreset of presetsToImport) {
    const importedPreset = sanitizeImportedPreset(sanitizePresetForArchive(sourcePreset));
    migratePresetNodeTypes(importedPreset);
    const sourcePresetId = importedPreset.id || importedPreset.name || "preset";
    const archiveOrigin = getToneSharingOriginMetadata(importedPreset);
    importedPreset.id = generateResourceId(sourcePresetId);
    presetIdMap.set(sourcePresetId, importedPreset.id);
    importedPreset.name = resolveImportedPresetName(importedPreset, context) || tr("common.importedPreset");
    const contextOrigin = context.source === "toneSharingApi" && context.itemId
      ? createToneSharingOrigin(context.itemId, sourcePresetId, {
          packId: context.packId,
          creatorId: context.creatorId,
          creatorHandle: context.creatorHandle,
        })
      : undefined;
    const resolvedOrigin = archiveOrigin ?? contextOrigin;
    if (resolvedOrigin) {
      importedPreset.toneSharingOrigin = {
        ...resolvedOrigin,
        originalPresetId: resolvedOrigin.originalPresetId ?? sourcePresetId,
        importedAt: resolvedOrigin.importedAt ?? new Date().toISOString(),
        importedFromPackId: resolvedOrigin.importedFromPackId ?? context.packId,
        creatorId: resolvedOrigin.creatorId ?? context.creatorId,
        creatorHandle: resolvedOrigin.creatorHandle ?? context.creatorHandle,
        republishBlocked: resolvedOrigin.republishBlocked !== false,
      };
    }

    remapPresetArchiveGraphReferences(importedPreset, idMap, blendIdMap);

    if (importedPreset.audioFxModelId) {
      importedPreset.audioFxModelId = idMap.get(importedPreset.audioFxModelId) ?? importedPreset.audioFxModelId;
    }
    if (importedPreset.irId) {
      importedPreset.irId = idMap.get(importedPreset.irId) ?? importedPreset.irId;
    }

    if (Array.isArray(importedPreset.attachments)) {
      importedPreset.attachments = importedPreset.attachments.map((attachment) => ({
        ...attachment,
        id: attachment.id ? (idMap.get(attachment.id) ?? attachment.id) : attachment.id,
      }));
    }

    postMessage({
      type: "savePreset",
      saveMode: "import",
      presetId: importedPreset.id,
      name: importedPreset.name,
      category: importedPreset.category,
      description: importedPreset.description,
      includeGlobalSignalChain: false,
      preset: importedPreset,
    } satisfies SavePresetMessage);

    cachePresetInMemory(importedPreset);
    putLibraryPresetFirst(importedPreset);
    cachePreset(importedPreset);
    importedPresets.push(importedPreset);
  }

  if (importedPresets.length === 0) {
    notifyImportError(tr("common.importFailed"), tr("presets.noPresetsWereImported"));
    return [];
  }

  const latestPreset = importedPresets[importedPresets.length - 1];
  setActivePresetId(latestPreset.id);
  // The saves above only put the presets in the library; the engine goes on playing what it
  // was. The last one imported is what is shown, so it is loaded, by id, once it is stored.
  postMessage({ type: "loadPreset", presetId: latestPreset.id });
  const importedPresetIds = importedPresets.map((preset) => preset.id);
  const topLevelFolderName = options.topLevelFolderName?.trim();
  
  if (presetFoldersToImport.length > 0) {
    // Archive has folder structure: recreate it under a top-level folder
    const folderName = topLevelFolderName || file.name.replace(/\.soundshed\.presets$/i, "").replace(/\.zip$/i, "") || tr("common.importedPack");
    applyImportedPresetFolders(presetFoldersToImport, presetIdMap, importedPresetIds, folderName);
  } else if (topLevelFolderName) {
    // No folder structure in archive, but top-level folder name was provided
    assignImportedPresetsToTopLevelFolder(topLevelFolderName, importedPresetIds);
  }
  requestPresetLibraryRefresh(latestPreset);
  const uniqueResources = Array.from(new Map(importedResources.map((entry) => [`${entry.type}:${entry.id}`, entry])).values());
  registerInstalledToneSharingPack({
    id: buildInstalledPackEntryId(file, context),
    title: context.titleHint ?? file.name.replace(/\.zip$/i, ""),
    source: context.source,
    importedAt: new Date().toISOString(),
    packId: context.packId,
    archiveFileName: file.name,
    presetIds: importedPresetIds,
    presetSignatures: buildPresetImportSignatureMap(importedPresets),
    resources: uniqueResources,
  });
  const importedSummary = importedPresets.length === 1
    ? tr("common.imported", { name: latestPreset.name ?? "" })
    : tr("common.presetsImported", { count: importedPresets.length });
  if (unavailableRemote.length > 0 && !suppressNotifications) {
    // A toast is gone before a list of names can be read.
    const names = [...new Set(unavailableRemote)];
    void showAlert(
      tr("presets.butTheseModelsCouldNot", { importedSummary, names: names.join(", "), count: names.length }),
      tr("common.someModelsAreMissing"),
    );
  } else {
    showNotification(importedPresets.length === 1 ? tr("common.presetImported") : tr("common.presetsImported2"), importedPresets.length === 1
      ? (latestPreset.name ?? "")
      : tr("common.presetsImported", { count: importedPresets.length }));
  }
  requestPresetLibraryRefresh();

  return importedPresets;
}

export async function importGeneratedPack(file: File, context: ArchiveImportContext = { source: "generatedPack" }): Promise<void> {
  const zipLib = window.JSZip;
  if (!zipLib) {
    showNotification(tr("common.importFailed"), tr("presets.archiveLibraryNotAvailable"));
    return;
  }

  const buffer = await file.arrayBuffer();
  const zip = await zipLib.loadAsync(buffer);

  // Detect generator pack by presence of pack-manifest.json; fall back to preset archive.
  const manifestEntry = zip.file("pack-manifest.json");
  if (!manifestEntry) {
    await importPresetArchive(file, context);
    return;
  }

  let manifest: GeneratorPackManifest;
  try {
    manifest = JSON.parse(await manifestEntry.async("text")) as GeneratorPackManifest;
  } catch {
    showNotification(tr("common.importFailed"), tr("presets.invalidPackManifest"));
    return;
  }

  const indexEntry = zip.file("resources/indexes/resources-index.json");
  if (!indexEntry) {
    showNotification(tr("common.importFailed"), tr("presets.packIsMissingResourceIndex"));
    return;
  }

  let index: GeneratorResourceIndex;
  try {
    index = JSON.parse(await indexEntry.async("text")) as GeneratorResourceIndex;
  } catch {
    showNotification(tr("common.importFailed"), tr("presets.invalidResourceIndex"));
    return;
  }

  // Import resource blobs first so they are on disk before presets are saved.
  let resourcesSkipped = 0;
  const importedResources: Array<{ type: string; id: string }> = [];
  for (const item of index.items) {
    const blobEntry = zip.file(item.filePath);
    if (!blobEntry || !isShareableResourceType(item.resourceType)) {
      resourcesSkipped++;
      continue;
    }
    const data = arrayBufferToBase64(await blobEntry.async("arraybuffer"));
    postMessage({
      type: "importRemoteResource",
      provider: item.provider || "generated",
      resourceType: item.resourceType,
      resourceId: item.resourceId,
      name: item.displayName,
      description: "",
      category: "",
      subfolder: `generated/${item.resourceType}`,
      fileName: item.originalFileName,
      hash: item.contentHash,
      data,
    });
    importedResources.push({ type: item.resourceType, id: item.resourceId });
  }

  // Import each preset JSON from the presets/ directory.
  const presetEntryNames = Object.keys(zip.files).filter(
    (name) => name.startsWith("presets/") && name.endsWith(".json") && !zip.files[name].dir
  );

  const importedPresets: Preset[] = [];
  for (const entryName of presetEntryNames) {
    const entry = zip.file(entryName);
    if (!entry) continue;

    let genPreset: GeneratorPresetV2;
    try {
      genPreset = JSON.parse(await entry.async("text")) as GeneratorPresetV2;
    } catch {
      continue;
    }

    const importedId = generateResourceId(genPreset.id || genPreset.name || "preset");
    const importedName = genPreset.name ?? tr("presets.generatedPreset");

    const appPreset: Preset = {
      id: importedId,
      name: importedName,
      category: genPreset.category ?? "Generated",
      description: genPreset.description ?? "",
      tags: genPreset.tags,
      formatVersion: 2,
      globals: {
        inputTrim: genPreset.global?.inputTrim ?? 0,
        outputTrim: genPreset.global?.outputTrim ?? 0,
        masterVolume: 1,
      },
      graph: {
        nodes: genPreset.graph.nodes.map((node) => ({
          id: node.id,
          type: node.type,
          displayName: node.type,
          category: "",
          bypassed: false,
          params: (node.params ?? {}) as Record<string, number>,
          config: {},
          resources: node.resource
            ? [{ resourceType: node.resource.resourceType, resourceId: node.resource.resourceId }]
            : undefined,
        })),
        edges: genPreset.graph.edges.map((edge) => ({
          from: edge.from,
          to: edge.to,
          fromPort: 0,
          toPort: 0,
          gain: 1,
        })),
      },
    };
    sanitizeImportedPreset(appPreset);

    postMessage({
      type: "savePreset",
      saveMode: "import",
      presetId: importedId,
      name: importedName,
      category: appPreset.category,
      description: appPreset.description,
      includeGlobalSignalChain: false,
      preset: appPreset,
    } satisfies SavePresetMessage);

    cachePresetInMemory(appPreset);
    putLibraryPresetFirst(appPreset);
    cachePreset(appPreset, importedId);
    importedPresets.push(appPreset);
  }

  if (!importedPresets.length) {
    showNotification(tr("common.importFailed"), tr("presets.noPresetsFoundInPack"));
    return;
  }

  const latestPreset = importedPresets[0];
  setActivePresetId(latestPreset.id);
  // As importPresetArchive: the saves only stock the library, so the preset shown is loaded.
  postMessage({ type: "loadPreset", presetId: latestPreset.id });
  assignImportedPresetsToTopLevelFolder(
    context.titleHint?.trim() || manifest.packId?.trim() || file.name.replace(/\.zip$/i, ""),
    importedPresets.map((preset) => preset.id),
  );
  requestPresetLibraryRefresh(latestPreset);
  registerInstalledToneSharingPack({
    id: buildInstalledPackEntryId(file, {
      ...context,
      packId: context.packId ?? manifest.packId,
    }),
    title: context.titleHint ?? manifest.packId ?? file.name.replace(/\.zip$/i, ""),
    source: context.source,
    importedAt: new Date().toISOString(),
    packId: context.packId ?? manifest.packId,
    archiveFileName: file.name,
    presetIds: importedPresets.map((preset) => preset.id),
    presetSignatures: buildPresetImportSignatureMap(importedPresets),
    resources: Array.from(new Map(importedResources.map((entry) => [`${entry.type}:${entry.id}`, entry])).values()),
  });
  const packLabel = manifest.packId ?? file.name;
  const suffix = resourcesSkipped > 0 ? tr("presets.resourceFilesMissingInPack", { count: resourcesSkipped }) : "";
  showNotification(
    importedPresets.length === 1 ? tr("common.presetImported") : tr("common.presetsImported", { count: importedPresets.length }),
    `${packLabel}${suffix}`
  );
  requestPresetLibraryRefresh();
}
