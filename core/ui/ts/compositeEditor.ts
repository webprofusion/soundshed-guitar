/**
 * Composite Effect Editor (Preset-Backed)
 *
 * A composite effect is edited as a regular Preset carrying `preset.composite`
 * (`effectCategory`, `exposedParams`, `exposedResources`). The signal chain bar
 * edits its inner graph natively with full audio playback, undo/redo, and meters;
 * this module manages the composite library list and the Properties & Exposed
 * Controls panel for the active composite preset.
 */

import {
  getCompositeLibrary,
  getCompositeDefinition,
  deleteCompositeDefinition,
  compositeEffectTypeId,
} from "./compositeEffects.js";
import type {
  CompositeSpec,
  ExposedParameter,
  ExposedResource,
} from "./compositeTypes.js";
import { getNodeEffectInfo } from "./presetV2.js";
import { postMessage } from "./bridge.js";
import { showNotification } from "./notifications.js";
import { appendLog } from "./logging.js";
import { showConfirm } from "./dialogs.js";
import { layoutDesigner } from "./layoutDesigner.js";
import { getActivePresetForRender, setPresetDirty, uiState } from "./state.js";
import type { GraphNode, Preset, SignalGraph } from "./types.js";
import { escapeHtml } from "./utils.js";
import { tr, trHtml } from "./i18n.js";

// ─────────────────────────────────────────────────────────────
// DOM References
// ─────────────────────────────────────────────────────────────

const compositeList = document.getElementById("composite-list");
const compositeEditor = document.getElementById("composite-editor");
const visualizationPanel = document.getElementById("visualization-panel");
const compositeEditorTitle = document.getElementById("composite-editor-title");
const compositeSearchInput = document.getElementById("composite-search-input") as HTMLInputElement | null;
const compositeNewBtn = document.getElementById("composite-new-btn");
const compositeLayoutBtn = document.getElementById("composite-editor-layout-btn");

const tabChainBtn = document.getElementById("composite-tab-chain-btn");
const tabPropsBtn = document.getElementById("composite-tab-props-btn");
const bannerSaveBtn = document.getElementById("composite-banner-save-btn");
const bannerSaveAsBtn = document.getElementById("composite-banner-save-as-btn");
const bannerCancelBtn = document.getElementById("composite-banner-cancel-btn");

const editName = document.getElementById("composite-edit-name") as HTMLInputElement | null;
const editCategory = document.getElementById("composite-edit-category") as HTMLSelectElement | null;
const editDescription = document.getElementById("composite-edit-description") as HTMLTextAreaElement | null;
const editAuthor = document.getElementById("composite-edit-author") as HTMLInputElement | null;
const editTags = document.getElementById("composite-edit-tags") as HTMLInputElement | null;

const exposedParamsEl = document.getElementById("composite-exposed-params");
const addParamBtn = document.getElementById("composite-add-param-btn");
const exposedResourcesEl = document.getElementById("composite-exposed-resources");
const addResourceBtn = document.getElementById("composite-add-resource-btn");

// ─────────────────────────────────────────────────────────────
// State
// ─────────────────────────────────────────────────────────────

type CompositeEditorTab = "chain" | "properties";

let initialized = false;
let searchFilter = "";
let activeCompositeTab: CompositeEditorTab = "chain";

// ─────────────────────────────────────────────────────────────
// Initialization
// ─────────────────────────────────────────────────────────────

async function confirmDiscardIfDirty(): Promise<boolean> {
  if (!uiState.presetDirty) return true;
  const discard = await showConfirm(tr("common.discardUnsavedChanges"), tr("common.unsavedChanges"));
  if (discard) setPresetDirty(false);
  return discard;
}

export function initCompositeEditor(): void {
  if (initialized) return;
  initialized = true;

  compositeSearchInput?.addEventListener("input", () => {
    searchFilter = compositeSearchInput.value.toLowerCase();
    renderCompositeList();
  });

  compositeNewBtn?.addEventListener("click", () => void confirmDiscardIfDirty().then((ok) => {
    if (!ok) return;
    activeCompositeTab = "chain";
    postMessage({ type: "newComposite" });
    window.dispatchEvent(new CustomEvent("open-composite-chain-view"));
    syncCompositeMainView();
  }));
  compositeLayoutBtn?.addEventListener("click", () => openLayoutForActiveComposite());

  tabChainBtn?.addEventListener("click", () => setCompositeEditorTab("chain"));
  tabPropsBtn?.addEventListener("click", () => setCompositeEditorTab("properties"));
  bannerSaveBtn?.addEventListener("click", () => saveActiveComposite(false));
  bannerSaveAsBtn?.addEventListener("click", () => saveActiveComposite(true));
  bannerCancelBtn?.addEventListener("click", () => void confirmDiscardIfDirty().then((ok) => {
    if (!ok) return;
    activeCompositeTab = "chain";
    setPresetDirty(false);
    postMessage({ type: "cancelCompositeEdit" });
    syncCompositeMainView();
  }));

  window.addEventListener("open-composite-editor-panel", () => {
    setCompositeEditorTab("properties");
  });
  window.addEventListener("composite-view-sync", () => {
    syncCompositeMainView();
  });

  const onMetaInput = (): void => {
    const preset = getActiveCompositePreset();
    if (!preset?.composite) return;
    preset.name = editName?.value.trim() || "Untitled";
    preset.composite.effectCategory = editCategory?.value || "channel";
    preset.category = preset.composite.effectCategory;
    preset.description = editDescription?.value.trim() || "";
    (preset as { author?: string }).author = editAuthor?.value.trim() || "";
    preset.tags = (editTags?.value ?? "").split(",").map((t) => t.trim()).filter(Boolean);

    const bannerName = document.getElementById("composite-edit-banner-name");
    if (bannerName) bannerName.textContent = preset.name;
    pushActiveCompositeSpec(preset);
  };

  editName?.addEventListener("input", onMetaInput);
  editCategory?.addEventListener("change", onMetaInput);
  editDescription?.addEventListener("input", onMetaInput);
  editAuthor?.addEventListener("input", onMetaInput);
  editTags?.addEventListener("input", onMetaInput);

  addParamBtn?.addEventListener("click", () => addExposedParam());
  addResourceBtn?.addEventListener("click", () => addExposedResource());

  renderCompositeList();
}

export function setCompositeEditorTab(tab: CompositeEditorTab): void {
  initCompositeEditor();
  activeCompositeTab = tab;
  syncCompositeMainView();
  if (tab === "properties") {
    renderActiveCompositeEditor();
  }
}

export function focusCompositeEditorPanel(): void {
  initCompositeEditor();
  activeCompositeTab = "properties";
  window.dispatchEvent(new CustomEvent("open-composite-editor-panel"));
  syncCompositeMainView();
  renderActiveCompositeEditor();
}

export function openCompositeForEdit(id: string): void {
  initCompositeEditor();
  void confirmDiscardIfDirty().then((ok) => {
    if (!ok) return;
    activeCompositeTab = "chain";
    postMessage({ type: "openCompositeForEdit", compositeId: id });
    window.dispatchEvent(new CustomEvent("open-composite-chain-view"));
    syncCompositeMainView();
  });
}

export function saveCurrentPresetAsComposite(): void {
  const preset = getActivePresetForRender();
  if (!preset) {
    showNotification(tr("common.noActivePreset"), tr("composites.loadOrBuildASignal"));
    return;
  }
  const graph = getPrimaryGraph(preset);
  const effectCount = graph.nodes.filter((n) => n.type !== "input" && n.type !== "output").length;
  if (effectCount === 0) {
    showNotification(tr("composites.signalChainIsEmpty"), tr("composites.addAtLeastOneEffect"));
    return;
  }

  initCompositeEditor();
  activeCompositeTab = "properties";
  const baseName = preset.composite ? preset.name : tr("common.composite", { name: preset.name || tr("common.untitled") });
  postMessage({
    type: "saveActiveAsComposite",
    saveAsNew: !preset.composite,
    name: baseName,
    effectCategory: preset.composite?.effectCategory || "channel",
    description: preset.description ?? "",
    author: (preset as { author?: string }).author ?? "",
    tags: preset.tags ?? [],
    exposedParams: preset.composite?.exposedParams ?? [],
    exposedResources: preset.composite?.exposedResources ?? [],
  });
  focusCompositeEditorPanel();
  showNotification(tr("composites.savedAsCompositeEffect"), baseName);
}

// ─────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────

function getActiveCompositePreset(): Preset | null {
  const preset = getActivePresetForRender();
  return preset?.composite ? preset : null;
}

function getPrimaryGraph(preset: Preset): SignalGraph {
  const firstScene = preset.scenes?.[0];
  return firstScene?.graph ?? preset.graph ?? { nodes: [], edges: [] };
}

function pushActiveCompositeSpec(preset: Preset): void {
  if (!preset.composite) return;
  setPresetDirty(true);
  postMessage({
    type: "updateActiveCompositeSpec",
    name: preset.name,
    effectCategory: preset.composite.effectCategory || "channel",
    description: preset.description ?? "",
    author: (preset as { author?: string }).author ?? "",
    tags: preset.tags ?? [],
    exposedParams: preset.composite.exposedParams ?? [],
    exposedResources: preset.composite.exposedResources ?? [],
  });
}

function parseFiniteOr(raw: string, fallback: number): number {
  const n = parseFloat(raw);
  return Number.isFinite(n) ? n : fallback;
}

function validateSpec(spec: CompositeSpec): string | null {
  const seenParams = new Set<string>();
  for (const ep of spec.exposedParams) {
    const id = ep.paramId.trim();
    if (!id) return tr("composites.everyExposedParameterNeedsA");
    if (seenParams.has(id)) return tr("composites.duplicateExposedParameterId", { value: id });
    seenParams.add(id);
  }
  const seenRes = new Set<string>();
  for (const er of spec.exposedResources ?? []) {
    const id = er.resourceId.trim();
    if (!id) return tr("composites.everyExposedResourceNeedsA");
    if (seenRes.has(id)) return tr("composites.duplicateExposedResourceId", { value: id });
    seenRes.add(id);
  }
  return null;
}

// ─────────────────────────────────────────────────────────────
// List & Visibility
// ─────────────────────────────────────────────────────────────

function graphUsesComposite(graph: SignalGraph | null | undefined, compositeType: string): boolean {
  if (!graph?.nodes?.length) return false;
  return graph.nodes.some((node) => node.type === compositeType);
}

function presetUsesComposite(preset: Preset | null | undefined, compositeType: string): boolean {
  if (!preset) return false;
  if (graphUsesComposite(preset.graph, compositeType)) return true;
  return (preset.scenes ?? []).some((scene) => graphUsesComposite(scene.graph, compositeType));
}

function isCompositeInUse(compositeId: string): boolean {
  const compositeType = compositeEffectTypeId(compositeId);
  const active = getActivePresetForRender();
  if (active && presetUsesComposite(active, compositeType)) return true;
  for (const slotId of uiState.mixer?.activePresetIds ?? []) {
    const slotPreset = uiState.presetCache.get(slotId)
      ?? uiState.presets.find((preset) => preset.id === slotId);
    if (presetUsesComposite(slotPreset, compositeType)) return true;
  }
  if (
    graphUsesComposite(uiState.globalSignalChain?.preChainGraph, compositeType)
    || graphUsesComposite(uiState.globalSignalChain?.postChainGraph, compositeType)
  ) {
    return true;
  }
  for (const preset of uiState.presetCache.values()) {
    if (presetUsesComposite(preset, compositeType)) return true;
  }
  for (const preset of uiState.presets) {
    if (presetUsesComposite(preset, compositeType)) return true;
  }
  for (const def of getCompositeLibrary()) {
    if (def.id !== compositeId && graphUsesComposite(def.innerGraph, compositeType)) return true;
  }
  return false;
}

export function syncCompositeMainView(): void {
  const activeComposite = getActiveCompositePreset();
  if (!activeComposite) {
    activeCompositeTab = "chain";
  }
  const showProps = !!activeComposite && activeCompositeTab === "properties";
  if (compositeEditor) compositeEditor.style.display = showProps ? "" : "none";
  if (visualizationPanel) visualizationPanel.style.display = showProps ? "none" : "";

  tabChainBtn?.classList.toggle("active", !showProps);
  tabChainBtn?.setAttribute("aria-selected", showProps ? "false" : "true");
  tabPropsBtn?.classList.toggle("active", showProps);
  tabPropsBtn?.setAttribute("aria-selected", showProps ? "true" : "false");
}

export function renderCompositeList(): void {
  initCompositeEditor();
  syncCompositeMainView();
  if (activeCompositeTab === "properties" && getActiveCompositePreset()) {
    renderActiveCompositeEditor();
  }
  if (!compositeList) return;

  const defs = getCompositeLibrary();
  const filtered = (
    searchFilter
      ? defs.filter(
          (d) =>
            d.name.toLowerCase().includes(searchFilter) ||
            d.category.toLowerCase().includes(searchFilter) ||
            (d.description ?? "").toLowerCase().includes(searchFilter) ||
            (d.tags ?? []).some((t) => t.toLowerCase().includes(searchFilter)),
        )
      : [...defs]
  ).sort((a, b) =>
    (a.name || a.id).localeCompare(b.name || b.id, undefined, { sensitivity: "base" }) || a.id.localeCompare(b.id),
  );

  if (filtered.length === 0) {
    compositeList.innerHTML = `
      <div class="composite-empty">
        ${searchFilter ? trHtml("composites.noCompositesMatchYourSearch") : "" + trHtml("composites.noCompositeEffectsDefinedYet") + " <strong>" + trHtml("common.newComposite") + "</strong> " + trHtml("composites.orSaveAnyPresetAs") + ""}
      </div>`;
    return;
  }

  compositeList.innerHTML = filtered
    .map((def) => {
      const inUse = isCompositeInUse(def.id);
      const idEsc = escapeHtml(def.id);
      const effectCount = def.innerGraph.nodes.filter((n) => n.type !== "input" && n.type !== "output").length;
      const resCount = def.exposedResources?.length ?? 0;
      const resMeta = resCount > 0 ? tr("composites.resources", { count: resCount }) : "";
      const deleteTitle = inUse ? tr("composites.inUseRemoveFromPresets") : tr("common.delete");
      const deleteDisabledAttr = inUse ? " disabled" : "";
      const deleteBtn = `<button class="composite-delete-btn advanced-action-btn danger" data-composite-id="${idEsc}" title="${escapeHtml(deleteTitle)}"${deleteDisabledAttr}>${trHtml("common.delete")}</button>`;
      return `
    <div class="composite-list-item" data-composite-id="${idEsc}">
      <div class="composite-list-info">
        <span class="composite-list-name">${escapeHtml(def.name)}</span>
        <span class="composite-list-meta">${trHtml("composites.effectsParams", { inUse: inUse ? trHtml("common.inUse") : "", category: escapeHtml(def.category), effectCount, count: def.exposedParams.length, resMeta })}</span>
        ${def.description ? `<span class="composite-list-desc">${escapeHtml(def.description)}</span>` : ""}
      </div>
      <div class="composite-list-actions">
        <button class="composite-edit-btn advanced-action-btn" data-composite-id="${idEsc}" title="${trHtml("composites.openAsActivePresetTo")}">${trHtml("common.edit")}</button>
        <button class="composite-clone-btn advanced-action-btn" data-composite-id="${idEsc}" title="${trHtml("composites.cloneAsNew")}">${trHtml("common.clone")}</button>
        ${deleteBtn}
      </div>
    </div>`;
    })
    .join("");

  compositeList.querySelectorAll(".composite-edit-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = (btn as HTMLElement).dataset.compositeId;
      if (id) openCompositeForEdit(id);
    });
  });

  compositeList.querySelectorAll(".composite-clone-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = (btn as HTMLElement).dataset.compositeId;
      if (!id) return;
      void confirmDiscardIfDirty().then((ok) => {
        if (!ok) return;
        activeCompositeTab = "chain";
        postMessage({ type: "cloneComposite", compositeId: id });
        window.dispatchEvent(new CustomEvent("open-composite-chain-view"));
        syncCompositeMainView();
      });
    });
  });

  compositeList.querySelectorAll(".composite-delete-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const el = btn as HTMLButtonElement;
      if (el.disabled) return;
      const id = el.dataset.compositeId;
      if (id) void confirmDeleteComposite(id);
    });
  });
}

// ─────────────────────────────────────────────────────────────
// Active Composite Editor Form
// ─────────────────────────────────────────────────────────────

export function renderActiveCompositeEditor(): void {
  const preset = getActiveCompositePreset();
  syncCompositeMainView();
  if (!preset?.composite) return;

  if (compositeEditorTitle) compositeEditorTitle.textContent = tr("common.composite2", { name: preset.name });
  if (editName && document.activeElement !== editName) editName.value = preset.name;
  if (editCategory) editCategory.value = preset.composite.effectCategory || preset.category || "channel";
  if (editDescription && document.activeElement !== editDescription) editDescription.value = preset.description || "";
  if (editAuthor && document.activeElement !== editAuthor) editAuthor.value = (preset as { author?: string }).author || "";
  if (editTags && document.activeElement !== editTags) editTags.value = (preset.tags ?? []).join(", ");

  const focusedInParams = Boolean(exposedParamsEl && document.activeElement && exposedParamsEl.contains(document.activeElement));
  const paramRowCount = exposedParamsEl?.querySelectorAll(".exposed-param-row").length ?? -1;
  if (!focusedInParams || paramRowCount !== preset.composite.exposedParams.length) {
    renderExposedParams(preset);
  }
  const focusedInResources = Boolean(exposedResourcesEl && document.activeElement && exposedResourcesEl.contains(document.activeElement));
  const resRowCount = exposedResourcesEl?.querySelectorAll(".exposed-param-row").length ?? -1;
  if (!focusedInResources || resRowCount !== (preset.composite.exposedResources?.length ?? 0)) {
    renderExposedResources(preset);
  }
}

function saveActiveComposite(saveAsNew: boolean): void {
  const preset = getActiveCompositePreset();
  if (!preset?.composite) return;

  const validationError = validateSpec(preset.composite);
  if (validationError) {
    showNotification(tr("library.cannotSaveComposite"), validationError);
    return;
  }

  postMessage({
    type: "saveActiveAsComposite",
    saveAsNew,
    id: saveAsNew ? undefined : preset.id,
    name: preset.name || "Untitled",
    effectCategory: preset.composite.effectCategory || "channel",
    description: preset.description ?? "",
    author: (preset as { author?: string }).author ?? "",
    tags: preset.tags ?? [],
    exposedParams: preset.composite.exposedParams ?? [],
    exposedResources: preset.composite.exposedResources ?? [],
  });
  setPresetDirty(false);
  showNotification(tr("composites.compositeSaved", { name: preset.name }));
  appendLog(`Composite saved: ${preset.id}`);
}

function openLayoutForActiveComposite(): void {
  const preset = getActiveCompositePreset();
  if (!preset) return;
  if (!getCompositeDefinition(preset.id)) {
    showNotification(tr("composites.saveCompositeFirst"), tr("composites.saveTheCompositeSoIts"));
    return;
  }
  const effectType = compositeEffectTypeId(preset.id);
  const entries = uiState.layoutLibrary?.byEffectType?.[effectType] ?? [];
  const defaultEntry = entries.find((e) => e.isDefault) ?? entries[0];
  layoutDesigner.open(effectType, defaultEntry?.layout);
}

async function confirmDeleteComposite(id: string): Promise<void> {
  const def = getCompositeDefinition(id);
  if (!def) return;
  if (isCompositeInUse(id)) {
    showNotification(tr("common.deleteBlocked"), tr("composites.isCurrentlyInUse", { name: def.name }));
    return;
  }
  const confirmed = await showConfirm(tr("composites.deleteCompositeThisCannotBe", { name: def.name }), tr("composites.deleteComposite"));
  if (!confirmed) return;
  deleteCompositeDefinition(id);
  renderCompositeList();
}

// ─────────────────────────────────────────────────────────────
// Exposed Parameters
// ─────────────────────────────────────────────────────────────

function renderExposedParams(preset: Preset): void {
  if (!exposedParamsEl || !preset.composite) return;
  const graph = getPrimaryGraph(preset);
  const params = preset.composite.exposedParams;

  if (params.length === 0) {
    exposedParamsEl.innerHTML = `<div class="composite-empty">${trHtml("composites.noExposedParametersClick")} <strong>${trHtml("common.exposeParameter")}</strong> ${trHtml("composites.toSurfaceAnInnerKnob")}</div>`;
    return;
  }

  const nodeIds = new Set(graph.nodes.map((n) => n.id));
  exposedParamsEl.innerHTML = params
    .map((ep, idx) => {
      const missingNode = ep.nodeId && !nodeIds.has(ep.nodeId);
      const curve = ep.curve ?? "linear";
      const missingBadge = missingNode ? `<span class="composite-missing-ref" title="${trHtml("composites.targetNodeWasRemoved")}">${trHtml("composites.missingNode")}</span>` : "";
      const rowHead = `<div class="exposed-param-row" data-param-index="${idx}"><div class="exposed-param-fields">`;
      const f1 = `<input type="text" class="ep-param-id" value="${escapeHtml(ep.paramId)}" placeholder="${trHtml("composites.paramId")}" title="${trHtml("common.parameterId")}" />`;
      const f2 = `<input type="text" class="ep-display-name" value="${escapeHtml(ep.displayName)}" placeholder="${trHtml("common.displayName")}" title="${trHtml("composites.displayName")}" />`;
      const f3 = `<select class="ep-node-id" title="${trHtml("composites.targetNode")}">${getInnerEffectNodeOptions(graph, ep.nodeId)}</select>`;
      const f4 = `<select class="ep-node-param" title="${trHtml("composites.nodeParameter")}">${getNodeParamOptions(graph, ep.nodeId, ep.nodeParamKey)}</select>`;
      const f5 = `<input type="number" class="ep-min" value="${ep.minValue ?? 0}" step="any" title="${trHtml("common.min")}" placeholder="${trHtml("common.min")}" />`;
      const f6 = `<input type="number" class="ep-max" value="${ep.maxValue ?? 1}" step="any" title="${trHtml("common.max")}" placeholder="${trHtml("common.max")}" />`;
      const f7 = `<input type="number" class="ep-default" value="${ep.defaultValue ?? 0}" step="any" title="${trHtml("common.default")}" placeholder="${trHtml("common.default")}" />`;
      const f8 = `<input type="text" class="ep-unit" value="${escapeHtml(ep.unit ?? "")}" placeholder="${trHtml("composites.unit")}" title="${trHtml("composites.unit")}" />`;
      const f9 = `<select class="ep-curve" title="${trHtml("composites.taperCurve")}"><option value="linear"${curve === "linear" ? " selected" : ""}>${trHtml("composites.linear")}</option><option value="log"${curve === "log" ? " selected" : ""}>${trHtml("composites.log")}</option><option value="exp"${curve === "exp" ? " selected" : ""}>${trHtml("composites.exp")}</option></select>`;
      const upBtn = `<button class="exposed-param-up advanced-action-btn" data-param-index="${idx}" title="${trHtml("common.moveUp")}"${idx === 0 ? " disabled" : ""}>↑</button>`;
      const downBtn = `<button class="exposed-param-down advanced-action-btn" data-param-index="${idx}" title="${trHtml("common.moveDown")}"${idx === params.length - 1 ? " disabled" : ""}>↓</button>`;
      const rmBtn = `<button class="exposed-param-remove advanced-action-btn danger" data-param-index="${idx}" title="${trHtml("common.remove")}">×</button>`;
      return rowHead + f1 + f2 + f3 + f4 + f5 + f6 + f7 + f8 + f9 + `</div>${missingBadge}${upBtn}${downBtn}${rmBtn}</div>`;
    })
    .join("");

  exposedParamsEl.querySelectorAll(".exposed-param-row").forEach((row) => {
    const idx = parseInt((row as HTMLElement).dataset.paramIndex ?? "0", 10);
    const ep = preset.composite!.exposedParams[idx];
    if (!ep) return;

    const paramIdInput = row.querySelector<HTMLInputElement>(".ep-param-id");
    const displayInput = row.querySelector<HTMLInputElement>(".ep-display-name");
    const nodeSelect = row.querySelector<HTMLSelectElement>(".ep-node-id");
    const paramSelect = row.querySelector<HTMLSelectElement>(".ep-node-param");
    const minInput = row.querySelector<HTMLInputElement>(".ep-min");
    const maxInput = row.querySelector<HTMLInputElement>(".ep-max");
    const defaultInput = row.querySelector<HTMLInputElement>(".ep-default");
    const unitInput = row.querySelector<HTMLInputElement>(".ep-unit");
    const curveSelect = row.querySelector<HTMLSelectElement>(".ep-curve");

    paramIdInput?.addEventListener("change", () => { ep.paramId = paramIdInput.value.trim(); pushActiveCompositeSpec(preset); });
    displayInput?.addEventListener("change", () => { ep.displayName = displayInput.value.trim(); pushActiveCompositeSpec(preset); });
    minInput?.addEventListener("change", () => { ep.minValue = parseFiniteOr(minInput.value, 0); pushActiveCompositeSpec(preset); });
    maxInput?.addEventListener("change", () => { ep.maxValue = parseFiniteOr(maxInput.value, 1); pushActiveCompositeSpec(preset); });
    defaultInput?.addEventListener("change", () => { ep.defaultValue = parseFiniteOr(defaultInput.value, 0); pushActiveCompositeSpec(preset); });
    unitInput?.addEventListener("change", () => { ep.unit = unitInput.value.trim(); pushActiveCompositeSpec(preset); });
    curveSelect?.addEventListener("change", () => {
      ep.curve = (curveSelect.value as ExposedParameter["curve"]) || "linear";
      pushActiveCompositeSpec(preset);
    });

    nodeSelect?.addEventListener("change", () => {
      ep.nodeId = nodeSelect.value;
      if (paramSelect) {
        paramSelect.innerHTML = getNodeParamOptions(graph, ep.nodeId, "");
        ep.nodeParamKey = paramSelect.value;
        applyParamDefDefaults(graph, ep, minInput, maxInput, defaultInput, unitInput, displayInput);
      }
      pushActiveCompositeSpec(preset);
    });
    paramSelect?.addEventListener("change", () => {
      ep.nodeParamKey = paramSelect.value;
      applyParamDefDefaults(graph, ep, minInput, maxInput, defaultInput, unitInput, displayInput);
      pushActiveCompositeSpec(preset);
    });
  });

  exposedParamsEl.querySelectorAll(".exposed-param-up").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = parseInt((btn as HTMLElement).dataset.paramIndex ?? "0", 10);
      if (idx > 0 && preset.composite) {
        [preset.composite.exposedParams[idx - 1], preset.composite.exposedParams[idx]] = [preset.composite.exposedParams[idx], preset.composite.exposedParams[idx - 1]];
        pushActiveCompositeSpec(preset);
        renderExposedParams(preset);
      }
    });
  });

  exposedParamsEl.querySelectorAll(".exposed-param-down").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = parseInt((btn as HTMLElement).dataset.paramIndex ?? "0", 10);
      if (preset.composite && idx < preset.composite.exposedParams.length - 1) {
        [preset.composite.exposedParams[idx], preset.composite.exposedParams[idx + 1]] = [preset.composite.exposedParams[idx + 1], preset.composite.exposedParams[idx]];
        pushActiveCompositeSpec(preset);
        renderExposedParams(preset);
      }
    });
  });

  exposedParamsEl.querySelectorAll(".exposed-param-remove").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = parseInt((btn as HTMLElement).dataset.paramIndex ?? "0", 10);
      preset.composite!.exposedParams.splice(idx, 1);
      pushActiveCompositeSpec(preset);
      renderExposedParams(preset);
    });
  });
}

function applyParamDefDefaults(
  graph: SignalGraph,
  ep: ExposedParameter,
  minInput: HTMLInputElement | null,
  maxInput: HTMLInputElement | null,
  defaultInput: HTMLInputElement | null,
  unitInput: HTMLInputElement | null,
  displayInput: HTMLInputElement | null,
): void {
  const node = graph.nodes.find((n) => n.id === ep.nodeId);
  const pDef = node ? getNodeEffectInfo(node)?.parameters.find((p) => p.key === ep.nodeParamKey) : undefined;
  if (!pDef) return;
  if (minInput) { minInput.value = String(pDef.min); ep.minValue = pDef.min; }
  if (maxInput) { maxInput.value = String(pDef.max); ep.maxValue = pDef.max; }
  if (defaultInput) { defaultInput.value = String(pDef.default); ep.defaultValue = pDef.default; }
  if (unitInput) { unitInput.value = pDef.unit; ep.unit = pDef.unit; }
  if (displayInput) {
    displayInput.value = pDef.name;
    ep.displayName = pDef.name;
  }
}

function addExposedParam(): void {
  const preset = getActiveCompositePreset();
  if (!preset?.composite) return;

  const graph = getPrimaryGraph(preset);
  const effectNodes = graph.nodes.filter((n) => n.type !== "input" && n.type !== "output");
  const firstNode = effectNodes[0];
  const firstParam = firstNode ? getNodeEffectInfo(firstNode)?.parameters[0] : undefined;

  preset.composite.exposedParams.push({
    paramId: `param${preset.composite.exposedParams.length + 1}`,
    displayName: firstParam?.name ?? tr("common.parameter"),
    nodeId: firstNode?.id ?? "",
    nodeParamKey: firstParam?.key ?? "",
    minValue: firstParam?.min ?? 0,
    maxValue: firstParam?.max ?? 1,
    defaultValue: firstParam?.default ?? 0,
    unit: firstParam?.unit ?? "",
    curve: "linear",
  });
  pushActiveCompositeSpec(preset);
  renderExposedParams(preset);
}

// ─────────────────────────────────────────────────────────────
// Exposed Resources
// ─────────────────────────────────────────────────────────────

function getResourceCapableInnerNodes(graph: SignalGraph): Array<{ node: GraphNode; resourceType: string }> {
  const out: Array<{ node: GraphNode; resourceType: string }> = [];
  for (const node of graph.nodes) {
    if (node.type === "input" || node.type === "output") continue;
    const info = getNodeEffectInfo(node);
    const resType = info?.resourceType || info?.exposedResources?.[0]?.resourceType || node.resources?.[0]?.resourceType || "";
    if (resType && resType !== "plugin") {
      out.push({ node, resourceType: resType });
    }
  }
  return out;
}

function renderExposedResources(preset: Preset): void {
  if (!exposedResourcesEl || !preset.composite) return;
  const graph = getPrimaryGraph(preset);
  const resources = preset.composite.exposedResources ?? [];
  if (resources.length === 0) {
    exposedResourcesEl.innerHTML = `<div class="composite-empty">${trHtml("composites.noExposedResourcesClick")} <strong>${trHtml("common.exposeResource")}</strong> ${trHtml("composites.toSurfaceAnInnerModel")}</div>`;
    return;
  }

  const capable = getResourceCapableInnerNodes(graph);
  const nodeIds = new Set(graph.nodes.map((n) => n.id));
  exposedResourcesEl.innerHTML = resources
    .map((er, idx) => {
      const missingNode = er.nodeId && !nodeIds.has(er.nodeId);
      const nodeOptions = capable
        .map(({ node }) => {
          const label = node.displayName || getNodeEffectInfo(node)?.displayName || node.type;
          return `<option value="${escapeHtml(node.id)}"${node.id === er.nodeId ? " selected" : ""}>${escapeHtml(label)} (${escapeHtml(node.id)})</option>`;
        })
        .join("");
      const fallbackOpt = !capable.some((c) => c.node.id === er.nodeId) && er.nodeId
        ? `<option value="${escapeHtml(er.nodeId)}" selected>${escapeHtml(er.nodeId)}</option>`
        : "";
      const rowHead = `<div class="exposed-param-row" data-resource-index="${idx}"><div class="exposed-param-fields">`;
      const f1 = `<input type="text" class="er-id" value="${escapeHtml(er.resourceId)}" placeholder="${trHtml("common.resourceId")}" title="${trHtml("common.resourceId")}" />`;
      const f2 = `<input type="text" class="er-display" value="${escapeHtml(er.displayName)}" placeholder="${trHtml("common.displayName")}" title="${trHtml("composites.displayName")}" />`;
      const f3 = `<select class="er-node" title="${trHtml("composites.targetNode")}">${fallbackOpt}${nodeOptions}</select>`;
      const f4 = `<input type="text" class="er-type" value="${escapeHtml(er.resourceType)}" placeholder="${trHtml("composites.typeNamIr")}" title="${trHtml("composites.resourceType")}" />`;
      const f5 = `<input type="number" class="er-slot" value="${er.resourceIndex ?? 0}" min="0" step="1" title="${trHtml("composites.innerSlotIndex")}" />`;
      const f6 = `<label class="er-browse-label" title="${trHtml("composites.allowBrowsingLocalFiles")}"><input type="checkbox" class="er-browse"${er.allowBrowseFile !== false ? " checked" : ""} /> ${trHtml("common.browse")}</label>`;
      const missing = missingNode ? `<span class="composite-missing-ref">${trHtml("composites.missingNode")}</span>` : "";
      const rm = `</div>${missing}<button class="exposed-resource-remove advanced-action-btn danger" data-resource-index="${idx}" title="${trHtml("common.remove")}">×</button></div>`;
      return rowHead + f1 + f2 + f3 + f4 + f5 + f6 + rm;
    })
    .join("");

  exposedResourcesEl.querySelectorAll(".exposed-param-row").forEach((row) => {
    const idx = parseInt((row as HTMLElement).dataset.resourceIndex ?? "0", 10);
    const er = preset.composite!.exposedResources?.[idx];
    if (!er) return;

    const idInput = row.querySelector<HTMLInputElement>(".er-id");
    const displayInput = row.querySelector<HTMLInputElement>(".er-display");
    const nodeSelect = row.querySelector<HTMLSelectElement>(".er-node");
    const typeInput = row.querySelector<HTMLInputElement>(".er-type");
    const slotInput = row.querySelector<HTMLInputElement>(".er-slot");
    const browseInput = row.querySelector<HTMLInputElement>(".er-browse");

    idInput?.addEventListener("change", () => { er.resourceId = idInput.value.trim(); pushActiveCompositeSpec(preset); });
    displayInput?.addEventListener("change", () => { er.displayName = displayInput.value.trim(); pushActiveCompositeSpec(preset); });
    typeInput?.addEventListener("change", () => { er.resourceType = typeInput.value.trim(); pushActiveCompositeSpec(preset); });
    slotInput?.addEventListener("change", () => { er.resourceIndex = Math.max(0, parseInt(slotInput.value, 10) || 0); pushActiveCompositeSpec(preset); });
    browseInput?.addEventListener("change", () => { er.allowBrowseFile = browseInput.checked; pushActiveCompositeSpec(preset); });
    nodeSelect?.addEventListener("change", () => {
      er.nodeId = nodeSelect.value;
      const match = capable.find((c) => c.node.id === er.nodeId);
      if (match && typeInput) {
        er.resourceType = match.resourceType;
        typeInput.value = match.resourceType;
      }
      pushActiveCompositeSpec(preset);
    });
  });

  exposedResourcesEl.querySelectorAll(".exposed-resource-remove").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = parseInt((btn as HTMLElement).dataset.resourceIndex ?? "0", 10);
      preset.composite!.exposedResources?.splice(idx, 1);
      pushActiveCompositeSpec(preset);
      renderExposedResources(preset);
    });
  });
}

function addExposedResource(): void {
  const preset = getActiveCompositePreset();
  if (!preset?.composite) return;
  preset.composite.exposedResources ??= [];
  const capable = getResourceCapableInnerNodes(getPrimaryGraph(preset));
  const first = capable[0];
  const entry: ExposedResource = {
    resourceId: `resource${preset.composite.exposedResources.length + 1}`,
    displayName: first ? (first.resourceType === "nam" ? tr("common.ampModel") : first.resourceType === "ir" ? tr("common.cabinetIr") : tr("common.resource")) : tr("common.resource"),
    nodeId: first?.node.id ?? "",
    resourceType: first?.resourceType ?? "nam",
    resourceIndex: 0,
    allowBrowseFile: true,
  };
  preset.composite.exposedResources.push(entry);
  pushActiveCompositeSpec(preset);
  renderExposedResources(preset);
}

function getInnerEffectNodeOptions(graph: SignalGraph, selectedNodeId: string): string {
  return graph.nodes
    .filter((n) => n.type !== "input" && n.type !== "output")
    .map((n) => {
      const typeInfo = getNodeEffectInfo(n);
      const label = n.displayName || typeInfo?.displayName || n.type;
      return `<option value="${escapeHtml(n.id)}" ${n.id === selectedNodeId ? "selected" : ""}>${escapeHtml(label)} (${escapeHtml(n.id)})</option>`;
    })
    .join("");
}

function getNodeParamOptions(graph: SignalGraph, nodeId: string, selectedKey: string): string {
  const node = graph.nodes.find((n) => n.id === nodeId);
  if (!node) return '<option value="">—</option>';

  const typeInfo = getNodeEffectInfo(node);
  const params = typeInfo?.parameters ?? [];

  if (params.length === 0) {
    return Object.keys(node.params ?? {})
      .map((k) => `<option value="${escapeHtml(k)}" ${k === selectedKey ? "selected" : ""}>${escapeHtml(k)}</option>`)
      .join("");
  }

  return params
    .map((p) => `<option value="${escapeHtml(p.key)}" ${p.key === selectedKey ? "selected" : ""}>${escapeHtml(p.name)} (${escapeHtml(p.key)})</option>`)
    .join("");
}

if (typeof window !== "undefined") {
  window.addEventListener("create-composite-from-chain", () => {
    saveCurrentPresetAsComposite();
  });
  window.addEventListener("edit-composite-by-id", (event) => {
    const id = (event as CustomEvent<{ id?: string }>).detail?.id;
    if (id) openCompositeForEdit(id);
  });
}
