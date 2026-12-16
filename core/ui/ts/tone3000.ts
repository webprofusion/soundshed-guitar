import { postMessage } from "./bridge.js";
import { appendLog } from "./logging.js";
import { uiState } from "./state.js";
import type { AppSettings, AppSettingValue } from "./types.js";
import type { Tone3000Architecture, Tone3000Model, Tone3000Tone } from "./tone3000ApiTypes.js";
import {
  buildTone3000ModelLookupUrl,
  buildTone3000ToneUrl,
  extractTone3000Models,
  fetchAllTone3000ModelPages,
  getTone3000ApiClientConfig,
  TONE3000_OFFICIAL_API_BASE,
} from "./tone3000Api.js";
import { AppSetting } from "./generated/appConfig.js";
import { tr } from "./i18n.js";

const TONE3000_OAUTH_ACCESS_TOKEN_SETTING = AppSetting.tone3000OauthAccessToken;
const TONE3000_OAUTH_REFRESH_TOKEN_SETTING = AppSetting.tone3000OauthRefreshToken;
const TONE3000_OAUTH_EXPIRES_AT_SETTING = AppSetting.tone3000OauthExpiresAt;
const TONE3000_OAUTH_USERNAME_SETTING = AppSetting.tone3000OauthUsername;
const SESSION_REFRESH_LEAD_MS = 60_000;
const REFRESH_TIMEOUT_MS = 25_000;
const DEFAULT_MODEL_RESOLUTION_ARCHITECTURE: Tone3000Architecture = "2";

export type Tone3000OAuthStatusPayload = {
  status: "pending" | "connected" | "canceled" | "disconnected" | "expired" | "error";
  authorizeUrl?: string;
  username?: string;
  error?: string;
};

type Tone3000OAuthStatusListener = (payload: Tone3000OAuthStatusPayload) => void;

type Tone3000OAuthRefreshResult = {
  ok: boolean;
  accessToken: string;
  invalidGrant: boolean;
  error?: string;
};

type PendingRefresh = {
  resolve: (result: Tone3000OAuthRefreshResult) => void;
  timer: ReturnType<typeof globalThis.setTimeout>;
};

const oauthStatusListeners = new Set<Tone3000OAuthStatusListener>();
const pendingRefreshes = new Map<string, PendingRefresh>();
let refreshSequence = 0;
let activeRefreshPromise: Promise<Tone3000OAuthRefreshResult> | null = null;
let oauthSignInPending = false;

function getStringSetting(key: string): string {
  const value: AppSettingValue = uiState.appSettings?.[key] ?? null;
  return typeof value === "string" ? value.trim() : "";
}

function getNumberSetting(key: string): number {
  const value: AppSettingValue = uiState.appSettings?.[key] ?? null;
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

export function isTone3000ProxyModeEnabled(): boolean {
  return true;
}

export function isTone3000SignedIn(): boolean {
  return Boolean(getStringSetting(TONE3000_OAUTH_ACCESS_TOKEN_SETTING))
    || Boolean(getStringSetting(TONE3000_OAUTH_REFRESH_TOKEN_SETTING));
}

/** Alias kept for existing callers that check whether user-account Tone3000 features (Favourites) are available. */
export function isTone3000ByokEnabled(): boolean {
  return isTone3000SignedIn();
}

export function isTone3000AuthReady(): boolean {
  return true;
}

export function getTone3000SignedInUsername(): string {
  return getStringSetting(TONE3000_OAUTH_USERNAME_SETTING);
}

export function isTone3000SignInPending(): boolean {
  return oauthSignInPending;
}

export function subscribeTone3000OAuthStatus(listener: Tone3000OAuthStatusListener): () => void {
  oauthStatusListeners.add(listener);
  return () => {
    oauthStatusListeners.delete(listener);
  };
}

function emitOAuthStatus(payload: Tone3000OAuthStatusPayload): void {
  for (const listener of oauthStatusListeners) {
    try {
      listener(payload);
    } catch {
      // Keep notifying other listeners.
    }
  }
}

export function startTone3000SignIn(): void {
  oauthSignInPending = true;
  postMessage({ type: "startTone3000OAuth" });
}

export function cancelTone3000SignIn(): void {
  oauthSignInPending = false;
  postMessage({ type: "cancelTone3000OAuth" });
}

export function disconnectTone3000SignIn(): void {
  oauthSignInPending = false;
  postMessage({ type: "disconnectTone3000OAuth" });
}

export function onTone3000OAuthStatus(payload: Record<string, unknown>): void {
  const status = typeof payload.status === "string" ? payload.status : "";
  const authorizeUrl = typeof payload.authorizeUrl === "string" ? payload.authorizeUrl : undefined;
  const username = typeof payload.username === "string" ? payload.username : undefined;
  const error = typeof payload.error === "string" ? payload.error : undefined;

  if (status === "pending") {
    oauthSignInPending = true;
    if (authorizeUrl) {
      postMessage({ type: "openUrl", url: authorizeUrl });
    }
  } else {
    oauthSignInPending = false;
  }

  if (
    status === "pending"
    || status === "connected"
    || status === "canceled"
    || status === "disconnected"
    || status === "expired"
    || status === "error"
  ) {
    emitOAuthStatus({ status, authorizeUrl, username, error });
  }
}

export function onTone3000OAuthRefreshed(payload: Record<string, unknown>): void {
  const requestId = typeof payload.requestId === "string" ? payload.requestId : "";
  const ok = payload.ok === true;
  const invalidGrant = payload.invalidGrant === true;
  const accessToken = typeof payload.accessToken === "string" ? payload.accessToken : "";
  const error = typeof payload.error === "string" ? payload.error : undefined;

  const entry = pendingRefreshes.get(requestId);
  if (entry) {
    globalThis.clearTimeout(entry.timer);
    pendingRefreshes.delete(requestId);
    entry.resolve({ ok, accessToken, invalidGrant, error });
  }
}

function requestTone3000OAuthRefresh(): Promise<Tone3000OAuthRefreshResult> {
  if (activeRefreshPromise) {
    return activeRefreshPromise;
  }

  const requestId = `t3k-refresh-${++refreshSequence}`;
  const promise = new Promise<Tone3000OAuthRefreshResult>((resolve) => {
    const timer = globalThis.setTimeout(() => {
      pendingRefreshes.delete(requestId);
      resolve({ ok: false, accessToken: "", invalidGrant: false, error: tr("tone3000.tone3000TokenRefreshTimedOut") });
    }, REFRESH_TIMEOUT_MS);

    pendingRefreshes.set(requestId, { resolve, timer });
    postMessage({ type: "refreshTone3000OAuth", requestId });
  }).finally(() => {
    activeRefreshPromise = null;
  });

  activeRefreshPromise = promise;
  return promise;
}

async function getValidOAuthAccessToken(forceRefresh = false): Promise<string> {
  const accessToken = getStringSetting(TONE3000_OAUTH_ACCESS_TOKEN_SETTING);
  const refreshToken = getStringSetting(TONE3000_OAUTH_REFRESH_TOKEN_SETTING);
  const expiresAt = getNumberSetting(TONE3000_OAUTH_EXPIRES_AT_SETTING);

  if (!forceRefresh && accessToken && (expiresAt === 0 || (expiresAt - Date.now()) > SESSION_REFRESH_LEAD_MS)) {
    return accessToken;
  }

  if (!refreshToken) {
    return forceRefresh ? "" : accessToken;
  }

  const refreshed = await requestTone3000OAuthRefresh();
  if (refreshed.ok && refreshed.accessToken) {
    return refreshed.accessToken;
  }
  return "";
}

function isUserScopedTone3000Url(input: string): boolean {
  try {
    const parsed = new URL(input);
    const officialBase = new URL(TONE3000_OFFICIAL_API_BASE);
    if (parsed.host !== officialBase.host) {
      return false;
    }
    const path = parsed.pathname.toLowerCase();
    return path.includes("/tones/favorited")
      || path.includes("/tones/downloaded")
      || path.includes("/tones/created")
      || path.includes("/users/me")
      || /\/tones\/[^/]+\/favorite(?:\/|$)/.test(path);
  } catch {
    return false;
  }
}

function toOfficialTone3000Url(input: string): string {
  try {
    const requestUrl = new URL(input);
    const officialBase = new URL(TONE3000_OFFICIAL_API_BASE);
    if (requestUrl.host === officialBase.host) {
      return input;
    }
    const proxyBase = new URL(getTone3000ApiClientConfig().baseUrl);
    const proxyPrefix = proxyBase.pathname.endsWith("/") ? proxyBase.pathname : `${proxyBase.pathname}/`;
    if (requestUrl.host === proxyBase.host && requestUrl.pathname.startsWith(proxyPrefix)) {
      const relativePath = requestUrl.pathname.slice(proxyPrefix.length);
      const officialPrefix = officialBase.pathname.endsWith("/") ? officialBase.pathname : `${officialBase.pathname}/`;
      const target = new URL(relativePath, `${officialBase.origin}${officialPrefix}`);
      target.search = requestUrl.search;
      return target.toString();
    }
  } catch {
    // Fall through.
  }
  return input;
}

function normalizeTone3000RequestUrl(input: string): string {
  try {
    const requestUrl = new URL(input);
    const officialBase = new URL(TONE3000_OFFICIAL_API_BASE);
    const isOfficialHost = requestUrl.host === officialBase.host;
    const apiPrefix = officialBase.pathname.endsWith("/")
      ? officialBase.pathname
      : `${officialBase.pathname}/`;

    if (!isOfficialHost || !requestUrl.pathname.startsWith(apiPrefix)) {
      return input;
    }

    const proxiedPath = requestUrl.pathname.slice(apiPrefix.length);
    const proxyBase = getTone3000ApiClientConfig().baseUrl;
    const proxyUrl = new URL(proxiedPath, proxyBase.endsWith("/") ? proxyBase : `${proxyBase}/`);
    proxyUrl.search = requestUrl.search;
    return proxyUrl.toString();
  } catch {
    return input;
  }
}

/**
 * True when `url` is on the official Tone3000 API's origin or the configured Soundshed proxy's.
 */
export function isTone3000RequestUrlAllowed(url: string): boolean {
  let origin: string;
  try {
    origin = new URL(url).origin;
  } catch {
    return false;
  }
  const allowed = [new URL(TONE3000_OFFICIAL_API_BASE).origin];
  const config = getTone3000ApiClientConfig();
  try {
    allowed.push(new URL(config.baseUrl).origin);
  } catch {
    // Malformed proxy setting allows nothing extra.
  }
  return allowed.includes(origin);
}

function describeRequestHost(url: string): string {
  try {
    return new URL(url).host || url;
  } catch {
    return "an invalid URL";
  }
}

function withAuthorizationHeader(headers: HeadersInit | undefined, accessToken: string): Headers {
  const merged = new Headers(headers ?? {});
  merged.set("Authorization", `Bearer ${accessToken}`);
  return merged;
}

async function fetchDirectWithOAuth(url: string, init?: RequestInit): Promise<Response> {
  let token = await getValidOAuthAccessToken(false);
  if (!token) {
    throw new Error(tr("tone3000.signInWithTone3000To"));
  }

  let response = await fetch(url, {
    ...init,
    headers: withAuthorizationHeader(init?.headers, token),
  });

  if (response.status !== 401) {
    return response;
  }

  token = await getValidOAuthAccessToken(true);
  if (!token) {
    return response;
  }

  response = await fetch(url, {
    ...init,
    headers: withAuthorizationHeader(init?.headers, token),
  });
  return response;
}

export async function ensureTone3000Session(): Promise<void> {
  // Public traffic uses the Soundshed proxy; OAuth tokens refresh on demand when used.
}

export async function tone3000AuthenticatedFetch(input: string, init?: RequestInit): Promise<Response> {
  if (!isTone3000RequestUrlAllowed(input)) {
    appendLog(`tone3000 request refused: ${describeRequestHost(input)} is not the Tone3000 API or the configured proxy`);
    throw new Error(tr("tone3000.refusingATone3000RequestTo", { input: describeRequestHost(input) }));
  }

  // User-scoped endpoints (Favourites, user profile) go directly to Tone3000 with the user's OAuth token.
  if (isUserScopedTone3000Url(input)) {
    return fetchDirectWithOAuth(toOfficialTone3000Url(input), init);
  }

  // All public endpoints route through the Soundshed proxy.
  const proxiedUrl = normalizeTone3000RequestUrl(input);
  const response = await fetch(proxiedUrl, init);

  // If the proxy cannot see a private tone/model (403/404) and the user is signed in,
  // fall back to fetching it directly with their OAuth token.
  if ((response.status === 403 || response.status === 404) && isTone3000SignedIn()) {
    const officialUrl = toOfficialTone3000Url(input);
    if (officialUrl !== proxiedUrl) {
      try {
        return await fetchDirectWithOAuth(officialUrl, init);
      } catch {
        return response;
      }
    }
  }

  return response;
}

/**
 * Hybrid Tone3000 fetch for Tone2Vec endpoints (uploads, embeddings, models/similar, model embedding):
 * prefers the user's own Tone3000 OAuth token directly against the official API when signed in
 * (so recordings belong to their account and private tones can match), and falls back to the
 * Soundshed proxy when signed out.
 */
export async function tone3000HybridFetch(input: string, init?: RequestInit): Promise<Response> {
  if (!isTone3000RequestUrlAllowed(input)) {
    appendLog(`tone3000 request refused: ${describeRequestHost(input)} is not the Tone3000 API or the configured proxy`);
    throw new Error(tr("tone3000.refusingATone3000RequestTo", { input: describeRequestHost(input) }));
  }

  if (isTone3000SignedIn()) {
    const token = await getValidOAuthAccessToken(false);
    if (token) {
      return fetchDirectWithOAuth(toOfficialTone3000Url(input), init);
    }
  }

  return fetch(normalizeTone3000RequestUrl(input), init);
}

type Tone3000ModelLookup = {
  id?: string | number;
  model_url?: string;
};

type Tone3000ArchiveReference = {
  toneId?: string;
  modelId?: string;
  modelUrl?: string;
  /** The file's content hash (metadata.contentHash), to find the model when its ids are gone. */
  contentHash?: string;
};

const CONTENT_HASH_PATTERN = /^(nam|ir)-content-v1:[0-9a-f]{64}$/;

/** Whether `value` is a content hash Tone3000 can look up. */
export function isContentHash(value: string | null | undefined): value is string {
  return typeof value === "string" && CONTENT_HASH_PATTERN.test(value);
}

export async function lookupTone3000ModelsByContentHash(contentHash: string): Promise<Tone3000Model[]> {
  if (!isContentHash(contentHash)) {
    return [];
  }
  const response = await tone3000AuthenticatedFetch(buildTone3000ModelLookupUrl(contentHash));
  if (!response.ok) {
    const detail = await response.text().catch(() => "");
    throw new Error(tr("tone3000.tone3000ContentHashLookupFailed", { status: response.status, value: detail ? ` - ${detail}` : "" }));
  }
  return extractTone3000Models(await response.json()) as Tone3000Model[];
}

/** One tone by its id, or null when Tone3000 does not show it (private, deleted). */
export async function fetchTone3000Tone(toneId: string | number): Promise<Tone3000Tone | null> {
  const response = await tone3000AuthenticatedFetch(buildTone3000ToneUrl(toneId));
  if (response.status === 403 || response.status === 404) {
    return null;
  }
  if (!response.ok) {
    const detail = await response.text().catch(() => "");
    throw new Error(tr("tone3000.tone3000ToneLookupFailedHttp", { status: response.status, value: detail ? ` - ${detail}` : "" }));
  }
  const payload = await response.json();
  if (payload && typeof payload === "object" && "tone" in payload && payload.tone && typeof payload.tone === "object") {
    return payload.tone as Tone3000Tone;
  }
  return payload && typeof payload === "object" ? (payload as Tone3000Tone) : null;
}

/**
 * All models of a tone, following `/models` pagination. Passing `architecture` asks for that
 * architecture ("2" for A2); omitting it gets the API's default A1 + custom listing.
 */
export async function fetchTone3000Models(
  toneId: string | number,
  architecture?: Tone3000Architecture,
): Promise<Tone3000Model[]> {
  return fetchAllTone3000ModelPages(async (url) => {
    const response = await tone3000AuthenticatedFetch(url);
    if (!response.ok) {
      const detail = await response.text().catch(() => "");
      throw new Error(tr("tone3000.tone3000ModelsLookupFailedHttp", { status: response.status, value: detail ? ` - ${detail}` : "" }));
    }
    return response.json();
  }, toneId, architecture);
}

/**
 * Download a tone3000 resource file (routed through the Soundshed proxy, with OAuth fallback for private tones).
 */
export async function downloadTone3000ResourceByModelUrl(modelUrl: string): Promise<ArrayBuffer> {
  const response = await tone3000AuthenticatedFetch(modelUrl);
  if (!response.ok) {
    const detail = await response.text().catch(() => "");
    throw new Error(tr("tone3000.tone3000DownloadFailedHttp", { status: response.status, value: detail ? ` - ${detail}` : "" }));
  }
  return response.arrayBuffer();
}

/**
 * Of the models sharing a content hash, the one to use: one in the tone the caller already knows
 * (the same pack, its model re-uploaded under a new id), else the oldest, the likeliest original.
 */
export function chooseContentHashMatch<T extends { tone_id?: number | string | null }>(models: T[], preferredToneId?: string): T | null {
  const preferred = preferredToneId?.trim();
  return (preferred ? models.find((model) => String(model.tone_id ?? "") === preferred) : undefined) ?? models[0] ?? null;
}

export async function downloadTone3000ResourceByReference(reference: Tone3000ArchiveReference): Promise<ArrayBuffer> {
  try {
    return await downloadTone3000ResourceByLink(reference);
  } catch (error) {
    if (!isContentHash(reference.contentHash)) {
      throw error;
    }
    let match: Tone3000Model | null = null;
    try {
      match = chooseContentHashMatch(await lookupTone3000ModelsByContentHash(reference.contentHash), reference.toneId);
    } catch {
      throw error;
    }
    if (!match?.model_url) {
      throw error;
    }
    appendLog(`tone3000 reference ${reference.toneId ?? "?"}/${reference.modelId ?? "?"} found by content hash as model ${match.id}`);
    return downloadTone3000ResourceByModelUrl(match.model_url);
  }
}

async function downloadTone3000ResourceByLink(reference: Tone3000ArchiveReference): Promise<ArrayBuffer> {
  if (reference.modelUrl && isTone3000RequestUrlAllowed(reference.modelUrl)) {
    return downloadTone3000ResourceByModelUrl(reference.modelUrl);
  }
  if (reference.modelUrl) {
    appendLog(`tone3000 archive modelUrl ignored: ${describeRequestHost(reference.modelUrl)} is not Tone3000`);
  }
  return downloadTone3000ResourceByIds(reference);
}

async function downloadTone3000ResourceByIds(reference: Tone3000ArchiveReference): Promise<ArrayBuffer> {
  const toneId = reference.toneId?.trim() ?? "";
  const modelId = reference.modelId?.trim() ?? "";
  if (!toneId || !modelId) {
    throw new Error(tr("tone3000.tone3000ResourceReferenceIsMissing"));
  }

  // Resolve known model ids without an architecture filter first so A1/other
  // legacy model variants are still discoverable from shared references.
  let models = await fetchTone3000Models(toneId);
  let model = models.find((entry) => String(entry?.id ?? "") === modelId) as Tone3000ModelLookup | undefined;
  if (!model) {
    models = await fetchTone3000Models(toneId, DEFAULT_MODEL_RESOLUTION_ARCHITECTURE);
    model = models.find((entry) => String(entry?.id ?? "") === modelId) as Tone3000ModelLookup | undefined;
  }
  const modelUrl = typeof model?.model_url === "string" ? model.model_url : "";
  if (!modelUrl) {
    throw new Error(tr("tone3000.tone3000ResourceIsNoLonger"));
  }

  return downloadTone3000ResourceByModelUrl(modelUrl);
}

export function initTone3000FromSettings(): void {
  // OAuth tokens live in uiState.appSettings and are read on demand.
}

export async function handleAppSettingUpdate(_key: string, _value: AppSettingValue): Promise<void> {
  // Public traffic always uses the Soundshed proxy; OAuth tokens are managed by the engine.
}

/**
 * Called when another instance pushed new shared appSettings: notify listeners so Settings and
 * Favourites update immediately when another instance signs in or out of Tone3000.
 */
export function applySharedTone3000Settings(previous: AppSettings): void {
  const prevToken = typeof previous?.[TONE3000_OAUTH_ACCESS_TOKEN_SETTING] === "string"
    ? (previous[TONE3000_OAUTH_ACCESS_TOKEN_SETTING] as string).trim()
    : "";
  const prevRefresh = typeof previous?.[TONE3000_OAUTH_REFRESH_TOKEN_SETTING] === "string"
    ? (previous[TONE3000_OAUTH_REFRESH_TOKEN_SETTING] as string).trim()
    : "";
  const prevUser = typeof previous?.[TONE3000_OAUTH_USERNAME_SETTING] === "string"
    ? (previous[TONE3000_OAUTH_USERNAME_SETTING] as string).trim()
    : "";

  const nextToken = getStringSetting(TONE3000_OAUTH_ACCESS_TOKEN_SETTING);
  const nextRefresh = getStringSetting(TONE3000_OAUTH_REFRESH_TOKEN_SETTING);
  const nextUser = getStringSetting(TONE3000_OAUTH_USERNAME_SETTING);

  if (prevToken === nextToken && prevRefresh === nextRefresh && prevUser === nextUser) {
    return;
  }

  if (nextToken || nextRefresh) {
    emitOAuthStatus({ status: "connected", username: nextUser || undefined });
  } else {
    emitOAuthStatus({ status: "disconnected" });
  }
}
