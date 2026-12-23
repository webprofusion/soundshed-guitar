import { postMessage } from "./bridge.js";
import type { UiSettings } from "./types.js";

// The engine owns these settings and every UI shares them. This is what it last sent, with this
// UI's own changes on top; only the changes are sent back, so another UI's are never undone.
let currentSettings: UiSettings = { zoom: 1 };
let pendingPatch: Partial<UiSettings> = {};
let sendTimer: number | null = null;
const sendDelayMs = 250;
const DEFAULT_ZOOM = 1;

function clampZoom(value: number): number {
  if (!Number.isFinite(value)) {
    return DEFAULT_ZOOM;
  }
  return Math.max(0.5, Math.min(2.0, value));
}

function readAppliedZoom(): number {
  const inlineZoom = (document.body.style.zoom || "").trim();
  if (inlineZoom.length > 0) {
    const parsedInline = Number.parseFloat(inlineZoom);
    if (Number.isFinite(parsedInline)) {
      return clampZoom(parsedInline);
    }
  }

  const computedZoom = window.getComputedStyle(document.body).zoom;
  if (computedZoom && computedZoom !== "normal") {
    const parsedComputed = Number.parseFloat(computedZoom);
    if (Number.isFinite(parsedComputed)) {
      return clampZoom(parsedComputed);
    }
  }

  return DEFAULT_ZOOM;
}

function applyZoomToDocument(zoom: number): number {
  const clampedZoom = clampZoom(zoom);
  document.body.style.zoom = `${clampedZoom}`;
  return clampedZoom;
}

function notifyUiSettingsApplied(): void {
  window.dispatchEvent(new CustomEvent("uiSettingsApplied", {
    detail: { settings: currentSettings },
  }));
}

function captureBounds() {
  return {
    x: typeof window.screenX === "number" ? window.screenX : 0,
    y: typeof window.screenY === "number" ? window.screenY : 0,
    width: typeof window.outerWidth === "number" ? window.outerWidth : window.innerWidth,
    height: typeof window.outerHeight === "number" ? window.outerHeight : window.innerHeight,
  };
}

function captureZoom(): number {
  return readAppliedZoom();
}

function sendPending(): void {
  if (sendTimer !== null) {
    window.clearTimeout(sendTimer);
    sendTimer = null;
  }
  const patch = pendingPatch;
  pendingPatch = {};
  if (Object.keys(patch).length > 0) {
    postMessage({ type: "uiSettingsChanged", patch });
  }
}

function scheduleSend(patch: Partial<UiSettings>): void {
  pendingPatch = { ...pendingPatch, ...patch };
  sendTimer ??= window.setTimeout(sendPending, sendDelayMs);
}

export function updateUiSettings(patch: Partial<UiSettings>): void {
  const changes = { ...patch };
  if (typeof changes.zoom === "number") {
    changes.zoom = applyZoomToDocument(changes.zoom);
  }
  currentSettings = { ...currentSettings, ...changes };
  notifyUiSettingsApplied();
  scheduleSend(changes);
}

export function applyUiSettings(settings?: UiSettings): void {
  if (!settings) return;
  // A change still waiting to be sent is newer than the state that crossed it.
  currentSettings = { ...currentSettings, ...settings, ...pendingPatch };
  currentSettings.zoom = applyZoomToDocument(currentSettings.zoom ?? DEFAULT_ZOOM);

  notifyUiSettingsApplied();

  const bounds = settings.bounds;
  if (bounds && typeof window.resizeTo === "function") {
    try {
      let targetWidth = bounds.width;
      let targetHeight = bounds.height;

      if (window.screen) {
        const maxWidth = window.screen.availWidth || window.screen.width;
        const maxHeight = window.screen.availHeight || window.screen.height;
        if (maxWidth && targetWidth > maxWidth) {
          targetWidth = maxWidth;
        }
        if (maxHeight && targetHeight > maxHeight) {
          targetHeight = maxHeight;
        }
      }

      window.resizeTo(targetWidth, targetHeight);
      if (typeof window.moveTo === "function") {
        window.moveTo(bounds.x, bounds.y);
      }
    } catch {
      // Some hosts may block programmatic window moves/resizes; ignore.
    }
  }
}

export function startUiSettingsTracking(): void {
  const updateMetrics = () => {
    currentSettings = {
      ...currentSettings,
      zoom: captureZoom(),
      bounds: captureBounds(),
    };
  };

  updateMetrics();

  const onResize = () => {
    updateMetrics();
    scheduleSend({ bounds: currentSettings.bounds });
  };

  window.addEventListener("resize", onResize);
  if (window.visualViewport) {
    window.visualViewport.addEventListener("resize", onResize);
  }

  window.addEventListener("beforeunload", () => {
    updateMetrics();
    pendingPatch = { ...pendingPatch, bounds: currentSettings.bounds };
    sendPending();
  });
}

/** Takes values the engine changed itself (presetRecents) into this copy, without sending them back. */
export function adoptEngineUiSettings(patch: Partial<UiSettings>): void {
  currentSettings = { ...currentSettings, ...patch };
}

export function getCurrentUiSettings(): UiSettings {
  return currentSettings;
}
