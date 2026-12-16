/**
 * Showing the one Tone3000 tone a library model came from (tone3000Tab.ts `openSourceTone`):
 * fetch its models, widen an architecture-filtered list that found only the model itself, and
 * recover a tone whose saved id no longer works through the model's content hash.
 */

import { ensureTone3000Session, isTone3000AuthReady } from "../tone3000.js";
import type { Tone3000Model, Tone3000Tone } from "../tone3000ApiTypes.js";
import { applyTone3000Match, canLookUpOnTone3000, findTone3000ByContentHash } from "../tone3000ContentHash.js";
import { fetchTone3000Models } from "../tone3000Shared.js";
import type { LibraryResource } from "../types.js";
import type { ResourceType } from "./types.js";
import { tr } from "../i18n.js";

/** What the lookup needs from the tab, which has already cleared its list for it. */
export interface Tone3000SourceToneContext {
  resourceType: ResourceType;
  /** The picker has moved on (another search, or reopened for another slot). */
  isStale(): boolean;
  /** List just this tone, expanded, and fetch its models. */
  showTone(tone: Tone3000Tone): Promise<void>;
  modelError(toneId: string): string | undefined;
  models(toneId: string): Tone3000Model[] | undefined;
  /** Show the tone's whole collection, with the architecture filter set back to All. */
  showAllModels(toneId: string, models: Tone3000Model[]): void;
  /** Open another tone the same way (the one a content hash found). */
  reopen(tone: Tone3000Tone, architectureVersion?: string): Promise<string | null>;
  /** Shown: one page, and the tab's state saved. */
  finish(): void;
  /** Could not be shown: say so in the list. */
  fail(message: string): void;
}

/**
 * Resolves to why the tone could not be shown (no session, the model list refused or failed, no
 * models left), so the picker can fall back to the model in the Library; null once shown, or once
 * the picker has moved on.
 */
export async function loadTone3000SourceTone(
  ctx: Tone3000SourceToneContext,
  tone: Tone3000Tone,
  architecture: string | undefined,
  architectureVersion?: string,
  sourceResource?: LibraryResource,
): Promise<string | null> {
  try {
    await ensureTone3000Session();
    if (ctx.isStale()) {
      return null;
    }
    if (!isTone3000AuthReady()) {
      throw new Error(tr("tone3000.addATone3000ApiKey"));
    }
    await ctx.showTone(tone);
    if (ctx.isStale()) {
      return null;
    }

    // If filtering to one architecture showed at most the imported model itself, check the
    // tone without an architecture filter so the rest of the collection can be shown.
    const toneId = String(tone.id);
    let failure = ctx.modelError(toneId);
    const loadedModels = ctx.models(toneId) ?? [];
    let modelCount = loadedModels.length;
    if (!failure && architecture && loadedModels.length === 1) {
      try {
        const allModels = await fetchTone3000Models(tone, undefined);
        if (ctx.isStale()) {
          return null;
        }
        if (allModels.length > loadedModels.length) {
          ctx.showAllModels(toneId, allModels);
          modelCount = allModels.length;
        }
      } catch {
        // Keep whatever the architecture-filtered fetch already returned.
      }
    }

    // If the saved toneId failed or is now empty, try recovering the tone via content hash.
    if ((failure || !modelCount) && sourceResource && canLookUpOnTone3000(sourceResource)) {
      try {
        const match = await findTone3000ByContentHash(sourceResource);
        if (ctx.isStale()) {
          return null;
        }
        if (match && String(match.tone.id) !== toneId) {
          applyTone3000Match(ctx.resourceType, sourceResource, match);
          return ctx.reopen(match.tone, architectureVersion);
        }
      } catch {
        // Fall through to report the original failure.
      }
    }

    ctx.finish();
    // A refused or failed model list (a 403 most often) is shown inside the tone, not thrown.
    failure = ctx.modelError(toneId);
    if (failure || !ctx.models(toneId)?.length) {
      return failure ? tr("library.itsModelsCouldNotBe", { failure }) : tr("library.itHasNoModelsTo");
    }
    return null;
  } catch (error) {
    if (ctx.isStale()) {
      return null;
    }
    const message = error instanceof Error ? error.message : String(error);
    ctx.fail(message);
    return message;
  }
}
