import type { Attachment, AudioFxModelEntry, IrLibraryEntry, Preset, GraphNode } from "./types.js";
import { EffectGuids, resolveEffectType } from "./effectGuids.js";
import { getPresetSceneGraphs } from "./presetScenes.js";
import { findResourceById } from "./utils.js";
import { tr } from "./i18n.js";

export const REMOTE_BASE_URL = window.AUDIOFX_REMOTE_BASE_URL ?? "";

let audioFxModelLibrary: AudioFxModelEntry[] = [];
let irLibrary: IrLibraryEntry[] = [];
let defaultPresets: Preset[] = [];

function resolveAudioFxModel(modelId: string | null | undefined): AudioFxModelEntry | null {
  return findResourceById(audioFxModelLibrary, modelId) ?? null;
}

function resolveIR(irId: string | null | undefined): IrLibraryEntry | null {
  return findResourceById(irLibrary, irId) ?? null;
}

export function buildAttachments(
  audioFxModelId: string | null,
  irId: string | null,
  customModelPath: string | null = null,
  customIrPath: string | null = null,
): Attachment[] {
  const attachments: Attachment[] = [];

  if (audioFxModelId) {
    const model = resolveAudioFxModel(audioFxModelId);
    if (model) {
      attachments.push({
        type: "audiofx",
        id: model.id,
        filePath: model.filePath,
        hash: model.hash,
      });
    } else if (customModelPath) {
      attachments.push({ type: "audiofx", filePath: customModelPath, hash: "" });
    }
  } else if (customModelPath) {
    attachments.push({ type: "audiofx", filePath: customModelPath, hash: "" });
  }

  if (irId) {
    const ir = resolveIR(irId);
    if (ir) {
      attachments.push({
        type: "ir",
        id: ir.id,
        filePath: ir.filePath,
        hash: ir.hash,
      });
    } else if (customIrPath) {
      attachments.push({ type: "ir", filePath: customIrPath, hash: "" });
    }
  } else if (customIrPath) {
    attachments.push({ type: "ir", filePath: customIrPath, hash: "" });
  }

  return attachments;
}

/**
 * Extracts resource IDs from graph nodes for v2 presets
 */
function extractResourceIdsFromGraph(
  preset: Preset,
  nodeType: string,
  resourceType: string,
): string[] {
  const ids: string[] = [];
  for (const graph of getPresetSceneGraphs(preset)) {
    for (const node of graph.nodes as GraphNode[]) {
      if (resolveEffectType(node.type) !== nodeType) {
        continue;
      }
      if (Array.isArray(node.resources)) {
        node.resources.forEach((res) => {
          if (res.type === resourceType && res.id) {
            ids.push(res.id);
          }
        });
      }
    }
  }
  return ids;
}

/**
 * Builds attachments from a preset, supporting both legacy (v1) and graph-based (v2) formats
 */
export function buildAttachmentsFromPreset(preset: Preset): Attachment[] {
  // For v2 presets, extract from graph nodes
  if ((preset.graph?.nodes && preset.graph.nodes.length > 0) || (preset.scenes?.length ?? 0) > 0) {
    const modelIds = extractResourceIdsFromGraph(preset, EffectGuids.kAmpNamOptimized, "nam");
    const irIds = extractResourceIdsFromGraph(preset, EffectGuids.kCabIr, "ir");

    // Use first model and IR found (for attachment compatibility)
    const modelId = modelIds.length > 0 ? modelIds[0] : null;
    const irId = irIds.length > 0 ? irIds[0] : null;

    return buildAttachments(modelId, irId);
  }

  // Fallback for v1 presets (legacy format)
  return buildAttachments(
    preset.audioFxModelId ?? null,
    preset.irId ?? null,
    preset.customModelPath ?? null,
    preset.customIrPath ?? null,
  );
}

async function loadAudioFxModelLibrary(): Promise<AudioFxModelEntry[]> {
  try {
    const response = await fetch("data/audiofx-models.json");
    if (!response.ok) {
      throw new Error(tr("app.failedToLoadAudiofxModels", { status: response.status }));
    }
    return await response.json();
  } catch (error) {
    console.error(`Error loading AudioFX model library: ${(error as Error).message}`);
    return [];
  }
}

async function loadIrLibrary(): Promise<IrLibraryEntry[]> {
  try {
    const response = await fetch("data/ir-library.json");
    if (!response.ok) {
      throw new Error(tr("app.failedToLoadIrLibrary", { status: response.status }));
    }
    return await response.json();
  } catch (error) {
    console.error(`Error loading IR library: ${(error as Error).message}`);
    return [];
  }
}

async function loadDefaultPresets(): Promise<Preset[]> {
  try {
    const response = await fetch("data/default-presets.json");
    if (!response.ok) {
      throw new Error(tr("app.failedToLoadDefaultPresets", { status: response.status }));
    }
    return await response.json();
  } catch (error) {
    console.error(`Error loading default presets: ${(error as Error).message}`);
    return [];
  }
}

let dataLibrariesPromise: Promise<void> | null = null;

export function initializeDataLibraries(): Promise<void> {
  if (dataLibrariesPromise) return dataLibrariesPromise;
  dataLibrariesPromise = (async () => {
    const [models, irs, rawPresets] = await Promise.all([
      loadAudioFxModelLibrary(),
      loadIrLibrary(),
      loadDefaultPresets(),
    ]);
    audioFxModelLibrary = models;
    irLibrary = irs;
    defaultPresets = rawPresets.map((preset) => ({
      ...preset,
      attachments: buildAttachmentsFromPreset(preset),
    }));
    console.log(
      `Loaded ${audioFxModelLibrary.length} AudioFX models, ${irLibrary.length} IRs, ${defaultPresets.length} default presets`,
    );
  })();
  return dataLibrariesPromise;
}

export function getAudioFxLibrary(): AudioFxModelEntry[] {
  return audioFxModelLibrary.slice();
}

export function getIrLibrary(): IrLibraryEntry[] {
  return irLibrary.slice();
}

export function getDefaultPresets(): Preset[] {
  return defaultPresets.slice();
}
