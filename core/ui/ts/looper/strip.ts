/**
 * The looper strip's markup: the transport, the summary waveform and readout, the record modes and
 * the options, and (when open) the layers panel. renderLooperStrip() redraws it whole when what it
 * shows changes shape; updateLooperStrip() moves the playhead, the time and the bar in place, which
 * is all that changes while the loop runs.
 */

import { uiState } from "../state.js";
import { escapeHtml } from "../utils.js";
import { SHARED_LOOPER_LIMITS } from "../generated/uiShared.js";
import { renderLooperLayers, updateLooperLayerControls } from "./layers.js";
import {
  getLivePeaks,
  getLooperLayers,
  getLooperProjects,
  getLooperStatus,
  getLayerPeaks,
  isLooperLayersOpen,
  mainButtonLabel,
  type LooperStatus,
} from "./state.js";
import { drawLooperWaveform } from "./waveform.js";
import { uiIcon } from "../uiIcon.js";
import { tr, trHtml } from "../i18n.js";

const STATE_LABELS: Record<string, string> = {
  empty: tr("common.ready"),
  countIn: tr("common.countIn"),
  armed: tr("looper.playToStart"),
  recording: tr("looper.recording"),
  playing: tr("common.playing2"),
  overdubArmed: tr("looper.playToOverdub"),
  overdubbing: tr("looper.overdubbing"),
  stopped: tr("common.stopped"),
};

/** What the looper is doing: a riff being added, unless a take is in progress, else its state. */
function statusText(status: LooperStatus): string {
  const taking = ["countIn", "armed", "recording", "overdubArmed", "overdubbing"].includes(status.state);
  return status.addingRiffProgress !== undefined && !taking
    ? tr("looper.addingRiff", { progress: Math.round(status.addingRiffProgress * 100) })
    : STATE_LABELS[status.state] ?? status.state;
}

function formatTime(seconds: number): string {
  const safe = Math.max(0, seconds);
  const minutes = Math.floor(safe / 60);
  const rest = safe - minutes * 60;
  return `${minutes}:${rest.toFixed(1).padStart(4, "0")}`;
}

function segment(key: string, value: string, label: string, current: string): string {
  const on = value === current;
  return `<button type="button" class="looper-segment${on ? " is-on" : ""}" data-looper-set="${escapeHtml(key)}" data-value="${escapeHtml(value)}" aria-pressed="${on}">${label}</button>`;
}

function command(name: string, label: string, title: string, disabled = false): string {
  const attrs = `type="button" data-looper-command="${escapeHtml(name)}" title="${escapeHtml(title)}" aria-label="${escapeHtml(title)}"`;
  return `<button class="looper-btn looper-${escapeHtml(name)}-btn" ${attrs}${disabled ? " disabled" : ""}>${label}</button>`;
}

function option(value: number | string, label: string, current: number | string): string {
  return `<option value="${escapeHtml(value)}"${String(value) === String(current) ? " selected" : ""}>${label}</option>`;
}

function renderOptions(status: LooperStatus): string {
  const s = status.settings;
  const countIn = [0, 1, 2].map((n) => option(n, n === 0 ? tr("common.none") : tr("looper.bars", { count: n }), s.countInBars)).join("");
  const limits = SHARED_LOOPER_LIMITS;
  const maxSeconds = limits.maxSecondsOptions.map((n) => option(n, `${n} s`, s.maxSeconds)).join("");
  const budgetOptions = limits.memoryBudgetOptions.map((n) => option(n, tr("common.mb", { bytes: n }), s.memoryBudgetMb)).join("");
  const after = option("play", tr("common.play"), s.afterRecord) + option("overdub", tr("looper.overdub"), s.afterRecord);
  const click = `<input type="checkbox" data-looper-option="clickWhileRecording"${s.clickWhileRecording ? " checked" : ""} />`;
  const level = `<input type="range" min="0" max="2" step="0.01" value="${s.level}" data-looper-option="level" title="${trHtml("looper.doubleClickToResetTo")}" /><span class="looper-opt-val" data-looper-option-val="level">${Math.round(s.level * 100)}%</span>`;
  const threshold = `<input type="range" min="${limits.armThresholdMin}" max="${limits.armThresholdMax}" step="1" value="${s.armThresholdDb}" data-looper-option="armThresholdDb" title="${trHtml("looper.doubleClickToResetToDb", { value: limits.armThresholdDefault })}" /><span class="looper-opt-val" data-looper-option-val="armThresholdDb">${Math.round(s.armThresholdDb)} dB</span>`;
  const align = `<input type="number" min="${limits.alignOffsetMin}" max="${limits.alignOffsetMax}" step="1" value="${s.alignOffsetMs}" data-looper-option="alignOffsetMs" />`;
  return `
    <details class="looper-options">
      <summary title="${trHtml("looper.looperOptions")}">${trHtml("common.options")}</summary>
      <div class="looper-options-body">
        <label>${trHtml("looper.loopLevel")} <span class="looper-opt-range">${level}</span></label>
        <label>${trHtml("common.countIn")} <select data-looper-option="countInBars">${countIn}</select></label>
        <label>${trHtml("looper.clickWhileRecording", { click })}</label>
        <label>${trHtml("looper.afterABarsTake")} <select data-looper-option="afterRecord">${after}</select></label>
        <label>${trHtml("looper.armThreshold")} <span class="looper-opt-range">${threshold}</span></label>
        <label>${trHtml("looper.longestLoop")} <select data-looper-option="maxSeconds">${maxSeconds}</select></label>
        <label>${trHtml("looper.memoryLimit")} <select data-looper-option="memoryBudgetMb">${budgetOptions}</select></label>
        <label>${trHtml("looper.timingOffsetMs", { align })}</label>
        <span class="looper-memory">${trHtml("looper.mbInUse", { memoryMb: status.memoryMb.toFixed(0), memoryBudgetMb: s.memoryBudgetMb })}</span>
      </div>
    </details>`;
}

function renderModes(status: LooperStatus): string {
  const s = status.settings;
  const bars = s.length === "bars"
    ? `<span class="looper-bars-stepper">
         <button type="button" class="looper-step" data-looper-bars="-1" aria-label="${trHtml("looper.fewerBars")}">−</button>
         <span class="looper-bars-value">${trHtml("looper.bars", { count: s.bars })}</span>
         <button type="button" class="looper-step" data-looper-bars="1" aria-label="${trHtml("looper.moreBars")}">+</button>
       </span>`
    : "";
  const tempo = status.tempoBpm ?? null;
  const lock = status.tempoLocked ? " is-locked" : "";
  const tempoTitle = status.tempoLocked ? trHtml("looper.tempoLockedToTheLoop") : trHtml("looper.openTheMetronome");
  const clickTitle = tr("looper.theMetronomeAsTheLoops");
  const click = `<button type="button" class="looper-click-toggle${status.click ? " is-on" : ""}" data-looper-click aria-pressed="${status.click}" title="${escapeHtml(clickTitle)}">${trHtml("common.click")}</button>`;
  return `
    <div class="looper-modes">
      <span class="looper-segmented" role="group" aria-label="${trHtml("common.start")}">${segment("start", "press", tr("looper.press"), s.start)}${segment("start", "armed", tr("looper.armed"), s.start)}</span>
      <span class="looper-segmented" role="group" aria-label="${trHtml("common.length")}">${segment("length", "free", tr("looper.free"), s.length)}${segment("length", "bars", tr("looper.bars2"), s.length)}</span>
      ${bars}
      ${click}
      <button type="button" class="looper-tempo-chip${lock}" data-looper-tempo title="${tempoTitle}">${tempo ? trHtml("common.bpm", { tempo: tempo.toFixed(0) }) : trHtml("common.tempo")}</button>
      ${renderOptions(status)}
    </div>`;
}

function renderExport(status: LooperStatus): string {
  const times = SHARED_LOOPER_LIMITS.exportRepeats;
  const button = (as: string, repeats: number, label: string, title: string): string =>
    `<button type="button" class="looper-export-btn" data-looper-export="${escapeHtml(as)}" data-repeats="${repeats}" title="${escapeHtml(title)}"${status.layerCount === 0 ? " disabled" : ""}>${escapeHtml(label)}</button>`;
  return `
    <details class="looper-projects-menu looper-export-menu">
      <summary title="${trHtml("looper.exportTheLoop")}">${trHtml("common.export")}</summary>
      <div class="looper-projects-body looper-export">
        ${button("mix", 1, tr("looper.exportMix"), tr("looper.exportMixTip"))}
        ${button("mix", times, tr("looper.exportMixTimes", { count: times }), tr("looper.exportMixTimesTip", { count: times }))}
        ${button("stems", 1, tr("looper.exportEachLayer"), tr("looper.exportEachLayerTip"))}
      </div>
    </details>`;
}

function renderProjectMenu(status: LooperStatus): string {
  const recover = status.recoverable
    ? `<div class="looper-project-recover">
         <span>${trHtml("looper.theLastSessionEndedWith")}</span>
         <button type="button" data-looper-recover>${trHtml("looper.recover")}</button>
         <button type="button" data-looper-dismiss>${trHtml("common.discard")}</button>
       </div>`
    : "";
  const rows = getLooperProjects().map((project) => {
    const id = escapeHtml(project.id);
    const current = project.id === status.projectId ? " is-current" : "";
    const detail = tr("looper.sLayers", { lengthSec: project.lengthSec.toFixed(1), count: project.layerCount, bars: project.bars ? tr("looper.bars3", { bars: project.bars }) : "" });
    return `
      <li class="looper-project-row${current}" data-project-id="${id}">
        <button type="button" class="looper-project-open" data-looper-open title="${trHtml("common.open")}">${escapeHtml(project.title || tr("common.untitledLoop"))}</button>
        <span class="looper-project-detail">${escapeHtml(detail)}</span>
        <button type="button" class="looper-project-delete" data-looper-delete title="${trHtml("common.delete")}" aria-label="${trHtml("common.deleteLoop")}">×</button>
      </li>`;
  }).join("");
  const list = rows ? `<ul class="looper-project-list">${rows}</ul>` : `<p class="looper-project-empty">${trHtml("looper.noSavedLoopsYet")}</p>`;
  // Riffs come in as a layer, rendered through the current rig (or as the loop, when there is none).
  const riffRows = (uiState.riffLibrary?.riffs ?? []).map((riff) => {
    const take = riff.takes.find((t) => t.id === riff.preferredTakeId) ?? riff.takes[riff.takes.length - 1];
    return take
      ? `<li class="looper-riff-row"><button type="button" class="looper-project-open" data-looper-add-riff="${escapeHtml(take.id)}" title="${trHtml("looper.addAsALayer")}">${escapeHtml(riff.title || tr("common.riff"))}</button></li>`
      : "";
  }).join("");
  const riffs = riffRows ? `<p class="looper-projects-heading">${trHtml("looper.addARiffAsA")}</p><ul class="looper-project-list">${riffRows}</ul>` : "";
  const recoverBadge = status.recoverable
    ? `<span class="looper-badge" title="${trHtml("looper.unsavedLoopFromLastSession")}" aria-label="${trHtml("looper.recoverableLoop")}"></span>`
    : "";
  return `
    <details class="looper-projects-menu" data-looper-projects>
      <summary title="${status.recoverable ? trHtml("looper.savedLoopsUnsavedSessionCan") : trHtml("looper.savedLoops")}">${trHtml("common.loops")}${recoverBadge}</summary>
      <div class="looper-projects-body">${recover}<p class="looper-projects-heading">${trHtml("looper.savedLoops")}</p>${list}${riffs}</div>
    </details>`;
}

function renderProject(status: LooperStatus): string {
  const dirty = status.dirty ? `<span class="looper-dirty" title="${trHtml("looper.notSaved")}">•</span>` : "";
  const title = `<input type="text" class="looper-project-title" maxlength="120" placeholder="${trHtml("common.untitledLoop")}" value="${escapeHtml(status.projectTitle)}" data-looper-title aria-label="${trHtml("common.loopName")}" />`;
  const save = `<button type="button" class="looper-save-btn" data-looper-save${status.layerCount === 0 ? " disabled" : ""}>${trHtml("common.save")}</button>`;
  return `<div class="looper-project">${title}${dirty}${save}${renderExport(status)}${renderProjectMenu(status)}</div>`;
}

const MORE_ICON = uiIcon("ui-more");

/**
 * The strip, drawn whole into `root`. `compact` is the one-row strip of a small display: Redo,
 * Clear, the modes and the loop's project go into the "More" sheet instead of the row (they are
 * drawn once either way). The sheet shows while `root` has the is-more-open class.
 */
export function renderLooperStrip(root: HTMLElement, compact = false): void {
  const status = getLooperStatus();

  if (!status) {
    root.innerHTML = "";
    return;
  }

  const state = status.state;
  const empty = state === "empty";
  const countIn = state === "countIn" && status.countInBeatsLeft !== undefined
    ? `<div class="looper-countin" aria-live="assertive">${status.countInBeatsLeft}</div>`
    : "";
  const layersOpen = isLooperLayersOpen();
  const redoClear = `${command("redo", tr("common.redo"), tr("common.redo"), !status.canRedo)}
        ${command("clear", tr("common.clear"), tr("looper.clearTheLoop"), empty && !status.canRedo)}`;
  const layersLabel = status.layerCount > 0 ? tr("looper.layers", { layerCount: status.layerCount }) : tr("common.layers");
  const layersToggle = `<button type="button" class="looper-layers-toggle" data-looper-layers aria-expanded="${layersOpen}">${layersLabel}</button>`;
  const moreOpen = root.classList.contains("is-more-open");
  const tail = compact
    ? `${layersToggle}
      <button type="button" class="looper-more-btn" data-looper-more aria-label="${trHtml("looper.moreLooperControls")}" title="${trHtml("looper.moreLooperControls")}" aria-haspopup="true" aria-expanded="${moreOpen}" aria-controls="looper-more-sheet">${MORE_ICON}</button>
    </div>
    <div class="looper-more-sheet" id="looper-more-sheet" role="group" aria-label="${trHtml("looper.moreLooperControls")}">
      <div class="looper-transport looper-more-transport">
        ${redoClear}
      </div>
      ${renderModes(status)}
      ${renderProject(status)}
    </div>`
    : `${renderProject(status)}
      ${renderModes(status)}
      ${layersToggle}
    </div>`;
  root.dataset.looperState = state;
  root.innerHTML = `
    <div class="looper-strip-row">
      <div class="looper-transport">
        ${command("recPlayDub", mainButtonLabel(state), tr("looper.recordPlayOverdub"))}
        ${command("stop", tr("common.stop"), tr("common.stop"), empty)}
        ${command("undo", tr("common.undo"), tr("common.undo"), !status.canUndo && !["recording", "overdubbing", "countIn", "armed", "overdubArmed"].includes(state))}
        ${compact ? "" : redoClear}
      </div>
      <div class="looper-display">
        <canvas class="looper-wave" aria-hidden="true"></canvas>
        <div class="looper-progress"><span class="looper-progress-fill"></span></div>
        <div class="looper-readout">
          <span class="looper-status">${escapeHtml(statusText(status))}</span>
          <span class="looper-time"></span>
          <span class="looper-bar"></span>
          <span class="looper-layer-count">${trHtml("looper.layers2", { count: status.layerCount })}</span>
        </div>
        ${countIn}
      </div>
      ${tail}
    <div class="looper-layers"${layersOpen ? "" : " hidden"}>${layersOpen ? renderLooperLayers(getLooperLayers()) : ""}</div>`;
  updateLooperStrip(root);
}

/** The parts that move while the loop runs: time, bar, playhead, waveform, layer sliders. */
export function updateLooperStrip(root: HTMLElement): void {
  const status = getLooperStatus();

  if (!status) {
    return;
  }

  const live = getLivePeaks();
  const time = root.querySelector<HTMLElement>(".looper-time");
  const bar = root.querySelector<HTMLElement>(".looper-bar");
  const progress = root.querySelector<HTMLElement>(".looper-progress");
  const recordingFirst = status.state === "recording" && status.lengthSec === 0;
  const armedWaiting = (status.state === "armed" || status.state === "overdubArmed") && status.armWaitingSec !== undefined;

  const word = root.querySelector<HTMLElement>(".looper-status");

  if (word) {
    word.textContent = statusText(status);
  }

  if (time) {
    time.textContent = recordingFirst
      ? formatTime(status.recordedSec ?? 0)
      : armedWaiting
        ? tr("looper.waiting", { time: formatTime(status.armWaitingSec ?? 0) })
        : `${formatTime(status.positionSec)} / ${formatTime(status.lengthSec)}`;
  }

  if (bar) {
    bar.textContent = status.bars && status.barIndex ? tr("looper.barOf", { barIndex: status.barIndex, bars: status.bars }) : "";
  }

  if (progress) {
    const ratio = status.lengthSec > 0 ? Math.min(1, status.positionSec / status.lengthSec) : 0;
    // Animate background-size (paint only) rather than child width (layout + relayerize).
    progress.style.backgroundSize = `${(ratio * 100).toFixed(2)}% 100%`;
  }

  const canvas = root.querySelector<HTMLCanvasElement>(".looper-wave");

  if (canvas) {
    drawLooperWaveform(canvas, status, getLooperLayers(), getLayerPeaks, live);
  }

  const levelOpt = root.querySelector<HTMLInputElement>('[data-looper-option="level"]');

  if (levelOpt && document.activeElement !== levelOpt && !levelOpt.matches(":active")) {
    levelOpt.value = String(status.settings.level);
    const val = root.querySelector<HTMLElement>('[data-looper-option-val="level"]');

    if (val) {
      val.textContent = `${Math.round(status.settings.level * 100)}%`;
    }
  }

  const thrOpt = root.querySelector<HTMLInputElement>('[data-looper-option="armThresholdDb"]');

  if (thrOpt && document.activeElement !== thrOpt && !thrOpt.matches(":active")) {
    thrOpt.value = String(status.settings.armThresholdDb);
    const val = root.querySelector<HTMLElement>('[data-looper-option-val="armThresholdDb"]');

    if (val) {
      val.textContent = `${Math.round(status.settings.armThresholdDb)} dB`;
    }
  }

  updateLooperLayerControls(root, getLooperLayers());
}
