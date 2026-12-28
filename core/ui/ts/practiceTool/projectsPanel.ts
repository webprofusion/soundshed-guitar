/**
 * The Practice Tool's project bar: save the current track + loops + fader
 * settings (optionally with the selected preset) under a name, and recall it.
 *
 * Storage and the recall seams live in `./projects.js`; this module is only the
 * controls. Like the rest of the Practice Tool it never imports `practiceTool.ts`
 * — recall goes back through `requestPracticeToolProjectApply`.
 */

import { loadPracticeToolFile } from "../bridge.js";
import { showConfirm } from "../dialogs.js";
import { appendLog } from "../logging.js";
import { showNotification } from "../notifications.js";
import { uiState } from "../state.js";
import type { PracticeToolProject } from "../types.js";
import { escapeHtml } from "../utils.js";
import { bindPracticeToolProjectLinkActions, renderPracticeToolProjectLinks } from "./projectLinksPanel.js";
import {
  canRecallPresets,
  capturePracticeToolProject,
  deletePracticeToolProject,
  findPracticeToolProject,
  findPracticeToolProjectByName,
  getProjectTrackAvailability,
  readLastPracticeToolProjectId,
  readPracticeToolProjects,
  requestPracticeToolPresetRecall,
  requestPracticeToolProjectApply,
  saveProjectTab,
  setPendingProjectRecall,
  storePracticeToolProject,
  writeLastPracticeToolProjectId,
} from "./projects.js";
import { applyPracticeToolProjectTab, capturePracticeToolProjectTab, setPracticeToolTabEditListener } from "./tab.js";
import { tr, trHtml } from "../i18n.js";

// Which saved project the bar is pointing at.
let selectedProjectId: string | null = null;
let autoLoadAttempted = false;
/**
 * The project that opened by itself, without its preset, and the preset played then. While that
 * one still plays, saving the project keeps its own preset.
 */
let openedWithoutPreset: { projectId: string; activePresetId: string | null } | null = null;

function getSelect(): HTMLSelectElement | null {
  return document.getElementById("practice-tool-project-select") as HTMLSelectElement | null;
}

function getNameInput(): HTMLInputElement | null {
  return document.getElementById("practice-tool-project-name") as HTMLInputElement | null;
}

function getIncludePresetToggle(): HTMLInputElement | null {
  return document.getElementById("practice-tool-project-include-preset") as HTMLInputElement | null;
}

function describeProjectOption(project: PracticeToolProject): string {
  return project.presetId ? `${project.name} ♪` : project.name;
}

/** The one line under the bar that explains what the selection loaded — which
 * track and preset the selection carries, and whether its file can be reopened. */
function buildHintText(projects: readonly PracticeToolProject[]): string {
  const player = uiState.practiceTool;
  const selected = selectedProjectId ? projects.find((project) => project.id === selectedProjectId) ?? null : null;

  if (selected) {
    const parts = [tr("practice.loops", { fileTitle: selected.fileTitle, count: selected.loops.length })];
    if (selected.tab) {
      parts.push(tr("practice.tab", { fileName: selected.tab.fileName }));
    }
    if (selected.youtube && !selected.filePath) {
      parts[0] = tr("practice.youtube", { videoId: selected.youtube.title || selected.youtube.videoId });
    }
    if (selected.presetName) {
      parts.push(tr("practice.preset", { presetName: selected.presetName }));
    } else if (selected.presetId) {
      parts.push("a saved preset");
    }
    if (selected.filePath && getProjectTrackAvailability(selected) === "unavailable") {
      return tr("practice.thisTrackWasDraggedIn", { parts: parts.join(" · ") });
    }
    return parts.join(" · ");
  }

  if (!projects.length) {
    return player?.filePath
      ? tr("practice.saveTheLoadedTrackIts")
      : tr("practice.loadATrackToSave");
  }
  return tr("practice.pickASavedProjectTo");
}

/**
 * A freshly opened track (not a project recall) names the project after its
 * file — "Another Day.mp3" offers "Another Day" — and lets go of whichever
 * saved project the bar was pointing at, which is about a different track.
 */
export function suggestPracticeToolProjectName(fileTitle: string): void {
  selectedProjectId = null;
  const nameInput = getNameInput();
  if (nameInput) {
    nameInput.value = fileTitle.replace(/\.[^./\\]+$/, "").trim();
  }
  renderPracticeToolProjects();
}

/** Whether a saved project is open. */
export function hasOpenPracticeToolProject(): boolean {
  return selectedProjectId !== null;
}

export function renderPracticeToolProjects(): void {
  const select = getSelect();
  const nameInput = getNameInput();
  const includePreset = getIncludePresetToggle();
  const deleteBtn = document.getElementById("practice-tool-project-delete") as HTMLButtonElement | null;
  const saveBtn = document.getElementById("practice-tool-project-save") as HTMLButtonElement | null;
  const hint = document.getElementById("practice-tool-project-hint");
  if (!select) {
    return;
  }

  const projects = readPracticeToolProjects();
  if (selectedProjectId && !projects.some((project) => project.id === selectedProjectId)) {
    selectedProjectId = null;
  }

  // The panel re-renders on every loop edit and every panel activation, but
  // the option set rarely changes — and rewriting innerHTML would drop focus
  // out of an open dropdown. Rebuild only when the list actually differs.
  const signature = projects.map((project) => `${project.id}:${describeProjectOption(project)}`).join("|");
  if (select.dataset.signature !== signature) {
    select.dataset.signature = signature;
    select.innerHTML = `<option value="">${projects.length ? trHtml("practice.savedProjects") : trHtml("jam.noSavedProjects")}</option>`
      + projects
        .map((project) => `<option value="${escapeHtml(project.id)}">${escapeHtml(describeProjectOption(project))}</option>`)
        .join("");
  }
  select.value = selectedProjectId ?? "";
  select.disabled = projects.length === 0;

  const player = uiState.practiceTool;
  const hasTrack = Boolean(player?.filePath) || Boolean(capturePracticeToolProjectTab().youtube);
  const typedName = nameInput?.value.trim() ?? "";

  select.hidden = projects.length === 0;
  if (deleteBtn) {
    deleteBtn.disabled = !selectedProjectId;
  }
  if (saveBtn) {
    saveBtn.disabled = !hasTrack || !typedName;
  }
  if (includePreset) {
    // Nothing to attach without a selected preset, and nothing to restore one
    // with unless main.ts registered the recaller.
    includePreset.disabled = !uiState.activePresetId || !canRecallPresets();
    if (includePreset.disabled) {
      includePreset.checked = false;
    }
  }
  if (hint) {
    hint.textContent = buildHintText(projects);
    // With no project picked the line only explains; compact density hides it then.
    hint.toggleAttribute("data-instructional", !projects.some((project) => project.id === selectedProjectId));
  }
  renderPracticeToolProjectLinks(selectedProjectId);
}

async function saveCurrentProject(): Promise<void> {
  const nameInput = getNameInput();
  const name = nameInput?.value.trim() ?? "";
  const player = uiState.practiceTool;

  const tabView = capturePracticeToolProjectTab();
  if (!player?.filePath && !tabView.youtube) {
    showNotification(tr("practice.nothingToSave"), tr("practice.loadABackingTrackOr"));
    return;
  }
  if (!name) {
    showNotification(tr("practice.nameTheProject"), tr("practice.typeANameBeforeSaving"));
    nameInput?.focus();
    return;
  }

  // Saving over the same name is the natural way to update a project, so it
  // asks rather than quietly accumulating duplicates that only differ by id.
  const existing = findPracticeToolProjectByName(name);
  if (existing && !(await showConfirm(tr("practice.overwriteTheSavedProject", { name: existing.name }), tr("practice.overwriteProject"), { ok: tr("practice.overwriteProject"), danger: true }))) {
    return;
  }

  const includePreset = getIncludePresetToggle()?.checked ?? false;
  const project = capturePracticeToolProject(name, {
    includePreset,
    preset: existing && keepsItsPreset(existing.id) ? existing : undefined,
    projectId: existing?.id,
    tab: tabView,
  });
  if (!project) {
    showNotification(tr("practice.unableToSaveProject"), tr("practice.thePracticeToolHasNo"));
    return;
  }
  if (!storePracticeToolProject(project)) {
    showNotification(tr("practice.tooManySavedProjects"), tr("practice.deleteOneBeforeSavingAnother"));
    return;
  }

  selectedProjectId = project.id;
  writeLastPracticeToolProjectId(project.id);
  renderPracticeToolProjects();
  appendLog(`practice tool project saved → ${project.name} (${project.loops.length} loops${project.presetId ? ", with preset" : ""})`);
  showNotification(existing ? tr("practice.projectUpdated", { name: project.name }) : tr("practice.projectSaved", { name: project.name }));
}

/** Whether a project opened without its preset is still played with the preset there was then. */
function keepsItsPreset(projectId: string): boolean {
  return openedWithoutPreset?.projectId === projectId && openedWithoutPreset.activePresetId === uiState.activePresetId;
}

/** Ticks Include preset when the picked project has one. */
function syncIncludePresetToggle(project: PracticeToolProject): void {
  const includePreset = getIncludePresetToggle();
  if (includePreset && !includePreset.disabled) {
    includePreset.checked = Boolean(project.presetId);
  }
}

function loadSelectedProject(withPreset = true): void {
  openedWithoutPreset = null;
  if (!selectedProjectId) {
    return;
  }
  const project = findPracticeToolProject(selectedProjectId);
  if (!project) {
    renderPracticeToolProjects();
    return;
  }

  // A project that follows only a YouTube video has no track to reopen.
  const availability = project.filePath ? getProjectTrackAvailability(project) : "loaded";
  if (availability === "unavailable") {
    showNotification(
      tr("practice.trackFileUnavailable"),
      tr("practice.wasDraggedInSoOnly", { fileTitle: project.fileTitle })
    );
    return;
  }

  // Fired first and left to run on its own: the preset load has its own
  // unsaved-changes confirmation, and the track is restored either way. A preset
  // that is already loaded is left alone — the project records only which preset,
  // so reloading it would just put the saved copy back over the edits made since.
  if (project.presetId && project.presetId !== uiState.activePresetId) {
    if (withPreset) {
      requestPracticeToolPresetRecall(project.presetId);
    } else {
      openedWithoutPreset = { projectId: project.id, activePresetId: uiState.activePresetId };
    }
  }

  writeLastPracticeToolProjectId(project.id);
  if (!project.filePath) {
    applyPracticeToolProjectTab(project);
  } else if (availability === "loaded") {
    requestPracticeToolProjectApply(project);
    applyPracticeToolProjectTab(project);
  } else {
    // The settings can only be applied once the engine has the audio; parked
    // here and cashed in by applyPracticeToolFileLoaded.
    setPendingProjectRecall(project, !withPreset);
    loadPracticeToolFile(project.filePath);
  }
  appendLog(`practice tool project loaded → ${project.name} (${availability === "loaded" ? "track already open" : project.filePath})`);
}

async function deleteSelectedProject(): Promise<void> {
  if (!selectedProjectId) {
    return;
  }
  const project = findPracticeToolProject(selectedProjectId);
  if (!project) {
    renderPracticeToolProjects();
    return;
  }
  const linkNote = project.links?.length ? tr("practice.itsSavedLinksGoWith", { count: project.links.length }) : "";
  if (!(await showConfirm(tr("practice.deleteTheSavedProjectThe", { name: project.name, linkNote }), tr("practice.deleteProject"), { ok: tr("common.delete"), danger: true }))) {
    return;
  }
  if (readLastPracticeToolProjectId() === project.id) {
    writeLastPracticeToolProjectId(null);
  }
  deletePracticeToolProject(project.id);
  selectedProjectId = null;
  renderPracticeToolProjects();
  appendLog(`practice tool project deleted → ${project.name}`);
}

/**
 * Auto-loads the last loaded/saved project the first time the user visits the
 * Practice Tool in this session, provided nothing is already loaded and the
 * project's track can be reopened. Nobody asked for the project's preset, so the
 * one being played stays.
 */
export function maybeAutoLoadLastPracticeToolProject(): boolean {
  if (autoLoadAttempted) {
    return false;
  }
  const player = uiState.practiceTool;
  if (player?.filePath || capturePracticeToolProjectTab().youtube) {
    autoLoadAttempted = true;
    return false;
  }
  const lastId = readLastPracticeToolProjectId();
  if (!lastId) {
    autoLoadAttempted = true;
    return false;
  }
  const project = findPracticeToolProject(lastId);
  autoLoadAttempted = true;
  if (!project) {
    return false;
  }
  if (project.filePath && getProjectTrackAvailability(project) === "unavailable") {
    return false;
  }
  selectedProjectId = project.id;
  const nameInput = getNameInput();
  if (nameInput) {
    nameInput.value = project.name;
  }
  renderPracticeToolProjects();
  syncIncludePresetToggle(project);
  loadSelectedProject(false);
  renderPracticeToolProjects();
  return true;
}

export function bindPracticeToolProjectActions(): void {
  const select = getSelect();
  if (select && select.dataset.bound !== "true") {
    select.dataset.bound = "true";
    select.addEventListener("change", () => {
      selectedProjectId = select.value || null;
      const project = selectedProjectId ? findPracticeToolProject(selectedProjectId) : null;
      const nameInput = getNameInput();
      // Selecting a project arms Save to update *that* project, so the name
      // field follows the selection — Save then reads as "save these settings
      // to the project I picked", and clearing the field opts back out.
      if (nameInput && project) {
        nameInput.value = project.name;
      }
      if (project) {
        syncIncludePresetToggle(project);
      }
      renderPracticeToolProjects();
      // Picking a project is asking for it: there is no separate Load step.
      loadSelectedProject();
    });
  }

  const nameInput = getNameInput();
  if (nameInput && nameInput.dataset.bound !== "true") {
    nameInput.dataset.bound = "true";
    nameInput.addEventListener("input", () => renderPracticeToolProjects());
    nameInput.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        void saveCurrentProject();
      }
    });
  }

  const includePreset = getIncludePresetToggle();
  if (includePreset && includePreset.dataset.bound !== "true") {
    includePreset.dataset.bound = "true";
    // Ticked by hand it means the preset being played.
    includePreset.addEventListener("change", () => { openedWithoutPreset = null; });
  }

  const saveBtn = document.getElementById("practice-tool-project-save") as HTMLButtonElement | null;
  if (saveBtn && saveBtn.dataset.bound !== "true") {
    saveBtn.dataset.bound = "true";
    saveBtn.addEventListener("click", () => void saveCurrentProject());
  }

  const deleteBtn = document.getElementById("practice-tool-project-delete") as HTMLButtonElement | null;
  if (deleteBtn && deleteBtn.dataset.bound !== "true") {
    deleteBtn.dataset.bound = "true";
    deleteBtn.addEventListener("click", () => void deleteSelectedProject());
  }

  bindPracticeToolProjectLinkActions();

  // The selected project keeps the tab last used with it; everything else about
  // a project waits for Save.
  setPracticeToolTabEditListener(() => {
    if (selectedProjectId && saveProjectTab(selectedProjectId, capturePracticeToolProjectTab())) {
      renderPracticeToolProjects();
    }
  });
}
