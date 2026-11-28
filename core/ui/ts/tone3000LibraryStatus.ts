/**
 * Which of a Tone3000 tone's models are already in the resource library, read from the metadata
 * each import records (`toneId`, `modelId`). Shared by the Tone 3000 tab's cards, Discover and
 * the tone page.
 */

import { uiState } from "./state.js";
import type { Tone3000Tone } from "./tone3000ApiTypes.js";

export type Tone3000ImportState = "imported" | "partial" | "none";

interface ImportedKeys {
  /** One key per imported model or IR entry, as the cards count them. */
  keys: Set<string>;
  /** The Tone3000 model ids among them, for marking rows in a model list. */
  modelIds: Set<string>;
}

function importedKeys(tone: Tone3000Tone): ImportedKeys {
  const toneId = String(tone.id);
  const keys = new Set<string>();
  const modelIds = new Set<string>();

  (["nam", "ir"] as const).forEach((type) => {
    (uiState.resourceLibrary?.[type] || []).forEach((resource) => {
      if (resource.fileMissing) {
        return;
      }
      const metadata = resource.metadata || {};
      const resourceToneId = metadata.toneId || metadata.groupId;
      if (!resourceToneId || String(resourceToneId) !== toneId) {
        return;
      }
      const modelKey = type === "ir"
        ? metadata.entryName || metadata.modelId || resource.id
        : metadata.modelId || resource.id;
      if (modelKey) {
        keys.add(String(modelKey));
      }
      if (metadata.modelId) {
        modelIds.add(String(metadata.modelId));
      }
    });
  });

  return { keys, modelIds };
}

export function getTone3000ImportStatus(tone: Tone3000Tone): { status: Tone3000ImportState; importedCount: number } {
  const importedCount = importedKeys(tone).keys.size;
  const modelCount = tone.models_count ?? 0;
  if (modelCount > 0 && importedCount >= modelCount) {
    return { status: "imported", importedCount };
  }
  if (importedCount > 0) {
    return { status: "partial", importedCount };
  }
  return { status: "none", importedCount };
}

/** The ids of this tone's models that are in the library. */
export function getImportedTone3000ModelIds(tone: Tone3000Tone): Set<string> {
  return importedKeys(tone).modelIds;
}
