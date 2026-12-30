import { getNavigationViewState, mergeNavigationViewState } from "./navigationState.js";
import { postMessage } from "./bridge.js";
import { isControlStrip, syncControlStrip } from "./controlStrip.js";
import { flushShownViews } from "./deferredView.js";
import { isCompact, isCompactStaged } from "./compactMode.js";
import { applyCompactStage, getCompactStage, isCompactStage, setCompactStage } from "./compactStage.js";
import { initSettingsPanel, refreshTone3000AccountStatus, activateEquipmentTab, setSettingsViewStateSuppressed } from "./settings.js";
import { ensureTone3000Session } from "./tone3000.js";
import { handleJamPanelActivated, initializeJamPanel } from "./jam.js";
import { openTonesPanel, requestTonesTab, setTonesTabChangeListener } from "./tonesPanelLink.js";
import { scheduleSignalPathLayoutAdapt } from "./signalPath/layout.js";
import type { UiViewState } from "./types.js";
import { getCurrentUiSettings, updateUiSettings } from "./windowSettings.js";
import { isJamEnabled } from "./buildFlags.js";
import { Features, isFeatureEnabled, isJamExperienceEnabled } from "./featureFlags.js";
import { topOpenDialog, topOpenModal } from "./modalEscape.js";
import { MODAL_PAGE_OPENED, leaveModalPages } from "./modalPages.js";
import { tr } from "./i18n.js";

function getTabButtons() { return Array.from(document.querySelectorAll(".tab-button")); }
function getTabPanels() { return Array.from(document.querySelectorAll(".tab-panel")); }
function getPanelSwitchButtons() { return Array.from(document.querySelectorAll(".icon-bar .icon-btn, .panel-switch")); }
function getMainTabPanels() { return Array.from(document.querySelectorAll(".main-content .tab-panel")); }
/** A small window's, where there is no rail. The rail and the full layout have a Perform button in the navigation. */
function getPadsFooterButton() { return document.getElementById("footer-compact-pads-btn") as HTMLButtonElement | null; }
function getPlayPanel() { return document.getElementById("panel-visualizer") as HTMLElement | null; }
function getPerformancePanel() { return document.getElementById("panel-performance") as HTMLElement | null; }
function isPlayViewMode(value: unknown): value is "visualizer" | "pads" { return value === "visualizer" || value === "pads"; }

let pendingViewPatch: UiViewState | null = null;
const sendDelayMs = 200;
let applyingViewState = false;
let playViewMode: "visualizer" | "pads" = "visualizer";

function updateUiViewState(update: UiViewState): void {
  if (!mergeNavigationViewState(update)) {
    return;
  }

  if (applyingViewState) {
    return;
  }
  // Only what changed: the engine keeps the view, and every UI shares it.
  if (pendingViewPatch) {
    Object.assign(pendingViewPatch, update);
    return;
  }

  pendingViewPatch = { ...update };
  window.setTimeout(() => {
    postMessage({ type: "uiViewStateChanged", patch: pendingViewPatch });
    pendingViewPatch = null;
  }, sendDelayMs);
}

function applyPlayViewMode(mode: "visualizer" | "pads", persistState = true): void {
  playViewMode = mode;
  // Which of the rail's Play and Perform buttons is lit (css/compact/rail.css).
  document.documentElement.dataset.playView = mode;
  const playPanel = getPlayPanel();
  const performancePanel = getPerformancePanel();
  const showPads = mode === "pads";

  if (playPanel) {
    playPanel.classList.toggle("show-performance-pads", showPads);
  }
  if (performancePanel) {
    performancePanel.classList.toggle("active", showPads);
    performancePanel.setAttribute("aria-hidden", showPads ? "false" : "true");
  }
  // The chain leaves the pads more room than it leaves the effect panel.
  scheduleSignalPathLayoutAdapt();
  markPlayTabs();
  if (persistState) {
    updateUiViewState({ playView: mode });
  }
}

/**
 * Play and Perform are both the Play panel, so the full layout lights whichever part of it is up, and a
 * small window's footer lights Perform only there.
 * In a small window only Play is marked, over the pads too: css/compact/rail.css says which is lit
 * on the rail, and without the rail there is no Perform tab.
 */
function markPlayTabs(): void {
  const onPlay = document.documentElement.dataset.mainPanel === "visualizer";
  const pads = playViewMode === "pads";
  document.querySelector('.icon-bar [data-panel="visualizer"]')?.classList.toggle("active", onPlay && (isCompact() || !pads));
  document.querySelector(".nav-tab-perform")?.classList.toggle("active", onPlay && pads && !isCompact());
  const footerButton = getPadsFooterButton();
  footerButton?.classList.toggle("is-active", onPlay && pads);
  footerButton?.setAttribute("aria-pressed", onPlay && pads ? "true" : "false");
}

/** Play with the pads up, or without them, and whichever of them or the chain takes the stage in a small window. */
function showPlayView(mode: "visualizer" | "pads"): void {
  if (document.documentElement.dataset.mainPanel !== "visualizer") {
    switchMainPanel("visualizer");
  }
  applyPlayViewMode(mode);
  setCompactStage(mode === "pads" ? "detail" : "chain");
}

function togglePlayViewMode(): void {
  const padsHidden = isCompactStaged() && getCompactStage() === "chain";
  showPlayView(playViewMode === "pads" && !padsHidden ? "visualizer" : "pads");
}

export function activateTab(tabId: string): void {
  const tabButtons = getTabButtons();
  const tabPanels = getTabPanels();
  if (!tabButtons.length || !tabPanels.length) {
    return;
  }

  tabButtons.forEach((button) => {
    const isActive = (button as HTMLElement).dataset.tab === tabId;
    button.classList.toggle("active", isActive);
  });

  tabPanels.forEach((panel) => {
    const isDetailsPanel = (panel as HTMLElement).id === "preset-details" && tabId === "details";
    const isLogPanel = (panel as HTMLElement).id === "log-panel" && tabId === "logs";
    panel.classList.toggle("active", isDetailsPanel || isLogPanel);
  });

  updateUiViewState({ presetTab: tabId });
}

/** The standalone app menu's "Settings…" (⌘, on macOS). */
export function onOpenSettings(): void {
  switchMainPanel("settings");
}

/** Settings > Audio & MIDI, from the line under the input meter that says why nothing is heard. */
export function initAudioDeviceNotice(): void {
  document.getElementById("audio-device-notice")?.addEventListener("click", () => {
    switchMainPanel("settings");
    activateEquipmentTab("audio-midi");
  });
}

/** The panel Settings was opened from, which closing it returns to. Play when it was the first thing shown. */
let panelBeforeSettings = "visualizer";

function isSettingsOpen(): boolean {
  return document.documentElement.dataset.mainPanel === "settings";
}

/** Leaves Settings for the panel it was opened from. Does nothing when Settings is not showing. */
export function closeSettings(): void {
  if (isSettingsOpen()) {
    switchMainPanel(panelBeforeSettings);
  }
}

/** The panel the tuner was opened over, which closing it returns to. */
let panelBeforeTuner = "visualizer";

function isTunerPanelOpen(): boolean {
  return document.documentElement.dataset.mainPanel === "tuner";
}

/** The tuner as a view of its own, at compact density (tuner.ts). */
export function openTunerPanel(): void {
  switchMainPanel("tuner");
}

export function closeTunerPanel(): void {
  if (isTunerPanelOpen()) {
    switchMainPanel(panelBeforeTuner);
  }
}

/** Whether a button of the navigation stands for the view that is up, and would leave it: the gear, the tuner, the pads. */
export function isNavigationShown(button: HTMLElement): boolean {
  if (button.dataset.panel === "settings") {
    return isSettingsOpen();
  }
  if (button.id.includes("tuner")) {
    return isTunerPanelOpen();
  }
  return button.id.includes("pads") && playViewMode === "pads" && document.documentElement.dataset.mainPanel === "visualizer"
    && !(isCompactStaged() && getCompactStage() === "chain");
}

/** Whether an effect's controls have taken the chain's place on the stage. */
function isEffectOverChain(): boolean {
  return document.documentElement.dataset.mainPanel === "visualizer"
    && isCompactStaged() && getCompactStage() === "detail" && playViewMode === "visualizer";
}

function isTextEntry(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  return target.isContentEditable || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement
    || (target instanceof HTMLInputElement && !["button", "checkbox", "radio", "range", "submit"].includes(target.type));
}

/**
 * The Close button in Settings, and Escape, which also leaves the tuner's view, and an effect for
 * the chain. Escape leaves a dialog, or a field the user is typing in, to deal with the key first:
 * it goes back only when nothing else wanted it.
 */
export function initSettingsClose(): void {
  document.getElementById("settings-close-btn")?.addEventListener("click", closeSettings);
  // On window in bubble phase so document-level flyout/popover/dialog Escape handlers run first.
  window.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) {
      return;
    }
    if (!isSettingsOpen() && !isTunerPanelOpen() && !isEffectOverChain()) {
      return;
    }
    if (topOpenModal() || isTextEntry(event.target)) {
      return;
    }
    event.preventDefault();
    if (isEffectOverChain()) {
      setCompactStage("chain");
    }
    closeSettings();
    closeTunerPanel();
  });
}

const TONES_TAB_PANEL_PREFIX = "tones-";

// The Tones tab goes in the saved view with the rest. Through tonesPanelLink.ts, since the
// Tones panel reaches the preset library, which imports this module.
setTonesTabChangeListener((tabId) => updateUiViewState({ tonesTab: tabId }));

window.addEventListener("open-composite-editor-panel", () => {
  switchMainPanel("visualizer");
  applyPlayViewMode("visualizer", false);
});

window.addEventListener("open-composite-chain-view", () => {
  switchMainPanel("visualizer");
  applyPlayViewMode("visualizer", false);
});

/**
 * Shows a main panel. Besides the panels' own ids it takes "tones-community",
 * "tones-local" and "tones-tone3000", which open Tones on that tab; plain "sharing" opens
 * Tones on the tab it was left on.
 */
export function switchMainPanel(panelId: string): void {
  const requestedTonesTab = panelId === "library" ? "models" : panelId.startsWith(TONES_TAB_PANEL_PREFIX) ? panelId.slice(TONES_TAB_PANEL_PREFIX.length) : null;
  const openPadsView = panelId === "performance";
  const normalizedPanelId = panelId === "performance"
    ? "visualizer"
    : panelId === "scalex" || requestedTonesTab
    ? "sharing"
    : panelId;
  // Tones is always there: Your Presets needs no feature, and the tabs that do hide themselves.
  const effectivePanelId = (() => {
    if (normalizedPanelId === "jam" && (!isJamEnabled() || !isJamExperienceEnabled())) {
      return "visualizer";
    }
    return normalizedPanelId;
  })();

  const previousPanel = document.documentElement.dataset.mainPanel;
  if (effectivePanelId === "tuner" && previousPanel && previousPanel !== "tuner") {
    panelBeforeTuner = previousPanel;
  }
  // Never the tuner's view, which would come back with the tuner stopped.
  const beforeSettings = previousPanel === "tuner" ? panelBeforeTuner : previousPanel;
  if (effectivePanelId === "settings" && beforeSettings && beforeSettings !== "settings") {
    panelBeforeSettings = beforeSettings;
  }

  // A page is over the view it was opened on, and goes with it.
  if (previousPanel && previousPanel !== effectivePanelId && !applyingViewState) {
    void leaveModalPages();
  }

  // The compact stage belongs to Play alone, and CSS cannot see which panel
  // is active from outside .main-content.
  document.documentElement.dataset.mainPanel = effectivePanelId;
  syncControlStrip();

  const panelSwitchButtons = getPanelSwitchButtons();
  const mainTabPanels = getMainTabPanels();
  panelSwitchButtons.forEach((btn) => {
    const btnPanel = (btn as HTMLElement).dataset.panel;
    btn.classList.toggle("active", btnPanel === effectivePanelId);
  });
  markPlayTabs();

  mainTabPanels.forEach((panel) => {
    const isPanelMatch = (panel as HTMLElement).id === `panel-${effectivePanelId}`;
    panel.classList.toggle("active", isPanelMatch);
  });

  // Hide signal path bar for full-height panels (everything except visualizer)
  const signalPathBar = document.getElementById("signal-path-bar");
  const mainContent = document.querySelector(".main-content") as HTMLElement | null;
  const fullHeightPanels = ["jam", "settings", "sharing", "advanced", "mixer", "tuner"];
  const isFullHeight = fullHeightPanels.includes(effectivePanelId);

  if (signalPathBar) {
    signalPathBar.style.display = isFullHeight ? "none" : "";
    if (!isFullHeight) {
      scheduleSignalPathLayoutAdapt();
    }
  }
  if (mainContent) {
    mainContent.classList.toggle("full-height", isFullHeight);
  }

  if (effectivePanelId === "settings") {
    initSettingsPanel();
    if (isFeatureEnabled(Features.OnlineTones)) {
      void ensureTone3000Session().then(() => refreshTone3000AccountStatus());
    }
  }

  if (effectivePanelId === "jam") {
    initializeJamPanel();
    handleJamPanelActivated();
  }

  if (effectivePanelId === "sharing") {
    openTonesPanel(requestedTonesTab);
  }

  if (openPadsView) {
    applyPlayViewMode("pads");
  }

  flushShownViews();
  // The tuner is not come back to.
  if (effectivePanelId !== "tuner") {
    updateUiViewState({ mainPanel: effectivePanelId });
  }
  window.dispatchEvent(new CustomEvent("mainPanelChanged"));
}

export function initializePlayFooterPadsToggle(): void {
  const button = getPadsFooterButton();
  if (!button) {
    return;
  }
  if (button.dataset.bound !== "true") {
    button.dataset.bound = "true";
    button.addEventListener("click", togglePlayViewMode);
  }
  applyPlayViewMode(playViewMode, false);
}

/**
 * Remember which compact stage the user left on.
 *
 * compactStage.ts announces the change rather than writing it down itself: view
 * state is this module's to own, and importing it back the other way would put a
 * cycle through a module the shell loads before anything else.
 */
export function initCompactStagePersistence(): void {
  window.addEventListener("compactStageChanged", (event) => {
    const stage = (event as CustomEvent<{ stage?: unknown }>).detail?.stage;
    if (isCompactStage(stage)) {
      updateUiViewState({ compactStage: stage });
    }
  });
  // An effect picked in the chain opens its controls, though the pads were up last.
  window.addEventListener("compactNodeDetailRevealed", () => applyPlayViewMode("visualizer"));
  // The way back, in the effect's header, which is drawn again with every effect.
  document.addEventListener("click", (event) => {
    if (event.target instanceof Element && event.target.closest(".effect-back-btn")) {
      setCompactStage("chain");
    }
  });
}

/** Whether navigation is the compact landscape rail, which has a Perform button (css/compact/rail.css). */
function isNavigationRail(): boolean {
  return document.documentElement.dataset.compactLayout === "rail";
}

/** The Perform tab, of the full layout and the landscape rail, which opens Play on the pads. */
export function initPerformTab(): void {
  document.querySelector(".nav-tab-perform")?.addEventListener("click", () => showPlayView("pads"));
  window.addEventListener("densityChanged", markPlayTabs);
}

export function initializeIconBarTabs(options?: { onEq?: () => void; onMetronome?: () => void }): void {
  const panelSwitchButtons = getPanelSwitchButtons();
  panelSwitchButtons.forEach((btn) => {
    btn.addEventListener("click", () => {
      const panelId = (btn as HTMLElement).dataset.panel;
      if (!panelId) {
        return;
      }
      if (panelId === "metronome") {
        if (options?.onMetronome) {
          options.onMetronome();
        }
        return;
      }
      if (panelId === "eq") {
        if (options?.onEq) {
          options.onEq();
        }
        return;
      }
      // The gear is a toggle: it is how Settings was opened, so it is where people look to leave.
      if (panelId === "settings" && isSettingsOpen()) {
        closeSettings();
        return;
      }
      switchMainPanel(panelId);
      // Beside a Perform button for the pads, in the full layout and on the rail, Play is the chain.
      // Where the chain takes turns with them, Play is the way back to it.
      if (panelId === "visualizer" && (!isCompact() || isNavigationRail() || isCompactStaged())) {
        showPlayView("visualizer");
      }
    });
  });
}

export function initializeTabButtons(): void {
  const tabButtons = getTabButtons();
  tabButtons.forEach((button) => {
    button.addEventListener("click", () => {
      const tabId = (button as HTMLElement).dataset.tab ?? "";
      if (tabId) {
        activateTab(tabId);
      }
    });
  });
}

export function initializeControlBarTabs(): void {
  const bar = document.querySelector<HTMLElement>(".control-bar");
  const tabs = Array.from(document.querySelectorAll<HTMLButtonElement>("[data-control-bar-tab]"));
  if (!bar || tabs.length === 0) {
    return;
  }

  const panels = Array.from(bar.querySelectorAll<HTMLElement>(".control-bar-panel"));
  const compactQuery = window.matchMedia("(max-width: 980px)");
  let activeTabId = "preset";
  let compactControlsOpen = false;

  /*
    Three layouts share these two panels.

    Desktop lays both out side by side and the tab strip is hidden. Narrow (the
    980px query) turns them into a real tab pair — one visible at a time. The
    one-line bar (controlStrip.ts) keeps the preset row on screen permanently, because stepping presets is a
    performance action and must never be a menu away, and shows the input/output
    trims as a sheet over the content instead. The Controls tab is that sheet's
    toggle there, so it is the one case where picking a "tab" does not
    hide its sibling.
  */
  const applyPanelVisibility = () => {
    if (isControlStrip()) {
      bar.dataset.compactControls = compactControlsOpen ? "open" : "closed";
      panels.forEach((panel) => {
        const isControls = panel.id === "control-bar-controls-panel";
        panel.classList.toggle("is-active", isControls ? compactControlsOpen : true);
        panel.hidden = isControls && !compactControlsOpen;
      });
      return;
    }

    delete bar.dataset.compactControls;
    panels.forEach((panel) => {
      const isActive = panel.id === `control-bar-${activeTabId}-panel`;
      panel.classList.toggle("is-active", isActive);
      panel.hidden = compactQuery.matches && !isActive;
    });
  };

  const applyTabVisuals = () => {
    const strip = isControlStrip();
    tabs.forEach((tab) => {
      const isControlsToggle = strip && tab.dataset.controlBarTab === "controls";
      const isActive = tab.dataset.controlBarTab === activeTabId;
      tab.classList.toggle("is-active", isActive);
      tab.setAttribute("aria-selected", isActive ? "true" : "false");
      tab.tabIndex = isActive || isControlsToggle ? 0 : -1;
      if (tab.dataset.controlBarTab === "controls") {
        tab.setAttribute("aria-expanded", compactControlsOpen ? "true" : "false");
      }
    });
  };

  const setCompactControlsOpen = (open: boolean) => {
    compactControlsOpen = open;
    applyTabVisuals();
    applyPanelVisibility();
  };

  const activateControlBarTab = (tabId: string) => {
    if (isControlStrip()) {
      setCompactControlsOpen(tabId === "controls" ? !compactControlsOpen : false);
      // The Controls button is the sheet's toggle here, not a tab selection, so
      // the preset row stays the selected panel underneath it.
      if (tabId === "controls") {
        return;
      }
    }

    activeTabId = tabId;
    applyTabVisuals();
    applyPanelVisibility();
  };

  const syncControlBarTabMode = () => {
    if (!isControlStrip()) {
      compactControlsOpen = false;
    }
    applyTabVisuals();
    applyPanelVisibility();
  };

  document.addEventListener("click", (event) => {
    if (!compactControlsOpen || !isControlStrip()) {
      return;
    }
    const target = event.target as Node | null;
    if (target && bar.contains(target)) {
      return;
    }
    // A popover the bar opened but hung from the body (the input mode flyout) is still the bar.
    if (target instanceof Element && target.closest("[data-control-bar-popover]")) {
      return;
    }
    setCompactControlsOpen(false);
  });

  // On window, so that a flyout open in the sheet (they listen on document) closes first.
  window.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented || topOpenDialog() || !compactControlsOpen || !isControlStrip()) {
      return;
    }
    // The key is spent: Settings, open under the sheet, waits for the next one.
    event.preventDefault();
    setCompactControlsOpen(false);
  });

  tabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const tabId = tab.dataset.controlBarTab;
      if (tabId) {
        activateControlBarTab(tabId);
      }
    });

    tab.addEventListener("keydown", (event) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") {
        return;
      }

      event.preventDefault();
      const direction = event.key === "ArrowRight" ? 1 : -1;
      // The one-line bar hides the Preset tab — arrowing onto it would move focus to
      // something the user cannot see.
      const visible = tabs.filter((candidate) => candidate.offsetParent !== null);
      const from = visible.indexOf(tab);
      if (visible.length < 2 || from === -1) {
        return;
      }
      const next = visible[(from + direction + visible.length) % visible.length];
      next.focus();
      const tabId = next.dataset.controlBarTab;
      if (tabId) {
        activateControlBarTab(tabId);
      }
    });
  });

  compactQuery.addEventListener("change", syncControlBarTabMode);
  window.addEventListener("densityChanged", syncControlStrip);
  window.addEventListener("controlStripChanged", syncControlBarTabMode);
  window.addEventListener(MODAL_PAGE_OPENED, () => setCompactControlsOpen(false));
  syncControlStrip();
  activateControlBarTab("preset");
}

export function applyUiViewState(state?: UiViewState): void {
  if (!state) {
    return;
  }
  mergeNavigationViewState(state);
  const next = getNavigationViewState();

  applyingViewState = true;
  // Before the panel: opening Tones starts the selected tab, and the one being restored
  // should be the one that starts.
  if (next.tonesTab) {
    requestTonesTab(next.tonesTab);
  }
  // The tuner is over the panel the view names: news of anything else in it leaves the tuner up.
  if (next.mainPanel && !(isTunerPanelOpen() && next.mainPanel === panelBeforeTuner)) {
    switchMainPanel(next.mainPanel);
  }
  if (isCompactStage(next.compactStage)) {
    applyCompactStage(next.compactStage);
  }
  if (isPlayViewMode(next.playView)) {
    applyPlayViewMode(next.playView, false);
  }
  if (next.presetTab) {
    activateTab(next.presetTab);
  }
  if (next.settings) {
    setSettingsViewStateSuppressed(true);
    if (next.settings.equipmentTab) {
      activateEquipmentTab(next.settings.equipmentTab);
    }
    setSettingsViewStateSuppressed(false);
  }
  applyingViewState = false;
}

/** A bar its button folds away, as the shared UI settings say: other UIs fold it too. */
function initBarCollapse(
  bar: HTMLElement | null,
  btn: HTMLElement | null,
  setting: "controlBarCollapsed" | "signalPathCollapsed",
  labels: { expand: string; collapse: string },
): void {
  if (!bar || !btn) return;

  const apply = () => {
    const collapsed = getCurrentUiSettings()[setting] === true;
    const label = collapsed ? labels.expand : labels.collapse;
    bar.classList.toggle("is-collapsed", collapsed);
    btn.setAttribute("aria-expanded", collapsed ? "false" : "true");
    btn.setAttribute("aria-label", label);
    btn.title = label;
  };

  apply();
  window.addEventListener("uiSettingsApplied", apply);
  btn.addEventListener("click", () => updateUiSettings({ [setting]: !bar.classList.contains("is-collapsed") }));
}

export function initControlBarCollapse(): void {
  initBarCollapse(
    document.querySelector<HTMLElement>(".control-bar"),
    document.getElementById("control-bar-collapse-btn"),
    "controlBarCollapsed",
    { expand: tr("app.expandControls"), collapse: tr("common.collapseControls") },
  );
}

export function initSignalPathCollapse(): void {
  initBarCollapse(
    document.getElementById("signal-path-bar"),
    document.getElementById("signal-path-collapse-btn"),
    "signalPathCollapsed",
    { expand: tr("app.expandSignalChain"), collapse: tr("app.collapseSignalChain") },
  );
}
