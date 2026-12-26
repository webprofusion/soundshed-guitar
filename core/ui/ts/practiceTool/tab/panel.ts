/**
 * The tab section of the Practice Tool: its toolbar, the sync bar, the drop
 * zone and the T shortcut. The session rules are session.ts's; this is only
 * the DOM.
 */

import { updateAppSetting } from "../../appSettingsStore.js";
import { browsePracticeToolTab, importPracticeToolTabData } from "../../bridge.js";
import { topOpenModal } from "../../modalEscape.js";
import { showNotification } from "../../notifications.js";
import { uiState } from "../../state.js";
import { arrayBufferToBase64, escapeHtml } from "../../utils.js";
import {
  chooseReferenceKind,
  closeTab,
  getActiveReference,
  getScoreTitle,
  getSyncTarget,
  getTabError,
  getTrackNames,
  isTabLoading,
  onScoreParsed,
  onScoreTimingReady,
  onTabError,
  requestTabRender,
  selectTrack,
  setSyncTarget,
  setTabRenderer,
  setVideoHost,
  updateSyncPoints,
  useYouTubeVideo,
} from "./session.js";
import {
  describeTarget,
  findSyncPoint,
  formatSyncTime,
  nextBarTarget,
  removeSyncPoint,
  setSyncPoint,
  shiftSyncPoints,
  stepTarget,
  targetAt,
} from "./syncPoints.js";
import { getReferenceKind, getTabBinding, getYouTubeReference, onTabStateChange } from "./tabState.js";
import {
  getNotePositions,
  getPlaybackOrder,
  getTargetAtCursor,
  hasScore,
  mountTabView,
  refreshTabPosition,
  setStaveChoice,
  setSyncEditing,
  type StaveChoice,
} from "./tabView.js";
import { parseYouTubeStartSeconds, parseYouTubeVideoId } from "./youtubeUrl.js";
import { AppSetting } from "../../generated/appConfig.js";
import { tr } from "../../i18n.js";

const STAVES_SETTING_KEY = AppSetting.practiceToolTabStaves;
const SHIFT_STEP_MS = 10;
/** The waveform is too coarse to put the audio on one note; these steps are not. */
const AUDIO_STEP_MS = 20;
const TAB_FILE_EXTENSIONS = [".gp", ".gpx", ".gp3", ".gp4", ".gp5", ".gp7", ".musicxml", ".mxl", ".xml", ".capx", ".atex", ".alphatex"];

let syncEditing = false;

function byId<T extends HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

/** The tab section is on screen: the Jam panel, on its Practice Tool section,
 * and on the Tablature sub-tab. */
export function isTabSectionVisible(): boolean {
  if (!document.getElementById("panel-jam")?.classList.contains("active")) {
    return false;
  }
  const section = document.getElementById("jam-section-panel-practice-tool");
  if (!section || section.hidden) {
    return false;
  }
  const tabPanel = document.getElementById("practice-tool-tabpanel-tab");
  return !tabPanel || !tabPanel.hidden;
}

function storedStaveChoice(): StaveChoice {
  const stored = uiState.appSettings?.[STAVES_SETTING_KEY];
  return stored === "scoretab" || stored === "score" ? stored : "tab";
}

function hintText(): string {
  const error = getTabError();
  if (error) {
    return error;
  }
  const binding = getTabBinding();
  const reference = getActiveReference();
  const referenceName = getReferenceKind() === "youtube" ? tr("practice.theVideo") : tr("practice.theBackingTrack");
  if (!binding) {
    return tr("practice.openOrDropAGuitar");
  }
  if (isTabLoading() || !hasScore()) {
    return tr("practice.opening", { fileName: binding.fileName });
  }
  if (!reference?.isAvailable()) {
    return getReferenceKind() === "youtube"
      ? tr("practice.pasteAYoutubeLinkAnd")
      : tr("practice.loadABackingTrackToPlay");
  }
  if (syncEditing) {
    const target = getSyncTarget();
    return target
      ? tr("practice.playAndPressTOr", { referenceName, target: describeTarget(target, tr) })
      : tr("practice.clickTheBarToSync");
  }
  return binding.syncPoints.length
    ? tr("practice.theCursorFollowsClickA", { referenceName })
    : tr("practice.notSyncedYetTheCursor", { referenceName });
}

function renderToolbar(): void {
  const binding = getTabBinding();
  const kind = getReferenceKind();
  const trackSelect = byId<HTMLSelectElement>("practice-tool-tab-track");
  const staves = byId<HTMLSelectElement>("practice-tool-tab-staves");
  const referenceSelect = byId<HTMLSelectElement>("practice-tool-tab-reference");
  const urlInput = byId<HTMLInputElement>("practice-tool-tab-youtube-url");
  const loadVideo = byId<HTMLButtonElement>("practice-tool-tab-youtube-load");
  const syncToggle = byId<HTMLButtonElement>("practice-tool-tab-sync-toggle");
  const closeButton = byId<HTMLButtonElement>("practice-tool-tab-close");
  const names = getTrackNames();

  if (trackSelect) {
    trackSelect.hidden = !binding || names.length < 2;
    const signature = names.join("\u0000");
    if (trackSelect.dataset.signature !== signature) {
      trackSelect.dataset.signature = signature;
      trackSelect.innerHTML = names.map((name, index) => `<option value="${index}">${escapeHtml(name)}</option>`).join("");
    }
    trackSelect.value = String(binding?.trackIndex ?? 0);
  }
  if (staves) {
    staves.hidden = !binding;
    staves.value = storedStaveChoice();
  }
  if (referenceSelect) {
    referenceSelect.value = kind;
  }
  if (urlInput && loadVideo) {
    urlInput.hidden = kind !== "youtube";
    loadVideo.hidden = kind !== "youtube";
    const video = getYouTubeReference();
    const nextVideoId = video?.videoId ?? "";
    if (document.activeElement !== urlInput && urlInput.dataset.syncedVideoId !== nextVideoId) {
      urlInput.dataset.syncedVideoId = nextVideoId;
      urlInput.value = nextVideoId ? `https://youtu.be/${nextVideoId}` : "";
    }
  }
  if (syncToggle) {
    syncToggle.disabled = !binding || !hasScore();
    syncToggle.setAttribute("aria-pressed", String(syncEditing));
    syncToggle.classList.toggle("is-active", syncEditing);
  }
  if (closeButton) {
    closeButton.hidden = !binding;
  }
}

function renderSyncBar(): void {
  const bar = byId<HTMLElement>("practice-tool-tab-sync-bar");
  if (!bar) {
    return;
  }
  bar.hidden = !syncEditing;
  if (!syncEditing) {
    return;
  }
  const binding = getTabBinding();
  const target = getSyncTarget();
  const points = binding?.syncPoints ?? [];
  const available = Boolean(getActiveReference()?.isAvailable());
  const setButton = byId<HTMLButtonElement>("practice-tool-tab-sync-set");
  if (setButton) {
    setButton.disabled = !target || !available;
    setButton.textContent = target ? tr("practice.syncTargetHere", { target: describeTarget(target, tr) }) : tr("practice.syncHere");
  }
  const onTarget = target ? findSyncPoint(points, target) : null;
  for (const id of ["practice-tool-tab-sync-prev", "practice-tool-tab-sync-next"]) {
    const button = byId<HTMLButtonElement>(id);
    if (button) {
      button.disabled = !target;
    }
  }
  for (const id of ["practice-tool-tab-audio-back", "practice-tool-tab-audio-forward"]) {
    const button = byId<HTMLButtonElement>(id);
    if (button) {
      button.disabled = !available;
    }
  }
  const removeButton = byId<HTMLButtonElement>("practice-tool-tab-sync-remove");
  if (removeButton) {
    removeButton.disabled = !onTarget;
  }
  for (const id of ["practice-tool-tab-sync-earlier", "practice-tool-tab-sync-later", "practice-tool-tab-sync-clear"]) {
    const button = byId<HTMLButtonElement>(id);
    if (button) {
      button.disabled = points.length === 0;
    }
  }
  const status = byId<HTMLElement>("practice-tool-tab-sync-status");
  if (status) {
    status.textContent = tr("practice.syncPointsSet", {
      count: points.length,
      onTargetPoint: target && onTarget
        ? tr("practice.at", { target: describeTarget(target, tr), millisecondOffset: formatSyncTime(onTarget.millisecondOffset) })
        : "",
    });
  }
}

function renderStage(): void {
  const binding = getTabBinding();
  const viewport = byId<HTMLElement>("practice-tool-tab-viewport");
  const video = byId<HTMLElement>("practice-tool-tab-video");
  if (viewport) {
    viewport.hidden = !binding;
    viewport.setAttribute("aria-label", getScoreTitle() || binding?.fileName || tr("common.tablature"));
  }
  if (video) {
    video.hidden = getReferenceKind() !== "youtube" || !getYouTubeReference();
  }
  const hint = byId<HTMLElement>("practice-tool-tab-hint");
  if (hint) {
    hint.textContent = hintText();
    hint.classList.toggle("is-error", Boolean(getTabError()));
  }
}

export function renderPracticeToolTab(): void {
  renderToolbar();
  renderSyncBar();
  renderStage();
  const tabDot = byId<HTMLElement>("practice-tool-tab-badge-tab");
  if (tabDot) {
    tabDot.hidden = !(getTabBinding() || getYouTubeReference());
  }
  if (isTabSectionVisible()) {
    refreshTabPosition();
  }
}

function setSyncEditingOn(on: boolean): void {
  syncEditing = on && Boolean(getTabBinding()) && hasScore();
  setSyncEditing(syncEditing);
  // The first target is the first bar while nothing is synced (a first tap is
  // almost always the song's first downbeat, wherever the track was left), and
  // the note under the cursor once something is.
  const start = getPlaybackOrder()[0];
  const first = getTabBinding()?.syncPoints.length || !start ? getTargetAtCursor() : targetAt(start, 0, getNotePositions());
  setSyncTarget(syncEditing ? getSyncTarget() ?? first : null);
}

/**
 * Puts the target note at the reference's time now. While it plays, that is a
 * tap along to the bars, so the target moves on to the next one; while it is
 * paused the note was placed by hand, and stays so its time can be read.
 */
function syncTargetHere(eventTimeStamp?: number): void {
  const binding = getTabBinding();
  const target = getSyncTarget();
  const reference = getActiveReference();
  if (!binding || !target || !reference?.isAvailable()) {
    return;
  }
  let ms = reference.positionMs();
  // A key press is handled a moment after it happened; take the time it happened.
  if (eventTimeStamp !== undefined && reference.isPlaying()) {
    const lagMs = Math.max(0, Math.min(250, performance.now() - eventTimeStamp));
    ms -= lagMs * (uiState.practiceTool?.speed && getReferenceKind() === "track" ? uiState.practiceTool.speed : 1);
  }
  const order = getPlaybackOrder();
  updateSyncPoints(setSyncPoint(order, binding.syncPoints, target, ms));
  if (reference.isPlaying()) {
    setSyncTarget(nextBarTarget(order, target, getNotePositions()));
  }
}

function loadVideoFromInput(): void {
  const input = byId<HTMLInputElement>("practice-tool-tab-youtube-url");
  const text = input?.value ?? "";
  const videoId = parseYouTubeVideoId(text);
  if (!videoId) {
    showNotification(tr("practice.notAYoutubeLink"), tr("practice.pasteALinkToA"));
    input?.focus();
    return;
  }
  useYouTubeVideo(videoId, parseYouTubeStartSeconds(text));
}

function isTabFile(name: string): boolean {
  const lower = name.trim().toLowerCase();
  return TAB_FILE_EXTENSIONS.some((ext) => lower.endsWith(ext));
}

function bindDropZone(section: HTMLElement): void {
  section.addEventListener("dragover", (event) => {
    const types = event.dataTransfer?.types;
    if (types && Array.from(types).includes("Files")) {
      event.preventDefault();
      section.classList.add("is-drag-over");
    }
  });
  section.addEventListener("dragleave", () => section.classList.remove("is-drag-over"));
  section.addEventListener("drop", (event) => {
    section.classList.remove("is-drag-over");
    const file = event.dataTransfer?.files?.[0];
    if (!file) {
      return;
    }
    event.preventDefault();
    if (!isTabFile(file.name)) {
      showNotification(tr("practice.notATabFile"), tr("practice.dropAGuitarProGp"));
      return;
    }
    void file.arrayBuffer()
      .then((buffer) => importPracticeToolTabData(file.name, arrayBufferToBase64(buffer)))
      .catch((error: unknown) => showNotification(tr("practice.unableToReadDroppedFile"), error instanceof Error ? error.message : String(error)));
  });
}

function isTypingTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  return Boolean(element && (element.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(element.tagName)));
}

function bindActions(): void {
  byId("practice-tool-tab-open")?.addEventListener("click", () => browsePracticeToolTab());
  byId("practice-tool-tab-close")?.addEventListener("click", () => {
    setSyncEditingOn(false);
    closeTab();
  });
  byId<HTMLSelectElement>("practice-tool-tab-track")?.addEventListener("change", (event) => {
    selectTrack(Number((event.target as HTMLSelectElement).value) || 0);
  });
  byId<HTMLSelectElement>("practice-tool-tab-staves")?.addEventListener("change", (event) => {
    const value = (event.target as HTMLSelectElement).value as StaveChoice;
    updateAppSetting(STAVES_SETTING_KEY, value);
    setStaveChoice(value);
  });
  byId<HTMLSelectElement>("practice-tool-tab-reference")?.addEventListener("change", (event) => {
    chooseReferenceKind((event.target as HTMLSelectElement).value === "youtube" ? "youtube" : "track");
    if (getReferenceKind() === "youtube" && !getYouTubeReference()) {
      byId<HTMLInputElement>("practice-tool-tab-youtube-url")?.focus();
    }
  });
  byId("practice-tool-tab-youtube-load")?.addEventListener("click", loadVideoFromInput);
  byId<HTMLInputElement>("practice-tool-tab-youtube-url")?.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      loadVideoFromInput();
    }
  });
  byId("practice-tool-tab-sync-toggle")?.addEventListener("click", () => setSyncEditingOn(!syncEditing));
  byId("practice-tool-tab-sync-set")?.addEventListener("click", () => syncTargetHere());
  byId("practice-tool-tab-sync-remove")?.addEventListener("click", () => {
    const binding = getTabBinding();
    const target = getSyncTarget();
    if (binding && target) {
      updateSyncPoints(removeSyncPoint(binding.syncPoints, target));
    }
  });
  const step = (direction: -1 | 1) => {
    const target = getSyncTarget();
    if (target) {
      setSyncTarget(stepTarget(getPlaybackOrder(), target, direction, getNotePositions()));
    }
  };
  byId("practice-tool-tab-sync-prev")?.addEventListener("click", () => step(-1));
  byId("practice-tool-tab-sync-next")?.addEventListener("click", () => step(1));
  const stepAudio = (delta: number) => {
    const reference = getActiveReference();
    if (reference?.isAvailable()) {
      reference.seekMs(Math.min(reference.durationMs(), Math.max(0, reference.positionMs() + delta)));
    }
  };
  byId("practice-tool-tab-audio-back")?.addEventListener("click", () => stepAudio(-AUDIO_STEP_MS));
  byId("practice-tool-tab-audio-forward")?.addEventListener("click", () => stepAudio(AUDIO_STEP_MS));
  const shift = (delta: number) => {
    const binding = getTabBinding();
    if (binding?.syncPoints.length) {
      updateSyncPoints(shiftSyncPoints(binding.syncPoints, delta));
    }
  };
  byId("practice-tool-tab-sync-earlier")?.addEventListener("click", () => shift(-SHIFT_STEP_MS));
  byId("practice-tool-tab-sync-later")?.addEventListener("click", () => shift(SHIFT_STEP_MS));
  byId("practice-tool-tab-sync-clear")?.addEventListener("click", () => updateSyncPoints([]));

  document.addEventListener("keydown", (event) => {
    if (!syncEditing || event.repeat || event.ctrlKey || event.metaKey || event.altKey || topOpenModal()) {
      return;
    }
    if ((event.key === "t" || event.key === "T") && !isTypingTarget(event.target) && isTabSectionVisible()) {
      event.preventDefault();
      syncTargetHere(event.timeStamp);
    }
  });
}

export function initializePracticeToolTab(): void {
  const section = byId<HTMLElement>("practice-tool-tab-section");
  const surface = byId<HTMLElement>("practice-tool-tab-surface");
  const video = byId<HTMLElement>("practice-tool-tab-video");
  if (!section || !surface || !video || section.dataset.bound === "true") {
    return;
  }
  section.dataset.bound = "true";
  setVideoHost(video);
  setStaveChoice(storedStaveChoice());
  setTabRenderer(renderPracticeToolTab);
  mountTabView(surface, {
    onScoreLoaded: onScoreParsed,
    onTimingReady: () => {
      onScoreTimingReady();
      if (syncEditing) {
        setSyncEditingOn(true); // another score: the note chosen in the last one is gone
      }
    },
    onRendered: () => undefined,
    onError: (message) => onTabError(message),
    onNotePicked: (target) => setSyncTarget(target),
  }, isTabSectionVisible);
  onTabStateChange(() => requestTabRender());
  bindDropZone(section);
  bindActions();
  renderPracticeToolTab();
}
