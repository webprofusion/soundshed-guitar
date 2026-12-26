/**
 * Practice Tool workspace shell:
 * - Supporting sub-tabs below the persistent Project + Waveform + Transport stage
 *   (Loops | Tablature | Stems & Beat | Links) with live count/activity badges.
 * - Compact Mix popover anchored in the transport bar for Volume, Balance & EQ.
 *
 * Kept separate from practiceTool.ts so that module does not grow further and
 * so sub-modules (stems, projectLinksPanel, tab) can refresh badges without
 * closing an import cycle.
 */

import { topOpenModal } from "../modalEscape.js";
import { uiState } from "../state.js";
import { getTabBinding, getYouTubeReference } from "./tab/tabState.js";

export type PracticeToolSubTab = "loops" | "tab" | "stems" | "links";

const SUBTAB_IDS: readonly PracticeToolSubTab[] = ["loops", "tab", "stems", "links"];

export interface PracticeToolWorkspaceCallbacks {
  onTabActivated?: (tab: PracticeToolSubTab) => void;
  onSetSpeed?: (speed: number) => void;
  onStepSpeed?: (delta: number) => void;
  onTogglePlay?: () => void;
  onJumpBack?: () => void;
  onClearLoop?: () => void;
}

let activeSubTab: PracticeToolSubTab = "loops";
let lastLinksCount = 0;
let callbacks: PracticeToolWorkspaceCallbacks = {};
let globalListenersBound = false;

function byId<T extends HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

export function getActivePracticeToolSubTab(): PracticeToolSubTab {
  return activeSubTab;
}

export function setActivePracticeToolSubTab(tab: PracticeToolSubTab): void {
  const changed = tab !== activeSubTab;
  activeSubTab = tab;

  for (const id of SUBTAB_IDS) {
    const btn = byId<HTMLButtonElement>(`practice-tool-subtab-${id}`);
    const panel = byId<HTMLElement>(`practice-tool-tabpanel-${id}`);
    const isActive = id === tab;
    if (btn) {
      btn.classList.toggle("is-active", isActive);
      btn.setAttribute("aria-selected", isActive ? "true" : "false");
      btn.tabIndex = isActive ? 0 : -1;
    }
    if (panel) {
      panel.hidden = !isActive;
    }
  }

  if (changed) {
    callbacks.onTabActivated?.(tab);
  }
}

export function renderPracticeToolSpeedPresets(speed: number): void {
  document.querySelectorAll<HTMLButtonElement>(".practice-tool-speed-chip[data-speed-preset]").forEach((btn) => {
    const preset = Number(btn.dataset.speedPreset);
    const active = Number.isFinite(preset) && Math.abs(speed - preset) < 0.005;
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-pressed", active ? "true" : "false");
  });
}

export function renderPracticeToolMixIndicator(): void {
  const player = uiState.practiceTool;
  const mixBtn = byId<HTMLButtonElement>("practice-tool-mix-btn");
  const mixDot = byId<HTMLElement>("practice-tool-mix-dot");
  if (!mixBtn && !mixDot) {
    return;
  }
  const volumeChanged = player ? Math.abs(player.gain - 1) > 0.005 : false;
  const balanceChanged = player ? Math.abs(player.balance) > 0.005 : false;
  const active = volumeChanged || balanceChanged;

  mixBtn?.classList.toggle("is-active", active);
  if (mixDot) {
    mixDot.hidden = !active;
  }
}

export function renderPracticeToolLinksBadge(count: number): void {
  lastLinksCount = Math.max(0, count);
  const badge = byId<HTMLElement>("practice-tool-tab-badge-links");
  if (!badge) {
    return;
  }
  badge.hidden = lastLinksCount === 0;
  badge.textContent = lastLinksCount > 0 ? String(lastLinksCount) : "";
}

/** Open Tab… was pressed with no song: the tablature shows without one. */
let tabWithoutSong = false;

/** With no song, tab, video or saved project open, only the drop area and the saved projects show. */
/** A saved project is open, as the panel last said. */
let projectOpen = false;

function syncPracticeToolEmpty(hasProject: boolean): void {
  projectOpen = hasProject;
  const player = uiState.practiceTool;
  const open = Boolean(player?.filePath) || hasProject || Boolean(getTabBinding() || getYouTubeReference()) || tabWithoutSong;
  document.querySelector(".practice-tool-panel")?.classList.toggle("is-empty", !open);
}

export function renderPracticeToolWorkspace(hasProject = projectOpen): void {
  syncPracticeToolEmpty(hasProject);
  setActivePracticeToolSubTab(activeSubTab);
  renderPracticeToolMixIndicator();

  const player = uiState.practiceTool;

  const loopsBadge = byId<HTMLElement>("practice-tool-tab-badge-loops");
  if (loopsBadge) {
    const count = player?.loops.length ?? 0;
    loopsBadge.hidden = count === 0;
    loopsBadge.textContent = count > 0 ? String(count) : "";
  }

  const tabDot = byId<HTMLElement>("practice-tool-tab-badge-tab");
  if (tabDot) {
    const hasTabOrVideo = Boolean(getTabBinding() || getYouTubeReference());
    tabDot.hidden = !hasTabOrVideo;
  }

  const stemsDot = byId<HTMLElement>("practice-tool-tab-badge-stems");
  if (stemsDot) {
    const stems = player?.stems;
    const sm = player?.smartMetronome;
    const stemsActive = Boolean(
      stems && (stems.status === "ready" || stems.status === "separating" || stems.status === "downloading"),
    );
    const smActive = Boolean(sm?.enabled);
    stemsDot.hidden = !(stemsActive || smActive);
  }

  renderPracticeToolLinksBadge(lastLinksCount);
}

export function closePracticeToolMixPopover(): void {
  const popover = byId<HTMLElement>("practice-tool-mix-popover");
  const btn = byId<HTMLButtonElement>("practice-tool-mix-btn");
  if (popover && !popover.hidden) {
    popover.hidden = true;
  }
  if (btn) {
    btn.setAttribute("aria-expanded", "false");
  }
}

function toggleMixPopover(): void {
  const popover = byId<HTMLElement>("practice-tool-mix-popover");
  const btn = byId<HTMLButtonElement>("practice-tool-mix-btn");
  if (!popover || !btn) {
    return;
  }
  const willOpen = popover.hidden;
  popover.hidden = !willOpen;
  btn.setAttribute("aria-expanded", willOpen ? "true" : "false");
}

function isPracticeToolVisible(): boolean {
  if (!document.getElementById("panel-jam")?.classList.contains("active")) {
    return false;
  }
  const section = document.getElementById("jam-section-panel-practice-tool");
  return Boolean(section && !section.hidden);
}

function isTypingElement(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) return false;
  if (el.isContentEditable) return true;
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || tag === "BUTTON";
}

function hasOpenModal(): boolean {
  return Boolean(topOpenModal());
}

export function bindPracticeToolWorkspace(options: PracticeToolWorkspaceCallbacks = {}): void {
  callbacks = { ...callbacks, ...options };

  const tablist = document.querySelector<HTMLElement>(".practice-tool-subtabs");
  if (tablist && tablist.dataset.bound !== "true") {
    tablist.dataset.bound = "true";
    tablist.addEventListener("click", (event) => {
      const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-practice-tab]");
      const tab = btn?.dataset.practiceTab as PracticeToolSubTab | undefined;
      if (tab && SUBTAB_IDS.includes(tab)) {
        setActivePracticeToolSubTab(tab);
      }
    });

    tablist.addEventListener("keydown", (event) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") {
        return;
      }
      const visibleTabs = SUBTAB_IDS
        .map((id) => byId<HTMLButtonElement>(`practice-tool-subtab-${id}`))
        .filter((el): el is HTMLButtonElement => Boolean(el && !el.hidden));
      const idx = visibleTabs.findIndex((el) => el.dataset.practiceTab === activeSubTab);
      if (idx < 0 || visibleTabs.length < 2) {
        return;
      }
      event.preventDefault();
      const delta = event.key === "ArrowRight" ? 1 : -1;
      const next = visibleTabs[(idx + delta + visibleTabs.length) % visibleTabs.length];
      const nextTab = next.dataset.practiceTab as PracticeToolSubTab | undefined;
      if (nextTab) {
        setActivePracticeToolSubTab(nextTab);
        next.focus();
      }
    });
  }

  const speedPresets = document.querySelector<HTMLElement>(".practice-tool-speed-presets");
  if (speedPresets && speedPresets.dataset.bound !== "true") {
    speedPresets.dataset.bound = "true";
    speedPresets.addEventListener("click", (event) => {
      const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-speed-preset]");
      const val = Number(btn?.dataset.speedPreset);
      if (Number.isFinite(val)) {
        callbacks.onSetSpeed?.(val);
      }
    });
  }

  const clearLoopBtn = byId<HTMLButtonElement>("practice-tool-loop-clear");
  if (clearLoopBtn && clearLoopBtn.dataset.bound !== "true") {
    clearLoopBtn.dataset.bound = "true";
    clearLoopBtn.addEventListener("click", () => {
      callbacks.onClearLoop?.();
    });
  }

  const openTabBtn = byId<HTMLButtonElement>("practice-tool-empty-open-tab");
  if (openTabBtn && openTabBtn.dataset.bound !== "true") {
    openTabBtn.dataset.bound = "true";
    openTabBtn.addEventListener("click", () => {
      tabWithoutSong = true;
      syncPracticeToolEmpty(false);
      setActivePracticeToolSubTab("tab");
      byId<HTMLButtonElement>("practice-tool-tab-open")?.focus({ preventScroll: true });
    });
  }

  const mixBtn = byId<HTMLButtonElement>("practice-tool-mix-btn");
  if (mixBtn && mixBtn.dataset.bound !== "true") {
    mixBtn.dataset.bound = "true";
    mixBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      toggleMixPopover();
    });
  }

  if (!globalListenersBound) {
    globalListenersBound = true;
    document.addEventListener("click", (event) => {
      const popover = byId<HTMLElement>("practice-tool-mix-popover");
      if (!popover || popover.hidden) {
        return;
      }
      const target = event.target as Node | null;
      const anchor = popover.closest(".practice-tool-mix-anchor");
      if (target && anchor && anchor.contains(target)) {
        return;
      }
      closePracticeToolMixPopover();
    });

    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        if (event.defaultPrevented || hasOpenModal()) {
          return;
        }
        const popover = byId<HTMLElement>("practice-tool-mix-popover");
        if (popover && !popover.hidden) {
          event.preventDefault();
          closePracticeToolMixPopover();
          byId<HTMLButtonElement>("practice-tool-mix-btn")?.focus();
          return;
        }
        if (isPracticeToolVisible() && !isTypingElement(event.target)) {
          callbacks.onClearLoop?.();
        }
        return;
      }

      if (event.ctrlKey || event.metaKey || event.altKey || event.repeat) {
        return;
      }
      if (!isPracticeToolVisible() || isTypingElement(event.target) || hasOpenModal()) {
        return;
      }
      if (event.code === "Space") {
        event.preventDefault();
        callbacks.onTogglePlay?.();
      } else if (event.key === "r" || event.key === "R") {
        event.preventDefault();
        callbacks.onJumpBack?.();
      } else if (event.key === "[") {
        event.preventDefault();
        callbacks.onStepSpeed?.(-0.05);
      } else if (event.key === "]") {
        event.preventDefault();
        callbacks.onStepSpeed?.(0.05);
      }
    });
  }
}
