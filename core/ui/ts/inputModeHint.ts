/**
 * Temporary popover anchored near the control bar's input mode trigger when sustained audio is
 * detected on the unselected mono input channel (e.g. Input 2 while Mono In 1 is selected).
 *
 * Non-modal and auto-dismissed so it never blocks playing; clicking Switch changes the input
 * mode in one click, and clicking Dismiss suppresses the same pair until the input mode changes.
 */
import { inputModeIcon } from "./inputModeIcons.js";
import { getUiZoom } from "./pointerDrag.js";

export type SuggestedMonoMode = "mono1" | "mono2";

export interface OtherInputSignalDetectedPayload {
  activeChannel?: number;
  selectedChannel?: number;
  suggestedMode?: string;
}

export interface OtherInputHintCallbacks {
  getCurrentMode: () => string;
  isFlyoutOpen: () => boolean;
  canSwitchTo: (mode: SuggestedMonoMode) => boolean;
  onSwitch: (mode: SuggestedMonoMode) => void;
}

export const HINT_AUTO_DISMISS_MS = 8000;
const HINT_RESUME_MIN_MS = 2000;
const VIEWPORT_MARGIN = 8;
const POPOVER_GAP = 6;

const CLOSE_ICON =
  '<svg viewBox="0 0 16 16" aria-hidden="true" focusable="false"><path d="M4.5 4.5 11.5 11.5M11.5 4.5 4.5 11.5" ' +
  'fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/></svg>';

let popoverEl: HTMLDivElement | null = null;
let dismissTimer: ReturnType<typeof setTimeout> | null = null;
let dismissDeadline = 0;
let remainingMs = 0;
let timerPaused = false;
let repositionFrame = 0;
let listenersBound = false;
let activeSuggestedMode: SuggestedMonoMode | null = null;
let activeSourceMode: string | null = null;
let dismissedPairKey: string | null = null;

function isVisibleElement(element: Element | null): element is HTMLElement {
  if (!(element instanceof HTMLElement)) {
    return false;
  }
  const rect = element.getBoundingClientRect();
  return rect.width > 0 && rect.height > 0;
}

function findAnchorElement(): HTMLElement | null {
  const candidates: Array<Element | null> = [
    document.getElementById("input-mode-trigger"),
    document.querySelector('[data-control-bar-tab="controls"]'),
    document.getElementById("control-bar-collapse-toggle"),
    document.querySelector(".control-bar"),
  ];
  for (const candidate of candidates) {
    if (isVisibleElement(candidate)) {
      return candidate;
    }
  }
  return document.getElementById("input-mode-trigger");
}

function clearDismissTimer(): void {
  if (dismissTimer !== null) {
    clearTimeout(dismissTimer);
    dismissTimer = null;
  }
}

function startDismissTimer(durationMs: number): void {
  clearDismissTimer();
  timerPaused = false;
  remainingMs = Math.max(0, durationMs);
  dismissDeadline = Date.now() + remainingMs;
  dismissTimer = setTimeout(() => {
    dismissTimer = null;
    hideOtherInputHint();
  }, remainingMs);
}

function pauseDismissTimer(): void {
  if (timerPaused || dismissTimer === null) {
    return;
  }
  timerPaused = true;
  remainingMs = Math.max(HINT_RESUME_MIN_MS, dismissDeadline - Date.now());
  clearDismissTimer();
}

function resumeDismissTimer(): void {
  if (!timerPaused || !popoverEl || popoverEl.hidden) {
    return;
  }
  startDismissTimer(Math.max(HINT_RESUME_MIN_MS, remainingMs));
}

function positionHintPopover(): void {
  if (!popoverEl || popoverEl.hidden) {
    return;
  }

  const zoom = getUiZoom();
  const viewportWidth = window.innerWidth / zoom;
  const viewportHeight = window.innerHeight / zoom;
  const width = popoverEl.offsetWidth || 248;
  const height = popoverEl.offsetHeight || 96;

  const anchor = findAnchorElement();
  const client = anchor?.getBoundingClientRect();
  const hasAnchorRect = Boolean(client && (client.width > 0 || client.height > 0));

  let left = VIEWPORT_MARGIN;
  let top = VIEWPORT_MARGIN;
  let above = false;

  if (client && hasAnchorRect) {
    const rect = {
      left: client.left / zoom,
      top: client.top / zoom,
      bottom: client.bottom / zoom,
      width: client.width / zoom,
    };
    const centred = rect.left + rect.width / 2 - width / 2;
    left = Math.min(Math.max(centred, VIEWPORT_MARGIN), Math.max(VIEWPORT_MARGIN, viewportWidth - VIEWPORT_MARGIN - width));

    const spaceBelow = viewportHeight - rect.bottom - POPOVER_GAP - VIEWPORT_MARGIN;
    const spaceAbove = rect.top - POPOVER_GAP - VIEWPORT_MARGIN;
    above = height > spaceBelow && spaceAbove > spaceBelow;
    top = above ? Math.max(VIEWPORT_MARGIN, rect.top - POPOVER_GAP - height) : rect.bottom + POPOVER_GAP;
  }

  popoverEl.style.left = `${Math.round(left)}px`;
  popoverEl.style.top = `${Math.round(top)}px`;
  popoverEl.classList.toggle("opens-above", above);
}

function scheduleReposition(): void {
  if (repositionFrame || !popoverEl || popoverEl.hidden) {
    return;
  }
  repositionFrame = requestAnimationFrame(() => {
    repositionFrame = 0;
    positionHintPopover();
  });
}

function bindWindowListeners(): void {
  if (listenersBound) {
    return;
  }
  listenersBound = true;
  window.addEventListener("resize", scheduleReposition);
  document.addEventListener("scroll", (event) => {
    if (!popoverEl || popoverEl.hidden) {
      return;
    }
    if (!(event.target instanceof Node) || !popoverEl.contains(event.target)) {
      scheduleReposition();
    }
  }, true);
}

function ensurePopoverElement(): HTMLDivElement {
  if (popoverEl && popoverEl.isConnected) {
    return popoverEl;
  }

  const el = document.createElement("div");
  el.id = "input-mode-switch-hint";
  el.className = "input-mode-switch-hint";
  el.setAttribute("role", "status");
  el.setAttribute("aria-live", "polite");
  el.setAttribute("data-control-bar-popover", "");
  el.hidden = true;

  el.addEventListener("pointerenter", pauseDismissTimer);
  el.addEventListener("pointerleave", resumeDismissTimer);
  el.addEventListener("focusin", pauseDismissTimer);
  el.addEventListener("focusout", (event) => {
    const next = event.relatedTarget as Node | null;
    if (!next || !el.contains(next)) {
      resumeDismissTimer();
    }
  });
  el.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      dismissOtherInputHint();
    }
  });

  document.body.append(el);
  popoverEl = el;
  bindWindowListeners();
  return el;
}

export function hideOtherInputHint(): void {
  clearDismissTimer();
  timerPaused = false;
  activeSuggestedMode = null;
  activeSourceMode = null;
  if (popoverEl) {
    popoverEl.hidden = true;
  }
}

export function dismissOtherInputHint(): void {
  if (activeSourceMode && activeSuggestedMode) {
    dismissedPairKey = `${activeSourceMode}->${activeSuggestedMode}`;
  }
  hideOtherInputHint();
}

export function clearDismissedOtherInputHint(): void {
  dismissedPairKey = null;
}

export function resolveSuggestedMode(payload: OtherInputSignalDetectedPayload): SuggestedMonoMode | null {
  if (payload.suggestedMode === "mono1" || payload.suggestedMode === "mono2") {
    return payload.suggestedMode;
  }
  if (payload.activeChannel === 0) {
    return "mono1";
  }
  if (payload.activeChannel === 1) {
    return "mono2";
  }
  return null;
}

export function showOtherInputHint(
  payload: OtherInputSignalDetectedPayload,
  callbacks: OtherInputHintCallbacks,
): boolean {
  const suggested = resolveSuggestedMode(payload);
  if (!suggested) {
    return false;
  }

  const currentMode = callbacks.getCurrentMode();
  if (currentMode !== "mono1" && currentMode !== "mono2") {
    return false;
  }
  if (suggested === currentMode || callbacks.isFlyoutOpen() || !callbacks.canSwitchTo(suggested)) {
    return false;
  }

  const pairKey = `${currentMode}->${suggested}`;
  if (dismissedPairKey === pairKey) {
    return false;
  }

  const activeInputNum = suggested === "mono2" ? 2 : 1;
  const currentInputNum = currentMode === "mono2" ? 2 : 1;
  const el = ensurePopoverElement();

  const header = document.createElement("div");
  header.className = "input-mode-switch-hint-row";

  const icon = document.createElement("span");
  icon.className = "input-mode-switch-hint-icon";
  icon.innerHTML = inputModeIcon(suggested);

  const copy = document.createElement("div");
  copy.className = "input-mode-switch-hint-copy";

  const title = document.createElement("div");
  title.className = "input-mode-switch-hint-title";
  title.textContent = `Signal on Input ${activeInputNum}`;

  const subtitle = document.createElement("div");
  subtitle.className = "input-mode-switch-hint-subtitle";
  subtitle.textContent = `Input ${currentInputNum} is currently selected.`;

  copy.append(title, subtitle);

  const closeBtn = document.createElement("button");
  closeBtn.type = "button";
  closeBtn.className = "input-mode-switch-hint-close";
  closeBtn.setAttribute("aria-label", "Dismiss input switch suggestion");
  closeBtn.title = "Dismiss";
  closeBtn.innerHTML = CLOSE_ICON;
  closeBtn.addEventListener("click", () => {
    dismissOtherInputHint();
  });

  header.append(icon, copy, closeBtn);

  const actions = document.createElement("div");
  actions.className = "input-mode-switch-hint-actions";

  const switchBtn = document.createElement("button");
  switchBtn.type = "button";
  switchBtn.className = "input-mode-switch-hint-switch";
  switchBtn.textContent = `Switch to Input ${activeInputNum}`;
  switchBtn.addEventListener("click", () => {
    // Close first before switching so outside-click handlers never see a detached target.
    hideOtherInputHint();
    callbacks.onSwitch(suggested);
  });

  actions.append(switchBtn);
  el.replaceChildren(header, actions);

  activeSuggestedMode = suggested;
  activeSourceMode = currentMode;
  el.hidden = false;
  positionHintPopover();
  startDismissTimer(HINT_AUTO_DISMISS_MS);
  return true;
}
