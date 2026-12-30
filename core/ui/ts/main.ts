// First, so that it runs before any other module: stand-ins for what iOS 12's WebKit lacks.
import "./legacyWebKit.js";
import { initializeControls, initializeAmpCabPowerControls, refreshEqModalVisualization } from "./controls.js";
import { initializeInputModeControls } from "./inputMode.js";
import { initializeOutputStatusReadout } from "./outputStatus.js";
import {
  initializePresetControls,
  initializePresets,
  initializeSaveAsButton,
  initializeSavePresetModal,
  initializePresetActionButtons,
  handleDroppedPresetPack,
  renderActivePreset,
  populatePresetDropdown,
  buildToneSharingPresetArchiveBlobs,
  requestPresetLibraryStartupData,
  requestSignalPathTest,
  applyPresetFromLibrary,
} from "./presets.js";
import { initializeDataLibraries } from "./dataLibraries.js";
import { buildImportSummaryMessage } from "./presets/archive.js";
import { importArchiveRemoteResources, prepareArchiveRemoteResourcesForPreview, readArchiveRemoteRefs } from "./presets/remoteArchiveResources.js";
import { initCompactMode, isCompact } from "./compactMode.js";
import { initStageZoom } from "./stageZoom.js";
import { initializeFooterFit } from "./footerFit.js";
import { initCompactStage } from "./compactStage.js";
import { installFetchLogger, renderLogEntries } from "./logging.js";
import { scheduleDSPPerformancePlotUpdate } from "./dspPerformancePlot.js";
import { handleIncomingMessage } from "./messages.js";
import { onFirstStateApplied } from "./messages/stateHandlers.js";
import { initializeTuner } from "./tuner.js";
import { initFxSelector, refreshFxSelector } from "./fxSelector.js";
import { themeSwitcher } from "./theme-switcher.js";
import { startUiSettingsTracking } from "./windowSettings.js";
import { renderFooterDemoAudio } from "./demoAudio.js";
import { initDensitySelect, initZoomControls, initUserInputCalibrationControls, requestInputLevelling } from "./settings.js";
import { initThemeFlyout } from "./themeFlyout.js";
import { initNativeEditorToggle } from "./settings/nativeEditor.js";
import { getAutoRecordState, postMessage, requestLooperState } from "./bridge.js";
import { initWindowChrome } from "./windowChrome.js";
import { initializeMetronome } from "./metronome.js";
import { initializeAutomationPanel, requestAutomationState } from "./automationPanel.js";
import { initializeMidiLearnMenu } from "./midiLearnMenu.js";
import { initializeToneBuilderPanel } from "./toneBuilder/panel.js";
import { initializeBlendEditorModal, initSignalPathResize, renderSignalPathBar, createNamIrGlobalFileDropHandler } from "./signalPath.js";
import { initBlendNodeReplacement } from "./signalPath/blendReplacement.js";
// Imported past the signalPath.ts facade on purpose: that file is at its pinned
// size ceiling (check:sizes), and history.ts is a new sibling rather than code
// split out of it, so there is no original module path to preserve.
import { initSignalChainHistory } from "./signalPath/history.js";
import { initResourceSlotDragHighlight } from "./signalPath/resourceFileDrag.js";
import { initializeCustomEffectDesignerModal } from "./customEffectDesigner.js";
import { initializeDialogModals } from "./dialogs.js";
import { initializeModalEscape, topOpenDialog } from "./modalEscape.js";
import { initializeModalFocus } from "./modalFocus.js";
import { MODAL_PAGE_OPENED, initializeModalPages } from "./modalPages.js";
import { initializeControlTips } from "./controlTips.js";
import { activateTab, closeTunerPanel, openTunerPanel, initCompactStageDestinations, initCompactStagePersistence, initializeControlBarTabs, initializeIconBarTabs, initAudioDeviceNotice, initSettingsClose, isNavigationShown, initializePlayFooterPadsToggle, initializeTabButtons, switchMainPanel, initControlBarCollapse, initSignalPathCollapse } from "./navigation.js";
import { initPageBars } from "./pageBar.js";
// Loaded for its registration: navigation opens the Tones panel through tonesPanelLink.ts.
import "./tonesPanel.js";
import { handleDroppedRiffAudioFiles, initializeRiffLibraryPanel } from "./riffLibrary.js";
import { showPresetsNamed } from "./presets/showNamed.js";
import { setShowPresetsNamed } from "./resourceBrowser/rowActions.js";
import { initializePracticeToolPanel, setPracticeToolPresetRecaller } from "./practiceTool.js";
import { initializeGlobalFileDrop, registerGlobalFileDropHandler } from "./fileDrop.js";
import { initMultiRigTab } from "./multiPresetMixer.js";
import { applyBuildFlags } from "./buildFlags.js";
import { FEATURE_FLAGS_CHANGED_EVENT } from "./featureFlags.js";
import { initializePerformancePads } from "./performancePads.js";
import { initializeLooper } from "./looper.js";
import { initializeSetlistPadPresetDrop } from "./setlistPadDrop.js";
import { configureToneSharingHostActions } from "./toneSharingPanel/hostActions.js";
import { tr } from "./i18n.js";
const eqModal = document.getElementById("eq-modal");
const eqModalCloseBtn = document.getElementById("eq-modal-close");

function openEqModal(): void {
  if (!eqModal) return;
  eqModal.style.display = "flex";
  refreshEqModalVisualization();
  requestAnimationFrame(() => refreshEqModalVisualization());
}

function closeEqModal(): void {
  if (!eqModal) return;
  eqModal.style.display = "none";
}

function describeError(error: unknown): string {
  if (error instanceof Error) {
    return `${error.name}: ${error.message}`;
  }
  if (typeof error === "string") {
    return error;
  }
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

// A failed boot says so over whatever of the UI got drawn (css/base.css #bootstrap-error),
// rather than leaving a half-built page with nothing said. Made here rather than living in
// the markup, so the success path never carries it.
function showBootstrapError(details: string): void {
  let panel = document.getElementById("bootstrap-error");
  if (!panel) {
    panel = document.createElement("div");
    panel.id = "bootstrap-error";
    panel.setAttribute("role", "alert");

    const title = document.createElement("p");
    title.className = "bootstrap-error-title";
    title.textContent = tr("app.startupFailed");
    panel.appendChild(title);

    const detail = document.createElement("p");
    detail.className = "bootstrap-error-detail";
    panel.appendChild(detail);

    document.body.appendChild(panel);
  }

  const detailNode = panel.querySelector(".bootstrap-error-detail");
  if (detailNode) detailNode.textContent = details;
}

function reportBootstrapFailure(source: string, error: unknown): void {
  const details = describeError(error);
  console.error(`[JS] UI bootstrap failure (${source}):`, error);
  showBootstrapError(details);
  postMessage({ type: "uiBootstrapError", source, details });
}

function initFooterActionsPopup(): void {
  const footer = document.querySelector<HTMLElement>(".footer-bar");
  const toggle = document.getElementById("footer-actions-toggle") as HTMLButtonElement | null;
  const panel = document.getElementById("footer-actions-panel");
  if (!footer || !toggle || !panel || toggle.dataset.bound === "true") {
    return;
  }

  toggle.dataset.bound = "true";
  const compactQuery = window.matchMedia("(max-width: 680px)");
  /*
    The overflow popover follows the compact shell, and also the old width query
    so that pinning Full on a narrow window still gets the layout that query
    styles. Density alone is not enough: the two can disagree, and the JS has to
    match whichever CSS is actually applied.
  */
  const isFooterCompact = () => isCompact() || compactQuery.matches;

  const setOpen = (open: boolean) => {
    footer.classList.toggle("footer-actions-open", open);
    toggle.setAttribute("aria-expanded", open ? "true" : "false");
    panel.setAttribute("aria-hidden", isFooterCompact() && !open ? "true" : "false");
  };

  const syncMode = () => {
    if (!isFooterCompact()) {
      setOpen(false);
      panel.setAttribute("aria-hidden", "false");
      return;
    }
    setOpen(false);
  };

  toggle.addEventListener("click", () => {
    setOpen(!footer.classList.contains("footer-actions-open"));
  });

  document.addEventListener("click", (event) => {
    if (!isFooterCompact() || !footer.classList.contains("footer-actions-open")) {
      return;
    }
    const target = event.target as Node | null;
    if (target && footer.contains(target)) {
      return;
    }
    // A flyout the footer opened but hung from the body (the theme flyout) is still the footer.
    if (target instanceof Element && target.closest("[data-footer-popover]")) {
      return;
    }
    setOpen(false);
  });

  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented || topOpenDialog() || !footer.classList.contains("footer-actions-open")) {
      return;
    }
    setOpen(false);
    if (isFooterCompact()) {
      toggle.focus();
    }
    event.preventDefault();
    event.stopPropagation();
  });

  compactQuery.addEventListener("change", syncMode);
  window.addEventListener("densityChanged", syncMode);
  window.addEventListener(MODAL_PAGE_OPENED, () => {
    if (isFooterCompact()) setOpen(false);
  });
  syncMode();
  // At compact density the bar takes what fits of the sheet's tools, by priority.
  initializeFooterFit(isCompact);
}


async function bootstrap(): Promise<void> {
  // Start fetching static data JSON in parallel with synchronous DOM wiring.
  void initializeDataLibraries();

  configureToneSharingHostActions({
    buildImportSummaryMessage,
    buildToneSharingPresetArchiveBlobs,
    importArchiveRemoteResources,
    populatePresetDropdown,
    prepareArchiveRemoteResourcesForPreview,
    readArchiveRemoteRefs,
    renderActivePreset,
    switchMainPanel,
  });

  // Before anything measures or lays out: the pre-paint script in
  // index.template.html has already set a density from the raw viewport, and this
  // takes ownership of it so zoom and the stored preference are accounted for.
  initCompactMode();

  installFetchLogger();
  renderLogEntries();

  applyBuildFlags();

  initializeTabButtons();
  initializeControlBarTabs();
  initStageZoom();
  initCompactStage();
  initCompactStagePersistence();
  initCompactStageDestinations();
  initControlBarCollapse();
  initSignalPathCollapse();

  // Ensure listeners for icon bar tabs (Play/Tones/Jam/Settings) are attached early
  initializeIconBarTabs({ onEq: openEqModal });
  initSettingsClose();
  initAudioDeviceNotice();

  // Force initial main panel visibility via legacy logic (adds .active)
  switchMainPanel('visualizer');

  // Ensure signal visualisation shows its (placeholder) content early
  try { renderSignalPathBar(); } catch {}
  try { initSignalPathResize(); } catch {}

  // Initialize theme switcher
  void themeSwitcher; // Ensure the singleton is constructed
  console.log("[JS] Theme switcher initialized:", themeSwitcher.getCurrentTheme());
  initThemeFlyout();
  // The flyout's App UI choice; Settings binds only when it is first opened.
  initNativeEditorToggle();
  initZoomControls();
  initDensitySelect();
  initPageBars();
  
  // Add theme switcher UI to icon bar

  activateTab("details");
  initializeControls();
  initializeInputModeControls();
  initializeOutputStatusReadout();
  initializeAmpCabPowerControls();
  initializePresetControls();
  initializeDialogModals();
  initializeModalEscape();
  initializeModalPages(isNavigationShown);
  initializeModalFocus();
  initializeControlTips();
  initializeSavePresetModal();
  initializeSaveAsButton();
  initializePresetActionButtons();
  initializeTuner({ open: openTunerPanel, close: closeTunerPanel });
  initializeMetronome();
  initializeAutomationPanel();
  initializeMidiLearnMenu();
  initializeToneBuilderPanel();
  initializeRiffLibraryPanel();
  // A Practice Tool project can carry the preset that was selected when it was
  // saved. The preset library can't be reached from the Practice Tool directly
  // (presets -> navigation -> jam -> practiceTool would close the loop), so
  // the loader is handed in from here.
  setShowPresetsNamed(showPresetsNamed);
  setPracticeToolPresetRecaller(applyPresetFromLibrary);
  initializePracticeToolPanel();
  registerGlobalFileDropHandler({
    id: "preset-pack-drop",
    priority: 200,
    handle: (files) => handleDroppedPresetPack(files),
  });
  registerGlobalFileDropHandler({
    id: "riff-audio-drop",
    priority: 100,
    handle: (files) => handleDroppedRiffAudioFiles(files),
  });
  registerGlobalFileDropHandler({
    id: "nam-ir-resource-drop",
    priority: 150,
    handle: createNamIrGlobalFileDropHandler(),
  });
  initializeGlobalFileDrop();
  initResourceSlotDragHighlight();
  initMultiRigTab();
  initializeCustomEffectDesignerModal();
  if (eqModalCloseBtn) {
    eqModalCloseBtn.addEventListener("click", closeEqModal);
  }
  if (eqModal) {
    eqModal.addEventListener("mousedown", (event) => {
      if (event.target === eqModal) {
        closeEqModal();
      }
    });
  }
  initializeBlendEditorModal();
  initBlendNodeReplacement();
  initFxSelector();
  startUiSettingsTracking();
  // Re-apply after settings tracking starts so host-restored height is respected.
  try { initSignalPathResize(); } catch {}
  initUserInputCalibrationControls();
  document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => {
    refreshFxSelector();
    renderActivePreset();
  });

  // Initialize footer demo audio controls
  renderFooterDemoAudio();
  initFooterActionsPopup();
  initializePlayFooterPadsToggle();
  initializePerformancePads();
  initializeLooper();
  initializeSetlistPadPresetDrop();
  // Signal-chain undo/redo + A/B. Bound after the footer exists and before the
  // first preset lands, so the initial chain seeds the stacks.
  initSignalChainHistory();

  renderActivePreset();
  await initializePresets();

  window.IPlugReceiveData = (message: string) => {
    //console.log("[JS] IPlugReceiveData called with:", message.substring(0, 100));
    handleIncomingMessage(message);
  };
  console.log("[JS] IPlugReceiveData registered on window");

  initWindowChrome();

  // Tier-2 startup data: deferred until after the first `state` paints the signal chain
  // so preset/library queries never delay the initial chain view.
  onFirstStateApplied(() => {
    const dispatchDeferred = () => {
      requestPresetLibraryStartupData();
      requestLooperState();
      getAutoRecordState();
      requestAutomationState();
      requestInputLevelling();
    };
    if (typeof requestAnimationFrame === "function") {
      requestAnimationFrame(() => setTimeout(dispatchDeferred, 0));
    } else {
      setTimeout(dispatchDeferred, 0);
    }
  });

  // Tier-1 startup: uiReady triggers a synchronous full state broadcast from the engine.
  postMessage({ type: "uiReady" });
  postMessage({ type: "uiVisibility", visible: !document.hidden });

  document.addEventListener("visibilitychange", () => {
    postMessage({ type: "uiVisibility", visible: !document.hidden });
  });

  // Intercept all https:// link clicks and open them in the system browser
  // instead of navigating the WebView.
  document.addEventListener("click", (event) => {
    const anchor = (event.target as Element | null)?.closest("a");
    if (!anchor) return;
    const href = anchor.getAttribute("href") ?? "";
    if (href.startsWith("https://") || href.startsWith("http://")) {
      event.preventDefault();
      postMessage({ type: "openUrl", url: href });
    }
  }, true);

  window.addEventListener("focus", () => {
    postMessage({ type: "uiVisibility", visible: true });
  });

  window.addEventListener("resize", () => {
    scheduleDSPPerformancePlotUpdate();
  });

  window.addEventListener("themeChanged", () => {
    refreshEqModalVisualization();
    scheduleDSPPerformancePlotUpdate();
  });

  const signalTestButton = document.getElementById("run-signal-test");
  if (signalTestButton) {
    signalTestButton.addEventListener("click", requestSignalPathTest);
  }

  // Booted: what the smoke test (tools/agent-ui-debug/smoke-test.mjs) waits for.
  document.documentElement.dataset.uiReady = "true";
}

let bootstrapSettled = false;
let bootstrapFailureReported = false;

const reportBootstrapFailureOnce = (source: string, error: unknown): void => {
  if (bootstrapFailureReported) return;
  bootstrapFailureReported = true;
  reportBootstrapFailure(source, error);
};

window.addEventListener("error", (event) => {
  if (bootstrapSettled) return;
  reportBootstrapFailureOnce("window.error", event.error ?? event.message);
});

window.addEventListener("unhandledrejection", (event) => {
  if (bootstrapSettled) return;
  reportBootstrapFailureOnce("unhandledrejection", event.reason);
});

bootstrap()
  .then(() => {
    bootstrapSettled = true;
  })
  .catch((error) => {
    reportBootstrapFailureOnce("bootstrap", error);
    bootstrapSettled = true;
  });
