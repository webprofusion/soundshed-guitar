/**
 * What the Tone3000 browser (tone3000Browser.ts) does with a tone: import its models from a
 * card's button, make a blend from an import, and the payload a card carries when dragged
 * onto the signal chain.
 */

import { postMessage } from "./bridge.js";
import { appendLog } from "./logging.js";
import { showNotification } from "./notifications.js";
import { inferTone3000ResourceType } from "./signalPath/resourceItemDragEvents.js";
import type { ResourceItemDragPayload } from "./signalPath/resourceItemDragEvents.js";
import { openBlendEditorWithDefinition } from "./signalPathBlend.js";
import { ensureTone3000Session, isTone3000AuthReady } from "./tone3000.js";
import type { Tone3000Model, Tone3000SimilarModel, Tone3000Tone } from "./tone3000ApiTypes.js";
import { createTone3000BlendDefinition, fetchTone3000Models, importTone3000Models } from "./tone3000Shared.js";
import { tr } from "./i18n.js";

/**
 * Imports the tone's models (or just `specificModels`), showing progress on `button`.
 * `onDone` runs whether it worked or not, to redraw what shows import status.
 */
export async function importTone3000ToneFromButton(
  button: HTMLButtonElement,
  tone: Tone3000Tone,
  specificModels: Tone3000Model[] | undefined,
  onDone: () => void,
): Promise<void> {
  if (button.disabled) {
    return;
  }
  const previousLabel = button.textContent;
  button.disabled = true;
  button.textContent = tr("common.importing");

  // Results shown from the cache have not started a session yet.
  try {
    await ensureTone3000Session();
    if (!isTone3000AuthReady()) {
      button.disabled = false;
      button.textContent = previousLabel;
      showNotification(tr("tone3000.tone3000SessionMissing"));
      return;
    }

    const models = specificModels?.length ? specificModels : await fetchTone3000Models(tone);
    if (!models.length) {
      throw new Error(tr("tone3000.noModelsFoundForTone"));
    }

    await importTone3000Models(tone, models, (completed, total) => {
      button.textContent = tr("common.importing3", { completed, total });
    });

    appendLog(`tone3000 import complete (${tone.title})`);
    showNotification(tr("tone3000.importComplete"), specificModels?.length === 1 ? `${tone.title} - ${specificModels[0].name}` : (tone.title ?? "Tone3000"));
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    appendLog(`tone3000 import failed: ${message}`);
    showNotification(tr("common.importFailed"), message);
  } finally {
    button.disabled = false;
    onDone();
  }
}

/** Saves a blend of the NAM models an import brought in and opens it in the blend editor. */
export function createTone3000BlendFromImport(
  tone: Tone3000Tone,
  imported: Awaited<ReturnType<typeof importTone3000Models>>,
): void {
  const blendIds = imported.importedNamIds.length ? Array.from(new Set(imported.importedNamIds)) : [];
  if (!blendIds.length) {
    showNotification(tr("tone3000.blendCreationFailed"), tr("tone3000.noNamModelsWereImported"));
    return;
  }
  const blend = createTone3000BlendDefinition(tone, blendIds, imported.importedNamNames);
  postMessage({
    type: "saveBlendDefinition",
    blend,
  });
  openBlendEditorWithDefinition(blend);
}

/** A dragged card: the matched capture when an audio search found one, else the whole tone. */
export function tone3000DragPayload(tone: Tone3000Tone, matched: Tone3000SimilarModel | undefined): ResourceItemDragPayload {
  const toneId = String(tone.id);
  return matched
    ? {
        kind: "tone3000-model",
        resourceType: inferTone3000ResourceType(tone),
        tone,
        model: matched.model,
        name: matched.model.name || tone.title || toneId,
      }
    : {
        kind: "tone3000-tone",
        resourceType: inferTone3000ResourceType(tone),
        tone,
        name: tone.title || tone.name || toneId,
      };
}
