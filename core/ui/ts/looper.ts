/**
 * The looper strip: a bar docked above the footer, opened from the footer's Loop button (or the
 * compact rail's Looper), with the transport, the loop's waveform and time, the record modes, and
 * the layers panel. Behind the Looper feature flag, and only in the standalone app (the engine
 * says whether it is available).
 *
 * The engine is the looper (LooperService); this sends presses and settings and shows what it
 * reports. docs/plans/looper.md is the design.
 */

import { topOpenDialog } from "./modalEscape.js";
import {
  requestLooperProjects,
  requestLooperState,
  sendDeleteLooperProject,
  sendDismissLooperRecovery,
  sendExportLooperLayer,
  sendExportLooperProject,
  sendLoadLooperProject,
  sendLooperCommand,
  sendLooperLayer,
  sendLooperSettings,
  sendRecoverLooperSession,
  sendAddRiffAsLooperLayer,
  sendRemoveLooperLayer,
  sendRetoneLooperLayers,
  sendSaveLooperProject,
  setMetronome,
} from "./bridge.js";
import { isCompact } from "./compactMode.js";
import { askToSave, showConfirm } from "./dialogs.js";
import { FEATURE_FLAGS_CHANGED_EVENT, Features, isFeatureEnabled } from "./featureFlags.js";
import { drumsLevelDefault, drumsPlaying, drumsShape, formatDrumsLevel, formatDrumsPan } from "./looper/drums.js";
import { formatLayerBalance, formatLayerLevel } from "./looper/layers.js";
import { registerLooperRenderer } from "./looper/refresh.js";
import { looperSettingsSection, syncLooperSettingsSection } from "./looper/settingsSection.js";
import {
  getLooperLayers,
  getLooperProjects,
  getLooperStatus,
  isLooperLayersOpen,
  isLooperStripOpen,
  setLooperLayersOpen,
  setLooperStripOpen,
} from "./looper/state.js";
import { looperStateLabel, renderLooperStrip, updateLooperStrip } from "./looper/strip.js";
import type { LooperStatus } from "./looper/state.js";
import { showNotification } from "./notifications.js";
import { uiState } from "./state.js";
import { SHARED_LOOPER_LIMITS, SHARED_LOOPER_NOTICES } from "./generated/uiShared.js";
import { tr, trText } from "./i18n.js";

let strip: HTMLElement | null = null;
/** The footer's Loop button and the compact rail's Looper button. */
let buttons: HTMLButtonElement[] = [];
let lastShape = "";
let lastNotice = "";
let enabledSent: boolean | null = null;
/** The saved loop to open once the one playing has been saved. */
let openOnceSaved = "";
let initialized = false;

function isLooperOn(): boolean {
  return isFeatureEnabled(Features.Recording);
}

/** What changes the strip's markup, as opposed to what moves while it plays. */
function shapeKey(): string {
  const status = getLooperStatus();

  if (!status) {
    return "";
  }

  const { positionSec: _p, armWaitingSec: _a, recordedSec: _r, barIndex: _b, memoryMb: _m, addingRiffProgress: _ar, notice: _n, settings, ...shape } = status;
  const { level: _lvl, armThresholdDb: _thr, ...settingsShape } = settings;
  const layers = getLooperLayers().map((l) => [l.id, l.title, l.muted, l.solo, l.recording, l.presetName, l.toneChanged, l.wetSource, l.canRevert, l.retoneProgress !== undefined]);
  const projects = getLooperProjects().map((p) => [p.id, p.title, p.layerCount]);
  const riffs = (uiState.riffLibrary?.riffs ?? []).map((r) => [r.id, r.title, r.takes?.length ?? 0]);
  return JSON.stringify([shape, settingsShape, isLooperLayersOpen() ? [layers, drumsShape()] : layers.length, projects, riffs]);
}

/**
 * What the looper is doing, on the buttons that open the strip: a pedal works it with the strip shut.
 * The colours are css/looper.css's; the name and tooltip say it in words.
 */
function showStateOnButtons(status: LooperStatus | null): void {
  const state = status?.state ?? "empty";
  const words = state === "empty" ? "" : looperStateLabel(state);
  const name = words ? tr("looper.buttonName", { state: words }) : tr("app.looper");
  const tip = words ? tr("looper.buttonTip", { state: words }) : tr("app.tipLooper");

  for (const button of buttons) {
    if (button.dataset.looperState === state && button.title === tip) {
      continue;
    }

    button.dataset.looperState = state;
    button.title = tip;
    button.setAttribute("aria-label", name);
  }
}

function render(full: boolean): void {
  const status = getLooperStatus();
  const on = isLooperOn();
  const available = Boolean(status?.available);

  // The engine follows the flag.
  if (status && available && status.settings.enabled !== on && enabledSent !== on) {
    enabledSent = on;
    sendLooperSettings({ enabled: on });
  } else if (status && status.settings.enabled === on) {
    enabledSent = null;
  }

  for (const button of buttons) {
    button.hidden = !(on && available);
    button.setAttribute("aria-pressed", String(isLooperStripOpen()));
  }

  showStateOnButtons(on && available ? status : null);

  if (status?.notice && status.notice !== lastNotice) {
    showNotification(trText(SHARED_LOOPER_NOTICES[status.notice] ?? status.notice), status.noticeDetail ?? "");
  }

  lastNotice = status?.notice ?? "";

  if (openOnceSaved && status && (status.notice || !status.dirty)) {
    // A notice here is the save failing: the loop playing stays.
    if (!status.notice) {
      sendLoadLooperProject(openOnceSaved);
    }

    openOnceSaved = "";
  }

  syncLooperSettingsSection(on && available);

  if (!strip) {
    return;
  }

  const visible = on && available && isLooperStripOpen();
  strip.hidden = !visible;

  if (!visible) {
    strip.classList.remove("is-more-open");
    lastShape = "";
    return;
  }

  const shape = shapeKey();

  if (full || shape !== lastShape) {
    // What a redraw would lose: open menus, layers scroll, and an input being typed in.
    const open = Array.from(strip.querySelectorAll<HTMLDetailsElement>("details")).filter((d) => d.open).map((d) => d.className);
    const layersScroll = strip.querySelector<HTMLElement>(".looper-layers")?.scrollTop ?? 0;
    const active = document.activeElement instanceof HTMLInputElement ? document.activeElement : null;
    const typingProject = active?.matches("[data-looper-title]")
      ? { value: active.value, start: active.selectionStart, end: active.selectionEnd }
      : null;
    const typingLayerId = active?.matches("[data-looper-layer-title]") ? layerIdOf(active) : "";
    const typingLayer = typingLayerId && active
      ? { id: typingLayerId, value: active.value, start: active.selectionStart, end: active.selectionEnd }
      : null;

    renderLooperStrip(strip, isCompact());

    for (const details of Array.from(strip.querySelectorAll<HTMLDetailsElement>("details"))) {
      details.open = open.includes(details.className);
    }

    strip.classList.toggle("has-open-popover", open.length > 0);
    const nextLayers = strip.querySelector<HTMLElement>(".looper-layers");

    if (nextLayers && layersScroll > 0) {
      nextLayers.scrollTop = layersScroll;
    }

    const nextTitle = strip.querySelector<HTMLInputElement>("[data-looper-title]");

    if (typingProject && nextTitle) {
      nextTitle.value = typingProject.value;
      nextTitle.focus();

      if (typingProject.start !== null && typingProject.end !== null) {
        nextTitle.setSelectionRange(typingProject.start, typingProject.end);
      }
    } else if (typingLayer) {
      const nextLayerTitle = strip.querySelector<HTMLInputElement>(`.looper-layer-row[data-layer-id="${CSS.escape(typingLayer.id)}"] [data-looper-layer-title]`);

      if (nextLayerTitle) {
        nextLayerTitle.value = typingLayer.value;
        nextLayerTitle.focus();

        if (typingLayer.start !== null && typingLayer.end !== null) {
          nextLayerTitle.setSelectionRange(typingLayer.start, typingLayer.end);
        }
      }
    }

    lastShape = shape;
  } else {
    updateLooperStrip(strip);
  }
}

/**
 * The strip's "More" sheet (Redo, Clear, the modes, the loop's project). Open while the
 * strip has is-more-open; the class outlives a redraw, which only rewrites the strip's contents.
 */
function setMoreOpen(open: boolean, focusButton = false): void {
  if (!strip) {
    return;
  }

  strip.classList.toggle("is-more-open", open);
  const more = strip.querySelector<HTMLButtonElement>("[data-looper-more]");
  more?.setAttribute("aria-expanded", String(open));

  if (focusButton) {
    more?.focus();
  }
}

function isMoreOpen(): boolean {
  return Boolean(strip?.classList.contains("is-more-open"));
}

function closeOpenDetails(): boolean {
  if (!strip) {
    return false;
  }

  let closed = false;

  for (const details of Array.from(strip.querySelectorAll<HTMLDetailsElement>("details[open]"))) {
    details.open = false;
    closed = true;
  }

  strip.classList.remove("has-open-popover");
  return closed;
}

/** An open menu's work is done: the strip has what comes next to show. */
function closeMenus(): void {
  closeOpenDetails();
  setMoreOpen(false);
}

/** A tap anywhere outside the sheet or open popovers closes them. */
function closeMoreOnOutsideClick(event: MouseEvent): void {
  if (!strip) {
    return;
  }

  const path = event.composedPath();

  if (isMoreOpen()) {
    // The path as dispatched: a press that redrew the strip has already detached its target.
    const inside = path.some((node) =>
      node instanceof HTMLElement && (node.matches(".looper-more-sheet, [data-looper-more]") || node.id === "dialog-modal"));

    if (!inside) {
      setMoreOpen(false);
    }
  } else if (strip.classList.contains("has-open-popover")) {
    const insideDetails = path.some((node) =>
      node instanceof HTMLElement && (node.matches(".looper-options, .looper-projects-menu") || node.id === "dialog-modal"));

    if (!insideDetails) {
      closeOpenDetails();
    }
  }
}

function layerIdOf(target: Element): string {
  return target.closest<HTMLElement>(".looper-layer-row")?.dataset.layerId ?? "";
}

function handleClick(event: MouseEvent): void {
  // Element, not HTMLElement: a tap on a button's icon lands on its SVG.
  const target = event.target instanceof Element ? event.target : null;
  const status = getLooperStatus();

  if (!target || !status) {
    return;
  }

  if (target.closest("[data-looper-more]")) {
    setMoreOpen(!isMoreOpen());
    return;
  }

  const commandButton = target.closest<HTMLElement>("[data-looper-command]");

  if (commandButton) {
    const command = commandButton.dataset.looperCommand ?? "";

    if (command === "clear" && status.dirty) {
      void showConfirm(tr("looper.clearTheLoopItHas"), tr("looper.clearLoop"), { ok: tr("common.clear"), danger: true }).then((ok) => {
        if (ok) {
          sendLooperCommand(command);
        }
      });
      return;
    }

    sendLooperCommand(command);
    return;
  }

  if (target.closest("[data-looper-save]")) {
    sendSaveLooperProject(strip?.querySelector<HTMLInputElement>("[data-looper-title]")?.value.trim() ?? "");
    setMoreOpen(false);
    return;
  }

  const projectId = target.closest<HTMLElement>(".looper-project-row")?.dataset.projectId ?? "";

  if (projectId && target.closest("[data-looper-open]")) {
    setMoreOpen(false);
    closeMenus();

    if (!status.dirty) {
      sendLoadLooperProject(projectId);
      return;
    }

    void askToSave(tr("looper.saveTheLoopPlayingFirst")).then((answer) => {
      if (answer === "save") {
        openOnceSaved = projectId;
        sendSaveLooperProject("");
      } else if (answer === "discard") {
        sendLoadLooperProject(projectId);
      }
    });
    return;
  }

  if (projectId && target.closest("[data-looper-delete]")) {
    void showConfirm(tr("looper.deleteThisSavedLoop"), tr("common.deleteLoop"), { ok: tr("common.delete"), danger: true }).then((ok) => {
      if (ok) {
        sendDeleteLooperProject(projectId);
      }
    });
    return;
  }

  const riffTake = target.closest<HTMLElement>("[data-looper-add-riff]")?.dataset.looperAddRiff;

  if (riffTake) {
    sendAddRiffAsLooperLayer(riffTake);
    closeMenus();
    return;
  }

  const exportButton = target.closest<HTMLElement>("[data-looper-export]");

  if (exportButton) {
    sendExportLooperProject(exportButton.dataset.looperExport === "stems" ? "stems" : "mix", Number(exportButton.dataset.repeats ?? 1));
    closeMenus();
    return;
  }

  if (target.closest("[data-looper-retone-all]")) {
    sendRetoneLooperLayers("all");
    return;
  }

  if (target.closest("[data-looper-recover]")) {
    sendRecoverLooperSession();
    return;
  }

  if (target.closest("[data-looper-dismiss]")) {
    sendDismissLooperRecovery();
    return;
  }

  const setting = target.closest<HTMLElement>("[data-looper-set]");

  if (setting) {
    sendLooperSettings({ [setting.dataset.looperSet ?? ""]: setting.dataset.value });
    return;
  }

  const step = target.closest<HTMLElement>("[data-looper-bars]");

  if (step) {
    const bars = Math.min(SHARED_LOOPER_LIMITS.maxBars, Math.max(1, status.settings.bars + Number(step.dataset.looperBars ?? 0)));
    sendLooperSettings({ bars });
    return;
  }

  if (target.closest("[data-looper-drums-toggle]")) {
    setMetronome({ enabled: !drumsPlaying() });
    return;
  }

  if (target.closest("[data-looper-click]")) {
    setMetronome({ enabled: !status.click });
    return;
  }

  if (target.closest("[data-looper-tempo]")) {
    document.getElementById("footer-metronome-btn")?.click();
    return;
  }

  if (target.closest("[data-looper-layers]")) {
    setLooperLayersOpen(!isLooperLayersOpen());
    render(true);
    return;
  }

  const id = layerIdOf(target);
  const layer = getLooperLayers().find((l) => l.id === id);

  if (!layer) {
    return;
  }

  if (target.closest("[data-looper-layer-mute]")) {
    sendLooperLayer(id, { muted: !layer.muted });
  } else if (target.closest("[data-looper-layer-solo]")) {
    sendLooperLayer(id, { solo: !layer.solo });
  } else if (target.closest("[data-looper-layer-remove]")) {
    sendRemoveLooperLayer(id);
  } else if (target.closest("[data-looper-layer-retone]")) {
    sendRetoneLooperLayers([id]);
  } else if (target.closest("[data-looper-layer-revert]")) {
    sendRetoneLooperLayers([id], true);
  } else {
    const exportAs = target.closest<HTMLElement>("[data-looper-layer-export]")?.dataset.looperLayerExport;

    if (exportAs === "riff" || exportAs === "wetWav") {
      sendExportLooperLayer(id, exportAs);
    }
  }
}

function handleInput(event: Event): void {
  const input = event.target instanceof HTMLInputElement ? event.target : null;

  if (!input) {
    return;
  }

  if (input.matches("[data-looper-drums-level], [data-looper-drums-pan]")) {
    const value = Number(input.value);
    const isPan = input.matches("[data-looper-drums-pan]");
    const val = strip?.querySelector<HTMLElement>(isPan ? "[data-looper-drums-pan-val]" : "[data-looper-drums-level-val]");

    if (val) {
      val.textContent = isPan ? formatDrumsPan(value) : formatDrumsLevel(value);
    }

    setMetronome(isPan ? { pan: value } : { volumeDb: value });
    return;
  }

  const id = layerIdOf(input);

  if (id && input.matches("[data-looper-layer-level]")) {
    const value = Number(input.value);
    const val = input.closest(".looper-layer-row")?.querySelector<HTMLElement>("[data-looper-layer-level-val]");

    if (val) {
      val.textContent = formatLayerLevel(value);
    }

    sendLooperLayer(id, { level: value });
  } else if (id && input.matches("[data-looper-layer-balance]")) {
    const value = Number(input.value);
    const val = input.closest(".looper-layer-row")?.querySelector<HTMLElement>("[data-looper-layer-balance-val]");

    if (val) {
      val.textContent = formatLayerBalance(value);
    }

    sendLooperLayer(id, { balance: value });
  } else if (input.dataset.looperOption === "level") {
    const value = Number(input.value);
    const val = strip?.querySelector<HTMLElement>('[data-looper-option-val="level"]');

    if (val) {
      val.textContent = `${Math.round(value * 100)}%`;
    }

    sendLooperSettings({ level: value });
  } else if (input.dataset.looperOption === "armThresholdDb") {
    const value = Number(input.value);
    const val = strip?.querySelector<HTMLElement>('[data-looper-option-val="armThresholdDb"]');

    if (val) {
      val.textContent = `${Math.round(value)} dB`;
    }

    sendLooperSettings({ armThresholdDb: value });
  }
}

function handleDblClick(event: MouseEvent): void {
  const input = event.target instanceof HTMLInputElement ? event.target : null;

  if (!input || input.type !== "range") {
    return;
  }

  const id = layerIdOf(input);

  if (input.matches("[data-looper-drums-level]")) {
    input.value = String(drumsLevelDefault());
    input.dispatchEvent(new Event("input", { bubbles: true }));
  } else if (input.matches("[data-looper-drums-pan]")) {
    input.value = "0";
    input.dispatchEvent(new Event("input", { bubbles: true }));
  } else if (id && input.matches("[data-looper-layer-level]")) {
    input.value = "1";
    input.dispatchEvent(new Event("input", { bubbles: true }));
  } else if (id && input.matches("[data-looper-layer-balance]")) {
    input.value = "0";
    input.dispatchEvent(new Event("input", { bubbles: true }));
  } else if (input.dataset.looperOption === "level") {
    input.value = "1";
    input.dispatchEvent(new Event("input", { bubbles: true }));
  } else if (input.dataset.looperOption === "armThresholdDb") {
    input.value = String(SHARED_LOOPER_LIMITS.armThresholdDefault);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }
}

function handleKeyDown(event: KeyboardEvent): void {
  if (event.key === "Enter" && event.target instanceof HTMLInputElement && event.target.matches("[data-looper-title]")) {
    const status = getLooperStatus();

    if (status && status.layerCount > 0) {
      event.preventDefault();
      sendSaveLooperProject(event.target.value.trim());
      setMoreOpen(false);
    }
  }
}

function handleChange(event: Event): void {
  const field = event.target instanceof HTMLInputElement || event.target instanceof HTMLSelectElement ? event.target : null;

  if (!field) {
    return;
  }

  const id = layerIdOf(field);

  if (id && field.matches("[data-looper-layer-title]")) {
    sendLooperLayer(id, { title: field.value });
    return;
  }

  const key = field.dataset.looperOption;

  if (!key) {
    return;
  }

  if (field instanceof HTMLInputElement && field.type === "checkbox") {
    sendLooperSettings({ [key]: field.checked });
  } else if (key === "afterRecord") {
    sendLooperSettings({ [key]: field.value });
  } else if (Number.isFinite(Number(field.value))) {
    sendLooperSettings({ [key]: Number(field.value) });
  }
}

export function initializeLooper(): void {
  // Once: a second call only asks for the state again.
  if (initialized) {
    requestLooperState();
    return;
  }

  initialized = true;
  strip = document.getElementById("looper-strip");
  buttons = ["footer-looper-btn", "nav-rail-looper-btn"]
    .map((id) => document.getElementById(id))
    .filter((element): element is HTMLButtonElement => element instanceof HTMLButtonElement);
  registerLooperRenderer(render);

  for (const button of buttons) {
    button.addEventListener("click", () => {
      setLooperStripOpen(!isLooperStripOpen());
      render(true);

      if (isLooperStripOpen()) {
        requestLooperProjects();
      }
    });
  }

  strip?.addEventListener("click", handleClick);
  strip?.addEventListener("dblclick", handleDblClick);
  strip?.addEventListener("keydown", handleKeyDown);
  strip?.addEventListener("input", handleInput);
  strip?.addEventListener("change", handleChange);
  looperSettingsSection()?.addEventListener("change", handleChange);
  // The saved loops are asked for when their menu opens, and sibling popovers close cleanly.
  strip?.addEventListener("toggle", (event) => {
    if (event.target instanceof HTMLDetailsElement && strip) {
      if (event.target.open) {
        if (!isMoreOpen()) {
          for (const other of Array.from(strip.querySelectorAll<HTMLDetailsElement>("details[open]"))) {
            if (other !== event.target) {
              other.open = false;
            }
          }
        }

        if (event.target.matches("[data-looper-projects]")) {
          requestLooperProjects();
        }
      }

      const anyOpen = strip.querySelector("details[open]") !== null;
      strip.classList.toggle("has-open-popover", anyOpen);
    }
  }, true);
  document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => render(true));
  document.addEventListener("click", closeMoreOnOutsideClick);
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.defaultPrevented && !topOpenDialog()) {
      if (isMoreOpen()) {
        event.preventDefault();
        setMoreOpen(false, true);
      } else {
        closeOpenDetails();
      }
    }
  });
  // The drums row shows the metronome.
  window.addEventListener("metronomeStateChanged", () => render(false));
  // Where the loop's project goes depends on the room.
  window.addEventListener("densityChanged", () => render(true));
  // The first state is asked for by main.ts after uiReady, once replies have somewhere to go.
}
