/**
 * Finding a library model's Tone3000 page by what it is rather than what it is called.
 *
 * The engine gives every NAM model and IR in the library a content hash (metadata.contentHash,
 * core/src/models/ContentHash.h): its weights or its samples, whatever the file is named or its
 * metadata says. Tone3000 gives each of its models the same hash and looks models up by it, so a
 * file from a folder, a friend or an old download finds its tone, and one whose Tone3000 ids have
 * changed (re-uploaded, moved) finds its new ones.
 */

import { postMessage } from "./bridge.js";
import { showNotification } from "./notifications.js";
import type { ResourceType } from "./resourceBrowser/types.js";
import { normalizeNamGearCategory } from "./namGearCategory.js";
import { uiState } from "./state.js";
import type { Tone3000Model, Tone3000Tone } from "./tone3000ApiTypes.js";
import { chooseContentHashMatch, fetchTone3000Tone, isContentHash, lookupTone3000ModelsByContentHash } from "./tone3000.js";
import { tone3000ResourceMetadata } from "./tone3000Shared.js";
import type { LibraryResource } from "./types.js";
import { findResourceById } from "./utils.js";
import { tr } from "./i18n.js";

export interface Tone3000ContentHashMatch {
  tone: Tone3000Tone;
  model: Tone3000Model;
  /** How many other Tone3000 models share the hash (reposts of the same file). */
  others: number;
}

/** Providers whose rows a match may re-attribute: local/imported files or a Tone3000 model whose ids moved. */
const MATCHABLE_PROVIDERS = new Set(["", "local", "tone3000", "presetarchive"]);

/** Whether the library row can be looked up on Tone3000 by its content hash. */
export function canLookUpOnTone3000(resource: LibraryResource | undefined): boolean {
  const metadata = resource?.metadata ?? {};
  const provider = (metadata.provider?.trim() ?? "").toLowerCase();
  return isContentHash(metadata.contentHash) && MATCHABLE_PROVIDERS.has(provider);
}

/**
 * The Tone3000 model with the same content as the row, and its tone, or null when Tone3000 has
 * none it shows. A row that already names a tone prefers a model in that tone.
 */
export async function findTone3000ByContentHash(resource: LibraryResource): Promise<Tone3000ContentHashMatch | null> {
  return findTone3000ByHash(resource.metadata?.contentHash, resource.metadata?.toneId);
}

/**
 * The Tone3000 model with this content hash, and its tone, or null when Tone3000 has none it
 * shows. A file not in the library (the Folder tab's) has a hash but no row to look it up by.
 *
 * `toneCache` is for a batch of lookups ("Identify on Tone3000" for a list of files): a tone read for one
 * file is not asked for again, and a file whose model is also in a tone already found prefers that
 * tone, so files uploaded together end up in one group.
 */
export async function findTone3000ByHash(
  contentHash: string | undefined,
  preferredToneId?: string,
  toneCache?: Map<string, Tone3000Tone | null>,
): Promise<Tone3000ContentHashMatch | null> {
  if (!isContentHash(contentHash)) {
    return null;
  }
  const models = await lookupTone3000ModelsByContentHash(contentHash);
  // Try each model in preference order until one's tone can be read (a repost's tone may be private).
  const preferred = preferredToneId?.trim() ? models.find((model) => String(model.tone_id ?? "") === preferredToneId.trim()) : undefined;
  const known = toneCache ? models.find((model) => model.tone_id != null && toneCache.get(String(model.tone_id))) : undefined;
  const first = preferred ?? known ?? chooseContentHashMatch(models, preferredToneId);
  const ordered = first ? [first, ...models.filter((model) => model !== first)] : [];
  for (const model of ordered) {
    if (model.tone_id == null) {
      continue;
    }
    const key = String(model.tone_id);
    let tone = toneCache?.get(key);
    if (tone === undefined) {
      tone = await fetchTone3000Tone(model.tone_id);
      toneCache?.set(key, tone);
    }
    if (tone) {
      return { tone, model, others: models.length - 1 };
    }
  }
  return null;
}

/**
 * The row's metadata with a match applied: Tone3000's attribution, licence and ids, as an import
 * from that tone records them, over what the row had. What the engine read from the file itself
 * stays: the content hash, and the architecture version, which the file states exactly.
 */
export function withTone3000Match(existing: Record<string, string>, match: Tone3000ContentHashMatch): Record<string, string> {
  const fromTone3000 = tone3000ResourceMetadata(match.tone, {
    id: match.model.id,
    name: match.model.name,
    modelUrl: match.model.model_url,
    architectureVersion: match.model.architecture_version ?? undefined,
  });
  const kept: Record<string, string> = {};
  for (const key of ["contentHash", "architectureVersion"]) {
    if (existing[key]) {
      kept[key] = existing[key];
    }
  }
  return { ...existing, ...fromTone3000, ...kept, tone3000MatchedBy: "contentHash" };
}

/** Saves a match on the row, locally and in the engine's library. */
export function applyTone3000Match(resourceType: string, resource: LibraryResource, match: Tone3000ContentHashMatch): void {
  const metadata = withTone3000Match(resource.metadata ?? {}, match);
  resource.metadata = metadata;
  if (resourceType === "nam") {
    const matchedCategory = normalizeNamGearCategory(metadata.tone3000Category || metadata.gear || "");
    if (matchedCategory) {
      resource.category = matchedCategory;
    }
  }
  postMessage({
    type: "updateLibraryResource",
    resourceType,
    resourceId: resource.id,
    name: resource.name,
    category: resource.category,
    description: resource.description,
    metadata,
  });
}

/**
 * The library details panel's "Identify on Tone3000": the row's model at Tone3000 by its content hash,
 * applied to the row when found, with what happened in a notification. `done` redraws the list
 * (receiving the matched resource and tone ids when a match was applied so the UI can reveal it).
 */
export async function lookUpOnTone3000(
  button: HTMLButtonElement,
  resourceType: ResourceType,
  done: (matched?: { resourceId: string; toneId: string }) => void,
): Promise<void> {
  const resource = findResourceById(uiState.resourceLibrary[resourceType] ?? [], button.dataset.resourceId ?? "");
  if (!resource || !canLookUpOnTone3000(resource) || button.disabled) {
    return;
  }
  button.disabled = true;
  button.textContent = tr("common.identifying");
  let matched: { resourceId: string; toneId: string } | undefined;
  try {
    const match = await findTone3000ByContentHash(resource);
    if (!match) {
      showNotification(tr("tone3000.notOnTone3000"), tr("tone3000.noTone3000ModelHasThe", { what: resourceType === "ir" ? "samples" : "weights", name: resource.name }));
      return;
    }
    applyTone3000Match(resourceType, resource, match);
    matched = { resourceId: resource.id, toneId: String(match.tone.id) };
    const creator = match.tone.user?.username ? tr("common.by4", { username: match.tone.user.username }) : "";
    const reposts = match.others > 0 ? tr("tone3000.otherUploadsShareIt", { count: match.others }) : "";
    showNotification(tr("tone3000.foundOnTone3000"), `"${match.tone.title}"${creator}${reposts}`);
  } catch (error) {
    showNotification(tr("tone3000.couldNotIdentifyOnTone3000"), error instanceof Error ? error.message : String(error));
  } finally {
    done(matched);
  }
}
