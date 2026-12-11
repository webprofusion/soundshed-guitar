/**
 * Tone3000 Tone2Vec (Search by Audio & Similar Models) client workflow.
 *
 * Uses `tone3000HybridFetch` (OAuth directly to Tone3000 when signed in, Soundshed proxy
 * fallback when signed out) for metadata/embedding/similarity calls, and PUTs the WAV bytes
 * directly to the presigned `upload.url` returned by `/uploads`.
 */

import {
  buildTone3000EmbeddingsUrl,
  buildTone3000ModelEmbeddingUrl,
  buildTone3000SimilarModelsUrl,
  buildTone3000UploadsUrl,
} from "./tone3000Api.js";
import type {
  Tone3000AudioEmbedding,
  Tone3000ModelEmbedding,
  Tone3000SimilarModel,
  Tone3000SimilarRequest,
  Tone3000UploadResponse,
} from "./tone3000ApiTypes.js";
import { tone3000HybridFetch } from "./tone3000.js";
import { backfillTone3000ResourceImages } from "./tone3000Shared.js";

export type AudioEmbedStage = "uploading" | "embedding";

export const TONE2VEC_GEAR_FILTERS: ReadonlyArray<{ value: string; label: string; apiGear?: string[] }> = [
  { value: "all", label: "All NAM Gear" },
  { value: "amp", label: "Amps", apiGear: ["amp"] },
  { value: "amp-cab", label: "Full Rigs (Amp + Cab)", apiGear: ["amp-cab"] },
  { value: "pedal", label: "Pedals (FX)", apiGear: ["pedal"] },
  { value: "outboard", label: "Preamps & Outboard", apiGear: ["outboard"] },
];

export function mapGearFilterToApi(filterValue: string): string[] | undefined {
  if (filterValue === "full-rig") {
    return ["amp-cab"];
  }
  if (filterValue === "preamp") {
    return ["outboard"];
  }
  const match = TONE2VEC_GEAR_FILTERS.find((entry) => entry.value === filterValue);
  return match?.apiGear;
}

export function formatSimilarityPercent(similarity: number): string {
  if (!Number.isFinite(similarity)) {
    return "";
  }
  const pct = Math.max(0, Math.min(100, Math.round(similarity * 100)));
  return `${pct}% match`;
}

function sanitizeUploadWavFilename(rawName: string): string {
  const base = rawName.trim().replace(/^.*[\\/]/, "").replace(/\.[^.]+$/, "");
  const clean = (base || "snippet").replace(/[^a-z0-9._-]+/gi, "-").slice(0, 80);
  return `${clean || "snippet"}.wav`;
}

function isSafePresignedUploadUrl(rawUrl: string): boolean {
  try {
    const parsed = new URL(rawUrl);
    if (parsed.protocol === "https:") {
      return true;
    }
    return parsed.protocol === "http:" && (parsed.hostname === "localhost" || parsed.hostname === "127.0.0.1");
  } catch {
    return false;
  }
}

async function readErrorMessage(response: Response, fallback: string): Promise<string> {
  try {
    const text = await response.text();
    if (!text) {
      return fallback;
    }
    const parsed = JSON.parse(text) as { error?: { message?: string } | string; message?: string; detail?: string };
    if (typeof parsed?.error === "string" && parsed.error.trim()) {
      return parsed.error.trim();
    }
    if (parsed?.error && typeof parsed.error === "object" && typeof parsed.error.message === "string" && parsed.error.message.trim()) {
      return parsed.error.message.trim();
    }
    if (typeof parsed?.message === "string" && parsed.message.trim()) {
      return parsed.message.trim();
    }
    if (typeof parsed?.detail === "string" && parsed.detail.trim()) {
      return parsed.detail.trim();
    }
  } catch {
    // Ignore non-JSON error bodies.
  }
  return fallback;
}

/**
 * Fetches the Tone2Vec embedding vector of a single A2 NAM model, or null if not yet available
 * (`404`: pending, failed, or non-A2 model).
 */
export async function fetchTone3000ModelEmbedding(modelId: string | number): Promise<Tone3000ModelEmbedding | null> {
  const response = await tone3000HybridFetch(buildTone3000ModelEmbeddingUrl(modelId));
  if (response.status === 404) {
    return null;
  }
  if (!response.ok) {
    throw new Error(await readErrorMessage(response, `Could not fetch model embedding (${response.status})`));
  }
  return (await response.json()) as Tone3000ModelEmbedding;
}

/**
 * Uploads a mono 48 kHz 24-bit WAV buffer to Tone3000 and returns its 128-dim Tone2Vec embedding.
 */
export async function embedTone3000AudioWav(
  wavBuffer: ArrayBuffer,
  filename: string,
  onStage?: (stage: AudioEmbedStage) => void,
): Promise<Tone3000AudioEmbedding> {
  onStage?.("uploading");

  const uploadRes = await tone3000HybridFetch(buildTone3000UploadsUrl(), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      kind: "audio",
      filename: sanitizeUploadWavFilename(filename),
      size_bytes: wavBuffer.byteLength,
    }),
  });

  if (uploadRes.status === 429) {
    throw new Error("Too many audio searches right now — please wait a minute and try again.");
  }
  if (!uploadRes.ok) {
    throw new Error(await readErrorMessage(uploadRes, `Audio upload request failed (${uploadRes.status})`));
  }

  const upload = (await uploadRes.json()) as Tone3000UploadResponse;
  if (!upload?.upload_id || !upload?.url || !isSafePresignedUploadUrl(upload.url)) {
    throw new Error("Tone3000 returned an invalid upload target.");
  }

  const putRes = await fetch(upload.url, {
    method: upload.method || "PUT",
    headers: upload.headers ?? {},
    body: wavBuffer,
  });
  if (!putRes.ok) {
    throw new Error(`Audio upload failed (${putRes.status}). Please try again.`);
  }

  onStage?.("embedding");
  const embedRes = await tone3000HybridFetch(buildTone3000EmbeddingsUrl(), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      audio: { upload_id: upload.upload_id },
    }),
  });

  if (embedRes.status === 422) {
    throw new Error("The selected snippet appears to be silent. Choose a louder section with clear guitar audio.");
  }
  if (embedRes.status === 429) {
    throw new Error("Too many audio searches right now — please wait a minute and try again.");
  }
  if (embedRes.status === 503) {
    throw new Error("Tone3000's audio matching service is busy right now. Please try again in a moment.");
  }
  if (!embedRes.ok) {
    throw new Error(await readErrorMessage(embedRes, `Could not analyse audio snippet (${embedRes.status})`));
  }

  const embeddingPayload = (await embedRes.json()) as Tone3000AudioEmbedding;
  if (!Array.isArray(embeddingPayload?.embedding) || !embeddingPayload.embedding.length) {
    throw new Error("Tone3000 did not return an audio embedding vector.");
  }
  return embeddingPayload;
}

/**
 * Finds the closest A2 NAM models to either an audio embedding vector or an existing model ID.
 */
export async function findSimilarTone3000Models(request: Tone3000SimilarRequest): Promise<Tone3000SimilarModel[]> {
  const response = await tone3000HybridFetch(buildTone3000SimilarModelsUrl(), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(request),
  });

  if (response.status === 404) {
    throw new Error("This model does not have a Tone2Vec embedding yet (only indexed A2 NAM captures are supported).");
  }
  if (response.status === 429) {
    throw new Error("Too many similarity searches right now — please wait a minute and try again.");
  }
  if (!response.ok) {
    throw new Error(await readErrorMessage(response, `Similar model search failed (${response.status})`));
  }

  const payload = (await response.json()) as { data?: Tone3000SimilarModel[] };
  const results = Array.isArray(payload?.data)
    ? payload.data.filter((item) => item && item.model && item.tone)
    : [];

  if (results.length) {
    backfillTone3000ResourceImages(results.map((item) => item.tone));
  }
  return results;
}
