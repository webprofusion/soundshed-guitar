/**
 * YouTube search client for backing tracks.
 *
 * Deliberately free of jam state and DOM: it takes a query and a key, and gives
 * back video summaries or throws a JamSearchError. The orchestrator in ../jam.ts owns the cache
 * lookup, the loading flag and the re-render — which is what lets this module
 * avoid importing the panel, and the panel avoid importing this.
 */

import type { JamVideoSummary } from "../types.js";
import { decodeYouTubeText, SEARCH_MAX_RESULTS } from "./state.js";
import { Links } from "../generated/appConfig.js";
import { tr } from "../i18n.js";

function getBestThumbnail(snippet: Record<string, unknown> | undefined): string {
  const thumbnails = snippet?.thumbnails as Record<string, { url?: string }> | undefined;
  return thumbnails?.high?.url
    ?? thumbnails?.medium?.url
    ?? thumbnails?.default?.url
    ?? "";
}

export function normalizeSearchResults(payload: unknown): JamVideoSummary[] {
  if (!payload || typeof payload !== "object") {
    return [];
  }

  const items = (payload as { items?: unknown[] }).items;
  if (!Array.isArray(items)) {
    return [];
  }

  return items
    .map((item) => {
      const entry = item as Record<string, unknown>;
      const snippet = entry.snippet as Record<string, unknown> | undefined;
      const id = entry.id as Record<string, unknown> | undefined;
      const videoId = typeof id?.videoId === "string" ? id.videoId : "";
      if (!videoId || !snippet) {
        return null;
      }
      return {
        videoId,
        title: typeof snippet.title === "string" ? decodeYouTubeText(snippet.title) : videoId,
        channelTitle: typeof snippet.channelTitle === "string" ? decodeYouTubeText(snippet.channelTitle) : tr("jam.unknownChannel"),
        thumbnailUrl: getBestThumbnail(snippet),
      } satisfies JamVideoSummary;
    })
    .filter((entry): entry is JamVideoSummary => Boolean(entry));
}

/** `message` is for the player; `detail`, the service's own words, is for the log. */
export class JamSearchError extends Error {
  constructor(message: string, readonly detail: string) {
    super(message);
  }
}

/**
 * What to say about a refused search. Everyone shares one daily allowance of searches, so a used-up one is the
 * usual reason, and the service's own text for it (quota metrics, project numbers) means nothing to a player.
 */
export function describeFetchError(status: number, payload: unknown): JamSearchError {
  const error = (payload as { error?: { message?: string } } | null)?.error;
  const detail = `${status} ${typeof error?.message === "string" ? error.message.trim() : ""}`.trim();
  const busy = status === 429 || (status === 403 && /quota|limit/i.test(JSON.stringify(error ?? "")));
  return new JamSearchError(busy ? tr("jam.searchIsBusy") : tr("jam.searchDidNotWork"), detail);
}

/**
 * Queries the YouTube data API for embeddable backing tracks.
 *
 * Throws a JamSearchError that is ready to show when there is no answer or a refusal.
 */
export async function fetchBackingTracks(query: string, apiKey: string): Promise<JamVideoSummary[]> {
  const url = new URL(Links.youtubeSearchApi);
  url.searchParams.set("part", "snippet");
  url.searchParams.set("type", "video");
  url.searchParams.set("videoEmbeddable", "true");
  url.searchParams.set("videoSyndicated", "true");
  url.searchParams.set("maxResults", SEARCH_MAX_RESULTS.toString());
  url.searchParams.set("q", query);
  url.searchParams.set("key", apiKey);

  const response = await fetch(url.toString()).catch((error: unknown) => {
    throw new JamSearchError(tr("jam.searchDidNotWork"), String(error));
  });
  const payload = await response.json().catch(() => null);
  if (!response.ok) {
    throw describeFetchError(response.status, payload);
  }

  return normalizeSearchResults(payload);
}
