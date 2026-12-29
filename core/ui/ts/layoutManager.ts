/**
 * Layout Manager Panel
 *
 * Lists all effect layouts from the layout library within the
 * Advanced → Effect Layouts sub-tab. Allows browsing, searching,
 * opening the layout designer, and deleting layouts.
 */

import { uiState } from "./state.js";
import { EffectTypeRegistry } from "./presetV2.js";
import { layoutDesigner } from "./layoutDesigner.js";
import { postMessage } from "./bridge.js";
import { showNotification } from "./notifications.js";
import { appendLog } from "./logging.js";
import { showConfirm } from "./dialogs.js";
import { ensureLayoutImagesLoaded } from "./layoutImages.js";
import { blendLayoutParamDefs } from "./blendUtils.js";
import { copyOfLayout, getLayoutPreferenceRules } from "./layoutPreferences.js";
import { getCompositeLibrary } from "./compositeEffects.js";
import type { LayoutLibraryEntry } from "./layoutTypes.js";
import type { Preset, SignalGraph } from "./types.js";
import { escapeHtml } from "./utils.js";
import { tr, trHtml } from "./i18n.js";

// ─────────────────────────────────────────────────────────────
// DOM References
// ─────────────────────────────────────────────────────────────

const layoutList = document.getElementById("layout-list");
const layoutSearchInput = document.getElementById("layout-search-input") as HTMLInputElement | null;

// ─────────────────────────────────────────────────────────────
// State
// ─────────────────────────────────────────────────────────────

let initialized = false;
let searchFilter = "";

// ─────────────────────────────────────────────────────────────
// Init
// ─────────────────────────────────────────────────────────────

export function initLayoutManager(): void {
  if (initialized) return;
  initialized = true;

  // Layout thumbnails/backgrounds are loaded on demand; request them when the
  // Effect Layouts manager is first shown.
  ensureLayoutImagesLoaded();

  layoutSearchInput?.addEventListener("input", () => {
    searchFilter = layoutSearchInput.value.toLowerCase();
    renderLayoutList();
  });

  window.addEventListener("layout-library-changed", () => {
    renderLayoutList();
  });

  renderLayoutList();
}

// ─────────────────────────────────────────────────────────────
// Rendering
// ─────────────────────────────────────────────────────────────

function graphMatchesLayoutEffect(graph: SignalGraph | null | undefined, effectType: string, blendId: string): boolean {
  if (!graph?.nodes?.length) return false;
  return graph.nodes.some((node) => {
    if (node.type !== effectType) return false;
    if (!blendId) return true;
    return (node.config?.blendId ?? "").trim() === blendId;
  });
}

function presetMatchesLayoutEffect(preset: Preset | null | undefined, effectType: string, blendId: string): boolean {
  if (!preset) return false;
  if (graphMatchesLayoutEffect(preset.graph, effectType, blendId)) return true;
  return (preset.scenes ?? []).some((scene) => graphMatchesLayoutEffect(scene.graph, effectType, blendId));
}

function isLayoutInUse(entry: LayoutLibraryEntry): boolean {
  const layoutId = entry.layoutId;
  const rules = getLayoutPreferenceRules();
  if (rules.some((rule) => rule.layoutId === layoutId)) {
    return true;
  }
  if (!entry.isDefault) {
    return false;
  }
  const effectType = entry.layout.effectType;
  const blendId = (entry.layout.blendId ?? "").trim();
  if (uiState.activePresetDraft && presetMatchesLayoutEffect(uiState.activePresetDraft, effectType, blendId)) {
    return true;
  }
  if (!uiState.activePresetDraft && uiState.activePresetId) {
    const active = uiState.presetCache.get(uiState.activePresetId)
      ?? uiState.presets.find((preset) => preset.id === uiState.activePresetId);
    if (presetMatchesLayoutEffect(active, effectType, blendId)) {
      return true;
    }
  }
  for (const slotId of uiState.mixer?.activePresetIds ?? []) {
    const slotPreset = uiState.presetCache.get(slotId)
      ?? uiState.presets.find((preset) => preset.id === slotId);
    if (presetMatchesLayoutEffect(slotPreset, effectType, blendId)) {
      return true;
    }
  }
  if (
    graphMatchesLayoutEffect(uiState.globalSignalChain?.preChainGraph, effectType, blendId)
    || graphMatchesLayoutEffect(uiState.globalSignalChain?.postChainGraph, effectType, blendId)
  ) {
    return true;
  }
  for (const preset of uiState.presetCache.values()) {
    if (presetMatchesLayoutEffect(preset, effectType, blendId)) return true;
  }
  for (const preset of uiState.presets) {
    if (presetMatchesLayoutEffect(preset, effectType, blendId)) return true;
  }
  for (const def of getCompositeLibrary()) {
    if (graphMatchesLayoutEffect(def.innerGraph, effectType, blendId)) return true;
  }
  return false;
}

export function renderLayoutList(): void {
  if (!layoutList) return;

  const library = uiState.layoutLibrary;
  if (!library) {
    layoutList.innerHTML = `<div class="layout-empty">${trHtml("layouts.layoutLibraryNotLoaded")}</div>`;
    return;
  }

  // Flatten all entries from byEffectType
  const entries: { key: string; entry: LayoutLibraryEntry }[] = [];
  for (const [key, list] of Object.entries(library.byEffectType)) {
    for (const entry of list) {
      entries.push({ key, entry });
    }
  }

  // Filter and sort alphabetically
  const filtered = (
    searchFilter
      ? entries.filter(
          (e) =>
            e.key.toLowerCase().includes(searchFilter) ||
            (e.entry.layout.name ?? "").toLowerCase().includes(searchFilter) ||
            (e.entry.layout.effectType ?? "").toLowerCase().includes(searchFilter) ||
            (e.entry.layout.author ?? "").toLowerCase().includes(searchFilter)
        )
      : entries
  ).sort((a, b) => {
    const na = a.entry.layout.name || "(Unnamed)";
    const nb = b.entry.layout.name || "(Unnamed)";
    return na.localeCompare(nb, undefined, { sensitivity: "base" }) || a.entry.layoutId.localeCompare(b.entry.layoutId);
  });

  if (filtered.length === 0) {
    layoutList.innerHTML = `
      <div class="layout-empty">
        ${searchFilter ? trHtml("layouts.noLayoutsMatchYourSearch") : trHtml("layouts.noEffectLayoutsDefinedYet")}
      </div>`;
    return;
  }

  layoutList.innerHTML = filtered
    .map(({ key, entry }) => {
      const layout = entry.layout;
      const typeInfo = EffectTypeRegistry.get(layout.effectType);
      const effectName = typeInfo?.displayName || layout.effectType;
      const layoutName = layout.name || "(Unnamed)";
      const isDefault = entry.isDefault;
      const isFactory = entry.isFactory === true;
      const inUse = isLayoutInUse(entry);
      const blendLabel = layout.blendId ? tr("common.blend2", { blendId: blendNameOf(layout.blendId) }) : "";
      const controlCount = layout.controls.length;
      const dims = layout.dimensions;
      const deleteTitle = inUse ? tr("layouts.inUseRemoveLayoutRules") : tr("layouts.deleteLayout");
      const deleteDisabledAttr = inUse ? " disabled" : "";
      const deleteBtn = isFactory
        ? ""
        : `<button class="layout-delete-btn advanced-action-btn danger" data-layout-key="${escapeHtml(key)}" data-layout-id="${escapeHtml(entry.layoutId)}" title="${escapeHtml(deleteTitle)}"${deleteDisabledAttr}>${trHtml("common.delete")}</button>`;

      return `
      <div class="layout-list-item" data-layout-key="${escapeHtml(key)}" data-layout-id="${escapeHtml(entry.layoutId)}">
        ${layout.thumbnailDataUrl ? `<img class="layout-list-thumb" src="${escapeHtml(layout.thumbnailDataUrl)}" alt="${trHtml("layouts.layoutPreview")}" />` : ""}
        <div class="layout-list-info">
          <span class="layout-list-name">${escapeHtml(layoutName)}</span>
          <span class="layout-list-meta">
            ${trHtml("layouts.controls", { effectName: escapeHtml(effectName), blendLabel: escapeHtml(blendLabel), controlCount, width: dims.width, height: dims.height })}
            ${inUse ? " · <strong>" + trHtml("common.inUse2") + "</strong>" : ""}
            ${isDefault ? ' · <strong>' + trHtml("common.default") + '</strong>' : ""}
            ${isFactory ? ' · <span class="layout-factory-badge">' + trHtml("common.factory") + '</span>' : ""}
          </span>
          ${layout.author ? `<span class="layout-list-author">${trHtml("common.by", { author: escapeHtml(layout.author) })}</span>` : ""}
        </div>
        <div class="layout-list-actions">
          <button class="layout-edit-btn advanced-action-btn" data-layout-key="${escapeHtml(key)}" data-layout-id="${escapeHtml(entry.layoutId)}" data-effect-type="${escapeHtml(layout.effectType)}" data-blend-id="${escapeHtml(layout.blendId ?? "")}" title="${trHtml("layouts.editInDesigner")}">${trHtml("common.edit")}</button>
          <button class="layout-duplicate-btn advanced-action-btn" data-layout-key="${escapeHtml(key)}" data-layout-id="${escapeHtml(entry.layoutId)}" data-effect-type="${escapeHtml(layout.effectType)}" data-blend-id="${escapeHtml(layout.blendId ?? "")}" title="${trHtml("layouts.startANewLayoutFrom")}">${trHtml("common.duplicate")}</button>
          ${deleteBtn}
        </div>
      </div>`;
    })
    .join("");

  // Bind handlers
  layoutList.querySelectorAll(".layout-edit-btn, .layout-duplicate-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const el = btn as HTMLElement;
      const key = el.dataset.layoutKey ?? "";
      const layoutId = el.dataset.layoutId ?? "";
      const effectType = el.dataset.effectType ?? "";
      const blendId = el.dataset.blendId || undefined;
      openLayoutInDesigner(key, layoutId, effectType, blendId, el.classList.contains("layout-duplicate-btn"));
    });
  });

  layoutList.querySelectorAll(".layout-delete-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const el = btn as HTMLButtonElement;
      if (el.disabled) return;
      const key = el.dataset.layoutKey ?? "";
      const layoutId = el.dataset.layoutId ?? "";
      void confirmDeleteLayout(key, layoutId);
    });
  });
}

// ─────────────────────────────────────────────────────────────
// Actions
// ─────────────────────────────────────────────────────────────

function openLayoutInDesigner(
  key: string,
  layoutId: string,
  effectType: string,
  blendId?: string,
  asCopy = false,
): void {
  const library = uiState.layoutLibrary;
  if (!library) return;

  const entries = library.byEffectType[key] ?? [];
  const entry = entries.find((e) => e.layoutId === layoutId);
  if (!entry) {
    showNotification(tr("layouts.layoutNotFound"));
    return;
  }

  // A copy has its own id, so the designer treats it as a new layout and the original is untouched.
  const layout = asCopy ? copyOfLayout(entry.layout, effectType, blendId) : entry.layout;
  layoutDesigner.open(effectType, layout, {
    blendId,
    blendName: blendId ? blendNameOf(blendId) : undefined,
    blendParamDefs: blendId ? blendLayoutParamDefs(EffectTypeRegistry.get(effectType)?.parameters ?? []) : undefined,
  });
}

/** A blend's name, or its id when the library no longer has it. */
function blendNameOf(blendId: string): string {
  return uiState.blendLibrary?.find((blend) => blend.id === blendId)?.name || blendId;
}

async function confirmDeleteLayout(key: string, layoutId: string): Promise<void> {
  const library = uiState.layoutLibrary;
  if (!library) return;

  const entries = library.byEffectType[key] ?? [];
  const entry = entries.find((e) => e.layoutId === layoutId);
  if (!entry) return;
  if (entry.isFactory) return; // factory layouts are read-only
  if (isLayoutInUse(entry)) {
    showNotification(tr("common.deleteBlocked"), tr("composites.isCurrentlyInUse", { name: entry.layout.name || entry.layout.effectType }));
    return;
  }

  const name = entry.layout.name || entry.layout.effectType;
  const confirmed = await showConfirm(tr("common.deleteLayout2", { name }), tr("common.deleteLayout"), { ok: tr("common.delete"), danger: true });
  if (!confirmed) return;

  // Send delete request to engine
  postMessage({
    type: "deleteLayout",
    effectType: entry.layout.effectType,
    blendId: entry.layout.blendId ?? "",
    layoutId,
  });

  // Optimistically remove from local state
  library.byEffectType[key] = entries.filter((e) => e.layoutId !== layoutId);
  if (library.defaults[key] === layoutId) {
    // Prefer a non-factory entry as the new default
    const nextDefault =
      library.byEffectType[key]?.find((e) => !e.isFactory)?.layoutId ??
      library.byEffectType[key]?.[0]?.layoutId;
    if (nextDefault) {
      library.defaults[key] = nextDefault;
      library.byEffectType[key].forEach((e) => {
        e.isDefault = e.layoutId === nextDefault;
      });
    } else {
      delete library.defaults[key];
    }
  }
  if (library.byEffectType[key].length === 0) {
    delete library.byEffectType[key];
  }

  appendLog(`Layout deleted: ${layoutId}`);
  showNotification(tr("layouts.layoutDeleted", { layoutName: name }));
  renderLayoutList();
}

// ─────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────


